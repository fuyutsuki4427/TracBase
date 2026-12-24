use super::*;
use serde_json::json;
fn row(value: serde_json::Value) -> Row {
    serde_json::from_value(value).unwrap()
}
fn setup() -> Connection {
    let mut db = Connection::open_in_memory().unwrap();
    db::migrate(&mut db).unwrap();
    let data = vec![
        row(
            json!({"name":"A","power":"0","front":"1000,1200-1400","drive":"动力换向","maxMass":"1000"}),
        ),
        row(json!({"name":"B","power":"150","drive":"同步器"})),
        row(json!({"name":"C","power":" "})),
    ];
    assert_eq!(
        db::save(&mut db, data, None, "reject", false)
            .unwrap()
            .added,
        3
    );
    db
}
fn rule(k: &str, op: &str, a: &str, b: &str, hard: bool, w: u32) -> engine::Rule {
    engine::Rule {
        key: k.into(),
        op: op.into(),
        a: a.into(),
        b: b.into(),
        hard,
        weight: w,
    }
}
fn ids(k: &str, op: &str, a: &str, b: &str) -> Vec<i64> {
    engine::search(
        &db::list(&setup()).unwrap(),
        "",
        &[rule(k, op, a, b, false, 5)],
        false,
    )
    .unwrap()
    .iter()
    .map(|m| m.id)
    .collect()
}
#[test]
fn data_types() {
    assert_eq!(FIELDS.len(), 29);
    let v =
        row(json!({"name":" T ","power":"0.00","front":"1500~1700，1400， 1600-1800","cab":" "}));
    let out = clean(&v).unwrap();
    assert_eq!(out["name"], "T");
    assert_eq!(out["power"], "0");
    assert!(!out.contains_key("cab"));
    assert_eq!(out["front"], "1400, 1500–1800");
    assert_eq!(clean(&out).unwrap(), out);
    for (key, bad) in [
        ("name", " "),
        ("mass", "NaN"),
        ("flow", "-2"),
        ("speed", "5-2"),
        ("valves", "2.5"),
        ("rear", "1200-"),
        ("power", "80 PS"),
    ] {
        let mut input = v.clone();
        input.insert(key.into(), bad.into());
        assert!(clean(&input).is_err());
    }
}
#[test]
fn null_zero_and_intervals() {
    assert_eq!(ids("power", "equal", "0", ""), [1]);
    assert_eq!(ids("power", "missing", "", ""), [3]);
    assert_eq!(ids("power", "between", "", "150"), [2, 1]);
    assert_eq!(ids("power", "between", "100", ""), [2]);
    assert!(ids("front", "equal", "1100", "").is_empty());
    assert!(ids("front", "cover", "1000", "1300").is_empty());
    assert_eq!(ids("front", "between", "990", "1100"), [1]);
    assert_eq!(ids("front", "cover", "1230", "1400"), [1]);
    assert_eq!(ids("drive", "one", "机械|动力换向", ""), [1]);
}
#[test]
fn rank_and_hard_rules() {
    let data = db::list(&setup()).unwrap();
    let rules = [
        rule("power", "near", "120", "60", false, 3),
        rule("drive", "contains", "同步", "", true, 1),
    ];
    let m = engine::search(&data, "", &rules, true).unwrap();
    assert_eq!(m[0].id, 2);
    assert_eq!(m[0].score, 62.5);
    assert!(m[0].eligible);
    assert!(!m[1].eligible && !m[2].eligible);
    let hits = engine::search(
        &data,
        "a 动力",
        &[
            rule("power", "max", "0", "200", false, 2),
            rule("front", "min", "1100", "1300", false, 2),
        ],
        true,
    )
    .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].score, 25.);
    assert!(engine::search(
        &data,
        "",
        &[rule("power", "max", "20", "20", false, 2)],
        true
    )
    .is_err());
}
#[test]
fn transactions() {
    let mut db = setup();
    db::migrate(&mut db).unwrap();
    let new = row(json!({"name":"D"}));
    for rows in [
        vec![new.clone(), new.clone()],
        vec![new.clone(), row(json!({"name":"a"}))],
        vec![new.clone(), row(json!({"name":"E","mass":"-1"}))],
    ] {
        assert!(!db::save(&mut db, rows, None, "reject", false)
            .unwrap()
            .errors
            .is_empty());
        assert_eq!(db::list(&db).unwrap().len(), 3);
    }
    db::save(&mut db, vec![new], None, "reject", true).unwrap();
    assert_eq!(db::list(&db).unwrap().len(), 3);
    let update = row(json!({"name":"A","power":"","cab":"安全架"}));
    assert_eq!(
        db::save(&mut db, vec![update.clone()], None, "skip", false)
            .unwrap()
            .skipped,
        1
    );
    assert_eq!(
        db::save(&mut db, vec![update.clone()], None, "merge", false)
            .unwrap()
            .updated,
        1
    );
    let data = db::list(&db).unwrap();
    assert_eq!(data[2].data["power"], "0");
    assert_eq!(data[2].rev, 2);
    assert!(
        !db::save(&mut db, vec![update], Some((1, 1)), "reject", false)
            .unwrap()
            .errors
            .is_empty()
    );
    assert!(!db::save(
        &mut db,
        vec![row(json!({"name":"A","minMass":"1200"}))],
        None,
        "merge",
        false
    )
    .unwrap()
    .errors
    .is_empty());
    assert!(db::remove(&mut db, vec![(2, 1), (1, 1)]).is_err());
    assert_eq!(db::list(&db).unwrap().len(), 3);
    db::remove(&mut db, vec![(1, 2)]).unwrap();
    assert_eq!(db::list(&db).unwrap().len(), 2);
}
#[test]
fn excel_roundtrip() {
    let data = db::list(&setup())
        .unwrap()
        .into_iter()
        .map(|r| r.data)
        .collect::<Vec<_>>();
    let file = std::env::temp_dir().join(format!("TracBase-{}-test.xlsx", std::process::id()));
    let keys = vec!["name".into(), "power".into(), "front".into()];
    excel::write(&file, &data, &keys, "table").unwrap();
    let sheet = excel::read(&file).unwrap();
    assert_eq!(sheet.rows[1][1], "");
    assert_eq!(sheet.rows[3][1], "0");
    assert_eq!(sheet.rows[3][2], "1000, 1200–1400");
    excel::write(&file, &data, &keys, "compare").unwrap();
    let sheet = excel::read(&file).unwrap();
    assert_eq!(sheet.rows[1][5], "0");
    assert_eq!(sheet.rows[0][3], "C");
    excel::write(&file, &[], &keys, "template").unwrap();
    assert_eq!(excel::read(&file).unwrap().rows[0][1], "功率 (PS)");
    std::fs::remove_file(file).unwrap();
}
#[test]
fn persists_all_fields_and_excel_types() {
    let tmp = std::env::temp_dir().join(format!("TracBase-reopen-{}", std::process::id()));
    std::fs::create_dir(&tmp).unwrap();
    let path = tmp.join("local.sqlite3");
    let mut rows: Vec<Row> = serde_json::from_str(include_str!("examples.json")).unwrap();
    rows[0].insert("note".into(), "=1+1".into());
    let mut db = Connection::open(&path).unwrap();
    db::migrate(&mut db).unwrap();
    let saved = db::save(&mut db, rows.clone(), None, "reject", false).unwrap();
    assert_eq!(saved.added, 18);
    assert!(saved.errors.is_empty());
    drop(db);
    let mut db = Connection::open(&path).unwrap();
    db::migrate(&mut db).unwrap();
    let stored = db::list(&db).unwrap();
    assert_eq!(stored.len(), 18);
    let input = clean(&rows[0]).unwrap();
    assert_eq!(stored[17].data, input);
    assert_eq!(input.len(), FIELDS.len());
    let xlsx = tmp.join("export.xlsx");
    let keys = FIELDS.iter().map(|f| f.key.clone()).collect::<Vec<_>>();
    excel::write(&xlsx, std::slice::from_ref(&input), &keys, "table").unwrap();
    let t = excel::read(&xlsx).unwrap();
    let output = keys.into_iter().zip(t.rows[1].clone()).collect();
    assert_eq!(input, clean(&output).unwrap());
    let mut changed = input.clone();
    changed.remove("power");
    let result = db::save(&mut db, vec![changed], Some((1, 1)), "reject", false).unwrap();
    assert_eq!(result.updated, 1);
    assert!(!db::list(&db).unwrap()[17].data.contains_key("power"));
    db.execute_batch("PRAGMA user_version=99").unwrap();
    assert!(db::migrate(&mut db).is_err());
    drop(db);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(xlsx).unwrap();
    std::fs::remove_dir(tmp).unwrap();
}
#[test]
fn bulk_and_combined_query() {
    let mut db = Connection::open_in_memory().unwrap();
    db::migrate(&mut db).unwrap();
    let sample: Vec<Row> = serde_json::from_str(include_str!("examples.json")).unwrap();
    let rows = (0..10000)
        .map(|i| {
            let mut item = sample[i % sample.len()].clone();
            item.insert("name".into(), format!("QA-{i}"));
            item
        })
        .collect();
    let report = db::save(&mut db, rows, None, "reject", false).unwrap();
    assert_eq!(report.added, 10000);
    let all = db::list(&db).unwrap();
    let rules = [
        rule("power", "between", "100", "180", true, 1),
        rule("base", "between", "2200", "2900", true, 1),
        rule("mass", "between", "", "6000", true, 1),
        rule("flow", "between", "50", "", true, 1),
        rule("drive", "contains", "动力", "", true, 1),
        rule("cab", "is", "驾驶室", "", true, 1),
    ];
    let filtered = engine::search(&all, "QA-", &rules, false).unwrap();
    let ranked = engine::search(&all, "QA-", &rules, true).unwrap();
    assert_eq!(filtered.len(), ranked.iter().filter(|m| m.eligible).count());
    assert!(!filtered.is_empty() && filtered.len() < all.len());
}
#[test]
fn incremental_import_protects_zero_and_is_idempotent() {
    let mut db = setup();
    let rows = vec![
        row(json!({"name":"a","power":"120","platform":"  TS  ","flow":"0"})),
        row(json!({"name":"D","platform":"ts"})),
    ];
    let preview = db::save(&mut db, rows.clone(), None, "fill", true).unwrap();
    assert_eq!((preview.added, preview.updated), (1, 1));
    assert!(preview.plans[0]
        .details
        .iter()
        .any(|s| s.contains("保留 0")));
    assert!(db::platforms(&db).unwrap().is_empty());
    let versions = preview.plans.iter().map(|p| p.version).collect::<Vec<_>>();
    let outcome =
        db::save_checked(&mut db, rows.clone(), None, "fill", false, Some(&versions)).unwrap();
    assert!(outcome.errors.is_empty());
    assert_eq!(db::platforms(&db).unwrap(), vec!["TS"]);
    let current = db::list(&db).unwrap();
    assert_eq!(current[0].data["platform"], "TS");
    assert_eq!(current[3].data["name"], "A");
    assert_eq!(current[3].data["power"], "0");
    assert_eq!(current[3].data["flow"], "0");
    let repeat = db::save(&mut db, rows.clone(), None, "fill", false).unwrap();
    assert_eq!((repeat.updated, repeat.skipped), (0, 2));
    assert_eq!(db::list(&db).unwrap()[3].rev, 2);
    let update = db::save(&mut db, rows.clone(), None, "merge", false).unwrap();
    assert_eq!((update.updated, update.skipped), (1, 1));
    assert_eq!(db::list(&db).unwrap()[3].data["power"], "120");
    assert_eq!(
        db::save(&mut db, rows, None, "merge", false)
            .unwrap()
            .skipped,
        2
    );
}

