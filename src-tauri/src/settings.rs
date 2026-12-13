//! App-Einstellungen (JSON im App-Datenordner): Backup beim Übertragen auf den XMT.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Bisherige LIBRARY.SFL / PATCH.BIN vor dem Überschreiben sichern
    pub backup_enabled: bool,
    /// Eigener Backup-Ordner; None = Standard (App-Datenordner/XMT-Backups)
    pub backup_dir: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { backup_enabled: true, backup_dir: None }
    }
}

const FILE: &str = "settings.json";

pub fn default_backup_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("XMT-Backups")
}

pub fn load(data_dir: &Path) -> Settings {
    std::fs::read(data_dir.join(FILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save(data_dir: &Path, s: &Settings) -> Result<(), String> {
    std::fs::create_dir_all(data_dir).map_err(|e| crate::tr!("Einstellungen nicht speicherbar: {e}", "Settings could not be saved: {e}"))?;
    let json = serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(data_dir.join(FILE), json).map_err(|e| crate::tr!("Einstellungen nicht speicherbar: {e}", "Settings could not be saved: {e}"))
}

/// Backup-Ordner, der beim Übertragen benutzt wird; None = kein Backup
pub fn effective_backup_dir(data_dir: &Path, s: &Settings) -> Option<PathBuf> {
    if !s.backup_enabled {
        return None;
    }
    Some(match &s.backup_dir {
        Some(d) if !d.trim().is_empty() => PathBuf::from(d),
        _ => default_backup_dir(data_dir),
    })
}

/// Für die Oberfläche: Einstellungen plus aufgelöster Standard-Ordner
#[derive(Debug, Serialize)]
pub struct SettingsView {
    #[serde(flatten)]
    pub settings: Settings,
    pub default_backup_dir: String,
}

pub fn view(data_dir: &Path) -> SettingsView {
    SettingsView {
        settings: load(data_dir),
        default_backup_dir: default_backup_dir(data_dir).to_string_lossy().into_owned(),
    }
}
