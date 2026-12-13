//! Fixture Finder: gemeinsame Suche über eingebauten Katalog (QLC+, OFL),
//! GDTF Share (online) und eine lokale Avolites-Titan-Library.

use crate::api::ImportReport;
use crate::convert::avo;
use crate::gdtfshare::ShareClient;
use crate::model::*;
use crate::workspace::*;
use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;

#[derive(Serialize, Clone)]
pub struct FinderHit {
    /// Eindeutiger Schlüssel: "cat:<id>", "share:<rid>", "avo:<index>"
    pub key: String,
    pub source: String,
    pub manufacturer: String,
    pub name: String,
    pub modes: Vec<(String, usize)>,
    pub in_base: bool,
    pub in_project: bool,
    /// Zusatzinfo (z.B. Revision, Datum, Rating bei GDTF Share)
    pub info: Option<String>,
    /// GDTF Share: vom Hersteller hochgeladen
    pub by_manufacturer: Option<bool>,
}

pub struct Sources {
    pub share: std::sync::Mutex<ShareClient>,
    pub avo: std::sync::Mutex<Option<avo::Index>>,
}

impl Sources {
    pub fn new(data_dir: Option<&Path>) -> Self {
        let avo = data_dir.and_then(|d| std::fs::read_to_string(d.join("avolites-index.json")).ok()).and_then(|t| serde_json::from_str(&t).ok());
        Sources { share: std::sync::Mutex::new(ShareClient::default()), avo: std::sync::Mutex::new(avo) }
    }
}

#[derive(Serialize)]
pub struct AvoInfo {
    pub folder: String,
    pub count: usize,
    pub created: String,
    pub errors: usize,
}

#[derive(Serialize)]
pub struct FinderInfo {
    pub catalog: crate::api::CatalogInfo,
    pub share: crate::gdtfshare::ShareStatus,
    pub avo: Option<AvoInfo>,
}

pub fn info(src: &Sources) -> FinderInfo {
    let avo = src.avo.lock().unwrap().as_ref().map(|i| AvoInfo { folder: i.folder.clone(), count: i.entries.len(), created: i.created.clone(), errors: i.errors });
    FinderInfo { catalog: crate::api::catalog_info(), share: src.share.lock().unwrap().status(), avo }
}

pub fn avo_set_folder(src: &Sources, folder: &str, data_dir: Option<&Path>) -> Result<AvoInfo, String> {
    let idx = avo::build_index(folder)?;
    if let Some(d) = data_dir {
        let _ = std::fs::create_dir_all(d);
        let _ = std::fs::write(d.join("avolites-index.json"), serde_json::to_vec(&idx).unwrap_or_default());
    }
    let info = AvoInfo { folder: idx.folder.clone(), count: idx.entries.len(), created: idx.created.clone(), errors: idx.errors };
    *src.avo.lock().unwrap() = Some(idx);
    Ok(info)
}

/// Ordner im App-Datenordner, in den der Titan-Installer entpackt wird
pub const AVO_EXTRACT_DIR: &str = "avolites-library";

/// Titan-Fixture-Library-Installer (.exe) mit 7-Zip entpacken und einlesen
pub fn avo_from_installer(src: &Sources, installer: &str, data_dir: Option<&Path>) -> Result<AvoInfo, String> {
    let base = data_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::temp_dir().join("xmt-sfl-library-manager"));
    let (folder, _) = crate::sevenzip::extract_titan_d4(Path::new(installer), &base.join(AVO_EXTRACT_DIR))?;
    avo_set_folder(src, &folder.to_string_lossy(), data_dir)
}

pub fn avo_clear(src: &Sources, data_dir: Option<&Path>) {
    *src.avo.lock().unwrap() = None;
    if let Some(d) = data_dir {
        let _ = std::fs::remove_file(d.join("avolites-index.json"));
        // Vom Installer entpackte Dateien gehören der App → mit entfernen
        let _ = std::fs::remove_dir_all(d.join(AVO_EXTRACT_DIR));
    }
}

