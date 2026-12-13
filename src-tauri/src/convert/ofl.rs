//! Import von Open-Fixture-Library-Definitionen (JSON, https://open-fixture-library.org).
//! Unterstützt Fine-Aliase, Switch-Kanäle (Standardziel), Template-Kanäle und Matrix-Inserts.

use super::classify::*;
use crate::model::*;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

pub struct Converted {
    pub manufacturer: String,
    pub fixture: Fixture,
    pub warnings: Vec<String>,
}

fn s(v: &Value) -> String {
    match v {
        Value::String(x) => x.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

/// Natürliche Sortierung wie `localeCompare(..., {numeric: true})` (vereinfacht)
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ai.peek().filter(|c| c.is_ascii_digit()) {
                    na.push(*c);
                    ai.next();
                }
                let mut nb = String::new();
                while let Some(c) = bi.peek().filter(|c| c.is_ascii_digit()) {
                    nb.push(*c);
                    bi.next();
                }
                let o = na.parse::<u64>().unwrap_or(0).cmp(&nb.parse::<u64>().unwrap_or(0));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                let o = x.to_lowercase().cmp(y.to_lowercase());
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
                ai.next();
                bi.next();
            }
        }
    }
}

struct Matrix {
    /// Pixel-Key → Position (x, y, z), 1-basiert
    positions: Vec<(String, [i64; 3])>,
    groups: Vec<String>,
}

impl Matrix {
    fn parse(m: &Value) -> Option<Matrix> {
        let mut positions = Vec::new();
        if let Some(pk) = m.get("pixelKeys").and_then(|v| v.as_array()) {
            for (z, zs) in pk.iter().enumerate() {
                for (y, ys) in zs.as_array()?.iter().enumerate() {
                    for (x, k) in ys.as_array()?.iter().enumerate() {
                        if let Some(k) = k.as_str() {
                            positions.push((k.to_string(), [x as i64 + 1, y as i64 + 1, z as i64 + 1]));
                        }
                    }
                }
            }
        } else if let Some(pc) = m.get("pixelCount").and_then(|v| v.as_array()) {
            let c: Vec<i64> = pc.iter().map(|v| v.as_i64().unwrap_or(1)).collect();
            let (cx, cy, cz) = (c.first().copied().unwrap_or(1), c.get(1).copied().unwrap_or(1), c.get(2).copied().unwrap_or(1));
            let axes: Vec<char> = [('X', cx), ('Y', cy), ('Z', cz)].iter().filter(|(_, n)| *n > 1).map(|(a, _)| *a).collect();
            for z in 1..=cz {
                for y in 1..=cy {
                    for x in 1..=cx {
                        let key = match axes.len() {
                            0 | 1 => x.max(y).max(z).to_string(),
                            2 => {
                                let first = if axes.contains(&'X') { x } else { y };
                                let last = if axes.contains(&'Y') { y } else { z };
                                format!("({first}, {last})")
                            }
                            _ => format!("({x}, {y}, {z})"),
                        };
                        positions.push((key, [x, y, z]));
                    }
                }
            }
        } else {
            return None;
        }
        let groups = m
            .get("pixelGroups")
            .and_then(|g| g.as_object())
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default();
        Some(Matrix { positions, groups })
    }
    fn keys_abc(&self) -> Vec<String> {
        let mut k: Vec<String> = self.positions.iter().map(|(k, _)| k.clone()).collect();
        k.sort_by(|a, b| natural_cmp(a, b));
        k
    }
    fn keys_by_order(&self, order: &str) -> Vec<String> {
        let idx = |c: char| match c {
            'X' => 0,
            'Y' => 1,
            _ => 2,
        };
        let o: Vec<usize> = order.chars().map(idx).collect();
        if o.len() != 3 {
            return self.keys_abc();
        }
        let pos: HashMap<&String, [i64; 3]> = self.positions.iter().map(|(k, p)| (k, *p)).collect();
        let mut k = self.keys_abc();
        k.sort_by(|a, b| {
            let (pa, pb) = (pos[a], pos[b]);
            pa[o[2]].cmp(&pb[o[2]]).then(pa[o[1]].cmp(&pb[o[1]])).then(pa[o[0]].cmp(&pb[o[0]]))
        });
        k
    }
    fn all_keys(&self) -> Vec<String> {
        let mut k = self.keys_abc();
        k.extend(self.groups.iter().cloned());
        k
    }
}

