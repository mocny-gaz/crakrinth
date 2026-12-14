//! Temporary network log for testing, off unless CRAKRINTH_NET_LOG is set.
//! It writes one JSON line per request to `network.jsonl` in the launcher
//! logs folder. It keeps the host, the path with ids and names masked, the
//! names of query keys (never their values), status, sizes, time and
//! retries. It never keeps headers, bodies, tokens, user names or file paths.
//! Remove this file, its `mod` line and the calls to `net_log::` when the
//! testing is done.

use serde_json::json;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static SINK: OnceLock<Mutex<std::fs::File>> = OnceLock::new();

const MASK_AFTER: &[&str] = &[
    "project",
    "projects",
    "version",
    "versions",
    "version_file",
    "user",
    "users",
    "profile",
    "profiles",
    "player",
    "players",
    "organization",
    "organizations",
    "team",
    "teams",
    "collection",
    "collections",
];

pub fn init(logs_dir: Option<PathBuf>) {
    if std::env::var_os("CRAKRINTH_NET_LOG").is_none() {
        return;
    }
    let Some(dir) = logs_dir else { return };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("network.jsonl"))
    {
        let _ = SINK.set(Mutex::new(file));
    }
}

pub fn enabled() -> bool {
    SINK.get().is_some()
}

fn write(mut value: serde_json::Value) {
    if let Some(sink) = SINK.get()
        && let Ok(mut file) = sink.lock()
    {
        value["t"] = json!(chrono::Utc::now().to_rfc3339());
        let _ = writeln!(file, "{value}");
    }
}

fn looks_like_version(segment: &str) -> bool {
    segment.split('.').count() > 1
        && segment.split('.').all(|part| {
            !part.is_empty() && part.chars().all(|c| c.is_ascii_digit())
        })
}

fn mask_segment(
    segment: &str,
    previous: Option<&str>,
    before_previous: Option<&str>,
) -> String {
    let lower = segment.to_ascii_lowercase();
    if lower == "minecraft" || MASK_AFTER.contains(&lower.as_str()) {
        return segment.to_string();
    }
    if previous.is_some_and(|p| MASK_AFTER.contains(&p))
        || (previous == Some("minecraft")
            && before_previous == Some("profiles"))
    {
        return ":id".to_string();
    }
    if looks_like_version(segment) {
        return segment.to_string();
    }
    if let Some((stem, extension)) = segment.rsplit_once('.')
        && !extension.is_empty()
        && extension.len() <= 5
        && extension.chars().all(|c| c.is_ascii_alphanumeric())
    {
        let plain = stem.len() <= 24
            && stem
                .chars()
                .all(|c| c.is_ascii_alphabetic() || c == '_' || c == '-')
            && !stem.contains("--");
        return if plain {
            segment.to_string()
        } else {
            format!(":file.{extension}")
        };
    }
    let has_digit = segment.chars().any(|c| c.is_ascii_digit());
    let all_digits =
        !segment.is_empty() && segment.chars().all(|c| c.is_ascii_digit());
    let id_chars = segment
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    let inner_upper = segment.chars().skip(1).any(|c| c.is_ascii_uppercase());
    if all_digits
        || (segment.len() >= 6 && id_chars && (has_digit || inner_upper))
    {
        return ":id".to_string();
    }
    segment.to_string()
}

/// Returns the host, the masked path and the names of the query keys.
pub fn mask_url(raw: &str) -> Option<(String, String, Vec<String>)> {
    let url = url::Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.to_string();
    if host == "localhost" || host.ends_with(".localhost") {
        return None;
    }
    let mut previous: Option<String> = None;
    let mut before_previous: Option<String> = None;
    let mut parts = Vec::new();
    for segment in url.path_segments()?.filter(|s| !s.is_empty()) {
        let masked = mask_segment(
            segment,
            previous.as_deref(),
            before_previous.as_deref(),
        );
        before_previous = previous.take();
        previous = Some(segment.to_ascii_lowercase());
        parts.push(masked);
    }
    let keys = url.query_pairs().map(|(k, _)| k.into_owned()).collect();
    Some((host, format!("/{}", parts.join("/")), keys))
}

struct Inner {
    started: Instant,
    method: String,
    url: String,
    attempt: u32,
    status: Option<u16>,
    wire: Option<u64>,
    body: Option<u64>,
    error: Option<&'static str>,
    etag: bool,
    cache_control: Option<String>,
    content_encoding: Option<String>,
}

/// One request attempt. It writes its line when it is dropped, so every exit
/// of the fetch loop is recorded, including the retries.
pub struct Tracked(Option<Inner>);

pub fn start(method: &str, url: &str, attempt: u32) -> Tracked {
    if !enabled() {
        return Tracked(None);
    }
    Tracked(Some(Inner {
        started: Instant::now(),
        method: method.to_string(),
        url: url.to_string(),
        attempt,
        status: None,
        wire: None,
        body: None,
        error: None,
        etag: false,
        cache_control: None,
        content_encoding: None,
    }))
}

