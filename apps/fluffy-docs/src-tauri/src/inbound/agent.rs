//! Connection to the Agentic Workbench server, which runs the ACP agents.

use crate::infrastructure::server_executable;
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use workbench_desktop_client::{
    DesktopConnection, DesktopConnectionConfig, WindowConnection, WindowIdentity, EXIT_FLUSH_LIMIT,
};

pub struct Desktop {
    server: Arc<DesktopConnection>,
    /// Window labels are never reused within one app run, so one incarnation per run is enough.
    incarnation: String,
    /// Windows that asked for a connection and have not been retired yet.
    connected: Mutex<HashSet<String>>,
}

impl Desktop {
    pub fn new(app: &AppHandle) -> tauri::Result<Self> {
        Ok(Self {
            server: DesktopConnection::new(DesktopConnectionConfig {
                // The server and the provider logins are shared with Agentic Workbench.
                data_dir: app.path().data_dir()?.join("com.yoophi.agentic-workbench"),
                executable: server_executable(),
                runtime: tauri::async_runtime::handle().inner().clone(),
                shutdown_limit: EXIT_FLUSH_LIMIT,
            }),
            incarnation: uuid::Uuid::new_v4().to_string(),
            connected: Mutex::default(),
        })
    }

    fn identity<'a>(&'a self, label: &'a str, origin: &'a str) -> WindowIdentity<'a> {
        WindowIdentity {
            label,
            incarnation: &self.incarnation,
            origin,
        }
    }

    /// Closes the window's bench, which ends its agent session. `shutdown` waits for it.
    pub fn retire(&self, label: &str) {
        if self.connected.lock().unwrap().remove(label) {
            self.server
                .retire_window_detached(label.to_owned(), self.incarnation.clone(), true);
        }
    }

    /// Quitting does not destroy the windows first, so their sessions are ended here. A session left
    /// running keeps its conversation locked, and the next launch could not continue it.
    pub async fn shutdown(&self) {
        let open: Vec<String> = self.connected.lock().unwrap().iter().cloned().collect();
        for label in open {
            self.retire(&label);
        }
        self.server.shutdown().await;
    }
}

#[tauri::command]
pub async fn agent_connection(
    window: WebviewWindow,
    state: State<'_, Desktop>,
) -> Result<WindowConnection, String> {
    let url = window.url().map_err(|error| error.to_string())?;
    // The server checks the origin at issuance and again on each browser call.
    let origin = own_origin(&url).ok_or("This window cannot connect to the agent server.")?;
    state
        .connected
        .lock()
        .unwrap()
        .insert(window.label().to_owned());
    state
        .server
        .window_connection(state.identity(window.label(), origin))
        .await
}

/// The origin of a page that belongs to this app, or `None` for any other page.
pub fn own_origin(url: &tauri::Url) -> Option<&'static str> {
    match (url.scheme(), url.host_str(), url.port()) {
        ("tauri", Some("localhost"), None) => Some("tauri://localhost"),
        ("http", Some("tauri.localhost"), None) => Some("http://tauri.localhost"),
        ("http", Some("localhost"), Some(1428)) if cfg!(debug_assertions) => {
            Some("http://localhost:1428")
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::own_origin;

    #[test]
    fn only_the_pages_of_this_app_are_its_own() {
        let own = |url: &str| own_origin(&url.parse().unwrap());
        assert_eq!(
            own("tauri://localhost/index.html"),
            Some("tauri://localhost")
        );
        assert_eq!(own("http://localhost:1428/"), Some("http://localhost:1428"));
        for url in [
            "https://example.com/",
            "http://localhost.example.com:1428/",
            "http://localhost:3000/",
            "file:///etc/hosts",
        ] {
            assert_eq!(own(url), None, "{url}");
        }
    }
}
