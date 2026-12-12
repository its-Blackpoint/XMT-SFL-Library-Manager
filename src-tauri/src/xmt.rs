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

/// Schreibt `data` als LIBRARY.SFL in `fixtures_dir`. Eine bestehende Datei wird vorher nach
/// `backup_dir` kopiert. Gibt den Backup-Pfad zurück. Prüft die geschriebene Datei durch Zurücklesen.
pub fn write_library(fixtures_dir: &Path, data: &[u8], backup_dir: &Path, stamp: &str) -> Result<Option<PathBuf>, String> {
    if !fixtures_dir.is_dir() {
        return Err(format!("Ordner {} nicht gefunden – ist der XMT noch verbunden?", fixtures_dir.display()));
    }
    let mut backup = None;
    let target = match library_file(fixtures_dir) {
        Some(existing) => {
            std::fs::create_dir_all(backup_dir).map_err(|e| format!("Backup-Ordner nicht anlegbar: {e}"))?;
            let b = backup_dir.join(format!("LIBRARY_{stamp}.SFL"));
            std::fs::copy(&existing, &b).map_err(|e| format!("Backup der bestehenden Library fehlgeschlagen: {e}"))?;
            backup = Some(b);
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
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&target).map_err(|e| format!("Schreiben auf den XMT fehlgeschlagen: {e}"))?;
        f.write_all(data).map_err(|e| format!("Schreiben auf den XMT fehlgeschlagen: {e}"))?;
        f.sync_all().map_err(|e| format!("Schreiben auf den XMT nicht abgeschlossen: {e}"))?;
    }
    let back = std::fs::read(&target).map_err(|e| format!("Kontrolle fehlgeschlagen: {e}"))?;
    if back != data {
        return Err("Kontrolle fehlgeschlagen: Datei auf dem XMT weicht ab. Bitte erneut exportieren.".into());
    }
    Ok(backup)
}
