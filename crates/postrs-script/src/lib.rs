use postrs_core::TemplateContext;
use rustman_engine::{HostInput, ResponseInput, RunOutcome};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ScriptError {
    #[error("{0}")]
    Engine(String),
}

impl From<rustman_engine::ScriptError> for ScriptError {
    fn from(value: rustman_engine::ScriptError) -> Self {
        Self::Engine(value.to_string())
    }
}

#[derive(Debug, Default)]
pub struct ScriptEffects {
    pub env_sets: Vec<(String, String)>,
    pub header_sets: Vec<(String, String)>,
    pub body_set: Option<String>,
    pub logs: Vec<String>,
}

#[derive(Debug, Default)]
pub struct TestRunResult {
    pub results: Vec<(String, bool)>,
    pub logs: Vec<String>,
}

pub fn run_pre_request(
    source: &str,
    ctx: &TemplateContext,
    body: Option<&str>,
) -> Result<ScriptEffects, ScriptError> {
    if source.trim().is_empty() {
        return Ok(ScriptEffects::default());
    }
    let input = host_input(ctx, body, None);
    let outcome = rustman_engine::run(source, input)?;
    Ok(effects_from_outcome(outcome))
}

pub fn run_tests(
    source: &str,
    ctx: &TemplateContext,
    status: u16,
    body: &str,
    headers: &[(String, String)],
) -> Result<TestRunResult, ScriptError> {
    if source.trim().is_empty() {
        return Ok(TestRunResult::default());
    }
    let input = host_input(ctx, None, Some((status, body, headers)));
    let outcome = rustman_engine::run(source, input)?;
    let mut result = TestRunResult::default();
    for effect in outcome.effects {
        match effect {
            rustman_engine::Effect::Test { name, passed } => {
                result.results.push((name, passed));
            }
            rustman_engine::Effect::Log(text) => result.logs.push(text),
            _ => {}
        }
    }
    Ok(result)
}

fn host_input(
    ctx: &TemplateContext,
    body: Option<&str>,
    response: Option<(u16, &str, &[(String, String)])>,
) -> HostInput {
    let env_vars: Vec<(String, String)> = ctx
        .vars
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let headers = response
        .map(|(_, _, h)| {
            h.iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    HostInput {
        env_vars,
        headers,
        cookies: Vec::new(),
        body: body.unwrap_or("").to_string(),
        url: String::new(),
        response: response.map(|(status, body, _)| ResponseInput {
            status,
            body: body.to_string(),
        }),
    }
}

fn effects_from_outcome(outcome: RunOutcome) -> ScriptEffects {
    let mut effects = ScriptEffects::default();
    for effect in outcome.effects {
        match effect {
            rustman_engine::Effect::SetEnv(key, value) => {
                effects.env_sets.push((key, value));
            }
            rustman_engine::Effect::SetHeader(key, value) => {
                effects.header_sets.push((key, value));
            }
            rustman_engine::Effect::SetBody(text) => effects.body_set = Some(text),
            rustman_engine::Effect::Log(text) => effects.logs.push(text),
            rustman_engine::Effect::Test { .. } => {}
        }
    }
    effects
}