//! The frontend, embedded in the binary.

use std::sync::LazyLock;

use axum::http::{HeaderMap, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use include_dir::{Dir, File, include_dir};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::partial::Partial;

static WEB: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/web");
const PAGE: &str = "index.html";
const WORKER: &str = "sw.js";
/// Of the help; there does not have to be one. Its picture is beside it, and
/// what it says in words.
const VIDEO: &str = "video/help.mp4";
/// How the video and what is beside it began until 0.14. A phone that still has
/// the pages from then asks for them so.
const OLD_VIDEO: &str = "video/napoveda.";

static HELP_VIDEO: LazyLock<Option<Partial>> = LazyLock::new(|| {
    let file = WEB.get_file(VIDEO)?;
    Some(Partial::new(file.contents(), "video/mp4"))
});

/// What a page needs to know about the video of the help.
#[derive(Serialize)]
pub struct HelpVideo {
    bytes: usize,
    photos: PhotoCredit,
}

/// What the licence of the photos of meals in the video wants to be shown.
#[derive(Serialize)]
struct PhotoCredit {
    name: &'static str,
    url: &'static str,
    licence: &'static str,
    licence_url: &'static str,
}

/// The video of the help, when there is one.
pub fn help_video() -> Option<HelpVideo> {
    HELP_VIDEO.as_ref().map(|video| HelpVideo {
        bytes: video.bytes(),
        photos: PhotoCredit {
            name: "Nutrition5k, Google Research",
            url: "https://github.com/google-research-datasets/Nutrition5k",
            licence: "CC BY 4.0",
            licence_url: "https://creativecommons.org/licenses/by/4.0/",
        },
    })
}

/// The service worker keeps the other files in the phone. It has to change
/// with any of them, so their list and their hash are written into it. The
/// video is not among them: only who wants to see it downloads it.
static FILLED_WORKER: LazyLock<String> = LazyLock::new(|| {
    let mut files = files(&WEB);
    files.sort_by_key(|file| file.path());
    let mut hash = Sha256::new();
    let mut paths = Vec::new();
    for file in files {
        if is_video(file) {
            continue;
        }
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

fn is_video(file: &File) -> bool {
    file.path().extension().is_some_and(|name| name == "mp4")
}

pub async fn serve(method: Method, uri: Uri, headers: HeaderMap) -> Response {
    let path = uri.path().trim_start_matches('/');
    let renamed = path
        .strip_prefix(OLD_VIDEO)
        .map(|kind| format!("video/help.{kind}"));
    match (renamed.as_deref().unwrap_or(path), HELP_VIDEO.as_ref()) {
        ("", _) => page(),
        (VIDEO, Some(video)) => video.answer(&method, &headers),
        (path, _) => file(path),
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
        Some("jpg") => "image/jpeg",
        Some("vtt") => "text/vtt; charset=utf-8",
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
            let is_kept = path != WORKER && path != PAGE && !is_video(file);
            assert_eq!(listed, is_kept, "{path}");
        }
    }

    #[test]
    fn the_video_has_its_picture_and_there_is_no_other() {
        let mut videos = files(&WEB);
        videos.retain(|file| is_video(file));
        assert!(
            videos
                .iter()
                .all(|file| file.path().to_str() == Some(VIDEO))
        );
        let picture = VIDEO.replace(".mp4", ".jpg");
        let has_picture = WEB.get_file(&picture).is_some();
        assert_eq!(!videos.is_empty(), has_picture, "{picture}");
    }

    #[test]
    fn captions_are_only_beside_the_video() {
        let captions = VIDEO.replace(".mp4", ".vtt");
        for file in files(&WEB) {
            let path = file.path().to_str().expect("a path");
            let is_captions = path.ends_with(".vtt");
            assert!(!is_captions || path == captions, "{path}");
            assert!(!is_captions || HELP_VIDEO.is_some(), "{path} has no video");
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
