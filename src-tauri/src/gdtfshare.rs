//! Client für die öffentliche GDTF-Share-API (https://gdtf-share.com/apis/public/).
//! Ablauf: login.php (POST user/password) → Session-Cookie (2 h Inaktivität) →
//! getList.php (Liste aller Revisionen) → downloadFile.php?rid=… (GDTF-Datei).
//! Nutzungsregeln der API: GDTF-Dateien höchstens 24 h zwischenspeichern, Liste regelmässig
//! auffrischen (~120 min), Herkunft (uploader: Hersteller/User) anzeigen, "Powered by GDTF" + Logo.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::time::{Duration, Instant};

const DEFAULT_BASE: &str = "https://gdtf-share.com/apis/public";
const LIST_MAX_AGE: Duration = Duration::from_secs(110 * 60);
const FILE_MAX_AGE: Duration = Duration::from_secs(23 * 3600);
const KEYRING_SERVICE: &str = "ch.blckpnt.xmt-sfl-library-manager";
const KEYRING_USER: &str = "gdtf-share";

fn base() -> String {
    std::env::var("SFL_GDTF_SHARE_URL").unwrap_or_else(|_| DEFAULT_BASE.to_string())
}

#[derive(Serialize, Clone, Debug)]
pub struct ShareMode {
    pub name: String,
    pub footprint: u32,
}

#[derive(Serialize, Clone, Debug)]
pub struct ShareEntry {
    pub rid: u64,
    pub fixture: String,
    pub manufacturer: String,
    pub revision: String,
    /// Unix-Zeit (Sekunden)
    pub last_modified: i64,
    /// true = vom Hersteller hochgeladen ("Manuf."), false = von einem User
    pub by_manufacturer: bool,
    pub rating: f32,
    pub version: String,
    pub creator: String,
    pub filesize: u64,
    pub modes: Vec<ShareMode>,
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

pub fn parse_list(v: &Value) -> Result<Vec<ShareEntry>, String> {
    if v.get("result").and_then(|r| r.as_bool()) == Some(false) {
        return Err(v.get("error").map(text).unwrap_or_else(|| crate::tr!("Unbekannter Fehler", "Unknown error")));
    }
    let list = v.get("list").and_then(|l| l.as_array()).ok_or_else(|| crate::tr!("Antwort ohne Liste", "Response without list"))?;
    Ok(list
        .iter()
        .filter_map(|e| {
            Some(ShareEntry {
                rid: num(e.get("rid")?)? as u64,
                fixture: e.get("fixture").map(text).unwrap_or_default(),
                manufacturer: e.get("manufacturer").map(text).unwrap_or_default(),
                revision: e.get("revision").map(text).unwrap_or_default(),
                last_modified: e.get("lastModified").and_then(num).unwrap_or(0.0) as i64,
                by_manufacturer: e.get("uploader").map(text).map(|u| u.to_lowercase().starts_with("manuf")).unwrap_or(false),
                rating: e.get("rating").and_then(num).unwrap_or(0.0) as f32,
                version: e.get("version").map(text).unwrap_or_default(),
                creator: e.get("creator").map(text).unwrap_or_default(),
                filesize: e.get("filesize").and_then(num).unwrap_or(0.0) as u64,
                modes: e
                    .get("modes")
                    .and_then(|m| m.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|m| ShareMode { name: m.get("name").map(text).unwrap_or_default(), footprint: m.get("dmxfootprint").and_then(num).unwrap_or(0.0) as u32 })
                            .collect()
                    })
                    .unwrap_or_default(),
            })
        })
        .collect())
}

#[derive(Serialize, Deserialize)]
struct StoredCredentials {
    user: String,
    password: String,
}

/// Zugangsdaten im Schlüsselbund des Systems (macOS Keychain, Windows Credential Manager, Linux Kernel-Keyring)
pub fn save_credentials(user: &str, password: &str) -> Result<(), String> {
    let e = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|e| e.to_string())?;
    let json = serde_json::to_string(&StoredCredentials { user: user.into(), password: password.into() }).unwrap();
    e.set_password(&json).map_err(|e| crate::tr!("Zugangsdaten konnten nicht gespeichert werden: {e}", "Credentials could not be saved: {e}"))
}
pub fn load_credentials() -> Option<(String, String)> {
    let e = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).ok()?;
    let s: StoredCredentials = serde_json::from_str(&e.get_password().ok()?).ok()?;
    Some((s.user, s.password))
}
pub fn delete_credentials() {
    if let Ok(e) = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER) {
        let _ = e.delete_credential();
    }
}

#[derive(Default)]
pub struct ShareClient {
    user: Option<String>,
    password: Option<String>,
    cookie: Option<String>,
    list: Vec<ShareEntry>,
    list_time: Option<Instant>,
    files: HashMap<u64, (Instant, Vec<u8>)>,
}

#[derive(Serialize)]
pub struct ShareStatus {
    pub logged_in: bool,
    pub user: Option<String>,
    pub entries: usize,
    /// Gespeicherte Zugangsdaten vorhanden
    pub stored: bool,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .user_agent(concat!("XMT-SFL-Library-Manager/", env!("CARGO_PKG_VERSION")))
        .build()
}

