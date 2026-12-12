//! Eingebauter Fixture-Katalog aus offenen Libraries (QLC+, Open Fixture Library).
//! Wird beim Build mit `cargo run --release --example build_catalog` erzeugt und als
//! gzip-komprimiertes JSON ins Programm eingebettet.

use crate::model::*;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::sync::OnceLock;

#[derive(Serialize, Deserialize, Clone)]
pub struct CatalogSource {
    pub id: String,
    pub name: String,
    pub license: String,
    pub url: String,
    /// Stand der Quelle (Datum des Commits)
    pub date: String,
    pub count: usize,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct CatalogEntry {
    pub source: String,
    pub manufacturer: String,
    pub fixture: Fixture,
}

#[derive(Serialize, Deserialize)]
pub struct Catalog {
    pub sources: Vec<CatalogSource>,
    pub entries: Vec<CatalogEntry>,
}

static DATA: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/catalog/catalog.json.gz"));
static CATALOG: OnceLock<Catalog> = OnceLock::new();

pub fn get() -> &'static Catalog {
    CATALOG.get_or_init(|| {
        let mut json = String::new();
        let ok = flate2::read::GzDecoder::new(DATA).read_to_string(&mut json).is_ok();
        if !ok {
            return Catalog { sources: vec![], entries: vec![] };
        }
        serde_json::from_str(&json).unwrap_or(Catalog { sources: vec![], entries: vec![] })
    })
}

pub fn encode(c: &Catalog) -> Vec<u8> {
    use std::io::Write;
    let json = serde_json::to_vec(c).expect("Katalog serialisieren");
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(&json).unwrap();
    enc.finish().unwrap()
}

#[derive(Serialize)]
pub struct Hit {
    pub id: usize,
    pub source: String,
    pub manufacturer: String,
    pub name: String,
    pub modes: Vec<(String, usize)>,
    /// Gleiches Fixture (Hersteller + Name) ist bereits in der Swisson-Basis
    pub in_base: bool,
    /// Bereits im Projekt importiert
    pub in_project: bool,
}

/// Relevanz eines Treffers; None = passt nicht (alle Wörter müssen in "Hersteller Name" vorkommen)
pub fn score(q: &str, words: &[&str], mfr: &str, name: &str) -> Option<i32> {
    let name = name.to_lowercase();
    let mfr = mfr.to_lowercase();
    let hay = format!("{mfr} {name}");
    if !words.iter().all(|w| hay.contains(w)) {
        return None;
    }
    let mut score = 0;
    if name == q {
        score += 100;
    }
    if name.starts_with(q) {
        score += 40;
    }
    if words.iter().all(|w| name.contains(w)) {
        score += 20;
    }
    if words.iter().any(|w| mfr.starts_with(w)) {
        score += 10;
    }
    Some(score)
}

/// Suche: alle Wörter müssen in "Hersteller Name" vorkommen. Sortiert nach Relevanz.
pub fn search<'a>(query: &str, source: Option<&str>, limit: usize) -> Vec<(usize, &'a CatalogEntry)>
where
    'static: 'a,
{
    let c = get();
    let q = query.to_lowercase();
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut hits: Vec<(i32, usize, &CatalogEntry)> = c
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| source.map(|s| s == e.source).unwrap_or(true))
        .filter_map(|(i, e)| {
            let name = e.fixture.name.to_lowercase();
            let mfr = e.manufacturer.to_lowercase();
            let hay = format!("{mfr} {name}");
            if !words.iter().all(|w| hay.contains(w)) {
                return None;
            }
            let mut score = 0;
            if name == q {
                score += 100;
            }
            if name.starts_with(&q) {
                score += 40;
            }
            if words.iter().all(|w| name.contains(w)) {
                score += 20;
            }
            if words.iter().any(|w| mfr.starts_with(w)) {
                score += 10;
            }
            Some((score, i, e))
        })
        .collect();
    hits.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.2.manufacturer.to_lowercase().cmp(&b.2.manufacturer.to_lowercase()))
            .then_with(|| a.2.fixture.name.to_lowercase().cmp(&b.2.fixture.name.to_lowercase()))
    });
    hits.into_iter().take(limit).map(|(_, i, e)| (i, e)).collect()
}
