use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{ApiRequest, Environment};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceSettings {
    pub name: String,
    pub active_environment_id: Option<Uuid>,
    pub request_timeout_ms: u64,
    pub follow_redirects: bool,
    pub max_redirects: u32,
    pub cookie_jar_enabled: bool,
    pub verify_ssl: bool,
    pub proxy_url: String,
    pub default_cache_enabled: bool,
    pub max_concurrent_requests: usize,
    pub max_requests_per_second: Option<u32>,
}

impl Default for WorkspaceSettings {
    fn default() -> Self {
        Self {
            name: "default-workspace".into(),
            active_environment_id: None,
            request_timeout_ms: 5_000,
            follow_redirects: true,
            max_redirects: 5,
            cookie_jar_enabled: true,
            verify_ssl: true,
            proxy_url: String::new(),
            default_cache_enabled: false,
            max_concurrent_requests: 8,
            max_requests_per_second: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: Uuid,
    pub settings: WorkspaceSettings,
    pub environments: Vec<Environment>,
    #[serde(default)]
    pub servers: Vec<crate::Server>,
    #[serde(default)]
    pub default_server: String,
    pub folders: Vec<crate::ApiFolder>,
    pub requests: Vec<ApiRequest>,
    pub scratch_pad: String,
    #[serde(default)]
    pub monitor_jobs: Vec<crate::MonitorJobConfig>,
    #[serde(default)]
    pub load_cases_json: String,
    #[serde(default)]
    pub schema_version: u32,
}

impl Workspace {
    pub fn new(name: impl Into<String>) -> Self {
        let mut settings = WorkspaceSettings::default();
        settings.name = name.into();
        let env = Environment::new("Local");
        let mut server = crate::Server::new("Default Services");
        server.set_url(env.id, "http://localhost:8080");
        Self {
            id: Uuid::new_v4(),
            settings,
            environments: vec![env],
            default_server: server.key.clone(),
            servers: vec![server],
            folders: Vec::new(),
            requests: Vec::new(),
            scratch_pad: String::new(),
            monitor_jobs: Vec::new(),
            load_cases_json: String::new(),
            schema_version: 2,
        }
    }

    pub fn active_environment(&self) -> Option<&Environment> {
        self.settings
            .active_environment_id
            .and_then(|id| self.environments.iter().find(|e| e.id == id))
            .or_else(|| self.environments.first())
    }

    pub fn default_server(&self) -> Option<&crate::Server> {
        self.servers
            .iter()
            .find(|s| s.key == self.default_server)
            .or_else(|| self.servers.first())
    }

    /// Moves legacy `BASE_URL*` environment variables into the server list.
    pub fn migrate_servers(&mut self) {
        let mut found: Vec<(String, Vec<(Uuid, String)>)> = Vec::new();
        for env in &mut self.environments {
            let id = env.id;
            env.variables.retain(|v| {
                if !v.key.starts_with("BASE_URL") {
                    return true;
                }
                match found.iter_mut().find(|(k, _)| *k == v.key) {
                    Some((_, urls)) => urls.push((id, v.value.clone())),
                    None => found.push((v.key.clone(), vec![(id, v.value.clone())])),
                }
                false
            });
        }
        found.sort_by_key(|(k, _)| k != "BASE_URL");
        for (key, urls) in found {
            let suffix = key.trim_start_matches("BASE_URL").trim_start_matches('_');
            let mut server = if suffix.is_empty() {
                crate::Server::new("Default Services")
            } else {
                let mut s = crate::Server::new(suffix.to_lowercase());
                s.key = key.clone();
                s
            };
            server.urls.extend(urls);
            if self.default_server.is_empty() {
                self.default_server = server.key.clone();
            }
            self.servers.push(server);
        }
    }

    /// Variables and server base URLs for the given environment.
    pub fn context_for(&self, env: &Environment) -> crate::TemplateContext {
        let mut ctx = crate::TemplateContext::default();
        for v in &env.variables {
            ctx.insert(v.key.clone(), v.value.clone());
        }
        let resolve = |s: &crate::Server| {
            let url = s.url(env.id).trim();
            (!url.is_empty()).then(|| crate::substitute(url, &ctx))
        };
        let resolved: Vec<(String, String)> = self
            .servers
            .iter()
            .filter_map(|s| resolve(s).map(|u| (s.key.clone(), u)))
            .collect();
        let default = self
            .default_server()
            .and_then(resolve)
            .or_else(|| resolved.first().map(|(_, u)| u.clone()));
        for (k, u) in resolved {
            ctx.insert(k, u);
        }
        if let Some(u) = default {
            ctx.insert("BASE_URL", u);
        }
        ctx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_base_urls() {
        let mut ws = Workspace::new("t");
        ws.servers.clear();
        ws.default_server.clear();
        let var = |k: &str, v: &str| crate::Variable {
            key: k.into(),
            value: v.into(),
            secret: false,
        };
        ws.environments[0].variables = vec![
            var("BASE_URL_HOOKS", "https://hooks"),
            var("TOKEN", "x"),
            var("BASE_URL", "https://api"),
        ];
        ws.migrate_servers();
        let env = &ws.environments[0];
        assert_eq!(env.variables.len(), 1);
        assert_eq!(ws.default_server().unwrap().name, "Default Services");
        let ctx = ws.context_for(env);
        assert_eq!(ctx.vars["BASE_URL"], "https://api");
        assert_eq!(ctx.vars["BASE_URL_HOOKS"], "https://hooks");
    }
}