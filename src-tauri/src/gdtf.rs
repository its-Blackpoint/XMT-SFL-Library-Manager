//! GDTF-Import: liest eine .gdtf-Datei (ZIP mit description.xml) und erzeugt ein Fixture
//! im Library-Modell. Regeln, verifiziert gegen die Swisson-Library (BlenderDMX-Profile identisch):
//! - DMXMode → Mode, DMXPersonality (FTRDM) → personality
//! - DMXChannel mit Offset "a,b,..." → ein Channel pro Byte (byte 0 = Coarse), Attribut = LogicalChannel.Attribute
//! - Ranges nur aus ChannelSets mit Namen; Ende = nächstes ChannelSet - 1 bzw. Ende der ChannelFunction;
//!   Werte in 8-bit (Coarse) umgerechnet. Keine benannten Sets → keine Ranges.
//! - Virtuelle Channels (Offset "None") werden übersprungen, nur DMXBreak 1.
//! - GeometryReference (Multi-Cell): Channels der Template-Geometrie werden pro Referenz mit
//!   deren Break-Offset expandiert.
//! - Lücken im Footprint → Channel mit leerem Attribut (wie im Swisson-Original).

use crate::model::*;
use std::collections::{BTreeMap, HashMap};
use std::io::Read;

pub struct GdtfImport {
    pub manufacturer: String,
    pub fixture: Fixture,
    pub warnings: Vec<String>,
}

fn parse_dmx(s: &str) -> (u64, u32) {
    // Format "value/bytes", z.B. "32768/2"; ohne "/" → 1 Byte
    let s = s.trim();
    let (v, b) = match s.split_once('/') {
        Some((v, b)) => (v.trim(), b.trim()),
        None => (s, "1"),
    };
    let v = v.parse::<u64>().unwrap_or(0);
    let b = b.parse::<u32>().unwrap_or(1).clamp(1, 4);
    (v, b)
}

/// Wert auf Auflösung `nbytes` umrechnen
fn scale(v: u64, from_bytes: u32, nbytes: u32) -> u64 {
    if from_bytes < nbytes {
        v << (8 * (nbytes - from_bytes))
    } else {
        v >> (8 * (from_bytes - nbytes))
    }
}

fn parse_hex(s: Option<&str>) -> u16 {
    let s = s.unwrap_or("0").trim();
    let s = s.trim_start_matches("0x").trim_start_matches("0X");
    u16::from_str_radix(s, 16).unwrap_or(0)
}

fn child<'a, 'i>(n: roxmltree::Node<'a, 'i>, name: &str) -> Option<roxmltree::Node<'a, 'i>> {
    n.children().find(|c| c.has_tag_name(name))
}
fn children<'a, 'i>(n: roxmltree::Node<'a, 'i>, name: &'a str) -> impl Iterator<Item = roxmltree::Node<'a, 'i>> + 'a {
    n.children().filter(move |c| c.has_tag_name(name))
}

pub fn import_bytes(data: &[u8]) -> Result<GdtfImport, String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| crate::tr!("Keine gültige GDTF-Datei (ZIP): {e}", "Not a valid GDTF file (ZIP): {e}"))?;
    let mut xml = String::new();
    zip.by_name("description.xml")
        .map_err(|_| crate::tr!("description.xml fehlt in der GDTF-Datei", "description.xml missing in GDTF file"))?
        .read_to_string(&mut xml)
        .map_err(|e| crate::tr!("description.xml nicht lesbar: {e}", "description.xml not readable: {e}"))?;
    import_xml(&xml)
}

