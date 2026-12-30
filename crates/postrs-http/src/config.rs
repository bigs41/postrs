#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HttpPipelineConfig {
    pub timeout_ms: u64,
    pub follow_redirects: bool,
    pub verify_ssl: bool,
    pub proxy_url: Option<String>,
    pub cache_enabled: bool,
    pub cache_ttl_secs: u64,
    pub max_concurrent: usize,
    pub max_rps: Option<u32>,
    pub skip_cache: bool,
    #[serde(default = "enabled")]
    pub cookie_jar: bool,
}

fn enabled() -> bool {
    true
}

impl Default for HttpPipelineConfig {
    fn default() -> Self {
        Self {
            timeout_ms: 5_000,
            follow_redirects: true,
            verify_ssl: true,
            proxy_url: None,
            cache_enabled: false,
            cache_ttl_secs: 60,
            max_concurrent: 8,
            max_rps: None,
            skip_cache: false,
            cookie_jar: true,
        }
    }
}