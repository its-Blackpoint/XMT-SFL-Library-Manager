//! Direkt-Export auf einen XMT-500 im Massenspeicher-Modus.
//! Erkennung: Laufwerk mit Ordner "FIXTURES" im Hauptverzeichnis (Gross-/Kleinschreibung egal).

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone)]
pub struct XmtTarget {
    /// Anzeigename des Laufwerks
    pub volume: String,
    /// Pfad zum FIXTURES-Ordner
    pub fixtures_dir: String,
    /// Bestehende LIBRARY.SFL (Grösse in Bytes), falls vorhanden
    pub existing_bytes: Option<u64>,
    /// Header-Name der bestehenden Library, falls lesbar
    pub existing_name: Option<String>,
}

fn candidate_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    // Für Tests: zusätzliche Wurzelordner (durch ':' bzw. ';' getrennt)
    if let Some(extra) = std::env::var_os("SFL_XMT_TEST_ROOTS") {
        roots.extend(std::env::split_paths(&extra));
    }
    #[cfg(target_os = "windows")]
    {
        for c in b'A'..=b'Z' {
            roots.push(PathBuf::from(format!("{}:\\", c as char)));
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(rd) = std::fs::read_dir("/Volumes") {
            roots.extend(rd.flatten().map(|e| e.path()));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let user = std::env::var("USER").unwrap_or_default();
        for base in [format!("/media/{user}"), format!("/run/media/{user}"), "/media".into(), "/mnt".into()] {
            if let Ok(rd) = std::fs::read_dir(&base) {
                roots.extend(rd.flatten().map(|e| e.path()));
            }
        }
    }
    roots
}

/// Sucht den FIXTURES-Ordner (Gross-/Kleinschreibung egal) direkt im Hauptverzeichnis
fn fixtures_dir(root: &Path) -> Option<PathBuf> {
    let rd = std::fs::read_dir(root).ok()?;
    rd.flatten()
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case("FIXTURES") && e.path().is_dir())
        .map(|e| e.path())
}

/// Sucht die bestehende LIBRARY.SFL (Gross-/Kleinschreibung egal)
pub fn library_file(dir: &Path) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    rd.flatten()
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case("LIBRARY.SFL") && e.path().is_file())
        .map(|e| e.path())
}

pub fn find_targets() -> Vec<XmtTarget> {
    let mut out = Vec::new();
    for root in candidate_roots() {
        let Some(dir) = fixtures_dir(&root) else { continue };
        let lib = library_file(&dir);
        let existing_bytes = lib.as_ref().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len());
        let existing_name = lib.as_ref().and_then(|p| {
            // Nur den Header lesen (Name bei 0x40)
            use std::io::Read;
            let mut f = std::fs::File::open(p).ok()?;
            let mut h = [0u8; 0x80];
            f.read_exact(&mut h).ok()?;
            if &h[0..4] != b"SWFL" {
                return None;
            }
            let end = h[0x40..0x60].iter().position(|&c| c == 0).unwrap_or(32);
            Some(String::from_utf8_lossy(&h[0x40..0x40 + end]).into_owned())
        });
        let volume = root
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| root.to_string_lossy().into_owned());
        out.push(XmtTarget { volume, fixtures_dir: dir.to_string_lossy().into_owned(), existing_bytes, existing_name });
    }
    out
}

