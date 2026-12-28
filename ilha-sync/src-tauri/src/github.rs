//! Dados do GitHub e estatísticas.
use crate::store;
use chrono::{Datelike, Duration, NaiveDate};
use reqwest::{Client, RequestBuilder};
use serde_json::{json, Value};
use std::{collections::HashMap, sync::OnceLock};

pub fn client() -> &'static Client {
    static C: OnceLock<Client> = OnceLock::new();
    C.get_or_init(|| Client::builder().user_agent("ilha-sync").timeout(std::time::Duration::from_secs(20)).build().expect("http"))
}
pub fn api(url: &str) -> RequestBuilder { client().get(url).header("Accept", "application/vnd.github+json") }
pub fn enc(s: &str) -> String { url::form_urlencoded::byte_serialize(s.as_bytes()).collect() }
pub fn valid_user(u: &str) -> bool {
    (1..=39).contains(&u.len()) && !u.starts_with('-') && u.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}
pub fn today() -> NaiveDate { chrono::Local::now().date_naive() }
fn count(d: &Value) -> i64 { d["count"].as_i64().unwrap_or(0) }
pub fn date(d: &Value) -> Option<NaiveDate> { d["date"].as_str().and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()) }

pub fn stats(days: &[Value], now: NaiveDate) -> Value {
    let week0 = now - Duration::days(now.weekday().num_days_from_monday() as i64);
    let ds: Vec<(NaiveDate, i64)> = days.iter().filter_map(|d| Some((date(d)?, count(d)))).filter(|d| d.0 <= now).collect();
    let mut dow = [0i64; 7];
    let (mut best, mut run, mut total, mut week, mut month, mut today, mut active, mut max) = (0, 0, 0, 0, 0, 0, 0, 0);
    for &(d, n) in &ds {
        run = if n > 0 { run + 1 } else { 0 };
        best = best.max(run); total += n; max = max.max(n);
        if n > 0 { active += 1; }
        dow[d.weekday().num_days_from_sunday() as usize] += n;
        if d >= week0 { week += n; }
        if (d.year(), d.month()) == (now.year(), now.month()) { month += n; }
        if d == now { today = n; }
    }
    // hoje ainda pode ser preenchido, então um zero hoje não quebra a sequência
    let skip = matches!(ds.last(), Some(&(d, 0)) if d == now) as usize;
    let cur = ds.iter().rev().skip(skip).take_while(|d| d.1 > 0).count();
    let top = *dow.iter().max().unwrap_or(&0);
    let best_dow = if top > 0 { dow.iter().position(|&v| v == top).map_or(-1, |i| i as i64) } else { -1 };
    let avg = if ds.is_empty() { 0.0 } else { total as f64 / ds.len() as f64 };
    json!({ "cur": cur, "best": best, "today": today, "week": week, "month": month, "total": total,
            "maxDay": max, "active": active, "avg": avg, "bestDow": best_dow })
}

pub async fn contribs(user: &str, q: &str) -> Result<Value, String> {
    let url = format!("https://github-contributions-api.jogruber.de/v4/{}?y={}", enc(user), enc(q));
    let r = client().get(url).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() { return Err(r.status().to_string()); }
    let j: Value = r.json().await.map_err(|e| e.to_string())?;
    if j["contributions"].is_array() { Ok(j) } else { Err("resposta inválida".into()) }
}

async fn get_json(url: &str) -> Result<Value, &'static str> {
    let r = api(url).send().await.map_err(|_| "HTTP")?;
    match r.status().as_u16() {
        403 | 429 => Err("RATE"),
        200..=299 => r.json().await.map_err(|_| "HTTP"),
        _ => Err("HTTP"),
    }
}

pub async fn created_year(user: &str) -> Option<i64> {
    let p = get_json(&format!("https://api.github.com/users/{}", enc(user))).await.ok()?;
    p["created_at"].as_str()?.get(..4)?.parse().ok().filter(|y| *y >= 2007)
}

