use super::*;

/// Keeps the raw URL text while typing so partial input like `?a=1&` is not rewritten.
pub(super) struct UrlDraft {
    id: Uuid,
    text: String,
    canonical: String,
}

impl UrlDraft {
    pub(super) fn new(r: &ApiRequest, text: String) -> Self {
        Self {
            id: r.id,
            text,
            canonical: url_text(r),
        }
    }
}

impl PulseBenchApp {
    pub(super) fn url_input(&self, r: &ApiRequest) -> String {
        let canonical = url_text(r);
        match &self.url_draft {
            Some(d) if d.id == r.id && d.canonical == canonical => d.text.clone(),
            _ => canonical,
        }
    }
}

fn in_url(p: &ParamEntry) -> bool {
    p.enabled && !(p.key.is_empty() && p.value.is_empty())
}

fn entry(key: String, value: String, description: String) -> ParamEntry {
    ParamEntry {
        enabled: true,
        key,
        value,
        description,
    }
}

/// Splits `path?query#fragment` into its parts; the fragment keeps its `#`.
fn split(url: &str) -> (&str, Option<&str>, &str) {
    let (head, frag) = match url.find('#') {
        Some(i) => url.split_at(i),
        None => (url, ""),
    };
    match head.split_once('?') {
        Some((path, query)) => (path, Some(query), frag),
        None => (head, None, frag),
    }
}

