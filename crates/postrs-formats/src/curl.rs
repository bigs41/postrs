use postrs_core::{
    ApiRequest, AuthType, BodyKind, HeaderEntry, HttpMethod, ParamEntry, RequestBody,
};

use crate::FormatError;

/// Whether `input` looks like a cURL command.
pub fn is_curl(input: &str) -> bool {
    let s = input.trim_start();
    let s = s.strip_prefix("$ ").unwrap_or(s);
    let cmd = s.split_whitespace().next().unwrap_or("");
    (cmd.eq_ignore_ascii_case("curl") || cmd.eq_ignore_ascii_case("curl.exe"))
        && s[cmd.len()..].starts_with(char::is_whitespace)
}

/// Returns the URL a cURL command targets.
pub fn curl_url(input: &str) -> Option<String> {
    parse_args(input).url
}

pub fn parse_curl(input: &str) -> Result<ApiRequest, FormatError> {
    let args = parse_args(input);
    let mut req = ApiRequest::new("Imported cURL");

    if let Some(parsed) = args.url.as_deref().and_then(|u| url::Url::parse(u).ok()) {
        req.path = parsed.path().to_string();
        if let Some(q) = parsed.query() {
            push_query(&mut req.params, q);
        }
        if let Some(f) = parsed.fragment() {
            req.path.push('#');
            req.path.push_str(f);
        }
    }

    for h in &args.headers {
        if let Some((k, v)) = h.split_once(':') {
            let (k, v) = (k.trim(), v.trim());
            if !k.is_empty() && !v.is_empty() {
                req.headers.push(header(k, v));
            }
        }
    }
    for (k, v) in [("User-Agent", &args.user_agent), ("Referer", &args.referer)] {
        if let Some(v) = v {
            if !has_header(&req.headers, k) {
                req.headers.push(header(k, v));
            }
        }
    }
    if !args.cookies.is_empty() && !has_header(&req.headers, "Cookie") {
        req.headers.push(header("Cookie", &args.cookies.join("; ")));
    }
    if let Some(user) = &args.user {
        let (u, p) = user.split_once(':').unwrap_or((user, ""));
        req.auth.auth_type = AuthType::Basic;
        req.auth.basic_username = u.into();
        req.auth.basic_password = p.into();
    } else if let Some(token) = &args.bearer {
        req.auth.auth_type = AuthType::Bearer;
        req.auth.bearer_token = token.clone();
    }

    let has_body = !args.data.is_empty();
    if has_body {
        let content = args.data.join("&");
        if args.get {
            push_query(&mut req.params, &content);
        } else {
            if args.json && !has_header(&req.headers, "Accept") {
                req.headers.push(header("Accept", "application/json"));
            }
            let content_type = req
                .headers
                .iter()
                .find(|h| h.key.eq_ignore_ascii_case("content-type"))
                .map(|h| h.value.to_ascii_lowercase());
            let kind = match content_type.as_deref() {
                Some(t) if t.contains("json") => BodyKind::Json,
                Some(t) if t.contains("x-www-form-urlencoded") => BodyKind::FormUrlEncoded,
                Some(_) => BodyKind::Text,
                None if args.json => BodyKind::Json,
                None if looks_like_json(&content) => BodyKind::Json,
                None => BodyKind::FormUrlEncoded,
            };
            req.body = RequestBody { kind, content };
        }
    }

    req.method = match &args.method {
        Some(m) => HttpMethod::from_str(m),
        None if args.head => HttpMethod::HEAD,
        None if has_body && !args.get => HttpMethod::POST,
        None => HttpMethod::GET,
    };

    Ok(req)
}

fn looks_like_json(s: &str) -> bool {
    let s = s.trim();
    (s.starts_with('{') || s.starts_with('['))
        && serde_json::from_str::<serde_json::Value>(s).is_ok()
}

fn header(k: &str, v: &str) -> HeaderEntry {
    HeaderEntry {
        enabled: true,
        key: k.into(),
        value: v.into(),
        description: String::new(),
    }
}

fn has_header(headers: &[HeaderEntry], k: &str) -> bool {
    headers.iter().any(|h| h.key.eq_ignore_ascii_case(k))
}

