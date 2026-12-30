use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ApiFolder {
    pub id: Uuid,
    pub name: String,
    pub parent_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ApiItem {
    Folder { folder: ApiFolder },
    Request { request_id: Uuid },
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FolderNode {
    pub folder: ApiFolder,
    pub children: Vec<FolderNode>,
    pub request_ids: Vec<Uuid>,
}