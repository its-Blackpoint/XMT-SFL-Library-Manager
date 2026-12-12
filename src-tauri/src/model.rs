//! Datenmodell einer Fixture-Library (unabhängig vom Dateiformat).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Range {
    pub from: u8,
    pub to: u8,
    #[serde(default)]
    pub flags: u16,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Channel {
    /// GDTF-Attributname, z.B. "Pan", "Dimmer", "ColorAdd_R"
    pub attr: String,
    /// 0 = Coarse, 1 = Fine, 2 = Ultra, 3 = Uber
    pub byte: u16,
    /// None = Kanal ohne Range-Set (z.B. Fine-Bytes)
    pub ranges: Option<Vec<Range>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mode {
    pub name: String,
    /// RDM-Personality (1-basiert), 0 = keine
    #[serde(default)]
    pub personality: u16,
    pub channels: Vec<Channel>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    #[default]
    Base,
    Gdtf,
    Custom,
    /// QLC+-Fixture-Library
    Qlc,
    /// Open Fixture Library
    Ofl,
    /// grandMA2-XML-Export
    Ma2,
    /// Avolites Titan Personality (.d4)
    Avo,
    /// GDTF Share (online)
    Share,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fixture {
    pub name: String,
    #[serde(default)]
    pub rdm_manufacturer: u16,
    #[serde(default)]
    pub rdm_model: u16,
    pub modes: Vec<Mode>,
    #[serde(default)]
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manufacturer {
    pub name: String,
    pub fixtures: Vec<Fixture>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Library {
    /// Header-Text bei 0x40 (wird am XMT als Info angezeigt), max. 31 Byte
    pub source: String,
    /// Header-Text bei 0x60, max. 31 Byte
    pub date: String,
    /// Attribut-Tabelle, Index 0 = leer
    pub attrs: Vec<String>,
    pub manufacturers: Vec<Manufacturer>,
}

impl Library {
    pub fn fixture_count(&self) -> usize {
        self.manufacturers.iter().map(|m| m.fixtures.len()).sum()
    }
    pub fn mode_count(&self) -> usize {
        self.manufacturers
            .iter()
            .flat_map(|m| m.fixtures.iter())
            .map(|f| f.modes.len())
            .sum()
    }
}
