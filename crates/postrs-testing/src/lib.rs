use postrs_core::ApiRequest;
use serde_json::Value;
use similar::{ChangeTag, TextDiff};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TestError {
    #[error("{0}")]
    Message(String),
}

#[derive(Debug, Clone)]
pub struct ValidationResult {
    pub valid: bool,
    pub errors: Vec<String>,
}

pub fn validate_json(schema_text: &str, payload: &str) -> ValidationResult {
    if schema_text.trim().is_empty() {
        return ValidationResult {
            valid: true,
            errors: Vec::new(),
        };
    }
    let schema_val: Value = match serde_json::from_str(schema_text) {
        Ok(v) => v,
        Err(e) => {
            return ValidationResult {
                valid: false,
                errors: vec![e.to_string()],
            }
        }
    };
    let payload_val: Value = match serde_json::from_str(payload) {
        Ok(v) => v,
        Err(e) => {
            return ValidationResult {
                valid: false,
                errors: vec![e.to_string()],
            }
        }
    };
    match jsonschema::validator_for(&schema_val) {
        Ok(validator) => {
            let errors: Vec<String> = validator
                .iter_errors(&payload_val)
                .map(|e| e.to_string())
                .collect();
            ValidationResult {
                valid: errors.is_empty(),
                errors,
            }
        }
        Err(e) => ValidationResult {
            valid: false,
            errors: vec![e.to_string()],
        },
    }
}

pub fn diff_text(left: &str, right: &str) -> String {
    let diff = TextDiff::from_lines(left, right);
    let mut out = String::new();
    for change in diff.iter_all_changes() {
        let sign = match change.tag() {
            ChangeTag::Delete => "- ",
            ChangeTag::Insert => "+ ",
            ChangeTag::Equal => "  ",
        };
        out.push_str(sign);
        out.push_str(change.value());
        if !change.value().ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

pub fn snapshot_request(request: &ApiRequest) -> String {
    serde_json::to_string_pretty(request).unwrap_or_default()
}