pub async fn repo_data(user: &str) -> Result<Value, &'static str> {
    let u = enc(user);
    let prof = get_json(&format!("https://api.github.com/users/{u}")).await?;
    let repos = get_json(&format!("https://api.github.com/users/{u}/repos?per_page=100&sort=pushed")).await?;
    let repos = repos.as_array().ok_or("HTTP")?;
    let commits = get_json(&format!(
        "https://api.github.com/search/commits?q={}&sort=author-date&order=desc&per_page=5", enc(&format!("author:{user}"))
    )).await.unwrap_or(Value::Null);
    let mut own: Vec<&Value> = repos.iter().filter(|r| r["fork"] != true).collect();
    let stars: i64 = own.iter().filter_map(|r| r["stargazers_count"].as_i64()).sum();
    own.sort_by_key(|r| -r["stargazers_count"].as_i64().unwrap_or(0));
    let top: Vec<Value> = own.iter().take(3).map(|r| json!({
        "name": r["name"], "stars": r["stargazers_count"], "lang": r["language"], "url": r["html_url"] })).collect();
    let commits: Vec<Value> = commits["items"].as_array().into_iter().flatten().map(|i| {
        let msg: String = i["commit"]["message"].as_str().unwrap_or("").lines().next().unwrap_or("").chars().take(80).collect();
        json!({ "msg": msg, "repo": i["repository"]["full_name"], "date": i["commit"]["author"]["date"], "url": i["html_url"] })
    }).collect();
    Ok(json!({
        "stars": stars, "partial": prof["public_repos"].as_u64().unwrap_or(0) > repos.len() as u64,
        "repos": prof["public_repos"], "followers": prof["followers"],
        "createdYear": prof["created_at"].as_str().and_then(|s| s.get(..4)).and_then(|s| s.parse::<i64>().ok()),
        "top": top, "commits": commits }))
}

fn language(path: &str) -> Option<&'static str> {
    let p = format!("/{}", path.to_lowercase());
    let skip = ["/node_modules/", "/vendor/", "/dist/", "/build/", "/target/", "/.git/", "/.next/", "/coverage/", "/__pycache__/"];
    if skip.iter().any(|d| p.contains(d)) || [".min.js", ".min.css", "package-lock.json", ".d.ts"].iter().any(|s| p.ends_with(s)) {
        return None;
    }
    Some(match p.rsplit_once('.')?.1 {
        "js" | "mjs" | "cjs" | "jsx" => "JavaScript", "ts" | "tsx" => "TypeScript", "py" => "Python",
        "html" | "htm" => "HTML", "css" => "CSS", "scss" | "sass" => "SCSS", "sql" => "SQL", "java" => "Java",
        "kt" => "Kotlin", "c" | "h" => "C", "cpp" | "cc" | "hpp" => "C++", "cs" => "C#", "php" => "PHP",
        "rb" => "Ruby", "go" => "Go", "rs" => "Rust", "swift" => "Swift", "sh" | "bash" => "Shell",
        "ps1" => "PowerShell", "lua" => "Lua", "dart" => "Dart", "vue" => "Vue", "svelte" => "Svelte", "r" => "R",
        _ => return None,
    })
}

/// Soma os bytes por extensão (o GitHub esconde SQL, por isso a contagem é própria).
pub async fn lang_data(user: &str) -> Result<Value, &'static str> {
    let all = get_json(&format!("https://api.github.com/users/{}/repos?per_page=100&sort=pushed", enc(user))).await?;
    let all: Vec<&Value> = all.as_array().ok_or("HTTP")?.iter().filter(|r| r["fork"] != true).collect();
    let mut bytes: HashMap<&str, u64> = HashMap::new();
    let (mut done, mut rate) = (0, false);
    for r in all.iter().take(15) {
        let url = format!("https://api.github.com/repos/{}/git/trees/{}?recursive=1",
            r["full_name"].as_str().unwrap_or(""), enc(r["default_branch"].as_str().unwrap_or("main")));
        match get_json(&url).await {
            Ok(t) => {
                for f in t["tree"].as_array().into_iter().flatten().filter(|f| f["type"] == "blob") {
                    if let Some(l) = language(f["path"].as_str().unwrap_or("")) {
                        *bytes.entry(l).or_default() += f["size"].as_u64().unwrap_or(0);
                    }
                }
                done += 1;
            }
            Err("RATE") => { rate = true; break; }
            Err(_) => {}
        }
    }
    if done == 0 && !all.is_empty() { return Err(if rate { "RATE" } else { "HTTP" }); }
    let total: u64 = bytes.values().sum();
    let mut langs: Vec<(&str, u64)> = bytes.into_iter().collect();
    langs.sort_by(|a, b| b.1.cmp(&a.1));
    let langs: Vec<Value> = langs.iter().map(|(n, b)| json!({
        "name": n, "bytes": b, "pct": if total > 0 { *b as f64 / total as f64 * 100.0 } else { 0.0 } })).collect();
    Ok(json!({ "langs": langs, "analyzed": done, "totalRepos": all.len(), "limited": rate || all.len() > 15 }))
}

/// Dados guardados de um gráfico, com as estatísticas recalculadas.
pub fn from_cache(user: &str, key: &str) -> Option<Value> {
    let hit = store::cache_get(&format!("d:{user}:{key}"))?;
    let days = hit["v"]["days"].as_array()?.clone();
    Some(json!({ "user": user, "minYear": hit["v"]["minYear"], "stats": stats(&days, today()), "days": days,
                 "offline": true, "cachedAt": hit["t"] }))
}
