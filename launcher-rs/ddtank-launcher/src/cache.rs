use ruffle_core::backend::navigator::{
    ErrorResponse, NavigationMethod, OwnedFuture, Request, SuccessResponse, get_encoding,
};
use ruffle_core::loader::Error;
use ruffle_core::swf::Encoding;
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use url::Url;

static NEXT_TMP_ID: AtomicU64 = AtomicU64::new(1);

/// Returns `true` for immutable static game art/audio/UI URLs under `/resource/` that are safe
/// to cache persistently on disk. Dynamic `/Request/*` endpoints and `/flash/*` game code SWFs
/// (`Loading.swf`, `1.png`, `2.png`, `config.xml`) are intentionally NEVER cached so server
/// patches take effect immediately.
pub fn is_cacheable_resource_url(url: &Url, method: NavigationMethod) -> bool {
    if method != NavigationMethod::Get {
        return false;
    }
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let path_lower = url.path().to_ascii_lowercase();
    path_lower.starts_with("/resource/") && !path_lower.ends_with("/crossdomain.xml")
}

/// Summary statistics for the on-disk asset cache.
#[derive(Debug, Clone, Copy, Default)]
pub struct CacheDiskStats {
    pub file_count: u64,
    pub total_bytes: u64,
}

impl CacheDiskStats {
    pub fn format_human(self) -> String {
        let mb = self.total_bytes as f64 / (1024.0 * 1024.0);
        format!("{} tệp ({mb:.1} MB)", self.file_count)
    }
}

/// Computes file count and byte size under `dir` recursively.
pub fn scan_cache_dir(dir: &Path) -> CacheDiskStats {
    let mut stats = CacheDiskStats::default();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&cur) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(md) = entry.metadata() {
                stats.file_count += 1;
                stats.total_bytes += md.len();
            }
        }
    }
    stats
}

/// Removes all cached asset files under `dir`.
pub fn clear_cache_dir(dir: &Path) -> std::io::Result<()> {
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    std::fs::create_dir_all(dir)?;
    Ok(())
}

/// Persistent on-disk HTTP cache for `/resource/*` assets with bounded request timeouts.
#[derive(Clone)]
pub struct AssetCache {
    root_dir: PathBuf,
    http: reqwest::Client,
    tokio_handle: tokio::runtime::Handle,
    hits: Arc<AtomicU64>,
    misses: Arc<AtomicU64>,
}

impl AssetCache {
    pub fn new(root_dir: PathBuf, tokio_handle: tokio::runtime::Handle) -> anyhow::Result<Self> {
        let _ = std::fs::create_dir_all(&root_dir);
        let http = reqwest::Client::builder()
            .cookie_store(true)
            .user_agent("DDTank-Launcher/0.1 (Ruffle)")
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(60))
            .build()?;

