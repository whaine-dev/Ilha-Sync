//! Arquivos locais (config, cache, notificações) e token no cofre do sistema.
use serde_json::{json, Value};
use std::{fs, path::PathBuf, sync::{Mutex, OnceLock}};

static DIR: OnceLock<PathBuf> = OnceLock::new();
static LOCK: Mutex<()> = Mutex::new(());

pub fn init(dir: PathBuf, old: Option<PathBuf>) {
    let _ = fs::create_dir_all(&dir);
    // Primeira execução: aproveita as configurações da versão anterior (Electron).
    // O token antigo usa outra criptografia e precisa ser reconectado.
    if let Some(old) = old {
        if !dir.join("config.json").exists() {
            for f in ["config.json", "cache.json", "notifications.json"] {
                let _ = fs::copy(old.join(f), dir.join(f));
            }
        }
    }
    let _ = DIR.set(dir);
}
fn path(name: &str) -> PathBuf { DIR.get().expect("store::init").join(name) }
pub fn read(name: &str) -> Value {
    fs::read_to_string(path(name)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| json!({}))
}
pub fn write(name: &str, v: &Value) { let _ = fs::write(path(name), v.to_string()); }
pub fn remove(name: &str) { let _ = fs::remove_file(path(name)); }

pub fn cfg() -> Value { read("config.json") }
pub fn save(patch: Value) {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = cfg();
    if let (Some(c), Some(p)) = (c.as_object_mut(), patch.as_object()) {
        for (k, v) in p { c.insert(k.clone(), v.clone()); }
    }
    write("config.json", &c);
}
pub fn text(key: &str) -> Option<String> { cfg()[key].as_str().filter(|s| !s.is_empty()).map(String::from) }

pub fn cache_get(key: &str) -> Option<Value> { read("cache.json").get(key).cloned() }
pub fn cache_set(key: &str, v: &Value) {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = read("cache.json");
    c[key] = json!({ "t": chrono::Utc::now().timestamp_millis(), "v": v });
    write("cache.json", &c);
}

fn entry() -> Option<keyring::Entry> { keyring::Entry::new("IlhaSync", "github-token").ok() }
pub fn token() -> Option<String> {
    if cfg()["tokenStatus"] != "ok" { return None; }
    entry()?.get_password().ok()
}
pub fn set_token(t: &str) -> bool { entry().is_some_and(|e| e.set_password(t).is_ok()) }
pub fn clear_token() {
    if let Some(e) = entry() { let _ = e.delete_credential(); }
    save(json!({ "tokenStatus": null, "tokenUser": null }));
}
