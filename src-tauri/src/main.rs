#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod db;
mod engine;
mod excel;
mod model;
#[cfg(test)]
mod tests;
use model::*;
use rusqlite::Connection;
use std::sync::{Mutex, MutexGuard};
use tauri::{Manager, State, Window};
use tauri_plugin_dialog::DialogExt;

struct Store {
    real: Mutex<Connection>,
    sample: Mutex<Connection>,
    path: String,
}
impl Store {
    fn get(&self, demo: bool) -> Result<MutexGuard<'_, Connection>> {
        (if demo { &self.sample } else { &self.real })
            .lock()
            .map_err(|_| "数据库锁异常，请重启".into())
    }
}
#[tauri::command]
fn library(state: State<Store>, demo: bool) -> Result<(String, Vec<Record>, Vec<String>)> {
    let db = state.get(demo)?;
    Ok((state.path.clone(), db::list(&db)?, db::platforms(&db)?))
}
#[tauri::command]
fn save(
    state: State<Store>,
    demo: bool,
    rows: Vec<Row>,
    edit: Option<(i64, i64)>,
    policy: String,
    preview: bool,
    expected: Option<Vec<Option<(i64, i64)>>>,
) -> Result<db::Report> {
    let mut db = state.get(demo)?;
    db::save_checked(&mut db, rows, edit, &policy, preview, expected.as_deref())
}
#[tauri::command]
fn remove(state: State<Store>, demo: bool, keys: Vec<(i64, i64)>) -> Result<()> {
    let mut db = state.get(demo)?;
    db::remove(&mut db, keys)
}
#[tauri::command]
async fn search(
    state: State<'_, Store>,
    demo: bool,
    query: String,
    rules: Vec<engine::Rule>,
    rank: bool,
) -> Result<Vec<engine::Match>> {
    let rows = {
        let db = state.get(demo)?;
        db::list(&db)?
    };
    engine::search(&rows, &query, &rules, rank)
}
#[tauri::command]
async fn import_sheet(window: Window) -> Result<Option<excel::Sheet>> {
    let file = window
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter("Excel", &["xlsx", "xls", "xlsm"])
        .blocking_pick_file();
    if let Some(file) = file {
        let path = file.into_path().map_err(db::error)?;
        Ok(Some(excel::read(&path)?))
    } else {
        Ok(None)
    }
}
#[tauri::command]
async fn export_sheet(
    window: Window,
    state: State<'_, Store>,
    demo: bool,
    selection: Vec<(i64, i64)>,
    keys: Vec<String>,
    mode: String,
) -> Result<Option<String>> {
    let rows = if mode == "template" {
        vec![]
    } else {
        let db = state.get(demo)?;
        db::export_rows(&db, &selection, mode == "all")?
    };
    let name = match mode.as_str() {
        "template" => "TracBase-批量录入模板.xlsx",
        "compare" => "TracBase-机型对比.xlsx",
        "all" => "TracBase-全部机型.xlsx",
        "selected" => "TracBase-选中机型.xlsx",
        "filtered" => "TracBase-筛选结果.xlsx",
        _ => "TracBase-整机参数.xlsx",
    };
    let file = window
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter("Excel", &["xlsx"])
        .set_file_name(name)
        .blocking_save_file();
    if let Some(file) = file {
        let mut path = file.into_path().map_err(db::error)?;
        if path.extension().is_none() {
            path.set_extension("xlsx");
        }
        if !path
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("xlsx"))
        {
            return Err("请保存为 .xlsx 文件".into());
        }
        excel::write(&path, &rows, &keys, &mode)?;
        return Ok(Some(path.to_string_lossy().into_owned()));
    }
    Ok(None)
}
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let file = dir.join("tracbase.sqlite3");
            let mut real = Connection::open(&file)?;
            db::migrate(&mut real)?;
            let mut sample = Connection::open_in_memory()?;
            db::migrate(&mut sample)?;
            let report = db::save(
                &mut sample,
                serde_json::from_str(include_str!("examples.json"))?,
                None,
                "reject",
                false,
            )?;
            if !report.errors.is_empty() {
                return Err(report.errors.join("\n").into());
            }
            app.manage(Store {
                real: Mutex::new(real),
                sample: Mutex::new(sample),
                path: file.to_string_lossy().into_owned(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            library,
            save,
            remove,
            search,
            import_sheet,
            export_sheet
        ])
        .run(tauri::generate_context!())
        .expect("TracBase 无法启动");
}
