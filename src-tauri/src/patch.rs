//! Patch-Datei des XMT-500 (PATCH.BIN im Ordner PATCH), Format "SWPT" v1 (reverse engineered).
//!
//! Header (16 Byte): "SWPT", u16 Version = 1, u16 Anzahl Einträge, u32 CRC32 (zlib, über die ganze
//! Datei mit diesem Feld = 0), u32 0.
//! Eintrag (232 Byte): char[49] Hersteller, char[97] Fixture, char[64] Mode,
//! u16 Nummer, u16 DMX-Adresse (1-basiert), u16 Footprint, u16 unbekannt (bisher immer 1),
//! 14 Byte (bisher immer 0, werden unverändert übernommen).
//! Die Fixtures werden über Hersteller-, Fixture- und Mode-Namen in der LIBRARY.SFL gefunden.

use serde::{Deserialize, Serialize};

pub const HEADER_SIZE: usize = 16;
pub const ENTRY_SIZE: usize = 232;
const MFR_LEN: usize = 49;
const FIX_LEN: usize = 97;
const MODE_LEN: usize = 64;
const OFF_FIX: usize = MFR_LEN;
const OFF_MODE: usize = MFR_LEN + FIX_LEN;
const OFF_NUM: usize = MFR_LEN + FIX_LEN + MODE_LEN; // 210

fn default_one() -> u16 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatchEntry {
    pub number: u16,
    pub manufacturer: String,
    pub fixture: String,
    pub mode: String,
    pub address: u16,
    pub footprint: u16,
    /// Unbekanntes Feld nach dem Footprint (bisher immer 1) – wird durchgereicht
    #[serde(default = "default_one")]
    pub unknown: u16,
    /// Restliche 14 Byte des Eintrags (bisher immer 0) – werden durchgereicht
    #[serde(default)]
    pub reserved: Vec<u8>,
}

