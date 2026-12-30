use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AuthType {
    #[default]
    Inherit,
    None,
    Bearer,
    Basic,
    ApiKey,
    Cookie,
    OAuth2,
    Jwt,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AuthConfig {
    pub auth_type: AuthType,
    pub bearer_token: String,
    pub basic_username: String,
    pub basic_password: String,
    pub api_key_name: String,
    pub api_key_value: String,
    #[serde(default)]
    pub api_key_in_header: bool,
    pub cookie_name: String,
    pub cookie_value: String,
}

impl AuthConfig {
    pub fn apply_to_headers(&self, headers: &mut Vec<crate::HeaderEntry>) {
        match self.auth_type {
            AuthType::Bearer if !self.bearer_token.is_empty() => {
                headers.push(crate::HeaderEntry {
                    enabled: true,
                    key: "Authorization".into(),
                    value: format!("Bearer {}", self.bearer_token),
                    description: String::new(),
                });
            }
            AuthType::Basic if !self.basic_username.is_empty() => {
                use base64::Engine;
                let pair = format!("{}:{}", self.basic_username, self.basic_password);
                let enc = base64::engine::general_purpose::STANDARD.encode(pair.as_bytes());
                headers.push(crate::HeaderEntry {
                    enabled: true,
                    key: "Authorization".into(),
                    value: format!("Basic {enc}"),
                    description: String::new(),
                });
            }
            AuthType::ApiKey if self.api_key_in_header && !self.api_key_name.is_empty() => {
                headers.push(crate::HeaderEntry {
                    enabled: true,
                    key: self.api_key_name.clone(),
                    value: self.api_key_value.clone(),
                    description: String::new(),
                });
            }
            _ => {}
        }
    }
}