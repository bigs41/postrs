use std::collections::HashMap;

use hdrhistogram::Histogram;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LoadReport {
    pub case_name: String,
    pub total_requests: u64,
    pub total_errors: u64,
    pub timeouts: u64,
    pub throughput_rps: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub status_counts: HashMap<u16, u64>,
    pub passed_sla: bool,
    pub step_stats: HashMap<String, StepStats>,
    pub max_ms: f64,
    pub duration_secs: f64,
    pub sla_p95_ms: u64,
    pub timeline: Vec<TimelinePoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TimelinePoint {
    pub second: u64,
    pub rps: f64,
    pub p95_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StepStats {
    pub requests: u64,
    pub errors: u64,
    pub avg_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub p95_ms: f64,
}

impl LoadReport {
    pub fn from_histogram(
        case_name: &str,
        hist: &Histogram<u64>,
        total_requests: u64,
        total_errors: u64,
        duration_secs: f64,
        sla_p95_ms: u64,
        max_error_rate: f64,
        status_counts: HashMap<u16, u64>,
    ) -> Self {
        let throughput = if duration_secs > 0.0 {
            total_requests as f64 / duration_secs
        } else {
            0.0
        };
        let p50 = hist.value_at_quantile(0.50) as f64;
        let p95 = hist.value_at_quantile(0.95) as f64;
        let p99 = hist.value_at_quantile(0.99) as f64;
        let err_rate = if total_requests == 0 {
            0.0
        } else {
            total_errors as f64 / total_requests as f64
        };
        let passed_sla =
            total_requests > 0 && p95 <= sla_p95_ms as f64 && err_rate <= max_error_rate;
        Self {
            case_name: case_name.to_string(),
            total_requests,
            total_errors,
            timeouts: 0,
            throughput_rps: throughput,
            p50_ms: p50,
            p95_ms: p95,
            p99_ms: p99,
            status_counts,
            passed_sla,
            step_stats: HashMap::new(),
            max_ms: hist.max() as f64,
            duration_secs,
            sla_p95_ms,
            timeline: Vec::new(),
        }
    }
}