fn fixed(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

pub fn read(data: &[u8]) -> Result<Vec<PatchEntry>, String> {
    if data.len() < HEADER_SIZE || &data[0..4] != b"SWPT" {
        return Err(crate::tr!("Keine XMT-Patch-Datei (Magic 'SWPT' fehlt)", "Not an XMT patch file (magic 'SWPT' missing)"));
    }
    let version = u16::from_le_bytes([data[4], data[5]]);
    if version != 1 {
        return Err(crate::tr!("Unbekannte Patch-Version {version} (unterstützt: 1)", "Unknown patch version {version} (supported: 1)"));
    }
    let n = u16::from_le_bytes([data[6], data[7]]) as usize;
    if data.len() != HEADER_SIZE + n * ENTRY_SIZE {
        return Err(crate::tr!("Dateigrösse passt nicht zu {n} Einträgen", "File size does not match {n} entries"));
    }
    let crc = u32::from_le_bytes(data[8..12].try_into().unwrap());
    let mut tmp = data.to_vec();
    tmp[8..12].copy_from_slice(&[0; 4]);
    if crc32fast::hash(&tmp) != crc {
        return Err(crate::tr!("CRC32 stimmt nicht – Datei beschädigt?", "CRC32 mismatch – file damaged?"));
    }
    let u16at = |e: &[u8], o: usize| u16::from_le_bytes([e[o], e[o + 1]]);
    Ok((0..n)
        .map(|i| {
            let e = &data[HEADER_SIZE + i * ENTRY_SIZE..HEADER_SIZE + (i + 1) * ENTRY_SIZE];
            PatchEntry {
                manufacturer: fixed(&e[..MFR_LEN]),
                fixture: fixed(&e[OFF_FIX..OFF_FIX + FIX_LEN]),
                mode: fixed(&e[OFF_MODE..OFF_MODE + MODE_LEN]),
                number: u16at(e, OFF_NUM),
                address: u16at(e, OFF_NUM + 2),
                footprint: u16at(e, OFF_NUM + 4),
                unknown: u16at(e, OFF_NUM + 6),
                reserved: e[OFF_NUM + 8..].to_vec(),
            }
        })
        .collect())
}

/// Prüft Einschränkungen des Formats und Adresskonflikte. Fehler verhindern das Schreiben,
/// Warnungen (Überschneidungen) nicht.
pub fn check(entries: &[PatchEntry]) -> (Vec<String>, Vec<String>) {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    if entries.len() > u16::MAX as usize {
        errors.push(crate::tr!("Zu viele Patch-Einträge", "Too many patch entries"));
    }
    for e in entries {
        let label = format!("#{} {} / {}", e.number, e.manufacturer, e.fixture);
        if e.manufacturer.len() >= MFR_LEN {
            errors.push(crate::tr!("{label}: Herstellername zu lang (max. {} Byte)", "{label}: manufacturer name too long (max. {} bytes)", MFR_LEN - 1));
        }
        if e.fixture.len() >= FIX_LEN {
            errors.push(crate::tr!("{label}: Fixture-Name zu lang (max. {} Byte)", "{label}: fixture name too long (max. {} bytes)", FIX_LEN - 1));
        }
        if e.mode.len() >= MODE_LEN {
            errors.push(crate::tr!("{label}: Mode-Name zu lang (max. {} Byte)", "{label}: mode name too long (max. {} bytes)", MODE_LEN - 1));
        }
        if e.address == 0 || e.address > 512 {
            errors.push(format!("{label}: Adresse {} ausserhalb 1–512", e.address));
        } else if e.footprint == 0 || e.address as u32 + e.footprint as u32 - 1 > 512 {
            errors.push(crate::tr!("{label}: Adresse {} + {} Kanäle reicht über 512", "{label}: address {} + {} channels exceeds 512", e.address, e.footprint));
        }
    }
    // Überschneidungen
    let mut sorted: Vec<&PatchEntry> = entries.iter().collect();
    sorted.sort_by_key(|e| e.address);
    for w in sorted.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a.address as u32 + a.footprint as u32 > b.address as u32 {
            warnings.push(crate::tr!("#{} (ab {}) überschneidet sich mit #{} (ab {})", "#{} (at {}) overlaps with #{} (at {})", a.number, a.address, b.number, b.address));
        }
    }
    let mut nums: Vec<u16> = entries.iter().map(|e| e.number).collect();
    nums.sort_unstable();
    if nums.windows(2).any(|w| w[0] == w[1]) {
        warnings.push(crate::tr!("Fixture-Nummern sind nicht eindeutig", "Fixture numbers are not unique"));
    }
    (errors, warnings)
}

pub fn write(entries: &[PatchEntry]) -> Result<Vec<u8>, String> {
    let (errors, _) = check(entries);
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    let mut out = vec![0u8; HEADER_SIZE + entries.len() * ENTRY_SIZE];
    out[0..4].copy_from_slice(b"SWPT");
    out[4..6].copy_from_slice(&1u16.to_le_bytes());
    out[6..8].copy_from_slice(&(entries.len() as u16).to_le_bytes());
    for (i, e) in entries.iter().enumerate() {
        let b = HEADER_SIZE + i * ENTRY_SIZE;
        let put = |out: &mut [u8], o: usize, s: &str| out[b + o..b + o + s.len()].copy_from_slice(s.as_bytes());
        put(&mut out, 0, &e.manufacturer);
        put(&mut out, OFF_FIX, &e.fixture);
        put(&mut out, OFF_MODE, &e.mode);
        for (k, v) in [e.number, e.address, e.footprint, e.unknown].iter().enumerate() {
            out[b + OFF_NUM + 2 * k..b + OFF_NUM + 2 * k + 2].copy_from_slice(&v.to_le_bytes());
        }
        let r = &e.reserved;
        let n = r.len().min(ENTRY_SIZE - OFF_NUM - 8);
        out[b + OFF_NUM + 8..b + OFF_NUM + 8 + n].copy_from_slice(&r[..n]);
    }
    let crc = crc32fast::hash(&out);
    out[8..12].copy_from_slice(&crc.to_le_bytes());
    Ok(out)
}
