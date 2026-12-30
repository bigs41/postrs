mod apis;
mod chart;
mod chrome;
mod context;
mod history;
mod load;
mod query;
mod settings;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::keyboard::{key::Named, Key};
use iced::widget::{
    button, column, container, mouse_area, opaque, row, scrollable, stack, text, text_editor, Space,
};
use iced::{mouse, Alignment, Color, Length, Subscription, Task};
use iced_fonts::Bootstrap as Ic;
use postrs_core::{
    ApiFolder, ApiRequest, AuthType, BodyKind, Environment, HeaderEntry, HttpMethod, ParamEntry,
    Server, TemplateContext, Variable, Workspace,
};
use postrs_formats::{curl_url, export_workspace_json, is_curl, parse_curl};
use postrs_http::{
    execute_request, ExecutedRequest, HttpClient, HttpPipelineConfig, RequestQueue, ResponseCache,
    TrafficMonitor,
};
use postrs_load::{
    DataSet, DataSource, FlowStep, LoadCase, LoadEngine, LoadReport, LoopMode, ProfilePreset,
    StepKind,
};
use postrs_store::Store;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::seed;
use crate::theme::{btn, fill, pill, Btn, *};
use crate::ui::*;
use context::{context, Target};

const RESPONSE_LIMIT: usize = 100_000;
const EDITOR_LOAD_LIMIT: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    Apis,
    LoadTest,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestPanel {
    Params,
    Headers,
    Body,
    Auth,
    PreRequest,
    PostResponse,
    Docs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseView {
    Pretty,
    Raw,
    Preview,
    Diff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadPanel {
    Steps,
    TestData,
    Report,
    Cicd,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoadReportTab {
    #[default]
    Overview,
    Failure,
    Charts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    General,
    Environments,
    Servers,
    Proxy,
    Cache,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KvField {
    Key,
    Value,
    Description,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Editor {
    Body,
    Pre,
    Post,
    Schema,
    Scratch,
    Curl,
    Response,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepTemplate {
    Http,
    CaseRef,
    Condition,
    Loop,
    Subproc,
    Wait,
    Assert,
    Script,
    Extract,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice<T> {
    pub value: T,
    pub label: String,
}

impl<T> Choice<T> {
    fn new(value: T, label: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
        }
    }
}

impl<T> std::fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modal {
    Import,
    Docs,
    ConfirmClear,
}

#[derive(Debug, Clone)]
pub enum Message {
    Mode(AppMode),
    Env(usize),
    ManageEnv,
    ManageServers,
    Exit(iced::window::Id),
    Save,
    Copy(String),
    OpenModal(Modal),
    CloseModal,
    DismissToast(u64),
    Editor(Editor, text_editor::Action),
    Shortcut(Shortcut),

    // API directory
    Filter(String),
    ToggleFolder(Uuid),
    NewFolder,
    FolderRename(Uuid),
    FolderName(String),
    FinishRename,
    DeleteFolder(Uuid),
    NewRequest,
    SelectRequest(Uuid),
    DeleteRequest(Uuid),
    MoveRequest(Option<Uuid>),
    CloseTab(Uuid),

    // Request editor
    RequestPanel(RequestPanel),
    RequestName(String),
    Method(HttpMethod),
    BaseUrl(String),
    Path(String),
    PasteUrl(String),
    PastedUrl(Uuid, String, Option<String>),
    KvAdd(bool),
    KvEdit(bool, usize, KvField, String),
    KvToggle(bool, usize, bool),
    KvToggleAll(bool, bool),
    KvDelete(bool, usize),
    BodyKind(BodyKind),
    FormatBody,
    AuthType(AuthType),
    AuthField(u8, String),
    AuthKeyInHeader(bool),
    Description(String),
    Snapshot,

    // Send & response
    Send,
    Cancel(Uuid),
    Finished(Uuid, Uuid, Result<Box<ExecutedRequest>, String>),
    ResponseView(ResponseView),
    QuickLoad,

    // Import / export
    ImportCurl,
    ImportFile(u8),
    ExportWorkspace,
    ExportDocs,

    // Load testing
    CaseFilter(String),
    ToggleCaseFolder(String),
    SelectCase(usize),
    NewCase,
    CaseName(String),
    DeleteCase,
    LoadPanel(LoadPanel),
    LoadReportTab(LoadReportTab),
    Preset(ProfilePreset),
    Vus(String),
    Duration(String),
    Ramp(String),
    Sla(String),
    LoadBaseUrl(String),
    ToggleStep(usize),
    SelectStep(Option<usize>),
    StepValue(String),
    StepValue2(String),
    StepMethod(HttpMethod),
    StepLoop(usize),
    MoveStep(usize, i32),
    DeleteStep(usize),
    DragStart(usize),
    DragOver(usize),
    DragEnd,
    ToggleAddSteps,
    AddStep(StepTemplate),
    AddRequestStep(usize),
    AddCaseRef(usize),
    ImportData,
    RemoveData,
    LoopMode(LoopMode),
    RunLoad,
    StopLoad,
    Tick,
    LoadFinished(Uuid, LoadReport),

    // Settings
    Section(SettingsSection),
    WorkspaceName(String),
    Timeout(String),
    Concurrency(String),
    Proxy(String),
    Setting(u8),
    SaveSettings,
    ClearCache,
    AddEnv,
    EnvName(String),
    DeleteEnv,
    AddVar,
    EditVar(usize, bool, String),
    DeleteVar(usize),
    ToggleSecret(usize),
    RevealSecrets,
    Server(settings::ServerMsg),

    // Context menu
    OpenMenu(Target),
    MenuNav(Target),
    CloseMenu,
    MenuPick(Box<Message>),
    Context(context::Action),

    Window(chrome::WindowCmd),
    WindowResized,
    Maximized(bool),
    History(history::Msg),
    Noop,
}

#[derive(Debug, Clone, Copy)]
pub enum Shortcut {
    Send,
    Save,
    New,
    Close,
    Escape,
}

enum Outcome {
    Pending(Uuid, iced::task::Handle),
    Done(Box<ExecutedRequest>),
    Failed(String),
}

struct Running {
    case_id: Uuid,
    cancel: CancellationToken,
    monitor: Arc<TrafficMonitor>,
    started: Instant,
    started_at: chrono::DateTime<chrono::Utc>,
    duration: u64,
    vus: u32,
}

#[derive(Default)]
struct Buffers {
    vus: String,
    duration: String,
    ramp: String,
    sla: String,
    step: String,
    step2: String,
    timeout: String,
    concurrency: String,
}

pub struct PulseBenchApp {
    theme: iced::Theme,
    mode: AppMode,
    workspace: Workspace,
    store: Store,
    db_path: PathBuf,
    env_index: usize,
    dirty: bool,
    modal: Option<Modal>,
    toast: Option<(u64, String, bool)>,
    toast_seq: u64,
    buffers: Buffers,

    tabs: Vec<Uuid>,
    active: Option<Uuid>,
    url_draft: Option<query::UrlDraft>,
    panel: RequestPanel,
    filter: String,
    collapsed: HashSet<Uuid>,
    renaming: Option<Uuid>,
    outcomes: HashMap<Uuid, Outcome>,
    response_view: ResponseView,

    body_ed: text_editor::Content,
    pre_ed: text_editor::Content,
    post_ed: text_editor::Content,
    schema_ed: text_editor::Content,
    scratch_ed: text_editor::Content,
    curl_ed: text_editor::Content,
    response_ed: text_editor::Content,
    response_cache: Option<(Uuid, ResponseView, usize, u64)>,

    client: HttpClient,
    cache: ResponseCache,
    config: HttpPipelineConfig,
    queue: RequestQueue,

    cases: Vec<LoadCase>,
    case_index: usize,
    case_filter: String,
    collapsed_cases: HashSet<String>,
    load_panel: LoadPanel,
    load_report_tab: LoadReportTab,
    selected_step: Option<usize>,
    add_steps: bool,
    add_picker: Option<StepTemplate>,
    dragging: Option<usize>,
    running: Option<Running>,
    reports: HashMap<String, LoadReport>,
    data_preview: Vec<HashMap<String, String>>,
    data_cols: Vec<String>,

    section: SettingsSection,
    reveal_secrets: bool,

    menu: Option<context::Open>,
    cursor: std::cell::Cell<iced::Point>,

    history: history::History,
    maximized: bool,
    title_press: Option<Instant>,
}

fn pipeline_config(ws: &Workspace) -> HttpPipelineConfig {
    let s = &ws.settings;
    HttpPipelineConfig {
        timeout_ms: s.request_timeout_ms.max(1),
        follow_redirects: s.follow_redirects,
        verify_ssl: s.verify_ssl,
        cookie_jar: s.cookie_jar_enabled,
        proxy_url: (!s.proxy_url.trim().is_empty()).then(|| s.proxy_url.trim().to_string()),
        cache_enabled: s.default_cache_enabled,
        max_concurrent: s.max_concurrent_requests.max(1),
        max_rps: s.max_requests_per_second,
        ..Default::default()
    }
}

fn editor_text(c: &text_editor::Content) -> String {
    let mut t = c.text();
    if t.ends_with('\n') {
        t.pop();
    }
    t
}

fn content(s: &str) -> text_editor::Content {
    text_editor::Content::with_text(s)
}

fn content_capped(s: &str) -> text_editor::Content {
    let mut end = s.len().min(EDITOR_LOAD_LIMIT);
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    content(&s[..end])
}

fn body_key(body: &str) -> (usize, u64) {
    use std::hash::{Hash, Hasher};
    let len = body.len();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    body.as_bytes()[..len.min(4096)].hash(&mut h);
    len.hash(&mut h);
    (len, h.finish())
}

fn parse_duration(s: &str) -> Option<u64> {
    let s = s.trim();
    if let Some(v) = s.strip_suffix("ms") {
        v.trim().parse::<u64>().ok().map(|n| n.div_ceil(1000))
    } else if let Some(v) = s.strip_suffix('s') {
        v.trim().parse().ok()
    } else if let Some(v) = s.strip_suffix('m') {
        v.trim().parse::<u64>().ok().map(|n| n * 60)
    } else if let Some(v) = s.strip_suffix('h') {
        v.trim().parse::<u64>().ok().map(|n| n * 3600)
    } else {
        s.parse().ok()
    }
}

fn format_duration(secs: u64) -> String {
    if secs >= 60 && secs % 60 == 0 && secs > 60 {
        format!("{}m", secs / 60)
    } else {
        format!("{secs}s")
    }
}

fn pretty_json(input: &str) -> String {
    serde_json::from_str::<serde_json::Value>(input)
        .ok()
        .and_then(|v| serde_json::to_string_pretty(&v).ok())
        .unwrap_or_else(|| input.to_string())
}

fn base_urls(ws: &Workspace, env: Option<&Environment>) -> Vec<Choice<String>> {
    let Some(env) = env else {
        return Vec::new();
    };
    let ctx = ws.context_for(env);
    ws.servers
        .iter()
        .filter_map(|s| {
            let url = ctx.vars.get(&s.key)?;
            Some(Choice::new(s.key.clone(), url.clone()))
        })
        .collect()
}

fn selected_base(ws: &Workspace, options: &[Choice<String>], key: &str) -> Option<Choice<String>> {
    let default = ws.default_server().map(|s| s.key.as_str());
    options
        .iter()
        .find(|o| o.value == key)
        .or_else(|| options.iter().find(|o| Some(o.value.as_str()) == default))
        .or_else(|| options.first())
        .cloned()
}

fn error_chain(e: &(dyn std::error::Error + 'static)) -> String {
    let mut out = e.to_string();
    let mut cur = e.source();
    while let Some(src) = cur {
        let s = src.to_string();
        if !out.contains(&s) {
            out.push_str(": ");
            out.push_str(&s);
        }
        cur = src.source();
    }
    out
}

fn api_call(step: &FlowStep) -> Option<&ApiRequest> {
    match &step.kind {
        StepKind::ApiCall { request } => Some(request),
        StepKind::Loop { child_steps, .. } | StepKind::ForEach { child_steps, .. } => {
            child_steps.iter().find_map(api_call)
        }
        _ => None,
    }
}

fn single_child_loop(kind: &StepKind) -> Option<&ApiRequest> {
    match kind {
        StepKind::Loop { child_steps, .. } | StepKind::ForEach { child_steps, .. }
            if child_steps.len() == 1 =>
        {
            match &child_steps[0].kind {
                StepKind::ApiCall { request } => Some(request),
                _ => None,
            }
        }
        _ => None,
    }
}

fn set_base(steps: &mut [FlowStep], key: &str) {
    for s in steps {
        match &mut s.kind {
            StepKind::ApiCall { request } => request.base_url_key = key.into(),
            StepKind::Loop { child_steps, .. } | StepKind::ForEach { child_steps, .. } => {
                set_base(child_steps, key)
            }
            StepKind::Group { steps } => set_base(steps, key),
            StepKind::Condition {
                then_steps,
                else_steps,
                ..
            } => {
                set_base(then_steps, key);
                set_base(else_steps, key);
            }
            _ => {}
        }
    }
}

fn shortcut(event: iced::Event, _: iced::event::Status, _: iced::window::Id) -> Option<Message> {
    match event {
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => {
            if key == Key::Named(Named::Escape) {
                return Some(Message::Shortcut(Shortcut::Escape));
            }
            if !modifiers.command() {
                return None;
            }
            let sc = match key.as_ref() {
                Key::Named(Named::Enter) => Shortcut::Send,
                Key::Character("s") => Shortcut::Save,
                Key::Character("n") | Key::Character("t") => Shortcut::New,
                Key::Character("w") => Shortcut::Close,
                _ => return None,
            };
            Some(Message::Shortcut(sc))
        }
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
            Some(Message::DragEnd)
        }
        _ => None,
    }
}

impl PulseBenchApp {
    pub fn new() -> (Self, Task<Message>) {
        let path = Store::default_path();
        let store = Store::open(&path).expect("open store");
        Self::with_store(store, path)
    }

    fn with_store(store: Store, db_path: PathBuf) -> (Self, Task<Message>) {
        let workspace = store
            .list_workspaces()
            .ok()
            .and_then(|l| l.first().map(|(id, _)| *id))
            .and_then(|id| store.load_workspace(id).ok())
            .filter(|ws| ws.schema_version >= 2)
            .unwrap_or_else(seed::workspace);

        let config = pipeline_config(&workspace);
        let client = HttpClient::build(&config)
            .or_else(|_| HttpClient::build(&HttpPipelineConfig::default()))
            .expect("http client");
        let cache = ResponseCache::new(config.cache_ttl_secs);

        let mut app = Self {
            theme: app_theme(),
            mode: AppMode::Apis,
            env_index: 0,
            dirty: false,
            modal: None,
            toast: None,
            toast_seq: 0,
            buffers: Buffers::default(),
            tabs: Vec::new(),
            active: None,
            url_draft: None,
            panel: RequestPanel::Headers,
            filter: String::new(),
            collapsed: HashSet::new(),
            renaming: None,
            outcomes: HashMap::new(),
            response_view: ResponseView::Pretty,
            body_ed: content(""),
            pre_ed: content(""),
            post_ed: content(""),
            schema_ed: content(""),
            scratch_ed: content(""),
            curl_ed: content(""),
            response_ed: content(""),
            response_cache: None,
            client,
            cache,
            queue: RequestQueue::new(config.max_concurrent),
            config,
            cases: Vec::new(),
            case_index: 0,
            case_filter: String::new(),
            collapsed_cases: HashSet::new(),
            load_panel: LoadPanel::Steps,
            load_report_tab: LoadReportTab::Overview,
            selected_step: None,
            add_steps: false,
            add_picker: None,
            dragging: None,
            running: None,
            reports: HashMap::new(),
            data_preview: Vec::new(),
            data_cols: Vec::new(),
            section: SettingsSection::General,
            reveal_secrets: false,
            menu: None,
            cursor: std::cell::Cell::new(iced::Point::ORIGIN),
            history: history::History::default(),
            maximized: false,
            title_press: None,
            store,
            db_path,
            workspace,
        };
        app.load_workspace_state();
        if let Ok(Some(json)) = app.store.latest_load_report(app.workspace.id) {
            if let Ok(r) = serde_json::from_str::<LoadReport>(&json) {
                app.reports.insert(r.case_name.clone(), r);
            }
        }
        let _ = app.persist();
        (app, Task::none())
    }

    pub fn theme(&self) -> iced::Theme {
        self.theme.clone()
    }

    fn load_workspace_state(&mut self) {
        self.load_history();
        let ws = &self.workspace;
        self.env_index = ws
            .settings
            .active_environment_id
            .and_then(|id| ws.environments.iter().position(|e| e.id == id))
            .unwrap_or(0);
        self.cases =
            serde_json::from_str(&ws.load_cases_json).unwrap_or_else(|_| seed::load_cases(ws));
        self.collapsed_cases = self
            .cases
            .iter()
            .skip(1)
            .filter(|c| !c.folder.is_empty() && c.folder != self.cases[0].folder)
            .map(|c| c.folder.clone())
            .collect();
        self.tabs = ws.requests.first().map(|r| vec![r.id]).unwrap_or_default();
        self.active = self.tabs.first().copied();
        self.outcomes.clear();
        self.scratch_ed = content(&ws.scratch_pad);
        self.buffers.timeout = ws.settings.request_timeout_ms.to_string();
        self.buffers.concurrency = ws.settings.max_concurrent_requests.to_string();
        self.sync_editors();
        self.select_case(0);
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let keys = Subscription::batch([
            iced::event::listen_with(shortcut),
            iced::window::close_requests().map(Message::Exit),
            iced::window::resize_events().map(|_| Message::WindowResized),
        ]);
        if self.running.is_some() {
            Subscription::batch([
                keys,
                iced::time::every(Duration::from_millis(500)).map(|_| Message::Tick),
            ])
        } else {
            keys
        }
    }

    // ---------- helpers ----------

    fn req(&self) -> Option<&ApiRequest> {
        let id = self.active?;
        self.workspace.requests.iter().find(|r| r.id == id)
    }

    fn req_mut(&mut self) -> Option<&mut ApiRequest> {
        let id = self.active?;
        self.dirty = true;
        self.workspace.requests.iter_mut().find(|r| r.id == id)
    }

    fn by_id(&self, id: Uuid) -> Option<&ApiRequest> {
        self.workspace.requests.iter().find(|r| r.id == id)
    }

    fn env(&self) -> Option<&Environment> {
        self.workspace.environments.get(self.env_index)
    }

    fn env_name(&self) -> &str {
        self.env()
            .map(|e| e.name.as_str())
            .unwrap_or("No environment")
    }

    fn env_choices(&self, with_host: bool) -> (Vec<Choice<usize>>, Option<Choice<usize>>) {
        let list: Vec<Choice<usize>> = self
            .workspace
            .environments
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let host = self
                    .workspace
                    .default_server()
                    .map(|s| s.url(e.id))
                    .filter(|u| !u.is_empty());
                let label = match (with_host, host) {
                    (true, Some(url)) => format!(
                        "{} ({})",
                        e.name,
                        url.trim_start_matches("https://")
                            .trim_start_matches("http://")
                    ),
                    _ => e.name.clone(),
                };
                Choice::new(i, label)
            })
            .collect();
        let sel = list.get(self.env_index).cloned();
        (list, sel)
    }

    fn ctx(&self) -> TemplateContext {
        self.env()
            .map(|env| self.workspace.context_for(env))
            .unwrap_or_default()
    }

    fn persist(&mut self) -> Result<(), postrs_store::StoreError> {
        self.workspace.load_cases_json =
            serde_json::to_string(&self.cases).unwrap_or_else(|_| "[]".into());
        self.store.save_workspace(&self.workspace)?;
        self.dirty = false;
        Ok(())
    }

    fn notify(&mut self, msg: impl Into<String>) -> Task<Message> {
        self.show_toast(msg.into(), false)
    }

    fn fail(&mut self, msg: impl Into<String>) -> Task<Message> {
        self.show_toast(msg.into(), true)
    }

    fn show_toast(&mut self, msg: String, error: bool) -> Task<Message> {
        self.toast_seq += 1;
        let id = self.toast_seq;
        self.toast = Some((id, msg, error));
        let secs = if error { 5 } else { 2 };
        Task::perform(
            async move { tokio::time::sleep(Duration::from_secs(secs)).await },
            move |_| Message::DismissToast(id),
        )
    }

    fn save(&mut self, msg: &str) -> Task<Message> {
        match self.persist() {
            Ok(()) => self.notify(msg),
            Err(e) => self.fail(format!("Save failed: {e}")),
        }
    }

    fn select(&mut self, id: Uuid) {
        if !self.tabs.contains(&id) {
            self.tabs.push(id);
        }
        let changed = self.active != Some(id);
        self.active = Some(id);
        if changed {
            self.response_cache = None;
            self.sync_editors();
        }
    }

    fn close_tab(&mut self, id: Uuid) {
        let Some(pos) = self.tabs.iter().position(|t| *t == id) else {
            return;
        };
        self.tabs.remove(pos);
        if self.active == Some(id) {
            self.active = self
                .tabs
                .get(pos.min(self.tabs.len().saturating_sub(1)))
                .copied();
            self.sync_editors();
        }
    }

    fn sync_editors(&mut self) {
        self.url_draft = None;
        if let Some(id) = self.active {
            if let Some(r) = self.workspace.requests.iter_mut().find(|r| r.id == id) {
                query::migrate_inline(r);
            }
        }
        let (b, pre, post, schema) = self
            .req()
            .map(|r| {
                (
                    content_capped(&r.body.content),
                    content_capped(&r.pre_request_script),
                    content_capped(&r.post_response_script),
                    content_capped(&r.response_schema),
                )
            })
            .unwrap_or_else(|| (content(""), content(""), content(""), content("")));
        self.body_ed = b;
        self.pre_ed = pre;
        self.post_ed = post;
        self.schema_ed = schema;
        self.sync_response();
    }

    fn sync_response(&mut self) {
        let Some(id) = self.active else {
            self.response_cache = None;
            self.response_ed = content("");
            self.sync_diff();
            return;
        };
        let view = self.response_view;
        let text = match self.outcomes.get(&id) {
            Some(Outcome::Done(r)) => {
                let body = &r.body_text;
                let key = body_key(body);
                if self.response_cache == Some((id, view, key.0, key.1)) {
                    self.sync_diff();
                    return;
                }
                let mut end = body.len().min(RESPONSE_LIMIT);
                while !body.is_char_boundary(end) {
                    end -= 1;
                }
                let slice = &body[..end];
                let text = if view == ResponseView::Raw || end < body.len() {
                    slice.to_string()
                } else {
                    pretty_json(slice)
                };
                self.response_cache = Some((id, view, key.0, key.1));
                text
            }
            _ => {
                self.response_cache = None;
                String::new()
            }
        };
        self.response_ed = content_capped(&text);
        self.sync_diff();
    }

    fn case(&self) -> Option<&LoadCase> {
        self.cases.get(self.case_index)
    }

    fn case_mut(&mut self) -> Option<&mut LoadCase> {
        self.dirty = true;
        self.cases.get_mut(self.case_index)
    }

    fn select_case(&mut self, i: usize) {
        self.case_index = i.min(self.cases.len().saturating_sub(1));
        self.selected_step = None;
        self.add_picker = None;
        self.sync_profile();
        self.sync_data();
    }

    fn sync_profile(&mut self) {
        if let Some(c) = self.cases.get(self.case_index) {
            self.buffers.vus = c.profile.virtual_users.to_string();
            self.buffers.duration = format_duration(c.profile.duration_secs);
            self.buffers.ramp = format_duration(c.profile.ramp_up_secs);
            self.buffers.sla = c.profile.sla_p95_ms.to_string();
        }
    }

    fn sync_data(&mut self) {
        self.data_preview = self
            .case()
            .and_then(|c| c.data_sets.first())
            .and_then(|d| d.load_rows().ok())
            .unwrap_or_default();
        self.data_cols = self.data_columns();
    }

    fn select_step(&mut self, i: Option<usize>) {
        self.selected_step = i;
        let (a, b) = match i.and_then(|i| self.case()?.steps.get(i)).map(|s| &s.kind) {
            Some(StepKind::ApiCall { request }) => (request.path.clone(), String::new()),
            Some(StepKind::Loop { count, .. }) => (
                count.to_string(),
                i.and_then(|i| single_child_loop(&self.case()?.steps.get(i)?.kind))
                    .map(|r| r.path.clone())
                    .unwrap_or_default(),
            ),
            Some(kind @ StepKind::ForEach { .. }) => (
                String::new(),
                single_child_loop(kind)
                    .map(|r| r.path.clone())
                    .unwrap_or_default(),
            ),
            Some(StepKind::Wait { millis } | StepKind::Delay { millis }) => {
                (millis.to_string(), String::new())
            }
            Some(StepKind::Assert { expr } | StepKind::Condition { expr, .. }) => {
                (expr.clone(), String::new())
            }
            Some(StepKind::Script { source }) => (source.clone(), String::new()),
            Some(StepKind::Extract {
                var_name,
                json_path,
            }) => (var_name.clone(), json_path.clone()),
            _ => (String::new(), String::new()),
        };
        self.buffers.step = a;
        self.buffers.step2 = b;
    }

    fn step_mut(&mut self, i: usize) -> Option<&mut FlowStep> {
        self.case_mut()?.steps.get_mut(i)
    }

    fn push_step(&mut self, step: FlowStep) {
        if let Some(c) = self.case_mut() {
            c.steps.push(step);
            let i = c.steps.len() - 1;
            self.add_steps = false;
            self.add_picker = None;
            self.select_step(Some(i));
        }
    }

    fn sample_request(&self) -> ApiRequest {
        self.req()
            .cloned()
            .unwrap_or_else(|| seed::request(None, HttpMethod::GET, "Health", "/v1/health"))
    }

    fn send(&mut self) -> Task<Message> {
        let Some(req) = self.req().cloned() else {
            return Task::none();
        };
        if let Some(Outcome::Pending(_, h)) = self.outcomes.remove(&req.id) {
            h.abort();
        }
        self.track_send(&req);
        let ctx = self.ctx();
        let settings = self.workspace.settings.clone();
        let client = self.client.clone();
        let cache = self.cache.clone();
        let traffic = Arc::new(TrafficMonitor::new());
        let config = self.config.clone();
        let queue = self.queue.clone();
        let id = req.id;
        let token = Uuid::new_v4();
        let (task, handle) = Task::perform(
            async move {
                execute_request(
                    &client,
                    &cache,
                    &traffic,
                    Some(&queue),
                    &config,
                    &req,
                    &ctx,
                    &settings,
                )
                .await
                .map(Box::new)
                .map_err(|e| error_chain(&e))
            },
            move |r| Message::Finished(id, token, r),
        )
        .abortable();
        self.outcomes.insert(id, Outcome::Pending(token, handle));
        task
    }

    fn import_file(&mut self, kind: u8) -> Task<Message> {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("API definitions", &["json", "yaml", "yml"])
            .pick_file()
        else {
            return Task::none();
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => return self.fail(e.to_string()),
        };
        let result = match kind {
            0 => postrs_formats::import_postman_v2(&text, &mut self.workspace),
            1 => {
                let yaml = matches!(
                    path.extension().and_then(|e| e.to_str()),
                    Some("yaml" | "yml")
                );
                if yaml {
                    postrs_formats::import_openapi_yaml(&text, &mut self.workspace)
                } else {
                    postrs_formats::import_openapi_json(&text, &mut self.workspace)
                }
            }
            _ => match postrs_formats::import_workspace_json(&text) {
                Ok(mut ws) => {
                    ws.schema_version = 2;
                    let n = ws.requests.len();
                    self.workspace = ws;
                    self.load_workspace_state();
                    self.apply_settings();
                    Ok(n)
                }
                Err(e) => Err(e),
            },
        };
        match result {
            Ok(n) => {
                self.modal = None;
                if let Some(last) = self.workspace.requests.last().map(|r| r.id) {
                    if kind < 2 {
                        self.select(last);
                    }
                }
                self.save(&format!("Imported {n} request(s)"))
            }
            Err(e) => self.fail(format!("Import failed: {e}")),
        }
    }

    fn apply_settings(&mut self) -> bool {
        self.config = pipeline_config(&self.workspace);
        self.queue = RequestQueue::new(self.config.max_concurrent);
        match HttpClient::build(&self.config) {
            Ok(c) => {
                self.client = c;
                true
            }
            Err(_) => false,
        }
    }

    fn kv_list(&mut self, headers: bool) -> Option<Vec<(bool, String, String, String)>> {
        let r = self.req_mut()?;
        Some(if headers {
            r.headers
                .iter()
                .map(|h| {
                    (
                        h.enabled,
                        h.key.clone(),
                        h.value.clone(),
                        h.description.clone(),
                    )
                })
                .collect()
        } else {
            r.params
                .iter()
                .map(|h| {
                    (
                        h.enabled,
                        h.key.clone(),
                        h.value.clone(),
                        h.description.clone(),
                    )
                })
                .collect()
        })
    }

    fn edit_kv(&mut self, headers: bool, f: impl FnOnce(&mut Vec<(bool, String, String, String)>)) {
        let Some(mut list) = self.kv_list(headers) else {
            return;
        };
        f(&mut list);
        let Some(r) = self.req_mut() else { return };
        if headers {
            r.headers = list
                .into_iter()
                .map(|(enabled, key, value, description)| HeaderEntry {
                    enabled,
                    key,
                    value,
                    description,
                })
                .collect();
        } else {
            r.params = list
                .into_iter()
                .map(|(enabled, key, value, description)| ParamEntry {
                    enabled,
                    key,
                    value,
                    description,
                })
                .collect();
            self.url_draft = None;
        }
    }

    /// Builds a request from a cURL command, binding it to a matching or new server.
    fn curl_request(&mut self, raw: &str) -> Result<(ApiRequest, String), String> {
        let url = curl_url(raw)
            .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
            .ok_or("No http(s) URL found in the cURL command")?;
        let mut r = parse_curl(raw).map_err(|e| e.to_string())?;
        let after_scheme = url.find("://").map(|i| i + 3).unwrap_or(0);
        let host_end = url[after_scheme..]
            .find(['/', '?', '#'])
            .map(|i| i + after_scheme)
            .unwrap_or(url.len());
        let origin = url[..host_end].to_string();
        let host = url[after_scheme..host_end].to_string();
        r.name = format!("cURL {host}");
        let existing = base_urls(&self.workspace, self.env())
            .into_iter()
            .find(|c| c.label.trim_end_matches('/') == origin);
        match existing {
            Some(c) => r.base_url_key = c.value,
            None => {
                if let Some(env) = self.env().map(|e| e.id) {
                    let mut server = Server::new(host.clone());
                    server.set_url(env, origin);
                    r.base_url_key = server.key.clone();
                    self.add_server(server);
                }
            }
        }
        Ok((r, host))
    }

    /// Fills the open request from a cURL command pasted into the URL input.
    fn paste_curl(&mut self, raw: &str) -> Task<Message> {
        let (c, host) = match self.curl_request(raw) {
            Ok(v) => v,
            Err(e) => return self.fail(e),
        };
        let Some(r) = self.req_mut() else {
            return Task::none();
        };
        if r.name.trim().is_empty() || r.name == "New Request" {
            r.name = c.name;
        }
        r.method = c.method;
        r.path = c.path;
        r.base_url_key = c.base_url_key;
        r.params = c.params;
        r.headers = c.headers;
        r.body = c.body;
        r.auth = c.auth;
        self.sync_editors();
        self.notify(format!("Imported cURL for {host}"))
    }

    // ---------- update ----------

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Mode(m) => {
                if self.mode == AppMode::Settings && m != AppMode::Settings && self.dirty {
                    self.apply_settings();
                }
                self.mode = m;
            }
            Message::Shortcut(sc) => {
                if self.menu.take().is_some() && matches!(sc, Shortcut::Escape) {
                    return Task::none();
                }
                match sc {
                    Shortcut::Send if self.mode == AppMode::Apis => return self.send(),
                    Shortcut::Send => {}
                    Shortcut::Save if self.mode == AppMode::Settings => {
                        return self.update(Message::SaveSettings)
                    }
                    Shortcut::Save => return self.save("Workspace saved"),
                    Shortcut::New => return self.update(Message::NewRequest),
                    Shortcut::Close => {
                        if let Some(id) = self.active {
                            self.close_tab(id);
                        }
                    }
                    Shortcut::Escape => {
                        self.modal = None;
                        self.renaming = None;
                        self.add_steps = false;
                        self.selected_step = None;
                    }
                }
            }
            Message::Env(i) => {
                self.env_index = i;
                self.workspace.settings.active_environment_id = self.env().map(|e| e.id);
                self.dirty = true;
            }
            Message::Exit(id) => {
                if let Some(r) = self.running.take() {
                    r.cancel.cancel();
                    if let Some(c) = self.cases.iter_mut().find(|c| c.id == r.case_id) {
                        c.status_label = "IDLE".into();
                    }
                }
                let _ = self.persist();
                return iced::window::close(id);
            }
            Message::ManageEnv => {
                self.mode = AppMode::Settings;
                return self.update(Message::Section(SettingsSection::Environments));
            }
            Message::ManageServers => {
                self.mode = AppMode::Settings;
                return self.update(Message::Section(SettingsSection::Servers));
            }
            Message::Save => return self.save("Workspace saved"),
            Message::Copy(s) => {
                return Task::batch([
                    iced::clipboard::write(s),
                    self.notify("Copied to clipboard"),
                ])
            }
            Message::OpenModal(m) => self.modal = Some(m),
            Message::CloseModal => self.modal = None,
            Message::DismissToast(id) => {
                if self.toast.as_ref().is_some_and(|t| t.0 == id) {
                    self.toast = None;
                }
            }
            Message::Editor(which, action) => {
                let edit = action.is_edit();
                let ed = match which {
                    Editor::Body => &mut self.body_ed,
                    Editor::Pre => &mut self.pre_ed,
                    Editor::Post => &mut self.post_ed,
                    Editor::Schema => &mut self.schema_ed,
                    Editor::Scratch => &mut self.scratch_ed,
                    Editor::Curl => &mut self.curl_ed,
                    Editor::Response => {
                        if !edit {
                            self.response_ed.perform(action);
                        }
                        return Task::none();
                    }
                };
                ed.perform(action);
                if !edit {
                    return Task::none();
                }
                let t = editor_text(ed);
                match which {
                    Editor::Scratch => {
                        self.workspace.scratch_pad = t;
                        self.dirty = true;
                    }
                    Editor::Curl | Editor::Response => {}
                    _ => {
                        if let Some(r) = self.req_mut() {
                            match which {
                                Editor::Body => {
                                    if r.body.kind == BodyKind::None && !t.is_empty() {
                                        r.body.kind = BodyKind::Json;
                                    }
                                    r.body.content = t;
                                }
                                Editor::Pre => r.pre_request_script = t,
                                Editor::Post => r.post_response_script = t,
                                _ => r.response_schema = t,
                            }
                        }
                    }
                }
            }

            Message::Filter(f) => self.filter = f,
            Message::ToggleFolder(id) => {
                if !self.collapsed.remove(&id) {
                    self.collapsed.insert(id);
                }
            }
            Message::NewFolder => {
                let id = Uuid::new_v4();
                self.workspace.folders.push(ApiFolder {
                    id,
                    name: "New Folder".into(),
                    parent_id: None,
                });
                self.renaming = Some(id);
                self.dirty = true;
                return Task::batch([
                    iced::widget::text_input::focus("folder-rename"),
                    iced::widget::text_input::select_all("folder-rename"),
                ]);
            }
            Message::FolderRename(id) => {
                self.renaming = Some(id);
                return iced::widget::text_input::focus("folder-rename");
            }
            Message::FolderName(n) => {
                if let Some(f) = self
                    .renaming
                    .and_then(|id| self.workspace.folders.iter_mut().find(|f| f.id == id))
                {
                    f.name = n;
                    self.dirty = true;
                }
            }
            Message::FinishRename => self.renaming = None,
            Message::DeleteFolder(id) => {
                self.workspace.folders.retain(|f| f.id != id);
                for r in &mut self.workspace.requests {
                    if r.folder_id == Some(id) {
                        r.folder_id = None;
                    }
                }
                self.dirty = true;
                return self.notify("Folder removed; its requests were kept");
            }
            Message::NewRequest => {
                self.mode = AppMode::Apis;
                let folder = self.req().and_then(|r| r.folder_id);
                let mut r = ApiRequest::new("New Request");
                r.folder_id = folder;
                let id = r.id;
                self.workspace.requests.push(r);
                self.dirty = true;
                self.select(id);
                return iced::widget::text_input::focus("url-input");
            }
            Message::SelectRequest(id) => self.select(id),
            Message::DeleteRequest(id) => {
                if let Some(Outcome::Pending(_, h)) = self.outcomes.remove(&id) {
                    h.abort();
                }
                self.workspace.requests.retain(|r| r.id != id);
                self.close_tab(id);
                self.dirty = true;
                return self.notify("Request deleted");
            }
            Message::MoveRequest(f) => {
                if let Some(r) = self.req_mut() {
                    r.folder_id = f;
                }
            }
            Message::CloseTab(id) => self.close_tab(id),

            Message::RequestPanel(p) => self.panel = p,
            Message::RequestName(n) => {
                if let Some(r) = self.req_mut() {
                    r.name = n;
                }
            }
            Message::Method(m) => {
                if let Some(r) = self.req_mut() {
                    r.method = m;
                }
            }
            Message::BaseUrl(k) => {
                if let Some(r) = self.req_mut() {
                    r.base_url_key = k;
                }
            }
            Message::Path(p) => {
                if let Some(r) = self.req_mut() {
                    query::apply_url(r, &p);
                    let draft = query::UrlDraft::new(r, p);
                    self.url_draft = Some(draft);
                }
            }
            Message::PasteUrl(text) => {
                let Some(id) = self.active else {
                    return Task::none();
                };
                if !text.to_ascii_lowercase().contains("curl") {
                    return self.update(Message::Path(text));
                }
                // The input strips newlines, so parse the original clipboard text.
                return iced::clipboard::read()
                    .map(move |clip| Message::PastedUrl(id, text.clone(), clip));
            }
            Message::PastedUrl(id, text, clip) => {
                if self.active != Some(id) {
                    return Task::none();
                }
                return match clip {
                    Some(c) if is_curl(&c) => self.paste_curl(&c),
                    _ => self.update(Message::Path(text)),
                };
            }
            Message::KvAdd(h) => self.edit_kv(h, |l| {
                l.push((true, String::new(), String::new(), String::new()))
            }),
            Message::KvEdit(h, i, field, v) => self.edit_kv(h, |l| {
                if let Some(e) = l.get_mut(i) {
                    match field {
                        KvField::Key => e.1 = v,
                        KvField::Value => e.2 = v,
                        KvField::Description => e.3 = v,
                    }
                }
            }),
            Message::KvToggle(h, i, on) => self.edit_kv(h, |l| {
                if let Some(e) = l.get_mut(i) {
                    e.0 = on;
                }
            }),
            Message::KvToggleAll(h, on) => self.edit_kv(h, |l| l.iter_mut().for_each(|e| e.0 = on)),
            Message::KvDelete(h, i) => self.edit_kv(h, |l| {
                if i < l.len() {
                    l.remove(i);
                }
            }),
            Message::BodyKind(k) => {
                if let Some(r) = self.req_mut() {
                    r.body.kind = k;
                }
            }
            Message::FormatBody => {
                let raw = editor_text(&self.body_ed);
                if serde_json::from_str::<serde_json::Value>(&raw).is_err() {
                    return self.fail("Body is not valid JSON");
                }
                let p = pretty_json(&raw);
                self.body_ed = content(&p);
                if let Some(r) = self.req_mut() {
                    r.body.content = p;
                }
            }
            Message::AuthType(t) => {
                if let Some(r) = self.req_mut() {
                    r.auth.auth_type = t;
                    if t == AuthType::Bearer && r.auth.bearer_token.is_empty() {
                        r.auth.bearer_token = "{{PB_API_TOKEN}}".into();
                    }
                    if t == AuthType::ApiKey && r.auth.api_key_name.is_empty() {
                        r.auth.api_key_name = "X-API-Key".into();
                        r.auth.api_key_in_header = true;
                    }
                }
            }
            Message::AuthField(f, v) => {
                if let Some(r) = self.req_mut() {
                    let a = &mut r.auth;
                    *match f {
                        0 => &mut a.bearer_token,
                        1 => &mut a.basic_username,
                        2 => &mut a.basic_password,
                        3 => &mut a.api_key_name,
                        4 => &mut a.api_key_value,
                        5 => &mut a.cookie_name,
                        _ => &mut a.cookie_value,
                    } = v;
                }
            }
            Message::AuthKeyInHeader(b) => {
                if let Some(r) = self.req_mut() {
                    r.auth.api_key_in_header = b;
                }
            }
            Message::Description(d) => {
                if let Some(r) = self.req_mut() {
                    r.description = d;
                }
            }
            Message::Snapshot => {
                if let Some(r) = self.req() {
                    let snap = postrs_formats::snapshot_request(r);
                    let label = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
                    let res = self
                        .store
                        .save_api_version(self.workspace.id, r.id, &label, &snap);
                    return match res {
                        Ok(()) => self.notify("Version snapshot saved"),
                        Err(e) => self.fail(e.to_string()),
                    };
                }
            }

            Message::Send => return self.send(),
            Message::Cancel(id) => {
                if let Some(Outcome::Pending(_, h)) = self.outcomes.remove(&id) {
                    h.abort();
                    self.outcomes
                        .insert(id, Outcome::Failed("Request cancelled".into()));
                }
            }
            Message::Finished(id, token, result) => {
                if !matches!(self.outcomes.get(&id), Some(Outcome::Pending(t, _)) if *t == token) {
                    return Task::none();
                }
                let outcome = match result {
                    Ok(mut exec) => {
                        if let Some(r) = self.by_id(id) {
                            if !r.response_schema.trim().is_empty() {
                                let v = postrs_testing::validate_json(
                                    &r.response_schema,
                                    &exec.body_text,
                                );
                                let name = match v.errors.first() {
                                    Some(e) => format!("Schema: {e}"),
                                    None => "Schema valid".into(),
                                };
                                exec.test_results.push((name, v.valid));
                            }
                        }
                        Outcome::Done(exec)
                    }
                    Err(e) => Outcome::Failed(e),
                };
                let persist = self.record_history(id, &outcome);
                self.outcomes.insert(id, outcome);
                if self.active == Some(id) {
                    self.response_cache = None;
                    self.sync_response();
                }
                return persist;
            }
            Message::ResponseView(v) => {
                self.response_view = v;
                self.sync_response();
            }
            Message::QuickLoad => {
                if let Some(r) = self.req().cloned() {
                    let existing = self.cases.iter().position(|c| {
                        c.steps.len() == 1
                            && matches!(&c.steps[0].kind, StepKind::ApiCall { request } if request.id == r.id)
                    });
                    let step =
                        seed::step(&r.name.clone(), StepKind::ApiCall { request: r.clone() });
                    let i = match existing {
                        Some(i) => {
                            self.cases[i].steps = vec![step];
                            i
                        }
                        None => {
                            let mut c = LoadCase::new(format!("Load {}", r.name));
                            c.folder = "Quick Tests".into();
                            c.profile = ProfilePreset::Smoke.defaults();
                            c.steps.push(step);
                            self.cases.push(c);
                            self.dirty = true;
                            self.cases.len() - 1
                        }
                    };
                    self.select_case(i);
                    self.mode = AppMode::LoadTest;
                    self.load_panel = LoadPanel::Report;
                }
            }

            Message::ImportCurl => {
                let raw = editor_text(&self.curl_ed);
                match self.curl_request(&raw) {
                    Ok((r, host)) => {
                        let id = r.id;
                        self.workspace.requests.push(r);
                        self.dirty = true;
                        self.curl_ed = content("");
                        self.modal = None;
                        self.select(id);
                        return self.notify(format!("Imported cURL for {host}"));
                    }
                    Err(e) => return self.fail(e),
                }
            }
            Message::ImportFile(k) => return self.import_file(k),
            Message::ExportWorkspace => {
                let _ = self.persist();
                return self.export_file(
                    &format!("{}.json", self.workspace.settings.name),
                    "json",
                    export_workspace_json(&self.workspace).unwrap_or_default(),
                );
            }
            Message::ExportDocs => {
                return self.export_file(
                    &format!("{}-docs.md", self.workspace.settings.name),
                    "md",
                    postrs_docs::share_docs_markdown(&self.workspace.requests),
                );
            }

            Message::CaseFilter(f) => self.case_filter = f,
            Message::ToggleCaseFolder(f) => {
                if !self.collapsed_cases.remove(&f) {
                    self.collapsed_cases.insert(f);
                }
            }
            Message::SelectCase(i) => self.select_case(i),
            Message::NewCase => {
                let mut c = LoadCase::new(format!("TC-{:02} New Case", self.cases.len() + 1));
                c.folder = self.case().map(|c| c.folder.clone()).unwrap_or_default();
                self.cases.push(c);
                self.dirty = true;
                self.select_case(self.cases.len() - 1);
                self.load_panel = LoadPanel::Steps;
                self.add_steps = true;
            }
            Message::CaseName(n) => {
                if let Some(c) = self.case_mut() {
                    let old = std::mem::replace(&mut c.name, n.clone());
                    if let Some(r) = self.reports.remove(&old) {
                        self.reports.insert(n, r);
                    }
                }
            }
            Message::DeleteCase => {
                if self.case_index < self.cases.len() {
                    self.cases.remove(self.case_index);
                    self.dirty = true;
                    self.select_case(self.case_index);
                    return self.notify("Test case deleted");
                }
            }
            Message::LoadPanel(p) => self.load_panel = p,
            Message::LoadReportTab(t) => self.load_report_tab = t,
            Message::Preset(p) => {
                if let Some(c) = self.case_mut() {
                    c.profile = p.defaults();
                }
                self.sync_profile();
            }
            Message::Vus(v) => {
                if let Ok(n) = v.trim().parse::<u32>() {
                    if let Some(c) = self.case_mut() {
                        c.profile.virtual_users = n.max(1);
                    }
                }
                self.buffers.vus = v;
            }
            Message::Duration(v) => {
                if let Some(n) = parse_duration(&v) {
                    if let Some(c) = self.case_mut() {
                        c.profile.duration_secs = n.max(1);
                    }
                }
                self.buffers.duration = v;
            }
            Message::Ramp(v) => {
                if let Some(n) = parse_duration(&v) {
                    if let Some(c) = self.case_mut() {
                        c.profile.ramp_up_secs = n;
                    }
                }
                self.buffers.ramp = v;
            }
            Message::Sla(v) => {
                if let Ok(n) = v.trim().parse::<u64>() {
                    if let Some(c) = self.case_mut() {
                        c.profile.sla_p95_ms = n.max(1);
                    }
                }
                self.buffers.sla = v;
            }
            Message::LoadBaseUrl(k) => {
                if let Some(c) = self.case_mut() {
                    set_base(&mut c.steps, &k);
                }
            }
            Message::ToggleStep(i) => {
                if let Some(s) = self.step_mut(i) {
                    s.enabled = !s.enabled;
                }
            }
            Message::SelectStep(i) => {
                let next = if i == self.selected_step { None } else { i };
                self.select_step(next);
            }
            Message::StepValue(v) => {
                self.buffers.step = v.clone();
                if let Some(s) = self.selected_step.and_then(|i| self.step_mut(i)) {
                    match &mut s.kind {
                        StepKind::ApiCall { request } => request.path = v,
                        StepKind::Loop { count, .. } => {
                            if let Ok(n) = v.trim().parse() {
                                *count = n;
                            }
                        }
                        StepKind::Wait { millis } | StepKind::Delay { millis } => {
                            if let Ok(n) = v.trim().parse() {
                                *millis = n;
                            }
                        }
                        StepKind::Assert { expr } | StepKind::Condition { expr, .. } => *expr = v,
                        StepKind::Script { source } => *source = v,
                        StepKind::Extract { var_name, .. } => *var_name = v,
                        _ => {}
                    }
                }
            }
            Message::StepValue2(v) => {
                self.buffers.step2 = v.clone();
                if let Some(s) = self.selected_step.and_then(|i| self.step_mut(i)) {
                    match &mut s.kind {
                        StepKind::Loop { child_steps, .. }
                        | StepKind::ForEach { child_steps, .. } => {
                            if let Some(FlowStep {
                                kind: StepKind::ApiCall { request },
                                ..
                            }) = child_steps.first_mut()
                            {
                                request.path = v;
                            }
                        }
                        StepKind::Extract { json_path, .. } => *json_path = v,
                        _ => {}
                    }
                }
            }
            Message::StepMethod(m) => {
                if let Some(s) = self.selected_step.and_then(|i| self.step_mut(i)) {
                    if let StepKind::ApiCall { request } = &mut s.kind {
                        request.method = m;
                    }
                }
            }
            Message::StepLoop(i) => {
                let dataset = self
                    .case()
                    .and_then(|c| c.data_sets.first())
                    .map(|d| d.name.clone());
                if let Some(s) = self.step_mut(i) {
                    let kind = std::mem::replace(&mut s.kind, StepKind::Wait { millis: 0 });
                    s.kind = match kind {
                        StepKind::ApiCall { request } => {
                            let child = seed::step(&s.label, StepKind::ApiCall { request });
                            match dataset {
                                Some(data_set_name) => StepKind::ForEach {
                                    data_set_name,
                                    child_steps: vec![child],
                                },
                                None => StepKind::Loop {
                                    count: 3,
                                    child_steps: vec![child],
                                },
                            }
                        }
                        StepKind::ForEach { child_steps, .. } => StepKind::Loop {
                            count: 3,
                            child_steps,
                        },
                        StepKind::Loop {
                            mut child_steps, ..
                        } if child_steps.len() == 1 => child_steps.remove(0).kind,
                        other => other,
                    };
                }
                if self.selected_step == Some(i) {
                    self.select_step(Some(i));
                }
            }
            Message::MoveStep(i, dir) => {
                let j = i as i64 + dir as i64;
                if let Some(c) = self.case_mut() {
                    if j >= 0 && (j as usize) < c.steps.len() {
                        c.steps.swap(i, j as usize);
                        if self.selected_step == Some(i) {
                            self.selected_step = Some(j as usize);
                        }
                    }
                }
            }
            Message::DeleteStep(i) => {
                if let Some(c) = self.case_mut() {
                    if i < c.steps.len() {
                        c.steps.remove(i);
                    }
                }
                self.selected_step = None;
            }
            Message::DragStart(i) => self.dragging = Some(i),
            Message::DragOver(i) => {
                if let Some(from) = self.dragging {
                    if from != i {
                        if let Some(c) = self.case_mut() {
                            if from < c.steps.len() && i < c.steps.len() {
                                let s = c.steps.remove(from);
                                c.steps.insert(i, s);
                            }
                        }
                        self.dragging = Some(i);
                        self.selected_step = None;
                    }
                }
            }
            Message::DragEnd => self.dragging = None,
            Message::ToggleAddSteps => {
                self.add_steps = !self.add_steps;
                self.add_picker = None;
            }
            Message::AddStep(t) => {
                let req = self.sample_request();
                let child = seed::step(
                    &req.name.clone(),
                    StepKind::ApiCall {
                        request: req.clone(),
                    },
                );
                let dataset = self
                    .case()
                    .and_then(|c| c.data_sets.first())
                    .map(|d| d.name.clone());
                let (label, kind) = match t {
                    StepTemplate::Http | StepTemplate::CaseRef => {
                        self.add_picker = if self.add_picker == Some(t) {
                            None
                        } else {
                            Some(t)
                        };
                        return Task::none();
                    }
                    StepTemplate::Condition => (
                        "Condition",
                        StepKind::Condition {
                            expr: "status == 200".into(),
                            then_steps: vec![child],
                            else_steps: Vec::new(),
                        },
                    ),
                    StepTemplate::Loop => (
                        "Loop",
                        match dataset {
                            Some(data_set_name) => StepKind::ForEach {
                                data_set_name,
                                child_steps: vec![child],
                            },
                            None => StepKind::Loop {
                                count: 3,
                                child_steps: vec![child],
                            },
                        },
                    ),
                    StepTemplate::Subproc => ("Subproc", StepKind::Group { steps: vec![child] }),
                    StepTemplate::Wait => ("Wait", StepKind::Wait { millis: 250 }),
                    StepTemplate::Assert => (
                        "Assert",
                        StepKind::Assert {
                            expr: "status == 200".into(),
                        },
                    ),
                    StepTemplate::Script => (
                        "Script",
                        StepKind::Script {
                            source: "set_env(\"run_id\", env(\"vu\"))".into(),
                        },
                    ),
                    StepTemplate::Extract => (
                        "Extract",
                        StepKind::Extract {
                            var_name: "value".into(),
                            json_path: "$.id".into(),
                        },
                    ),
                };
                self.push_step(seed::step(label, kind));
            }
            Message::AddRequestStep(i) => {
                if let Some(r) = self.workspace.requests.get(i).cloned() {
                    let name = r.name.clone();
                    self.push_step(seed::step(&name, StepKind::ApiCall { request: r }));
                }
            }
            Message::AddCaseRef(i) => {
                if let Some(c) = self.cases.get(i) {
                    let s = seed::step(&c.name.clone(), StepKind::CaseRef { case_id: c.id });
                    self.push_step(s);
                }
            }
            Message::ImportData => {
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("Datasets", &["csv", "json", "xml"])
                    .pick_file()
                else {
                    return Task::none();
                };
                let p = path.display().to_string();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("csv")
                    .to_lowercase();
                let source = match ext.as_str() {
                    "json" => DataSource::JsonFile { path: p },
                    "xml" => DataSource::XmlFile { path: p },
                    _ => DataSource::CsvFile { path: p },
                };
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "data".into());
                let ds = DataSet {
                    name: name.clone(),
                    source,
                    loop_mode: self
                        .case()
                        .and_then(|c| c.data_sets.first())
                        .map(|d| d.loop_mode)
                        .unwrap_or_default(),
                };
                match ds.load_rows() {
                    Ok(rows) if !rows.is_empty() => {
                        let n = rows.len();
                        if let Some(c) = self.case_mut() {
                            let old = c.data_sets.first().map(|d| d.name.clone());
                            c.data_sets = vec![ds];
                            for s in &mut c.steps {
                                if let StepKind::ForEach { data_set_name, .. } = &mut s.kind {
                                    if Some(data_set_name.clone()) == old {
                                        *data_set_name = name.clone();
                                    }
                                }
                            }
                        }
                        self.data_preview = rows;
                        self.data_cols = self.data_columns();
                        return self.notify(format!("Loaded {n} rows from {name}"));
                    }
                    Ok(_) => return self.fail("The dataset has no rows"),
                    Err(e) => return self.fail(format!("Could not read dataset: {e}")),
                }
            }
            Message::RemoveData => {
                if let Some(c) = self.case_mut() {
                    c.data_sets.clear();
                    unbind(&mut c.steps);
                }
                self.data_preview.clear();
            }
            Message::LoopMode(m) => {
                if let Some(d) = self.case_mut().and_then(|c| c.data_sets.first_mut()) {
                    d.loop_mode = m;
                }
            }
            Message::RunLoad => {
                if self.running.is_some() {
                    return Task::none();
                }
                let Some(case) = self.case().map(|c| c.resolved(&self.cases)) else {
                    return Task::none();
                };
                if !case.steps.iter().any(|s| s.enabled) {
                    return self.fail("Enable at least one step before running");
                }
                let _ = self.persist();
                let engine = Arc::new(LoadEngine::new(self.client.clone(), self.config.clone()));
                let cancel = CancellationToken::new();
                let id = case.id;
                self.running = Some(Running {
                    case_id: id,
                    cancel: cancel.clone(),
                    monitor: engine.monitor.clone(),
                    started: Instant::now(),
                    started_at: chrono::Utc::now(),
                    duration: case.profile.duration_secs,
                    vus: case.profile.virtual_users,
                });
                self.load_report_tab = LoadReportTab::Overview;
                if let Some(c) = self.cases.get_mut(self.case_index) {
                    c.status_label = "RUN".into();
                }
                self.load_panel = LoadPanel::Report;
                self.sync_profile();
                let ctx = self.ctx();
                let settings = self.workspace.settings.clone();
                return Task::perform(
                    async move {
                        let mut handle = engine.run_case_with_token(case, ctx, settings, cancel);
                        handle.report_rx.recv().await.unwrap_or_default()
                    },
                    move |r| Message::LoadFinished(id, r),
                );
            }
            Message::StopLoad => {
                if let Some(r) = &self.running {
                    r.cancel.cancel();
                }
            }
            Message::Tick => {}
            Message::LoadFinished(id, report) => {
                self.running = None;
                self.load_report_tab = LoadReportTab::Overview;
                let name = self
                    .cases
                    .iter_mut()
                    .find(|c| c.id == id)
                    .map(|c| {
                        c.status_label = if report.passed_sla { "PASS" } else { "FAIL" }.into();
                        c.name.clone()
                    })
                    .unwrap_or_else(|| report.case_name.clone());
                let json = serde_json::to_string(&report).unwrap_or_default();
                let _ = self.store.save_load_run(self.workspace.id, &name, &json);
                self.reports.insert(name, report);
                let _ = self.persist();
            }

            Message::Section(s) => {
                self.section = s;
                return scrollable::scroll_to(
                    scrollable::Id::new("settings"),
                    scrollable::AbsoluteOffset { x: 0.0, y: 0.0 },
                );
            }
            Message::WorkspaceName(n) => {
                self.workspace.settings.name = n;
                self.dirty = true;
            }
            Message::Timeout(v) => {
                if let Ok(n) = v.trim().parse::<u64>() {
                    self.workspace.settings.request_timeout_ms = n.max(1);
                    self.dirty = true;
                }
                self.buffers.timeout = v;
            }
            Message::Concurrency(v) => {
                if let Ok(n) = v.trim().parse::<usize>() {
                    self.workspace.settings.max_concurrent_requests = n.max(1);
                    self.dirty = true;
                }
                self.buffers.concurrency = v;
            }
            Message::Proxy(v) => {
                self.workspace.settings.proxy_url = v;
                self.dirty = true;
            }
            Message::Setting(i) => {
                let s = &mut self.workspace.settings;
                let flag = match i {
                    0 => &mut s.follow_redirects,
                    1 => &mut s.cookie_jar_enabled,
                    2 => &mut s.verify_ssl,
                    _ => &mut s.default_cache_enabled,
                };
                *flag = !*flag;
                self.dirty = true;
            }
            Message::SaveSettings => {
                self.buffers.timeout = self.workspace.settings.request_timeout_ms.to_string();
                self.buffers.concurrency =
                    self.workspace.settings.max_concurrent_requests.to_string();
                if !self.apply_settings() {
                    return self.fail("Invalid proxy URL");
                }
                return self.save("Settings saved");
            }
            Message::ClearCache => {
                self.modal = None;
                self.workspace.scratch_pad.clear();
                self.scratch_ed = content("");
                self.cache = ResponseCache::new(self.config.cache_ttl_secs);
                self.outcomes
                    .retain(|_, o| matches!(o, Outcome::Pending(..)));
                self.sync_response();
                for c in &mut self.cases {
                    c.data_sets
                        .retain(|d| !matches!(d.source, DataSource::Inline { .. }));
                    if c.data_sets.is_empty() {
                        unbind(&mut c.steps);
                    }
                }
                self.sync_data();
                let _ = self.store.clear_history(self.workspace.id);
                self.forget_history();
                return self.save("Workspace cache cleared");
            }
            Message::AddEnv => {
                let e = Environment::new(format!(
                    "Environment {}",
                    self.workspace.environments.len() + 1
                ));
                let default = self.workspace.default_server().map(|s| s.key.clone());
                if let Some(s) = self
                    .workspace
                    .servers
                    .iter_mut()
                    .find(|s| Some(&s.key) == default.as_ref())
                {
                    s.set_url(e.id, "http://localhost:8080");
                }
                self.workspace.environments.push(e);
                let i = self.workspace.environments.len() - 1;
                return self.update(Message::Env(i));
            }
            Message::EnvName(n) => {
                if let Some(e) = self.workspace.environments.get_mut(self.env_index) {
                    e.name = n;
                    self.dirty = true;
                }
            }
            Message::DeleteEnv => {
                if self.workspace.environments.len() > 1 {
                    let gone = self.workspace.environments.remove(self.env_index);
                    for s in &mut self.workspace.servers {
                        s.urls.remove(&gone.id);
                    }
                    return self.update(Message::Env(0));
                }
            }
            Message::AddVar => {
                if let Some(e) = self.workspace.environments.get_mut(self.env_index) {
                    e.variables.push(Variable {
                        key: String::new(),
                        value: String::new(),
                        secret: false,
                    });
                    self.dirty = true;
                }
            }
            Message::EditVar(i, is_key, v) => {
                if let Some(var) = self
                    .workspace
                    .environments
                    .get_mut(self.env_index)
                    .and_then(|e| e.variables.get_mut(i))
                {
                    if is_key {
                        var.key = v;
                    } else {
                        var.value = v;
                    }
                    self.dirty = true;
                }
            }
            Message::DeleteVar(i) => {
                if let Some(e) = self.workspace.environments.get_mut(self.env_index) {
                    if i < e.variables.len() {
                        e.variables.remove(i);
                        self.dirty = true;
                    }
                }
            }
            Message::ToggleSecret(i) => {
                if let Some(var) = self
                    .workspace
                    .environments
                    .get_mut(self.env_index)
                    .and_then(|e| e.variables.get_mut(i))
                {
                    var.secret = !var.secret;
                    self.dirty = true;
                }
            }
            Message::RevealSecrets => self.reveal_secrets = !self.reveal_secrets,
            Message::Server(m) => return self.update_server(m),

            Message::OpenMenu(t) => self.open_menu(t, false),
            Message::MenuNav(t) => self.open_menu(t, true),
            Message::CloseMenu => self.menu = None,
            Message::MenuPick(m) => {
                self.menu = None;
                return self.update(*m);
            }
            Message::Context(a) => return self.run_context(a),

            Message::Window(c) => return self.window_cmd(c),
            Message::WindowResized => {
                return iced::window::get_oldest()
                    .and_then(|id| iced::window::get_maximized(id).map(Message::Maximized))
            }
            Message::Maximized(m) => self.maximized = m,
            Message::History(m) => return self.update_history(m),
            Message::Noop => {}
        }
        Task::none()
    }

    fn export_file(&mut self, name: &str, ext: &str, data: String) -> Task<Message> {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(name)
            .add_filter(ext, &[ext])
            .save_file()
        else {
            return Task::none();
        };
        match std::fs::write(&path, data) {
            Ok(()) => self.notify(format!("Saved {}", path.display())),
            Err(e) => self.fail(e.to_string()),
        }
    }

    // ---------- shell ----------

    pub fn view(&self) -> El<'_> {
        let content: El<'_> = match self.mode {
            AppMode::Apis => self.view_apis(),
            AppMode::LoadTest => self.view_load(),
            AppMode::Settings => self.view_settings(),
        };
        let shell = column![
            self.view_header(),
            row![self.view_rail(), content].height(Length::Fill),
        ];

        let mut layers = stack![container(shell)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(fill(SURFACE))];
        if let Some(m) = self.modal {
            layers = layers.push(self.view_modal(m));
        }
        if let Some((_, msg, error)) = &self.toast {
            let (bg, ic) = if *error {
                (PRIMARY, Ic::XCircle)
            } else {
                (ON_SURFACE, Ic::CheckCircle)
            };
            layers = layers.push(
                container(
                    container(
                        row![
                            icon(ic, 13).color(SURFACE),
                            label(ellipsis(msg, 120)).color(SURFACE)
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .padding([9, 14])
                    .style(pill(bg, 6.0)),
                )
                .align_right(Length::Fill)
                .align_bottom(Length::Fill)
                .padding(20),
            );
        }
        if cfg!(windows) && !self.maximized {
            layers = layers.push(self.view_resize_edges());
        }
        self.with_menu(layers.into())
    }

    fn env_picker(&self) -> El<'_> {
        let (opts, sel) = self.env_choices(false);
        let letter = self
            .env_name()
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        context(
            container(
                row![
                    container(
                        text(letter)
                            .font(MONO_BOLD)
                            .size(11)
                            .color(ON_SECONDARY_CONTAINER)
                    )
                    .center(18)
                    .style(pill(SECONDARY_CONTAINER, 4.0)),
                    pick(opts, sel, |c: Choice<usize>| Message::Env(c.value))
                        .padding([6, 6])
                        .style(select(Color::TRANSPARENT, ON_SURFACE, false)),
                ]
                .align_y(Alignment::Center),
            )
            .padding(iced::Padding::default().left(6))
            .style(card()),
            Target::EnvPicker,
        )
    }

    fn base_picker(&self, key: &str, on: fn(String) -> Message) -> El<'_> {
        let opts = base_urls(&self.workspace, self.env());
        if opts.is_empty() {
            return compact(None, "Set BASE_URL", Btn::Segment, Message::ManageServers).into();
        }
        let sel = selected_base(&self.workspace, &opts, key);
        pick(opts, sel, move |c: Choice<String>| on(c.value))
            .font(MONO)
            .text_size(11)
            .padding([4, 8])
            .style(select(SURFACE_CONTAINER, MUTED, true))
            .into()
    }

    fn env_settings_btn(&self) -> El<'_> {
        icon_btn(
            Ic::Gear,
            Btn::Outline,
            "Manage environments",
            Message::ManageEnv,
        )
    }

    fn view_modal(&self, m: Modal) -> El<'_> {
        let (name, body_el): (&str, El<'_>) = match m {
            Modal::Import => (
                "Import cURL",
                column![
                    body("Paste a cURL command to create a request from it.").color(MUTED),
                    context(editor(&self.curl_ed, "curl -X POST https://api.example.com/v1/items -H 'Content-Type: application/json' -d '{\"name\":\"demo\"}'", |a| Message::Editor(Editor::Curl, a))
                        .height(160), Target::Editor(Editor::Curl)),
                    row![
                        spacer(),
                        action(None, "Cancel", Btn::Outline, Some(Message::CloseModal)),
                        action(Some(Ic::Terminal), "Import", Btn::Primary, Some(Message::ImportCurl)),
                    ]
                    .spacing(8),
                    hline(),
                    strong("Or import a file"),
                    row![
                        compact(Some(Ic::BoxArrowInDown), "Postman v2", Btn::Outline, Message::ImportFile(0)),
                        compact(Some(Ic::BoxArrowInDown), "OpenAPI", Btn::Outline, Message::ImportFile(1)),
                        compact(Some(Ic::BoxArrowInDown), "PulseBench workspace", Btn::Outline, Message::ImportFile(2)),
                    ]
                    .spacing(8),
                ]
                .spacing(12)
                .into(),
            ),
            Modal::Docs => (
                "Share Docs",
                {
                let md = postrs_docs::share_docs_markdown(&self.workspace.requests);
                column![
                    container(vscroll(container(mono(md.clone())).padding(12).width(Length::Fill)).height(360))
                        .style(inset()),
                    row![
                        compact(Some(Ic::Download), "Export workspace JSON", Btn::Outline, Message::ExportWorkspace),
                        spacer(),
                        action(Some(Ic::Copy), "Copy Markdown", Btn::Outline, Some(Message::Copy(md))),
                        action(Some(Ic::Download), "Save .md", Btn::Primary, Some(Message::ExportDocs)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(12)
                .into()
                },
            ),
            Modal::ConfirmClear => (
                "Clear workspace cache?",
                column![
                    body("This removes Scratch Pad notes, cached responses, request history and inline datasets. Your requests and settings stay as they are.").color(MUTED),
                    row![
                        spacer(),
                        action(None, "Cancel", Btn::Outline, Some(Message::CloseModal)),
                        action(Some(Ic::Trash), "Clear Cache", Btn::Primary, Some(Message::ClearCache)),
                    ]
                    .spacing(8),
                ]
                .spacing(16)
                .into(),
            ),
        };
        let dialog = container(
            column![
                row![
                    heading(name),
                    spacer(),
                    mini_btn(Ic::XLg, MUTED, "Close", Message::CloseModal)
                ]
                .align_y(Alignment::Center),
                body_el
            ]
            .spacing(14),
        )
        .width(620)
        .padding(20)
        .style(card());

        opaque(
            mouse_area(
                container(opaque(dialog))
                    .center(Length::Fill)
                    .style(fill(Color::from_rgba8(15, 23, 42, 0.35))),
            )
            .on_press(Message::CloseModal),
        )
    }
}

fn unbind(steps: &mut [FlowStep]) {
    for s in steps {
        if let StepKind::ForEach { child_steps, .. } = &mut s.kind {
            s.kind = StepKind::Loop {
                count: 3,
                child_steps: std::mem::take(child_steps),
            };
        }
    }
}
