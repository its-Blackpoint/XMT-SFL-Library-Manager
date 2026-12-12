# SFL Library Manager

Library Manager für die Fixture-Library des Swisson XMT-500 (`LIBRARY.SFL`).
Läuft auf macOS, Windows und Linux (Tauri v2: Rust-Kern + Web-Oberfläche).

## Funktionen
- Swisson-Basis-Library laden (`LIBRARY.SFL`)
- Hersteller-Baum mit Auswahl pro Hersteller / Fixture (ein Fixture kommt immer mit allen Modes)
- Detailansicht: Modes, Channels (Attribut, Coarse/Fine), Ranges, RDM-IDs und Personality
- **Fixture Finder:** Suche in rund 2400 Fixtures aus offenen Libraries (QLC+, Open Fixture Library),
  die offline in der App enthalten sind – mit Vorschau aller Modes und Channels, Mehrfachauswahl
  und Hinweis, ob das Fixture schon in der Swisson-Basis ist. Siehe `THIRD_PARTY_NOTICES.md`.
- Datei-Import im Fixture Finder (oder per Drag & Drop): GDTF (`.gdtf`), grandMA2-XML (Beta, pro Datei
  ein Mode, mehrere Dateien eines Fixtures werden zusammengeführt), QLC+ (`.qxf`), OFL (`.json`)
- GDTF-Import (`.gdtf`), Hersteller wird automatisch einem bestehenden zugeordnet
  (z.B. „Robe lighting s.r.o.“ → „Robe Lighting“). Ein Import mit gleichem Hersteller + Namen
  ersetzt das Fixture aus der Basis.
- Fixture-Builder für eigene Fixtures (oder ein Basis-Fixture als Vorlage kopieren)
- Projektdatei `.sflproj` (JSON): Auswahl, Library-Name, eigene/importierte Fixtures und Pfad
  zur Basis-Library – getrennt von der Swisson-Datei. Neue Swisson-Library laden, Projekt drüber, exportieren.
- Export als `LIBRARY.SFL` mit eigenem Library-Namen (max. 31 Zeichen, wird am XMT angezeigt),
  z.B. „Meine Library“
- **Direkt auf den XMT übertragen:** XMT per USB im Massenspeicher-Modus verbinden, „Auf XMT übertragen“.
  Die App findet das Laufwerk am Ordner `FIXTURES`, sichert eine vorhandene `LIBRARY.SFL` auf dem
  Computer (App-Datenordner, Unterordner `XMT-Backups`), schreibt die neue Library und prüft sie
  durch Zurücklesen. Danach das Laufwerk sicher auswerfen.

**Wichtig:** Der XMT-500 lädt die Datei nur, wenn sie exakt `LIBRARY.SFL` heisst und im Ordner
`FIXTURES` liegt.

## Entwickeln
Voraussetzungen: [Rust](https://rustup.rs), Node.js (LTS) und die
[Tauri-Voraussetzungen](https://v2.tauri.app/start/prerequisites/) für dein System.

```bash
npm install
npm run dev      # App im Entwicklungsmodus starten
npm run build    # Installer für das aktuelle System bauen
```

Tests (Rust-Kern gegen echte Dateien):
```bash
cd src-tauri
SFL_BASE=/pfad/LIBRARY.SFL GDTF_DIR=/pfad/zu/gdtfs cargo test --release
```

## Installer für alle Systeme
Repository auf GitHub pushen, dann unter **Actions → Release → Run workflow** starten.
Der Workflow baut macOS (Apple Silicon + Intel), Windows und Linux und legt die Installer
als Entwurf in einem GitHub Release ab. Die Builds sind nicht signiert: macOS zeigt beim ersten
Start eine Warnung (Rechtsklick → Öffnen), Windows SmartScreen ebenfalls.

## Aufbau
- `src-tauri/src/sfl.rs` – Reader/Writer für das SWFL-Format v1
- `src-tauri/src/gdtf.rs` – GDTF-Import
- `src-tauri/src/convert/` – Konverter für QLC+, Open Fixture Library und grandMA2 (Attribut-Zuordnung in `classify.rs`)
- `src-tauri/src/catalog.rs` + `catalog/catalog.json.gz` – eingebauter Katalog (`examples/build_catalog.rs`)
- `src-tauri/src/xmt.rs` – XMT-Laufwerk finden, Backup, Übertragung
- `src-tauri/src/workspace.rs` – Basis + Extras, Zusammenstellen der Export-Library
- `src-tauri/src/api.rs` – App-Logik (ohne Tauri, testbar)
- `src-tauri/src/lib.rs` – Tauri-Commands
- `src/` – Oberfläche (HTML/CSS/JS, ohne Build-Schritt)
- `src-tauri/examples/devserver.rs` – Browser-Testserver mit derselben Logik
