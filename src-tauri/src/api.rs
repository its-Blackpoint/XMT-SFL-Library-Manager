//! App-Logik ohne Tauri-Abhängigkeit (testbar). Die Tauri-Commands in lib.rs rufen diese Funktionen auf.

use crate::model::*;
use crate::workspace::*;
use crate::{gdtf, sfl};
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct LoadResult {
    pub tree: Tree,
    pub attrs: Vec<String>,
}

#[derive(Serialize)]
pub struct ImportReport {
    pub file: String,
    pub ok: bool,
    pub manufacturer: String,
    pub gdtf_manufacturer: String,
    pub fixture: String,
    pub modes: usize,
    pub replaced: bool,
    pub messages: Vec<String>,
}

#[derive(Deserialize)]
pub struct Key {
    pub manufacturer: String,
    pub name: String,
}

#[derive(Deserialize)]
pub struct ExportOptions {
    pub header_name: String,
    pub excluded_manufacturers: Vec<String>,
    pub excluded_fixtures: Vec<(String, String)>,
}

#[derive(Serialize)]
pub struct Stats {
    pub manufacturers: usize,
    pub fixtures: usize,
    pub modes: usize,
    pub bytes: usize,
    pub new_attributes: Vec<String>,
}

#[derive(Serialize)]
pub struct ProjectLoad {
    pub project: Project,
    pub base_loaded: bool,
    pub base_message: Option<String>,
    pub tree: Tree,
    pub attrs: Vec<String>,
}

pub fn load_base(ws: &mut Workspace, path: &str) -> Result<LoadResult, String> {
    let data = std::fs::read(path).map_err(|e| format!("Datei nicht lesbar: {e}"))?;
    let lib = sfl::read(&data).map_err(|e| e.to_string())?;
    ws.base = Some(lib);
    ws.base_path = Some(path.to_string());
    Ok(LoadResult { tree: ws.tree(), attrs: ws.attrs() })
}

pub fn get_fixture(ws: &Workspace, manufacturer: &str, name: &str) -> Result<Fixture, String> {
    ws.find(manufacturer, name).cloned().ok_or_else(|| format!("Fixture {manufacturer} / {name} nicht gefunden"))
}

pub fn import_gdtf(ws: &mut Workspace, paths: &[String]) -> Vec<ImportReport> {
    let mut out = Vec::new();
    for p in paths {
        let file = std::path::Path::new(p).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or(p.clone());
        let res = std::fs::read(p).map_err(|e| e.to_string()).and_then(|d| gdtf::import_bytes(&d));
        match res {
            Ok(imp) => {
                let mfr = ws.match_manufacturer(&imp.manufacturer);
                let replaced = ws.find(&mfr, &imp.fixture.name).is_some();
                let modes = imp.fixture.modes.len();
                let fname = imp.fixture.name.clone();
                ws.upsert_extra(None, mfr.clone(), imp.fixture);
                out.push(ImportReport { file, ok: true, manufacturer: mfr, gdtf_manufacturer: imp.manufacturer, fixture: fname, modes, replaced, messages: imp.warnings });
            }
            Err(e) => out.push(ImportReport {
                file,
                ok: false,
                manufacturer: String::new(),
                gdtf_manufacturer: String::new(),
                fixture: String::new(),
                modes: 0,
                replaced: false,
                messages: vec![e],
            }),
        }
    }
    out
}

pub fn save_fixture(ws: &mut Workspace, original: Option<Key>, manufacturer: &str, mut fixture: Fixture) -> Result<Tree, String> {
    let manufacturer = manufacturer.trim().to_string();
    fixture.name = fixture.name.trim().to_string();
    if manufacturer.is_empty() || fixture.name.is_empty() {
        return Err("Hersteller und Fixture-Name dürfen nicht leer sein".into());
    }
    if fixture.origin == Origin::Base {
        fixture.origin = Origin::Custom;
    }
    ws.upsert_extra(original.map(|k| (k.manufacturer, k.name)), manufacturer, fixture);
    Ok(ws.tree())
}

