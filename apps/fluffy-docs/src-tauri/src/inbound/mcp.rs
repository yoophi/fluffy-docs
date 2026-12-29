//! The document tools agents use, inside the app and out, served over HTTP on this computer only.

use super::moved;
use crate::application::{
    changes::Changes,
    documents::{self, Document, Link},
    roots::Roots,
};
use rmcp::{
    handler::server::wrapper::{Json, Parameters},
    model::{CallToolResult, ContentBlock},
    schemars, tool, tool_handler, tool_router,
    transport::streamable_http_server::{
        session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    net::{SocketAddr, TcpListener},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};
use tauri::{AppHandle, Emitter, Manager, State};

const DEFAULT_ADDR: &str = if cfg!(dev) {
    "127.0.0.1:7444"
} else {
    "127.0.0.1:7443"
};

/// The address the MCP server listens on, or why it does not.
static BOUND: OnceLock<Result<SocketAddr, String>> = OnceLock::new();

/// The URL an agent session in `root` uses to reach this app's MCP server. Without the server no
/// session starts: the user could neither see nor undo what the agent does.
#[tauri::command(async)]
pub fn mcp_url(roots: State<Roots>, root: PathBuf) -> Result<String, String> {
    let address = BOUND
        .get()
        .ok_or("문서 도구를 아직 열지 못했습니다.")?
        .clone()?;
    roots.prepare_agent_log(&root)?;
    Ok(format!("http://{address}/mcp"))
}

/// What the user is looking at.
#[derive(Clone, Default)]
struct Showing {
    root: Option<String>,
    document: Option<String>,
}

#[derive(Default)]
pub struct Screen(Mutex<Showing>);

#[tauri::command]
pub fn report_context(screen: State<Screen>, root: Option<String>, document: Option<String>) {
    *screen.0.lock().unwrap() = Showing { root, document };
}

#[derive(Serialize, schemars::JsonSchema)]
struct Directory {
    path: String,
    name: String,
    /// False when the directory cannot be found right now.
    available: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
struct Context {
    /// The registered directories. Nothing outside them can be read or changed.
    directories: Vec<Directory>,
    /// The directory the user has open.
    active_directory: Option<String>,
    /// The document the user is reading.
    open_document: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct DocumentPath {
    /// Absolute path of a Markdown or HTML file in a registered directory.
    path: PathBuf,
}

#[derive(Serialize, schemars::JsonSchema)]
struct ReadDocument {
    #[serde(flatten)]
    document: Document,
    /// Links of a Markdown document to other documents. One without a path is broken.
    links: Vec<Link>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WriteDocument {
    /// Absolute path. Missing folders are created.
    path: PathBuf,
    /// The whole new text.
    text: String,
    /// The version from read_document. Omit it only to create a new document.
    expected_version: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EditDocument {
    path: PathBuf,
    /// Text that occurs exactly once in the document, line breaks included.
    old_text: String,
    new_text: String,
    /// The version from read_document or from the last change.
    expected_version: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MoveDocument {
    path: PathBuf,
    /// Absolute new path with the file name. Missing folders are created, existing files are never replaced.
    new_path: PathBuf,
    expected_version: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TrashDocument {
    path: PathBuf,
    expected_version: String,
}

#[derive(Serialize, schemars::JsonSchema)]
struct Written {
    path: String,
    /// Pass it as expectedVersion to the next change of this document.
    version: String,
}

impl From<Document> for Written {
    fn from(document: Document) -> Self {
        Self {
            path: document.path,
            version: document.version,
        }
    }
}

fn failure(message: impl ToString) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message.to_string())])
}

struct FluffyDocsServer {
    app: AppHandle,
}

#[tool_handler(
    name = "fluffy-docs",
    instructions = "Markdown and HTML documents the user browses in the fluffy-docs app. Call get_instructions before reading or changing them. Change documents only with these tools, so that the user can review and undo each change."
)]
impl rmcp::ServerHandler for FluffyDocsServer {}

// rmcp tools fail with a whole CallToolResult, so the helpers they `?` on return the same type.
#[allow(clippy::result_large_err)]
impl FluffyDocsServer {
    /// Runs file work off the async threads.
    async fn run<T: Send + 'static>(
        &self,
        act: impl FnOnce(&AppHandle) -> Result<T, String> + Send + 'static,
    ) -> Result<T, CallToolResult> {
        let app = self.app.clone();
        tauri::async_runtime::spawn_blocking(move || act(&app))
            .await
            .map_err(failure)?
            .map_err(failure)
    }

    async fn change<T: Send + 'static>(
        &self,
        act: impl FnOnce(&Changes, &Roots) -> Result<T, String> + Send + 'static,
    ) -> Result<T, CallToolResult> {
        self.run(move |app| {
            let result = act(&app.state::<Changes>(), &app.state::<Roots>());
            let _ = app.emit("changes-changed", ());
            result
        })
        .await
    }
}

#[tool_router]
impl FluffyDocsServer {
    #[tool(description = "Read the agent guide bundled with this version of fluffy-docs.")]
    async fn get_instructions(&self) -> String {
        include_str!("../../../../../plugins/fluffy-docs/skills/fluffy-docs/SKILL.md").to_owned()
    }

