use postrs_core::{ApiFolder, ApiRequest, BodyKind, HeaderEntry, HttpMethod, RequestBody, Workspace};
use serde_json::Value;
use uuid::Uuid;

use crate::FormatError;

pub fn import_postman_v2(text: &str, workspace: &mut Workspace) -> Result<usize, FormatError> {
    let v: Value = serde_json::from_str(text)?;
    let items = v
        .pointer("/item")
        .and_then(|i| i.as_array())
        .ok_or_else(|| FormatError::Message("Not a Postman collection".into()))?;
    let mut count = 0;
    walk_items(items, workspace, None, &mut count)?;
    Ok(count)
}

fn walk_items(
    items: &[Value],
    workspace: &mut Workspace,
    parent: Option<Uuid>,
    count: &mut usize,
) -> Result<(), FormatError> {
    for item in items {
        if let Some(folder_name) = item.get("name").and_then(|n| n.as_str()) {
            if item.get("item").is_some() {
                let folder = ApiFolder {
                    id: Uuid::new_v4(),
                    name: folder_name.to_string(),
                    parent_id: parent,
                };
                let folder_id = folder.id;
                workspace.folders.push(folder);
                if let Some(children) = item.get("item").and_then(|i| i.as_array()) {
                    walk_items(children, workspace, Some(folder_id), count)?;
                }
            } else if let Some(req) = item.get("request") {
                let mut api = ApiRequest::new(folder_name);
                api.folder_id = parent;
                if let Some(method) = req.get("method").and_then(|m| m.as_str()) {
                    api.method = HttpMethod::from_str(method);
                }
                if let Some(url) = req.get("url") {
                    if let Some(raw) = url.as_str() {
                        if let Ok(parsed) = url::Url::parse(raw) {
                            api.path = parsed.path().to_string();
                        }
                    } else if let Some(path) = url.get("path").and_then(|p| p.as_array()) {
                        api.path = format!(
                            "/{}",
                            path.iter()
                                .filter_map(|s| s.as_str())
                                .collect::<Vec<_>>()
                                .join("/")
                        );
                    }
                }
                if let Some(headers) = req.get("header").and_then(|h| h.as_array()) {
                    for h in headers {
                        if let (Some(k), Some(v)) = (
                            h.get("key").and_then(|k| k.as_str()),
                            h.get("value").and_then(|v| v.as_str()),
                        ) {
                            api.headers.push(HeaderEntry {
                                enabled: true,
                                key: k.into(),
                                value: v.into(),
                                description: String::new(),
                            });
                        }
                    }
                }
                if let Some(body) = req.get("body") {
                    if let Some(raw) = body.get("raw").and_then(|r| r.as_str()) {
                        api.body = RequestBody {
                            kind: BodyKind::Json,
                            content: raw.into(),
                        };
                    }
                }
                workspace.requests.push(api);
                *count += 1;
            }
        }
    }
    Ok(())
}