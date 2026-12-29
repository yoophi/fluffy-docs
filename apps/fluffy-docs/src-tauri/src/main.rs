#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod application;
mod domain;
mod inbound;
mod infrastructure;

use application::{changes::Changes, roots::Roots};
use inbound::{agent, html, mcp};
use infrastructure::watcher::Watcher;
use tauri::{Emitter, Manager};

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(html::Pages::default())
        .register_uri_scheme_protocol(html::SCHEME, |context, request| {
            let pages = context.app_handle().state::<html::Pages>();
            pages.respond(request.uri().path())
        })
        // Whatever a document contains, the window never leaves the app for another page. The frames of HTML documents
        // ask here too, and `html::Pages` sees to it that only they get a page.
        .plugin(
            tauri::plugin::Builder::<_>::new("stay")
                .on_navigation(|_, url| {
                    agent::own_origin(url).is_some() || url.scheme() == html::SCHEME
                })
                .build(),
        )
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
            app.manage(agent::Desktop::new(app.handle())?);
            app.manage(mcp::Screen::default());
            if let Err(error) = mcp::start(app.handle()) {
                eprintln!("Could not start fluffy-docs MCP server: {error}");
            }
            if let Some(window) = app.get_webview_window("main") {
                html::close_leaks(&window)?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                window.state::<agent::Desktop>().retire(window.label());
            }
        })
        .invoke_handler(tauri::generate_handler![
            inbound::list_roots,
            inbound::add_roots,
            inbound::remove_root,
            inbound::list_folder,
            inbound::read_document,
            html::open_page,
            inbound::resolve_link,
            inbound::open_external,
            inbound::rename_entry,
            inbound::move_entry,
            inbound::create_folder,
            inbound::trash_entry,
            inbound::hide_entry,
            inbound::reveal_entry,
            inbound::list_changes,
            inbound::change_sides,
            inbound::revert_change,
            inbound::accept_change,
            agent::agent_connection,
            mcp::mcp_url,
            mcp::report_context
        ])
        .build(tauri::generate_context!())
        .expect("failed to build fluffy-docs")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                tauri::async_runtime::block_on(app.state::<agent::Desktop>().shutdown());
            }
        });
}