fn escape(s: &str, key: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '%' => out.push_str("%25"),
            '&' => out.push_str("%26"),
            '#' => out.push_str("%23"),
            '+' => out.push_str("%2B"),
            '=' if key => out.push_str("%3D"),
            c => out.push(c),
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len()
                && b[i + 1].is_ascii_hexdigit()
                && b[i + 2].is_ascii_hexdigit() =>
            {
                let hex = std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("0");
                out.push(u8::from_str_radix(hex, 16).unwrap_or(0));
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

fn parse(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .map(|part| {
            let (k, v) = part.split_once('=').unwrap_or((part, ""));
            (unescape(k), unescape(v))
        })
        .filter(|(k, v)| !(k.is_empty() && v.is_empty()))
        .collect()
}

/// The path followed by the enabled params, as shown in the URL input.
pub(super) fn url_text(r: &ApiRequest) -> String {
    let (path, inline, frag) = split(&r.path);
    let mut out = path.to_string();
    let mut sep = '?';
    if let Some(q) = inline {
        out.push('?');
        out.push_str(q);
        sep = '&';
    }
    for p in r.params.iter().filter(|p| in_url(p)) {
        out.push(sep);
        out.push_str(&escape(&p.key, true));
        out.push('=');
        out.push_str(&escape(&p.value, false));
        sep = '&';
    }
    out.push_str(frag);
    out
}

/// Stores `url` as the request path and syncs its query string into the params list.
pub(super) fn apply_url(r: &mut ApiRequest, url: &str) {
    let (path, query, frag) = split(url);
    r.path = format!("{path}{frag}");
    let pairs = parse(query.unwrap_or(""));

    let old: Vec<&ParamEntry> = r.params.iter().filter(|p| in_url(p)).collect();
    if old.len() == pairs.len()
        && old
            .iter()
            .zip(&pairs)
            .all(|(p, (k, v))| p.key == *k && p.value == *v)
    {
        return;
    }

    // Carry descriptions over: same key first, then by position for renamed keys.
    let mut used = vec![false; old.len()];
    let mut matched: Vec<Option<usize>> = pairs
        .iter()
        .map(|(k, _)| {
            let i = (0..old.len()).find(|&i| !used[i] && old[i].key == *k)?;
            used[i] = true;
            Some(i)
        })
        .collect();
    let mut rest = (0..old.len()).filter(|&i| !used[i]);
    for m in matched.iter_mut().filter(|m| m.is_none()) {
        *m = rest.next();
    }
    let mut next: std::collections::VecDeque<ParamEntry> = pairs
        .into_iter()
        .zip(matched)
        .map(|((k, v), m)| {
            let d = m.map(|i| old[i].description.clone()).unwrap_or_default();
            entry(k, v, d)
        })
        .collect();

    let mut params = Vec::with_capacity(r.params.len().max(next.len()));
    for p in r.params.drain(..) {
        if in_url(&p) {
            params.extend(next.pop_front());
        } else {
            params.push(p);
        }
    }
    params.extend(next);
    r.params = params;
}

/// Moves a query string saved inside `path` into the params list.
pub(super) fn migrate_inline(r: &mut ApiRequest) {
    let (path, Some(query), frag) = split(&r.path) else {
        return;
    };
    let mut params: Vec<ParamEntry> = parse(query)
        .into_iter()
        .map(|(k, v)| entry(k, v, String::new()))
        .collect();
    let path = format!("{path}{frag}");
    params.append(&mut r.params);
    r.params = params;
    r.path = path;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(r: &ApiRequest) -> Vec<(&str, &str)> {
        r.params
            .iter()
            .map(|p| (p.key.as_str(), p.value.as_str()))
            .collect()
    }

    #[test]
    fn url_input_and_params_stay_in_sync() {
        let (mut app, _) =
            PulseBenchApp::with_store(Store::open(":memory:").unwrap(), ":memory:".into());
        let _ = app.update(Message::NewRequest);

        let _ = app.update(Message::Path("/items?".into()));
        assert_eq!(app.url_input(app.req().unwrap()), "/items?");
        assert!(app.req().unwrap().params.is_empty());

        let _ = app.update(Message::Path("/items?platform=android&".into()));
        let r = app.req().unwrap();
        assert_eq!(app.url_input(r), "/items?platform=android&");
        assert_eq!(r.path, "/items");
        assert_eq!(pairs(r), vec![("platform", "android")]);

        let _ = app.update(Message::Path("/items?platform=ios&page=2".into()));
        assert_eq!(
            pairs(app.req().unwrap()),
            vec![("platform", "ios"), ("page", "2")]
        );

        let _ = app.update(Message::KvEdit(false, 1, KvField::Value, "3".into()));
        assert_eq!(
            app.url_input(app.req().unwrap()),
            "/items?platform=ios&page=3"
        );

        let _ = app.update(Message::KvToggle(false, 0, false));
        assert_eq!(app.url_input(app.req().unwrap()), "/items?page=3");

        let _ = app.update(Message::Path("/items".into()));
        let r = app.req().unwrap();
        assert_eq!(pairs(r), vec![("platform", "ios")]);
        assert!(!r.params[0].enabled);
    }

    #[test]
    fn descriptions_and_encoding_survive() {
        let mut r = ApiRequest::new("t");
        r.path = "/a#top".into();
        r.params = vec![
            entry("x".into(), "1".into(), "first".into()),
            entry("q".into(), "a&b+c%{{v}}".into(), "second".into()),
        ];
        let url = url_text(&r);
        assert_eq!(url, "/a?x=1&q=a%26b%2Bc%25{{v}}#top");

        apply_url(&mut r, &url);
        assert_eq!(r.path, "/a#top");
        assert_eq!(r.params[1].value, "a&b+c%{{v}}");

        apply_url(&mut r, "/a?q=z#top");
        assert_eq!(r.params.len(), 1);
        assert_eq!(r.params[0].description, "second");

        apply_url(&mut r, "/a?qq=z");
        assert_eq!(r.params[0].description, "second");
    }

    #[test]
    fn inline_query_moves_into_params() {
        let mut r = ApiRequest::new("t");
        r.path = "/a?k=v%20w&flag".into();
        r.params.push(entry("n".into(), "1".into(), String::new()));
        migrate_inline(&mut r);
        assert_eq!(r.path, "/a");
        assert_eq!(pairs(&r), vec![("k", "v w"), ("flag", ""), ("n", "1")]);
    }
}
