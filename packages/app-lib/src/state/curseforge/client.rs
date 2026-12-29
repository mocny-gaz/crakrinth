use super::mapping::*;
use super::types::*;
use crate::util::fetch::{
    self, FetchSemaphore, INSECURE_REQWEST_CLIENT, REQWEST_CLIENT,
};
use bytes::Bytes;
use reqwest::redirect::Policy;
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use std::sync::LazyLock;
use std::time::Duration;
use tokio::sync::Semaphore;

pub const DEFAULT_API_URL: &str = "https://api.curseforge.com";

const MAX_RESULT_WINDOW: u32 = 10_000;
const MAX_PAGE_SIZE: u32 = 50;
const ATTEMPTS: usize = 3;

static REQUEST_PERMITS: LazyLock<Semaphore> =
    LazyLock::new(|| Semaphore::new(6));

static DOWNLOAD_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    fetch::reqwest_client_builder()
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() < 10
                && is_trusted_download_url(attempt.url().as_str())
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .expect("client configuration should be valid")
});

pub struct CurseforgeClient {
    base_url: String,
    api_key: String,
    http: reqwest::Client,
}

fn input_error(message: impl Into<String>) -> crate::Error {
    crate::ErrorKind::InputError(message.into()).into()
}

impl CurseforgeClient {
    pub fn new(api_key: String) -> Self {
        Self::with_base_url(DEFAULT_API_URL.to_string(), api_key)
    }

    pub fn with_base_url(base_url: String, api_key: String) -> Self {
        let http = if base_url.starts_with("https://") {
            REQWEST_CLIENT.clone()
        } else {
            INSECURE_REQWEST_CLIENT.clone()
        };
        Self {
            base_url,
            api_key,
            http,
        }
    }

    pub async fn download(
        &self,
        url: &str,
        sha1: Option<&str>,
        semaphore: &FetchSemaphore,
        pool: &sqlx::SqlitePool,
    ) -> crate::Result<Bytes> {
        fetch::fetch_advanced_with_client(
            Method::GET,
            url,
            sha1,
            None,
            Some(("x-api-key", &self.api_key)),
            None,
            None,
            None,
            semaphore,
            pool,
            &DOWNLOAD_CLIENT,
        )
        .await
        .map_err(|error| match error.raw.as_ref() {
            crate::ErrorKind::FetchError(cause) => match cause.status() {
                Some(
                    status @ (StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN),
                ) => status_error(status),
                _ => error,
            },
            _ => error,
        })
    }