        Ok(Self {
            root_dir,
            http,
            tokio_handle,
            hits: Arc::new(AtomicU64::new(0)),
            misses: Arc::new(AtomicU64::new(0)),
        })
    }

    pub fn cache_path_for(&self, url: &Url) -> PathBuf {
        let host_key = url.host_str().unwrap_or("default").replace(':', "_");
        let port_part = url.port().map(|p| format!("_{p}")).unwrap_or_default();
        // Key by normalized lowercase path (Tank.Web serves /resource/ case-insensitively).
        let norm_path = url.path().to_ascii_lowercase();
        let digest = format!("{:x}", md5::compute(norm_path.as_bytes()));
        let shard = &digest[..2];
        self.root_dir
            .join(format!("{host_key}{port_part}"))
            .join(shard)
            .join(format!("{digest}.bin"))
    }

    #[allow(dead_code)]
    pub fn hit_miss_counts(&self) -> (u64, u64) {
        (
            self.hits.load(Ordering::Relaxed),
            self.misses.load(Ordering::Relaxed),
        )
    }

    /// Fetches a cacheable `/resource/*` URL: serves immediately from disk on hit,
    /// otherwise downloads with timeout and atomically populates the disk cache.
    pub fn fetch_cached(
        &self,
        url: Url,
        request: &Request,
    ) -> OwnedFuture<Box<dyn SuccessResponse>, ErrorResponse> {
        let path = self.cache_path_for(&url);
        let http = self.http.clone();
        let handle = self.tokio_handle.clone();
        let hits = self.hits.clone();
        let misses = self.misses.clone();
        let headers: Vec<(String, String)> = request
            .headers()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();

        Box::pin(async move {
            let url_str = url.to_string();

            // 1. Try disk cache on tokio worker pool.
            let read_path = path.clone();
            let cached = handle
                .spawn(async move { tokio::fs::read(&read_path).await.ok() })
                .await
                .ok()
                .flatten();

            if let Some(bytes) = cached
                && !bytes.is_empty()
            {
                hits.fetch_add(1, Ordering::Relaxed);
                let resp: Box<dyn SuccessResponse> = Box::new(MemoryResponse::new(
                    url_str,
                    bytes,
                    None,
                    200,
                    false,
                ));
                return Ok(resp);
            }

            // 2. Cache miss: fetch from server with bounded connect & read timeout.
            misses.fetch_add(1, Ordering::Relaxed);
            let fetch_url = url.clone();
            let fetched = handle
                .spawn(async move {
                    let mut req = http.get(fetch_url.clone());
                    for (k, v) in headers {
                        req = req.header(k, v);
                    }
                    let resp = req.send().await?;
                    let final_url = resp.url().to_string();
                    let redirected = final_url != fetch_url.as_str();
                    let status = resp.status().as_u16();
                    let text_encoding = resp
                        .headers()
                        .get(reqwest::header::CONTENT_TYPE)
                        .and_then(|v| v.to_str().ok())
                        .and_then(get_encoding);
                    let bytes = resp.bytes().await?.to_vec();
                    Ok::<_, reqwest::Error>((final_url, redirected, status, text_encoding, bytes))
                })
                .await
                .map_err(|e| ErrorResponse {
                    url: url_str.clone(),
                    error: Error::FetchError(format!("cache task join error: {e}")),
                })?
                .map_err(|e| ErrorResponse {
                    url: url_str.clone(),
                    error: if e.is_connect() {
                        Error::InvalidDomain(url_str.clone())
                    } else {
                        Error::FetchError(e.to_string())
                    },
                })?;

            let (final_url, redirected, status, text_encoding, bytes) = fetched;

            if !(200..300).contains(&status) {
                return Err(ErrorResponse {
                    url: final_url,
                    error: Error::HttpNotOk(
                        format!("HTTP status {status}"),
                        status,
                        redirected,
                        bytes.len() as u64,
                    ),
                });
            }

            // 3. Persist valid 200 OK non-empty asset atomically in background.
            if status == 200 && !bytes.is_empty() {
                let bytes_for_disk = bytes.clone();
                let write_path = path;
                handle.spawn(async move {
                    if let Err(err) = write_atomic(&write_path, &bytes_for_disk).await {
                        tracing::debug!("Failed to cache {}: {err}", write_path.display());
                    }
                });
            }

            let resp: Box<dyn SuccessResponse> = Box::new(MemoryResponse::new(
                final_url,
                bytes,
                text_encoding,
                status,
                redirected,
            ));
            Ok(resp)
        })
    }
}

async fn write_atomic(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let tmp_id = NEXT_TMP_ID.fetch_add(1, Ordering::Relaxed);
    let tmp_path = target.with_extension(format!("tmp.{}.{tmp_id}", std::process::id()));
    tokio::fs::write(&tmp_path, bytes).await?;
    if let Err(err) = tokio::fs::rename(&tmp_path, target).await {
        // On Windows, rename fails if target already exists from a concurrent fetch;
        // if target exists, discard our temp file cleanly.
        let _ = tokio::fs::remove_file(&tmp_path).await;
        if !target.exists() {
            return Err(err);
        }
    }
    Ok(())
}

/// In-memory `SuccessResponse` backing cached and downloaded `/resource/*` files.
struct MemoryResponse {
    url: String,
    bytes: Option<Vec<u8>>,
    expected_len: u64,
    text_encoding: Option<&'static Encoding>,
    status: u16,
    redirected: bool,
}

impl MemoryResponse {
    fn new(
        url: String,
        bytes: Vec<u8>,
        text_encoding: Option<&'static Encoding>,
        status: u16,
        redirected: bool,
    ) -> Self {
        let expected_len = bytes.len() as u64;
        Self {
            url,
            bytes: Some(bytes),
            expected_len,
            text_encoding,
            status,
            redirected,
        }
    }
}

