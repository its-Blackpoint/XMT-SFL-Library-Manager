//! Import von grandMA2-Fixture-Types (XML-Export aus grandMA2 / onPC, BETA).
//! Eine Datei enthält einen Fixture-Type in einem Mode. Gleichnamige Fixtures mehrerer
//! Dateien werden beim Import zu einem Fixture mit mehreren Modes zusammengeführt.
//! Die Feldnamen werden tolerant gelesen, da keine offizielle Schema-Doku vorliegt.

use super::classify::*;
use crate::model::*;
use std::collections::{BTreeMap, HashMap};

pub struct Converted {
    pub manufacturer: String,
    pub fixture: Fixture,
    pub warnings: Vec<String>,
}

fn attr_any<'a>(n: roxmltree::Node<'a, '_>, names: &[&str]) -> Option<&'a str> {
    names.iter().find_map(|k| n.attribute(*k))
}

/// DMX-Wert lesen: "128", "32768" oder "128/1"
fn dmx(v: &str) -> Option<(u64, Option<u32>)> {
    let v = v.trim();
    if let Some((a, b)) = v.split_once('/') {
        return Some((a.trim().parse::<f64>().ok()? as u64, b.trim().parse().ok()));
    }
    Some((v.parse::<f64>().ok()? as u64, None))
}

fn to8(v: (u64, Option<u32>), bytes: u32) -> u8 {
    let shift = match v.1 {
        Some(b) => 8 * b.saturating_sub(1),
        None if v.0 > 255 => 8 * bytes.saturating_sub(1),
        None => 0,
    };
    (v.0 >> shift).min(255) as u8
}

fn ma_attr(attr: &str, hints: &str, mix: Mix) -> String {
    let a = attr.to_uppercase();
    let h = hints.to_lowercase();
    let color = |n: u8| -> &'static str {
        for (w, c) in [("cyan", "cyan"), ("magenta", "magenta"), ("yellow", "yellow"), ("red", "red"), ("green", "green"), ("blue", "blue"), ("white", "white"), ("amber", "amber"), ("uv", "uv"), ("lime", "lime")] {
            if h.contains(w) {
                return color_attr(c, mix).unwrap_or("Color1");
            }
        }
        match n {
            1 => "ColorAdd_R",
            2 => "ColorAdd_G",
            3 => "ColorAdd_B",
            4 => "ColorAdd_W",
            _ => "ColorAdd_A",
        }
    };
    let direct = match a.as_str() {
        "" | "DUMMY" | "NOFEATURE" => "",
        "DIM" | "DIMMER" | "INTENSITY" => "Dimmer",
        "PAN" => "Pan",
        "TILT" => "Tilt",
        "POSITIONMSPEED" | "PANTILTSPEED" | "PAN_TILT_SPEED" => "PositionMSpeed",
        "SHUTTER" | "STROBE" | "STROBE_RATIO" => "Shutter1",
        "IRIS" => "Iris",
        "FOCUS" | "FOCUS1" => "Focus1",
        "ZOOM" => "Zoom",
        "FROST" | "FROST1" => "Frost1",
        "PRISMA1" | "PRISM1" => "Prism1",
        "PRISMA1_POS" | "PRISMA1_ROT" | "PRISM1_POS" => "Prism1PosRotate",
        "PRISMA2" | "PRISM2" => "Prism2",
        "GOBO1" => "Gobo1",
        "GOBO1_POS" | "GOBO1_ROT" => "Gobo1PosRotate",
        "GOBO2" => "Gobo2",
        "GOBO2_POS" | "GOBO2_ROT" => "Gobo2PosRotate",
        "GOBO3" => "Gobo3",
        "COLOR1" => "Color1",
        "COLOR2" => "Color2",
        "COLOR3" => "Color3",
        "CTO" => "CTO",
        "CTC" => "CTC",
        "CTB" => "CTB",
        "HUE" => "HSB_Hue",
        "SATURATION" => "HSB_Saturation",
        "COLORMIXER" | "COLORMACRO" | "COLORMACRO1" => "ColorMacro1",
        "COLORRGB1" => color(1),
        "COLORRGB2" => color(2),
        "COLORRGB3" => color(3),
        "COLORRGB4" => color(4),
        "COLORRGB5" => color(5),
        "EFFECTMACROS" | "EFFECT" | "EFFECT1" | "FX" => "Effects1",
        "EFFECTSPEED" | "EFFECTRATE" => "Effects1Rate",
        "CONTROL" | "CONTROL1" | "LAMPCONTROL" => if h.contains("reset") { "FixtureGlobalReset" } else if h.contains("lamp") { "LampControl" } else { "Control1" },
        _ => return by_name(&format!("{attr} {hints}"), mix).0.to_string(),
    };
    direct.to_string()
}

