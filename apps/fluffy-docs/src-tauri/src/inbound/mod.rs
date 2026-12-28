use crate::{
    application::{
        documents::{self, Entry},
        roots::{Root, Roots},
    },
    infrastructure::watcher::Watcher,
};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

/// Shows the registered directories: their images may load and their changes are reported.
pub fn follow_roots(app: &AppHandle) {
    let paths = app.state::<Roots>().paths();
    app.state::<Watcher>().watch(&paths);
    for root in paths {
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
        follow_roots(window.app_handle());
        Ok(list)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn remove_root(app: AppHandle, path: PathBuf) -> Result<Vec<Root>, String> {
    let list = app.state::<Roots>().remove(&path)?;
    follow_roots(&app);
    Ok(list)
}

#[tauri::command(async)]
pub fn list_folder(roots: State<Roots>, path: PathBuf) -> Result<Vec<Entry>, String> {
    documents::list(&roots, &path)
}
