//! The frontend, embedded in the binary.

use std::sync::LazyLock;

use axum::http::{StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use include_dir::{Dir, File, include_dir};
use sha2::{Digest, Sha256};

static WEB: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/web");
const PAGE: &str = "index.html";
const WORKER: &str = "sw.js";

/// The service worker keeps the other files in the phone. It has to change
/// with any of them, so their list and their hash are written into it.
static FILLED_WORKER: LazyLock<String> = LazyLock::new(|| {
    let mut files = files(&WEB);
    files.sort_by_key(|file| file.path());
    let mut hash = Sha256::new();
    let mut paths = Vec::new();
    for file in files {
        hash.update(file.contents());
        match file.path().to_str() {
            Some(WORKER) | None => {}
            Some(PAGE) => paths.push("/".to_owned()),
            Some(path) => paths.push(format!("/{path}")),
        }
    }
    let version = hex::encode(&hash.finalize()[..8]);
    let paths = serde_json::Value::from(paths).to_string();
    WEB.get_file(WORKER)
        .and_then(File::contents_utf8)
        .unwrap_or_default()
        .replace("{{version}}", &version)
        .replace("['{{files}}']", &paths)
});

fn files<'a>(dir: &'a Dir<'a>) -> Vec<&'a File<'a>> {
    let inner = dir.dirs().flat_map(files);
    dir.files().chain(inner).collect()
}

pub async fn serve(uri: Uri) -> Response {
    match uri.path().trim_start_matches('/') {
        "" => page(),
        path => file(path),
    }
}

/// The page of the app, which looks for itself where it is.
pub fn page() -> Response {
    file(PAGE)
}

fn file(path: &str) -> Response {
    let Some(file) = WEB.get_file(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let content_type = match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("webmanifest") => "application/manifest+json",
        _ => "application/octet-stream",
    };
    let content = if path == WORKER {
        FILLED_WORKER.as_bytes()
    } else {
        file.contents()
    };
    ([(header::CONTENT_TYPE, content_type)], content).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worker_knows_every_file_and_the_version() {
        let worker = FILLED_WORKER.as_str();
        assert!(!worker.contains("{{"), "{worker}");
        assert!(worker.contains(r#""/","#));
        for file in files(&WEB) {
            let path = file.path().to_str().expect("a path");
            let listed = worker.contains(&format!("\"/{path}\""));
            assert_eq!(listed, path != WORKER && path != PAGE, "{path}");
        }
    }

    #[test]
    fn nothing_is_inline_or_from_elsewhere() {
        // The content security policy would block it only in the browser.
        for file in files(&WEB) {
            let Some(text) = file.contents_utf8() else {
                continue;
            };
            let path = file.path().display();
            let text = text.replace("http://www.w3.org/", "");
            for wrong in ["http://", "https://", "innerHTML", " style=\"", "<style"] {
                assert!(!text.contains(wrong), "{path} contains {wrong}");
            }
        }
    }
}
