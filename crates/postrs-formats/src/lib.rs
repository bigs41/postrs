mod curl;
mod openapi;
mod postman;
mod versioning;

pub use curl::{curl_url, is_curl, parse_curl};
pub use openapi::{import_openapi_json, import_openapi_yaml};
pub use postman::import_postman_v2;
pub use versioning::{diff_snapshots, line_diff, snapshot_request, DiffLine, DiffRow, LineDiff, LineKind};

use postrs_core::Workspace;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FormatError {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Yaml(#[from] serde_yaml::Error),
    #[error("{0}")]
    Message(String),
}

pub fn export_workspace_json(workspace: &Workspace) -> Result<String, FormatError> {
    Ok(serde_json::to_string_pretty(workspace)?)
}

pub fn import_workspace_json(text: &str) -> Result<Workspace, FormatError> {
    let mut ws: Workspace = serde_json::from_str(text)?;
    ws.migrate_servers();
    Ok(ws)
}