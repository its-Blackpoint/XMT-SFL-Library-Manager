pub mod api;
pub mod catalog;
pub mod convert;
pub mod gdtf;
pub mod model;
pub mod sfl;
pub mod workspace;
pub mod xmt;

use api::*;
use model::*;
use std::sync::Mutex;
use tauri::{Manager, State};
use workspace::*;

type AppState = Mutex<Workspace>;

#[tauri::command]
async fn load_base(path: String, state: State<'_, AppState>) -> Result<LoadResult, String> {
    api::load_base(&mut state.lock().unwrap(), &path)
}

#[tauri::command]
fn get_tree(state: State<AppState>) -> Tree {
    state.lock().unwrap().tree()
}

#[tauri::command]
fn get_attrs(state: State<AppState>) -> Vec<String> {
    state.lock().unwrap().attrs()
}

#[tauri::command]
fn get_fixture(manufacturer: String, name: String, state: State<AppState>) -> Result<Fixture, String> {
    api::get_fixture(&state.lock().unwrap(), &manufacturer, &name)
}

#[tauri::command]
async fn import_files(paths: Vec<String>, state: State<'_, AppState>) -> Result<Vec<ImportReport>, String> {
    Ok(api::import_files(&mut state.lock().unwrap(), &paths))
}

#[tauri::command]
async fn catalog_info() -> Result<CatalogInfo, String> {
    Ok(api::catalog_info())
}

#[tauri::command]
async fn catalog_search(query: String, source: Option<String>, state: State<'_, AppState>) -> Result<Vec<catalog::Hit>, String> {
    Ok(api::catalog_search(&state.lock().unwrap(), &query, source.as_deref()))
}

#[tauri::command]
async fn catalog_fixture(id: usize) -> Result<catalog::CatalogEntry, String> {
    api::catalog_fixture(id)
}

#[tauri::command]
async fn catalog_import(ids: Vec<usize>, state: State<'_, AppState>) -> Result<Vec<ImportReport>, String> {
    Ok(api::catalog_import(&mut state.lock().unwrap(), &ids))
}

#[tauri::command]
fn save_fixture(original: Option<Key>, manufacturer: String, fixture: Fixture, state: State<AppState>) -> Result<Tree, String> {
    api::save_fixture(&mut state.lock().unwrap(), original, &manufacturer, fixture)
}

#[tauri::command]
fn delete_extra(manufacturer: String, name: String, state: State<AppState>) -> Tree {
    api::delete_extra(&mut state.lock().unwrap(), &manufacturer, &name)
}

#[tauri::command]
async fn stats(options: ExportOptions, state: State<'_, AppState>) -> Result<Stats, String> {
    api::build(&state.lock().unwrap(), &options).map(|(_, s)| s)
}

#[tauri::command]
async fn export_library(path: String, options: ExportOptions, state: State<'_, AppState>) -> Result<Stats, String> {
    api::export_library(&state.lock().unwrap(), &path, &options)
}

#[tauri::command]
async fn save_project(path: String, header_name: String, excluded_manufacturers: Vec<String>, excluded_fixtures: Vec<(String, String)>, state: State<'_, AppState>) -> Result<(), String> {
    api::save_project(&state.lock().unwrap(), &path, header_name, excluded_manufacturers, excluded_fixtures)
}

#[tauri::command]
async fn load_project(path: String, state: State<'_, AppState>) -> Result<ProjectLoad, String> {
    api::load_project(&mut state.lock().unwrap(), &path)
}

#[tauri::command]
async fn find_xmt() -> Result<Vec<xmt::XmtTarget>, String> {
    Ok(xmt::find_targets())
}

#[tauri::command]
async fn export_to_xmt(fixtures_dir: String, options: ExportOptions, app: tauri::AppHandle, state: State<'_, AppState>) -> Result<XmtExport, String> {
    let backup_dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("XMT-Backups");
    api::export_to_xmt(&state.lock().unwrap(), &fixtures_dir, &options, &backup_dir)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(Workspace::default()))
        .invoke_handler(tauri::generate_handler![
            load_base,
            get_tree,
            get_attrs,
            get_fixture,
            import_files,
            catalog_info,
            catalog_search,
            catalog_fixture,
            catalog_import,
            save_fixture,
            delete_extra,
            stats,
            export_library,
            save_project,
            load_project,
            find_xmt,
            export_to_xmt
        ])
        .run(tauri::generate_context!())
        .expect("Fehler beim Starten der App");
}
