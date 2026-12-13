# XMT SFL Library Manager

Build your own fixture library for the **Swisson XMT-500** DMX/RDM tester – pick the manufacturers and
fixtures you actually use, add missing fixtures from GDTF, QLC+, Open Fixture Library, Avolites or
grandMA2, patch them and copy everything straight onto the XMT.

Runs on **macOS, Windows and Linux**. The interface is available in **English and German**.

![Main window](docs/screenshots/main.png)

> This is an independent community project. It is not affiliated with, endorsed by or supported by
> Swisson. Always keep a copy of the original Swisson `LIBRARY.SFL`.

## Contents
- [What's new](CHANGELOG.md)
- [Features](#features)
- [Download and installation](#download-and-installation)
  - [macOS](#macos)
  - [Windows](#windows)
  - [Linux](#linux)
- [Getting started](#getting-started)
- [Fixture sources](#fixture-sources)
- [Good to know](#good-to-know)
- [Development](#development)

## Features
- **Load the Swisson base library** (`LIBRARY.SFL`) and browse it as a manufacturer tree.
- **Choose what goes on the XMT:** tick whole manufacturers or single fixtures. A fixture always comes
  with all of its modes. The right-hand column *On the XMT* previews exactly what will be transferred.
- **Detail view** of every mode: DMX channels, attributes, coarse/fine bytes, value ranges, RDM IDs and
  personality.
- **Fixture Finder:** search about 2,400 built-in fixtures (QLC+ and Open Fixture Library), GDTF Share
  (with your free account) and the Avolites Titan library – just pick the official Titan installer (`.exe`),
  the app extracts the personalities itself. Every match has a full preview before importing.
- **File import** (or drag and drop): GDTF (`.gdtf`), grandMA2 XML (beta), QLC+ (`.qxf`),
  Open Fixture Library (`.json`) and Avolites personalities (`.d4`).
- **Fixture builder** for your own fixtures, or copy an existing fixture as a template.
- **Patch:** patch fixtures with number, mode and DMX address, check for overlaps, and open or save the
  XMT's `PATCH.BIN`.
- **Transfer to the XMT** in one click, with progress bar, optional backup of the previous library and
  patch (folder of your choice), and verification after writing.
- **Project files** (`.sflproj`) keep your selection, imported/custom fixtures and patch separate from the
  Swisson file – when Swisson releases a new base library, load it and open your project again.
- **Custom library name** (up to 31 characters), shown on the XMT after loading.

| Fixture Finder | Patch |
|---|---|
| ![Fixture Finder](docs/screenshots/finder.png) | ![Patch](docs/screenshots/patch.png) |

| Fixture builder | Transfer to XMT |
|---|---|
| ![Fixture builder](docs/screenshots/builder.png) | ![Transfer to XMT](docs/screenshots/transfer.png) |

## Download and installation
Download the installer for your system from the
**[Releases page](https://github.com/its-Blackpoint/XMT-SFL-Library-Manager/releases/latest)**
(section *Assets*).

| System | File |
|---|---|
| macOS with Apple chip (M1, M2, M3 …) | `XMT.SFL.Library.Manager_<version>_aarch64.dmg` |
| macOS with Intel chip | `XMT.SFL.Library.Manager_<version>_x64.dmg` |
| Windows 10/11 | `XMT.SFL.Library.Manager_<version>_x64-setup.exe` (or the `.msi`) |
| Linux (Ubuntu, Debian …) | `.deb` |
| Linux (Fedora, openSUSE …) | `.rpm` |
| Linux (any distribution) | `.AppImage` |

Not sure which Mac you have? Apple menu  → *About This Mac*: "Chip: Apple …" means Apple chip,
"Processor: Intel …" means Intel.

The app is free and not signed with a paid Apple or Microsoft developer certificate. That is why
macOS and Windows show a warning the first time you open it. The steps below show how to open it anyway.

### macOS
1. Open the downloaded `.dmg` file.
2. Drag **XMT SFL Library Manager** into the **Applications** folder.
3. Open the app from *Applications*. macOS says it cannot verify the app – close the message
   (**Done**), do **not** move the app to the trash.
4. Open **System Settings → Privacy & Security**, scroll down to **Security** and click
   **Open Anyway** next to the message about *XMT SFL Library Manager*. Confirm with your password.
5. From now on the app opens normally with a double-click.

These steps follow Apple's guide
[Open a Mac app from an unknown developer](https://support.apple.com/guide/mac-help/mh40616/mac).

### Windows
1. Run the downloaded `…_x64-setup.exe`.
2. If *Windows protected your PC* appears, click **More info** and then **Run anyway**.
3. Follow the installer. The app appears in the Start menu as **XMT SFL Library Manager**.

### Linux
**Ubuntu / Debian (`.deb`)**
```bash
sudo apt install ./XMT.SFL.Library.Manager_<version>_amd64.deb
```

**Fedora / openSUSE (`.rpm`)**
```bash
sudo dnf install ./XMT.SFL.Library.Manager-<version>-1.x86_64.rpm     # Fedora
sudo zypper install ./XMT.SFL.Library.Manager-<version>-1.x86_64.rpm  # openSUSE
```

**AppImage (any distribution)**
```bash
chmod +x XMT.SFL.Library.Manager_<version>_amd64.AppImage
./XMT.SFL.Library.Manager_<version>_amd64.AppImage
```
If the AppImage does not start on Ubuntu, install the FUSE 2 library: `sudo apt install libfuse2t64`
(Ubuntu 24.04 and newer) or `sudo apt install libfuse2` (Ubuntu 22.04).

**XMT access on Linux:** the XMT appears as a USB drive. Most desktops mount it automatically under
`/media/<user>` or `/run/media/<user>`; the app finds it there by its `FIXTURES` folder.

## Getting started
1. **Get the Swisson base library.** Copy `FIXTURES/LIBRARY.SFL` from your XMT (connected via USB in
   mass storage mode) to your computer.
2. **Load it:** click **Load base library** and choose the file.
3. **Choose your fixtures:** click **None**, then tick the manufacturers or fixtures you need.
   The column *On the XMT* shows the result.
4. **Add missing fixtures** with the **Fixture Finder** or **New fixture**.
5. **Optional – patch:** click **Patch**, choose a fixture, mode, count and start address, click **Add**.
6. **Name your library** in *Library name* (e.g. "My Library").
7. **Save the project** so you can change it later.
8. **Transfer:** connect the XMT via USB, enable mass storage mode on the XMT and click
   **Transfer to XMT**. When it's done, eject the drive safely before unplugging the XMT.

The language can be switched at the bottom right (🌐 English / Deutsch) – [German screenshot](docs/screenshots/main_de.png).

## Fixture sources
| Source | How |
|---|---|
| **QLC+ Fixture Library** | Built in (offline), Apache License 2.0 |
| **Open Fixture Library** | Built in (offline), MIT License |
| **GDTF Share** | Log in with your free [gdtf-share.com](https://gdtf-share.com) account in the Fixture Finder. Credentials can be stored in the system keychain. |
| **Avolites Titan** | Download the *Titan Fixture Library* installer (`TitanFixtureLibrary….exe`) from [personalities.avolites.com](https://personalities.avolites.com) and choose it in the Fixture Finder with **Choose Titan installer (.exe)**. The app extracts only the personalities (`.d4`) with the built-in 7-Zip – nothing is installed, and this works on macOS and Linux too. A folder with already extracted `.d4` files works as well. The Avolites data is not distributed with this app. |
| **grandMA2** (beta) | Export the fixture type as XML in grandMA2 / onPC and import the file. One mode per file; several files of the same fixture are merged. Compressed `.xmlp` library files are not supported. |
| **GDTF files** | Import any `.gdtf` file, e.g. from the manufacturer's website. |

Imported fixtures are converted to the XMT's attribute names. GDTF import was checked against Swisson's
own conversion. Imports from QLC+, OFL, Avolites and grandMA2 are mapped automatically – check the
preview, especially for unusual fixtures.

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for licenses of the built-in data.

## Good to know
- The XMT only loads the library if it is named exactly **`LIBRARY.SFL`** and is in the folder
  **`FIXTURES`**. *Transfer to XMT* takes care of that; when exporting to a file, keep the name.
- The patch lives in **`PATCH/PATCH.BIN`** on the XMT. The XMT supports one patch file; keep several
  patches as separate project files.
- Patched fixtures are linked to the library by manufacturer, fixture and mode name. If a patched
  fixture is not in the library on the XMT, the XMT shows "?" as type – the patch dialog warns about this.
- Before overwriting, the app backs up the previous `LIBRARY.SFL` and `PATCH.BIN` from the XMT to your
  computer – by default into the app's data folder (subfolder `XMT-Backups`). In the *Transfer to XMT*
  dialog you can choose another folder or switch the backup off; the setting is remembered.

## Development
Requirements: [Rust](https://rustup.rs), Node.js (LTS) and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

The app ships the official 7-Zip console program as a sidecar (for the Avolites installer). Fetch it once
before building – `tools/fetch-7zip.sh` on macOS/Linux, `tools/fetch-7zip.ps1` on Windows. It is saved in
`src-tauri/binaries/` (not in git).

```bash
./tools/fetch-7zip.sh   # Windows: powershell -File tools\fetch-7zip.ps1
npm install
npm run dev      # start the app in development mode
npm run build    # build an installer for the current system
```

Tests (Rust core against real files, skipped when the variables are not set):
```bash
cd src-tauri
SFL_BASE=/path/LIBRARY.SFL GDTF_DIR=/path/to/gdtfs PATCH_BIN=/path/PATCH.BIN cargo test --release
```

Installers for all systems are built by GitHub Actions: **Actions → Release → Run workflow**. The
workflow builds macOS (Apple Silicon + Intel), Windows and Linux and puts the installers into a draft
release.

### Project structure
- `src-tauri/src/sfl.rs` – reader/writer for the Swisson library format (SWFL v1)
- `src-tauri/src/patch.rs` – patch file (`PATCH.BIN`, SWPT v1)
- `src-tauri/src/gdtf.rs` – GDTF import
- `src-tauri/src/convert/` – converters for QLC+, Open Fixture Library, grandMA2 and Avolites (`.d4`);
  attribute mapping in `classify.rs`
- `src-tauri/src/gdtfshare.rs` – GDTF Share API client
- `src-tauri/src/finder.rs` – search across all sources
- `src-tauri/src/catalog.rs` + `catalog/catalog.json.gz` – built-in catalog (`examples/build_catalog.rs`)
- `src-tauri/src/xmt.rs` – find the XMT drive, backup, transfer with progress
- `src-tauri/src/workspace.rs` – base library + extras, composing the export library
- `src-tauri/src/api.rs` – application logic (without Tauri, testable)
- `src-tauri/src/i18n.rs` – language of messages from the Rust core
- `src-tauri/src/sevenzip.rs` – extract the Titan installer with the bundled 7-Zip
- `src-tauri/src/settings.rs` – app settings (backup on transfer)
- `src-tauri/src/lib.rs` – Tauri commands
- `src/` – user interface (HTML/CSS/JS, no build step); translations in `src/i18n.js`
- `src-tauri/examples/devserver.rs` – browser test server using the same logic
