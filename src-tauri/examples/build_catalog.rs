//! Baut den eingebetteten Katalog aus lokalen Kopien der offenen Libraries.
//! cargo run --release --example build_catalog -- \
//!     --qlc <qlcplus>/resources/fixtures --qlc-date 2026-12-08 \
//!     --ofl <open-fixture-library>/fixtures --ofl-date 2026-12-11 \
//!     --out catalog/catalog.json.gz
use sfl_library_manager_lib::catalog::*;
use sfl_library_manager_lib::convert::{ofl, qlc};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let mut entries = Vec::new();
    let mut sources = Vec::new();
    let mut warn = 0usize;

    if let Some(dir) = arg("--qlc") {
        let mut files: Vec<_> = walk(&dir).into_iter().filter(|p| p.ends_with(".qxf")).collect();
        files.sort();
        let mut n = 0;
        for p in files {
            let Ok(txt) = std::fs::read_to_string(&p) else { continue };
            match qlc::import_xml(&txt) {
                Ok(c) => {
                    warn += c.warnings.len();
                    entries.push(CatalogEntry { source: "qlc".into(), manufacturer: c.manufacturer, fixture: c.fixture });
                    n += 1;
                }
                Err(e) => eprintln!("QLC+ {p}: {e}"),
            }
        }
        sources.push(CatalogSource {
            id: "qlc".into(),
            name: "QLC+ Fixture Library".into(),
            license: "Apache License 2.0".into(),
            url: "https://github.com/mcallegari/qlcplus".into(),
            date: arg("--qlc-date").unwrap_or_default(),
            count: n,
        });
    }
    if let Some(dir) = arg("--ofl") {
        let mfrs: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{dir}/manufacturers.json")).unwrap()).unwrap();
        let mut files: Vec<_> = walk(&dir).into_iter().filter(|p| p.ends_with(".json") && !p.ends_with("manufacturers.json") && !p.ends_with("register.json")).collect();
        files.sort();
        let mut n = 0;
        for p in files {
            let Ok(txt) = std::fs::read_to_string(&p) else { continue };
            if txt.contains("fixture-redirect.json") {
                continue;
            }
            let key = std::path::Path::new(&p).parent().and_then(|x| x.file_name()).map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
            let mname = mfrs[&key]["name"].as_str().unwrap_or(&key).to_string();
            let rdm = mfrs[&key]["rdmId"].as_u64().unwrap_or(0) as u16;
            match ofl::import_json(&txt, &mname, rdm) {
                Ok(c) => {
                    warn += c.warnings.len();
                    entries.push(CatalogEntry { source: "ofl".into(), manufacturer: c.manufacturer, fixture: c.fixture });
                    n += 1;
                }
                Err(e) => eprintln!("OFL {p}: {e}"),
            }
        }
        sources.push(CatalogSource {
            id: "ofl".into(),
            name: "Open Fixture Library".into(),
            license: "MIT License".into(),
            url: "https://open-fixture-library.org".into(),
            date: arg("--ofl-date").unwrap_or_default(),
            count: n,
        });
    }
    let out = arg("--out").unwrap_or("catalog/catalog.json.gz".into());
    let bytes = encode(&Catalog { sources, entries });
    std::fs::write(&out, &bytes).unwrap();
    println!("{out}: {} Bytes, {warn} Warnungen", bytes.len());
}

fn walk(dir: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![std::path::PathBuf::from(dir)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p.to_string_lossy().into_owned());
            }
        }
    }
    out
}
