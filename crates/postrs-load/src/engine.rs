use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use async_recursion::async_recursion;
use hdrhistogram::Histogram;
use postrs_core::{substitute, TemplateContext, WorkspaceSettings};
use postrs_http::{execute_request, HttpClient, HttpPipelineConfig, ResponseCache, TrafficMonitor};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::data::{LoopMode, RowPicker};
use crate::flow::{FlowStep, LoadCase, StepKind};
use crate::report::{LoadReport, StepStats, TimelinePoint};

type Row = HashMap<String, String>;

#[derive(Debug)]
pub struct LoadRunHandle {
    pub cancel: CancellationToken,
    pub report_rx: mpsc::Receiver<LoadReport>,
}

pub struct LoadEngine {
    pub client: HttpClient,
    pub cache: ResponseCache,
    pub monitor: Arc<TrafficMonitor>,
    pub config: HttpPipelineConfig,
}

struct Stats {
    started: Instant,
    hist: Histogram<u64>,
    total_requests: u64,
    total_errors: u64,
    status_counts: HashMap<u16, u64>,
    steps: HashMap<String, (u64, u64, Histogram<u64>)>,
    buckets: BTreeMap<u64, Vec<u64>>,
}

impl Stats {
    fn record(&mut self, label: &str, ms: u64, status: Option<u16>, error: bool) {
        let ms = ms.clamp(1, 600_000);
        self.total_requests += 1;
        self.total_errors += u64::from(error);
        let _ = self.hist.record(ms);
        *self.status_counts.entry(status.unwrap_or(0)).or_default() += 1;
        let step = self
            .steps
            .entry(label.to_string())
            .or_insert_with(|| (0, 0, new_hist()));
        step.0 += 1;
        step.1 += u64::from(error);
        let _ = step.2.record(ms);
        let second = self.started.elapsed().as_secs();
        self.buckets.entry(second).or_default().push(ms);
    }
}

fn new_hist() -> Histogram<u64> {
    Histogram::<u64>::new_with_bounds(1, 600_000, 2).expect("valid histogram bounds")
}

struct RunContext {
    settings: WorkspaceSettings,
    stats: StdMutex<Stats>,
    data: HashMap<String, Vec<Row>>,
    picker: Option<StdMutex<RowPicker>>,
    cancel: CancellationToken,
    deadline: Instant,
}

impl RunContext {
    fn done(&self) -> bool {
        self.cancel.is_cancelled() || Instant::now() >= self.deadline
    }
}

fn apply_row(ctx: &mut TemplateContext, row: &Row) {
    for (k, v) in row {
        ctx.insert(k.clone(), v.clone());
    }
}

impl LoadEngine {
    pub fn new(client: HttpClient, config: HttpPipelineConfig) -> Self {
        let ttl = config.cache_ttl_secs;
        Self {
            client,
            cache: ResponseCache::new(ttl),
            monitor: Arc::new(TrafficMonitor::new()),
            config,
        }
    }

    pub fn run_case(
        self: Arc<Self>,
        case: LoadCase,
        base_ctx: TemplateContext,
        settings: WorkspaceSettings,
    ) -> LoadRunHandle {
        self.run_case_with_token(case, base_ctx, settings, CancellationToken::new())
    }

    pub fn run_case_with_token(
        self: Arc<Self>,
        case: LoadCase,
        base_ctx: TemplateContext,
        settings: WorkspaceSettings,
        cancel: CancellationToken,
    ) -> LoadRunHandle {
        let token = cancel.clone();
        let (tx, rx) = mpsc::channel(1);
        tokio::spawn(async move {
            let report = self.run_case_inner(case, base_ctx, settings, token).await;
            let _ = tx.send(report).await;
        });

        LoadRunHandle {
            cancel,
            report_rx: rx,
        }
    }

