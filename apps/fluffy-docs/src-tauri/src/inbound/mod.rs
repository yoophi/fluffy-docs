use crate::{
    application::{
        documents::{self, Document, Entry, LinkTarget},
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

#[tauri::command(async)]
pub fn read_document(roots: State<Roots>, path: PathBuf) -> Result<Document, String> {
    documents::read(&roots, &path)
}

#[tauri::command(async)]
pub fn resolve_link(
    roots: State<Roots>,
    from: PathBuf,
    href: String,
) -> Result<Option<LinkTarget>, String> {
    documents::resolve_link(&roots, &from, &href)
}

/// Opens a link of a document in the default browser or mail app.
#[tauri::command(async)]
pub fn open_external(url: String) -> Result<(), String> {
    let scheme = url
        .split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(scheme.as_str(), "http" | "https" | "mailto") {
        return Err("웹 주소와 메일 주소만 엽니다.".into());
    }
    std::process::Command::new("open")
        .arg(url)
        .status()
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command(async)]
pub fn rename_entry(roots: State<Roots>, path: PathBuf, name: String) -> Result<PathBuf, String> {
    documents::rename(&roots, &path, &name)
}

#[tauri::command(async)]
pub fn move_entry(roots: State<Roots>, from: PathBuf, to: PathBuf) -> Result<PathBuf, String> {
    documents::move_to(&roots, &from, &to)
}

#[tauri::command(async)]
pub fn create_folder(
    roots: State<Roots>,
    parent: PathBuf,
    name: String,
) -> Result<PathBuf, String> {
    documents::create_folder(&roots, &parent, &name)
}

#[tauri::command(async)]
pub fn trash_entry(roots: State<Roots>, path: PathBuf) -> Result<(), String> {
    documents::trash(&roots, &path)
}

#[tauri::command(async)]
pub fn reveal_entry(roots: State<Roots>, path: PathBuf) -> Result<(), String> {
    std::process::Command::new("open")
        .arg("-R")
        .arg(roots.resolve(&path)?)
        .status()
        .map_err(|error| error.to_string())?;
    Ok(())
}
