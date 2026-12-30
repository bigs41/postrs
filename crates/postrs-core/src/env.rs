use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Variable {
    pub key: String,
    pub value: String,
    pub secret: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Environment {
    pub id: Uuid,
    pub name: String,
    pub variables: Vec<Variable>,
}

impl Environment {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            variables: Vec::new(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.variables
            .iter()
            .find(|v| v.key == key)
            .map(|v| v.value.as_str())
    }
}

/// A named base URL shared by the workspace, with one URL per environment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Server {
    /// Stable key referenced by `ApiRequest::base_url_key`.
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub urls: std::collections::BTreeMap<Uuid, String>,
}

impl Server {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            key: format!("SERVER_{}", Uuid::new_v4().simple()),
            name: name.into(),
            urls: Default::default(),
        }
    }

    pub fn url(&self, env: Uuid) -> &str {
        self.urls.get(&env).map(String::as_str).unwrap_or("")
    }

    pub fn set_url(&mut self, env: Uuid, url: impl Into<String>) {
        self.urls.insert(env, url.into());
    }
}
