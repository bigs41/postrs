use std::time::Instant;

use postrs_core::{
    substitute, ApiRequest, BodyKind, HeaderEntry, HttpMethod, TemplateContext,
};
use postrs_script::{run_pre_request, run_tests, ScriptEffects};
use reqwest::Method;

use crate::cache::ResponseCache;
use crate::client::HttpClient;
use crate::config::HttpPipelineConfig;
use crate::error::HttpError;
use crate::queue::RequestQueue;
use crate::traffic::{TrafficLogEntry, TrafficMonitor};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExecutedRequest {
    pub url: String,
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body_text: String,
    pub duration_ms: u64,
    pub size_bytes: usize,
    pub from_cache: bool,
    pub test_results: Vec<(String, bool)>,
    pub script_logs: Vec<String>,
}

pub async fn execute_request(
    client: &HttpClient,
    cache: &ResponseCache,
    monitor: &TrafficMonitor,
    queue: Option<&RequestQueue>,
    config: &HttpPipelineConfig,
    request: &ApiRequest,
    env_ctx: &TemplateContext,
    _settings: &postrs_core::WorkspaceSettings,
) -> Result<ExecutedRequest, HttpError> {
    let mut header_entries: Vec<HeaderEntry> = request
        .headers
        .iter()
        .filter(|h| h.enabled && !h.key.is_empty())
        .map(|h| HeaderEntry {
            key: substitute(&h.key, env_ctx),
            value: substitute(&h.value, env_ctx),
            enabled: true,
            description: String::new(),
        })
        .collect();
    let mut auth = request.auth.clone();
    for field in [
        &mut auth.bearer_token,
        &mut auth.basic_username,
        &mut auth.basic_password,
        &mut auth.api_key_value,
        &mut auth.cookie_name,
        &mut auth.cookie_value,
    ] {
        *field = substitute(field, env_ctx);
    }
    auth.apply_to_headers(&mut header_entries);
    if auth.auth_type == postrs_core::AuthType::Cookie && !auth.cookie_name.is_empty() {
        header_entries.push(HeaderEntry {
            enabled: true,
            key: "Cookie".into(),
            value: format!("{}={}", auth.cookie_name, auth.cookie_value),
            description: String::new(),
        });
    }
    let mut headers: Vec<(String, String)> = header_entries
        .into_iter()
        .map(|h| (h.key, h.value))
        .collect();

    let mut ctx = env_ctx.clone();
    let pre = run_pre_request(&request.pre_request_script, &ctx, Some(&request.body.content))?;
    apply_effects(&mut ctx, &mut headers, &pre);
    let body_override = pre.body_set;
    let script_logs = pre.logs;

    let base = ctx
        .vars
        .get(&request.base_url_key)
        .or_else(|| ctx.vars.get("BASE_URL"))
        .cloned()
        .unwrap_or_else(|| "http://localhost".into());
    let path = substitute(&request.path, &ctx);
    let mut url = if path.starts_with("http://") || path.starts_with("https://") {
        path
    } else if path.starts_with('/') {
        format!("{}{}", base.trim_end_matches('/'), path)
    } else {
        format!("{}/{}", base.trim_end_matches('/'), path)
    };

    let mut query: Vec<_> = request
        .params
        .iter()
        .filter(|p| p.enabled && !p.key.is_empty())
        .map(|p| {
            (
                substitute(&p.key, &ctx),
                substitute(&p.value, &ctx),
            )
        })
        .collect();
    if auth.auth_type == postrs_core::AuthType::ApiKey
        && !auth.api_key_in_header
        && !auth.api_key_name.is_empty()
    {
        query.push((auth.api_key_name.clone(), auth.api_key_value.clone()));
    }
    if !query.is_empty() {
        let qs = query
            .iter()
            .map(|(k, v)| format!("{}={}", urlencoding_encode(k), urlencoding_encode(v)))
            .collect::<Vec<_>>()
            .join("&");
        let frag = url
            .find('#')
            .map(|i| url.split_off(i))
            .unwrap_or_default();
        let sep = if url.contains('?') { '&' } else { '?' };
        url = format!("{url}{sep}{qs}{frag}");
    }

    let method_str = request.method.as_str();
    if config.cache_enabled
        && !config.skip_cache
        && request.method == HttpMethod::GET
    {
        let key = ResponseCache::key(method_str, &url);
        if let Some(cached) = cache.get(key).await {
            return Ok(ExecutedRequest {
                url,
                status: cached.status,
                headers: cached.headers,
                body_text: String::from_utf8_lossy(&cached.body).into_owned(),
                duration_ms: 0,
                size_bytes: cached.body.len(),
                from_cache: true,
                test_results: Vec::new(),
                script_logs,
            });
        }
    }

    let _permit = if let Some(q) = queue {
        Some(q.acquire().await)
    } else {
        None
    };

    let started = Instant::now();
    let method = Method::from_bytes(method_str.as_bytes())
        .map_err(|e| HttpError::Message(e.to_string()))?;

    let mut rb = client.inner.request(method, &url);
    for (k, v) in &headers {
        rb = rb.header(k, v);
    }

    let has_content_type = headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("content-type"));
    let body = body_override.unwrap_or_else(|| substitute(&request.body.content, &ctx));
    rb = match request.body.kind {
        BodyKind::None => rb,
        BodyKind::Json if !has_content_type => {
            rb.header("Content-Type", "application/json").body(body)
        }
        BodyKind::Json | BodyKind::Text => rb.body(body),
        BodyKind::FormUrlEncoded => rb.body(body).header("Content-Type", "application/x-www-form-urlencoded"),
        BodyKind::Multipart => rb.body(body),
    };

    let result = rb.send().await;
    let duration_ms = started.elapsed().as_millis() as u64;

    match result {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let resp_headers: Vec<_> = resp
                .headers()
                .iter()
                .filter_map(|(k, v)| {
                    Some((k.to_string(), v.to_str().ok()?.to_string()))
                })
                .collect();
            let bytes = resp.bytes().await?;
            let body_text = String::from_utf8_lossy(&bytes).into_owned();

            monitor.record(TrafficLogEntry {
                method: method_str.into(),
                url: url.clone(),
                status: Some(status),
                duration_ms,
                bytes: bytes.len(),
                error: None,
                at: chrono::Utc::now(),
            });

            if config.cache_enabled && request.method == HttpMethod::GET {
                let key = ResponseCache::key(method_str, &url);
                cache
                    .insert(
                        key,
                        crate::cache::CachedResponse {
                            status,
                            headers: resp_headers.clone(),
                            body: bytes.to_vec(),
                        },
                    )
                    .await;
            }

            let tests = run_tests(
                &request.post_response_script,
                &ctx,
                status,
                &body_text,
                &resp_headers,
            )
            .unwrap_or_else(|e| postrs_script::TestRunResult {
                results: vec![(format!("Script error: {e}"), false)],
                logs: Vec::new(),
            });
            let test_results = tests.results;
            let mut logs = script_logs;
            logs.extend(tests.logs);

            Ok(ExecutedRequest {
                url,
                status,
                headers: resp_headers,
                body_text,
                duration_ms,
                size_bytes: bytes.len(),
                from_cache: false,
                test_results,
                script_logs: logs,
            })
        }
        Err(e) => {
            monitor.record(TrafficLogEntry {
                method: method_str.into(),
                url: url.clone(),
                status: None,
                duration_ms,
                bytes: 0,
                error: Some(e.to_string()),
                at: chrono::Utc::now(),
            });
            Err(HttpError::Reqwest(e))
        }
    }
}

fn urlencoding_encode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn apply_effects(ctx: &mut TemplateContext, headers: &mut Vec<(String, String)>, effects: &ScriptEffects) {
    for (k, v) in &effects.env_sets {
        ctx.insert(k.clone(), v.clone());
    }
    for (k, v) in &effects.header_sets {
        if let Some(h) = headers.iter_mut().find(|(key, _)| key == k) {
            h.1 = v.clone();
        } else {
            headers.push((k.clone(), v.clone()));
        }
    }
}
