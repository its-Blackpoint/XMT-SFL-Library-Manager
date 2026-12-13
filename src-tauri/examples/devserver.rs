//! Entwicklungs-Server: liefert das Frontend aus ../src und beantwortet POST /invoke/<command>
//! mit derselben Logik wie die Tauri-App. Für UI-Tests im Browser (mit gemocktem window.__TAURI__).
//! Start: cargo run --example devserver -- 8765
use serde_json::{json, Value};
use sfl_library_manager_lib::settings;
use sfl_library_manager_lib::{api, finder, gdtfshare, workspace::Workspace};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}
fn dispatch(ws: &mut Workspace, src: &finder::Sources, cmd: &str, a: Value) -> Result<Value, String> {
    let to = |r: Result<Value, serde_json::Error>| r.map_err(|e| e.to_string());
    match cmd {
        "load_base" => to(serde_json::to_value(api::load_base(ws, &s(&a, "path"))?)),
        "get_tree" => to(serde_json::to_value(ws.tree())),
        "get_attrs" => to(serde_json::to_value(ws.attrs())),
        "get_fixture" => to(serde_json::to_value(api::get_fixture(ws, &s(&a, "manufacturer"), &s(&a, "name"))?)),
        "import_files" => {
            let paths: Vec<String> = serde_json::from_value(a["paths"].clone()).map_err(|e| e.to_string())?;
            to(serde_json::to_value(api::import_files(ws, &paths)))
        }
        "catalog_info" => to(serde_json::to_value(api::catalog_info())),
        "catalog_search" => {
            let src = a.get("source").and_then(|v| v.as_str()).map(|x| x.to_string());
            to(serde_json::to_value(api::catalog_search(ws, &s(&a, "query"), src.as_deref())))
        }
        "catalog_fixture" => to(serde_json::to_value(api::catalog_fixture(a["id"].as_u64().unwrap_or(0) as usize)?)),
        "catalog_import" => {
            let ids: Vec<usize> = serde_json::from_value(a["ids"].clone()).map_err(|e| e.to_string())?;
            to(serde_json::to_value(api::catalog_import(ws, &ids)))
        }
        "save_fixture" => {
            let original = serde_json::from_value(a["original"].clone()).map_err(|e| e.to_string())?;
            let fixture = serde_json::from_value(a["fixture"].clone()).map_err(|e| e.to_string())?;
            to(serde_json::to_value(api::save_fixture(ws, original, &s(&a, "manufacturer"), fixture)?))
        }
        "delete_extra" => to(serde_json::to_value(api::delete_extra(ws, &s(&a, "manufacturer"), &s(&a, "name")))),
        "stats" => {
            let o = serde_json::from_value(a["options"].clone()).map_err(|e| e.to_string())?;
            to(serde_json::to_value(api::build(ws, &o)?.1))
        }
        "export_library" => {
            let o = serde_json::from_value(a["options"].clone()).map_err(|e| e.to_string())?;
            to(serde_json::to_value(api::export_library(ws, &s(&a, "path"), &o)?))
        }
        "save_project" => {
            let em = serde_json::from_value(a["excludedManufacturers"].clone()).map_err(|e| e.to_string())?;
            let ef = serde_json::from_value(a["excludedFixtures"].clone()).map_err(|e| e.to_string())?;
            api::save_project(ws, &s(&a, "path"), s(&a, "headerName"), em, ef)?;
            Ok(Value::Null)
        }
        "load_project" => to(serde_json::to_value(api::load_project(ws, &s(&a, "path"))?)),
        "find_xmt" => to(serde_json::to_value(sfl_library_manager_lib::xmt::find_targets())),
        "export_to_xmt" => {
            let o = serde_json::from_value(a["options"].clone()).map_err(|e| e.to_string())?;
            let data = std::env::temp_dir().join("sfl-devserver-data");
            let bd = settings::effective_backup_dir(&data, &settings::load(&data));
            let wp = a.get("withPatch").and_then(|v| v.as_bool()).unwrap_or(false);
            to(serde_json::to_value(api::export_to_xmt_full(ws, &s(&a, "fixturesDir"), &o, wp, bd.as_deref(), &mut |_| {})?))
        }
        "get_settings" => to(serde_json::to_value(settings::view(&std::env::temp_dir().join("sfl-devserver-data")))),
        "set_settings" => {
            let data = std::env::temp_dir().join("sfl-devserver-data");
            let st: settings::Settings = serde_json::from_value(a["settings"].clone()).map_err(|e| e.to_string())?;
            settings::save(&data, &st)?;
            to(serde_json::to_value(settings::view(&data)))
        }
        "set_language" => {
            sfl_library_manager_lib::i18n::set(&s(&a, "lang"));
            Ok(Value::Null)
        }
        "patch_set" => {
            ws.patch = serde_json::from_value(a["entries"].clone()).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        }
        "patch_check" => {
            let e: Vec<sfl_library_manager_lib::patch::PatchEntry> = serde_json::from_value(a["entries"].clone()).map_err(|e| e.to_string())?;
            let o = serde_json::from_value(a["options"].clone()).map_err(|e| e.to_string())?;
            to(serde_json::to_value(api::patch_check(ws, &e, &o)))
        }
        "patch_import" => to(serde_json::to_value(api::patch_import(&s(&a, "path"))?)),
        "patch_export" => {
            api::patch_export(ws, &s(&a, "path"))?;
            Ok(Value::Null)
        }
        "finder_info" => to(serde_json::to_value(finder::info(src))),
        "share_login" => {
            let mut sh = src.share.lock().unwrap();
            sh.login(&s(&a, "user"), &s(&a, "password"))?;
            sh.list(true)?;
            to(serde_json::to_value(sh.status()))
        }
        "share_login_stored" => to(serde_json::to_value(src.share.lock().unwrap().status())),
        "share_refresh" => {
            let mut sh = src.share.lock().unwrap();
            sh.list(true)?;
            to(serde_json::to_value(sh.status()))
        }
        "share_logout" => {
            let mut sh = src.share.lock().unwrap();
            sh.logout(false);
            to(serde_json::to_value(sh.status()))
        }
        "avo_set_folder" => to(serde_json::to_value(finder::avo_set_folder(src, &s(&a, "path"), None)?)),
        "avo_from_installer" => to(serde_json::to_value(finder::avo_from_installer(src, &s(&a, "path"), Some(&std::env::temp_dir().join("sfl-devserver-data")))?)),
        "avo_clear" => {
            finder::avo_clear(src, None);
            Ok(Value::Null)
        }
        "finder_search" => {
            let so = a.get("source").and_then(|v| v.as_str()).map(|x| x.to_string());
            to(serde_json::to_value(finder::search(ws, src, &s(&a, "query"), so.as_deref())))
        }
        "finder_preview" => to(serde_json::to_value(finder::preview(src, &s(&a, "key"))?)),
        "finder_import" => {
            let keys: Vec<String> = serde_json::from_value(a["keys"].clone()).map_err(|e| e.to_string())?;
            to(serde_json::to_value(finder::import(ws, src, &keys)))
        }
        _ => Err(format!("unbekanntes Command {cmd}")),
    }
}

