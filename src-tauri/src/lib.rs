pub mod api;
pub mod catalog;
pub mod convert;
pub mod finder;
pub mod gdtf;
pub mod gdtfshare;
pub mod i18n;
pub mod settings;
pub mod sevenzip;
pub mod model;
pub mod patch;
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
async fn export_to_xmt(fixtures_dir: String, options: ExportOptions, with_patch: bool, on_progress: tauri::ipc::Channel<xmt::Progress>, app: tauri::AppHandle) -> Result<XmtExport, String> {
    blocking(app, move |a| {
        let data = a.path().app_data_dir().map_err(|e| e.to_string())?;
        let backup_dir = settings::effective_backup_dir(&data, &settings::load(&data));
        let ws = a.state::<AppState>();
        let ws = ws.lock().unwrap();
        // Höchstens ~20 Meldungen pro Sekunde an die Oberfläche
        let mut last = std::time::Instant::now() - std::time::Duration::from_secs(1);
        let mut last_phase = String::new();
        api::export_to_xmt_full(&ws, &fixtures_dir, &options, with_patch, backup_dir.as_deref(), &mut |p| {
            let done = p.total > 0 && p.done >= p.total;
            if p.phase != last_phase || done || last.elapsed().as_millis() >= 50 {
                last = std::time::Instant::now();
                last_phase = p.phase.clone();
                let _ = on_progress.send(p);
            }
        })
    })
    .await
}

// ---------- Einstellungen ----------

#[tauri::command]
fn get_settings(app: tauri::AppHandle) -> Result<settings::SettingsView, String> {
    let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(settings::view(&data))
}

#[tauri::command]
fn set_settings(settings: settings::Settings, app: tauri::AppHandle) -> Result<settings::SettingsView, String> {
    let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    settings::save(&data, &settings)?;
    Ok(settings::view(&data))
}

// ---------- Fixture Finder (Katalog, GDTF Share, Avolites) ----------

fn data_dir(app: &tauri::AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_data_dir().ok()
}

/// Führt blockierende Arbeit (Netzwerk, Dateien) ausserhalb des UI-Threads aus
async fn blocking<T: Send + 'static>(app: tauri::AppHandle, f: impl FnOnce(&tauri::AppHandle) -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || f(&app)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn finder_info(app: tauri::AppHandle) -> Result<finder::FinderInfo, String> {
    blocking(app, |a| Ok(finder::info(&a.state::<finder::Sources>()))).await
}

#[tauri::command]
async fn share_login(user: String, password: String, remember: bool, app: tauri::AppHandle) -> Result<gdtfshare::ShareStatus, String> {
    blocking(app, move |a| {
        let src = a.state::<finder::Sources>();
        let mut share = src.share.lock().unwrap();
        share.login(user.trim(), &password)?;
        if remember {
            gdtfshare::save_credentials(user.trim(), &password)?;
        }
        share.list(true)?;
        Ok(share.status())
    })
    .await
}

#[tauri::command]
async fn share_login_stored(app: tauri::AppHandle) -> Result<gdtfshare::ShareStatus, String> {
    blocking(app, |a| {
        let src = a.state::<finder::Sources>();
        let mut share = src.share.lock().unwrap();
        if !share.status().logged_in && share.login_stored()? {
            share.list(true)?;
        }
        Ok(share.status())
    })
    .await
}

#[tauri::command]
async fn share_refresh(app: tauri::AppHandle) -> Result<gdtfshare::ShareStatus, String> {
    blocking(app, |a| {
        let src = a.state::<finder::Sources>();
        let mut share = src.share.lock().unwrap();
        share.list(true)?;
        Ok(share.status())
    })
    .await
}

#[tauri::command]
async fn share_logout(forget: bool, app: tauri::AppHandle) -> Result<gdtfshare::ShareStatus, String> {
    blocking(app, move |a| {
        let src = a.state::<finder::Sources>();
        let mut share = src.share.lock().unwrap();
        share.logout(forget);
        Ok(share.status())
    })
    .await
}

#[tauri::command]
async fn avo_set_folder(path: String, app: tauri::AppHandle) -> Result<finder::AvoInfo, String> {
    blocking(app, move |a| finder::avo_set_folder(&a.state::<finder::Sources>(), &path, data_dir(a).as_deref())).await
}

#[tauri::command]
async fn avo_from_installer(path: String, app: tauri::AppHandle) -> Result<finder::AvoInfo, String> {
    blocking(app, move |a| finder::avo_from_installer(&a.state::<finder::Sources>(), &path, data_dir(a).as_deref())).await
}

#[tauri::command]
async fn avo_clear(app: tauri::AppHandle) -> Result<(), String> {
    blocking(app, |a| {
        finder::avo_clear(&a.state::<finder::Sources>(), data_dir(a).as_deref());
        Ok(())
    })
    .await
}

#[tauri::command]
async fn finder_search(query: String, source: Option<String>, app: tauri::AppHandle) -> Result<Vec<finder::FinderHit>, String> {
    blocking(app, move |a| {
        let ws = a.state::<AppState>();
        let ws = ws.lock().unwrap();
        Ok(finder::search(&ws, &a.state::<finder::Sources>(), &query, source.as_deref()))
    })
    .await
}

#[tauri::command]
async fn finder_preview(key: String, app: tauri::AppHandle) -> Result<finder::Preview, String> {
    blocking(app, move |a| finder::preview(&a.state::<finder::Sources>(), &key)).await
}

#[tauri::command]
async fn finder_import(keys: Vec<String>, app: tauri::AppHandle) -> Result<Vec<ImportReport>, String> {
    blocking(app, move |a| {
        let ws = a.state::<AppState>();
        let mut ws = ws.lock().unwrap();
        Ok(finder::import(&mut ws, &a.state::<finder::Sources>(), &keys))
    })
    .await
}

// ---------- Patch ----------

#[tauri::command]
fn set_language(lang: String) {
    i18n::set(&lang);
}

#[tauri::command]
fn patch_set(entries: Vec<patch::PatchEntry>, state: State<AppState>) {
    state.lock().unwrap().patch = entries;
}

#[tauri::command]
async fn patch_check(entries: Vec<patch::PatchEntry>, options: ExportOptions, state: State<'_, AppState>) -> Result<PatchCheck, String> {
    Ok(api::patch_check(&state.lock().unwrap(), &entries, &options))
}

#[tauri::command]
fn patch_import(path: String) -> Result<Vec<patch::PatchEntry>, String> {
    api::patch_import(&path)
}

#[tauri::command]
fn patch_export(path: String, state: State<AppState>) -> Result<(), String> {
    api::patch_export(&state.lock().unwrap(), &path)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(Workspace::default()))
        .setup(|app| {
            let dir = app.path().app_data_dir().ok();
            app.manage(finder::Sources::new(dir.as_deref()));
            Ok(())
        })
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
            export_to_xmt,
            finder_info,
            share_login,
            share_login_stored,
            share_refresh,
            share_logout,
            avo_set_folder,
            avo_from_installer,
            avo_clear,
            finder_search,
            finder_preview,
            finder_import,
            set_language,
            get_settings,
            set_settings,
            patch_set,
            patch_check,
            patch_import,
            patch_export
        ])
        .run(tauri::generate_context!())
        .expect("Fehler beim Starten der App");
}
