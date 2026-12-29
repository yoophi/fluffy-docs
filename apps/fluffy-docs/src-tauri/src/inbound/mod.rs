pub mod agent;
pub mod html;
pub mod mcp;

use crate::{
    application::{
        changes::{Change, Changes, Reverted, Sides},
        documents::{self, Document, Entry, LinkTarget},
        hidden,
        roots::{Root, Roots},
    },
    infrastructure::watcher::Watcher,
};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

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

/// Also takes up directories on disks that came back since the last call.
#[tauri::command(async)]
pub fn list_roots(app: AppHandle) -> Vec<Root> {
    follow_roots(&app);
    app.state::<Roots>().list()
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

/// Keeps unreviewed changes on an entry that now lives at `to`.
fn followed(app: &AppHandle, from: &Path, to: PathBuf) -> Result<PathBuf, String> {
    let real = app.state::<Roots>().resolve(&to)?;
    app.state::<Changes>().follow(from, &real)?;
    let _ = app.emit("changes-changed", ());
    Ok(to)
}

#[tauri::command(async)]
pub fn rename_entry(
    app: AppHandle,
    roots: State<Roots>,
    path: PathBuf,
    name: String,
) -> Result<PathBuf, String> {
    let from = roots.resolve(&path)?;
    let to = documents::rename(&roots, &path, &name)?;
    followed(&app, &from, to)
}

#[tauri::command(async)]
pub fn move_entry(
    app: AppHandle,
    roots: State<Roots>,
    from: PathBuf,
    to: PathBuf,
) -> Result<PathBuf, String> {
    let old = roots.resolve(&from)?;
    let to = documents::move_to(&roots, &from, &to)?;
    followed(&app, &old, to)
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
pub fn hide_entry(roots: State<Roots>, path: PathBuf, hide: bool) -> Result<(), String> {
    hidden::set(&roots, &path, hide)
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

#[tauri::command]
pub fn list_changes(changes: State<Changes>, root: PathBuf) -> Vec<Change> {
    changes.list(&root)
}

#[tauri::command(async)]
pub fn change_sides(changes: State<Changes>, id: String) -> Result<Sides, String> {
    changes.sides(&id)
}

/// Lets the screen stay with a document it did not move itself.
fn moved(app: &AppHandle, from: &Path, to: &str) {
    let _ = app.emit(
        "document-moved",
        serde_json::json!({ "from": from, "to": to }),
    );
}

#[tauri::command(async)]
pub fn revert_change(window: WebviewWindow, id: String) -> Result<(), String> {
    let app = window.app_handle();
    let revert = |force| {
        app.state::<Changes>()
            .revert(&app.state::<Roots>(), &id, force)
    };
    let confirmed = || {
        app.dialog()
            .message(
                "agent가 고친 뒤 다시 바뀐 파일입니다. 되돌리면 지금 내용은 휴지통으로 갑니다.",
            )
            .title("되돌리기")
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                "되돌리기".into(),
                "취소".into(),
            ))
            .parent(&window)
            .blocking_show()
    };
    let changes = app.state::<Changes>().list(Path::new("/"));
    let change = changes.into_iter().find(|change| change.id == id);
    let result = match revert(false) {
        Ok(Reverted::ChangedSince) if confirmed() => revert(true),
        other => other,
    };
    if let (Ok(Reverted::Done), Some(change)) = (&result, change) {
        if let Some(back) = change.moved_from {
            moved(app, Path::new(&change.path), &back);
        }
    }
    let result = result.map(|_| ());
    let _ = app.emit("changes-changed", ());
    result
}

#[tauri::command(async)]
pub fn accept_change(app: AppHandle, id: String) -> Result<(), String> {
    let result = app.state::<Changes>().accept(&id);
    let _ = app.emit("changes-changed", ());
    result
}
