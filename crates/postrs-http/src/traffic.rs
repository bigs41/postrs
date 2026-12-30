use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct TrafficLogEntry {
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub duration_ms: u64,
    pub error: Option<String>,
    pub at: chrono::DateTime<chrono::Utc>,
}

#[derive(Default)]
pub struct TrafficMonitor {
    total_requests: AtomicU64,
    total_errors: AtomicU64,
    log: Arc<Mutex<Vec<TrafficLogEntry>>>,
}

impl TrafficMonitor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&self, entry: TrafficLogEntry) {
        self.total_requests.fetch_add(1, Ordering::Relaxed);
        if entry.error.is_some() || entry.status.unwrap_or(0) >= 400 {
            self.total_errors.fetch_add(1, Ordering::Relaxed);
        }
        if let Ok(mut log) = self.log.lock() {
            log.push(entry);
            if log.len() > 1000 {
                let drain = log.len() - 1000;
                log.drain(0..drain);
            }
        }
    }

    pub fn totals(&self) -> (u64, u64) {
        (
            self.total_requests.load(Ordering::Relaxed),
            self.total_errors.load(Ordering::Relaxed),
        )
    }

    pub fn recent(&self, n: usize) -> Vec<TrafficLogEntry> {
        let log = self.log.lock().ok();
        let Some(log) = log else {
            return Vec::new();
        };
        let start = log.len().saturating_sub(n);
        log[start..].to_vec()
    }
}