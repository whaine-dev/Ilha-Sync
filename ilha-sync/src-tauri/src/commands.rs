//! Comandos chamados pela interface e lembrete diário.
use crate::{desktop, github, store};
use base64::Engine;
use chrono::{Datelike, Timelike};
use rand::Rng;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicI64, Ordering};
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;

const REPO_URL: &str = "https://github.com/whaine-dev/IlhaSync";
const RATE_MSG: &str = "O GitHub limitou as consultas. Tente de novo em alguns minutos.";

fn pick_msg(cat: &str, vars: &[(&str, String)]) -> String {
    let all: Value = serde_json::from_str(include_str!("messages.json")).expect("messages.json");
    let list = all[cat].as_array().cloned().unwrap_or_default();
    if list.is_empty() { return String::new(); }
    let last = store::cfg()["lastMsg"][cat].as_u64();
    let mut i = rand::thread_rng().gen_range(0..list.len());
    if list.len() > 1 && Some(i as u64) == last { i = (i + 1) % list.len(); }
    let mut used = store::cfg()["lastMsg"].clone();
    if !used.is_object() { used = json!({}); }
    used[cat] = json!(i);
    store::save(json!({ "lastMsg": used }));
    vars.iter().fold(list[i].as_str().unwrap_or("").to_string(), |m, (k, v)| m.replace(&format!("{{{k}}}"), v))
}
fn days(n: i64) -> String { format!("{n} {}", if n == 1 { "dia" } else { "dias" }) }

pub async fn check_reminder(app: &AppHandle) {
    static NEXT_TRY: AtomicI64 = AtomicI64::new(0);
    let c = store::cfg();
    let ms = chrono::Utc::now().timestamp_millis();
    let Some(user) = store::text("user") else { return };
    let now = chrono::Local::now();
    let today = github::today();
    if c["reminderOn"] == false || c["lastReminder"] == today.to_string() || ms < NEXT_TRY.load(Ordering::SeqCst) { return; }
    let time = c["reminderTime"].as_str().unwrap_or("20:00");
    if format!("{:02}:{:02}", now.hour(), now.minute()).as_str() < time { return; }
    let Ok(j) = github::contribs(&user, "last").await else { NEXT_TRY.store(ms + 600_000, Ordering::SeqCst); return };
    let st = github::stats(j["contributions"].as_array().map_or(&[], |a| a), today);
    store::save(json!({ "lastReminder": today.to_string() }));
    let n = |k: &str| st[k].as_i64().unwrap_or(0);
    let goal = c["goalType"].as_str().unwrap_or("off");
    let target = c["goalTarget"].as_i64().unwrap_or(5);
    let dow = today.weekday().num_days_from_monday() as i64;
    let body = if n("today") == 0 {
        Some(if n("cur") > 0 { pick_msg("risk", &[("n", days(n("cur")))]) } else { pick_msg("noStreak", &[]) })
    } else if goal == "daily" && n("today") < target {
        Some(pick_msg("dailyGoal", &[("cur", n("today").to_string()), ("meta", target.to_string()), ("falta", (target - n("today")).to_string())]))
    } else if goal == "weekly" && n("week") < target && dow >= 4 {
        Some(pick_msg("weeklyGoal", &[("cur", n("week").to_string()), ("meta", target.to_string()), ("falta", (target - n("week")).to_string()), ("dias", days(7 - dow))]))
    } else if today.succ_opt().is_some_and(|d| d.day() == 1) {
        const MONTHS: [&str; 12] = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];
        Some(pick_msg("monthEnd", &[("month", n("month").to_string()), ("mes", MONTHS[today.month0() as usize].into())]))
    } else { None };
    if let Some(b) = body { desktop::toast(app, "Ilha Sync", &b, None, true); }
}

fn view_key(view: &Value) -> String {
    view.as_i64().map(|n| n.to_string()).unwrap_or_else(|| "last".into())
}

#[tauri::command]
pub fn cached(view: Value) -> Option<Value> {
    let mut v = github::from_cache(&store::text("user")?, &view_key(&view))?;
    v["stale"] = json!(true);
    Some(v)
}

