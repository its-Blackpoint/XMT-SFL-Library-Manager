//! Import von QLC+-Fixture-Definitionen (.qxf, XML).

use super::classify::*;
use crate::model::*;
use std::collections::{BTreeMap, HashMap};

pub struct Converted {
    pub manufacturer: String,
    pub fixture: Fixture,
    pub warnings: Vec<String>,
}

/// QLC+-Kanal-Preset → (GDTF-Attribut, Fine-Byte)
fn preset_attr(p: &str, mix: Mix) -> Option<(&'static str, bool)> {
    let fine = p.ends_with("Fine");
    let base = p.trim_end_matches("Fine");
    let a = match base {
        "IntensityDimmer" | "IntensityMasterDimmer" | "IntensityValue" | "IntensityLightness" => "Dimmer",
        "IntensityRed" => "ColorAdd_R",
        "IntensityGreen" => "ColorAdd_G",
        "IntensityBlue" => "ColorAdd_B",
        "IntensityWhite" => "ColorAdd_W",
        "IntensityAmber" => "ColorAdd_A",
        "IntensityUV" | "IntensityIndigo" => "ColorAdd_UV",
        "IntensityLime" => "ColorAdd_GY",
        "IntensityCyan" => color_attr("cyan", mix)?,
        "IntensityMagenta" => color_attr("magenta", mix)?,
        "IntensityYellow" => color_attr("yellow", mix)?,
        "IntensityHue" => "HSB_Hue",
        "IntensitySaturation" => "HSB_Saturation",
        "PositionPan" | "PositionXAxis" => "Pan",
        "PositionTilt" | "PositionYAxis" => "Tilt",
        "SpeedPanTiltFastSlow" | "SpeedPanTiltSlowFast" | "SpeedPanSlowFast" | "SpeedPanFastSlow" | "SpeedTiltSlowFast" | "SpeedTiltFastSlow" => "PositionMSpeed",
        "ColorMacro" | "ColorWheel" | "ColorDoubleMacro" => "Color1",
        "ColorRGBMixer" => "ColorMacro1",
        "ColorCTOMixer" => "CTO",
        "ColorCTCMixer" => "CTC",
        "ColorCTBMixer" => "CTB",
        "GoboWheel" | "GoboMacro" => "Gobo1",
        "GoboIndex" => "Gobo1PosRotate",
        "ShutterStrobeSlowFast" | "ShutterStrobeFastSlow" => "Shutter1",
        "ShutterIrisMinToMax" | "ShutterIrisMaxToMin" | "ShutterIris" => "Iris",
        "BeamFocusNearFar" | "BeamFocusFarNear" | "BeamFocus" => "Focus1",
        "BeamZoomSmallBig" | "BeamZoomBigSmall" | "BeamZoom" => "Zoom",
        "PrismRotationSlowFast" | "PrismRotationFastSlow" => "Prism1PosRotate",
        "NoFunction" => "",
        _ => return None,
    };
    Some((a, fine))
}

/// Attribut anhand der QLC+-Gruppe und des Kanalnamens
fn group_attr(group: &str, name: &str, colour: Option<&str>, mix: Mix) -> &'static str {
    let (by, _) = by_name(name, mix);
    let colorish = |a: &str| a.starts_with("ColorAdd") || a.starts_with("ColorSub") || a == "Dimmer" || a == "CTC" || a == "CTO" || a.starts_with("HSB");
    match group {
        "Intensity" => {
            if let Some(c) = colour.and_then(|c| color_attr(c, mix)) {
                return c;
            }
            if colorish(by) { by } else { "Dimmer" }
        }
        "Colour" => {
            if let Some(c) = colour.and_then(|c| color_attr(c, Mix::Subtractive)) {
                return c;
            }
            if by.starts_with("Color") || by.starts_with("CT") || by.starts_with("HSB") || by == "Tint" { by } else { "Color1" }
        }
        "Pan" => if by == "PanRotate" { by } else { "Pan" },
        "Tilt" => if by == "TiltRotate" { by } else { "Tilt" },
        "Speed" => match by {
            "PositionMSpeed" | "Effects1Rate" | "GlobalMSpeed" => by,
            _ => "GlobalMSpeed",
        },
        "Shutter" => match by {
            "Iris" | "Shutter1" | "Blade1A" => by,
            _ => "Shutter1",
        },
        "Gobo" => if by.starts_with("Gobo") { by } else { "Gobo1" },
        "Prism" => if by.starts_with("Prism") { by } else { "Prism1" },
        "Beam" => match by {
            "Function" | "Dimmer" | "Control1" => "Effects1",
            _ => by,
        },
        "Effect" => match by {
            "Function" | "Control1" | "Dimmer" => "Effects1",
            _ => by,
        },
        "Maintenance" => match by {
            "FixtureGlobalReset" | "LampControl" | "Fans" | "DimmerCurve" | "DimmerMode" => by,
            _ => "Control1",
        },
        "Nothing" => "Dummy",
        _ => by,
    }
}

