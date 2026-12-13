# Third-party data

XMT SFL Library Manager contains a built-in fixture catalog (`src-tauri/catalog/catalog.json.gz`)
that was converted into the app's own data model from the following open fixture libraries:

## QLC+ Fixture Library
- Source: https://github.com/mcallegari/qlcplus (folder `resources/fixtures`)
- License: Apache License 2.0 – https://www.apache.org/licenses/LICENSE-2.0
- Copyright: the authors of the individual fixture definitions (see `<Creator>` in the .qxf files)
- Changes: channels were mapped to GDTF attribute names, capabilities were converted to 8-bit ranges;
  physical, head and pixel information was not taken over.

## Open Fixture Library
- Source: https://github.com/OpenLightingProject/open-fixture-library (folder `fixtures`)
- License: MIT License, Copyright (c) 2017 Florian & Felix Edelmann
- Changes: as above; matrix inserts are resolved into single channels.

The full license texts are available in the respective repositories.

## Rebuilding the catalog
```bash
cd src-tauri
cargo run --release --example build_catalog -- \
  --qlc /path/qlcplus/resources/fixtures --qlc-date YYYY-MM-DD \
  --ofl /path/open-fixture-library/fixtures --ofl-date YYYY-MM-DD \
  --out catalog/catalog.json.gz
```

## GDTF Share
Fixtures from GDTF Share are loaded at runtime through the public API with the user's own account
and are not distributed with the app. Powered by GDTF – https://gdtf-share.com

## 7-Zip
The app ships the official 7-Zip console program (`7zz`, on Windows `7z.exe` + `7z.dll`) from
https://www.7-zip.org / https://github.com/ip7z/7zip, unchanged. It is only used to extract the
`.d4` files from the Titan Fixture Library installer.
- Copyright (C) 1999-2026 Igor Pavlov
- License: GNU LGPL (most of the code), GNU LGPL with unRAR license restriction (some code),
  BSD 3-clause and BSD 2-clause (some code). The full license text is included in the app
  (`licenses/7-Zip-License.txt`) and is downloaded together with 7-Zip by `tools/fetch-7zip.sh` / `.ps1`.

## Avolites
Avolites personalities (.d4) are only read from the Titan Fixture Library installer or a library folder
that the user provides on their own computer, and are not distributed with the app. The description of the d4 structure is based on the Avolites importer of
QLC+ (engine/src/avolitesd4parser.cpp, Apache License 2.0); the implementation here is independent.
