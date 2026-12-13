//! Reader/Writer für die Swisson Fixture Library (LIBRARY.SFL), Format v1.
//! Reverse engineered, siehe Projektdokument "SWFL Library Format v1".

use crate::model::*;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

pub const HEADER_SIZE: usize = 0x80;
pub const MFR_SIZE: usize = 56;
pub const FIX_SIZE: usize = 112;
pub const MODE_SIZE: usize = 16;
pub const ATTR_SIZE: usize = 64;
pub const CH_SIZE: usize = 8;

pub const MAX_MFR_NAME: usize = 47;
pub const MAX_FIX_NAME: usize = 95;
pub const MAX_ATTR_NAME: usize = 63;
pub const MAX_HEADER_TEXT: usize = 31;
pub const MAX_FOOTPRINT: usize = 512;

#[derive(Debug)]
pub struct SflError(pub String);
impl std::fmt::Display for SflError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
impl std::error::Error for SflError {}
fn err<T>(msg: impl Into<String>) -> Result<T, SflError> {
    Err(SflError(msg.into()))
}

struct Rd<'a>(&'a [u8]);
impl<'a> Rd<'a> {
    fn u8(&self, p: usize) -> Result<u8, SflError> {
        self.0.get(p).copied().ok_or_else(|| SflError(crate::tr!("Offset {p:#x} ausserhalb der Datei", "Offset {p:#x} outside the file")))
    }
    fn u16(&self, p: usize) -> Result<u16, SflError> {
        let b = self.0.get(p..p + 2).ok_or_else(|| SflError(crate::tr!("Offset {p:#x} ausserhalb der Datei", "Offset {p:#x} outside the file")))?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&self, p: usize) -> Result<u32, SflError> {
        let b = self.0.get(p..p + 4).ok_or_else(|| SflError(crate::tr!("Offset {p:#x} ausserhalb der Datei", "Offset {p:#x} outside the file")))?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    /// Fester Textblock, endet beim ersten 0-Byte
    fn fixed(&self, p: usize, len: usize) -> Result<String, SflError> {
        let b = self.0.get(p..p + len).ok_or_else(|| SflError(crate::tr!("Offset {p:#x} ausserhalb der Datei", "Offset {p:#x} outside the file")))?;
        let end = b.iter().position(|&c| c == 0).unwrap_or(len);
        Ok(String::from_utf8_lossy(&b[..end]).into_owned())
    }
    /// Nullterminierter String an absolutem Offset
    fn cstr(&self, p: usize) -> Result<String, SflError> {
        let rest = self.0.get(p..).ok_or_else(|| SflError(crate::tr!("String-Offset {p:#x} ausserhalb der Datei", "String offset {p:#x} outside the file")))?;
        let end = rest.iter().position(|&c| c == 0).ok_or_else(|| SflError(crate::tr!("String ohne Abschluss", "Unterminated string")))?;
        Ok(String::from_utf8_lossy(&rest[..end]).into_owned())
    }
}

pub fn read(data: &[u8]) -> Result<Library, SflError> {
    if data.len() < HEADER_SIZE || &data[0..4] != b"SWFL" {
        return err(crate::tr!("Keine Swisson-Library (Magic 'SWFL' fehlt)", "Not a Swisson library (magic 'SWFL' missing)"));
    }
    let r = Rd(data);
    let version = r.u32(0x04)?;
    if version != 1 {
        return err(crate::tr!("Unbekannte Format-Version {version} (unterstützt: 1)", "Unknown format version {version} (supported: 1)"));
    }
    if r.u32(0x0C)? as usize != data.len() {
        return err(crate::tr!("Dateigrösse im Header stimmt nicht mit der Datei überein", "File size in header does not match the file"));
    }
    let crc_stored = r.u32(0x10)?;
    let mut tmp = data.to_vec();
    tmp[0x10..0x14].copy_from_slice(&[0; 4]);
    if crc32fast::hash(&tmp) != crc_stored {
        return err(crate::tr!("CRC32 stimmt nicht – Datei beschädigt?", "CRC32 mismatch – file damaged?"));
    }
    // 0x14: u16 Anzahl Hersteller, u16 Anzahl Attribute. Beim Lesen werden die Tabellengrössen
    // verwendet (Dateien aus v0.1.0 haben hier falsche Werte), beim Schreiben neu berechnet.
    let nfix = r.u32(0x18)? as usize;
    let nmode = r.u32(0x1C)? as usize;
    let o_mfr = r.u32(0x20)? as usize;
    let o_fix = r.u32(0x24)? as usize;
    let o_mode = r.u32(0x28)? as usize;
    let o_ch = r.u32(0x2C)? as usize;
    let o_attr = r.u32(0x30)? as usize;

    // Attribut-Tabelle liegt zwischen o_attr und o_ch (in Swisson-Dateien: nach der Mode-Tabelle)
    if o_ch < o_attr {
        return err(crate::tr!("Unerwartete Reihenfolge der Tabellen (Attribute nach Channels)", "Unexpected table order (attributes after channels)"));
    }
    let nattr = (o_ch - o_attr) / ATTR_SIZE;
    let mut attrs = Vec::with_capacity(nattr);
    for i in 0..nattr {
        attrs.push(r.fixed(o_attr + i * ATTR_SIZE, ATTR_SIZE)?);
    }

    let nmfr = (o_fix - o_mfr) / MFR_SIZE;
    let mut rset_cache: HashMap<usize, Vec<Range>> = HashMap::new();
    let mut manufacturers = Vec::with_capacity(nmfr);
    for i in 0..nmfr {
        let p = o_mfr + i * MFR_SIZE;
        let name = r.fixed(p, 48)?;
        let first = r.u32(p + 48)? as usize;
        let count = r.u32(p + 52)? as usize;
        let mut fixtures = Vec::with_capacity(count);
        for f in first..first + count {
            if f >= nfix {
                return err(format!("Fixture-Index {f} ausserhalb (Hersteller {name})"));
            }
            let q = o_fix + f * FIX_SIZE;
            let fname = r.fixed(q, 96)?;
            let first_mode = r.u32(q + 96)? as usize;
            let _mfr_idx = r.u16(q + 100)?;
            let nmo = r.u16(q + 102)? as usize;
            let rdm_manufacturer = r.u16(q + 104)?;
            let rdm_model = r.u16(q + 106)?;
            let mut modes = Vec::with_capacity(nmo);
            for m in first_mode..first_mode + nmo {
                if m >= nmode {
                    return err(format!("Mode-Index {m} ausserhalb ({fname})"));
                }
                let mp = o_mode + m * MODE_SIZE;
                let mname = r.cstr(r.u32(mp)? as usize)?;
                let cp = r.u32(mp + 4)? as usize;
                let nc = r.u16(mp + 10)? as usize;
                let personality = r.u16(mp + 14)?;
                let mut channels = Vec::with_capacity(nc);
                for c in 0..nc {
                    let chp = cp + c * CH_SIZE;
                    let ai = r.u16(chp)? as usize;
                    let byte = r.u16(chp + 2)?;
                    let rp = r.u32(chp + 4)? as usize;
                    let attr = attrs.get(ai).cloned().ok_or_else(|| SflError(format!("Attribut-Index {ai} unbekannt")))?;
                    let ranges = if rp == 0 {
                        None
                    } else if let Some(rs) = rset_cache.get(&rp) {
                        Some(rs.clone())
                    } else {
                        let n = r.u32(rp)? as usize;
                        let mut rs = Vec::with_capacity(n);
                        for k in 0..n {
                            let e = rp + 4 + k * 8;
                            rs.push(Range {
                                from: r.u8(e)?,
                                to: r.u8(e + 1)?,
                                flags: r.u16(e + 2)?,
                                name: r.cstr(r.u32(e + 4)? as usize)?,
                            });
                        }
                        rset_cache.insert(rp, rs.clone());
                        Some(rs)
                    };
                    channels.push(Channel { attr, byte, ranges });
                }
                modes.push(Mode { name: mname, personality, channels });
            }
            fixtures.push(Fixture { name: fname, rdm_manufacturer, rdm_model, modes, origin: Origin::Base });
        }
        manufacturers.push(Manufacturer { name, fixtures });
    }

    Ok(Library {
        source: r.fixed(0x40, 32)?,
        date: r.fixed(0x60, 32)?,
        attrs,
        manufacturers,
    })
}

/// Schneller, nicht-kryptografischer Hasher (FxHash) für die Deduplizierung beim Schreiben
#[derive(Default)]
pub struct FxHasher(u64);
impl Hasher for FxHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut b = [0u8; 8];
            b[..chunk.len()].copy_from_slice(chunk);
            self.add(u64::from_le_bytes(b));
        }
    }
    #[inline]
    fn write_u8(&mut self, i: u8) { self.add(i as u64) }
    #[inline]
    fn write_u16(&mut self, i: u16) { self.add(i as u64) }
    #[inline]
    fn write_u32(&mut self, i: u32) { self.add(i as u64) }
    #[inline]
    fn write_u64(&mut self, i: u64) { self.add(i) }
    #[inline]
    fn write_usize(&mut self, i: usize) { self.add(i as u64) }
    #[inline]
    fn finish(&self) -> u64 { self.0 }
}
impl FxHasher {
    #[inline]
    fn add(&mut self, w: u64) {
        self.0 = (self.0.rotate_left(5) ^ w).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}
type FxMap<K, V> = HashMap<K, V, BuildHasherDefault<FxHasher>>;

/// Sicht auf eine zu schreibende Library (ohne Kopieren der Fixtures)
pub struct View<'a> {
    pub source: String,
    pub date: String,
    pub attrs: &'a [String],
    pub manufacturers: Vec<(&'a str, Vec<&'a Fixture>)>,
}

