//! Import von Avolites-Titan-Personalities (.d4, XML).
//! Struktur (vgl. Avolites-Importer von QLC+, Apache 2.0):
//!   <Fixture Name=".." Company="..">
//!     <Control><Attribute ID="Dimmer" Name="Dimmer" Group="I"><Function Name="Open" Dmx="0~255"/>…</Attribute></Control>
//!     <Mode Name=".."><Include><Attribute ID="Dimmer" ChannelOffset="0"/> oder "4,5" (16 bit)</Include></Mode>
//! Gruppen: S = Special, I = Intensity, P = Pan/Tilt, C = Colour, G = Gobo, B = Beam, E = Effect.

use super::classify::*;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub struct Converted {
    pub manufacturer: String,
    pub fixture: Fixture,
    pub warnings: Vec<String>,
}

struct AttrDef {
    attr: String,
    ranges: Option<Vec<Range>>,
}

fn avo_attr(id: &str, name: &str, group: &str, mix: Mix) -> String {
    let hint = format!("{id} {name}");
    let h = hint.to_lowercase();
    let (by, _) = by_name(&hint, mix);
    let a: &str = match group.trim().to_uppercase().as_str() {
        "P" => {
            if h.contains("speed") || h.contains("time") {
                "PositionMSpeed"
            } else if h.contains("tilt") {
                if h.contains("rot") || h.contains("endless") { "TiltRotate" } else { "Tilt" }
            } else if h.contains("pan") {
                if h.contains("rot") || h.contains("endless") { "PanRotate" } else { "Pan" }
            } else {
                by
            }
        }
        "I" => {
            if h.contains("shutter") || h.contains("strobe") {
                "Shutter1"
            } else if by.starts_with("Dimmer") {
                by
            } else {
                "Dimmer"
            }
        }
        "C" => {
            if by.starts_with("Color") || by.starts_with("CT") || by.starts_with("HSB") || by == "Tint" {
                by
            } else {
                "Color1"
            }
        }
        "G" => {
            if by.starts_with("Gobo") || by.starts_with("Animation") {
                by
            } else {
                "Gobo1"
            }
        }
        "B" => match by {
            "Zoom" | "Focus1" | "Iris" | "Frost1" | "Blade1A" | "ShaperRot" | "Shutter1" | "Prism1" | "Prism1PosRotate" => by,
            _ => "Effects1",
        },
        "E" => {
            if by.starts_with("Prism") || by.starts_with("Effects") || by.starts_with("Animation") || by.starts_with("Gobo") || by == "Frost1" {
                by
            } else {
                "Effects1"
            }
        }
        "S" => {
            if h.contains("reserved") || h.contains("not used") {
                ""
            } else if h.contains("speed") {
                if by == "PositionMSpeed" { by } else { "GlobalMSpeed" }
            } else if h.contains("macro") || h.contains("effect") {
                "Effects1"
            } else {
                match by {
                    "FixtureGlobalReset" | "LampControl" | "Fans" | "DimmerCurve" | "DimmerMode" | "Fog" | "Haze" => by,
                    _ => "Control1",
                }
            }
        }
        _ => by,
    };
    a.to_string()
}

/// "0~255" → (min, max) in 8 bit
fn dmx_range(s: &str) -> Option<(u8, u8)> {
    let mut it = s.split('~').map(|x| x.trim().parse::<f64>().ok().map(|v| v.max(0.0) as u64));
    let a = it.next()??;
    let b = it.next().flatten().unwrap_or(a);
    let c = |v: u64| if v > 256 { (v >> 8).min(255) as u8 } else { v.min(255) as u8 };
    let (a, b) = (c(a), c(b));
    Some((a.min(b), a.max(b)))
}

