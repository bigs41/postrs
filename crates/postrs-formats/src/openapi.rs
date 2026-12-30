use postrs_core::{ApiRequest, HttpMethod, Workspace};
use serde_json::Value;
use uuid::Uuid;

use crate::FormatError;

pub fn import_openapi_json(text: &str, workspace: &mut Workspace) -> Result<usize, FormatError> {
    let v: Value = serde_json::from_str(text)?;
    import_openapi_value(&v, workspace)
}

pub fn import_openapi_yaml(text: &str, workspace: &mut Workspace) -> Result<usize, FormatError> {
    let v: Value = serde_yaml::from_str(text)?;
    import_openapi_value(&v, workspace)
}

fn import_openapi_value(v: &Value, workspace: &mut Workspace) -> Result<usize, FormatError> {
    let paths = v
        .get("paths")
        .and_then(|p| p.as_object())
        .ok_or_else(|| FormatError::Message("OpenAPI paths missing".into()))?;
    let mut count = 0;
    for (path, ops) in paths {
        let Some(ops) = ops.as_object() else {
            continue;
        };
        for (method, detail) in ops {
            let m = match method.to_uppercase().as_str() {
                "GET" => HttpMethod::GET,
                "POST" => HttpMethod::POST,
                "PUT" => HttpMethod::PUT,
                "PATCH" => HttpMethod::PATCH,
                "DELETE" => HttpMethod::DELETE,
                _ => continue,
            };
            let name = detail
                .get("summary")
                .or_else(|| detail.get("operationId"))
                .and_then(|s| s.as_str())
                .unwrap_or(path);
            let mut req = ApiRequest::new(name);
            req.method = m;
            req.path = path.clone();
            req.description = detail
                .get("description")
                .and_then(|d| d.as_str())
                .unwrap_or("")
                .to_string();
            workspace.requests.push(req);
            count += 1;
        }
    }
    let _ = Uuid::new_v4();
    Ok(count)
}