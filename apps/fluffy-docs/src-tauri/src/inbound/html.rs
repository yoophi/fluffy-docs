//! Serves HTML documents to the frame that shows them. They may come from anywhere, so they are kept away from
//! the app, from other files and from the network.

use crate::{
    application::{documents, roots::Roots},
    domain::is_html,
};
use objc2::{class, msg_send, rc::Retained, runtime::AnyObject, sel};
use objc2_foundation::{NSArray, NSString};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{
    http::{header, Response},
    State, WebviewWindow,
};

pub const SCHEME: &str = "html-document";

/// Diagrams made with scripts must work, so a page may run its own. `sandbox` without `allow-same-origin` takes away
/// everything a script could reach outside its page, and nothing may be loaded except the fonts of Google.
const POLICY: &str = "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; \
    style-src 'unsafe-inline' https://fonts.googleapis.com; font-src data: https://fonts.gstatic.com; \
    img-src data: blob:; media-src data: blob:; base-uri 'none'; form-action 'none'";

const BACK: &str = if cfg!(dev) {
    r#"<meta http-equiv="refresh" content="0;url=http://localhost:1428/">"#
} else {
    r#"<meta http-equiv="refresh" content="0;url=tauri://localhost/">"#
};

#[derive(Serialize)]
pub struct Page {
    pub version: String,
    /// The address of the page. It works once.
    pub ticket: String,
}

/// Pages on their way to a frame. WebKit lets a link in a sandboxed frame take over the whole window when the user
/// opens it from the context menu, and there a page could call the commands of this app. The only address a page
/// knows is its own, and that one is used up.
#[derive(Default)]
pub struct Pages(Mutex<HashMap<String, String>>);

impl Pages {
    /// Gets a page ready, or `None` while it still has the version `known`.
    pub fn open(
        &self,
        roots: &Roots,
        path: &Path,
        known: Option<&str>,
    ) -> Result<Option<Page>, String> {
        if !is_html(path) {
            return Err("HTML 문서가 아닙니다.".into());
        }
        let document = documents::read(roots, path)?;
        if known == Some(document.version.as_str()) {
            return Ok(None);
        }
        let ticket = uuid::Uuid::new_v4().to_string();
        // shortcut: a page no frame asks for stays in memory until the app quits, keep its path instead if that adds up.
        self.0.lock().unwrap().insert(ticket.clone(), document.text);
        Ok(Some(Page {
            version: document.version,
            ticket,
        }))
    }

    /// Answers a used address with a way back to the app. In a frame, the content policy of the app stops that.
    pub fn respond(&self, address: &str) -> Response<Vec<u8>> {
        let ticket = address.trim_start_matches('/');
        let (policy, body) = match self.0.lock().unwrap().remove(ticket) {
            Some(text) => {
                let script = include_str!("html_frame.js");
                let body = format!("{text}\n<script>{script}</script>\n");
                (POLICY, body)
            }
            None => ("default-src 'none'", BACK.to_owned()),
        };
        Response::builder()
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .header(header::CONTENT_SECURITY_POLICY, policy)
            .header(header::REFERRER_POLICY, "no-referrer")
            .header(header::CACHE_CONTROL, "no-store")
            .body(body.into_bytes())
            .unwrap()
    }
}

#[tauri::command(async)]
pub fn open_page(
    roots: State<Roots>,
    pages: State<Pages>,
    path: PathBuf,
    known: Option<String>,
) -> Result<Option<Page>, String> {
    pages.open(&roots, &path, known.as_deref())
}

/// What a page could still reach the network with, because the content policy of WebKit has no rule for it. The app
/// itself needs none of it.
const LEAKS: [&str; 3] = [
    "PeerConnectionEnabled",
    "LinkPreconnect",
    "DNSPrefetchingEnabled",
];

pub fn close_leaks(window: &WebviewWindow) -> tauri::Result<()> {
    window.with_webview(|webview| unsafe {
        let view = &*webview.inner().cast::<AnyObject>();
        let configuration: Retained<AnyObject> = msg_send![view, configuration];
        let preferences: Retained<AnyObject> = msg_send![&configuration, preferences];
        let mut closed = 0;
        // shortcut: private settings of WebKit, replace them once its content policy covers these.
        if msg_send![class!(WKPreferences), respondsToSelector: sel!(_features)]
            && msg_send![&preferences, respondsToSelector: sel!(_setEnabled:forFeature:)]
        {
            let features: Retained<NSArray<AnyObject>> =
                msg_send![class!(WKPreferences), _features];
            for feature in features.iter() {
                let key: Retained<NSString> = msg_send![&feature, key];
                if LEAKS.contains(&key.to_string().as_str()) {
                    let () = msg_send![&preferences, _setEnabled: false, forFeature: &*feature];
                    closed += 1;
                }
            }
        }
        if closed != LEAKS.len() {
            eprintln!("HTML documents may still reach the network: this WebKit lacks a setting.");
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::documents::tests::library;

    #[test]
    fn a_page_is_served_walled_in() {
        let (_tmp, root, roots) = library();
        let path = root.join("그림 1.html");
        std::fs::write(&path, "<!doctype html><p>안녕</p>").unwrap();
        let pages = Pages::default();
        let page = pages.open(&roots, &path, None).unwrap().unwrap();
        let response = pages.respond(&format!("/{}", page.ticket));
        let policy = response.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        for rule in [
            "sandbox allow-scripts;",
            "default-src 'none';",
            "form-action 'none'",
        ] {
            assert!(policy.contains(rule), "{policy}");
        }
        for hole in [
            "allow-same-origin",
            "allow-top",
            "allow-popups",
            "connect-src",
            "frame-src",
            "127.0.0.1",
            "'self'",
        ] {
            assert!(!policy.contains(hole), "{policy}");
        }
        let body = std::str::from_utf8(response.body()).unwrap();
        assert!(body.starts_with("<!doctype html><p>안녕</p>") && body.contains("<script>"));
    }

    #[test]
    fn a_page_cannot_be_loaded_again_from_its_address() {
        let (_tmp, root, roots) = library();
        let path = root.join("a.html");
        std::fs::write(&path, "secret").unwrap();
        let pages = Pages::default();
        let first = pages.open(&roots, &path, None).unwrap().unwrap();
        pages.respond(&format!("/{}", first.ticket));
        for address in [
            format!("/{}", first.ticket),
            path.display().to_string(),
            "/".into(),
        ] {
            let response = pages.respond(&address);
            assert_eq!(response.body(), BACK.as_bytes());
        }
        // The app gets a new address, but only for a page that changed.
        assert!(pages
            .open(&roots, &path, Some(&first.version))
            .unwrap()
            .is_none());
        std::fs::write(&path, "other").unwrap();
        let next = pages
            .open(&roots, &path, Some(&first.version))
            .unwrap()
            .unwrap();
        assert_ne!(next.ticket, first.ticket);
    }

    #[test]
    fn only_html_of_the_registered_directories_is_opened() {
        let (tmp, root, roots) = library();
        let out = tmp.path().canonicalize().unwrap().join("out.html");
        std::fs::write(&out, "secret").unwrap();
        std::fs::write(root.join("a.md"), "secret").unwrap();
        std::os::unix::fs::symlink(&out, root.join("link.html")).unwrap();
        for path in [
            out,
            root.join("a.md"),
            root.join("link.html"),
            root.join("../out.html"),
            root.join("none.html"),
        ] {
            assert!(
                Pages::default().open(&roots, &path, None).is_err(),
                "{}",
                path.display()
            );
        }
    }
}