pub fn import_xml(xml: &str) -> Result<Converted, String> {
    let doc = parse_xml(xml)?;
    let ft = doc
        .descendants()
        .find(|n| n.has_tag_name("FixtureType"))
        .ok_or_else(|| crate::tr!("Kein grandMA2-FixtureType gefunden (Element FixtureType fehlt)", "No grandMA2 fixture type found (element FixtureType missing)"))?;
    let child_text = |tag: &str| ft.children().find(|n| n.has_tag_name(tag)).and_then(|n| n.text()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let name = ft.attribute("name").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).or_else(|| child_text("short_name")).ok_or_else(|| crate::tr!("Fixture-Name fehlt", "Fixture name missing"))?;
    let manufacturer = child_text("manufacturer").or_else(|| child_text("short_manufacturer")).unwrap_or_else(|| "Unknown".into());
    let mode_name = ft.attribute("mode").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Mode 1".into());
    let mix = Mix::Subtractive;

    // Module nach Index
    let mut modules: HashMap<String, roxmltree::Node> = HashMap::new();
    for m in ft.descendants().filter(|n| n.has_tag_name("Module")) {
        modules.insert(m.attribute("index").unwrap_or("0").to_string(), m);
    }
    if modules.is_empty() {
        return Err(crate::tr!("Keine Module/Kanäle im Fixture-Type", "No modules/channels in fixture type"));
    }
    // Instanzen (Multi-Instance-Fixtures): Modul + DMX-Offset
    let mut instances: Vec<(String, u64)> = ft
        .descendants()
        .filter(|n| n.has_tag_name("Instance"))
        .map(|i| {
            let module = attr_any(i, &["module_index", "module"]).unwrap_or("0").to_string();
            let off = attr_any(i, &["patch", "offset", "dmx_offset"]).and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(1);
            (module, off.max(1) - 1)
        })
        .collect();
    if instances.is_empty() {
        let mut idx: Vec<&String> = modules.keys().collect();
        idx.sort();
        instances = idx.into_iter().map(|k| (k.clone(), 0)).collect();
    }

    let mut warnings = Vec::new();
    let mut slots: BTreeMap<usize, Channel> = BTreeMap::new();
    let mut numberer = Numberer::new();
    for (module, offset) in instances {
        let Some(m) = modules.get(&module) else {
            warnings.push(crate::tr!("Instanz verweist auf unbekanntes Modul {module}", "Instance refers to unknown module {module}"));
            continue;
        };
        for ct in m.children().filter(|n| n.has_tag_name("ChannelType")) {
            let attr_raw = ct.attribute("attribute").unwrap_or("");
            let funcs: Vec<_> = ct.children().filter(|n| n.has_tag_name("ChannelFunction")).collect();
            let hints: String = funcs
                .iter()
                .flat_map(|f| [f.attribute("subattribute"), f.attribute("attribute"), f.attribute("name")])
                .flatten()
                .collect::<Vec<_>>()
                .join(" ");
            let base = ma_attr(attr_raw, &format!("{} {hints}", ct.attribute("feature").unwrap_or("")), mix);
            let addrs: Vec<u64> = ["coarse", "fine", "ultra", "uber"]
                .iter()
                .filter_map(|k| ct.attribute(*k).and_then(|v| v.trim().parse::<u64>().ok()))
                .filter(|v| *v > 0)
                .collect();
            if addrs.is_empty() {
                continue; // virtueller Kanal ohne DMX
            }
            let bytes = addrs.len() as u32;

            // Ranges aus ChannelSets, sonst aus ChannelFunctions mit Namen
            let mut ranges = Vec::new();
            for f in &funcs {
                let fname = attr_any(*f, &["name", "subattribute"]).unwrap_or("").to_string();
                let fr = attr_any(*f, &["min_dmx_at", "from_dmx", "dmx_from", "dmxfrom"]).and_then(dmx);
                let to = attr_any(*f, &["max_dmx_at", "to_dmx", "dmx_to", "dmxto"]).and_then(dmx);
                let sets: Vec<_> = f.children().filter(|n| n.has_tag_name("ChannelSet")).collect();
                let mut any_set = false;
                for cs in &sets {
                    let n = cs.attribute("name").unwrap_or("").to_string();
                    let a = attr_any(*cs, &["from_dmx", "min_dmx_at", "dmx_from", "from"]).and_then(dmx);
                    let b = attr_any(*cs, &["to_dmx", "max_dmx_at", "dmx_to", "to"]).and_then(dmx);
                    if let (Some(a), Some(b)) = (a, b) {
                        ranges.push(Range { from: to8(a, bytes), to: to8(b, bytes), flags: 0, name: n });
                        any_set = true;
                    }
                }
                if !any_set {
                    if let (Some(a), Some(b)) = (fr, to) {
                        let (lo, hi) = if to8(a, bytes) <= to8(b, bytes) { (to8(a, bytes), to8(b, bytes)) } else { (to8(b, bytes), to8(a, bytes)) };
                        ranges.push(Range { from: lo, to: hi, flags: 0, name: fname });
                    }
                }
            }
            let ranges = if ranges.len() <= 1 { None } else { clean_ranges(ranges) };
            let attr = if base.is_empty() { String::new() } else { numberer.coarse(&base) };
            for (i, a) in addrs.iter().enumerate() {
                let addr = (offset + a) as usize;
                let ch = Channel { attr: attr.clone(), byte: i as u16, ranges: if i == 0 { ranges.clone() } else { None } };
                if slots.insert(addr, ch).is_some() {
                    warnings.push(crate::tr!("Adresse {addr} doppelt belegt", "Address {addr} used twice"));
                }
            }
        }
    }
    let mode = build_mode(mode_name.clone(), slots).ok_or_else(|| crate::tr!("Keine DMX-Kanäle gefunden oder mehr als 512 Kanäle", "No DMX channels found or more than 512 channels"))?;
    Ok(Converted {
        manufacturer,
        fixture: Fixture { name, rdm_manufacturer: 0, rdm_model: 0, modes: vec![mode], origin: Origin::Ma2 },
        warnings,
    })
}
