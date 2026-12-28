//! Central de notificações: estrelas, seguidores, forks e convites.
use crate::{desktop, github, store};
use chrono::{DateTime, Timelike};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, sync::{atomic::{AtomicBool, Ordering}, Mutex, OnceLock}};
use tauri::{AppHandle, Emitter};

#[derive(Default)]
struct Poll {
    last_ok: Option<i64>, last_try: i64, error: Option<&'static str>, remaining: Option<i64>, limit: Option<i64>,
    reset_at: i64, next_at: i64, invite_error: Option<&'static str>, etags: HashMap<String, (String, Value)>,
}
fn poll_state() -> std::sync::MutexGuard<'static, Poll> {
    static P: OnceLock<Mutex<Poll>> = OnceLock::new();
    P.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}
static POLLING: AtomicBool = AtomicBool::new(false);
static FILE: Mutex<()> = Mutex::new(());
fn now() -> i64 { chrono::Utc::now().timestamp_millis() }

pub enum Err_ { Auth, Rate(i64), Http(u16), Offline }

fn load() -> Value {
    let mut s = store::read("notifications.json");
    if !s["items"].is_array() { s["items"] = json!([]); }
    if !s["known"].is_array() { s["known"] = json!([]); }
    if !s["base"].is_object() { s["base"] = json!({}); }
    s
}
fn edit(app: &AppHandle, f: impl FnOnce(&mut Vec<Value>)) {
    {
        let _g = FILE.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = load();
        if let Some(items) = s["items"].as_array_mut() { f(items); }
        store::write("notifications.json", &s);
    }
    let _ = app.emit("notif:changed", ());
}

pub fn prefs() -> Value {
    let mut p = json!({ "enabled": true, "cats": { "star": true, "follow": true, "fork": true, "invite": true },
        "toast": true, "sound": true, "quiet": { "on": false, "from": "22:00", "to": "08:00" }, "muted": [] });
    let saved = store::cfg()["notif"].clone();
    merge(&mut p, &saved);
    p
}
fn merge(a: &mut Value, b: &Value) {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => for (k, v) in b { merge(a.entry(k.clone()).or_insert(Value::Null), v) },
        (a, b) => if !b.is_null() { *a = b.clone() },
    }
}
#[tauri::command]
pub fn notif_prefs_get() -> Value { prefs() }
#[tauri::command]
pub fn notif_prefs_set(patch: Value) -> Value {
    let mut p = prefs();
    merge(&mut p, &patch);
    store::save(json!({ "notif": p }));
    p
}

fn in_quiet(q: &Value) -> bool {
    if q["on"] != true { return false; }
    let mins = |s: &Value| s.as_str().and_then(|s| s.split_once(':')).and_then(|(h, m)| Some(h.parse::<u32>().ok()? * 60 + m.parse::<u32>().ok()?));
    let (Some(a), Some(b)) = (mins(&q["from"]), mins(&q["to"])) else { return false };
    let t = chrono::Local::now();
    let m = t.hour() * 60 + t.minute();
    if a < b { m >= a && m < b } else { a != b && (m >= a || m < b) }
}
fn deliver(app: &AppHandle, items: &[Value], prefs: &Value) {
    if prefs["toast"] != true || in_quiet(&prefs["quiet"]) { return; }
    let sound = prefs["sound"] == true;
    if items.len() > 4 {
        return desktop::toast(app, "Ilha Sync", &format!("{} novas notificações", items.len()), None, sound);
    }
    for i in items {
        desktop::toast(app, i["title"].as_str().unwrap_or(""), i["body"].as_str().unwrap_or(""), i["url"].as_str().map(String::from), sound);
    }
}