fn error_text(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            let msg = serde_json::from_str::<Value>(&body).ok().and_then(|v| v.get("error").map(text)).unwrap_or(body);
            match code {
                401 => crate::tr!("Nicht angemeldet oder falsche Zugangsdaten ({msg})", "Not logged in or wrong credentials ({msg})"),
                _ => crate::tr!("GDTF Share antwortet mit Fehler {code}: {msg}", "GDTF Share responded with error {code}: {msg}"),
            }
        }
        ureq::Error::Transport(t) => crate::tr!("GDTF Share nicht erreichbar: {t}", "GDTF Share not reachable: {t}"),
    }
}

impl ShareClient {
    pub fn status(&self) -> ShareStatus {
        ShareStatus { logged_in: self.cookie.is_some(), user: self.user.clone(), entries: self.list.len(), stored: load_credentials().is_some() }
    }

    pub fn logout(&mut self, forget: bool) {
        *self = ShareClient::default();
        if forget {
            delete_credentials();
        }
    }

    pub fn login(&mut self, user: &str, password: &str) -> Result<String, String> {
        let resp = agent()
            .post(&format!("{}/login.php", base()))
            .send_json(serde_json::json!({ "user": user, "password": password }))
            .map_err(error_text)?;
        let cookies: Vec<String> = resp
            .all("set-cookie")
            .iter()
            .filter_map(|c| c.split(';').next())
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .collect();
        let v: Value = resp.into_json().map_err(|e| crate::tr!("Unerwartete Antwort beim Login: {e}", "Unexpected response on login: {e}"))?;
        if v.get("result").and_then(|r| r.as_bool()) != Some(true) {
            return Err(v.get("error").map(text).unwrap_or_else(|| crate::tr!("Login fehlgeschlagen", "Login failed")));
        }
        if cookies.is_empty() {
            return Err(crate::tr!("Login ohne Session-Cookie – API hat sich evtl. geändert", "Login without session cookie – the API may have changed"));
        }
        self.user = Some(user.to_string());
        self.password = Some(password.to_string());
        self.cookie = Some(cookies.join("; "));
        self.list_time = None;
        Ok(v.get("notice").map(text).unwrap_or_default())
    }

    /// Meldet mit gespeicherten Zugangsdaten an (Schlüsselbund), falls vorhanden
    pub fn login_stored(&mut self) -> Result<bool, String> {
        match load_credentials() {
            Some((u, p)) => self.login(&u, &p).map(|_| true),
            None => Ok(false),
        }
    }

    fn relogin(&mut self) -> Result<(), String> {
        let (Some(u), Some(p)) = (self.user.clone(), self.password.clone()) else {
            return Err(crate::tr!("Nicht bei GDTF Share angemeldet", "Not logged in to GDTF Share"));
        };
        self.login(&u, &p).map(|_| ())
    }

    fn get(&mut self, path: &str) -> Result<ureq::Response, String> {
        if self.cookie.is_none() {
            return Err(crate::tr!("Nicht bei GDTF Share angemeldet", "Not logged in to GDTF Share"));
        }
        let url = format!("{}/{path}", base());
        let send = |cookie: &str| agent().get(&url).set("Cookie", cookie).call();
        match send(self.cookie.as_deref().unwrap()) {
            Ok(r) => Ok(r),
            // Session abgelaufen (2 h) → einmal neu anmelden
            Err(ureq::Error::Status(401, _)) => {
                self.relogin()?;
                send(self.cookie.as_deref().unwrap()).map_err(error_text)
            }
            Err(e) => Err(error_text(e)),
        }
    }

    /// Liefert die Liste, lädt sie neu wenn älter als ~2 h
    pub fn list(&mut self, force: bool) -> Result<&[ShareEntry], String> {
        let fresh = self.list_time.map(|t| t.elapsed() < LIST_MAX_AGE).unwrap_or(false);
        if force || !fresh {
            let v: Value = self.get("getList.php")?.into_json().map_err(|e| crate::tr!("Unerwartete Antwort von getList: {e}", "Unexpected response from getList: {e}"))?;
            self.list = parse_list(&v)?;
            self.list_time = Some(Instant::now());
        }
        Ok(&self.list)
    }

    pub fn cached_list(&self) -> &[ShareEntry] {
        &self.list
    }

    /// GDTF-Datei laden (Cache höchstens 23 h, gemäss Nutzungsregeln < 24 h)
    pub fn download(&mut self, rid: u64) -> Result<Vec<u8>, String> {
        self.files.retain(|_, (t, _)| t.elapsed() < FILE_MAX_AGE);
        if let Some((_, b)) = self.files.get(&rid) {
            return Ok(b.clone());
        }
        let resp = self.get(&format!("downloadFile.php?rid={rid}"))?;
        let mut buf = Vec::new();
        use std::io::Read;
        resp.into_reader().take(200 * 1024 * 1024).read_to_end(&mut buf).map_err(|e| crate::tr!("Download abgebrochen: {e}", "Download aborted: {e}"))?;
        if buf.starts_with(b"{") {
            let v: Value = serde_json::from_slice(&buf).unwrap_or(Value::Null);
            return Err(v.get("error").map(text).unwrap_or_else(|| crate::tr!("Download fehlgeschlagen", "Download failed")));
        }
        self.files.insert(rid, (Instant::now(), buf.clone()));
        Ok(buf)
    }
}