impl<'a> View<'a> {
    pub fn fixture_count(&self) -> usize {
        self.manufacturers.iter().map(|(_, f)| f.len()).sum()
    }
    pub fn mode_count(&self) -> usize {
        self.manufacturers.iter().flat_map(|(_, f)| f.iter()).map(|f| f.modes.len()).sum()
    }
    /// Sortiert Hersteller und Fixtures nach Bytewert (strcmp, wie im Swisson-Original).
    /// Wichtig: Das XMT sucht gepatchte Fixtures beim Laden per Name – bei anderer
    /// Reihenfolge (z.B. ohne Gross-/Kleinschreibung) findet es sie nicht („?“ im Patch).
    pub fn sort(&mut self) {
        self.manufacturers.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        for (_, f) in &mut self.manufacturers {
            f.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
        }
    }
}

impl Library {
    pub fn view(&self) -> View<'_> {
        View {
            source: self.source.clone(),
            date: self.date.clone(),
            attrs: &self.attrs,
            manufacturers: self.manufacturers.iter().map(|m| (m.name.as_str(), m.fixtures.iter().collect())).collect(),
        }
    }
}

/// Prüft eine Library auf Einschränkungen des Formats. Gibt Liste von Problemen zurück.
pub fn validate(lib: &View) -> Vec<String> {
    let mut p = Vec::new();
    if lib.source.len() > MAX_HEADER_TEXT {
        p.push(crate::tr!("Header-Name ist {} Byte lang (max. {MAX_HEADER_TEXT})", "Header name is {} bytes long (max. {MAX_HEADER_TEXT})", lib.source.len()));
    }
    if lib.date.len() > MAX_HEADER_TEXT {
        p.push(crate::tr!("Datum ist {} Byte lang (max. {MAX_HEADER_TEXT})", "Date is {} bytes long (max. {MAX_HEADER_TEXT})", lib.date.len()));
    }
    for (mname, fixtures) in &lib.manufacturers {
        if mname.len() > MAX_MFR_NAME {
            p.push(crate::tr!("Herstellername '{mname}' zu lang (max. {MAX_MFR_NAME} Byte)", "Manufacturer name '{mname}' too long (max. {MAX_MFR_NAME} bytes)"));
        }
        if fixtures.len() > u16::MAX as usize {
            p.push(crate::tr!("Hersteller '{mname}' hat zu viele Fixtures", "Manufacturer '{mname}' has too many fixtures"));
        }
        for f in fixtures {
            if f.name.len() > MAX_FIX_NAME {
                p.push(crate::tr!("Fixture-Name '{}' zu lang (max. {MAX_FIX_NAME} Byte)", "Fixture name '{}' too long (max. {MAX_FIX_NAME} bytes)", f.name));
            }
            if f.modes.is_empty() {
                p.push(format!("{mname} / {}: keine Modes", f.name));
            }
            if f.modes.len() > u16::MAX as usize {
                p.push(crate::tr!("{mname} / {}: zu viele Modes", "{mname} / {}: too many modes", f.name));
            }
            for mo in &f.modes {
                if mo.channels.is_empty() {
                    p.push(crate::tr!("{mname} / {} / {}: Mode ohne Channels", "{mname} / {} / {}: mode without channels", f.name, mo.name));
                }
                if mo.channels.len() > MAX_FOOTPRINT {
                    p.push(format!("{mname} / {} / {}: {} Channels (max. {MAX_FOOTPRINT})", f.name, mo.name, mo.channels.len()));
                }
                for c in &mo.channels {
                    if c.attr.len() > MAX_ATTR_NAME {
                        p.push(crate::tr!("Attributname '{}' zu lang (max. {MAX_ATTR_NAME} Byte)", "Attribute name '{}' too long (max. {MAX_ATTR_NAME} bytes)", c.attr));
                    }
                    if c.byte > 3 {
                        p.push(format!("{} / {}: Byte-Index {} > 3", f.name, mo.name, c.byte));
                    }
                    if let Some(rs) = &c.ranges {
                        if rs.len() > 255 * 255 {
                            p.push(crate::tr!("{} / {}: zu viele Ranges", "{} / {}: too many ranges", f.name, mo.name));
                        }
                    }
                }
            }
        }
    }
    p.dedup();
    p
}

