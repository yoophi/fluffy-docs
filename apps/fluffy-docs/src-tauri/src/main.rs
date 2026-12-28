#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod application;
mod domain;
mod inbound;
mod infrastructure;

use application::{changes::Changes, roots::Roots};
use inbound::mcp;
use infrastructure::watcher::Watcher;
use tauri::{Emitter, Manager};

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config = app.path().app_config_dir()?;
            std::fs::create_dir_all(&config)?;
            app.manage(Roots::load(config.join("roots.json")));
            let handle = app.handle().clone();
            app.manage(Watcher::new(move |paths| {
                let _ = handle.emit("files-changed", serde_json::json!({ "paths": paths }));
            })?);
            inbound::follow_roots(app.handle());
            app.manage(Changes::load(app.path().app_data_dir()?.join("changes")));
            app.manage(mcp::Screen::default());
            if let Err(error) = mcp::start(app.handle()) {
                eprintln!("Could not start fluffy-docs MCP server: {error}");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inbound::list_roots,
            inbound::add_roots,
            inbound::remove_root,
            inbound::list_folder,
            inbound::read_document,
            inbound::resolve_link,
            inbound::open_external,
            inbound::rename_entry,
            inbound::move_entry,
            inbound::create_folder,
            inbound::trash_entry,
            inbound::reveal_entry,
            inbound::list_changes,
            inbound::change_sides,
            inbound::revert_change,
            inbound::accept_change,
            mcp::mcp_url,
            mcp::report_context
        ])
        .run(tauri::generate_context!())
        .expect("failed to run fluffy-docs");
}
