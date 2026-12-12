//! Arbeitsstand: Swisson-Basis-Library + eigene/importierte Fixtures ("Extras").
//! Extras mit gleichem Hersteller + Namen wie ein Basis-Fixture ersetzen dieses beim Export.

use crate::model::*;
use crate::sfl;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub const PROJECT_FORMAT: &str = "sfl-library-manager-project";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Extra {
    pub manufacturer: String,
    pub fixture: Fixture,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub format: String,
    pub version: u32,
    pub header_name: String,
    pub base_library: Option<String>,
    pub excluded_manufacturers: Vec<String>,
    pub excluded_fixtures: Vec<(String, String)>,
    pub extras: Vec<Extra>,
    /// Patch für den XMT (PATCH.BIN)
    #[serde(default)]
    pub patch: Vec<crate::patch::PatchEntry>,
}

#[derive(Default)]
pub struct Workspace {
    pub base: Option<Library>,
    pub base_path: Option<String>,
    pub extras: Vec<Extra>,
    pub patch: Vec<crate::patch::PatchEntry>,
}

#[derive(Serialize)]
pub struct TreeFixture {
    pub name: String,
    pub modes: usize,
    pub origin: Origin,
    /// Extra ersetzt ein gleichnamiges Basis-Fixture
    pub overrides_base: bool,
    pub rdm: Option<String>,
}

#[derive(Serialize)]
pub struct TreeManufacturer {
    pub name: String,
    pub fixtures: Vec<TreeFixture>,
}

#[derive(Serialize)]
pub struct Tree {
    pub has_base: bool,
    pub base_path: Option<String>,
    pub source: String,
    pub date: String,
    pub manufacturers: Vec<TreeManufacturer>,
}

pub fn norm_mfr(s: &str) -> String {
    let lower = s.to_lowercase();
    let mut words: Vec<String> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_string())
        .collect();
    const NOISE: &[&str] = &["lighting", "light", "lights", "s", "r", "o", "sro", "gmbh", "inc", "llc", "ltd", "ag", "co", "kg", "srl", "spa", "bv", "the"];
    let filtered: Vec<String> = words.iter().filter(|w| !NOISE.contains(&w.as_str())).cloned().collect();
    if !filtered.is_empty() {
        words = filtered;
    }
    words.join("")
}

