#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod commands;
mod desktop;
mod github;
mod island;
mod notif;
mod store;

use std::time::Duration;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| desktop::show(app)))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .on_menu_event(|app, e| desktop::on_menu(app, e.id().as_ref()))
        .invoke_handler(tauri::generate_handler![
            island::set_state, island::drag_start, island::drag_end, island::reset_pos, desktop::context_menu,
            commands::cached, commands::data, commands::repos, commands::langs, commands::compare, commands::save_image,
            commands::open_url, commands::open_repo, commands::quit, commands::login, commands::logout,
            commands::get_settings, commands::set_setting,
            notif::notif_list, notif::notif_read, notif::notif_delete, notif::notif_clear, notif::notif_check,
            notif::notif_repos, notif::notif_prefs_get, notif::notif_prefs_set, notif::token_set, notif::token_clear,
        ])
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let old = app.path().data_dir().ok().map(|d| d.join("github-notch"));
            store::init(dir, old);
            desktop::register_app_id();
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Ilha Sync").inner_size(210.0, 46.0).decorations(false).transparent(true)
                .resizable(false).skip_taskbar(true).shadow(false)
                .always_on_top(store::cfg()["onTop"] != false)
                .build()?;
            island::start(app.handle());
            desktop::create_tray(app.handle())?;
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(8)).await;
                loop {
                    commands::check_reminder(&handle).await;
                    notif::poll(&handle, false).await;
                    tokio::time::sleep(Duration::from_secs(30)).await;
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erro ao iniciar a Ilha Sync");
}