fn push_query(params: &mut Vec<ParamEntry>, q: &str) {
    for (k, v) in url::form_urlencoded::parse(q.as_bytes()) {
        params.push(ParamEntry {
            enabled: true,
            key: k.into_owned(),
            value: v.into_owned(),
            description: String::new(),
        });
    }
}

#[derive(Default)]
struct Args {
    url: Option<String>,
    method: Option<String>,
    headers: Vec<String>,
    data: Vec<String>,
    cookies: Vec<String>,
    user: Option<String>,
    bearer: Option<String>,
    user_agent: Option<String>,
    referer: Option<String>,
    get: bool,
    head: bool,
    json: bool,
}

/// Long options that take a value we do not use; their value must not be read as the URL.
const IGNORED_WITH_VALUE: &[&str] = &[
    "output",
    "max-time",
    "connect-timeout",
    "proxy",
    "proxy-user",
    "cacert",
    "capath",
    "cert",
    "key",
    "cert-type",
    "key-type",
    "pass",
    "retry",
    "retry-delay",
    "retry-max-time",
    "max-redirs",
    "write-out",
    "cookie-jar",
    "upload-file",
    "form",
    "form-string",
    "resolve",
    "connect-to",
    "interface",
    "limit-rate",
    "range",
    "continue-at",
    "config",
    "dump-header",
    "trace",
    "trace-ascii",
    "stderr",
    "noproxy",
    "unix-socket",
    "output-dir",
    "ciphers",
    "tls-max",
    "pinnedpubkey",
    "aws-sigv4",
    "proto",
    "request-target",
    "time-cond",
];

fn long_name(short: char) -> Option<&'static str> {
    Some(match short {
        'X' => "request",
        'H' => "header",
        'd' => "data",
        'u' => "user",
        'b' => "cookie",
        'A' => "user-agent",
        'e' => "referer",
        'G' => "get",
        'I' => "head",
        'o' => "output",
        'm' => "max-time",
        'x' => "proxy",
        'U' => "proxy-user",
        'E' => "cert",
        'w' => "write-out",
        'c' => "cookie-jar",
        'T' => "upload-file",
        'F' => "form",
        'r' => "range",
        'C' => "continue-at",
        'K' => "config",
        'D' => "dump-header",
        'z' => "time-cond",
        _ => return None,
    })
}

fn takes_value(name: &str) -> bool {
    matches!(
        name,
        "url"
            | "request"
            | "header"
            | "data"
            | "data-raw"
            | "data-binary"
            | "data-ascii"
            | "data-urlencode"
            | "json"
            | "user"
            | "cookie"
            | "user-agent"
            | "referer"
            | "oauth2-bearer"
    ) || IGNORED_WITH_VALUE.contains(&name)
}

impl Args {
    fn apply(&mut self, name: &str, value: String) {
        match name {
            "url" => self.url = Some(value),
            "request" => self.method = Some(value),
            "header" => self.headers.push(value),
            "data" | "data-raw" | "data-binary" | "data-ascii" => self.data.push(value),
            "data-urlencode" => self.data.push(data_urlencode(&value)),
            "json" => {
                self.json = true;
                self.data.push(value);
            }
            "user" => self.user = Some(value),
            "cookie" if value.contains('=') => self.cookies.push(value),
            "user-agent" => self.user_agent = Some(value),
            "referer" => self.referer = Some(value.trim_end_matches(";auto").into()),
            "oauth2-bearer" => self.bearer = Some(value),
            "get" => self.get = true,
            "head" => self.head = true,
            _ => {}
        }
    }
}

fn data_urlencode(v: &str) -> String {
    let enc = |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();
    match v.split_once('=') {
        Some(("", value)) => enc(value),
        Some((k, value)) => format!("{k}={}", enc(value)),
        None => enc(v),
    }
}