async fn gh(url: &str, accept: Option<&str>) -> Result<Value, Err_> {
    let token = store::token();
    let key = format!("{}{url}|{}", token.is_some(), accept.unwrap_or(""));
    let cached = poll_state().etags.get(&key).cloned();
    let mut req = match accept {
        Some(a) => github::client().get(url).header("Accept", a),
        None => github::api(url),
    };
    if let Some(t) = &token { req = req.bearer_auth(t); }
    if let Some((etag, _)) = &cached { req = req.header("If-None-Match", etag); }
    let r = req.send().await.map_err(|_| Err_::Offline)?;
    let head = |n: &str| r.headers().get(n).and_then(|v| v.to_str().ok()).map(String::from);
    let num = |n: &str| head(n).and_then(|v| v.parse::<i64>().ok());
    let status = r.status().as_u16();
    if let Some(rem) = num("x-ratelimit-remaining") {
        let mut p = poll_state();
        p.remaining = Some(rem);
        p.limit = num("x-ratelimit-limit");
        p.reset_at = num("x-ratelimit-reset").unwrap_or(0) * 1000;
    }
    if status == 304 { if let Some((_, j)) = cached { return Ok(j); } }
    if status == 401 && token.is_some() { return Err(Err_::Auth); }
    if status == 403 || status == 429 {
        if let Some(s) = num("retry-after") { return Err(Err_::Rate(now() + s * 1000)); }
        let p = poll_state();
        if p.remaining == Some(0) { return Err(Err_::Rate(p.reset_at)); }
    }
    if !r.status().is_success() { return Err(Err_::Http(status)); }
    let etag = head("etag");
    let j: Value = r.json().await.map_err(|_| Err_::Offline)?;
    if let Some(e) = etag { poll_state().etags.insert(key, (e, j.clone())); }
    Ok(j)
}
fn list(v: &Value) -> impl Iterator<Item = &Value> { v.as_array().into_iter().flatten() }
fn avatar(l: &str) -> String { format!("https://github.com/{}.png?size=64", github::enc(l)) }
fn ts(v: &Value) -> i64 { v.as_str().and_then(|s| DateTime::parse_from_rfc3339(s).ok()).map_or_else(now, |d| d.timestamp_millis()) }
fn item(id: String, kind: &str, title: String, body: String, actor: &str, url: String, repo: Option<&str>, at: i64) -> Value {
    json!({ "id": id, "type": kind, "title": title, "body": body, "actor": { "login": actor, "avatar": avatar(actor) },
            "url": url, "repo": repo, "ts": at, "read": false })
}

async fn followers(user: &str, total: i64) -> Result<Vec<String>, Err_> {
    let base = format!("https://api.github.com/users/{}/followers?per_page=100", github::enc(user));
    let mut pages = vec![base.clone()];
    if total > 100 { pages.push(format!("{base}&page={}", (total + 99) / 100)); }
    let mut out = vec![];
    for p in pages { out.extend(list(&gh(&p, None).await?).filter_map(|u| u["login"].as_str().map(String::from))); }
    Ok(out)
}

