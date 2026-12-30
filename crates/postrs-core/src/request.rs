use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::AuthConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HttpMethod {
    GET,
    POST,
    PUT,
    PATCH,
    #[default]
    DELETE,
    HEAD,
    OPTIONS,
}

impl HttpMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GET => "GET",
            Self::POST => "POST",
            Self::PUT => "PUT",
            Self::PATCH => "PATCH",
            Self::DELETE => "DELETE",
            Self::HEAD => "HEAD",
            Self::OPTIONS => "OPTIONS",
        }
    }

    pub const ALL: [HttpMethod; 7] = [
        Self::GET,
        Self::POST,
        Self::PUT,
        Self::PATCH,
        Self::DELETE,
        Self::HEAD,
        Self::OPTIONS,
    ];

    pub fn from_str(s: &str) -> Self {
        match s.to_uppercase().as_str() {
            "GET" => Self::GET,
            "POST" => Self::POST,
            "PUT" => Self::PUT,
            "PATCH" => Self::PATCH,
            "HEAD" => Self::HEAD,
            "OPTIONS" => Self::OPTIONS,
            _ => Self::DELETE,
        }
    }
}

impl std::fmt::Display for HttpMethod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HeaderEntry {
    pub enabled: bool,
    pub key: String,
    pub value: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ParamEntry {
    pub enabled: bool,
    pub key: String,
    pub value: String,
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BodyKind {
    #[default]
    None,
    Json,
    Text,
    FormUrlEncoded,
    Multipart,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RequestBody {
    pub kind: BodyKind,
    pub content: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RequestTab {
    Params,
    #[default]
    Headers,
    Body,
    Auth,
    PreRequest,
    PostResponse,
    Docs,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiRequest {
    pub id: Uuid,
    pub name: String,
    pub folder_id: Option<Uuid>,
    pub method: HttpMethod,
    pub path: String,
    pub base_url_key: String,
    pub params: Vec<ParamEntry>,
    pub headers: Vec<HeaderEntry>,
    pub body: RequestBody,
    pub auth: AuthConfig,
    pub pre_request_script: String,
    pub post_response_script: String,
    pub description: String,
    pub request_schema: String,
    pub response_schema: String,
}

impl ApiRequest {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            folder_id: None,
            method: HttpMethod::GET,
            path: "/".into(),
            base_url_key: "BASE_URL".into(),
            params: Vec::new(),
            headers: Vec::new(),
            body: RequestBody::default(),
            auth: AuthConfig::default(),
            pre_request_script: String::new(),
            post_response_script: String::new(),
            description: String::new(),
            request_schema: String::new(),
            response_schema: String::new(),
        }
    }
}