    async fn run_case_inner(
        self: Arc<Self>,
        case: LoadCase,
        base_ctx: TemplateContext,
        settings: WorkspaceSettings,
        cancel: CancellationToken,
    ) -> LoadReport {
        let vu_count = case.profile.virtual_users.max(1);
        let duration = Duration::from_secs(case.profile.duration_secs.max(1));
        let ramp = Duration::from_secs(case.profile.ramp_up_secs);
        let started = Instant::now();

        let mut data = HashMap::new();
        let mut picker = None;
        for ds in &case.data_sets {
            let rows = ds.load_rows().unwrap_or_default();
            if picker.is_none() && !rows.is_empty() {
                picker = Some(StdMutex::new(RowPicker::new(rows.clone(), ds.loop_mode)));
            }
            data.insert(ds.name.clone(), rows);
        }

        let run = Arc::new(RunContext {
            settings,
            stats: StdMutex::new(Stats {
                started,
                hist: new_hist(),
                total_requests: 0,
                total_errors: 0,
                status_counts: HashMap::new(),
                steps: HashMap::new(),
                buckets: BTreeMap::new(),
            }),
            data,
            picker,
            cancel: cancel.clone(),
            deadline: started + duration,
        });
        let steps = Arc::new(case.steps.clone());

        let mut handles = Vec::new();
        for vu in 0..vu_count {
            let delay =
                Duration::from_millis(ramp.as_millis() as u64 * vu as u64 / vu_count as u64);
            let engine = self.clone();
            let run = run.clone();
            let steps = steps.clone();
            let mut ctx = base_ctx.clone();
            ctx.insert("vu", vu.to_string());

            handles.push(tokio::spawn(async move {
                tokio::select! {
                    _ = tokio::time::sleep(delay) => {}
                    _ = run.cancel.cancelled() => return,
                }
                while !run.done() {
                    if let Some(picker) = &run.picker {
                        let row = picker.lock().ok().and_then(|mut p| p.next(vu as usize));
                        if let Some(row) = row {
                            apply_row(&mut ctx, &row);
                        }
                    }
                    let calls = engine.run_steps(&steps, &mut ctx, &run).await;
                    if calls.is_err() || calls == Ok(0) {
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
            }));
        }

        tokio::select! {
            _ = tokio::time::sleep(duration) => {}
            _ = cancel.cancelled() => {}
        }
        let elapsed = started.elapsed().as_secs_f64();
        cancel.cancel();
        for h in handles {
            h.abort();
            let _ = h.await;
        }

        let Ok(stats) = run.stats.lock() else {
            return LoadReport {
                case_name: case.name,
                ..Default::default()
            };
        };
        let mut report = LoadReport::from_histogram(
            &case.name,
            &stats.hist,
            stats.total_requests,
            stats.total_errors,
            elapsed,
            case.profile.sla_p95_ms,
            case.profile.max_error_rate,
            stats.status_counts.clone(),
        );
        report.timeouts = stats.status_counts.get(&0).copied().unwrap_or(0);
        report.step_stats = stats
            .steps
            .iter()
            .map(|(k, (requests, errors, h))| {
                (
                    k.clone(),
                    StepStats {
                        requests: *requests,
                        errors: *errors,
                        avg_ms: h.mean(),
                        min_ms: h.min() as f64,
                        max_ms: h.max() as f64,
                        p95_ms: h.value_at_quantile(0.95) as f64,
                    },
                )
            })
            .collect();
        report.timeline = stats
            .buckets
            .iter()
            .map(|(second, values)| {
                let mut sorted = values.clone();
                sorted.sort_unstable();
                let idx = ((sorted.len() as f64 * 0.95) as usize).min(sorted.len() - 1);
                TimelinePoint {
                    second: *second,
                    rps: sorted.len() as f64,
                    p95_ms: sorted[idx] as f64,
                }
            })
            .collect();
        if report.timeline.len() > 1
            && report
                .timeline
                .last()
                .is_some_and(|p| elapsed - (p.second as f64) < 0.5)
        {
            report.timeline.pop();
        }
        report
    }

    /// Runs steps and returns the number of API calls made.
    #[async_recursion]
    async fn run_steps(
        &self,
        steps: &[FlowStep],
        ctx: &mut TemplateContext,
        run: &RunContext,
    ) -> Result<u32, String> {
        let mut calls = 0;
        for step in steps {
            if !step.enabled {
                continue;
            }
            if run.done() {
                break;
            }
            match &step.kind {
                StepKind::ApiCall { request } => {
                    let mut cfg = self.config.clone();
                    cfg.skip_cache = true;
                    cfg.cache_enabled = false;
                    let t0 = Instant::now();
                    let result = execute_request(
                        &self.client,
                        &self.cache,
                        &self.monitor,
                        None,
                        &cfg,
                        request,
                        ctx,
                        &run.settings,
                    )
                    .await;
                    calls += 1;
                    let ms = t0.elapsed().as_millis() as u64;
                    let label = format!("{} {}", request.method.as_str(), request.path);
                    match result {
                        Ok(exec) => {
                            let failed = exec.status >= 400;
                            if let Ok(mut s) = run.stats.lock() {
                                s.record(&label, ms, Some(exec.status), failed);
                            }
                            ctx.insert("status", exec.status.to_string());
                            ctx.insert("latency", ms.to_string());
                            ctx.insert("last_response_body", exec.body_text);
                            if failed {
                                return Err(format!("HTTP {}", exec.status));
                            }
                        }
                        Err(e) => {
                            if let Ok(mut s) = run.stats.lock() {
                                s.record(&label, ms, None, true);
                            }
                            return Err(e.to_string());
                        }
                    }
                }
                StepKind::Delay { millis } | StepKind::Wait { millis } => {
                    tokio::time::sleep(Duration::from_millis(*millis)).await;
                }
                StepKind::ForEach {
                    data_set_name,
                    child_steps,
                } => {
                    if let Some(rows) = run.data.get(data_set_name) {
                        for row in rows {
                            apply_row(ctx, row);
                            calls += self.run_steps(child_steps, ctx, run).await?;
                        }
                    } else {
                        calls += self.run_steps(child_steps, ctx, run).await?;
                    }
                }
                StepKind::Loop { count, child_steps } => {
                    for i in 0..*count {
                        ctx.insert("loop_index", i.to_string());
                        calls += self.run_steps(child_steps, ctx, run).await?;
                    }
                }
                StepKind::Group { steps } => {
                    calls += self.run_steps(steps, ctx, run).await?;
                }
                StepKind::Condition {
                    expr,
                    then_steps,
                    else_steps,
                } => {
                    let branch = if eval_expr(expr, ctx) {
                        then_steps
                    } else {
                        else_steps
                    };
                    calls += self.run_steps(branch, ctx, run).await?;
                }
                StepKind::Script { source } => {
                    let effects = postrs_script::run_pre_request(source, ctx, None)
                        .map_err(|e| e.to_string())?;
                    for (k, v) in effects.env_sets {
                        ctx.insert(k, v);
                    }
                }
                StepKind::Extract {
                    var_name,
                    json_path,
                } => {
                    let body = ctx
                        .vars
                        .get("last_response_body")
                        .cloned()
                        .unwrap_or_default();
                    if let Some(value) = extract_json(&body, json_path) {
                        ctx.insert(var_name.clone(), value);
                    }
                }
                StepKind::Assert { expr } => {
                    if !eval_expr(expr, ctx) {
                        if let Ok(mut s) = run.stats.lock() {
                            s.total_errors = (s.total_errors + 1).min(s.total_requests);
                        }
                        return Err(format!("assert failed: {expr}"));
                    }
                }
                StepKind::CaseRef { .. } => {}
            }
        }
        Ok(calls)
    }
}

fn extract_json(body: &str, path: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let mut cur = &value;
    for part in path
        .trim_start_matches('$')
        .split('.')
        .filter(|p| !p.is_empty())
    {
        cur = match part.parse::<usize>() {
            Ok(i) if cur.is_array() => cur.get(i)?,
            _ => cur.get(part)?,
        };
    }
    Some(match cur {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    })
}

/// Evaluates `a == b && c < d` style expressions against the context.
pub fn eval_expr(expr: &str, ctx: &TemplateContext) -> bool {
    substitute(expr, ctx)
        .split("&&")
        .all(|clause| eval_clause(clause.trim(), ctx))
}

fn operand<'a>(raw: &'a str, ctx: &'a TemplateContext) -> &'a str {
    let raw = raw.trim();
    ctx.vars
        .get(raw)
        .map(String::as_str)
        .unwrap_or_else(|| raw.trim_matches('"'))
}

fn number(s: &str) -> Option<f64> {
    s.strip_suffix("ms").unwrap_or(s).trim().parse().ok()
}

fn eval_clause(clause: &str, ctx: &TemplateContext) -> bool {
    for op in ["==", "!=", "<=", ">=", "<", ">"] {
        if let Some((l, r)) = clause.split_once(op) {
            let (l, r) = (operand(l, ctx), operand(r, ctx));
            return match (number(l), number(r)) {
                (Some(a), Some(b)) => match op {
                    "==" => a == b,
                    "!=" => a != b,
                    "<=" => a <= b,
                    ">=" => a >= b,
                    "<" => a < b,
                    _ => a > b,
                },
                _ => match op {
                    "==" => l == r,
                    "!=" => l != r,
                    _ => false,
                },
            };
        }
    }
    matches!(operand(clause, ctx), "true" | "1" | "")
}

impl std::fmt::Display for LoopMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Sequential => "Sequential (cycle rows across VUs)",
            Self::UniquePerVu => "Unique per VU",
            Self::Random => "Random row per iteration",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_assertions() {
        let mut ctx = TemplateContext::default();
        ctx.insert("status", "200");
        ctx.insert("latency", "42");
        assert!(eval_expr("status == 200 && latency < 100ms", &ctx));
        assert!(!eval_expr("status == 201", &ctx));
        assert!(eval_expr("true", &ctx));
    }

    #[test]
    fn extracts_nested_values() {
        assert_eq!(
            extract_json(r#"{"a":{"b":[1,"x"]}}"#, "$.a.b.1").as_deref(),
            Some("x")
        );
    }
}
