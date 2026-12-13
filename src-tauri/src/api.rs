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
    /// Quelle des Imports (gdtf, ma2, qlc, …); None bei Fehler
    pub origin: Option<Origin>,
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
    let data = std::fs::read(path).map_err(|e| crate::tr!("Datei nicht lesbar: {e}", "File not readable: {e}"))?;
    let lib = sfl::read(&data).map_err(|e| e.to_string())?;
    ws.base = Some(lib);
    ws.base_path = Some(path.to_string());
    Ok(LoadResult { tree: ws.tree(), attrs: ws.attrs() })
}

pub fn get_fixture(ws: &Workspace, manufacturer: &str, name: &str) -> Result<Fixture, String> {
    ws.find(manufacturer, name).cloned().ok_or_else(|| crate::tr!("Fixture {manufacturer} / {name} nicht gefunden", "Fixture {manufacturer} / {name} not found"))
}

/// Datei-Import: GDTF (.gdtf), QLC+ (.qxf/.xml), grandMA2 (.xml), Open Fixture Library (.json)
pub fn import_files(ws: &mut Workspace, paths: &[String]) -> Vec<ImportReport> {
    let mut out = Vec::new();
    for p in paths {
        let path = std::path::Path::new(p);
        let file = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or(p.clone());
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let res: Result<(String, Fixture, Vec<String>), String> = (|| {
            let data = std::fs::read(p).map_err(|e| e.to_string())?;
            match ext.as_str() {
                "gdtf" => gdtf::import_bytes(&data).map(|i| (i.manufacturer, i.fixture, i.warnings)),
                "qxf" => {
                    let t = String::from_utf8_lossy(&data);
                    crate::convert::qlc::import_xml(&t).map(|c| (c.manufacturer, c.fixture, c.warnings))
                }
                "xml" => {
                    let t = String::from_utf8_lossy(&data);
                    if t.contains("<FixtureDefinition") {
                        crate::convert::qlc::import_xml(&t).map(|c| (c.manufacturer, c.fixture, c.warnings))
                    } else {
                        crate::convert::ma2::import_xml(&t).map(|c| (c.manufacturer, c.fixture, c.warnings))
                    }
                }
                "json" => {
                    let t = String::from_utf8_lossy(&data);
                    // Hersteller = Ordnername (Struktur der Open Fixture Library)
                    let mfr = path
                        .parent()
                        .and_then(|d| d.file_name())
                        .map(|d| d.to_string_lossy().replace('-', " "))
                        .unwrap_or_else(|| "Unknown".into());
                    crate::convert::ofl::import_json(&t, &mfr, 0).map(|c| (c.manufacturer, c.fixture, c.warnings))
                }
                "d4" => {
                    let t = String::from_utf8_lossy(&data);
                    crate::convert::avo::import_xml(&t).map(|c| (c.manufacturer, c.fixture, c.warnings))
                }
                "xmlp" => Err(crate::tr!("Komprimierte MA-Library-Dateien (.xmlp) werden nicht unterstützt – Fixture in grandMA2/onPC als XML exportieren", "Compressed MA library files (.xmlp) are not supported – export the fixture as XML in grandMA2/onPC")),
                _ => Err(format!("Unbekanntes Dateiformat .{ext}")),
            }
        })();
        match res {
            Ok((m, f, w)) => out.push(add_import(ws, file, m, f, w)),
            Err(e) => out.push(ImportReport {
                file,
                ok: false,
                manufacturer: String::new(),
                gdtf_manufacturer: String::new(),
                fixture: String::new(),
                modes: 0,
                replaced: false,
                messages: vec![e],
                origin: None,
            }),
        }
    }
    out
}

/// Fügt ein importiertes Fixture ein. grandMA2-Importe mit gleichem Namen werden zu einem
/// Fixture mit mehreren Modes zusammengeführt (eine MA2-Datei = ein Mode).
pub fn add_import(ws: &mut Workspace, file: String, src_mfr: String, mut fixture: Fixture, messages: Vec<String>) -> ImportReport {
    let mfr = ws.match_manufacturer(&src_mfr);
    let mut replaced = ws.find(&mfr, &fixture.name).is_some();
    if fixture.origin == Origin::Ma2 {
        if let Some(e) = ws.extras.iter().find(|e| e.manufacturer == mfr && e.fixture.name == fixture.name && e.fixture.origin == Origin::Ma2) {
            let mut merged = e.fixture.clone();
            for m in fixture.modes {
                merged.modes.retain(|x| x.name != m.name);
                merged.modes.push(m);
            }
            fixture = merged;
            replaced = false;
        }
    }
    let report = ImportReport {
        file,
        ok: true,
        manufacturer: mfr.clone(),
        gdtf_manufacturer: src_mfr,
        fixture: fixture.name.clone(),
        modes: fixture.modes.len(),
        replaced,
        messages,
        origin: Some(fixture.origin),
    };
    ws.upsert_extra(None, mfr, fixture);
    report
}

