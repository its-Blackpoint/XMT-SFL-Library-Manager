# Drittanbieter-Daten

Der XMT SFL Library Manager enthält einen eingebauten Fixture-Katalog (`src-tauri/catalog/catalog.json.gz`),
der aus folgenden offenen Fixture-Libraries in das eigene Datenmodell konvertiert wurde:

## QLC+ Fixture Library
- Quelle: https://github.com/mcallegari/qlcplus (Ordner `resources/fixtures`)
- Lizenz: Apache License 2.0 – https://www.apache.org/licenses/LICENSE-2.0
- Copyright: die Autorinnen und Autoren der jeweiligen Fixture-Definitionen (siehe `<Creator>` in den .qxf-Dateien)
- Änderungen: Kanäle wurden auf GDTF-Attributnamen abgebildet, Capabilities in 8-bit-Ranges übernommen;
  Physik-, Kopf- und Pixel-Angaben wurden nicht übernommen.

## Open Fixture Library
- Quelle: https://github.com/OpenLightingProject/open-fixture-library (Ordner `fixtures`)
- Lizenz: MIT License, Copyright (c) 2017 Florian & Felix Edelmann
- Änderungen: wie oben; Matrix-Inserts werden in einzelne Kanäle aufgelöst.

Die vollständigen Lizenztexte liegen in den jeweiligen Repositories.

## Katalog neu bauen
```bash
cd src-tauri
cargo run --release --example build_catalog -- \
  --qlc /pfad/qlcplus/resources/fixtures --qlc-date JJJJ-MM-TT \
  --ofl /pfad/open-fixture-library/fixtures --ofl-date JJJJ-MM-TT \
  --out catalog/catalog.json.gz
```

## GDTF Share
Fixtures aus GDTF Share werden zur Laufzeit über die öffentliche API mit dem Account der
Benutzerin / des Benutzers geladen und nicht mit der App verteilt. Powered by GDTF – https://gdtf-share.com

## Avolites
Avolites-Personalities (.d4) werden nur aus einem lokal vorhandenen Library-Ordner gelesen und nicht
mit der App verteilt. Die Beschreibung der d4-Struktur stützt sich auf den Avolites-Importer von QLC+
(engine/src/avolitesd4parser.cpp, Apache License 2.0); die Implementierung hier ist eigenständig.