fn put_fixed(out: &mut [u8], p: usize, len: usize, s: &str) {
    let b = s.as_bytes();
    let n = b.len().min(len - 1);
    out[p..p + n].copy_from_slice(&b[..n]);
}

/// Schreibt die Library in der gegebenen Reihenfolge (vorher `View::sort` aufrufen).
/// Fehlende Attribute werden an die Tabelle angehängt.
/// Layout identisch zu sflio.py (Dedup von Channel-Listen, Range-Sets und Strings).
pub fn write(lib: &View) -> Result<Vec<u8>, SflError> {
    let problems = validate(lib);
    if !problems.is_empty() {
        return err(problems.join("\n"));
    }
    let mut attrs: Vec<&str> = lib.attrs.iter().map(|s| s.as_str()).collect();
    if attrs.is_empty() {
        attrs.push("");
    }
    let mut aidx: FxMap<&str, u16> = attrs.iter().enumerate().map(|(i, a)| (*a, i as u16)).collect();
    let fixtures: Vec<(usize, &Fixture)> = lib
        .manufacturers
        .iter()
        .enumerate()
        .flat_map(|(mi, (_, f))| f.iter().map(move |f| (mi, *f)))
        .collect();
    let modes: Vec<&Mode> = fixtures.iter().flat_map(|(_, f)| f.modes.iter()).collect();
    for m in &modes {
        for c in &m.channels {
            if !aidx.contains_key(c.attr.as_str()) {
                if attrs.len() >= u16::MAX as usize {
                    return err(crate::tr!("Zu viele Attribute", "Too many attributes"));
                }
                aidx.insert(c.attr.as_str(), attrs.len() as u16);
                attrs.push(c.attr.as_str());
            }
        }
    }
    let (nfix, nmode) = (fixtures.len(), modes.len());

    let o_mfr = HEADER_SIZE;
    let o_fix = o_mfr + MFR_SIZE * lib.manufacturers.len();
    let o_mode = o_fix + FIX_SIZE * nfix;
    let o_attr = o_mode + MODE_SIZE * nmode;
    let o_ch = o_attr + ATTR_SIZE * attrs.len();

    // Channel-Listen deduplizieren
    let mut chblob: Vec<&Channel> = Vec::new();
    let mut chidx: FxMap<&[Channel], usize> = FxMap::default();
    let mut mode_ch = Vec::with_capacity(nmode);
    for m in &modes {
        let key: &[Channel] = &m.channels;
        let idx = *chidx.entry(key).or_insert_with(|| {
            let i = chblob.len();
            chblob.extend(m.channels.iter());
            i
        });
        mode_ch.push(idx);
    }
    // Range-Sets deduplizieren
    let mut rsets: Vec<&Vec<Range>> = Vec::new();
    let mut ridx: FxMap<&Vec<Range>, usize> = FxMap::default();
    let mut rsize = 0usize;
    for c in &chblob {
        if let Some(rs) = &c.ranges {
            if !ridx.contains_key(rs) {
                ridx.insert(rs, rsize);
                rsize += 4 + 8 * rs.len();
                rsets.push(rs);
            }
        }
    }
    let o_rng = o_ch + CH_SIZE * chblob.len();
    let o_str = o_rng + rsize;

    // String-Pool
    let mut strs: Vec<u8> = Vec::new();
    let mut sidx: FxMap<&str, usize> = FxMap::default();
    fn s_add<'a>(s: &'a str, strs: &mut Vec<u8>, sidx: &mut FxMap<&'a str, usize>) {
        if !sidx.contains_key(s) {
            sidx.insert(s, strs.len());
            strs.extend_from_slice(s.as_bytes());
            strs.push(0);
        }
    }
    for m in &modes {
        s_add(&m.name, &mut strs, &mut sidx);
    }
    for rs in &rsets {
        for r in rs.iter() {
            s_add(&r.name, &mut strs, &mut sidx);
        }
    }

    let total = o_str + strs.len();
    if total > u32::MAX as usize {
        return err(crate::tr!("Library zu gross", "Library too large"));
    }
    let mut out = vec![0u8; total];
    let w32 = |out: &mut [u8], p: usize, v: u32| out[p..p + 4].copy_from_slice(&v.to_le_bytes());
    let w16 = |out: &mut [u8], p: usize, v: u16| out[p..p + 2].copy_from_slice(&v.to_le_bytes());

    out[0..4].copy_from_slice(b"SWFL");
    let hdr = [
        1u32,
        HEADER_SIZE as u32,
        total as u32,
        0,
        (lib.manufacturers.len() as u32) | ((attrs.len() as u32) << 16),
        nfix as u32,
        nmode as u32,
        o_mfr as u32,
        o_fix as u32,
        o_mode as u32,
        o_ch as u32,
        o_attr as u32,
        o_rng as u32,
        o_str as u32,
        strs.len() as u32,
    ];
    for (i, v) in hdr.iter().enumerate() {
        w32(&mut out, 4 + i * 4, *v);
    }
    put_fixed(&mut out, 0x40, 32, &lib.source);
    put_fixed(&mut out, 0x60, 32, &lib.date);

    let mut fi = 0u32;
    for (i, (mname, fx)) in lib.manufacturers.iter().enumerate() {
        let p = o_mfr + i * MFR_SIZE;
        put_fixed(&mut out, p, 48, mname);
        w32(&mut out, p + 48, fi);
        w32(&mut out, p + 52, fx.len() as u32);
        fi += fx.len() as u32;
    }
    let mut mi_ = 0u32;
    for (k, (mi, f)) in fixtures.iter().enumerate() {
        let q = o_fix + k * FIX_SIZE;
        put_fixed(&mut out, q, 96, &f.name);
        w32(&mut out, q + 96, mi_);
        w16(&mut out, q + 100, *mi as u16);
        w16(&mut out, q + 102, f.modes.len() as u16);
        w16(&mut out, q + 104, f.rdm_manufacturer);
        w16(&mut out, q + 106, f.rdm_model);
        mi_ += f.modes.len() as u32;
    }
    for (k, m) in modes.iter().enumerate() {
        let p = o_mode + k * MODE_SIZE;
        let n = m.channels.len() as u16;
        w32(&mut out, p, (o_str + sidx[m.name.as_str()]) as u32);
        w32(&mut out, p + 4, (o_ch + CH_SIZE * mode_ch[k]) as u32);
        w16(&mut out, p + 8, n);
        w16(&mut out, p + 10, n);
        w16(&mut out, p + 14, m.personality);
    }
    for (i, a) in attrs.iter().enumerate() {
        put_fixed(&mut out, o_attr + i * ATTR_SIZE, ATTR_SIZE, a);
    }
    for (c, ch) in chblob.iter().enumerate() {
        let p = o_ch + CH_SIZE * c;
        w16(&mut out, p, aidx[ch.attr.as_str()]);
        w16(&mut out, p + 2, ch.byte);
        let rp = ch.ranges.as_ref().map(|rs| (o_rng + ridx[rs]) as u32).unwrap_or(0);
        w32(&mut out, p + 4, rp);
    }
    for rs in &rsets {
        let p = o_rng + ridx[*rs];
        w32(&mut out, p, rs.len() as u32);
        for (j, r) in rs.iter().enumerate() {
            let e = p + 4 + 8 * j;
            out[e] = r.from;
            out[e + 1] = r.to;
            w16(&mut out, e + 2, r.flags);
            w32(&mut out, e + 4, (o_str + sidx[r.name.as_str()]) as u32);
        }
    }
    out[o_str..].copy_from_slice(&strs);
    let crc = crc32fast::hash(&out);
    w32(&mut out, 0x10, crc);
    Ok(out)
}
