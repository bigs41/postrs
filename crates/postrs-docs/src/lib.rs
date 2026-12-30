use postrs_core::ApiRequest;
use pulldown_cmark::{html, Options, Parser};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DataDictionary {
    pub fields: HashMap<String, FieldDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldDef {
    pub name: String,
    pub data_type: String,
    pub description: String,
    pub required: bool,
}

pub fn render_markdown_doc(request: &ApiRequest) -> String {
    format!(
        "# {}\n\n{}\n\n## Request\n\n- Method: `{}`\n- Path: `{}`\n\n## Request schema\n\n```json\n{}\n```\n\n## Response schema\n\n```json\n{}\n```\n",
        request.name,
        request.description,
        request.method.as_str(),
        request.path,
        request.request_schema,
        request.response_schema,
    )
}

pub fn markdown_to_html(md: &str) -> String {
    let mut html_out = String::new();
    let opts = Options::empty();
    html::push_html(&mut html_out, Parser::new_ext(md, opts));
    html_out
}

pub fn share_docs_markdown(requests: &[ApiRequest]) -> String {
    requests
        .iter()
        .map(render_markdown_doc)
        .collect::<Vec<_>>()
        .join("\n---\n\n")
}