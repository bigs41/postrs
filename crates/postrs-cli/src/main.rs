use std::path::PathBuf;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use postrs_core::{TemplateContext, Workspace};
use postrs_formats::import_workspace_json;
use postrs_http::{HttpClient, HttpPipelineConfig};
use postrs_load::{LoadCase, LoadEngine};
use postrs_monitor::{MonitorJob, MonitorScheduler};
use postrs_store::Store;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

#[derive(Parser)]
#[command(name = "pulsebench", version, about = "PulseBench CLI")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Run {
        #[arg(long)]
        workspace: Option<PathBuf>,
        #[arg(long)]
        case: String,
        #[arg(long, default_value_t = 150)]
        vus: u32,
        #[arg(long, default_value = "60s")]
        duration: String,
        #[arg(long)]
        data: Option<PathBuf>,
    },
    Test {
        #[arg(long)]
        workspace: PathBuf,
    },
    Monitor {
        #[arg(long)]
        workspace: Option<PathBuf>,
        #[arg(long, default_value = "60")]
        interval_secs: u64,
    },
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Run {
            workspace,
            case,
            vus,
            duration,
            data,
        } => {
            let ws = load_workspace(workspace)?;
            let cases: Vec<LoadCase> =
                serde_json::from_str(&ws.load_cases_json).unwrap_or_default();
            let mut load_case = cases
                .iter()
                .find(|c| c.name == case)
                .map(|c| c.resolved(&cases))
                .ok_or_else(|| format!("load test case \"{case}\" not found in workspace"))?;
            load_case.profile.virtual_users = vus;
            load_case.profile.duration_secs = parse_duration(&duration);
            if let Some(path) = data {
                load_case.data_sets.insert(
                    0,
                    postrs_load::DataSet {
                        name: "data".into(),
                        source: postrs_load::DataSource::CsvFile {
                            path: path.display().to_string(),
                        },
                        loop_mode: postrs_load::LoopMode::Sequential,
                    },
                );
            }
            let config = pipeline_config(&ws);
            let client = HttpClient::build(&config)?;
            let engine = Arc::new(LoadEngine::new(client, config));
            let ctx = env_context(&ws);
            let mut handle = engine.run_case(load_case, ctx, ws.settings.clone());
            let report = handle.report_rx.recv().await.ok_or("load run failed")?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            std::process::exit(if report.passed_sla { 0 } else { 1 });
        }
        Commands::Test { workspace } => {
            let text = std::fs::read_to_string(workspace)?;
            let ws: Workspace = import_workspace_json(&text)?;
            println!(
                "workspace {}: {} requests",
                ws.settings.name,
                ws.requests.len()
            );
        }
        Commands::Monitor {
            workspace,
            interval_secs,
        } => {
            let ws = load_workspace(workspace)?;
            let Some(req) = ws.requests.first().cloned() else {
                eprintln!("no requests in workspace");
                std::process::exit(1);
            };
            let config = pipeline_config(&ws);
            let client = HttpClient::build(&config)?;
            let scheduler = std::sync::Arc::new(MonitorScheduler::new(client, config));
            let job = MonitorJob {
                id: uuid::Uuid::new_v4(),
                name: req.name.clone(),
                request: req,
                interval_secs,
                enabled: true,
            };
            let (tx, mut rx) = mpsc::channel(32);
            let cancel = CancellationToken::new();
            scheduler.spawn_job(
                job,
                env_context(&ws),
                ws.settings.clone(),
                tx,
                cancel.clone(),
            );
            while let Some(ev) = rx.recv().await {
                println!(
                    "{} ok={} status={:?} {}",
                    ev.at.to_rfc3339(),
                    ev.ok,
                    ev.status,
                    ev.message
                );
            }
        }
    }
    Ok(())
}

fn load_workspace(path: Option<PathBuf>) -> Result<Workspace, Box<dyn std::error::Error>> {
    if let Some(path) = path {
        let text = std::fs::read_to_string(path)?;
        return Ok(import_workspace_json(&text)?);
    }
    let store = Store::open_default()?;
    let list = store.list_workspaces()?;
    let (id, _) = list.first().cloned().ok_or("no workspace in store")?;
    Ok(store.load_workspace(id)?)
}

fn pipeline_config(ws: &Workspace) -> HttpPipelineConfig {
    HttpPipelineConfig {
        timeout_ms: ws.settings.request_timeout_ms,
        follow_redirects: ws.settings.follow_redirects,
        verify_ssl: ws.settings.verify_ssl,
        cookie_jar: ws.settings.cookie_jar_enabled,
        proxy_url: if ws.settings.proxy_url.is_empty() {
            None
        } else {
            Some(ws.settings.proxy_url.clone())
        },
        cache_enabled: ws.settings.default_cache_enabled,
        max_concurrent: ws.settings.max_concurrent_requests,
        max_rps: ws.settings.max_requests_per_second,
        ..Default::default()
    }
}

fn env_context(ws: &Workspace) -> TemplateContext {
    ws.active_environment()
        .map(|env| ws.context_for(env))
        .unwrap_or_default()
}

fn parse_duration(s: &str) -> u64 {
    if let Some(sec) = s.strip_suffix('s') {
        sec.parse().unwrap_or(60)
    } else if let Some(min) = s.strip_suffix('m') {
        min.parse::<u64>().unwrap_or(1) * 60
    } else {
        s.parse().unwrap_or(60)
    }
}