fn humanize(t: &str) -> String {
    let mut out = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && c.is_uppercase() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Bezeichnung einer Capability für die Range-Liste
fn cap_name(cap: &Value, wheels: &Value, channel_name: &str) -> String {
    let typ = cap.get("type").map(s).unwrap_or_default();
    let comment = cap.get("comment").map(s).unwrap_or_default();
    let base = match typ.as_str() {
        "ShutterStrobe" => {
            let eff = cap.get("shutterEffect").map(s).unwrap_or_default();
            let mut t = humanize(&eff);
            if cap.get("randomTiming").and_then(|v| v.as_bool()).unwrap_or(false) {
                t.push_str(" random");
            }
            t
        }
        "WheelSlot" | "WheelShake" => {
            let wheel = cap.get("wheel").map(s).filter(|w| !w.is_empty()).unwrap_or_else(|| channel_name.to_string());
            let slots = wheels.get(&wheel).and_then(|w| w.get("slots")).and_then(|v| v.as_array());
            let slot_name = |n: f64| -> String {
                let i = n.floor() as usize;
                let get = |i: usize| {
                    slots
                        .and_then(|a| a.get(i.wrapping_sub(1)))
                        .map(|sl| {
                            let name = sl.get("name").map(s).unwrap_or_default();
                            if name.is_empty() { humanize(&sl.get("type").map(s).unwrap_or_default()) } else { name }
                        })
                        .unwrap_or_else(|| format!("Slot {i}"))
                };
                if (n - n.floor()).abs() > 0.01 { format!("{} / {}", get(i), get(i + 1)) } else { get(i) }
            };
            let t = if let Some(n) = cap.get("slotNumber").and_then(|v| v.as_f64()) {
                slot_name(n)
            } else if let (Some(a), Some(b)) = (cap.get("slotNumberStart").and_then(|v| v.as_f64()), cap.get("slotNumberEnd").and_then(|v| v.as_f64())) {
                format!("{} → {}", slot_name(a), slot_name(b))
            } else {
                humanize(&typ)
            };
            if typ == "WheelShake" { format!("{t} shake") } else { t }
        }
        "Effect" => {
            let n = cap.get("effectName").or_else(|| cap.get("effectPreset")).map(s).unwrap_or_default();
            if n.is_empty() { "Effect".into() } else { n }
        }
        "ColorPreset" => "Color preset".into(),
        "NoFunction" => "No function".into(),
        "Generic" => String::new(),
        _ => humanize(&typ),
    };
    // Zusatzwerte: xyzStart/xyzEnd oder Einzelwerte wie speed, angle
    let mut extra = String::new();
    if let Some(o) = cap.as_object() {
        for (k, v) in o {
            if let Some(stem) = k.strip_suffix("Start") {
                if stem == "slotNumber" {
                    continue;
                }
                if let Some(e) = o.get(&format!("{stem}End")) {
                    extra = format!("{} → {}", s(v), s(e));
                    break;
                }
            }
        }
        if extra.is_empty() {
            for k in ["speed", "angle", "colorTemperature", "duration", "parameter", "time", "brightness"] {
                if let Some(v) = o.get(k) {
                    extra = s(v);
                    break;
                }
            }
        }
    }
    let mut name = base;
    if !extra.is_empty() && !matches!(typ.as_str(), "WheelSlot" | "WheelShake") {
        name = if name.is_empty() { extra } else { format!("{name} {extra}") };
    }
    if !comment.is_empty() {
        name = if name.is_empty() { comment } else { format!("{name} ({comment})") };
    }
    if name.is_empty() {
        name = channel_name.to_string();
    }
    name
}

fn wheel_attr(wheel: &str, kind: &str, mix: Mix) -> String {
    let w = wheel.to_lowercase();
    let n = w.chars().find(|c| c.is_ascii_digit()).map(|c| c.to_string()).unwrap_or_else(|| "1".into());
    let family = if w.contains("gobo") {
        "Gobo"
    } else if w.contains("prism") {
        "Prism"
    } else if w.contains("anim") {
        "AnimationWheel"
    } else if w.contains("colo") {
        "Color"
    } else {
        // Name des Kanals entscheidet
        return by_name(wheel, mix).0.to_string();
    };
    match (family, kind) {
        ("Color", "spin") => format!("Color{n}WheelSpin"),
        ("Color", _) => format!("Color{n}"),
        ("Prism", "rot") | ("Prism", "spin") => "Prism1PosRotate".into(),
        ("Prism", _) => "Prism1".into(),
        ("AnimationWheel", _) => format!("AnimationWheel{n}"),
        (_, "rot") => format!("Gobo{n}PosRotate"),
        (_, "spin") => format!("Gobo{n}WheelSpin"),
        _ => format!("Gobo{n}"),
    }
}

fn caps_of(ch: &Value) -> Vec<&Value> {
    if let Some(c) = ch.get("capability") {
        vec![c]
    } else {
        ch.get("capabilities").and_then(|v| v.as_array()).map(|a| a.iter().collect()).unwrap_or_default()
    }
}

/// GDTF-Attribut für einen OFL-Kanal
fn channel_attr(key: &str, ch: &Value, mix: Mix) -> String {
    let name = ch.get("name").map(s).filter(|n| !n.is_empty()).unwrap_or_else(|| key.to_string());
    let caps = caps_of(ch);
    // Massgebend ist die Capability mit dem grössten DMX-Bereich (ohne "NoFunction")
    let span = |c: &Value| {
        c.get("dmxRange")
            .and_then(|r| r.as_array())
            .and_then(|r| Some(r.get(1)?.as_u64()? as i64 - r.first()?.as_u64()? as i64))
            .unwrap_or(i64::MAX)
    };
    // Rad-Kanäle mit Slots bleiben Rad-Kanäle (Color1, Gobo1), auch wenn die Rotation mehr DMX-Bereich hat
    let slot = caps.iter().find(|c| c.get("type").map(s).as_deref() == Some("WheelSlot"));
    let Some(cap) = slot.or_else(|| {
        caps.iter()
            .filter(|c| c.get("type").map(s).as_deref() != Some("NoFunction"))
            .max_by_key(|c| span(c))
    }) else {
        return "Dummy".into();
    };
    let typ = cap.get("type").map(s).unwrap_or_default();
    let by = by_name(&name, mix).0;
    let wheel = || cap.get("wheel").map(s).filter(|w| !w.is_empty()).unwrap_or_else(|| name.clone());
    let a: String = match typ.as_str() {
        "Intensity" => "Dimmer".into(),
        "ColorIntensity" => cap.get("color").map(s).and_then(|c| color_attr(&c, mix)).unwrap_or(by).into(),
        "ColorPreset" => if by.starts_with("Color") && by != "Color1" { by.into() } else { "ColorMacro1".into() },
        "ColorTemperature" => if by == "CTO" || by == "CTB" { by.into() } else { "CTC".into() },
        "ShutterStrobe" => "Shutter1".into(),
        "StrobeSpeed" => "StrobeRate".into(),
        "StrobeDuration" => "StrobeDuration".into(),
        "Pan" => "Pan".into(),
        "PanContinuous" => "PanRotate".into(),
        "Tilt" => "Tilt".into(),
        "TiltContinuous" => "TiltRotate".into(),
        "PanTiltSpeed" => "PositionMSpeed".into(),
        "WheelSlot" | "WheelShake" => wheel_attr(&wheel(), "slot", mix),
        "WheelSlotRotation" => wheel_attr(&wheel(), "rot", mix),
        "WheelRotation" => wheel_attr(&wheel(), "spin", mix),
        "Zoom" | "BeamAngle" => "Zoom".into(),
        "Focus" => "Focus1".into(),
        "Iris" | "IrisEffect" => "Iris".into(),
        "Frost" | "FrostEffect" => "Frost1".into(),
        "Prism" => "Prism1".into(),
        "PrismRotation" => "Prism1PosRotate".into(),
        "BladeInsertion" => "Blade1A".into(),
        "BladeRotation" => "Blade1Rot".into(),
        "BladeSystemRotation" => "ShaperRot".into(),
        "Effect" => "Effects1".into(),
        "EffectSpeed" => "Effects1Rate".into(),
        "EffectDuration" => "Effects1Fade".into(),
        "EffectParameter" => "Effects1Adjust1".into(),
        "SoundSensitivity" => "Function".into(),
        "Speed" => if by == "PositionMSpeed" || by == "Effects1Rate" { by.into() } else { "GlobalMSpeed".into() },
        "Time" => if by == "Function" { "Effects1Fade".into() } else { by.into() },
        "Rotation" => if by.contains("Rotate") || by.starts_with("Gobo") || by.starts_with("Prism") { by.into() } else { "Effects1PosRotate".into() },
        "Fog" | "FogOutput" | "FogType" => if by == "Haze" { "Haze".into() } else { "Fog".into() },
        "Maintenance" => match by {
            "FixtureGlobalReset" | "LampControl" | "Fans" | "DimmerCurve" | "DimmerMode" => by.into(),
            _ => "Control1".into(),
        },
        "BeamPosition" => "Effects1".into(),
        _ => by.into(),
    };
    a
}

fn ranges_of(ch: &Value, wheels: &Value, channel_name: &str, bytes: u32) -> Option<Vec<Range>> {
    let caps = caps_of(ch);
    if caps.len() <= 1 {
        return None;
    }
    let res_bytes = match ch.get("dmxValueResolution").map(s).as_deref() {
        Some("8bit") => 1,
        Some("16bit") => 2,
        Some("24bit") => 3,
        _ => bytes,
    };
    let shift = 8 * (res_bytes.max(1) - 1);
    let r = caps
        .iter()
        .filter_map(|c| {
            let dr = c.get("dmxRange")?.as_array()?;
            let a = dr.first()?.as_u64()? >> shift;
            let b = dr.get(1)?.as_u64()? >> shift;
            Some(Range { from: a.min(255) as u8, to: b.min(255) as u8, flags: 0, name: cap_name(c, wheels, channel_name) })
        })
        .collect();
    clean_ranges(r)
}

struct Resolved<'a> {
    key: String,
    def: &'a Value,
    byte: u16,
    /// Anzahl Bytes des Kanals (1 + Fine-Aliase)
    bytes: u32,
}