    async fn send<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<serde_json::Value>,
    ) -> crate::Result<T> {
        let url = format!("{}{}", self.base_url.trim_end_matches('/'), path);
        let _permit = REQUEST_PERMITS.acquire().await?;

        for attempt in 0..ATTEMPTS {
            let last_attempt = attempt + 1 == ATTEMPTS;
            let mut request = self
                .http
                .request(method.clone(), &url)
                .header("x-api-key", &self.api_key)
                .header("Accept", "application/json");
            if !query.is_empty() {
                request = request.query(query);
            }
            if let Some(body) = &body {
                request = request.json(body);
            }

            let response = match request.send().await {
                Ok(response) => response,
                Err(error) if error.is_timeout() || error.is_connect() => {
                    if last_attempt {
                        return Err(input_error(
                            "Could not reach CurseForge. Check your \
                             connection and try again.",
                        ));
                    }
                    tokio::time::sleep(backoff(attempt)).await;
                    continue;
                }
                Err(error) => return Err(error.into()),
            };

            let status = response.status();
            if status.is_success() {
                let bytes = response.bytes().await?;
                return serde_json::from_slice(&bytes).map_err(|error| {
                    tracing::warn!("CurseForge sent unreadable data: {error}");
                    input_error(
                        "CurseForge sent a response the app could not read. \
                         Try again later.",
                    )
                });
            }

            if status.is_server_error() && !last_attempt {
                tokio::time::sleep(backoff(attempt)).await;
                continue;
            }
            if status == StatusCode::TOO_MANY_REQUESTS && !last_attempt {
                let wait = response
                    .headers()
                    .get("retry-after")
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse::<u64>().ok())
                    .unwrap_or(2)
                    .min(5);
                tokio::time::sleep(Duration::from_secs(wait)).await;
                continue;
            }

            return Err(status_error(status));
        }

        Err(input_error("CurseForge could not be reached."))
    }

    async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> crate::Result<T> {
        self.send(Method::GET, path, query, None).await
    }

    pub async fn search(
        &self,
        params: &SearchParams,
    ) -> crate::Result<SearchOut> {
        let page_size = params.page_size.clamp(1, MAX_PAGE_SIZE);
        if params.index.saturating_add(page_size) > MAX_RESULT_WINDOW {
            return Ok(SearchOut {
                hits: Vec::new(),
                total_hits: MAX_RESULT_WINDOW,
                index: params.index,
                page_size,
            });
        }

        let (sort_field, sort_order) = sort_params(&params.sort);
        let mut query: Vec<(&str, String)> = vec![
            ("gameId", GAME_ID_MINECRAFT.to_string()),
            ("classId", CLASS_ID_MODS.to_string()),
            ("sortField", sort_field.to_string()),
            ("sortOrder", sort_order.to_string()),
            ("index", params.index.to_string()),
            ("pageSize", page_size.to_string()),
        ];
        let search_text = params.query.trim();
        if !search_text.is_empty() {
            query.push(("searchFilter", search_text.to_string()));
        }
        if let Some(version) =
            params.game_version.as_deref().filter(|v| !v.is_empty())
        {
            query.push(("gameVersion", version.to_string()));
        }
        if let Some(category_id) = params.category_id {
            query.push(("categoryId", category_id.to_string()));
        }
        let loader = params
            .loader
            .as_deref()
            .and_then(loader_to_cf)
            .map(|id| id.to_string());

        let mut loader_filtered_locally = false;
        let response: Paginated<CfMod> = match &loader {
            Some(loader_id) => {
                let mut with_loader = query.clone();
                with_loader.push(("modLoaderType", loader_id.clone()));
                match self.get("/v1/mods/search", &with_loader).await {
                    Ok(response) => response,
                    Err(error) if is_bad_request(&error) => {
                        loader_filtered_locally = true;
                        self.get("/v1/mods/search", &query).await?
                    }
                    Err(error) => return Err(error),
                }
            }
            None => self.get("/v1/mods/search", &query).await?,
        };

        let pagination = response.pagination.unwrap_or_default();
        let mut hits =
            response.data.iter().map(to_project_out).collect::<Vec<_>>();
        if loader_filtered_locally
            && let Some(wanted) = params.loader.as_deref()
        {
            let wanted = wanted.to_ascii_lowercase();
            hits.retain(|hit| hit.loaders.iter().any(|l| *l == wanted));
        }

        Ok(SearchOut {
            hits,
            total_hits: pagination.total_count.min(MAX_RESULT_WINDOW),
            index: pagination.index,
            page_size: if pagination.page_size == 0 {
                page_size
            } else {
                pagination.page_size
            },
        })
    }

    pub async fn get_mod(&self, mod_id: u64) -> crate::Result<CfMod> {
        let response: Envelope<CfMod> =
            self.get(&format!("/v1/mods/{mod_id}"), &[]).await?;
        Ok(response.data)
    }

    pub async fn get_mods(&self, ids: &[u64]) -> crate::Result<Vec<CfMod>> {
        let mut mods = Vec::new();
        for chunk in ids.chunks(50) {
            let response: Envelope<Vec<CfMod>> = self
                .send(
                    Method::POST,
                    "/v1/mods",
                    &[],
                    Some(serde_json::json!({ "modIds": chunk })),
                )
                .await?;
            mods.extend(response.data);
        }
        Ok(mods)
    }

    pub async fn get_description(&self, mod_id: u64) -> crate::Result<String> {
        let response: Envelope<String> = self
            .get(&format!("/v1/mods/{mod_id}/description"), &[])
            .await?;
        Ok(response.data)
    }

    pub async fn get_files(
        &self,
        mod_id: u64,
        game_version: Option<&str>,
        loader: Option<&str>,
        index: u32,
        page_size: u32,
    ) -> crate::Result<(Vec<CfFile>, u32)> {
        let page_size = page_size.clamp(1, MAX_PAGE_SIZE);
        let mut query = vec![
            ("index", index.to_string()),
            ("pageSize", page_size.to_string()),
        ];
        if let Some(version) = game_version.filter(|v| !v.is_empty()) {
            query.push(("gameVersion", version.to_string()));
        }
        if let Some(loader_id) = loader.and_then(loader_to_cf) {
            query.push(("modLoaderType", loader_id.to_string()));
        }
        let response: Paginated<CfFile> = self
            .get(&format!("/v1/mods/{mod_id}/files"), &query)
            .await?;
        let total = response
            .pagination
            .map(|p| p.total_count)
            .unwrap_or(response.data.len() as u32);
        Ok((response.data, total))
    }

    pub async fn get_file(
        &self,
        mod_id: u64,
        file_id: u64,
    ) -> crate::Result<CfFile> {
        let response: Envelope<CfFile> = self
            .get(&format!("/v1/mods/{mod_id}/files/{file_id}"), &[])
            .await?;
        let mut file = response.data;
        if file.mod_id == 0 {
            file.mod_id = mod_id;
        }
        Ok(file)
    }

    pub async fn get_download_url(
        &self,
        mod_id: u64,
        file_id: u64,
    ) -> crate::Result<String> {
        let response: Envelope<String> = self
            .get(
                &format!("/v1/mods/{mod_id}/files/{file_id}/download-url"),
                &[],
            )
            .await?;
        Ok(response.data)
    }

    pub async fn get_categories(&self) -> crate::Result<Vec<CfCategory>> {
        let response: Envelope<Vec<CfCategory>> = self
            .get(
                "/v1/categories",
                &[
                    ("gameId", GAME_ID_MINECRAFT.to_string()),
                    ("classId", CLASS_ID_MODS.to_string()),
                ],
            )
            .await?;
        Ok(response.data)
    }
}