#[tauri::command]
pub async fn data(app: AppHandle, view: Value) -> Value {
    let Some(user) = store::text("user") else { return json!({ "needUser": true }) };
    let q = view_key(&view);
    let Ok(j) = github::contribs(&user, &q).await else {
        return github::from_cache(&user, &q).map(|mut v| { v["stale"] = json!(false); v })
            .unwrap_or_else(|| json!({ "user": user, "error": "Não consegui buscar os dados. Confira o usuário e a internet." }));
    };
    let mut created = store::cfg()["createdYear"].as_i64();
    if created.is_none() {
        created = github::created_year(&user).await;
        if created.is_some() { store::save(json!({ "createdYear": created })); }
    }
    let min_year = created.or_else(|| j["total"].as_object()?.iter()
        .filter(|(_, v)| v.as_i64().unwrap_or(0) > 0).filter_map(|(k, _)| k.parse().ok()).min());
    let days_list = j["contributions"].clone();
    store::cache_set(&format!("d:{user}:{q}"), &json!({ "days": days_list, "minYear": min_year }));
    let st = github::stats(days_list.as_array().map_or(&[], |a| a), github::today());
    let mut celebrate = Value::Null;
    if q == "last" {
        let (cur, best) = (st["cur"].as_i64().unwrap_or(0), st["best"].as_i64().unwrap_or(0));
        match store::cfg()["recordStreak"].as_i64() {
            None => store::save(json!({ "recordStreak": best.max(cur) })),
            Some(r) if cur >= 3 && cur > r => {
                store::save(json!({ "recordStreak": cur }));
                let msg = pick_msg("record", &[("n", days(cur))]);
                desktop::toast(&app, "Novo recorde de sequência!", &msg, None, true);
                celebrate = json!({ "n": cur, "msg": msg });
            }
            _ => {}
        }
    }
    json!({ "user": user, "minYear": min_year, "days": days_list, "stats": st, "celebrate": celebrate })
}

/// Usa o cache enquanto for recente e, em caso de erro, devolve o último resultado salvo.
fn with_cache(key: &str, result: Result<Value, &str>, fail: &str) -> Value {
    match result {
        Ok(r) => { store::cache_set(key, &r); r }
        Err(e) => match store::cache_get(key) {
            Some(mut hit) => { hit["v"]["offline"] = json!(true); hit["v"].take() }
            None => json!({ "error": if e == "RATE" { RATE_MSG } else { fail } }),
        },
    }
}
fn fresh(key: &str, max_ms: i64) -> Option<Value> {
    let mut hit = store::cache_get(key)?;
    (chrono::Utc::now().timestamp_millis() - hit["t"].as_i64()? < max_ms).then(|| hit["v"].take())
}
#[tauri::command]
pub async fn repos() -> Value {
    let Some(user) = store::text("user") else { return json!({ "error": "Sem conta conectada." }) };
    let key = format!("r:{user}");
    if let Some(v) = fresh(&key, 15 * 60_000) { return v; }
    with_cache(&key, github::repo_data(&user).await, "Não consegui buscar os repositórios.")
}
#[tauri::command]
pub async fn langs() -> Value {
    let Some(user) = store::text("user") else { return json!({ "error": "Sem conta conectada." }) };
    let key = format!("l:{user}");
    if let Some(v) = fresh(&key, 12 * 3_600_000) { return v; }
    with_cache(&key, github::lang_data(&user).await, "Não consegui analisar os repositórios.")
}

#[tauri::command]
pub async fn compare(friend: String) -> Value {
    let Some(me) = store::text("user") else { return json!({ "error": "Sem conta conectada." }) };
    let friend = friend.trim().trim_start_matches('@').to_string();
    if !github::valid_user(&friend) { return json!({ "error": "Usuário inválido." }); }
    store::save(json!({ "friend": friend }));
    let error = json!({ "error": "Não consegui carregar os dois gráficos. Confira o usuário do amigo e a internet." });
    let (Ok(a), Ok(b)) = (github::contribs(&me, "last").await, github::contribs(&friend, "last").await) else { return error };
    let pack = |user: &str, j: &Value| {
        let all = j["contributions"].as_array().cloned().unwrap_or_default();
        let st = github::stats(&all, github::today());
        let past: Vec<Value> = all.into_iter().filter(|d| github::date(d).is_some_and(|x| x <= github::today())).collect();
        let last = &past[past.len().saturating_sub(182)..];
        let total: i64 = last.iter().filter_map(|d| d["count"].as_i64()).sum();
        json!({ "user": user, "days": last, "cur": st["cur"], "best": st["best"], "total": total,
                "avg": if last.is_empty() { 0.0 } else { total as f64 / last.len() as f64 } })
    };
    json!({ "me": pack(&me, &a), "friend": pack(&friend, &b) })
}

#[tauri::command]
pub async fn save_image(app: AppHandle, data_url: String, name: String) -> Value {
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data_url.trim_start_matches("data:image/png;base64,")) else {
        return json!({ "error": true });
    };
    let safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '-' }).take(60).collect();
    let mut dialog = app.dialog().file().set_file_name(format!("{safe}.png")).add_filter("Imagem PNG", &["png"]);
    if let Ok(dir) = app.path().picture_dir() { dialog = dialog.set_directory(dir); }
    let Some(path) = dialog.blocking_save_file().and_then(|p| p.into_path().ok()) else { return json!({ "canceled": true }) };
    if std::fs::write(&path, &bytes).is_err() { return json!({ "error": true }); }
    if let (Ok(img), Ok(mut clip)) = (image::load_from_memory(&bytes), arboard::Clipboard::new()) {
        let img = img.to_rgba8();
        let _ = clip.set_image(arboard::ImageData { width: img.width() as usize, height: img.height() as usize, bytes: img.into_raw().into() });
    }
    json!({ "saved": path.to_string_lossy() })
}

