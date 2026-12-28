//! Janela flutuante: tamanho, animação e arrasto.
use crate::store;
use serde_json::json;
use std::{sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Mutex}, thread, time::{Duration, Instant}};
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewWindow};

const COLLAPSED: (f64, f64) = (210.0, 46.0);
const EXPANDED_W: f64 = 600.0;

struct Island { anchor: Option<(f64, f64)>, size: (f64, f64), shown: (f64, f64) }
static ISLAND: Mutex<Island> = Mutex::new(Island { anchor: None, size: COLLAPSED, shown: COLLAPSED });
static ANIMATION: AtomicU64 = AtomicU64::new(0);
static DRAGGING: AtomicBool = AtomicBool::new(false);

fn island() -> std::sync::MutexGuard<'static, Island> { ISLAND.lock().unwrap_or_else(|e| e.into_inner()) }
fn window(app: &AppHandle) -> Option<WebviewWindow> { app.get_webview_window("main") }

/// Posiciona a ilha usando o centro do topo (em pixels físicos) como âncora.
fn set(w: &WebviewWindow, width: f64, height: f64) {
    let anchor = island().anchor;
    let monitors = w.available_monitors().unwrap_or_default();
    let found = anchor.and_then(|(x, y)| monitors.iter().find(|m| {
        let (p, s) = (m.position(), m.size());
        x >= p.x as f64 && x < p.x as f64 + s.width as f64 && y >= p.y as f64 && y < p.y as f64 + s.height as f64
    }).cloned());
    let Some(m) = found.clone().or_else(|| w.primary_monitor().ok().flatten()) else { return };
    let (x, y) = match (found, anchor) {
        (Some(_), Some(a)) => a,
        _ => (m.position().x as f64 + m.size().width as f64 / 2.0, m.position().y as f64),
    };
    island().anchor = Some((x, y));
    let area = m.work_area();
    let (pw, ph) = (width * m.scale_factor(), height * m.scale_factor());
    let clamp = |v: f64, start: i32, len: u32, size: f64| v.min(start as f64 + len as f64 - size).max(start as f64);
    let left = clamp(x - pw / 2.0, area.position.x, area.size.width, pw);
    let top = clamp(y, area.position.y, area.size.height, ph);
    let _ = w.set_size(LogicalSize::new(width, height));
    let _ = w.set_position(PhysicalPosition::new(left.round() as i32, top.round() as i32));
}

pub fn start(app: &AppHandle) {
    let pos = &store::cfg()["pos"];
    island().anchor = pos["cx"].as_f64().zip(pos["y"].as_f64());
    if let Some(w) = window(app) { set(&w, COLLAPSED.0, COLLAPSED.1); }
}

fn animate(app: AppHandle, to: (f64, f64), ms: f64) {
    let id = ANIMATION.fetch_add(1, Ordering::SeqCst) + 1;
    let from = island().shown;
    thread::spawn(move || {
        let t0 = Instant::now();
        while ANIMATION.load(Ordering::SeqCst) == id && !DRAGGING.load(Ordering::SeqCst) {
            let k = if from == to { 1.0 } else { (t0.elapsed().as_secs_f64() * 1000.0 / ms).min(1.0) };
            let e = 1.0 - (1.0 - k).powi(3);
            let now = ((from.0 + (to.0 - from.0) * e).round(), (from.1 + (to.1 - from.1) * e).round());
            island().shown = now;
            if let Some(w) = window(&app) { set(&w, now.0, now.1); }
            if k >= 1.0 { break; }
            thread::sleep(Duration::from_millis(16));
        }
    });
}

#[tauri::command]
pub fn set_state(app: AppHandle, state: String, height: Option<f64>) {
    let open = state == "expanded";
    let size = if open { (EXPANDED_W, height.unwrap_or(260.0)) } else { COLLAPSED };
    island().size = size;
    if !DRAGGING.load(Ordering::SeqCst) { animate(app, size, if open { 420.0 } else { 320.0 }); }
}

#[tauri::command]
pub fn drag_start(app: AppHandle) {
    let Some(w) = window(&app) else { return };
    let (Ok(cursor), Ok(pos)) = (app.cursor_position(), w.outer_position()) else { return };
    if DRAGGING.swap(true, Ordering::SeqCst) { return; }
    let size = island().size;
    island().shown = size;
    let _ = w.set_size(LogicalSize::new(size.0, size.1));
    let (dx, dy) = (cursor.x - pos.x as f64, cursor.y - pos.y as f64);
    thread::spawn(move || {
        let t0 = Instant::now();
        // o limite de 60 s evita que a ilha fique presa ao cursor se o "soltar" se perder
        while DRAGGING.load(Ordering::SeqCst) && t0.elapsed() < Duration::from_secs(60) {
            if let Ok(c) = app.cursor_position() {
                let _ = w.set_position(PhysicalPosition::new((c.x - dx) as i32, (c.y - dy) as i32));
            }
            thread::sleep(Duration::from_millis(8));
        }
    });
}

#[tauri::command]
pub fn drag_end(app: AppHandle) {
    if !DRAGGING.swap(false, Ordering::SeqCst) { return; }
    let Some(w) = window(&app) else { return };
    if let (Ok(p), Ok(s)) = (w.outer_position(), w.outer_size()) {
        island().anchor = Some((p.x as f64 + s.width as f64 / 2.0, p.y as f64));
    }
    let (size, anchor) = { let i = island(); (i.size, i.anchor) };
    island().shown = size;
    set(&w, size.0, size.1);
    if let Some((cx, y)) = anchor { store::save(json!({ "pos": { "cx": cx, "y": y } })); }
}

#[tauri::command]
pub fn reset_pos(app: AppHandle) {
    island().anchor = None;
    store::save(json!({ "pos": null }));
    let shown = island().shown;
    if let Some(w) = window(&app) { set(&w, shown.0, shown.1); }
}