async fn collect(user: &str, prefs: &Value, s: &mut Value, found: &mut Vec<Value>) -> Result<(), Err_> {
    let token = store::token().is_some();
    if !token {
        let p = poll_state();
        if p.remaining.is_some_and(|r| r < 8) && p.reset_at > now() { return Err(Err_::Rate(p.reset_at)); }
    }
    let muted: HashSet<&str> = list(&prefs["muted"]).filter_map(Value::as_str).collect();
    let public = format!("https://api.github.com/users/{}/repos?per_page=100&sort=pushed", github::enc(user));
    let repos = if token {
        match gh("https://api.github.com/user/repos?per_page=100&affiliation=owner&sort=pushed", None).await {
            Err(Err_::Http(_)) => gh(&public, None).await?,
            r => r?,
        }
    } else { gh(&public, None).await? };

    let first = s["base"]["reposInit"] != true;
    if !s["base"]["repos"].is_object() { s["base"]["repos"] = json!({}); }
    for r in list(&repos) {
        let owner = r["owner"]["login"].as_str().unwrap_or("");
        if r["fork"] == true || !owner.eq_ignore_ascii_case(user) { continue; }
        let Some(full) = r["full_name"].as_str() else { continue };
        let cur = json!({ "stars": r["stargazers_count"], "forks": r["forks_count"] });
        let prev = s["base"]["repos"][full].clone();
        if first || prev.is_null() { s["base"]["repos"][full] = cur; continue; } // primeira leitura só memoriza
        let diff = |k: &str| (cur[k].as_i64().unwrap_or(0) - prev[k].as_i64().unwrap_or(0)).clamp(0, 10);
        let watch = !muted.contains(full);
        if watch && prefs["cats"]["star"] == true && diff("stars") > 0 {
            let total = cur["stars"].as_i64().unwrap_or(0);
            let last = (total + 99) / 100;
            let url = format!("https://api.github.com/repos/{full}/stargazers?per_page=100&page=");
            let accept = Some("application/vnd.github.star+json");
            let mut all: Vec<Value> = list(&gh(&format!("{url}{last}"), accept).await?).cloned().collect();
            if (all.len() as i64) < diff("stars") && last > 1 {
                let mut before: Vec<Value> = list(&gh(&format!("{url}{}", last - 1), accept).await?).cloned().collect();
                before.append(&mut all);
                all = before;
            }
            for g in all.iter().rev().take(diff("stars") as usize) {
                let who = g["user"]["login"].as_str().unwrap_or("?");
                found.push(item(format!("star:{full}:{who}"), "star", format!("{who} deu uma estrela"), format!("em {full}"),
                    who, format!("https://github.com/{full}/stargazers"), Some(full), ts(&g["starred_at"])));
            }
        }
        if watch && prefs["cats"]["fork"] == true && diff("forks") > 0 {
            let forks = gh(&format!("https://api.github.com/repos/{full}/forks?sort=newest&per_page={}", diff("forks")), None).await?;
            for f in list(&forks) {
                let who = f["owner"]["login"].as_str().unwrap_or("?");
                found.push(item(format!("fork:{}", f["full_name"].as_str().unwrap_or("")), "fork", format!("{who} fez um fork"),
                    format!("de {full}"), who, f["html_url"].as_str().unwrap_or("").into(), Some(full), ts(&f["created_at"])));
            }
        }
        s["base"]["repos"][full] = cur;
    }
    s["base"]["reposInit"] = json!(true);

    if prefs["cats"]["follow"] == true {
        let prof = gh(&format!("https://api.github.com/users/{}", github::enc(user)), None).await?;
        let total = prof["followers"].as_i64().unwrap_or(0);
        let old = s["base"]["followers"].clone();
        if old.is_null() {
            s["base"]["followers"] = json!({ "count": total, "logins": followers(user, total).await? });
        } else if old["count"].as_i64() != Some(total) {
            let mut known: Vec<String> = list(&old["logins"]).filter_map(|v| v.as_str().map(String::from)).collect();
            if total > old["count"].as_i64().unwrap_or(0) {
                for l in followers(user, total).await? {
                    if !known.contains(&l) {
                        found.push(item(format!("follow:{l}"), "follow", format!("{l} começou a seguir você"),
                            "Toque para ver o perfil".into(), &l, format!("https://github.com/{l}"), None, now()));
                        known.push(l);
                    }
                }
            }
            s["base"]["followers"] = json!({ "count": total, "logins": known });
        }
    } else { s["base"]["followers"] = Value::Null; }

    let mut invite_error = None;
    if token && prefs["cats"]["invite"] == true {
        match gh("https://api.github.com/user/repository_invitations?per_page=50", None).await {
            Ok(inv) => for i in list(&inv) {
                let full = i["repository"]["full_name"].as_str().unwrap_or("");
                if muted.contains(full) { continue; }
                let who = i["inviter"]["login"].as_str().unwrap_or("?");
                let perm = match i["permissions"].as_str().unwrap_or("") {
                    "read" => "leitura", "triage" => "triagem", "write" => "escrita", "maintain" => "manutenção", "admin" => "administrador", o => o };
                found.push(item(format!("invite:{}", i["id"]), "invite", format!("{who} convidou você para colaborar"),
                    format!("{full} · permissão: {perm}"), who, i["html_url"].as_str().unwrap_or("").into(), Some(full), ts(&i["created_at"])));
            },
            Err(Err_::Http(403 | 404)) => invite_error = Some("perm"),
            Err(Err_::Http(_)) => invite_error = Some("http"),
            Err(e) => return Err(e),
        }
    }
    poll_state().invite_error = invite_error;
    Ok(())
}