pub fn delete_extra(ws: &mut Workspace, manufacturer: &str, name: &str) -> Tree {
    ws.extras.retain(|e| !(e.manufacturer == manufacturer && e.fixture.name == name));
    ws.tree()
}

pub fn build(ws: &Workspace, opt: &ExportOptions) -> Result<(Vec<u8>, Stats), String> {
    let lib = ws.compose(&opt.header_name, &opt.excluded_manufacturers, &opt.excluded_fixtures);
    let base_attrs: std::collections::HashSet<&String> = lib.attrs.iter().collect();
    let mut new_attributes: Vec<String> = lib
        .manufacturers
        .iter()
        .flat_map(|(_, f)| f.iter())
        .flat_map(|f| f.modes.iter())
        .flat_map(|m| m.channels.iter())
        .filter(|c| !base_attrs.contains(&c.attr))
        .map(|c| c.attr.clone())
        .collect();
    new_attributes.sort();
    new_attributes.dedup();
    let bytes = sfl::write(&lib).map_err(|e| e.to_string())?;
    let st = Stats { manufacturers: lib.manufacturers.len(), fixtures: lib.fixture_count(), modes: lib.mode_count(), bytes: bytes.len(), new_attributes };
    Ok((bytes, st))
}

pub fn export_library(ws: &Workspace, path: &str, opt: &ExportOptions) -> Result<Stats, String> {
    let (bytes, st) = build(ws, opt)?;
    std::fs::write(path, bytes).map_err(|e| format!("Schreiben fehlgeschlagen: {e}"))?;
    Ok(st)
}

pub fn save_project(ws: &Workspace, path: &str, header_name: String, excluded_manufacturers: Vec<String>, excluded_fixtures: Vec<(String, String)>) -> Result<(), String> {
    let p = Project {
        format: PROJECT_FORMAT.into(),
        version: 1,
        header_name,
        base_library: ws.base_path.clone(),
        excluded_manufacturers,
        excluded_fixtures,
        extras: ws.extras.clone(),
    };
    let json = serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| format!("Schreiben fehlgeschlagen: {e}"))
}

pub fn load_project(ws: &mut Workspace, path: &str) -> Result<ProjectLoad, String> {
    let txt = std::fs::read_to_string(path).map_err(|e| format!("Datei nicht lesbar: {e}"))?;
    let p: Project = serde_json::from_str(&txt).map_err(|e| format!("Keine gültige Projektdatei: {e}"))?;
    if p.format != PROJECT_FORMAT {
        return Err("Keine Projektdatei des SFL Library Managers".into());
    }
    ws.extras = p.extras.clone();
    let mut base_loaded = false;
    let mut base_message = None;
    if let Some(bp) = &p.base_library {
        match std::fs::read(bp).map_err(|e| e.to_string()).and_then(|d| sfl::read(&d).map_err(|e| e.to_string())) {
            Ok(lib) => {
                ws.base = Some(lib);
                ws.base_path = Some(bp.clone());
                base_loaded = true;
            }
            Err(e) => base_message = Some(format!("Basis-Library '{bp}' nicht geladen: {e}")),
        }
    }
    Ok(ProjectLoad { tree: ws.tree(), attrs: ws.attrs(), project: p, base_loaded, base_message })
}

#[derive(Serialize)]
pub struct XmtExport {
    pub stats: Stats,
    pub backup: Option<String>,
}

pub fn export_to_xmt(ws: &Workspace, fixtures_dir: &str, opt: &ExportOptions, backup_dir: &std::path::Path) -> Result<XmtExport, String> {
    let (bytes, stats) = build(ws, opt)?;
    let backup = crate::xmt::write_library(std::path::Path::new(fixtures_dir), &bytes, backup_dir, &stamp())?;
    Ok(XmtExport { stats, backup: backup.map(|p| p.to_string_lossy().into_owned()) })
}
