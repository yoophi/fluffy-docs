use crate::application::roots::{Root, Roots};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

/// Lets the webview load images from the registered directories.
pub fn allow_images(app: &AppHandle) {
    for root in app.state::<Roots>().paths() {
        if let Err(error) = app.asset_protocol_scope().allow_directory(&root, true) {
            eprintln!("Could not show images of {}: {error}", root.display());
        }
    }
}

#[tauri::command]
pub fn list_roots(roots: State<Roots>) -> Vec<Root> {
    roots.list()
}

/// Asks for one or more folders. Cancelling leaves the list as it is.
#[tauri::command]
pub async fn add_roots(window: WebviewWindow) -> Result<Vec<Root>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let picked = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("디렉터리 추가")
            .blocking_pick_folders()
            .unwrap_or_default();
        let paths: Vec<PathBuf> = picked
            .into_iter()
            .map(|path| path.into_path().map_err(|error| error.to_string()))
            .collect::<Result<_, _>>()?;
        let list = window.state::<Roots>().add(paths)?;
        allow_images(window.app_handle());
        Ok(list)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn remove_root(roots: State<Roots>, path: PathBuf) -> Result<Vec<Root>, String> {
    roots.remove(&path)
}