fn fmt_date(ts: i64) -> String {
    // Unix-Zeit → JJJJ-MM-TT
    let z = ts.div_euclid(86400) + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn search(ws: &Workspace, src: &Sources, query: &str, source: Option<&str>) -> Vec<FinderHit> {
    let q = query.trim().to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    if words.is_empty() {
        return vec![];
    }
    let key = |m: &str, n: &str| (norm_mfr(m), n.to_lowercase());
    let base: HashSet<(String, String)> = ws
        .base
        .as_ref()
        .map(|b| b.manufacturers.iter().flat_map(|m| m.fixtures.iter().map(move |f| key(&m.name, &f.name))).collect())
        .unwrap_or_default();
    let proj: HashSet<(String, String)> = ws.extras.iter().map(|e| key(&e.manufacturer, &e.fixture.name)).collect();
    let want = |s: &str| source.map(|x| x == s).unwrap_or(true);
    let mut hits: Vec<(i32, FinderHit)> = Vec::new();

    if want("qlc") || want("ofl") {
        let c = crate::catalog::get();
        for (i, e) in c.entries.iter().enumerate() {
            if !want(&e.source) {
                continue;
            }
            if let Some(s) = crate::catalog::score(&q, &words, &e.manufacturer, &e.fixture.name) {
                let k = key(&e.manufacturer, &e.fixture.name);
                hits.push((s, FinderHit {
                    key: format!("cat:{i}"),
                    source: e.source.clone(),
                    manufacturer: e.manufacturer.clone(),
                    name: e.fixture.name.clone(),
                    modes: e.fixture.modes.iter().map(|m| (m.name.clone(), m.channels.len())).collect(),
                    in_base: base.contains(&k),
                    in_project: proj.contains(&k),
                    info: None,
                    by_manufacturer: None,
                }));
            }
        }
    }
    if want("share") {
        let share = src.share.lock().unwrap();
        for e in share.cached_list() {
            if let Some(mut s) = crate::catalog::score(&q, &words, &e.manufacturer, &e.fixture) {
                if e.by_manufacturer {
                    s += 5;
                }
                let k = key(&e.manufacturer, &e.fixture);
                let mut info = vec![];
                if !e.revision.trim().is_empty() {
                    info.push(e.revision.trim().to_string());
                }
                if e.last_modified > 0 {
                    info.push(fmt_date(e.last_modified));
                }
                if e.rating > 0.0 {
                    info.push(format!("★ {:.1}", e.rating));
                }
                info.push(format!("GDTF {}", e.version));
                hits.push((s, FinderHit {
                    key: format!("share:{}", e.rid),
                    source: "share".into(),
                    manufacturer: e.manufacturer.clone(),
                    name: e.fixture.clone(),
                    modes: e.modes.iter().map(|m| (m.name.clone(), m.footprint as usize)).collect(),
                    in_base: base.contains(&k),
                    in_project: proj.contains(&k),
                    info: Some(info.join(" · ")),
                    by_manufacturer: Some(e.by_manufacturer),
                }));
            }
        }
    }
    if want("avo") {
        if let Some(idx) = src.avo.lock().unwrap().as_ref() {
            for (i, e) in idx.entries.iter().enumerate() {
                if let Some(s) = crate::catalog::score(&q, &words, &e.manufacturer, &e.name) {
                    let k = key(&e.manufacturer, &e.name);
                    hits.push((s, FinderHit {
                        key: format!("avo:{i}"),
                        source: "avo".into(),
                        manufacturer: e.manufacturer.clone(),
                        name: e.name.clone(),
                        modes: e.modes.clone(),
                        in_base: base.contains(&k),
                        in_project: proj.contains(&k),
                        info: None,
                        by_manufacturer: None,
                    }));
                }
            }
        }
    }
    hits.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.manufacturer.to_lowercase().cmp(&b.1.manufacturer.to_lowercase()))
            .then_with(|| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()))
    });
    hits.into_iter().take(400).map(|(_, h)| h).collect()
}

/// Lädt das vollständige Fixture zu einem Treffer (GDTF Share: Download)
pub fn load(src: &Sources, key: &str) -> Result<(String, Fixture, Vec<String>, String), String> {
    let (kind, id) = key.split_once(':').ok_or_else(|| crate::tr!("Ungültiger Schlüssel", "Invalid key"))?;
    match kind {
        "cat" => {
            let e = crate::api::catalog_fixture(id.parse().map_err(|_| crate::tr!("Ungültige ID", "Invalid ID"))?)?;
            let label = if e.source == "qlc" { "QLC+" } else { "Open Fixture Library" };
            Ok((e.manufacturer, e.fixture, vec![], label.into()))
        }
        "share" => {
            let rid: u64 = id.parse().map_err(|_| crate::tr!("Ungültige ID", "Invalid ID"))?;
            let (bytes, list_mfr) = {
                let mut share = src.share.lock().unwrap();
                let mfr = share.cached_list().iter().find(|e| e.rid == rid).map(|e| e.manufacturer.clone());
                (share.download(rid)?, mfr)
            };
            let mut imp = crate::gdtf::import_bytes(&bytes)?;
            imp.fixture.origin = Origin::Share;
            Ok((list_mfr.unwrap_or(imp.manufacturer), imp.fixture, imp.warnings, "GDTF Share".into()))
        }
        "avo" => {
            let i: usize = id.parse().map_err(|_| crate::tr!("Ungültige ID", "Invalid ID"))?;
            let path = src.avo.lock().unwrap().as_ref().and_then(|x| x.entries.get(i).map(|e| e.path.clone())).ok_or_else(|| crate::tr!("Avolites-Eintrag nicht gefunden", "Avolites entry not found"))?;
            let txt = String::from_utf8_lossy(&std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?).into_owned();
            let c = avo::import_xml(&txt)?;
            let file = Path::new(&path).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or(path);
            Ok((c.manufacturer, c.fixture, c.warnings, file))
        }
        _ => Err("Unbekannte Quelle".into()),
    }
}

#[derive(Serialize)]
pub struct Preview {
    pub manufacturer: String,
    pub fixture: Fixture,
    pub warnings: Vec<String>,
}

pub fn preview(src: &Sources, key: &str) -> Result<Preview, String> {
    let (manufacturer, fixture, warnings, _) = load(src, key)?;
    Ok(Preview { manufacturer, fixture, warnings })
}

pub fn import(ws: &mut Workspace, src: &Sources, keys: &[String]) -> Vec<ImportReport> {
    keys.iter()
        .map(|k| match load(src, k) {
            Ok((m, f, w, label)) => crate::api::add_import(ws, label, m, f, w),
            Err(e) => ImportReport {
                file: k.clone(),
                ok: false,
                manufacturer: String::new(),
                gdtf_manufacturer: String::new(),
                fixture: String::new(),
                modes: 0,
                replaced: false,
                messages: vec![e],
                origin: None,
            },
        })
        .collect()
}