impl SuccessResponse for MemoryResponse {
    fn url(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.url)
    }

    fn set_url(&mut self, url: String) {
        self.url = url;
    }

    fn body(mut self: Box<Self>) -> OwnedFuture<Vec<u8>, Error> {
        let data = self.bytes.take().unwrap_or_default();
        Box::pin(async move { Ok(data) })
    }

    fn text_encoding(&self) -> Option<&'static Encoding> {
        self.text_encoding
    }

    fn status(&self) -> u16 {
        self.status
    }

    fn redirected(&self) -> bool {
        self.redirected
    }

    fn next_chunk(&mut self) -> OwnedFuture<Option<Vec<u8>>, Error> {
        let chunk = self.bytes.take().filter(|b| !b.is_empty());
        Box::pin(async move { Ok(chunk) })
    }

    fn expected_length(&self) -> Result<Option<u64>, Error> {
        Ok(Some(self.expected_len))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn only_get_resource_urls_are_cacheable() {
        let res = Url::parse("http://127.0.0.1:16200/resource/image/map/1072/fore.png").unwrap();
        assert!(is_cacheable_resource_url(&res, NavigationMethod::Get));
        assert!(!is_cacheable_resource_url(&res, NavigationMethod::Post));

        let swf_code = Url::parse("http://127.0.0.1:16200/flash/2.png").unwrap();
        assert!(!is_cacheable_resource_url(&swf_code, NavigationMethod::Get));

        let cfg = Url::parse("http://127.0.0.1:16200/flash/config.xml").unwrap();
        assert!(!is_cacheable_resource_url(&cfg, NavigationMethod::Get));

        let api = Url::parse("http://127.0.0.1:16200/Request/ServerList.ashx").unwrap();
        assert!(!is_cacheable_resource_url(&api, NavigationMethod::Get));

        let policy = Url::parse("http://127.0.0.1:16200/resource/crossdomain.xml").unwrap();
        assert!(!is_cacheable_resource_url(&policy, NavigationMethod::Get));
    }

    #[tokio::test]
    async fn disk_cache_serves_second_request_without_server() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let temp_dir = std::env::temp_dir().join(format!(
            "ddtank-cache-test-{}-{}",
            std::process::id(),
            NEXT_TMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let cache = AssetCache::new(temp_dir.clone(), tokio::runtime::Handle::current()).unwrap();

        // Start a one-shot HTTP server serving a fake resource asset.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf).await;
            let body = b"fake-gunny-sprite-bytes";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
            sock.write_all(body).await.unwrap();
        });

        let url = Url::parse(&format!(
            "http://127.0.0.1:{port}/resource/image/weapon/gun.png"
        ))
        .unwrap();
        let req = Request::get(url.to_string());

        // 1st fetch: cache miss -> fetches from server.
        let resp1 = cache
            .fetch_cached(url.clone(), &req)
            .await
            .unwrap_or_else(|e| panic!("first fetch failed: {}", e.error));
        let body1 = resp1.body().await.unwrap();
        assert_eq!(body1, b"fake-gunny-sprite-bytes");
        server.await.unwrap(); // Server is now closed!

        // Wait briefly for the background atomic write to land.
        for _ in 0..20 {
            if cache.cache_path_for(&url).exists() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(cache.cache_path_for(&url).exists());

        // 2nd fetch: server is gone, so this MUST come from disk cache!
        let resp2 = cache
            .fetch_cached(url.clone(), &req)
            .await
            .unwrap_or_else(|e| panic!("cached fetch failed: {}", e.error));
        let body2 = resp2.body().await.unwrap();
        assert_eq!(body2, b"fake-gunny-sprite-bytes");
        assert_eq!(cache.hit_miss_counts(), (1, 1));

        let stats = scan_cache_dir(&temp_dir);
        assert_eq!(stats.file_count, 1);
        assert_eq!(stats.total_bytes, b"fake-gunny-sprite-bytes".len() as u64);

        clear_cache_dir(&temp_dir).unwrap();
        assert_eq!(scan_cache_dir(&temp_dir).file_count, 0);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