    #[tool(
        description = "List the registered directories and tell which directory and document the user is looking at."
    )]
    async fn get_context(&self) -> Json<Context> {
        let showing = self.app.state::<Screen>().0.lock().unwrap().clone();
        let directories = self.app.state::<Roots>().list();
        Json(Context {
            directories: directories
                .into_iter()
                .map(|root| Directory {
                    path: root.path,
                    name: root.name,
                    available: root.available,
                })
                .collect(),
            active_directory: showing.root,
            open_document: showing.document.filter(|path| Path::new(path).is_file()),
        })
    }

    #[tool(description = "Show a document in the app window and bring the window to the front.")]
    async fn open_document(
        &self,
        Parameters(args): Parameters<DocumentPath>,
    ) -> Result<Json<Written>, CallToolResult> {
        self.run(move |app| {
            let document = documents::read(&app.state::<Roots>(), &args.path)?;
            let window = app.get_webview_window("main").ok_or("창이 없습니다.")?;
            let shown = window
                .emit(
                    "open-document",
                    serde_json::json!({ "path": document.path }),
                )
                .and_then(|_| window.unminimize())
                .and_then(|_| window.show())
                .and_then(|_| window.set_focus());
            shown.map_err(|error| error.to_string())?;
            Ok(Json(document.into()))
        })
        .await
    }

    #[tool(
        description = "Read a document: its text, its version for the next change, and its links to other documents."
    )]
    async fn read_document(
        &self,
        Parameters(args): Parameters<DocumentPath>,
    ) -> Result<Json<ReadDocument>, CallToolResult> {
        self.run(move |app| {
            let roots = app.state::<Roots>();
            let document = documents::read(&roots, &args.path)?;
            let links = documents::links(&roots, document.path.as_ref(), &document.text);
            Ok(Json(ReadDocument { document, links }))
        })
        .await
    }

    #[tool(
        description = "Create a document, or replace the whole text of an existing one at the version last read. Prefer edit_document for small changes."
    )]
    async fn write_document(
        &self,
        Parameters(args): Parameters<WriteDocument>,
    ) -> Result<Json<Written>, CallToolResult> {
        self.change(move |changes, roots| {
            changes.write(
                roots,
                &args.path,
                &args.text,
                args.expected_version.as_deref(),
            )
        })
        .await
        .map(|document| Json(document.into()))
    }

    #[tool(description = "Replace one exact passage of a document at the version last read.")]
    async fn edit_document(
        &self,
        Parameters(args): Parameters<EditDocument>,
    ) -> Result<Json<Written>, CallToolResult> {
        self.change(move |changes, roots| {
            changes.edit(
                roots,
                &args.path,
                &args.old_text,
                &args.new_text,
                &args.expected_version,
            )
        })
        .await
        .map(|document| Json(document.into()))
    }

    #[tool(
        description = "Rename a document or move it to another folder. Links to it are not updated; fix them afterwards."
    )]
    async fn move_document(
        &self,
        Parameters(args): Parameters<MoveDocument>,
    ) -> Result<Json<Written>, CallToolResult> {
        let (from, document) = self
            .change(move |changes, roots| {
                let from = roots.resolve(&args.path)?;
                let document =
                    changes.move_to(roots, &args.path, &args.new_path, &args.expected_version)?;
                Ok((from, document))
            })
            .await?;
        moved(&self.app, &from, &document.path);
        Ok(Json(document.into()))
    }

    #[tool(description = "Move a document to the Trash. The user can restore it in the app.")]
    async fn trash_document(
        &self,
        Parameters(args): Parameters<TrashDocument>,
    ) -> Result<String, CallToolResult> {
        self.change(move |changes, roots| changes.trash(roots, &args.path, &args.expected_version))
            .await
            .map(|()| "Moved to the Trash.".to_owned())
    }
}

pub fn start(app: &AppHandle) -> Result<(), String> {
    let address = std::env::var("FLUFFY_DOCS_MCP_ADDR").unwrap_or_else(|_| DEFAULT_ADDR.into());
    let listener = listen(&address);
    let bound = match &listener {
        Ok(listener) => listener.local_addr().map_err(|error| error.to_string()),
        Err(error) => Err(error.clone()),
    };
    let _ = BOUND.set(bound.clone());
    let (listener, address) = (listener?, bound?);

    let app = app.clone();
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .enforce_origin_validation()
        .with_allowed_hosts(["localhost".to_owned(), address.ip().to_string()]);
    let service = StreamableHttpService::new(
        move || Ok(FluffyDocsServer { app: app.clone() }),
        LocalSessionManager::default().into(),
        config,
    );
    let router = axum::Router::new().route_service("/mcp", service);

    tauri::async_runtime::spawn(async move {
        let result = async {
            let listener = tokio::net::TcpListener::from_std(listener)?;
            axum::serve(listener, router).await
        }
        .await;
        if let Err(error) = result {
            eprintln!("fluffy-docs MCP server stopped: {error}");
        }
    });
    Ok(())
}

fn listen(address: &str) -> Result<TcpListener, String> {
    let parsed: SocketAddr = address
        .parse()
        .map_err(|_| format!("MCP 주소가 올바르지 않습니다: {address}"))?;
    if !parsed.ip().is_loopback() {
        return Err(format!("MCP 주소는 루프백 주소여야 합니다: {address}"));
    }
    let listener = TcpListener::bind(parsed)
        .and_then(|listener| listener.set_nonblocking(true).map(|_| listener));
    listener.map_err(|error| {
        format!("agent가 쓸 문서 도구를 열지 못했습니다. {address}을 쓰는 다른 프로그램을 끄고 앱을 다시 켜세요. ({error})")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_that_cannot_be_served_is_explained() {
        let taken = listen("127.0.0.1:0").unwrap().local_addr().unwrap();
        let holder = TcpListener::bind(taken).unwrap();
        let error = listen(&holder.local_addr().unwrap().to_string()).unwrap_err();
        assert!(error.contains(&taken.port().to_string()), "{error}");
        assert!(listen("0.0.0.0:0").is_err());
    }
}