pub async fn poll(app: &AppHandle, manual: bool) {
    let prefs = prefs();
    let Some(user) = store::text("user") else { return };
    {
        let p = poll_state();
        if (!manual && (prefs["enabled"] != true || now() < p.next_at)) || (manual && now() - p.last_try < 15_000) { return; }
    }
    if POLLING.swap(true, Ordering::SeqCst) { return; }
    poll_state().last_try = now();
    let mut s = load();
    let mut found = vec![];
    let result = collect(&user, &prefs, &mut s, &mut found).await;
    {
        let mut p = poll_state();
        let token = store::token().is_some();
        let (error, wait_until, ok) = match result {
            Ok(()) => (None, now() + if token { 3 } else { 10 } * 60_000, true),
            Err(Err_::Auth) => {
                store::save(json!({ "tokenStatus": "invalid" }));
                found.push(json!({ "id": format!("system:token:{}", github::today()), "type": "system", "read": false, "ts": now(),
                    "title": "Seu token do GitHub não vale mais", "body": "Reconecte nas preferências de notificações." }));
                (Some("auth"), now() + 60_000, false)
            }
            Err(Err_::Rate(at)) => (Some("rate"), at.max(now() + 60_000) + 5000, false),
            Err(Err_::Http(_)) => (Some("http"), now() + 5 * 60_000, false),
            Err(Err_::Offline) => (Some("offline"), now() + 2 * 60_000, false),
        };
        p.error = error;
        p.next_at = wait_until;
        if ok { p.last_ok = Some(now()); }
    }
    let mut fresh = vec![];
    {
        // relê o arquivo: o usuário pode ter lido ou apagado itens durante a consulta
        let _g = FILE.lock().unwrap_or_else(|e| e.into_inner());
        let mut disk = load();
        disk["base"] = s["base"].clone();
        let mut known: Vec<Value> = list(&disk["known"]).cloned().collect();
        let mut items: Vec<Value> = list(&disk["items"]).cloned().collect();
        for it in found {
            if known.contains(&it["id"]) { continue; }
            known.push(it["id"].clone());
            items.insert(0, it.clone());
            fresh.push(it);
        }
        known.drain(..known.len().saturating_sub(3000));
        items.truncate(300);
        disk["known"] = Value::Array(known);
        disk["items"] = Value::Array(items);
        // descarta o resultado se a conta mudou no meio do caminho
        if store::text("user").as_deref() == Some(user.as_str()) { store::write("notifications.json", &disk); }
    }
    POLLING.store(false, Ordering::SeqCst);
    if !fresh.is_empty() { deliver(app, &fresh, &prefs); }
    let _ = app.emit("notif:changed", ());
}

fn status() -> Value {
    let p = poll_state();
    let c = store::cfg();
    json!({ "lastOk": p.last_ok, "error": p.error, "remaining": p.remaining, "limit": p.limit, "nextAt": p.next_at,
        "tokenOk": store::token().is_some(), "tokenInvalid": c["tokenStatus"] == "invalid", "tokenUser": c["tokenUser"],
        "inviteError": p.invite_error, "encryption": true })
}
#[tauri::command]
pub fn notif_list() -> Value {
    let items: Vec<Value> = list(&load()["items"]).filter(|i| i["type"] != "test").cloned().collect();
    let unread = items.iter().filter(|i| i["read"] != true).count();
    json!({ "items": items, "unread": unread, "status": status() })
}
#[tauri::command]
pub fn notif_read(app: AppHandle, id: String) {
    edit(&app, |items| for i in items { if id == "all" || i["id"] == id.as_str() { i["read"] = json!(true); } });
}
#[tauri::command]
pub fn notif_delete(app: AppHandle, id: String) { edit(&app, |items| items.retain(|i| i["id"] != id.as_str())); }
#[tauri::command]
pub fn notif_clear(app: AppHandle) { edit(&app, |items| items.clear()); }
#[tauri::command]
pub async fn notif_check(app: AppHandle) -> Value { poll(&app, true).await; status() }
#[tauri::command]
pub fn notif_repos() -> Vec<String> {
    let mut r: Vec<String> = load()["base"]["repos"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    r.sort();
    r
}
#[tauri::command]
pub async fn token_set(app: AppHandle, token: String) -> Value {
    let t = token.trim();
    if !(20..=255).contains(&t.len()) || !t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return json!({ "error": "Token em formato inválido." });
    }
    let Ok(r) = github::api("https://api.github.com/user").bearer_auth(t).send().await else {
        return json!({ "error": "Sem conexão com o GitHub." });
    };
    if r.status() == 401 { return json!({ "error": "O GitHub recusou esse token. Confira se copiou inteiro e se não expirou." }); }
    if !r.status().is_success() { return json!({ "error": format!("O GitHub não respondeu direito ({}).", r.status().as_u16()) }); }
    let me: Value = r.json().await.unwrap_or_default();
    let (login, mine) = (me["login"].as_str().unwrap_or(""), store::text("user").unwrap_or_default());
    if !login.eq_ignore_ascii_case(&mine) {
        return json!({ "error": format!("Esse token pertence a outro usuário ({login}). Use um token da conta {mine}.") });
    }
    if !store::set_token(t) { return json!({ "error": "Não consegui guardar o token no cofre do Windows." }); }
    store::save(json!({ "tokenStatus": "ok", "tokenUser": login }));
    { let mut p = poll_state(); p.next_at = 0; p.last_try = 0; }
    tauri::async_runtime::spawn(async move { poll(&app, true).await });
    json!({ "ok": true })
}
#[tauri::command]
pub fn token_clear() -> Value {
    store::clear_token();
    poll_state().invite_error = None;
    json!({ "ok": true })
}
