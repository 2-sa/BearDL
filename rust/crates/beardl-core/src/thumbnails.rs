use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::watch;

pub const MAX_CACHE_ENTRIES: usize = 48;
pub const MAX_THUMBNAIL_BYTES: usize = 2 * 1024 * 1024;

const DEFAULT_THUMBNAIL_BYTES: &[u8] =
    include_bytes!("../../../../resources/default_thumbnail.jpg");

/// Returns the bundled default thumbnail image bytes.
pub fn default_thumbnail_bytes() -> &'static [u8] {
    DEFAULT_THUMBNAIL_BYTES
}

type InFlightTx = watch::Sender<Option<Option<Vec<u8>>>>;

struct CacheInner {
    map: HashMap<String, Vec<u8>>,
    lru_order: VecDeque<String>,
    in_flight: HashMap<String, InFlightTx>,
}

impl CacheInner {
    fn new() -> Self {
        Self {
            map: HashMap::with_capacity(MAX_CACHE_ENTRIES),
            lru_order: VecDeque::with_capacity(MAX_CACHE_ENTRIES),
            in_flight: HashMap::new(),
        }
    }

    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.lru_order.iter().position(|k| k == key) {
            self.lru_order.remove(pos);
        }
        self.lru_order.push_back(key.to_string());
    }

    fn get(&mut self, key: &str) -> Option<Vec<u8>> {
        let bytes = self.map.get(key)?.clone();
        self.touch(key);
        Some(bytes)
    }

    fn insert(&mut self, key: String, bytes: Vec<u8>) {
        if self.map.contains_key(&key) {
            self.map.insert(key.clone(), bytes);
            self.touch(&key);
            return;
        }

        while self.map.len() >= MAX_CACHE_ENTRIES {
            let Some(oldest) = self.lru_order.pop_front() else {
                break;
            };
            self.map.remove(&oldest);
        }

        self.lru_order.push_back(key.clone());
        self.map.insert(key, bytes);
    }
}

struct InFlightCleanup<'a> {
    inner: &'a Mutex<CacheInner>,
    key: String,
    active: bool,
}

impl<'a> InFlightCleanup<'a> {
    fn disarm(mut self) {
        self.active = false;
    }
}

impl Drop for InFlightCleanup<'_> {
    fn drop(&mut self) {
        if self.active
            && let Ok(mut guard) = self.inner.lock()
        {
            guard.in_flight.remove(&self.key);
        }
    }
}

/// Thread-safe, bounded LRU thumbnail cache with in-flight request deduplication.
pub struct ThumbnailCache {
    client: reqwest::Client,
    inner: Mutex<CacheInner>,
}

