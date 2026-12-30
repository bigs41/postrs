use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct TrafficLogEntry {
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub duration_ms: u64,
    pub bytes: usize,
    pub error: Option<String>,
    pub at: chrono::DateTime<chrono::Utc>,
}

#[derive(Default)]
pub struct TrafficMonitor {
    total_requests: AtomicU64,
    total_errors: AtomicU64,
    total_bytes: AtomicU64,
    log: Arc<Mutex<Vec<TrafficLogEntry>>>,
}

impl TrafficMonitor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&self, entry: TrafficLogEntry) {
        self.total_requests.fetch_add(1, Ordering::Relaxed);
        self.total_bytes
            .fetch_add(entry.bytes as u64, Ordering::Relaxed);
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

    pub fn total_bytes(&self) -> u64 {
        self.total_bytes.load(Ordering::Relaxed)
    }

    /// Average, min, and max latency (ms) over the retained request log.
    pub fn latency_summary(&self) -> (f64, u64, u64) {
        let Ok(log) = self.log.lock() else {
            return (0.0, 0, 0);
        };
        if log.is_empty() {
            return (0.0, 0, 0);
        }
        let mut min = u64::MAX;
        let mut max = 0_u64;
        let mut sum = 0_u64;
        for e in log.iter() {
            sum += e.duration_ms;
            min = min.min(e.duration_ms);
            max = max.max(e.duration_ms);
        }
        (sum as f64 / log.len() as f64, min, max)
    }

    pub fn recent(&self, n: usize) -> Vec<TrafficLogEntry> {
        let log = self.log.lock().ok();
        let Some(log) = log else {
            return Vec::new();
        };
        let start = log.len().saturating_sub(n);
        log[start..].to_vec()
    }

    /// Per-second throughput and p95 latency for live charts.
    pub fn timeline_buckets(
        &self,
        origin: chrono::DateTime<chrono::Utc>,
    ) -> Vec<(u64, f64, f64)> {
        let Ok(log) = self.log.lock() else {
            return Vec::new();
        };
        let mut buckets: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for e in log.iter() {
            let sec = (e.at - origin).num_seconds().max(0) as u64;
            buckets.entry(sec).or_default().push(e.duration_ms);
        }
        buckets
            .into_iter()
            .map(|(second, mut ms)| {
                ms.sort_unstable();
                let idx = ((ms.len() as f64 * 0.95).floor() as usize).min(ms.len().saturating_sub(1));
                let p95 = ms.get(idx).copied().unwrap_or(0) as f64;
                (second, ms.len() as f64, p95)
            })
            .collect()
    }
}