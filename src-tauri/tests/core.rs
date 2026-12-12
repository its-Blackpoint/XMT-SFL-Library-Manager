//! Tests gegen echte Dateien. Pfade per Umgebungsvariablen:
//! SFL_BASE (Swisson LIBRARY.SFL), SFL_PY_ROUNDTRIP (von sflio.py geschriebene Datei), GDTF_DIR (BlenderDMX-Profile)
use sfl_library_manager_lib::{gdtf, sfl};

#[test]
fn roundtrip_and_python_parity() {
    let Ok(base) = std::env::var("SFL_BASE") else { return };
    let data = std::fs::read(base).unwrap();
    let lib = sfl::read(&data).unwrap();
    assert_eq!(lib.fixture_count(), 4388);
    assert_eq!(lib.mode_count(), 25597);
    let out = sfl::write(&lib.view()).unwrap();
    let lib2 = sfl::read(&out).unwrap();
    assert_eq!(lib, lib2, "Modell nach Roundtrip verschieden");
    if let Ok(py) = std::env::var("SFL_PY_ROUNDTRIP") {
        let pyb = std::fs::read(py).unwrap();
        assert_eq!(out.len(), pyb.len(), "Grösse verschieden zu sflio.py");
        assert!(out == pyb, "Bytes verschieden zu sflio.py");
    }
}

#[test]
fn gdtf_matches_swisson() {
    let (Ok(base), Ok(dir)) = (std::env::var("SFL_BASE"), std::env::var("GDTF_DIR")) else { return };
    let lib = sfl::read(&std::fs::read(base).unwrap()).unwrap();
    let mut checked = 0;
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().map(|x| x != "gdtf").unwrap_or(true) {
            continue;
        }
        let imp = gdtf::import_bytes(&std::fs::read(&p).unwrap()).unwrap();
        let Some(m) = lib.manufacturers.iter().find(|m| m.name == imp.manufacturer) else { continue };
        let Some(f) = m.fixtures.iter().find(|f| f.name == imp.fixture.name) else { continue };
        for mo in &imp.fixture.modes {
            let r = f.modes.iter().find(|x| x.name == mo.name).expect("Mode fehlt");
            assert_eq!(mo.channels, r.channels, "{} / {}", f.name, mo.name);
            checked += 1;
        }
    }
    println!("{checked} Modes identisch");
    assert!(checked > 0);
}

#[test]
fn header_counts() {
    let Ok(base) = std::env::var("SFL_BASE") else { return };
    let data = std::fs::read(base).unwrap();
    // Original: 0x14 = Anzahl Hersteller | Anzahl Attribute << 16
    assert_eq!(&data[0x14..0x18], &(126u32 | (2133u32 << 16)).to_le_bytes());
    let mut lib = sfl::read(&data).unwrap();
    lib.manufacturers.truncate(4);
    let out = sfl::write(&lib.view()).unwrap();
    let v = u32::from_le_bytes(out[0x14..0x18].try_into().unwrap());
    assert_eq!(v & 0xffff, 4);
    assert_eq!(v >> 16, 2133);
}

/// Konvertiert alle QLC+- und OFL-Fixtures und zählt Erfolge (QLC_DIR, OFL_DIR)
#[test]
fn convert_open_libraries() {
    use sfl_library_manager_lib::convert::{ofl, qlc};
    if let Ok(dir) = std::env::var("QLC_DIR") {
        let (mut ok, mut err) = (0, 0);
        for m in std::fs::read_dir(&dir).unwrap().flatten() {
            if !m.path().is_dir() { continue; }
            for f in std::fs::read_dir(m.path()).unwrap().flatten() {
                let txt = std::fs::read_to_string(f.path()).unwrap();
                match qlc::import_xml(&txt) {
                    Ok(_) => ok += 1,
                    Err(e) => { err += 1; if err < 5 { println!("QLC {:?}: {e}", f.path()); } }
                }
            }
        }
        println!("QLC+: {ok} ok, {err} Fehler");
        assert!(ok > 1500);
    }
    if let Ok(dir) = std::env::var("OFL_DIR") {
        let mfrs: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{dir}/manufacturers.json")).unwrap()).unwrap();
        let (mut ok, mut err) = (0, 0);
        for m in std::fs::read_dir(&dir).unwrap().flatten() {
            if !m.path().is_dir() { continue; }
            let key = m.file_name().to_string_lossy().to_string();
            let mname = mfrs[&key]["name"].as_str().unwrap_or(&key).to_string();
            for f in std::fs::read_dir(m.path()).unwrap().flatten() {
                let txt = std::fs::read_to_string(f.path()).unwrap();
                if txt.contains("\"$schema\"") && txt.contains("fixture-redirect") { continue; }
                match ofl::import_json(&txt, &mname, 0) {
                    Ok(_) => ok += 1,
                    Err(e) => { err += 1; if err < 8 { println!("OFL {:?}: {e}", f.path()); } }
                }
            }
        }
        println!("OFL: {ok} ok, {err} Fehler");
        assert!(ok > 500);
    }
}
