//! Integração com o sistema: avisos do Windows, bandeja e menus.
use crate::{commands, store};
use tauri::{menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;

pub const APP_ID: &str = "dev.ilhasync.app";

pub fn open_github(u: &str) {
    if url::Url::parse(u).is_ok_and(|x| x.scheme() == "https" && x.host_str() == Some("github.com")) { let _ = open::that(u); }
}
pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") { let _ = w.show(); }
}

/// O Windows só mostra avisos de apps portáteis se o identificador estiver registrado.
pub fn register_app_id() {
    #[cfg(windows)]
    {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        if let Ok((key, _)) = hkcu.create_subkey(format!("Software\\Classes\\AppUserModelId\\{APP_ID}")) {
            let _ = key.set_value("DisplayName", &"Ilha Sync");
        }
    }
}

#[cfg_attr(not(windows), allow(unused_variables))]
pub fn toast(app: &AppHandle, title: &str, body: &str, url: Option<String>, sound: bool) {
    #[cfg(windows)]
    {
        use tauri_winrt_notification::{Sound, Toast};
        let app = app.clone();
        let _ = Toast::new(APP_ID).title(title).text1(body).sound(if sound { Some(Sound::Default) } else { None })
            .on_activated(move |_| {
                match &url {
                    Some(u) => open_github(u),
                    None => { show(&app); let _ = app.emit("wake", ()); }
                }
                Ok(())
            })
            .show();
    }
}

fn check(app: &AppHandle, id: &str, label: &str, on: bool) -> tauri::Result<CheckMenuItem<tauri::Wry>> {
    CheckMenuItem::with_id(app, id, label, true, on, None::<&str>)
}
fn item(app: &AppHandle, id: &str, label: &str) -> tauri::Result<MenuItem<tauri::Wry>> {
    MenuItem::with_id(app, id, label, true, None::<&str>)
}
fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    Menu::with_items(app, &[
        &item(app, "toggle", "Mostrar ou ocultar ilha")?,
        &item(app, "settings", "Configurações")?,
        &PredefinedMenuItem::separator(app)?,
        &check(app, "onTop", "Ficar por cima das outras janelas", store::cfg()["onTop"] != false)?,
        &check(app, "autostart", "Iniciar com o Windows", app.autolaunch().is_enabled().unwrap_or(false))?,
        &PredefinedMenuItem::separator(app)?,
        &item(app, "quit", "Sair")?,
    ])
}
fn toggle(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = if w.is_visible().unwrap_or(false) { w.hide() } else { w.show() };
    }
}
pub fn refresh_tray(app: &AppHandle) {
    if let (Some(t), Ok(m)) = (app.tray_by_id("tray"), tray_menu(app)) { let _ = t.set_menu(Some(m)); }
}
pub fn on_menu(app: &AppHandle, id: &str) {
    match id {
        "toggle" => toggle(app),
        "settings" => { show(app); let _ = app.emit("openSettings", ()); }
        "onTop" => { commands::apply(app, "onTop", &(store::cfg()["onTop"] == false).into()); let _ = app.emit("settingsChanged", ()); }
        "autostart" => {
            let on = !app.autolaunch().is_enabled().unwrap_or(false);
            commands::apply(app, "autostart", &on.into());
            let _ = app.emit("settingsChanged", ());
        }
        "logout" => { commands::logout(); let _ = app.emit("askUser", ()); }
        "quit" => app.exit(0),
        _ => {}
    }
}
pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id("tray")
        .icon(tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .tooltip("Ilha Sync")
        .menu(&tray_menu(app)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { toggle(tray.app_handle()); }
        })
        .build(app)?;
    Ok(())
}
#[tauri::command]
pub fn context_menu(window: tauri::Window) -> Result<(), String> {
    let app = window.app_handle();
    let menu = (|| Menu::with_items(app, &[&item(app, "logout", "Sair da conta")?, &PredefinedMenuItem::separator(app)?, &item(app, "quit", "Sair")?]))()
        .map_err(|e| e.to_string())?;
    window.popup_menu(&menu).map_err(|e| e.to_string())
}
