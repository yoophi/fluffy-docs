//! Connection to the Agentic Workbench server, which runs the ACP agents.

use tauri::{AppHandle, Manager, State, WebviewWindow};
use workbench_desktop_client::{AgentWindows, WindowConnection};

const DEV_PORT: u16 = 1428;

pub fn agent_windows(app: &AppHandle) -> tauri::Result<AgentWindows> {
    Ok(AgentWindows::new(
        &app.path().data_dir()?,
        tauri::async_runtime::handle().inner().clone(),
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../vendor/agentic-workspace/target"),
        DEV_PORT,
    ))
}

/// Whether the page belongs to this app.
pub fn is_own_page(url: &tauri::Url) -> bool {
    workbench_desktop_client::own_origin(url, DEV_PORT).is_some()
}

#[tauri::command]
pub async fn agent_connection(
    window: WebviewWindow,
    state: State<'_, AgentWindows>,
) -> Result<WindowConnection, String> {
    let url = window.url().map_err(|error| error.to_string())?;
    state.connect(window.label(), &url).await
}
