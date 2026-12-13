//! Gemeinsame Hilfen für die Konverter (QLC+, OFL, grandMA2):
//! Zuordnung von Kanalnamen/Hinweisen zu GDTF-Attributnamen, Nummerierung doppelter
//! Attribute und Aufbau von Modes.

use crate::model::*;
use std::collections::{BTreeMap, HashMap};

/// Additive (LED) oder subtraktive (CMY-Filter) Farbmischung für Cyan/Magenta/Yellow
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mix {
    Additive,
    Subtractive,
}

/// GDTF-Attribut für eine Farbe (englischer oder deutscher Name, Kleinschreibung egal)
pub fn color_attr(color: &str, mix: Mix) -> Option<&'static str> {
    let c = color.to_lowercase();
    let c = c.trim();
    Some(match c {
        "red" | "rot" | "r" => "ColorAdd_R",
        "green" | "grün" | "gruen" | "g" => "ColorAdd_G",
        "blue" | "blau" | "b" => "ColorAdd_B",
        "white" | "weiss" | "weiß" | "w" => "ColorAdd_W",
        "warm white" | "warmwhite" | "ww" => "ColorAdd_WW",
        "cold white" | "cool white" | "coldwhite" | "cw" => "ColorAdd_CW",
        "amber" | "a" => "ColorAdd_A",
        "lime" => "ColorAdd_GY",
        "uv" | "ultraviolet" | "indigo" | "violet" => "ColorAdd_UV",
        "cyan" | "c" => if mix == Mix::Subtractive { "ColorSub_C" } else { "ColorAdd_C" },
        "magenta" | "m" => if mix == Mix::Subtractive { "ColorSub_M" } else { "ColorAdd_M" },
        "yellow" | "gelb" | "y" => if mix == Mix::Subtractive { "ColorSub_Y" } else { "ColorAdd_Y" },
        _ => return None,
    })
}

fn has(s: &str, words: &[&str]) -> bool {
    words.iter().any(|w| s.contains(w))
}

/// Ordnet einen Kanal anhand seines Namens (und optionaler Zusatzhinweise) einem GDTF-Attribut zu.
/// Gibt zusätzlich zurück, ob es sich um ein Fine-Byte handelt (nur aus dem Namen erkennbar).
pub fn by_name(name: &str, mix: Mix) -> (&'static str, bool) {
    let n = name.to_lowercase();
    let fine = has(&n, &["fine", "lsb", "16bit", "16 bit", "16-bit", "fein"]) && !has(&n, &["fine tune", "finetune"]);
    let attr = (|| {
        if has(&n, &["no function", "nofunction", "not used", "unused", "dummy", "reserved", "empty"]) {
            return "Dummy";
        }
        if (has(&n, &["pan", "tilt", "p/t", "movement", "move"]) && has(&n, &["speed", "time"])) || has(&n, &["pt speed", "mspeed"]) {
            return "PositionMSpeed";
        }
        if has(&n, &["pan"]) && !has(&n, &["panel"]) {
            return if has(&n, &["rotation", "continuous", "endless", "infinite"]) { "PanRotate" } else { "Pan" };
        }
        if has(&n, &["tilt"]) {
            return if has(&n, &["rotation", "continuous", "endless", "infinite"]) { "TiltRotate" } else { "Tilt" };
        }
        if has(&n, &["reset"]) {
            return "FixtureGlobalReset";
        }
        if has(&n, &["lamp"]) {
            return "LampControl";
        }
        if has(&n, &["cto"]) {
            return "CTO";
        }
        if has(&n, &["ctb"]) {
            return "CTB";
        }
        if has(&n, &["cct", "ctc", "color temp", "colour temp", "kelvin", "farbtemperatur", "white balance"]) {
            return "CTC";
        }
        if has(&n, &["hue"]) {
            return "HSB_Hue";
        }
        if has(&n, &["saturation", "sättigung"]) {
            return "HSB_Saturation";
        }
        if has(&n, &["tint", "green/magenta", "+/-green", "± green"]) {
            return "Tint";
        }
        // Einzelfarben (z.B. "Red", "Red 1", "Rot")
        for (w, c) in [
            ("warm white", "warm white"),
            ("cold white", "cold white"),
            ("cool white", "cool white"),
            ("red", "red"),
            ("green", "green"),
            ("blue", "blue"),
            ("white", "white"),
            ("amber", "amber"),
            ("lime", "lime"),
            ("uv", "uv"),
            ("cyan", "cyan"),
            ("magenta", "magenta"),
            ("yellow", "yellow"),
            ("indigo", "indigo"),
        ] {
            if n.split(|ch: char| !ch.is_alphanumeric()).any(|t| t == w) || (w.contains(' ') && n.contains(w)) {
                if has(&n, &["wheel", "macro", "preset", "program"]) {
                    break;
                }
                return color_attr(c, mix).unwrap_or("Color1");
            }
        }
        if has(&n, &["color macro", "colour macro", "color preset", "colour preset", "color program", "colour program", "colour mix", "color mix"]) {
            return "ColorMacro1";
        }
        if has(&n, &["color", "colour", "farbe"]) {
            if has(&n, &["2"]) && !has(&n, &["1"]) {
                return "Color2";
            }
            return "Color1";
        }
        if has(&n, &["gobo"]) {
            let second = has(&n, &["gobo 2", "gobo2", "gobo wheel 2"]);
            let rot = has(&n, &["rotation", "rotate", "index", "spin", "rot."]);
            return match (second, rot) {
                (true, true) => "Gobo2PosRotate",
                (true, false) => "Gobo2",
                (false, true) => "Gobo1PosRotate",
                (false, false) => "Gobo1",
            };
        }
        if has(&n, &["prism"]) {
            return if has(&n, &["rotation", "rotate", "index", "spin"]) { "Prism1PosRotate" } else { "Prism1" };
        }
        if has(&n, &["zoom", "beam angle"]) {
            return "Zoom";
        }
        if has(&n, &["focus", "fokus"]) {
            return "Focus1";
        }
        if has(&n, &["frost", "diffus"]) {
            return "Frost1";
        }
        if has(&n, &["iris"]) {
            return "Iris";
        }
        if has(&n, &["blade", "framing", "shaper"]) {
            return if has(&n, &["rotation", "rotate"]) { "ShaperRot" } else { "Blade1A" };
        }
        if has(&n, &["animation"]) {
            return "AnimationWheel1";
        }
        if has(&n, &["shutter", "strobe", "blitz", "flash"]) {
            return "Shutter1";
        }
        if has(&n, &["fog", "nebel", "smoke"]) {
            return "Fog";
        }
        if has(&n, &["haze", "dunst"]) {
            return "Haze";
        }
        if has(&n, &["fan", "lüfter"]) {
            return "Fans";
        }
        if has(&n, &["dimmer", "intensity", "master", "helligkeit", "brightness", "dim"]) {
            if has(&n, &["curve", "kurve"]) {
                return "DimmerCurve";
            }
            if has(&n, &["mode"]) {
                return "DimmerMode";
            }
            return "Dimmer";
        }
        if has(&n, &["effect", "fx", "program", "macro", "chase", "pattern", "show", "auto", "sound", "music"]) {
            if has(&n, &["speed", "rate", "tempo"]) {
                return "Effects1Rate";
            }
            if has(&n, &["fade"]) {
                return "Effects1Fade";
            }
            return "Effects1";
        }
        if has(&n, &["speed", "time"]) {
            return "GlobalMSpeed";
        }
        if has(&n, &["control", "function", "mode", "special", "setting", "steuer"]) {
            return "Control1";
        }
        "Function"
    })();
    (attr, fine)
}