pub fn import_xml(xml: &str) -> Result<Converted, String> {
    let doc = parse_xml(xml)?;
    let root = doc.root_element();
    if !root.has_tag_name("Fixture") {
        return Err(crate::tr!("Keine Avolites-Personality (Element Fixture fehlt)", "Not an Avolites personality (element Fixture missing)"));
    }
    let name = root.attribute("Name").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).ok_or_else(|| crate::tr!("Fixture-Name fehlt", "Fixture name missing"))?;
    let manufacturer = root.attribute("Company").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Unknown".into());

    let attributes: Vec<_> = root
        .children()
        .filter(|n| n.has_tag_name("Control"))
        .flat_map(|c| c.children().filter(|n| n.has_tag_name("Attribute")))
        .collect();
    // Moving Heads (mit Pan/Tilt) mischen CMY subtraktiv
    let mix = if attributes.iter().any(|a| a.attribute("Group").map(|g| g.eq_ignore_ascii_case("P")).unwrap_or(false)) {
        Mix::Subtractive
    } else {
        Mix::Additive
    };
    let mut defs: HashMap<String, AttrDef> = HashMap::new();
    for a in &attributes {
        let Some(id) = a.attribute("ID").filter(|s| !s.is_empty()) else { continue };
        let aname = a.attribute("Name").unwrap_or(id);
        let group = a.attribute("Group").unwrap_or("");
        let attr = avo_attr(id, aname, group, mix);
        let mut ranges: Vec<Range> = Vec::new();
        for f in a.children().filter(|n| n.has_tag_name("Function")) {
            let fname = f.attribute("Name").unwrap_or("").trim();
            let Some((from, to)) = f.attribute("Dmx").and_then(dmx_range) else { continue };
            if fname.is_empty() || ranges.iter().any(|r| r.from == from && r.to == to) {
                continue; // Avolites wiederholt Funktionen für Bedingungen – nur die erste übernehmen
            }
            ranges.push(Range { from, to, flags: 0, name: fname.to_string() });
        }
        let ranges = if ranges.len() <= 1 { None } else { clean_ranges(ranges) };
        defs.entry(id.to_string()).or_insert(AttrDef { attr, ranges });
    }

    let mut warnings = Vec::new();
    let mut modes = Vec::new();
    for m in root.children().filter(|n| n.has_tag_name("Mode")) {
        let mname = m.attribute("Name").unwrap_or("Mode").trim().to_string();
        // (Offsets, Attribut-ID); Offsets 0- oder 1-basiert
        let mut entries: Vec<(Vec<u64>, String)> = Vec::new();
        for inc in m.descendants().filter(|n| n.has_tag_name("Include")) {
            for a in inc.children().filter(|n| n.has_tag_name("Attribute")) {
                let Some(off) = a.attribute("ChannelOffset").filter(|s| !s.trim().is_empty()) else { continue }; // Bedingung, kein Kanal
                let offs: Vec<u64> = off.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if offs.is_empty() {
                    continue;
                }
                entries.push((offs, a.attribute("ID").unwrap_or("").to_string()));
            }
        }
        if entries.is_empty() {
            warnings.push(crate::tr!("Mode '{mname}' ohne Kanäle – übersprungen", "Mode '{mname}' without channels – skipped"));
            continue;
        }
        let zero_based = entries.iter().any(|(o, _)| o.contains(&0));
        let shift = if zero_based { 1 } else { 0 };
        let mut slots = BTreeMap::new();
        let mut unknown = Vec::new();
        for (offs, id) in &entries {
            let (attr, ranges) = match defs.get(id) {
                Some(d) => (d.attr.clone(), d.ranges.clone()),
                None => {
                    unknown.push(id.clone());
                    (String::new(), None)
                }
            };
            for (i, o) in offs.iter().enumerate().take(4) {
                let addr = (*o + shift) as usize;
                let ch = Channel { attr: attr.clone(), byte: i as u16, ranges: if i == 0 { ranges.clone() } else { None } };
                if slots.insert(addr, ch).is_some() {
                    warnings.push(crate::tr!("Mode '{mname}': Adresse {addr} doppelt belegt", "Mode '{mname}': address {addr} used twice"));
                }
            }
        }
        if !unknown.is_empty() {
            warnings.push(format!("Mode '{mname}': unbekannte Attribute {}", unknown.join(", ")));
        }
        match build_mode(mname.clone(), slots) {
            Some(mo) => modes.push(mo),
            None => warnings.push(crate::tr!("Mode '{mname}' übersprungen (leer oder > 512 Kanäle)", "Mode '{mname}' skipped (empty or > 512 channels)")),
        }
    }
    if modes.is_empty() {
        return Err(crate::tr!("Keine verwendbaren Modes", "No usable modes"));
    }
    Ok(Converted { manufacturer, fixture: Fixture { name, rdm_manufacturer: 0, rdm_model: 0, modes, origin: Origin::Avo }, warnings })
}

/// Eintrag im Avolites-Index (nur Metadaten, die Datei wird beim Import gelesen)
#[derive(Serialize, Deserialize, Clone)]
pub struct IndexEntry {
    pub path: String,
    pub manufacturer: String,
    pub name: String,
    pub modes: Vec<(String, usize)>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Index {
    pub folder: String,
    pub created: String,
    pub entries: Vec<IndexEntry>,
    pub errors: usize,
}

/// Durchsucht einen Ordner rekursiv nach .d4-Dateien und baut den Index (mehrere Threads)
pub fn build_index(folder: &str) -> Result<Index, String> {
    let mut files = Vec::new();
    let mut stack = vec![std::path::PathBuf::from(folder)];
    while let Some(d) = stack.pop() {
        let rd = std::fs::read_dir(&d).map_err(|e| crate::tr!("Ordner nicht lesbar ({}): {e}", "Folder not readable ({}): {e}", d.display()))?;
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().map(|x| x.eq_ignore_ascii_case("d4")).unwrap_or(false) {
                files.push(p);
            }
        }
    }
    if files.is_empty() {
        return Err(crate::tr!("Keine .d4-Dateien gefunden. Bitte den Ordner mit der entpackten Titan Fixture Library wählen.", "No .d4 files found. Please choose the folder with the extracted Titan Fixture Library."));
    }
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 8);
    let chunk = files.len().div_ceil(threads);
    let results: Vec<(Vec<IndexEntry>, usize)> = std::thread::scope(|s| {
        files
            .chunks(chunk)
            .map(|part| {
                s.spawn(move || {
                    let mut ok = Vec::new();
                    let mut err = 0;
                    for p in part {
                        let txt = match std::fs::read(p) {
                            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
                            Err(_) => {
                                err += 1;
                                continue;
                            }
                        };
                        match import_xml(&txt) {
                            Ok(c) => ok.push(IndexEntry {
                                path: p.to_string_lossy().into_owned(),
                                manufacturer: c.manufacturer,
                                name: c.fixture.name,
                                modes: c.fixture.modes.iter().map(|m| (m.name.clone(), m.channels.len())).collect(),
                            }),
                            Err(_) => err += 1,
                        }
                    }
                    (ok, err)
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap_or_default())
            .collect()
    });
    let mut entries = Vec::new();
    let mut errors = 0;
    for (e, n) in results {
        entries.extend(e);
        errors += n;
    }
    entries.sort_by(|a, b| (a.manufacturer.to_lowercase(), a.name.to_lowercase()).cmp(&(b.manufacturer.to_lowercase(), b.name.to_lowercase())));
    Ok(Index { folder: folder.to_string(), created: crate::workspace::today(), entries, errors })
}
