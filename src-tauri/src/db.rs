use super::model::*;
use rusqlite::{params, Connection, TransactionBehavior};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
pub fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(error)?;
    let version: i32 = tx
        .query_row("pragma user_version", [], |r| r.get(0))
        .map_err(error)?;
    match version {
        0 => tx
            .execute_batch(
                "CREATE TABLE machines (
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 name TEXT UNIQUE COLLATE NOCASE NOT NULL,
 data TEXT NOT NULL CHECK(json_valid(data) AND json_extract(data,'$.name') IS name),
 rev INTEGER NOT NULL DEFAULT 1,
 updated TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
 ); PRAGMA user_version=1;",
            )
            .map_err(error)?,
        1 => (),
        _ => return Err(format!("不支持数据库版本 {version}，请使用新版 TracBase")),
    };
    tx.commit().map_err(error)
}
pub fn list(db: &Connection) -> Result<Vec<Record>> {
    let mut stmt = db
        .prepare("SELECT id,rev,data FROM machines ORDER BY id DESC")
        .map_err(error)?;
    let mut rows = stmt.query([]).map_err(error)?;
    let mut out = vec![];
    while let Some(r) = rows.next().map_err(error)? {
        let s: String = r.get(2).map_err(error)?;
        out.push(Record {
            id: r.get(0).map_err(error)?,
            rev: r.get(1).map_err(error)?,
            data: serde_json::from_str(&s).map_err(error)?,
        });
    }
    Ok(out)
}
#[derive(Serialize, Default, Debug)]
pub struct Report {
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}

pub fn save(
    db: &mut Connection,
    rows: Vec<Row>,
    edit: Option<(i64, i64)>,
    policy: &str,
    preview: bool,
) -> Result<Report> {
    if rows.is_empty()
        || rows.len() > 10000
        || (edit.is_some() && rows.len() != 1)
        || !matches!(policy, "reject" | "skip" | "merge")
    {
        return Err("提交参数错误，支持每次 1–10000 行".into());
    }
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(error)?;
    let existing: HashMap<_, _> = list(&tx)?
        .into_iter()
        .map(|r| (r.data["name"].to_ascii_lowercase(), r))
        .collect();
    let mut seen = HashSet::new();
    let mut report = Report::default();
    for (i, row) in rows.iter().enumerate() {
        let mut run = || -> Result<()> {
            let data = clean(row)?;
            let key = data["name"].to_ascii_lowercase();
            if !seen.insert(key.clone()) {
                return Err(format!("批次内机型重复 · {}", data["name"]));
            }
            let found = existing.get(&key);
            let mut target = edit;
            let mut final_data = data;
            if let Some(record) = found {
                if let Some((id, _)) = edit {
                    if record.id != id {
                        return Err("同名机型已存在".into());
                    }
                } else {
                    match policy {
                        "skip" => {
                            report.skipped += 1;
                            return Ok(());
                        }
                        "merge" => {
                            let mut merged = record.data.clone();
                            merged.extend(final_data);
                            final_data = clean(&merged)?;
                            target = Some((record.id, record.rev));
                        }
                        _ => return Err(format!("机型已存在 · {}", record.data["name"])),
                    }
                }
            }
            let json = serde_json::to_string(&final_data).map_err(error)?;
            if let Some((id, rev)) = target {
                let changed=tx.execute("UPDATE machines SET name=?1,data=?2,rev=rev+1,updated=CURRENT_TIMESTAMP WHERE id=?3 AND rev=?4",params![final_data["name"],json,id,rev]).map_err(error)?;
                if changed != 1 {
                    return Err("机型已变更或删除，请刷新后重试".into());
                }
                report.updated += 1;
            } else {
                tx.execute(
                    "INSERT INTO machines(name,data) VALUES (?1,?2)",
                    params![final_data["name"], json],
                )
                .map_err(error)?;
                report.added += 1;
            }
            Ok(())
        };
        if let Err(e) = run() {
            report.errors.push(format!("第 {} 行 · {e}", i + 1))
        }
    }
    if report.errors.is_empty() && !preview {
        tx.commit().map_err(error)?
    }
    Ok(report)
}
pub fn remove(db: &mut Connection, keys: Vec<(i64, i64)>) -> Result<()> {
    let tx = db.transaction().map_err(error)?;
    for (id, rev) in keys {
        if tx
            .execute(
                "DELETE FROM machines WHERE id=? AND rev=?",
                params![id, rev],
            )
            .map_err(error)?
            != 1
        {
            return Err("数据已变更，删除已取消，请刷新".into());
        }
    }
    tx.commit().map_err(error)
}