#[test]
fn stale_preview_rejects_entire_batch_and_new_platforms() {
    let mut db = setup();
    let rows = vec![
        row(json!({"name":"D","platform":"New"})),
        row(json!({"name":"A","power":"5"})),
    ];
    let preview = db::save(&mut db, rows.clone(), None, "merge", true).unwrap();
    let expected: Vec<_> = preview.plans.iter().map(|p| p.version).collect();
    db::save(
        &mut db,
        vec![row(json!({"name":"A","power":"55"}))],
        None,
        "merge",
        false,
    )
    .unwrap();
    let result = db::save_checked(&mut db, rows, None, "merge", false, Some(&expected)).unwrap();
    assert_eq!(result.errors.len(), 1);
    assert!(db::platforms(&db).unwrap().is_empty());
    let data = db::list(&db).unwrap();
    assert_eq!(data.len(), 3);
    assert_eq!(data[2].data["power"], "55");
}

#[test]
fn migrate_v1_then_reuse_platform_and_export_subsets() {
    let mut db = setup();
    db.execute_batch("DROP TABLE platforms; PRAGMA user_version=1;")
        .unwrap();
    db::migrate(&mut db).unwrap();
    db::migrate(&mut db).unwrap();
    assert_eq!(db::list(&db).unwrap().len(), 3);
    assert!(db::platforms(&db).unwrap().is_empty());
    let update = row(json!({"name":"B","platform":"P1","power":"150"}));
    db::save(&mut db, vec![update], Some((2, 1)), "reject", false).unwrap();
    assert_eq!(ids_from_db(&db, "P1"), [2]);
    let all = db::export_rows(&db, &[(1, 1), (2, 2), (3, 1)], true).unwrap();
    let selected = db::export_rows(&db, &[(3, 1), (2, 2)], false).unwrap();
    assert!(db::export_rows(&db, &[(1, 1), (2, 2)], true).is_err());
    assert!(db::export_rows(&db, &[(2, 1)], false).is_err());
    assert!(db::export_rows(&db, &[(2, 2), (2, 2)], false).is_err());
    let file = std::env::temp_dir().join(format!("TracBase-{}-scopes.xlsx", std::process::id()));
    let keys = vec!["name".into(), "platform".into(), "power".into()];
    excel::write(&file, &all, &keys, "all").unwrap();
    let full = excel::read(&file).unwrap();
    assert_eq!(full.rows.len(), 4);
    assert_eq!(full.rows[1], ["A", "", "0"]);
    excel::write(&file, &selected, &keys, "selected").unwrap();
    let sheet = excel::read(&file).unwrap();
    assert_eq!(sheet.rows.len(), 3);
    assert_eq!(sheet.rows[1][0], "C");
    assert_eq!(sheet.rows[2], ["B", "P1", "150"]);
    std::fs::remove_file(file).unwrap();
    db::remove(&mut db, vec![(2, 2)]).unwrap();
    assert_eq!(db::platforms(&db).unwrap(), ["P1"]);
    fn ids_from_db(db: &Connection, p: &str) -> Vec<i64> {
        engine::search(
            &db::list(db).unwrap(),
            "",
            &[rule("platform", "is", p, "", true, 1)],
            false,
        )
        .unwrap()
        .iter()
        .map(|r| r.id)
        .collect()
    }
}

#[test]
fn export_template_for_distribution() {
    if let Some(file) = std::env::var_os("TRACBASE_TEMPLATE_OUT") {
        let keys = FIELDS.iter().map(|f| f.key.clone()).collect::<Vec<_>>();
        excel::write(std::path::Path::new(&file), &[], &keys, "template").unwrap();
    }
}
