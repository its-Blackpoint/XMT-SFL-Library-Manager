# Changelog

## v0.7.0 – first public release (2026-12-13)
First official release of **XMT SFL Library Manager** for the Swisson XMT-500.

### Library
- Load the Swisson base library (`LIBRARY.SFL`) and browse it as a manufacturer tree.
- Choose manufacturers and fixtures for the XMT (a fixture always comes with all of its modes); the column
  *On the XMT* previews exactly what will be transferred.
- Detail view of every mode: DMX channels, attributes, coarse/fine bytes, value ranges, RDM IDs, personality.
- Custom library name (shown on the XMT), export as `LIBRARY.SFL`.
- Project files (`.sflproj`) keep selection, imported/custom fixtures and patch separate from the Swisson file.

### Fixture sources
- Fixture Finder with about 2,400 built-in fixtures (QLC+ and Open Fixture Library).
- GDTF Share with your own free account (credentials optionally in the system keychain).
- Avolites Titan: choose the official Titan Fixture Library installer (`.exe`) – the app extracts only the
  personalities (`.d4`) with the bundled 7-Zip, on macOS, Windows and Linux.
- File import: GDTF, grandMA2 XML (beta), QLC+ `.qxf`, OFL `.json`, Avolites `.d4`.
- Fixture builder for your own fixtures, or copy an existing fixture as a template.

### Patch
- Patch fixtures with number, mode and address; checks for overlaps, address range and name length.
- Open and save the XMT's `PATCH.BIN`; transferred together with the library into `PATCH/PATCH.BIN`.

### Transfer to the XMT
- Detects the XMT in mass storage mode, writes `FIXTURES/LIBRARY.SFL` with progress bar and verifies it.
- Optional backup of the previous library and patch, in a folder of your choice.

### Other
- Interface in English and German.
- Fixtures are sorted exactly like in the Swisson library – required so that the XMT finds patched
  fixtures after a restart.

### Known limitations
- The apps are not signed with a paid Apple/Microsoft certificate – see the installation guide in the README.
- grandMA2 XML import is beta and not yet tested with many real exports.
- GDTF Share login has only been tested against the published API documentation.
