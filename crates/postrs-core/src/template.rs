use std::collections::HashMap;

use regex::Regex;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct TemplateContext {
    pub vars: HashMap<String, String>,
}

impl TemplateContext {
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.vars.insert(key.into(), value.into());
    }

    pub fn from_pairs<'a>(pairs: impl Iterator<Item = (&'a str, &'a str)>) -> Self {
        let mut ctx = Self::default();
        for (k, v) in pairs {
            ctx.insert(k, v);
        }
        ctx
    }
}

pub fn substitute(input: &str, ctx: &TemplateContext) -> String {
    lazy_regex(input, ctx)
}

fn lazy_regex(input: &str, ctx: &TemplateContext) -> String {
    let re = Regex::new(r"\{\{\s*([a-zA-Z0-9_.-]+)\s*\}\}").expect("valid regex");
    re.replace_all(input, |caps: &regex::Captures| {
        let key = &caps[1];
        if let Some(v) = ctx.vars.get(key) {
            return v.clone();
        }
        let with_prefix = key
            .split_once('.')
            .and_then(|(_, field)| ctx.vars.get(field));
        with_prefix
            .cloned()
            .unwrap_or_else(|| caps[0].to_string())
    })
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitutes_vars() {
        let mut ctx = TemplateContext::default();
        ctx.insert("user_id", "101");
        assert_eq!(substitute("/users/{{user_id}}", &ctx), "/users/101");
    }
}