impl Default for ThumbnailCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ThumbnailCache {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .user_agent("BearDL-App")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            client,
            inner: Mutex::new(CacheInner::new()),
        }
    }

    pub fn len(&self) -> usize {
        self.inner.lock().map(|g| g.map.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get_cached(&self, url: &str) -> Option<Vec<u8>> {
        let key = url.trim();
        if key.is_empty() {
            return None;
        }
        self.inner.lock().ok()?.get(key)
    }

    pub fn insert_for_test(&self, url: &str, bytes: Vec<u8>) {
        let key = url.trim();
        if key.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.inner.lock() {
            guard.insert(key.to_string(), bytes);
        }
    }

    pub async fn get_bytes(&self, url: &str) -> Option<Vec<u8>> {
        let key = url.trim().to_string();
        if key.is_empty() {
            return None;
        }
        let Ok(parsed) = url::Url::parse(&key) else {
            return None;
        };
        if !matches!(parsed.scheme(), "http" | "https") {
            return None;
        }

        let (owner_tx, waiter_rx) = {
            let mut guard = self.inner.lock().ok()?;
            if let Some(bytes) = guard.get(&key) {
                return Some(bytes);
            }
            if let Some(existing_tx) = guard.in_flight.get(&key) {
                (None, Some(existing_tx.subscribe()))
            } else {
                let (tx, _rx) = watch::channel(None);
                guard.in_flight.insert(key.clone(), tx.clone());
                (Some(tx), None)
            }
        };

        if let Some(mut rx) = waiter_rx {
            return match rx.wait_for(|val| val.is_some()).await {
                Ok(val) => val.as_ref().and_then(|inner| inner.clone()),
                Err(_) => None,
            };
        }

        let tx = owner_tx?;
        let cleanup = InFlightCleanup {
            inner: &self.inner,
            key: key.clone(),
            active: true,
        };

        let fetched = match self.client.get(&key).send().await {
            Ok(mut resp) if resp.status().is_success() => {
                if resp
                    .content_length()
                    .is_some_and(|len| len > MAX_THUMBNAIL_BYTES as u64)
                {
                    None
                } else {
                    let initial_cap = resp
                        .content_length()
                        .and_then(|len| usize::try_from(len).ok())
                        .unwrap_or(0)
                        .min(MAX_THUMBNAIL_BYTES);
                    let mut buf = Vec::with_capacity(initial_cap);
                    let mut failed = false;

                    loop {
                        match resp.chunk().await {
                            Ok(Some(chunk)) => {
                                if buf.len().saturating_add(chunk.len()) > MAX_THUMBNAIL_BYTES {
                                    failed = true;
                                    break;
                                }
                                buf.extend_from_slice(&chunk);
                            }
                            Ok(None) => break,
                            Err(_) => {
                                failed = true;
                                break;
                            }
                        }
                    }

                    if failed || buf.is_empty() {
                        None
                    } else {
                        Some(buf)
                    }
                }
            }
            _ => None,
        };

        if let Ok(mut guard) = self.inner.lock() {
            guard.in_flight.remove(&key);
            if let Some(ref bytes) = fetched {
                guard.insert(key.clone(), bytes.clone());
            }
        }
        cleanup.disarm();
        let _ = tx.send(Some(fetched.clone()));

        fetched
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn thumbnail_cache_is_send_and_sync_and_default_bytes_non_empty() {
        assert_send_sync::<ThumbnailCache>();
        let defaults = default_thumbnail_bytes();
        assert!(!defaults.is_empty());
        // JPEG SOI marker
        assert_eq!(&defaults[..2], &[0xFF, 0xD8]);
    }

    #[test]
    fn lru_evicts_oldest_on_97th_insert_and_keeps_accessed_entries_hot() {
        let cache = ThumbnailCache::new();

        for i in 1..=MAX_CACHE_ENTRIES {
            cache.insert_for_test(&format!("https://example.com/thumb/{i}.jpg"), vec![i as u8]);
        }
        assert_eq!(cache.len(), MAX_CACHE_ENTRIES);

        // Touch entry #1 so entry #2 becomes the least-recently-used item.
        assert_eq!(
            cache.get_cached("https://example.com/thumb/1.jpg"),
            Some(vec![1])
        );

        let overflow = MAX_CACHE_ENTRIES + 1;
        cache.insert_for_test(
            &format!("https://example.com/thumb/{overflow}.jpg"),
            vec![overflow as u8],
        );
        assert_eq!(cache.len(), MAX_CACHE_ENTRIES);
        assert_eq!(
            cache.get_cached("https://example.com/thumb/1.jpg"),
            Some(vec![1])
        );
        assert_eq!(cache.get_cached("https://example.com/thumb/2.jpg"), None);
        assert_eq!(
            cache.get_cached(&format!("https://example.com/thumb/{overflow}.jpg")),
            Some(vec![overflow as u8])
        );

        // Also verify strict FIFO eviction when entry #1 is NOT accessed:
        let cache2 = ThumbnailCache::new();
        for i in 1..=MAX_CACHE_ENTRIES {
            cache2.insert_for_test(&format!("https://example.com/plain/{i}.jpg"), vec![i as u8]);
        }
        cache2.insert_for_test(
            &format!("https://example.com/plain/{overflow}.jpg"),
            vec![overflow as u8],
        );
        assert_eq!(cache2.get_cached("https://example.com/plain/1.jpg"), None);
        assert_eq!(
            cache2.get_cached("https://example.com/plain/2.jpg"),
            Some(vec![2])
        );
    }

    #[tokio::test]
    async fn handles_empty_invalid_and_deduplicates_concurrent_fetches() {
        let cache = Arc::new(ThumbnailCache::new());
        assert_eq!(cache.get_bytes("").await, None);
        assert_eq!(cache.get_bytes("not-a-url").await, None);
        assert_eq!(cache.get_bytes("ftp://example.com/a.jpg").await, None);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hit_count = Arc::new(AtomicUsize::new(0));
        let hit_count_server = Arc::clone(&hit_count);

        let server = tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let count = hit_count_server.fetch_add(1, Ordering::SeqCst) + 1;
                let mut req_buf = [0u8; 1024];
                let _ = socket.read(&mut req_buf).await;
                // Delay slightly so concurrent callers overlap in-flight.
                tokio::time::sleep(Duration::from_millis(80)).await;
                let body = format!("IMG-{count}").into_bytes();
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = socket.write_all(header.as_bytes()).await;
                let _ = socket.write_all(&body).await;
                let _ = socket.shutdown().await;
            }
        });

        let url = format!("http://{addr}/thumb.jpg");
        let (r1, r2, r3) = tokio::join!(
            cache.get_bytes(&url),
            cache.get_bytes(&url),
            cache.get_bytes(&url),
        );

        assert_eq!(r1.as_deref(), Some(b"IMG-1".as_slice()));
        assert_eq!(r2, r1);
        assert_eq!(r3, r1);
        assert_eq!(hit_count.load(Ordering::SeqCst), 1);

        // Subsequent fetch should serve from cache without hitting the server.
        let r4 = cache.get_bytes(&url).await;
        assert_eq!(r4, r1);
        assert_eq!(hit_count.load(Ordering::SeqCst), 1);

        server.abort();
    }

    #[tokio::test]
    async fn rejects_oversized_content_length_and_oversized_streamed_body() {
        let cache = ThumbnailCache::new();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut req_buf = [0u8; 2048];
                let n = socket.read(&mut req_buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&req_buf[..n]);

                if req.contains("GET /header-too-big.jpg") {
                    let too_big = MAX_THUMBNAIL_BYTES + 1;
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {too_big}\r\nConnection: close\r\n\r\n"
                    );
                    let _ = socket.write_all(header.as_bytes()).await;
                } else {
                    // Chunked response exceeding MAX_THUMBNAIL_BYTES without Content-Length
                    let _ = socket
                        .write_all(
                            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n",
                        )
                        .await;
                    let chunk = vec![b'X'; 1024 * 1024];
                    let chunk_hdr = format!("{:x}\r\n", chunk.len());
                    for _ in 0..9 {
                        if socket.write_all(chunk_hdr.as_bytes()).await.is_err() {
                            break;
                        }
                        if socket.write_all(&chunk).await.is_err() {
                            break;
                        }
                        if socket.write_all(b"\r\n").await.is_err() {
                            break;
                        }
                    }
                    let _ = socket.write_all(b"0\r\n\r\n").await;
                }
                let _ = socket.shutdown().await;
            }
        });

        let header_url = format!("http://{addr}/header-too-big.jpg");
        assert_eq!(cache.get_bytes(&header_url).await, None);
        assert_eq!(cache.get_cached(&header_url), None);

        let stream_url = format!("http://{addr}/stream-too-big.jpg");
        assert_eq!(cache.get_bytes(&stream_url).await, None);
        assert_eq!(cache.get_cached(&stream_url), None);
        assert_eq!(cache.len(), 0);

        server.abort();
    }
}