impl Tracked {
    pub fn response(
        &mut self,
        status: u16,
        wire: Option<u64>,
        headers: &reqwest::header::HeaderMap,
    ) {
        if let Some(inner) = &mut self.0 {
            let text = |name: reqwest::header::HeaderName| {
                headers
                    .get(name)
                    .and_then(|value| value.to_str().ok())
                    .map(str::to_string)
            };
            inner.status = Some(status);
            inner.wire = wire;
            inner.etag = headers.contains_key(reqwest::header::ETAG)
                || headers.contains_key(reqwest::header::LAST_MODIFIED);
            inner.cache_control = text(reqwest::header::CACHE_CONTROL);
            inner.content_encoding = text(reqwest::header::CONTENT_ENCODING);
        }
    }

    pub fn body(&mut self, length: u64) {
        if let Some(inner) = &mut self.0 {
            inner.body = Some(length);
        }
    }

    pub fn failed(&mut self, error: &reqwest::Error) {
        if let Some(inner) = &mut self.0 {
            inner.error = Some(if error.is_timeout() {
                "timeout"
            } else if error.is_connect() {
                "connect"
            } else if error.is_request() {
                "request"
            } else {
                "other"
            });
        }
    }
}

impl Drop for Tracked {
    fn drop(&mut self) {
        let Some(inner) = self.0.take() else { return };
        let Some((host, path, query_keys)) = mask_url(&inner.url) else {
            return;
        };
        write(json!({
            "kind": "request",
            "method": inner.method,
            "host": host,
            "path": path,
            "query_keys": query_keys,
            "attempt": inner.attempt,
            "status": inner.status,
            "wire_bytes": inner.wire,
            "body_bytes": inner.body,
            "ms": inner.started.elapsed().as_millis() as u64,
            "error": inner.error,
            "etag_or_last_modified": inner.etag,
            "cache_control": inner.cache_control,
            "content_encoding": inner.content_encoding,
        }));
    }
}

/// One cache lookup: how many keys were asked for, how many had to go to the
/// network and how many were served expired.
pub fn cache(
    kind: &str,
    requested: usize,
    fetched: usize,
    stale: usize,
    ms: u64,
) {
    if enabled() {
        write(json!({
            "kind": "cache",
            "type": kind,
            "requested": requested,
            "fetched": fetched,
            "stale": stale,
            "ms": ms,
        }));
    }
}

/// A file that another launcher already had, so nothing was downloaded.
pub fn reused(url: &str, bytes: u64) {
    if !enabled() {
        return;
    }
    let Some((host, path, _)) = mask_url(url) else {
        return;
    };
    write(json!({
        "kind": "reuse",
        "host": host,
        "path": path,
        "body_bytes": bytes,
    }));
}

/// A request made by the web view itself, such as an image.
pub fn webview(url: &str, initiator: &str, wire: u64, decoded: u64, ms: u64) {
    if !enabled() {
        return;
    }
    let Some((host, path, query_keys)) = mask_url(url) else {
        return;
    };
    write(json!({
        "kind": "webview",
        "initiator": initiator,
        "host": host,
        "path": path,
        "query_keys": query_keys,
        "wire_bytes": wire,
        "body_bytes": decoded,
        "ms": ms,
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn masked(url: &str) -> String {
        let (host, path, keys) = mask_url(url).unwrap();
        format!("{host}{path}?{}", keys.join(","))
    }

    #[test]
    fn ids_names_and_files_are_masked() {
        assert_eq!(
            masked(
                "https://api.modrinth.com/v2/project/sodium/version?loaders=%5B%22fabric%22%5D&game_versions=x"
            ),
            "api.modrinth.com/v2/project/:id/version?loaders,game_versions"
        );
        assert_eq!(
            masked("https://api.modrinth.com/v2/version/AANobbMI"),
            "api.modrinth.com/v2/version/:id?"
        );
        assert_eq!(
            masked("https://api.mojang.com/users/profiles/minecraft/lewch"),
            "api.mojang.com/users/profiles/minecraft/:id?"
        );
        assert_eq!(
            masked(
                "https://cdn.modrinth.com/data/AANobbMI/versions/IJqtn2Xk/sodium-fabric-0.6.13+mc1.21.4.jar"
            ),
            "cdn.modrinth.com/data/:id/versions/:id/:file.jar?"
        );
        assert_eq!(
            masked(
                "https://launcher-meta.modrinth.com/minecraft/v0/manifest.json"
            ),
            "launcher-meta.modrinth.com/minecraft/v0/manifest.json?"
        );
        assert_eq!(
            masked(
                "https://resources.download.minecraft.net/ab/ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12"
            ),
            "resources.download.minecraft.net/ab/:id?"
        );
    }

    #[test]
    fn local_and_non_web_urls_are_skipped() {
        assert!(mask_url("http://ipc.localhost/plugin").is_none());
        assert!(mask_url("asset://localhost/C:/Users/x/a.png").is_none());
        assert!(mask_url("not a url").is_none());
    }

    #[test]
    fn game_versions_stay_readable() {
        assert_eq!(
            masked("https://x.test/minecraft/1.21.10/client"),
            "x.test/minecraft/1.21.10/client?"
        );
    }
}
