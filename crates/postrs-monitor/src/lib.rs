use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use postrs_core::{ApiRequest, TemplateContext, WorkspaceSettings};
use postrs_http::{
    execute_request, HttpClient, HttpPipelineConfig, ResponseCache, TrafficMonitor,
};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorJob {
    pub id: Uuid,
    pub name: String,
    pub request: ApiRequest,
    pub interval_secs: u64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorEvent {
    pub job_id: Uuid,
    pub at: chrono::DateTime<Utc>,
    pub status: Option<u16>,
    pub duration_ms: u64,
    pub ok: bool,
    pub message: String,
}

pub struct MonitorScheduler {
    client: HttpClient,
    cache: ResponseCache,
    monitor: Arc<TrafficMonitor>,
    config: HttpPipelineConfig,
}

impl MonitorScheduler {
    pub fn new(client: HttpClient, config: HttpPipelineConfig) -> Self {
        let ttl = config.cache_ttl_secs;
        Self {
            client,
            cache: ResponseCache::new(ttl),
            monitor: Arc::new(TrafficMonitor::new()),
            config,
        }
    }

    pub fn spawn_job(
        self: Arc<Self>,
        job: MonitorJob,
        ctx: TemplateContext,
        settings: WorkspaceSettings,
        tx: tokio::sync::mpsc::Sender<MonitorEvent>,
        cancel: CancellationToken,
    ) {
        tokio::spawn(async move {
            let mut interval =
                tokio::time::interval(Duration::from_secs(job.interval_secs.max(5)));
            loop {
                tokio::select! {
                    _ = cancel.cancelled() => break,
                    _ = interval.tick() => {
                        if !job.enabled { continue; }
                        let result = execute_request(
                            &self.client,
                            &self.cache,
                            &self.monitor,
                            None,
                            &self.config,
                            &job.request,
                            &ctx,
                            &settings,
                        ).await;
                        let event = match result {
                            Ok(exec) => MonitorEvent {
                                job_id: job.id,
                                at: Utc::now(),
                                status: Some(exec.status),
                                duration_ms: exec.duration_ms,
                                ok: exec.status < 400,
                                message: format!("status {}", exec.status),
                            },
                            Err(e) => MonitorEvent {
                                job_id: job.id,
                                at: Utc::now(),
                                status: None,
                                duration_ms: 0,
                                ok: false,
                                message: e.to_string(),
                            },
                        };
                        let _ = tx.send(event).await;
                    }
                }
            }
        });
    }
}