/// Schreibt den Patch als PATCH/PATCH.BIN neben den FIXTURES-Ordner (Ordner wird bei Bedarf angelegt).
/// Eine bestehende PATCH.BIN wird vorher nach `backup_dir` kopiert. Kontrolle durch Zurücklesen.
pub fn write_patch(fixtures_dir: &Path, data: &[u8], backup_dir: Option<&Path>, stamp: &str) -> Result<Option<PathBuf>, String> {
    let root = fixtures_dir.parent().ok_or_else(|| crate::tr!("Laufwerk des XMT nicht bestimmbar", "Cannot determine the XMT drive"))?;
    let dir = std::fs::read_dir(root)
        .map_err(|e| crate::tr!("Laufwerk nicht lesbar: {e}", "Drive not readable: {e}"))?
        .flatten()
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case("PATCH") && e.path().is_dir())
        .map(|e| e.path())
        .unwrap_or_else(|| root.join("PATCH"));
    std::fs::create_dir_all(&dir).map_err(|e| crate::tr!("Ordner PATCH nicht anlegbar: {e}", "Cannot create folder PATCH: {e}"))?;
    let existing = std::fs::read_dir(&dir)
        .ok()
        .and_then(|rd| rd.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case("PATCH.BIN")).map(|e| e.path()));
    let mut backup = None;
    let target = match existing {
        Some(p) => {
            // Backup nur, wenn ein Backup-Ordner gesetzt ist (Einstellung „Backup“ aus → None)
            if let Some(backup_dir) = backup_dir {
                std::fs::create_dir_all(backup_dir).map_err(|e| crate::tr!("Backup-Ordner nicht anlegbar: {e}", "Cannot create backup folder: {e}"))?;
                let b = backup_dir.join(format!("PATCH_{stamp}.BIN"));
                std::fs::copy(&p, &b).map_err(|e| crate::tr!("Backup des bestehenden Patches fehlgeschlagen: {e}", "Backup of the existing patch failed: {e}"))?;
                backup = Some(b);
            }
            if let Ok(meta) = std::fs::metadata(&p) {
                let mut perm = meta.permissions();
                if perm.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    perm.set_readonly(false);
                    let _ = std::fs::set_permissions(&p, perm);
                }
            }
            p
        }
        None => dir.join("PATCH.BIN"),
    };
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&target).map_err(|e| crate::tr!("Patch schreiben fehlgeschlagen: {e}", "Writing patch failed: {e}"))?;
        f.write_all(data).map_err(|e| crate::tr!("Patch schreiben fehlgeschlagen: {e}", "Writing patch failed: {e}"))?;
        f.sync_all().map_err(|e| crate::tr!("Patch schreiben nicht abgeschlossen: {e}", "Writing patch not completed: {e}"))?;
    }
    if std::fs::read(&target).map_err(|e| crate::tr!("Kontrolle Patch fehlgeschlagen: {e}", "Patch verification failed: {e}"))? != data {
        return Err(crate::tr!("Kontrolle fehlgeschlagen: PATCH.BIN auf dem XMT weicht ab.", "Verification failed: PATCH.BIN on the XMT differs."));
    }
    Ok(backup)
}

/// Fortschritt einer Übertragung: Phase, erledigt, gesamt (Bytes; gesamt = 0 → unbestimmt)
#[derive(Serialize, Clone)]
pub struct Progress {
    pub phase: String,
    pub done: u64,
    pub total: u64,
}

const CHUNK: usize = 256 * 1024;

/// Schreibt `data` als LIBRARY.SFL in `fixtures_dir`. Eine bestehende Datei wird vorher nach
/// `backup_dir` kopiert. Gibt den Backup-Pfad zurück. Prüft die geschriebene Datei durch Zurücklesen.
pub fn write_library(fixtures_dir: &Path, data: &[u8], backup_dir: Option<&Path>, stamp: &str) -> Result<Option<PathBuf>, String> {
    write_library_progress(fixtures_dir, data, backup_dir, stamp, &mut |_| {})
}