fn main() {
    let port = std::env::args().nth(1).unwrap_or("8765".into());
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src");
    let listener = TcpListener::bind(format!("127.0.0.1:{port}")).unwrap();
    let mut ws = Workspace::default();
    let src = finder::Sources::new(None);
    let _ = gdtfshare::load_credentials;
    println!("http://127.0.0.1:{port}");
    for stream in listener.incoming() {
        let mut stream = stream.unwrap();
        let mut rd = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        if rd.read_line(&mut line).is_err() { continue; }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 { continue; }
        let (method, path) = (parts[0].to_string(), parts[1].to_string());
        let mut len = 0usize;
        loop {
            let mut h = String::new();
            rd.read_line(&mut h).unwrap();
            if h.trim().is_empty() { break; }
            if let Some(v) = h.to_lowercase().strip_prefix("content-length:") { len = v.trim().parse().unwrap_or(0); }
        }
        let mut body = vec![0; len];
        rd.read_exact(&mut body).unwrap();
        let (status, ctype, out): (&str, &str, Vec<u8>) = if method == "POST" && path.starts_with("/invoke/") {
            let args: Value = serde_json::from_slice(&body).unwrap_or(json!({}));
            match dispatch(&mut ws, &src, &path[8..], args) {
                Ok(v) => ("200 OK", "application/json", serde_json::to_vec(&json!({"ok": v})).unwrap()),
                Err(e) => ("200 OK", "application/json", serde_json::to_vec(&json!({"err": e})).unwrap()),
            }
        } else {
            let p = if path == "/" { "index.html".to_string() } else { path.trim_start_matches('/').to_string() };
            match std::fs::read(root.join(&p)) {
                Ok(b) => {
                    let ct = if p.ends_with(".js") { "text/javascript" } else if p.ends_with(".css") { "text/css" } else { "text/html; charset=utf-8" };
                    ("200 OK", ct, b)
                }
                Err(_) => ("404 Not Found", "text/plain", b"not found".to_vec()),
            }
        };
        let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", out.len());
        let _ = stream.write_all(&out);
    }
}
