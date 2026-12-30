use postrs_core::{ApiRequest, BodyKind, HeaderEntry, HttpMethod, RequestBody};
use regex::Regex;

use crate::FormatError;

pub fn parse_curl(input: &str) -> Result<ApiRequest, FormatError> {
    let collapsed = input.replace("\\\n", " ").replace('\n', " ");
    let mut req = ApiRequest::new("Imported cURL");

    let url_re = Regex::new(r#"https?://[^\s'"]+"#).unwrap();
    if let Some(m) = url_re.find(&collapsed) {
        let url = m.as_str();
        if let Ok(parsed) = url::Url::parse(url) {
            req.path = parsed
                .path()
                .to_string()
                .if_empty_then("/".into());
            if let Some(q) = parsed.query() {
                for (k, v) in url::form_urlencoded::parse(q.as_bytes()) {
                    req.params.push(postrs_core::ParamEntry {
                        enabled: true,
                        key: k.into_owned(),
                        value: v.into_owned(),
                        description: String::new(),
                    });
                }
            }
        }
    }

    let method_re = Regex::new(r#"-X\s+(\w+)"#).unwrap();
    if let Some(c) = method_re.captures(&collapsed) {
        req.method = HttpMethod::from_str(&c[1]);
    } else if collapsed.contains("--data") || collapsed.contains("-d ") {
        req.method = HttpMethod::POST;
    }

  let header_re = Regex::new(r#"-H\s+['"]([^:'"]+):\s*([^'"]+)['"]"#).unwrap();
    for c in header_re.captures_iter(&collapsed) {
        req.headers.push(HeaderEntry {
            enabled: true,
            key: c[1].trim().to_string(),
            value: c[2].trim().to_string(),
            description: String::new(),
        });
    }

    let data_re = Regex::new(r#"(?:--data-raw|--data|-d)\s+['"]([^'"]*)['"]"#).unwrap();
    if let Some(c) = data_re.captures(&collapsed) {
        req.body = RequestBody {
            kind: BodyKind::Json,
            content: c[1].to_string(),
        };
    }

    Ok(req)
}

trait IfEmpty {
    fn if_empty_then(self, other: Self) -> Self;
}
impl IfEmpty for String {
    fn if_empty_then(self, other: Self) -> Self {
        if self.is_empty() {
            other
        } else {
            self
        }
    }
}