fn parse_args(input: &str) -> Args {
    let tokens = tokenize(input);
    let mut args = Args::default();
    let mut it = tokens.into_iter().peekable();
    if it.peek().is_some_and(|t| t == "$") {
        it.next();
    }
    if it
        .peek()
        .is_some_and(|t| t.eq_ignore_ascii_case("curl") || t.eq_ignore_ascii_case("curl.exe"))
    {
        it.next();
    }
    let mut positional = Vec::new();
    while let Some(tok) = it.next() {
        if let Some(long) = tok.strip_prefix("--") {
            if long.is_empty() {
                positional.extend(it.by_ref());
                break;
            }
            let (name, inline) = match long.split_once('=') {
                Some((n, v)) if takes_value(n) => (n, Some(v.to_string())),
                _ => (long, None),
            };
            if takes_value(name) {
                if let Some(v) = inline.or_else(|| it.next()) {
                    args.apply(name, v);
                }
            } else {
                args.apply(name, String::new());
            }
        } else if tok.len() > 1 && tok.starts_with('-') {
            let flags = &tok[1..];
            for (i, c) in flags.char_indices() {
                let Some(name) = long_name(c) else { continue };
                if takes_value(name) {
                    let rest = &flags[i + c.len_utf8()..];
                    let v = if rest.is_empty() {
                        it.next()
                    } else {
                        Some(rest.to_string())
                    };
                    if let Some(v) = v {
                        args.apply(name, v);
                    }
                    break;
                }
                args.apply(name, String::new());
            }
        } else {
            positional.push(tok);
        }
    }
    if args.url.is_none() {
        args.url = positional
            .iter()
            .find(|p| p.starts_with("http://") || p.starts_with("https://"))
            .cloned()
            .or_else(|| {
                positional
                    .into_iter()
                    .find(|p| p.contains('.') || p.starts_with("localhost"))
                    .map(|p| format!("http://{p}"))
            });
    }
    args
}

fn tokenize(input: &str) -> Vec<String> {
    let input = input.replace("\r\n", "\n");
    if input.contains("^\"") || input.contains("^\n") {
        return tokenize_cmd(&input);
    }
    tokenize_posix(&input)
}

#[derive(Default)]
struct Tokens {
    out: Vec<String>,
    cur: String,
    started: bool,
}

impl Tokens {
    fn push(&mut self, c: char) {
        self.cur.push(c);
        self.started = true;
    }
    fn end(&mut self) {
        if self.started {
            self.out.push(std::mem::take(&mut self.cur));
            self.started = false;
        }
    }
    fn finish(mut self) -> Vec<String> {
        self.end();
        self.out
    }
}

fn tokenize_posix(input: &str) -> Vec<String> {
    let chars: Vec<char> = input.chars().collect();
    let mut t = Tokens::default();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        match c {
            c if c.is_whitespace() => t.end(),
            '|' | ';' | '>' if !t.started => break,
            '\\' => {
                if let Some(&n) = chars.get(i) {
                    i += 1;
                    if n != '\n' {
                        t.push(n);
                    }
                }
            }
            '\'' => {
                t.started = true;
                while i < chars.len() && chars[i] != '\'' {
                    t.push(chars[i]);
                    i += 1;
                }
                i += 1;
            }
            '$' if chars.get(i) == Some(&'\'') => {
                i += 1;
                t.started = true;
                i = ansi_c(&chars, i, &mut t);
            }
            '"' => {
                t.started = true;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' {
                        if let Some(&n) = chars.get(i + 1) {
                            if matches!(n, '"' | '\\' | '$' | '`' | '\n') {
                                if n != '\n' {
                                    t.push(n);
                                }
                                i += 2;
                                continue;
                            }
                        }
                    }
                    t.push(chars[i]);
                    i += 1;
                }
                i += 1;
            }
            c => t.push(c),
        }
    }
    t.finish()
}

fn ansi_c(chars: &[char], mut i: usize, t: &mut Tokens) -> usize {
    while i < chars.len() && chars[i] != '\'' {
        let c = chars[i];
        i += 1;
        if c != '\\' || i >= chars.len() {
            t.push(c);
            continue;
        }
        let e = chars[i];
        i += 1;
        match e {
            'n' => t.push('\n'),
            'r' => t.push('\r'),
            't' => t.push('\t'),
            'a' => t.push('\x07'),
            'b' => t.push('\x08'),
            'f' => t.push('\x0c'),
            'v' => t.push('\x0b'),
            'e' | 'E' => t.push('\x1b'),
            'x' | 'u' | 'U' => {
                let max = match e {
                    'x' => 2,
                    'u' => 4,
                    _ => 8,
                };
                let mut hex = String::new();
                while hex.len() < max && chars.get(i).is_some_and(|c| c.is_ascii_hexdigit()) {
                    hex.push(chars[i]);
                    i += 1;
                }
                if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    t.push(ch);
                }
            }
            e => t.push(e),
        }
    }
    i + 1
}