#[derive(Serialize)]
pub struct CatalogInfo {
    pub sources: Vec<crate::catalog::CatalogSource>,
    pub count: usize,
}

pub fn catalog_info() -> CatalogInfo {
    let c = crate::catalog::get();
    CatalogInfo { sources: c.sources.clone(), count: c.entries.len() }
}

pub fn catalog_search(ws: &Workspace, query: &str, source: Option<&str>) -> Vec<crate::catalog::Hit> {
    use std::collections::HashSet;
    let key = |m: &str, n: &str| (norm_mfr(m), n.to_lowercase());
    let base: HashSet<(String, String)> = ws
        .base
        .as_ref()
        .map(|b| b.manufacturers.iter().flat_map(|m| m.fixtures.iter().map(move |f| key(&m.name, &f.name))).collect())
        .unwrap_or_default();
    let proj: HashSet<(String, String)> = ws.extras.iter().map(|e| key(&e.manufacturer, &e.fixture.name)).collect();
    crate::catalog::search(query, source, 300)
        .into_iter()
        .map(|(id, e)| {
            let k = key(&e.manufacturer, &e.fixture.name);
            crate::catalog::Hit {
                id,
                source: e.source.clone(),
                manufacturer: e.manufacturer.clone(),
                name: e.fixture.name.clone(),
                modes: e.fixture.modes.iter().map(|m| (m.name.clone(), m.channels.len())).collect(),
                in_base: base.contains(&k),
                in_project: proj.contains(&k),
            }
        })
        .collect()
}

pub fn catalog_fixture(id: usize) -> Result<crate::catalog::CatalogEntry, String> {
    crate::catalog::get().entries.get(id).cloned().ok_or_else(|| crate::tr!("Katalog-Eintrag nicht gefunden", "Catalog entry not found"))
}

pub fn catalog_import(ws: &mut Workspace, ids: &[usize]) -> Vec<ImportReport> {
    let c = crate::catalog::get();
    ids.iter()
        .filter_map(|id| c.entries.get(*id))
        .map(|e| {
            let src = if e.source == "qlc" { "QLC+" } else { "Open Fixture Library" };
            add_import(ws, src.to_string(), e.manufacturer.clone(), e.fixture.clone(), vec![])
        })
        .collect()
}

pub fn save_fixture(ws: &mut Workspace, original: Option<Key>, manufacturer: &str, mut fixture: Fixture) -> Result<Tree, String> {
    let manufacturer = manufacturer.trim().to_string();
    fixture.name = fixture.name.trim().to_string();
    if manufacturer.is_empty() || fixture.name.is_empty() {
        return Err(crate::tr!("Hersteller und Fixture-Name dürfen nicht leer sein", "Manufacturer and fixture name must not be empty"));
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
    std::fs::write(path, bytes).map_err(|e| crate::tr!("Schreiben fehlgeschlagen: {e}", "Writing failed: {e}"))?;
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
        patch: ws.patch.clone(),
    };
    let json = serde_json::to_string_pretty(&p).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| crate::tr!("Schreiben fehlgeschlagen: {e}", "Writing failed: {e}"))
}

pub fn load_project(ws: &mut Workspace, path: &str) -> Result<ProjectLoad, String> {
    let txt = std::fs::read_to_string(path).map_err(|e| crate::tr!("Datei nicht lesbar: {e}", "File not readable: {e}"))?;
    let p: Project = serde_json::from_str(&txt).map_err(|e| crate::tr!("Keine gültige Projektdatei: {e}", "Not a valid project file: {e}"))?;
    if p.format != PROJECT_FORMAT {
        return Err(crate::tr!("Keine Projektdatei des XMT SFL Library Managers", "Not an XMT SFL Library Manager project file"));
    }
    ws.extras = p.extras.clone();
    ws.patch = p.patch.clone();
    let mut base_loaded = false;
    let mut base_message = None;
    if let Some(bp) = &p.base_library {
        match std::fs::read(bp).map_err(|e| e.to_string()).and_then(|d| sfl::read(&d).map_err(|e| e.to_string())) {
            Ok(lib) => {
                ws.base = Some(lib);
                ws.base_path = Some(bp.clone());
                base_loaded = true;
            }
            Err(e) => base_message = Some(crate::tr!("Basis-Library '{bp}' nicht geladen: {e}", "Base library '{bp}' not loaded: {e}")),
        }
    }
    Ok(ProjectLoad { tree: ws.tree(), attrs: ws.attrs(), project: p, base_loaded, base_message })
}