#[tauri::command]
pub fn open_url(url: String) { desktop::open_github(&url); }
#[tauri::command]
pub fn open_repo() { let _ = open::that(REPO_URL); }
#[tauri::command]
pub fn quit(app: AppHandle) { app.exit(0); }

#[tauri::command]
pub async fn login(user: String, email: String) -> Value {
    let user = user.trim().trim_start_matches('@').to_string();
    let email = email.trim().to_lowercase();
    if !github::valid_user(&user) { return json!({ "error": "Usuário inválido." }); }
    if !email.contains('@') || !email.contains('.') || email.contains(char::is_whitespace) { return json!({ "error": "E-mail inválido." }); }
    let url = format!("https://api.github.com/search/commits?q={}&per_page=1", github::enc(&format!("author-email:{email} author:{user}")));
    let Ok(r) = github::api(&url).send().await else { return json!({ "error": "Sem conexão com o GitHub." }) };
    let status = r.status().as_u16();
    if status == 403 || status == 429 { return json!({ "error": "O GitHub limitou as tentativas. Espere um minuto e tente de novo." }); }
    if !r.status().is_success() { return json!({ "error": format!("O GitHub não respondeu direito ({status}). Tente de novo.") }); }
    if r.json::<Value>().await.ok().and_then(|j| j["total_count"].as_i64()).unwrap_or(0) == 0 {
        return json!({ "error": "Não encontrei commits públicos com esse e-mail nesse usuário. Use o e-mail dos seus commits." });
    }
    logout();
    let year = github::created_year(&user).await;
    store::save(json!({ "user": user, "email": email, "createdYear": year }));
    json!({ "ok": true })
}
#[tauri::command]
pub fn logout() {
    store::clear_token();
    store::save(json!({ "user": null, "email": null, "createdYear": null, "recordStreak": null, "lastReminder": null }));
    store::remove("cache.json");
    store::remove("notifications.json");
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Value {
    let c = store::cfg();
    let or = |k: &str, d: Value| if c[k].is_null() { d } else { c[k].clone() };
    json!({ "theme": or("theme", json!("azul")), "mode": or("mode", json!("dark")), "onTop": c["onTop"] != false,
        "autostart": app.autolaunch().is_enabled().unwrap_or(false), "reminderOn": c["reminderOn"] != false,
        "reminderTime": or("reminderTime", json!("20:00")), "goalType": or("goalType", json!("off")),
        "goalTarget": or("goalTarget", json!(5)), "customColor": or("customColor", json!("#38bdf8")),
        "customColor2": or("customColor2", json!("#a78bfa")), "friend": or("friend", json!("")), "gradOn": c["gradOn"] != false })
}

fn is_color(s: &str) -> bool { s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) }

pub fn apply(app: &AppHandle, key: &str, v: &Value) {
    let s = v.as_str().unwrap_or("");
    let on = v.as_bool().unwrap_or(false);
    match key {
        "theme" if ["azul", "verde", "roxo", "laranja", "rosa", "vermelho", "mono", "custom"].contains(&s) => store::save(json!({ "theme": s })),
        "customColor" | "customColor2" if is_color(s) => store::save(json!({ key: s })),
        "mode" => store::save(json!({ "mode": if s == "light" { "light" } else { "dark" } })),
        "gradOn" => store::save(json!({ "gradOn": on })),
        "onTop" => {
            store::save(json!({ "onTop": on }));
            if let Some(w) = app.get_webview_window("main") { let _ = w.set_always_on_top(on); }
            desktop::refresh_tray(app);
        }
        "autostart" => {
            let auto = app.autolaunch();
            let _ = if on { auto.enable() } else { auto.disable() };
            desktop::refresh_tray(app);
        }
        "reminderOn" => store::save(json!({ "reminderOn": on, "lastReminder": null })),
        "reminderTime" if s.len() == 5 => store::save(json!({ "reminderTime": s, "lastReminder": null })),
        "goalType" if ["off", "daily", "weekly"].contains(&s) => store::save(json!({ "goalType": s })),
        "goalTarget" => store::save(json!({ "goalTarget": v.as_i64().unwrap_or(1).clamp(1, 999) })),
        _ => {}
    }
}
#[tauri::command]
pub fn set_setting(app: AppHandle, key: String, value: Value) { apply(&app, &key, &value); }

