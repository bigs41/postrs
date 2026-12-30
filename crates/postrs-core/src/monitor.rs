use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::ApiRequest;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorJobConfig {
    pub id: Uuid,
    pub name: String,
    pub request_id: Uuid,
    pub interval_secs: u64,
    pub enabled: bool,
}

impl MonitorJobConfig {
    pub fn from_request(request: &ApiRequest, interval_secs: u64) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: format!("Monitor {}", request.name),
            request_id: request.id,
            interval_secs,
            enabled: true,
        }
    }
}