pub fn import_xml(xml: &str) -> Result<GdtfImport, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| crate::tr!("XML-Fehler: {e}", "XML error: {e}"))?;
    let ft = doc
        .descendants()
        .find(|n| n.has_tag_name("FixtureType"))
        .ok_or_else(|| crate::tr!("Kein FixtureType in description.xml", "No FixtureType in description.xml"))?;
    let mut warnings = Vec::new();
    let manufacturer = ft.attribute("Manufacturer").unwrap_or("Unknown").trim().to_string();
    let name = ft.attribute("Name").unwrap_or("Unnamed").trim().to_string();

    // RDM
    let mut rdm_manufacturer = 0u16;
    let mut rdm_model = 0u16;
    let mut personalities: HashMap<String, u16> = HashMap::new();
    if let Some(rdm) = ft.descendants().find(|n| n.has_tag_name("FTRDM")) {
        rdm_manufacturer = parse_hex(rdm.attribute("ManufacturerID"));
        rdm_model = parse_hex(rdm.attribute("DeviceModelID"));
        for p in rdm.descendants().filter(|n| n.has_tag_name("DMXPersonality")) {
            if let Some(mode) = p.attribute("DMXMode") {
                personalities.entry(mode.to_string()).or_insert(parse_hex(p.attribute("Value")));
            }
        }
    }

    // Top-Level-Geometrien (für Multi-Cell pro Mode)
    let geometries = child(ft, "Geometries");

    let dmx_modes = child(ft, "DMXModes").ok_or_else(|| crate::tr!("Keine DMXModes vorhanden", "No DMXModes present"))?;
    let mut modes = Vec::new();
    for dm in children(dmx_modes, "DMXMode") {
        let mode_name = dm.attribute("Name").unwrap_or("Mode").to_string();
        // GeometryReferences unterhalb der Root-Geometrie dieses Modes
        let mut refs: HashMap<String, Vec<HashMap<String, u64>>> = HashMap::new();
        if let Some(geos) = geometries {
            let root_name = dm.attribute("Geometry");
            let roots: Vec<_> = geos
                .children()
                .filter(|g| g.is_element() && (root_name.is_none() || g.attribute("Name") == root_name))
                .collect();
            for root in roots {
                for gr in root.descendants().filter(|n| n.has_tag_name("GeometryReference")) {
                    let mut breaks = HashMap::new();
                    for b in children(gr, "Break") {
                        let brk = b.attribute("DMXBreak").unwrap_or("1").to_string();
                        let off = b.attribute("DMXOffset").and_then(|s| s.trim().parse().ok()).unwrap_or(1u64);
                        breaks.insert(brk, off);
                    }
                    if let Some(t) = gr.attribute("Geometry") {
                        refs.entry(t.to_string()).or_default().push(breaks);
                    }
                }
            }
        }

        let mut slots: BTreeMap<u64, Channel> = BTreeMap::new();
        let mut skipped_breaks = false;
        if let Some(chs) = child(dm, "DMXChannels") {
            for ch in children(chs, "DMXChannel") {
                let off = ch.attribute("Offset").unwrap_or("None").trim();
                if off.is_empty() || off.eq_ignore_ascii_case("none") {
                    continue;
                }
                let offs: Vec<u64> = off.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                if offs.is_empty() {
                    continue;
                }
                let brk = ch.attribute("DMXBreak").unwrap_or("1").to_string();
                let Some(lc) = child(ch, "LogicalChannel") else { continue };
                let attr = lc.attribute("Attribute").unwrap_or("").to_string();
                let nbytes = offs.len().min(4) as u32;
                let maxv = (1u64 << (8 * nbytes)) - 1;
                let shift = 8 * (nbytes - 1);

                let cfs: Vec<_> = children(lc, "ChannelFunction").collect();
                let starts: Vec<u64> = cfs
                    .iter()
                    .map(|cf| {
                        let (v, b) = parse_dmx(cf.attribute("DMXFrom").unwrap_or("0/1"));
                        scale(v, b, nbytes)
                    })
                    .collect();
                let mut ranges = Vec::new();
                for (k, cf) in cfs.iter().enumerate() {
                    let fend = if k + 1 < cfs.len() { starts[k + 1].saturating_sub(1) } else { maxv };
                    let sets: Vec<(u64, String)> = children(*cf, "ChannelSet")
                        .map(|cs| {
                            let (v, b) = parse_dmx(cs.attribute("DMXFrom").unwrap_or("0/1"));
                            (scale(v, b, nbytes), cs.attribute("Name").unwrap_or("").to_string())
                        })
                        .collect();
                    for (j, (s, n)) in sets.iter().enumerate() {
                        if n.is_empty() {
                            continue;
                        }
                        let e = if j + 1 < sets.len() { sets[j + 1].0.saturating_sub(1) } else { fend };
                        let e = e.max(*s).min(maxv);
                        ranges.push(Range { from: (s.min(&maxv) >> shift) as u8, to: (e >> shift) as u8, flags: 0, name: n.clone() });
                    }
                }
                let ranges = if ranges.is_empty() { None } else { Some(ranges) };

                // Instanzen: normal oder pro GeometryReference
                let geo = ch.attribute("Geometry").unwrap_or("");
                let bases: Vec<u64> = match refs.get(geo) {
                    Some(list) => list.iter().map(|br| br.get(&brk).copied().unwrap_or(1) - 1).collect(),
                    None => {
                        if brk != "1" {
                            skipped_breaks = true;
                            continue;
                        }
                        vec![0]
                    }
                };
                for base in bases {
                    for (i, o) in offs.iter().enumerate().take(4) {
                        let addr = base + o;
                        let c = Channel { attr: attr.clone(), byte: i as u16, ranges: if i == 0 { ranges.clone() } else { None } };
                        if slots.insert(addr, c).is_some() {
                            warnings.push(crate::tr!("Mode '{mode_name}': Adresse {addr} doppelt belegt", "Mode '{mode_name}': address {addr} used twice"));
                        }
                    }
                }
            }
        }
        if skipped_breaks {
            warnings.push(crate::tr!("Mode '{mode_name}': Channels in DMXBreak > 1 ignoriert (XMT patcht nur ein Universum)", "Mode '{mode_name}': channels in DMXBreak > 1 ignored (the XMT patches one universe only)"));
        }
        let Some((&fp, _)) = slots.iter().next_back() else {
            warnings.push(crate::tr!("Mode '{mode_name}' hat keine DMX-Channels – übersprungen", "Mode '{mode_name}' has no DMX channels – skipped"));
            continue;
        };
        if fp > 512 {
            warnings.push(crate::tr!("Mode '{mode_name}': Footprint {fp} > 512 – übersprungen", "Mode '{mode_name}': footprint {fp} > 512 – skipped"));
            continue;
        }
        let channels = (1..=fp)
            .map(|a| slots.remove(&a).unwrap_or(Channel { attr: String::new(), byte: 0, ranges: None }))
            .collect();
        modes.push(Mode { personality: personalities.get(&mode_name).copied().unwrap_or(0), name: mode_name, channels });
    }
    if modes.is_empty() {
        return Err(crate::tr!("GDTF enthält keine verwendbaren DMX-Modes", "GDTF contains no usable DMX modes"));
    }
    Ok(GdtfImport {
        manufacturer,
        fixture: Fixture { name, rdm_manufacturer, rdm_model, modes, origin: Origin::Gdtf },
        warnings,
    })
}
