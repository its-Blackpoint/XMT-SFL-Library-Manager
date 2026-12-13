//! Titan-Fixture-Library-Installer (NSIS, .exe) mit dem mitgelieferten 7-Zip auspacken.
//! Es werden nur die .d4-Personalities entpackt (nicht die Capture-Library usw.).
//!
//! 7-Zip liegt als Sidecar neben der App (`7zz` bzw. `7zz.exe` + `7z.dll` unter Windows).
//! Für Tests/Entwicklung kann der Pfad mit der Umgebungsvariable `SFL_7ZZ` gesetzt werden.

use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
const EXE: &str = "7zz.exe";
#[cfg(not(windows))]
const EXE: &str = "7zz";

/// Sucht das 7-Zip-Programm: SFL_7ZZ, neben der App, sonst im PATH.
pub fn locate() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("SFL_7ZZ") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        let p = dir.join(EXE);
        if p.is_file() {
            return Some(p);
        }
    }
    for name in ["7zz", "7z"] {
        if let Ok(out) = command(Path::new(name)).arg("i").output() {
            if out.status.success() {
                return Some(PathBuf::from(name));
            }
        }
    }
    None
}

fn command(bin: &Path) -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut c = Command::new(bin);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW – kein Konsolenfenster
    }
    c
}

/// Ordner im Installer, in dem die meisten .d4-Dateien direkt liegen (z.B. `$_3_`).
fn d4_folder(listing: &str) -> Option<(String, usize)> {
    let mut count: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for line in listing.lines() {
        let Some(path) = line.strip_prefix("Path = ") else { continue };
        let path = path.replace('\\', "/");
        if !path.to_ascii_lowercase().ends_with(".d4") {
            continue;
        }
        let dir = path.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();
        *count.entry(dir).or_default() += 1;
    }
    count.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
}

/// Entpackt die .d4-Dateien aus `installer` nach `out` (wird vorher geleert).
/// Gibt den Ordner mit den .d4-Dateien und deren Anzahl zurück.
pub fn extract_titan_d4(installer: &Path, out: &Path) -> Result<(PathBuf, usize), String> {
    let bin = locate().ok_or_else(|| {
        crate::tr!(
            "7-Zip wurde nicht gefunden – bitte die App neu installieren.",
            "7-Zip was not found – please reinstall the app."
        )
    })?;
    // Inhalt auflisten und den Ordner mit den Personalities bestimmen
    let list = command(&bin)
        .args(["l", "-tnsis", "-ba", "-slt", "-sccUTF-8"])
        .arg(installer)
        .output()
        .map_err(|e| crate::tr!("7-Zip konnte nicht gestartet werden: {e}", "Could not start 7-Zip: {e}"))?;
    let listing = String::from_utf8_lossy(&list.stdout);
    let Some((folder, n)) = d4_folder(&listing) else {
        return Err(crate::tr!(
            "Keine .d4-Dateien im Installer gefunden. Ist das der Installer der Titan Fixture Library?",
            "No .d4 files found in the installer. Is this the Titan Fixture Library installer?"
        ));
    };
    if out.exists() {
        std::fs::remove_dir_all(out).map_err(|e| crate::tr!("Alter Library-Ordner nicht löschbar: {e}", "Cannot delete old library folder: {e}"))?;
    }
    std::fs::create_dir_all(out).map_err(|e| crate::tr!("Ordner nicht anlegbar: {e}", "Cannot create folder: {e}"))?;
    let pattern = if folder.is_empty() { "*.d4".to_string() } else { format!("{folder}/*.d4") };
    let res = command(&bin)
        .args(["x", "-tnsis", "-y", "-bso0", "-bsp0", "-sccUTF-8"])
        .arg(format!("-o{}", out.display()))
        .arg(installer)
        .arg(&pattern)
        .output()
        .map_err(|e| crate::tr!("7-Zip konnte nicht gestartet werden: {e}", "Could not start 7-Zip: {e}"))?;
    if !res.status.success() {
        let msg = String::from_utf8_lossy(&res.stderr).trim().to_string();
        return Err(crate::tr!("Entpacken fehlgeschlagen: {msg}", "Extraction failed: {msg}"));
    }
    let dir = if folder.is_empty() { out.to_path_buf() } else { out.join(&folder) };
    Ok((dir, n))
}

#[cfg(test)]
mod tests {
    #[test]
    fn picks_folder_with_most_d4() {
        let l = "Path = $_2_/Archive/a.xml\nPath = $_3_/A.d4\nPath = $_3_/B.d4\nPath = $_2_/old/C.d4\n";
        assert_eq!(super::d4_folder(l), Some(("$_3_".into(), 2)));
        assert_eq!(super::d4_folder("Path = x.txt\n"), None);
    }
}