pub fn import_json(json: &str, manufacturer: &str, rdm_manufacturer: u16) -> Result<Converted, String> {
    let d: Value = serde_json::from_str(json).map_err(|e| crate::tr!("JSON-Fehler: {e}", "JSON error: {e}"))?;
    import_value(&d, manufacturer, rdm_manufacturer)
}

pub fn import_value(d: &Value, manufacturer: &str, rdm_manufacturer: u16) -> Result<Converted, String> {
    let name = d.get("name").map(s).filter(|n| !n.is_empty()).ok_or("Kein Fixture-Name")?;
    let cats: Vec<String> = d.get("categories").and_then(|v| v.as_array()).map(|a| a.iter().map(s).collect()).unwrap_or_default();
    let mix = if cats.iter().any(|c| c == "Moving Head" || c == "Scanner") { Mix::Subtractive } else { Mix::Additive };
    let wheels = d.get("wheels").cloned().unwrap_or(Value::Null);
    let matrix = d.get("matrix").and_then(Matrix::parse);
    let empty = serde_json::Map::new();
    let avail = d.get("availableChannels").and_then(|v| v.as_object()).unwrap_or(&empty);
    let templates = d.get("templateChannels").and_then(|v| v.as_object()).unwrap_or(&empty);

    // Alle Kanalschlüssel auflösen (inkl. Fine-Aliase und Templates)
    fn add<'a>(map: &mut HashMap<String, Resolved<'a>>, key: String, def: &'a Value, aliases: Vec<String>) {
        let bytes = 1 + aliases.len() as u32;
        for (i, a) in aliases.into_iter().enumerate() {
            map.insert(a, Resolved { key: key.clone(), def, byte: i as u16 + 1, bytes });
        }
        map.insert(key.clone(), Resolved { key, def, byte: 0, bytes });
    }
    let mut map: HashMap<String, Resolved> = HashMap::new();
    for (k, v) in avail {
        let al = v.get("fineChannelAliases").and_then(|a| a.as_array()).map(|a| a.iter().map(s).collect()).unwrap_or_default();
        add(&mut map, k.clone(), v, al);
    }
    if let Some(m) = &matrix {
        for pk in m.all_keys() {
            for (k, v) in templates {
                let key = k.replace("$pixelKey", &pk);
                let al = v
                    .get("fineChannelAliases")
                    .and_then(|a| a.as_array())
                    .map(|a| a.iter().map(|x| s(x).replace("$pixelKey", &pk)).collect())
                    .unwrap_or_default();
                add(&mut map, key, v, al);
            }
        }
    }
    // Switch-Kanäle: Alias → Standardziel (erste Capability, die den Alias nennt)
    let mut switches: HashMap<String, String> = HashMap::new();
    for (k, r) in map.iter() {
        if r.byte != 0 {
            continue;
        }
        let _ = k;
        for c in caps_of(r.def) {
            if let Some(sw) = c.get("switchChannels").and_then(|v| v.as_object()) {
                for (alias, target) in sw {
                    switches.entry(alias.clone()).or_insert_with(|| s(target));
                }
            }
        }
    }

    let resolve = |k: &str| -> Option<&Resolved> {
        map.get(k).or_else(|| switches.get(k).and_then(|t| map.get(t)))
    };

    let mut warnings = Vec::new();
    let mut modes = Vec::new();
    for m in d.get("modes").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        let mname = m.get("name").map(s).unwrap_or_else(|| "Mode".into());
        // Kanalschlüssel-Liste (Matrix-Inserts expandieren)
        let mut keys: Vec<Option<String>> = Vec::new();
        let mut skip = false;
        for c in m.get("channels").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
            match &c {
                Value::Null => keys.push(None),
                Value::String(k) => keys.push(Some(k.clone())),
                Value::Object(o) if o.get("insert").map(s).as_deref() == Some("matrixChannels") => {
                    let Some(mx) = &matrix else {
                        skip = true;
                        break;
                    };
                    let pks: Vec<String> = match o.get("repeatFor") {
                        Some(Value::Array(a)) => a.iter().map(s).collect(),
                        Some(Value::String(r)) if r == "eachPixelABC" => mx.keys_abc(),
                        Some(Value::String(r)) if r == "eachPixelGroup" => mx.groups.clone(),
                        Some(Value::String(r)) if r.starts_with("eachPixel") => mx.keys_by_order(&r["eachPixel".len()..]),
                        _ => {
                            skip = true;
                            break;
                        }
                    };
                    let tmpl: Vec<Option<String>> = o.get("templateChannels").and_then(|v| v.as_array()).map(|a| a.iter().map(|x| if x.is_null() { None } else { Some(s(x)) }).collect()).unwrap_or_default();
                    let per_pixel = o.get("channelOrder").map(s).as_deref() != Some("perChannel");
                    if per_pixel {
                        for pk in &pks {
                            for t in &tmpl {
                                keys.push(t.as_ref().map(|t| t.replace("$pixelKey", pk)));
                            }
                        }
                    } else {
                        for t in &tmpl {
                            for pk in &pks {
                                keys.push(t.as_ref().map(|t| t.replace("$pixelKey", pk)));
                            }
                        }
                    }
                }
                _ => {
                    skip = true;
                    break;
                }
            }
        }
        if skip {
            warnings.push(crate::tr!("Mode '{mname}' übersprungen (nicht unterstützte Matrix-Definition)", "Mode '{mname}' skipped (unsupported matrix definition)"));
            continue;
        }
        let mut slots = BTreeMap::new();
        let mut numberer = Numberer::new();
        let mut last_coarse: HashMap<String, String> = HashMap::new();
        let mut attr_cache: HashMap<String, String> = HashMap::new();
        let mut missing = Vec::new();
        for (i, k) in keys.iter().enumerate() {
            let addr = i + 1;
            let Some(k) = k else {
                slots.insert(addr, Channel { attr: String::new(), byte: 0, ranges: None });
                continue;
            };
            let Some(r) = resolve(k) else {
                missing.push(k.clone());
                continue;
            };
            let base_attr = attr_cache.entry(r.key.clone()).or_insert_with(|| channel_attr(&r.key, r.def, mix)).clone();
            let attr = if base_attr.is_empty() || base_attr == "Dummy" {
                base_attr.clone()
            } else if r.byte == 0 {
                let a = numberer.coarse(&base_attr);
                last_coarse.insert(r.key.clone(), a.clone());
                a
            } else {
                last_coarse.get(&r.key).cloned().unwrap_or(base_attr.clone())
            };
            let cname = r.def.get("name").map(s).filter(|n| !n.is_empty()).unwrap_or_else(|| r.key.clone());
            let ranges = if r.byte == 0 { ranges_of(r.def, &wheels, &cname, r.bytes) } else { None };
            slots.insert(addr, Channel { attr, byte: r.byte.min(3), ranges });
        }
        if !missing.is_empty() {
            warnings.push(crate::tr!("Mode '{mname}': unbekannte Kanäle {}", "Mode '{mname}': unknown channels {}", missing.join(", ")));
        }
        match build_mode(mname.clone(), slots) {
            Some(mut mo) => {
                mo.personality = m.get("rdmPersonalityIndex").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
                modes.push(mo)
            }
            None => warnings.push(crate::tr!("Mode '{mname}' übersprungen (leer oder > 512 Kanäle)", "Mode '{mname}' skipped (empty or > 512 channels)")),
        }
    }
    if modes.is_empty() {
        return Err(crate::tr!("Keine verwendbaren Modes", "No usable modes"));
    }
    let rdm_model = d.get("rdm").and_then(|r| r.get("modelId")).and_then(|v| v.as_u64()).unwrap_or(0) as u16;
    Ok(Converted {
        manufacturer: manufacturer.to_string(),
        fixture: Fixture { name, rdm_manufacturer: if rdm_model != 0 { rdm_manufacturer } else { 0 }, rdm_model, modes, origin: Origin::Ofl },
        warnings,
    })
}