/// Ein logischer Kanal vor der Byte-Auflösung
pub struct LogicalChannel {
    pub attr: String,
    pub byte: u16,
    pub ranges: Option<Vec<Range>>,
}

/// Zählt bei mehrfach vorkommenden nummerierten Attributen (Gobo1, Effects1, …) innerhalb eines Modes hoch.
/// Fine-Bytes übernehmen das Attribut ihres Coarse-Kanals (über `coarse_of`).
pub struct Numberer {
    used: HashMap<String, usize>,
    enabled: bool,
}

impl Numberer {
    pub fn new() -> Self {
        Numberer { used: HashMap::new(), enabled: false }
    }
    /// Liefert das Attribut für einen neuen Coarse-Kanal, ggf. mit erhöhter Nummer.
    pub fn coarse(&mut self, attr: &str) -> String {
        // Wie bei GDTF-Multi-Cell-Fixtures behalten wiederholte Kanäle ihr Attribut
        // (z.B. ColorAdd_R pro Pixel). Hochzählen nur bei expliziter Aktivierung.
        if !self.enabled || attr.is_empty() || attr == "Dummy" {
            return attr.to_string();
        }
        let count = self.used.entry(attr.to_string()).or_insert(0);
        *count += 1;
        if *count == 1 {
            return attr.to_string();
        }
        // Nummer im Attribut suchen (erste Ziffernfolge) und erhöhen
        if let Some(start) = attr.find(|c: char| c.is_ascii_digit()) {
            let end = attr[start..].find(|c: char| !c.is_ascii_digit()).map(|e| start + e).unwrap_or(attr.len());
            if let Ok(num) = attr[start..end].parse::<usize>() {
                return format!("{}{}{}", &attr[..start], num + *count - 1, &attr[end..]);
            }
        }
        attr.to_string()
    }
}

/// Baut aus Adresse → Kanal einen Mode; Lücken werden mit leerem Attribut gefüllt.
pub fn build_mode(name: String, slots: BTreeMap<usize, Channel>) -> Option<Mode> {
    let (&last, _) = slots.iter().next_back()?;
    if last == 0 || last > 512 {
        return None;
    }
    let mut slots = slots;
    let channels = (1..=last)
        .map(|a| slots.remove(&a).unwrap_or(Channel { attr: String::new(), byte: 0, ranges: None }))
        .collect();
    Some(Mode { name, personality: 0, channels })
}

/// Bereinigt Range-Listen: sortiert, entfernt leere Namen, kappt auf 0..=255
pub fn clean_ranges(mut r: Vec<Range>) -> Option<Vec<Range>> {
    r.retain(|x| !x.name.trim().is_empty() && x.from <= x.to);
    for x in &mut r {
        x.name = x.name.trim().to_string();
    }
    r.sort_by_key(|x| (x.from, x.to));
    if r.is_empty() {
        None
    } else {
        Some(r)
    }
}

/// XML parsen (DOCTYPE erlaubt, wie in QLC+- und MA-Dateien üblich)
pub fn parse_xml(xml: &str) -> Result<roxmltree::Document<'_>, String> {
    let opt = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    roxmltree::Document::parse_with_options(xml.trim_start_matches('\u{feff}'), opt).map_err(|e| crate::tr!("XML-Fehler: {e}", "XML error: {e}"))
}