/// Kürzt einen String auf max. `max` Bytes an einer Zeichengrenze
pub fn truncate_bytes(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

/// Heutiges Datum (UTC) als YYYY-MM-DD, ohne zusätzliche Abhängigkeit
pub fn today() -> String {
    date_of(now_secs())
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Zeitstempel (UTC) für Dateinamen: YYYY-MM-DD_HHMMSS
pub fn stamp() -> String {
    let s = now_secs();
    format!("{}_{:02}{:02}{:02}", date_of(s), (s / 3600) % 24, (s / 60) % 60, s % 60)
}

fn date_of(secs: u64) -> String {
    let z = (secs / 86400) as i64 + 719468;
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

impl Workspace {
    pub fn attrs(&self) -> Vec<String> {
        let mut a: Vec<String> = self.base.as_ref().map(|b| b.attrs.clone()).unwrap_or_else(|| vec![String::new()]);
        let known: HashSet<String> = a.iter().cloned().collect();
        let mut extra: Vec<String> = self
            .extras
            .iter()
            .flat_map(|e| e.fixture.modes.iter())
            .flat_map(|m| m.channels.iter())
            .map(|c| c.attr.clone())
            .filter(|x| !known.contains(x))
            .collect();
        extra.sort();
        extra.dedup();
        a.extend(extra);
        a
    }

    pub fn find(&self, mfr: &str, name: &str) -> Option<&Fixture> {
        if let Some(e) = self.extras.iter().find(|e| e.manufacturer == mfr && e.fixture.name == name) {
            return Some(&e.fixture);
        }
        self.base
            .as_ref()?
            .manufacturers
            .iter()
            .find(|m| m.name == mfr)?
            .fixtures
            .iter()
            .find(|f| f.name == name)
    }

    fn base_has(&self, mfr: &str, name: &str) -> bool {
        self.base
            .as_ref()
            .and_then(|b| b.manufacturers.iter().find(|m| m.name == mfr))
            .map(|m| m.fixtures.iter().any(|f| f.name == name))
            .unwrap_or(false)
    }

    /// Findet einen bestehenden Hersteller mit (normalisiert) gleichem Namen, sonst den Namen selbst
    pub fn match_manufacturer(&self, gdtf_name: &str) -> String {
        let n = norm_mfr(gdtf_name);
        let mut names: Vec<&str> = self.extras.iter().map(|e| e.manufacturer.as_str()).collect();
        if let Some(b) = &self.base {
            names.extend(b.manufacturers.iter().map(|m| m.name.as_str()));
        }
        if let Some(exact) = names.iter().find(|x| **x == gdtf_name) {
            return exact.to_string();
        }
        names.iter().find(|x| norm_mfr(x) == n).map(|s| s.to_string()).unwrap_or_else(|| gdtf_name.trim().to_string())
    }

    /// Fügt ein Extra hinzu oder ersetzt es. `original` = bisheriger Schlüssel beim Bearbeiten.
    pub fn upsert_extra(&mut self, original: Option<(String, String)>, manufacturer: String, fixture: Fixture) {
        if let Some((om, on)) = original {
            self.extras.retain(|e| !(e.manufacturer == om && e.fixture.name == on));
        }
        self.extras.retain(|e| !(e.manufacturer == manufacturer && e.fixture.name == fixture.name));
        self.extras.push(Extra { manufacturer, fixture });
    }

    pub fn tree(&self) -> Tree {
        let mut map: BTreeMap<Vec<u8>, TreeManufacturer> = BTreeMap::new();
        let rdm = |f: &Fixture| {
            if f.rdm_manufacturer == 0 && f.rdm_model == 0 {
                None
            } else {
                Some(format!("{:04X}:{:04X}", f.rdm_manufacturer, f.rdm_model))
            }
        };
        if let Some(b) = &self.base {
            for m in &b.manufacturers {
                let tm = map.entry(m.name.as_bytes().to_vec()).or_insert_with(|| TreeManufacturer { name: m.name.clone(), fixtures: vec![] });
                for f in &m.fixtures {
                    if self.extras.iter().any(|e| e.manufacturer == m.name && e.fixture.name == f.name) {
                        continue;
                    }
                    tm.fixtures.push(TreeFixture { name: f.name.clone(), modes: f.modes.len(), origin: Origin::Base, overrides_base: false, rdm: rdm(f) });
                }
            }
        }
        for e in &self.extras {
            let tm = map
                .entry(e.manufacturer.as_bytes().to_vec())
                .or_insert_with(|| TreeManufacturer { name: e.manufacturer.clone(), fixtures: vec![] });
            tm.fixtures.push(TreeFixture {
                name: e.fixture.name.clone(),
                modes: e.fixture.modes.len(),
                origin: e.fixture.origin,
                overrides_base: self.base_has(&e.manufacturer, &e.fixture.name),
                rdm: rdm(&e.fixture),
            });
        }
        let mut manufacturers: Vec<TreeManufacturer> = map.into_values().collect();
        for m in &mut manufacturers {
            m.fixtures.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        }
        let (source, date) = self.base.as_ref().map(|b| (b.source.clone(), b.date.clone())).unwrap_or_default();
        Tree { has_base: self.base.is_some(), base_path: self.base_path.clone(), source, date, manufacturers }
    }

    /// Stellt die zu exportierende Library zusammen (ohne Fixtures zu kopieren)
    pub fn compose(&self, header_name: &str, excluded_mfrs: &[String], excluded_fix: &[(String, String)]) -> sfl::View<'_> {
        let ex_m: HashSet<&str> = excluded_mfrs.iter().map(|s| s.as_str()).collect();
        let ex_f: HashSet<(&str, &str)> = excluded_fix.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let extra_keys: HashSet<(&str, &str)> = self.extras.iter().map(|e| (e.manufacturer.as_str(), e.fixture.name.as_str())).collect();
        let mut map: BTreeMap<&str, Vec<&Fixture>> = BTreeMap::new();
        if let Some(b) = &self.base {
            for m in &b.manufacturers {
                if ex_m.contains(m.name.as_str()) {
                    continue;
                }
                let v = map.entry(m.name.as_str()).or_default();
                for f in &m.fixtures {
                    let k = (m.name.as_str(), f.name.as_str());
                    if !extra_keys.contains(&k) && !ex_f.contains(&k) {
                        v.push(f);
                    }
                }
            }
        }
        for e in &self.extras {
            let k = (e.manufacturer.as_str(), e.fixture.name.as_str());
            if ex_m.contains(k.0) || ex_f.contains(&k) {
                continue;
            }
            map.entry(k.0).or_default().push(&e.fixture);
        }
        static EMPTY_ATTRS: [String; 0] = [];
        let attrs: &[String] = match &self.base {
            Some(b) => &b.attrs,
            None => &EMPTY_ATTRS,
        };
        let mut v = sfl::View {
            source: truncate_bytes(header_name.trim(), sfl::MAX_HEADER_TEXT),
            date: today(),
            attrs,
            manufacturers: map.into_iter().filter(|(_, f)| !f.is_empty()).collect(),
        };
        v.sort();
        v
    }
}