struct ChannelDef {
    attr: &'static str,
    byte: u16,
    ranges: Option<Vec<Range>>,
}

pub fn import_xml(xml: &str) -> Result<Converted, String> {
    let doc = parse_xml(xml)?;
    let root = doc.root_element();
    if !root.has_tag_name("FixtureDefinition") {
        return Err(crate::tr!("Keine QLC+-Fixture-Definition (FixtureDefinition fehlt)", "Not a QLC+ fixture definition (FixtureDefinition missing)"));
    }
    let text = |tag: &str| {
        root.children()
            .find(|n| n.has_tag_name(tag))
            .and_then(|n| n.text())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let manufacturer = text("Manufacturer");
    let model = text("Model");
    let typ = text("Type");
    if manufacturer.is_empty() || model.is_empty() {
        return Err(crate::tr!("Hersteller oder Modell fehlt", "Manufacturer or model missing"));
    }
    let mix = if matches!(typ.as_str(), "Moving Head" | "Scanner") { Mix::Subtractive } else { Mix::Additive };

    let mut defs: HashMap<String, ChannelDef> = HashMap::new();
    for ch in root.children().filter(|n| n.has_tag_name("Channel")) {
        let name = ch.attribute("Name").unwrap_or("").to_string();
        let group = ch.children().find(|n| n.has_tag_name("Group"));
        let group_byte: u16 = group.and_then(|g| g.attribute("Byte")).and_then(|b| b.parse().ok()).unwrap_or(0);
        let group_name = group.and_then(|g| g.text()).unwrap_or("").trim().to_string();
        let colour = ch.children().find(|n| n.has_tag_name("Colour")).and_then(|n| n.text()).map(|s| s.trim().to_string());

        let (attr, byte) = match ch.attribute("Preset").and_then(|p| preset_attr(p, mix)) {
            Some((a, fine)) => (a, if fine { 1 } else { 0 }),
            None => {
                let a = if group_name.is_empty() { by_name(&name, mix).0 } else { group_attr(&group_name, &name, colour.as_deref(), mix) };
                (a, group_byte.min(3))
            }
        };

        let caps: Vec<Range> = ch
            .children()
            .filter(|n| n.has_tag_name("Capability"))
            .filter_map(|c| {
                let from = c.attribute("Min")?.trim().parse::<u32>().ok()?.min(255) as u8;
                let to = c.attribute("Max")?.trim().parse::<u32>().ok()?.min(255) as u8;
                let name = c.text().unwrap_or("").trim().to_string();
                Some(Range { from, to, flags: 0, name })
            })
            .collect();
        let ranges = if byte > 0 || caps.len() <= 1 { None } else { clean_ranges(caps) };
        defs.insert(name, ChannelDef { attr, byte, ranges });
    }

    let mut warnings = Vec::new();
    let mut modes = Vec::new();
    for m in root.children().filter(|n| n.has_tag_name("Mode")) {
        let mname = m.attribute("Name").unwrap_or("Mode").to_string();
        let mut slots = BTreeMap::new();
        let mut numberer = Numberer::new();
        let mut last_coarse: HashMap<&str, String> = HashMap::new();
        let mut missing = Vec::new();
        for c in m.children().filter(|n| n.has_tag_name("Channel")) {
            let Some(num) = c.attribute("Number").and_then(|s| s.parse::<usize>().ok()) else { continue };
            let cname = c.text().unwrap_or("").trim();
            let Some(def) = defs.get(cname) else {
                missing.push(cname.to_string());
                continue;
            };
            let attr = if def.attr.is_empty() {
                String::new()
            } else if def.byte == 0 {
                let a = numberer.coarse(def.attr);
                last_coarse.insert(def.attr, a.clone());
                a
            } else {
                last_coarse.get(def.attr).cloned().unwrap_or_else(|| def.attr.to_string())
            };
            slots.insert(num + 1, Channel { attr, byte: def.byte, ranges: def.ranges.clone() });
        }
        if !missing.is_empty() {
            warnings.push(crate::tr!("Mode '{mname}': unbekannte Kanäle {}", "Mode '{mname}': unknown channels {}", missing.join(", ")));
        }
        match build_mode(mname.clone(), slots) {
            Some(mo) => modes.push(mo),
            None => warnings.push(crate::tr!("Mode '{mname}' übersprungen (leer oder > 512 Kanäle)", "Mode '{mname}' skipped (empty or > 512 channels)")),
        }
    }
    if modes.is_empty() {
        return Err(crate::tr!("Keine verwendbaren Modes", "No usable modes"));
    }
    Ok(Converted {
        manufacturer,
        fixture: Fixture { name: model, rdm_manufacturer: 0, rdm_model: 0, modes, origin: Origin::Qlc },
        warnings,
    })
}
