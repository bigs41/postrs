use reqwest::Client;
use std::time::Duration;

use crate::config::HttpPipelineConfig;

#[derive(Clone)]
pub struct HttpClient {
    pub inner: Client,
}

impl HttpClient {
    pub fn build(config: &HttpPipelineConfig) -> Result<Self, reqwest::Error> {
        let mut builder = Client::builder()
            .timeout(Duration::from_millis(config.timeout_ms))
            .redirect(if config.follow_redirects {
                reqwest::redirect::Policy::limited(5)
            } else {
                reqwest::redirect::Policy::none()
            })
            .danger_accept_invalid_certs(!config.verify_ssl)
            .cookie_store(config.cookie_jar);

        if let Some(proxy) = &config.proxy_url {
            if !proxy.is_empty() {
                builder = builder.proxy(reqwest::Proxy::all(proxy)?);
            }
        }

        Ok(Self {
            inner: builder.build()?,
        })
    }
}