#[derive(Serialize)]
pub struct XmtExport {
    pub stats: Stats,
    pub backup: Option<String>,
    pub patch_written: bool,
    pub patch_backup: Option<String>,
}

pub fn export_to_xmt(ws: &Workspace, fixtures_dir: &str, opt: &ExportOptions, backup_dir: Option<&std::path::Path>) -> Result<XmtExport, String> {
    export_to_xmt_progress(ws, fixtures_dir, opt, backup_dir, &mut |_| {})
}

// ---------- Patch ----------

#[derive(Serialize)]
pub struct PatchCheck {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    /// Indizes der Einträge, deren Hersteller/Fixture/Mode nicht in der zu exportierenden Library ist
    pub missing: Vec<usize>,
}

/// Prüft den Patch gegen die Library, wie sie mit den Export-Optionen exportiert würde
pub fn patch_check(ws: &Workspace, entries: &[crate::patch::PatchEntry], opt: &ExportOptions) -> PatchCheck {
    let (errors, mut warnings) = crate::patch::check(entries);
    let lib = ws.compose(&opt.header_name, &opt.excluded_manufacturers, &opt.excluded_fixtures);
    let mut missing = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let found = lib
            .manufacturers
            .iter()
            .find(|(m, _)| *m == e.manufacturer)
            .and_then(|(_, fx)| fx.iter().find(|f| f.name == e.fixture))
            .and_then(|f| f.modes.iter().find(|m| m.name == e.mode));
        match found {
            None => missing.push(i),
            Some(m) if m.channels.len() != e.footprint as usize => warnings.push(crate::tr!(
                "#{} {}: Footprint {} im Patch, {} in der Library", "#{} {}: footprint {} in patch, {} in library",
                e.number, e.fixture, e.footprint, m.channels.len()
            )),
            _ => {}
        }
    }
    if !missing.is_empty() {
        warnings.push(crate::tr!("{} Patch-Einträge sind nicht in der exportierten Library – der XMT findet sie nicht", "{} patch entries are not in the exported library – the XMT will not find them", missing.len()));
    }
    PatchCheck { errors, warnings, missing }
}

pub fn patch_import(path: &str) -> Result<Vec<crate::patch::PatchEntry>, String> {
    crate::patch::read(&std::fs::read(path).map_err(|e| crate::tr!("Datei nicht lesbar: {e}", "File not readable: {e}"))?)
}

pub fn patch_export(ws: &Workspace, path: &str) -> Result<(), String> {
    let data = crate::patch::write(&ws.patch)?;
    std::fs::write(path, data).map_err(|e| crate::tr!("Schreiben fehlgeschlagen: {e}", "Writing failed: {e}"))
}

pub fn export_to_xmt_progress(ws: &Workspace, fixtures_dir: &str, opt: &ExportOptions, backup_dir: Option<&std::path::Path>, progress: &mut dyn FnMut(crate::xmt::Progress)) -> Result<XmtExport, String> {
    export_to_xmt_full(ws, fixtures_dir, opt, false, backup_dir, progress)
}

pub fn export_to_xmt_full(ws: &Workspace, fixtures_dir: &str, opt: &ExportOptions, with_patch: bool, backup_dir: Option<&std::path::Path>, progress: &mut dyn FnMut(crate::xmt::Progress)) -> Result<XmtExport, String> {
    progress(crate::xmt::Progress { phase: "Erstelle Library".into(), done: 0, total: 0 });
    let (bytes, stats) = build(ws, opt)?;
    // Patch vorher prüfen, damit nicht nur die Library übertragen wird
    let patch_bytes = if with_patch && !ws.patch.is_empty() { Some(crate::patch::write(&ws.patch)?) } else { None };
    let stamp = stamp();
    let backup = crate::xmt::write_library_progress(std::path::Path::new(fixtures_dir), &bytes, backup_dir, &stamp, progress)?;
    let mut patch_backup = None;
    let mut patch_written = false;
    if let Some(pb) = patch_bytes {
        progress(crate::xmt::Progress { phase: "Schreibe Patch".into(), done: 0, total: 0 });
        patch_backup = crate::xmt::write_patch(std::path::Path::new(fixtures_dir), &pb, backup_dir, &stamp)?;
        patch_written = true;
    }
    Ok(XmtExport {
        stats,
        backup: backup.map(|p| p.to_string_lossy().into_owned()),
        patch_written,
        patch_backup: patch_backup.map(|p| p.to_string_lossy().into_owned()),
    })
}
