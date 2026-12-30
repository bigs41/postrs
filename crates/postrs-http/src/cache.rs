use std::hash::{Hash, Hasher};
use std::time::Duration;

use moka::future::Cache;

#[derive(Clone)]
pub struct ResponseCache {
    inner: Cache<u64, CachedResponse>,
}

#[derive(Clone, Debug)]
pub struct CachedResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Default for ResponseCache {
    fn default() -> Self {
        Self::new(60)
    }
}

impl ResponseCache {
    pub fn new(ttl_secs: u64) -> Self {
        let inner = Cache::builder()
            .time_to_live(Duration::from_secs(ttl_secs))
            .max_capacity(512)
            .build();
        Self { inner }
    }

    pub fn key(method: &str, url: &str) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        method.hash(&mut h);
        url.hash(&mut h);
        h.finish()
    }

    pub async fn get(&self, key: u64) -> Option<CachedResponse> {
        self.inner.get(&key).await
    }

    pub async fn insert(&self, key: u64, value: CachedResponse) {
        self.inner.insert(key, value).await;
    }
}