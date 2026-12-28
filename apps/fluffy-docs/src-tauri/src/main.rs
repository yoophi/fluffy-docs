#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod application;
mod domain;
mod inbound;
mod infrastructure;

use application::roots::Roots;
use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config = app.path().app_config_dir()?;
            std::fs::create_dir_all(&config)?;
            app.manage(Roots::load(config.join("roots.json")));
            inbound::allow_images(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inbound::list_roots,
            inbound::add_roots,
            inbound::remove_root
        ])
        .run(tauri::generate_context!())
        .expect("failed to run fluffy-docs");
}