fn backoff(attempt: usize) -> Duration {
    Duration::from_millis(400 * (attempt as u64 + 1))
}

fn status_error(status: StatusCode) -> crate::Error {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => input_error(
            "CurseForge rejected the API key. Check the key in the \
             CurseForge settings.",
        ),
        StatusCode::NOT_FOUND => {
            input_error("CurseForge could not find that mod or file.")
        }
        StatusCode::TOO_MANY_REQUESTS => input_error(
            "CurseForge rate limit reached. Wait a minute and try again.",
        ),
        StatusCode::BAD_REQUEST => {
            input_error("CurseForge rejected the request (HTTP 400).")
        }
        status if status.is_server_error() => input_error(format!(
            "CurseForge is not responding right now (HTTP {}).",
            status.as_u16()
        )),
        status => input_error(format!(
            "CurseForge answered with an unexpected status (HTTP {}).",
            status.as_u16()
        )),
    }
}

fn is_bad_request(error: &crate::Error) -> bool {
    matches!(
        error.raw.as_ref(),
        crate::ErrorKind::InputError(message) if message.ends_with("(HTTP 400).")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    struct MockServer {
        url: String,
        requests: Arc<tokio::sync::Mutex<Vec<String>>>,
    }

    async fn serve(
        handler: impl Fn(&str, usize) -> (u16, String) + Send + Sync + 'static,
    ) -> MockServer {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(tokio::sync::Mutex::new(Vec::new()));
        let recorded = requests.clone();
        let counter = Arc::new(AtomicUsize::new(0));
        let handler = Arc::new(handler);
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let recorded = recorded.clone();
                let counter = counter.clone();
                let handler = handler.clone();
                tokio::spawn(async move {
                    let mut buffer = vec![0u8; 16 * 1024];
                    let mut read = 0;
                    loop {
                        let n =
                            socket.read(&mut buffer[read..]).await.unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        read += n;
                        let text = String::from_utf8_lossy(&buffer[..read]);
                        if let Some(end) = text.find("\r\n\r\n") {
                            let head = text[..end].to_string();
                            let length = head
                                .lines()
                                .find_map(|line| {
                                    line.to_ascii_lowercase()
                                        .strip_prefix("content-length:")
                                        .and_then(|v| {
                                            v.trim().parse::<usize>().ok()
                                        })
                                })
                                .unwrap_or(0);
                            if read >= end + 4 + length {
                                break;
                            }
                        }
                    }
                    let text =
                        String::from_utf8_lossy(&buffer[..read]).to_string();
                    let request_line =
                        text.lines().next().unwrap_or_default().to_string();
                    let number = counter.fetch_add(1, Ordering::SeqCst);
                    recorded.lock().await.push(text);
                    let (status, body) = handler(&request_line, number);
                    let response = format!(
                        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n\
                         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = socket.write_all(response.as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        MockServer { url, requests }
    }

    const SEARCH_BODY: &str = r#"{
        "data": [
            {"id": 1, "name": "A", "slug": "a", "downloadCount": 10,
             "latestFilesIndexes": [{"gameVersion":"1.20.1","fileId":9,"releaseType":1,"modLoader":4}]},
            {"id": 2, "name": "B", "slug": "b", "downloadCount": 5,
             "latestFilesIndexes": [{"gameVersion":"1.20.1","fileId":8,"releaseType":1,"modLoader":1}]}
        ],
        "pagination": {"index": 0, "pageSize": 20, "resultCount": 2, "totalCount": 345}
    }"#;

    #[tokio::test]
    async fn download_sends_key_and_explains_a_refusal() {
        let server = serve(|_, number| {
            (if number == 0 { 200 } else { 403 }, "PK".to_string())
        })
        .await;
        let client = CurseforgeClient::with_base_url(
            server.url.clone(),
            "secret-key".into(),
        );
        let url = format!("{}/files/1/2/a.jar", server.url);
        let pool = sqlx::SqlitePool::connect(":memory:").await.unwrap();
        let semaphore = FetchSemaphore(Semaphore::new(1));

        let bytes = client.download(&url, None, &semaphore, &pool).await;
        assert_eq!(&bytes.unwrap()[..], b"PK");
        let error = client
            .download(&url, None, &semaphore, &pool)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("rejected the API key"));

        let requests = server.requests.lock().await;
        assert!(requests.iter().all(|request| {
            request
                .to_ascii_lowercase()
                .contains("x-api-key: secret-key")
        }));
    }

    #[tokio::test]
    async fn search_sends_key_and_expected_query() {
        let server = serve(|_, _| (200, SEARCH_BODY.to_string())).await;
        let client = CurseforgeClient::with_base_url(
            server.url.clone(),
            "secret-key".into(),
        );
        let out = client
            .search(&SearchParams {
                query: "proton".into(),
                game_version: Some("1.20.1".into()),
                loader: Some("fabric".into()),
                category_id: Some(421),
                sort: "downloads".into(),
                index: 40,
                page_size: 20,
            })
            .await
            .unwrap();

        assert_eq!(out.hits.len(), 2);
        assert_eq!(out.total_hits, 345);
        assert_eq!(out.hits[0].project_id, "curseforge:1");

        let requests = server.requests.lock().await;
        let head = requests[0].to_ascii_lowercase();
        assert!(head.contains("x-api-key: secret-key"));
        let line = requests[0].lines().next().unwrap();
        for part in [
            "gameId=432",
            "classId=6",
            "searchFilter=proton",
            "gameVersion=1.20.1",
            "modLoaderType=4",
            "categoryId=421",
            "sortField=6",
            "sortOrder=desc",
            "index=40",
            "pageSize=20",
        ] {
            assert!(line.contains(part), "{part} missing from {line}");
        }
    }

    #[tokio::test]
    async fn loader_without_game_version_falls_back_to_local_filtering() {
        let server = serve(|line, _| {
            if line.contains("modLoaderType") {
                (400, "{}".to_string())
            } else {
                (200, SEARCH_BODY.to_string())
            }
        })
        .await;
        let client =
            CurseforgeClient::with_base_url(server.url.clone(), "k".into());
        let out = client
            .search(&SearchParams {
                loader: Some("fabric".into()),
                page_size: 20,
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(out.hits.len(), 1);
        assert_eq!(out.hits[0].mod_id, 1);
    }

    #[tokio::test]
    async fn search_past_the_result_window_returns_nothing_without_a_request() {
        let server = serve(|_, _| (500, String::new())).await;
        let client =
            CurseforgeClient::with_base_url(server.url.clone(), "k".into());
        let out = client
            .search(&SearchParams {
                index: 9_990,
                page_size: 50,
                ..Default::default()
            })
            .await
            .unwrap();
        assert!(out.hits.is_empty());
        assert!(server.requests.lock().await.is_empty());
    }

    #[tokio::test]
    async fn page_size_is_clamped() {
        let server = serve(|_, _| (200, SEARCH_BODY.to_string())).await;
        let client =
            CurseforgeClient::with_base_url(server.url.clone(), "k".into());
        client
            .search(&SearchParams {
                page_size: 500,
                ..Default::default()
            })
            .await
            .unwrap();
        let requests = server.requests.lock().await;
        assert!(requests[0].lines().next().unwrap().contains("pageSize=50"));
    }

    #[tokio::test]
    async fn rejected_key_is_reported_clearly() {
        let server = serve(|_, _| (403, "{}".to_string())).await;
        let client =
            CurseforgeClient::with_base_url(server.url.clone(), "bad".into());
        let error = client.get_mod(1).await.unwrap_err().to_string();
        assert!(error.contains("rejected the API key"), "{error}");
    }

    #[tokio::test]
    async fn missing_mod_is_reported_clearly() {
        let server = serve(|_, _| (404, "{}".to_string())).await;
        let client =
            CurseforgeClient::with_base_url(server.url.clone(), "k".into());
        let error = client.get_mod(1).await.unwrap_err().to_string();
        assert!(error.contains("could not find"), "{error}");
    }

    #[tokio::test]
    async fn server_errors_are_retried() {
        let server = serve(|_, n| {
            if n < 2 {
                (503, "{}".to_string())
            } else {
                (200, r#"{"data": {"id": 7, "name": "Seven"}}"#.to_string())
            }
        })
        .await;
        let client =
            CurseforgeClient::with_base_url(server.url.clone(), "k".into());
        let item = client.get_mod(7).await.unwrap();
        assert_eq!(item.name, "Seven");
        assert_eq!(server.requests.lock().await.len(), 3);
    }

    #[tokio::test]
    async fn rate_limit_waits_and_retries() {
        let server = serve(|_, n| {
            if n == 0 {
                (429, "{}".to_string())
            } else {
                (200, r#"{"data": {"id": 7}}"#.to_string())
            }
        })
        .await;
        let client =
            CurseforgeClient::with_base_url(server.url.clone(), "k".into());
        assert_eq!(client.get_mod(7).await.unwrap().id, 7);
    }

    #[tokio::test]
    async fn unreadable_body_is_not_a_crash() {
        let server = serve(|_, _| (200, "<html>nope</html>".to_string())).await;
        let client =
            CurseforgeClient::with_base_url(server.url.clone(), "k".into());
        let error = client.get_mod(1).await.unwrap_err().to_string();
        assert!(error.contains("could not read"), "{error}");
    }

    #[tokio::test]
    async fn batch_mod_lookup_posts_ids_in_chunks() {
        let server = serve(|_, _| {
            (200, r#"{"data": [{"id": 1}, {"id": 2}]}"#.to_string())
        })
        .await;
        let client =
            CurseforgeClient::with_base_url(server.url.clone(), "k".into());
        let ids = (1..=120).collect::<Vec<u64>>();
        let mods = client.get_mods(&ids).await.unwrap();
        assert_eq!(mods.len(), 6);
        let requests = server.requests.lock().await;
        assert_eq!(requests.len(), 3);
        assert!(requests[0].starts_with("POST /v1/mods "));
        assert!(requests[0].contains("\"modIds\""));
    }

    #[tokio::test]
    async fn file_listing_passes_filters_and_reads_totals() {
        let server = serve(|_, _| {
            (
                200,
                r#"{"data": [{"id": 5, "modId": 1, "fileName": "a.jar",
                    "gameVersions": ["1.20.1", "Fabric"]}],
                   "pagination": {"index": 0, "pageSize": 50, "resultCount": 1, "totalCount": 77}}"#
                    .to_string(),
            )
        })
        .await;
        let client =
            CurseforgeClient::with_base_url(server.url.clone(), "k".into());
        let (files, total) = client
            .get_files(1, Some("1.20.1"), Some("fabric"), 0, 50)
            .await
            .unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(total, 77);
        let requests = server.requests.lock().await;
        let line = requests[0].lines().next().unwrap();
        assert!(line.contains("gameVersion=1.20.1"));
        assert!(line.contains("modLoaderType=4"));
    }
}
