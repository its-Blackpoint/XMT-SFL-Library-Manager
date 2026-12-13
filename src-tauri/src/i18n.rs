//! Sprache für Meldungen aus dem Rust-Kern (Deutsch / Englisch).
//! Die Oberfläche setzt die Sprache beim Start und beim Umschalten per `set_language`.

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// Setzt die Sprache: alles, was mit "en" beginnt, ist Englisch, sonst Deutsch.
pub fn set(lang: &str) {
    ENGLISH.store(lang.to_ascii_lowercase().starts_with("en"), Ordering::Relaxed);
}

pub fn is_en() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// `tr!("Deutsch {x}", "English {x}", args…)` – formatiert je nach eingestellter Sprache.
#[macro_export]
macro_rules! tr {
    ($de:literal, $en:literal $(, $a:expr)* $(,)?) => {
        if $crate::i18n::is_en() { format!($en $(, $a)*) } else { format!($de $(, $a)*) }
    };
}
