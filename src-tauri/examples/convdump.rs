//! Diagnose: konvertiert QLC+/OFL-Dateien und gibt Statistik oder einzelne Fixtures aus.
use sfl_library_manager_lib::convert::{ofl, qlc, ma2};
use std::collections::HashMap;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut stats: HashMap<String, usize> = HashMap::new();
    let mut fallback: HashMap<String, usize> = HashMap::new();
    for p in &args[1..] {
        let txt = std::fs::read_to_string(p).unwrap();
        let r = if p.ends_with(".qxf") {
            qlc::import_xml(&txt).map(|c| (c.manufacturer, c.fixture, c.warnings))
        } else if p.ends_with(".xml") {
            ma2::import_xml(&txt).map(|c| (c.manufacturer, c.fixture, c.warnings))
        } else {
            ofl::import_json(&txt, "?", 0).map(|c| (c.manufacturer, c.fixture, c.warnings))
        };
        let Ok((m, f, w)) = r else { continue };
        if args.len() <= 4 {
            println!("## {m} / {}  warnings={w:?}", f.name);
            for mo in &f.modes {
                println!("  Mode {} ({}ch, P{})", mo.name, mo.channels.len(), mo.personality);
                for (i, c) in mo.channels.iter().enumerate() {
                    let r: Vec<String> = c.ranges.iter().flatten().take(5).map(|r| format!("{}-{} {}", r.from, r.to, r.name)).collect();
                    println!("    {:3} {:20} b{} {}", i + 1, c.attr, c.byte, r.join(" | "));
                }
            }
        }
        for mo in &f.modes {
            for c in &mo.channels {
                if c.byte == 0 {
                    *stats.entry(c.attr.clone()).or_default() += 1;
                }
            }
        }
        let _ = &mut fallback;
    }
    if args.len() > 4 {
        let mut v: Vec<_> = stats.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        println!("{:?}", &v[..v.len().min(70)]);
    }
}