/// Wie `write_library`, meldet aber den Fortschritt (Backup, Schreiben, Abschliessen, Kontrolle)
pub fn write_library_progress(fixtures_dir: &Path, data: &[u8], backup_dir: Option<&Path>, stamp: &str, progress: &mut dyn FnMut(Progress)) -> Result<Option<PathBuf>, String> {
    use std::io::{Read, Write};
    let mut report = |phase: &str, done: u64, total: u64| progress(Progress { phase: phase.into(), done, total });
    if !fixtures_dir.is_dir() {
        return Err(crate::tr!("Ordner {} nicht gefunden – ist der XMT noch verbunden?", "Folder {} not found – is the XMT still connected?", fixtures_dir.display()));
    }
    let mut backup = None;
    let target = match library_file(fixtures_dir) {
        Some(existing) => {
            // Backup nur, wenn ein Backup-Ordner gesetzt ist (Einstellung „Backup“ aus → None)
            if let Some(backup_dir) = backup_dir {
                std::fs::create_dir_all(backup_dir).map_err(|e| crate::tr!("Backup-Ordner nicht anlegbar: {e}", "Cannot create backup folder: {e}"))?;
                let b = backup_dir.join(format!("LIBRARY_{stamp}.SFL"));
                // Backup in Blöcken kopieren (vom XMT lesen kann langsam sein)
                let total = std::fs::metadata(&existing).map(|m| m.len()).unwrap_or(0);
                let err = |e: std::io::Error| crate::tr!("Backup der bestehenden Library fehlgeschlagen: {e}", "Backup of the existing library failed: {e}");
                let mut src = std::fs::File::open(&existing).map_err(err)?;
                let mut dst = std::fs::File::create(&b).map_err(err)?;
                let mut buf = vec![0u8; CHUNK];
                let mut done = 0u64;
                report(&crate::tr!("Sichere bisherige Library", "Backing up previous library"), 0, total);
                loop {
                    let n = src.read(&mut buf).map_err(err)?;
                    if n == 0 {
                        break;
                    }
                    dst.write_all(&buf[..n]).map_err(err)?;
                    done += n as u64;
                    report(&crate::tr!("Sichere bisherige Library", "Backing up previous library"), done, total);
                }
                dst.flush().map_err(err)?;
                backup = Some(b);
            }
            // Schreibschutz (z.B. FAT-Attribut) entfernen, sonst schlägt das Überschreiben fehl
            if let Ok(meta) = std::fs::metadata(&existing) {
                let mut perm = meta.permissions();
                if perm.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    perm.set_readonly(false);
                    let _ = std::fs::set_permissions(&existing, perm);
                }
            }
            existing // bestehenden Dateinamen beibehalten
        }
        None => fixtures_dir.join("LIBRARY.SFL"),
    };
    let total = data.len() as u64;
    {
        let err = |e: std::io::Error| crate::tr!("Schreiben auf den XMT fehlgeschlagen: {e}", "Writing to the XMT failed: {e}");
        let mut f = std::fs::File::create(&target).map_err(err)?;
        report(&crate::tr!("Schreibe auf den XMT", "Writing to the XMT"), 0, total);
        let mut done = 0u64;
        for c in data.chunks(CHUNK) {
            f.write_all(c).map_err(err)?;
            done += c.len() as u64;
            report(&crate::tr!("Schreibe auf den XMT", "Writing to the XMT"), done, total);
        }
        // Betriebssystem-Puffer auf das Gerät schreiben – kann bei USB-Speicher dauern
        report(&crate::tr!("Schliesse Schreibvorgang ab", "Finishing write"), 0, 0);
        f.sync_all().map_err(|e| crate::tr!("Schreiben auf den XMT nicht abgeschlossen: {e}", "Writing to the XMT not completed: {e}"))?;
    }
    // Kontrolle durch Zurücklesen
    let err = |e: std::io::Error| crate::tr!("Kontrolle fehlgeschlagen: {e}", "Verification failed: {e}");
    let mut f = std::fs::File::open(&target).map_err(err)?;
    let mut buf = vec![0u8; CHUNK];
    let mut pos = 0usize;
    report(&crate::tr!("Kontrolliere", "Verifying"), 0, total);
    loop {
        let n = f.read(&mut buf).map_err(err)?;
        if n == 0 {
            break;
        }
        if pos + n > data.len() || buf[..n] != data[pos..pos + n] {
            return Err(crate::tr!("Kontrolle fehlgeschlagen: Datei auf dem XMT weicht ab. Bitte erneut übertragen.", "Verification failed: the file on the XMT differs. Please transfer again."));
        }
        pos += n;
        report(&crate::tr!("Kontrolliere", "Verifying"), pos as u64, total);
    }
    if pos != data.len() {
        return Err(crate::tr!("Kontrolle fehlgeschlagen: Datei auf dem XMT ist unvollständig. Bitte erneut übertragen.", "Verification failed: the file on the XMT is incomplete. Please transfer again."));
    }
    Ok(backup)
}