/// Windows cmd.exe quoting as produced by "Copy as cURL (cmd)".
fn tokenize_cmd(input: &str) -> Vec<String> {
    let mut unescaped = String::with_capacity(input.len());
    let mut it = input.chars();
    while let Some(c) = it.next() {
        if c == '^' {
            match it.next() {
                Some('\n') => unescaped.push(' '),
                Some(n) => unescaped.push(n),
                None => {}
            }
        } else {
            unescaped.push(c);
        }
    }
    let chars: Vec<char> = unescaped.chars().collect();
    let mut t = Tokens::default();
    let mut quoted = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            let start = i;
            while chars.get(i) == Some(&'\\') {
                i += 1;
            }
            let n = i - start;
            if chars.get(i) == Some(&'"') {
                for _ in 0..n / 2 {
                    t.push('\\');
                }
                if n % 2 == 1 {
                    t.push('"');
                    i += 1;
                }
            } else {
                for _ in 0..n {
                    t.push('\\');
                }
            }
            continue;
        }
        i += 1;
        match c {
            '"' => {
                quoted = !quoted;
                t.started = true;
            }
            c if c.is_whitespace() && !quoted => t.end(),
            c => t.push(c),
        }
    }
    t.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_curl_commands() {
        assert!(is_curl("  curl 'https://a.test'"));
        assert!(is_curl("curl.exe -X GET https://a.test"));
        assert!(!is_curl("/curl/status"));
        assert!(!is_curl("curly"));
    }

    #[test]
    fn parses_browser_bash_curl() {
        let cmd = r#"curl 'https://api.test/v1/items?page=2' \
  -H 'accept: application/json' \
  -H 'content-type: application/json' \
  -b 'sid=abc; theme=dark' \
  --data-raw $'{"name":"it\'s"}' \
  --compressed"#;
        let r = parse_curl(cmd).unwrap();
        assert_eq!(r.method, HttpMethod::POST);
        assert_eq!(r.path, "/v1/items");
        assert_eq!(r.params[0].key, "page");
        assert_eq!(r.headers.len(), 3);
        assert_eq!(r.headers[2].key, "Cookie");
        assert_eq!(r.body.kind, BodyKind::Json);
        assert_eq!(r.body.content, r#"{"name":"it's"}"#);
    }

    #[test]
    fn parses_long_flags_and_auth() {
        let cmd = r#"curl --location --request put --url "https://api.test/x" --header "Referer: https://other.test" -u me:pw -d a=1 --data-urlencode "b=c d""#;
        assert_eq!(curl_url(cmd).as_deref(), Some("https://api.test/x"));
        let r = parse_curl(cmd).unwrap();
        assert_eq!(r.method, HttpMethod::PUT);
        assert_eq!(r.auth.auth_type, AuthType::Basic);
        assert_eq!(r.auth.basic_password, "pw");
        assert_eq!(r.body.kind, BodyKind::FormUrlEncoded);
        assert_eq!(r.body.content, "a=1&b=c+d");
    }

    #[test]
    fn parses_windows_cmd_curl() {
        let cmd = "curl ^\"https://api.test/y^\" ^\r\n  -H ^\"content-type: application/json^\" ^\r\n  --data-raw ^\"^{^\\^\"a^\\^\":1^}^\"";
        let r = parse_curl(cmd).unwrap();
        assert_eq!(r.path, "/y");
        assert_eq!(r.headers[0].value, "application/json");
        assert_eq!(r.body.content, r#"{"a":1}"#);
    }

    #[test]
    fn get_flag_moves_data_to_query() {
        let r = parse_curl("curl -sG -d q=1 https://api.test/s").unwrap();
        assert_eq!(r.method, HttpMethod::GET);
        assert_eq!(r.params[0].key, "q");
        assert_eq!(r.body.kind, BodyKind::None);
    }
}
