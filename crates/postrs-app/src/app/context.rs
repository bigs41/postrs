use std::cell::Cell;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Renderer as _};
use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{overlay, Clipboard, Shell, Widget};
use iced::widget::{column, text_input};
use iced::{event, Event, Point, Rectangle, Size, Vector};
use postrs_core::substitute;

use super::*;

const WIDTH: f32 = 232.0;
const ROW: f32 = 28.0;
const MARGIN: f32 = 6.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Directory,
    Folder(Uuid),
    Request(Uuid),
    MoveRequest(Uuid),
    Tab(Uuid),
    Url,
    Kv(bool, Option<usize>),
    Editor(Editor),
    Response,
    Cases,
    CaseFolder(String),
    Case(usize),
    Steps,
    Step(usize),
    EnvPicker,
    Env(usize),
    Var(usize),
    History(Uuid),
    HistoryList,
    Server(usize),
}

#[derive(Debug, Clone)]
pub enum Action {
    OnRequest(Uuid, Box<Message>),
    OnCase(usize, Box<Message>),
    OnEnv(usize, Box<Message>),
    NewRequestIn(Option<Uuid>),
    RenameRequest(Uuid),
    DuplicateRequest(Uuid),
    MoveRequest(Uuid, Option<Uuid>),
    CopyUrl(Uuid),
    CopyCurl(Uuid),
    AddToCase(Uuid),
    DuplicateFolder(Uuid),
    CollapseFolders(bool),
    CloseOtherTabs(Uuid),
    CloseTabsRight(Uuid),
    CloseAllTabs,
    PasteUrl,
    PastedUrl(Option<String>),
    DuplicateKv(bool, usize),
    Cut(Editor),
    Paste(Editor),
    Pasted(Editor, Option<String>),
    ClearEditor(Editor),
    ClearResponse,
    NewCaseIn(String),
    RenameCase(usize),
    DuplicateCase(usize),
    CollapseCases(bool),
    ShowPalette,
    EditStep(usize),
    DuplicateStep(usize),
    OpenSource(Uuid),
    DuplicateEnv(usize),
    DuplicateVar(usize),
}

pub(super) struct Open {
    target: Target,
    at: Point,
}

pub(super) fn context<'a>(content: impl Into<El<'a>>, target: Target) -> El<'a> {
    mouse_area(content)
        .on_right_press(Message::OpenMenu(target))
        .into()
}

fn act(a: Action) -> Message {
    Message::Context(a)
}

fn on_request(id: Uuid, m: Message) -> Message {
    act(Action::OnRequest(id, Box::new(m)))
}

fn on_case(i: usize, m: Message) -> Message {
    act(Action::OnCase(i, Box::new(m)))
}

fn on_env(i: usize, m: Message) -> Message {
    act(Action::OnEnv(i, Box::new(m)))
}

fn focus_all(id: &'static str) -> Task<Message> {
    Task::batch([text_input::focus(id), text_input::select_all(id)])
}

fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub(super) fn request_url(r: &ApiRequest, ctx: &TemplateContext) -> String {
    let base = ctx
        .vars
        .get(&r.base_url_key)
        .or_else(|| ctx.vars.get("BASE_URL"))
        .cloned()
        .unwrap_or_else(|| "http://localhost".into());
    let path = substitute(&r.path, ctx);
    let mut url = if path.starts_with("http://") || path.starts_with("https://") {
        path
    } else if path.starts_with('/') {
        format!("{}{}", base.trim_end_matches('/'), path)
    } else {
        format!("{}/{}", base.trim_end_matches('/'), path)
    };
    let mut query: Vec<(String, String)> = r
        .params
        .iter()
        .filter(|p| p.enabled && !p.key.is_empty())
        .map(|p| (substitute(&p.key, ctx), substitute(&p.value, ctx)))
        .collect();
    let a = &r.auth;
    if a.auth_type == AuthType::ApiKey && !a.api_key_in_header && !a.api_key_name.is_empty() {
        query.push((a.api_key_name.clone(), substitute(&a.api_key_value, ctx)));
    }
    if !query.is_empty() {
        let qs = query
            .iter()
            .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
            .collect::<Vec<_>>()
            .join("&");
        let frag = url.find('#').map(|i| url.split_off(i)).unwrap_or_default();
        let sep = if url.contains('?') { '&' } else { '?' };
        url = format!("{url}{sep}{qs}{frag}");
    }
    url
}

fn request_curl(r: &ApiRequest, ctx: &TemplateContext) -> String {
    let mut headers: Vec<HeaderEntry> = r
        .headers
        .iter()
        .filter(|h| h.enabled && !h.key.is_empty())
        .map(|h| HeaderEntry {
            enabled: true,
            key: substitute(&h.key, ctx),
            value: substitute(&h.value, ctx),
            description: String::new(),
        })
        .collect();
    let mut auth = r.auth.clone();
    for f in [
        &mut auth.bearer_token,
        &mut auth.basic_username,
        &mut auth.basic_password,
        &mut auth.api_key_value,
        &mut auth.cookie_name,
        &mut auth.cookie_value,
    ] {
        *f = substitute(f, ctx);
    }
    auth.apply_to_headers(&mut headers);
    let mut headers: Vec<(String, String)> =
        headers.into_iter().map(|h| (h.key, h.value)).collect();
    if auth.auth_type == AuthType::Cookie && !auth.cookie_name.is_empty() {
        headers.push((
            "Cookie".into(),
            format!("{}={}", auth.cookie_name, auth.cookie_value),
        ));
    }
    let has_type = headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("content-type"));
    match r.body.kind {
        BodyKind::Json if !has_type => {
            headers.push(("Content-Type".into(), "application/json".into()))
        }
        BodyKind::FormUrlEncoded if !has_type => headers.push((
            "Content-Type".into(),
            "application/x-www-form-urlencoded".into(),
        )),
        _ => {}
    }

    let mut parts = vec![format!(
        "curl -X {} {}",
        r.method.as_str(),
        quote(&request_url(r, ctx))
    )];
    for (k, v) in headers {
        parts.push(format!("-H {}", quote(&format!("{k}: {v}"))));
    }
    if r.body.kind != BodyKind::None && !r.body.content.is_empty() {
        parts.push(format!(
            "--data-raw {}",
            quote(&substitute(&r.body.content, ctx))
        ));
    }
    parts.join(" \\\n  ")
}

fn refresh_step(s: &mut FlowStep) {
    s.id = Uuid::new_v4();
    match &mut s.kind {
        StepKind::Loop { child_steps, .. } | StepKind::ForEach { child_steps, .. } => {
            child_steps.iter_mut().for_each(refresh_step)
        }
        StepKind::Group { steps } => steps.iter_mut().for_each(refresh_step),
        StepKind::Condition {
            then_steps,
            else_steps,
            ..
        } => then_steps
            .iter_mut()
            .chain(else_steps.iter_mut())
            .for_each(refresh_step),
        _ => {}
    }
}

fn copy_of(r: &ApiRequest) -> ApiRequest {
    let mut c = r.clone();
    c.id = Uuid::new_v4();
    c.name = format!("{} copy", r.name);
    c
}

enum Entry {
    Item {
        icon: Ic,
        label: String,
        hint: Option<&'static str>,
        msg: Option<Message>,
        danger: bool,
        submenu: bool,
    },
    Separator,
}

#[derive(Default)]
struct Menu(Vec<Entry>);

impl Menu {
    fn item(&mut self, icon: Ic, label: impl Into<String>, msg: Message) -> &mut Self {
        self.maybe(icon, label, Some(msg))
    }

    fn maybe(&mut self, icon: Ic, label: impl Into<String>, msg: Option<Message>) -> &mut Self {
        self.0.push(Entry::Item {
            icon,
            label: label.into(),
            hint: None,
            msg,
            danger: false,
            submenu: false,
        });
        self
    }

    fn when(&mut self, ok: bool, icon: Ic, label: impl Into<String>, msg: Message) -> &mut Self {
        self.maybe(icon, label, ok.then_some(msg))
    }

    fn hint(&mut self, h: &'static str) -> &mut Self {
        if let Some(Entry::Item { hint, .. }) = self.0.last_mut() {
            *hint = Some(h);
        }
        self
    }

    fn danger(&mut self, icon: Ic, label: impl Into<String>, msg: Option<Message>) -> &mut Self {
        self.maybe(icon, label, msg);
        if let Some(Entry::Item { danger, .. }) = self.0.last_mut() {
            *danger = true;
        }
        self
    }

    fn sub(&mut self, icon: Ic, label: impl Into<String>, target: Target) -> &mut Self {
        self.item(icon, label, Message::OpenMenu(target));
        if let Some(Entry::Item { submenu, .. }) = self.0.last_mut() {
            *submenu = true;
        }
        self
    }

    fn sep(&mut self) -> &mut Self {
        if !matches!(self.0.last(), None | Some(Entry::Separator)) {
            self.0.push(Entry::Separator);
        }
        self
    }
}

impl PulseBenchApp {
    fn editor_of(&self, e: Editor) -> &text_editor::Content {
        match e {
            Editor::Body => &self.body_ed,
            Editor::Pre => &self.pre_ed,
            Editor::Post => &self.post_ed,
            Editor::Schema => &self.schema_ed,
            Editor::Scratch => &self.scratch_ed,
            Editor::Curl => &self.curl_ed,
            Editor::Response => &self.response_ed,
        }
    }

    fn edit(&mut self, e: Editor, a: text_editor::Action) -> Task<Message> {
        self.update(Message::Editor(e, a))
    }

    pub(super) fn open_menu(&mut self, target: Target, keep_position: bool) {
        let at = match &self.menu {
            Some(m) if keep_position => m.at,
            _ => self.cursor.get(),
        };
        self.menu = (!self.menu_entries(&target).1 .0.is_empty()).then_some(Open { target, at });
    }

    pub(super) fn run_context(&mut self, action: Action) -> Task<Message> {
        use text_editor::{Action as A, Edit};
        match action {
            Action::OnRequest(id, m) => {
                self.select(id);
                return self.update(*m);
            }
            Action::OnCase(i, m) => {
                if i != self.case_index {
                    self.select_case(i);
                }
                return self.update(*m);
            }
            Action::OnEnv(i, m) => {
                let _ = self.update(Message::Env(i));
                return self.update(*m);
            }
            Action::NewRequestIn(folder) => {
                self.mode = AppMode::Apis;
                let mut r = ApiRequest::new("New Request");
                r.folder_id = folder;
                if let Some(f) = folder {
                    self.collapsed.remove(&f);
                }
                let id = r.id;
                self.workspace.requests.push(r);
                self.dirty = true;
                self.select(id);
                return text_input::focus("url-input");
            }
            Action::RenameRequest(id) => {
                self.select(id);
                return focus_all("request-name");
            }
            Action::DuplicateRequest(id) => {
                if let Some(i) = self.workspace.requests.iter().position(|r| r.id == id) {
                    let c = copy_of(&self.workspace.requests[i]);
                    let new = c.id;
                    self.workspace.requests.insert(i + 1, c);
                    self.dirty = true;
                    self.select(new);
                }
            }
            Action::MoveRequest(id, folder) => {
                if let Some(r) = self.workspace.requests.iter_mut().find(|r| r.id == id) {
                    r.folder_id = folder;
                    self.dirty = true;
                }
                if let Some(f) = folder {
                    self.collapsed.remove(&f);
                }
            }
            Action::CopyUrl(id) => {
                if let Some(r) = self.by_id(id) {
                    let url = request_url(r, &self.ctx());
                    return self.update(Message::Copy(url));
                }
            }
            Action::CopyCurl(id) => {
                if let Some(r) = self.by_id(id) {
                    let curl = request_curl(r, &self.ctx());
                    return self.update(Message::Copy(curl));
                }
            }
            Action::AddToCase(id) => {
                if let Some(i) = self.workspace.requests.iter().position(|r| r.id == id) {
                    let _ = self.update(Message::AddRequestStep(i));
                    self.mode = AppMode::LoadTest;
                    self.load_panel = LoadPanel::Steps;
                }
            }
            Action::DuplicateFolder(id) => {
                if let Some(i) = self.workspace.folders.iter().position(|f| f.id == id) {
                    let mut f = self.workspace.folders[i].clone();
                    f.id = Uuid::new_v4();
                    f.name = format!("{} copy", f.name);
                    let copies: Vec<ApiRequest> = self
                        .workspace
                        .requests
                        .iter()
                        .filter(|r| r.folder_id == Some(id))
                        .map(|r| ApiRequest {
                            id: Uuid::new_v4(),
                            folder_id: Some(f.id),
                            ..r.clone()
                        })
                        .collect();
                    self.workspace.folders.insert(i + 1, f);
                    self.workspace.requests.extend(copies);
                    self.dirty = true;
                }
            }
            Action::CollapseFolders(all) => {
                self.collapsed = if all {
                    self.workspace.folders.iter().map(|f| f.id).collect()
                } else {
                    HashSet::new()
                };
            }
            Action::CloseOtherTabs(id) => {
                self.tabs.retain(|t| *t == id);
                self.select(id);
            }
            Action::CloseTabsRight(id) => {
                if let Some(i) = self.tabs.iter().position(|t| *t == id) {
                    self.tabs.truncate(i + 1);
                    if self.active.is_some_and(|a| !self.tabs.contains(&a)) {
                        self.select(id);
                    }
                }
            }
            Action::CloseAllTabs => {
                self.tabs.clear();
                self.active = None;
                self.sync_editors();
            }
            Action::PasteUrl => {
                return iced::clipboard::read().map(|s| act(Action::PastedUrl(s)));
            }
            Action::PastedUrl(Some(s)) => {
                let s = s.trim();
                if is_curl(s) {
                    return self.paste_curl(s);
                }
                if !s.is_empty() {
                    return self.update(Message::Path(s.lines().next().unwrap_or(s).into()));
                }
            }
            Action::PastedUrl(None) | Action::Pasted(_, None) => {}
            Action::DuplicateKv(h, i) => self.edit_kv(h, |l| {
                if let Some(e) = l.get(i).cloned() {
                    l.insert(i + 1, e);
                }
            }),
            Action::Cut(e) => {
                if let Some(sel) = self.editor_of(e).selection().filter(|s| !s.is_empty()) {
                    let _ = self.edit(e, A::Edit(Edit::Delete));
                    return self.update(Message::Copy(sel));
                }
            }
            Action::Paste(e) => {
                return iced::clipboard::read().map(move |s| act(Action::Pasted(e, s)));
            }
            Action::Pasted(e, Some(s)) => {
                if !s.is_empty() {
                    let s = s.replace("\r\n", "\n");
                    return self.edit(e, A::Edit(Edit::Paste(Arc::new(s))));
                }
            }
            Action::ClearEditor(e) => {
                let _ = self.edit(e, A::SelectAll);
                return self.edit(e, A::Edit(Edit::Delete));
            }
            Action::ClearResponse => {
                if let Some(id) = self.active {
                    if !matches!(self.outcomes.get(&id), Some(Outcome::Pending(..))) {
                        self.outcomes.remove(&id);
                        self.sync_response();
                    }
                }
            }
            Action::NewCaseIn(folder) => {
                self.collapsed_cases.remove(&folder);
                let _ = self.update(Message::NewCase);
                if let Some(c) = self.case_mut() {
                    c.folder = folder;
                }
            }
            Action::RenameCase(i) => {
                self.select_case(i);
                return focus_all("case-name");
            }
            Action::DuplicateCase(i) => {
                if let Some(src) = self.cases.get(i) {
                    let mut c = src.clone();
                    c.id = Uuid::new_v4();
                    c.name = format!("{} copy", src.name);
                    c.status_label = "IDLE".into();
                    c.steps.iter_mut().for_each(refresh_step);
                    self.cases.insert(i + 1, c);
                    self.dirty = true;
                    self.select_case(i + 1);
                }
            }
            Action::CollapseCases(all) => {
                self.collapsed_cases = if all {
                    self.cases.iter().map(|c| c.folder.clone()).collect()
                } else {
                    HashSet::new()
                };
            }
            Action::ShowPalette => {
                self.load_panel = LoadPanel::Steps;
                self.add_steps = true;
                self.add_picker = None;
            }
            Action::EditStep(i) => self.select_step(Some(i)),
            Action::DuplicateStep(i) => {
                if let Some(c) = self.case_mut() {
                    if let Some(mut s) = c.steps.get(i).cloned() {
                        refresh_step(&mut s);
                        c.steps.insert(i + 1, s);
                        self.select_step(Some(i + 1));
                    }
                }
            }
            Action::OpenSource(id) => {
                self.mode = AppMode::Apis;
                self.select(id);
            }
            Action::DuplicateEnv(i) => {
                if let Some(src) = self.workspace.environments.get(i) {
                    let mut e = src.clone();
                    let from = src.id;
                    e.id = Uuid::new_v4();
                    e.name = format!("{} copy", src.name);
                    for s in &mut self.workspace.servers {
                        if let Some(u) = s.urls.get(&from).cloned() {
                            s.set_url(e.id, u);
                        }
                    }
                    self.workspace.environments.insert(i + 1, e);
                    return self.update(Message::Env(i + 1));
                }
            }
            Action::DuplicateVar(i) => {
                if let Some(e) = self.workspace.environments.get_mut(self.env_index) {
                    if let Some(v) = e.variables.get(i).cloned() {
                        e.variables.insert(i + 1, v);
                        self.dirty = true;
                    }
                }
            }
        }
        Task::none()
    }

    fn menu_entries(&self, target: &Target) -> (String, Menu) {
        let mut m = Menu::default();
        let title = match target {
            Target::Directory => {
                m.item(Ic::PlusLg, "New request", act(Action::NewRequestIn(None)))
                    .hint("Ctrl+N")
                    .item(Ic::FolderPlus, "New folder", Message::NewFolder)
                    .sep()
                    .item(
                        Ic::Terminal,
                        "Import cURL or file",
                        Message::OpenModal(Modal::Import),
                    )
                    .item(Ic::Download, "Export workspace", Message::ExportWorkspace)
                    .item(Ic::Share, "Share docs", Message::OpenModal(Modal::Docs))
                    .sep()
                    .item(
                        Ic::ArrowsAngleExpand,
                        "Expand all folders",
                        act(Action::CollapseFolders(false)),
                    )
                    .item(
                        Ic::ArrowsAngleContract,
                        "Collapse all folders",
                        act(Action::CollapseFolders(true)),
                    );
                "APIs".to_string()
            }
            Target::Folder(id) => {
                let id = *id;
                let Some(f) = self.workspace.folders.iter().find(|f| f.id == id) else {
                    return (String::new(), m);
                };
                let open = !self.collapsed.contains(&id);
                m.item(
                    Ic::PlusLg,
                    "New request here",
                    act(Action::NewRequestIn(Some(id))),
                )
                .item(Ic::Pencil, "Rename", Message::FolderRename(id))
                .item(
                    Ic::Files,
                    "Duplicate folder",
                    act(Action::DuplicateFolder(id)),
                )
                .item(
                    if open {
                        Ic::ArrowsAngleContract
                    } else {
                        Ic::ArrowsAngleExpand
                    },
                    if open { "Collapse" } else { "Expand" },
                    Message::ToggleFolder(id),
                )
                .sep()
                .danger(
                    Ic::FolderX,
                    "Remove folder",
                    Some(Message::DeleteFolder(id)),
                );
                f.name.clone()
            }
            Target::Request(id) => {
                let id = *id;
                let Some(r) = self.by_id(id) else {
                    return (String::new(), m);
                };
                m.item(Ic::BoxArrowUpRight, "Open", Message::SelectRequest(id))
                    .item(Ic::Send, "Send", on_request(id, Message::Send))
                    .item(Ic::Pencil, "Rename", act(Action::RenameRequest(id)))
                    .item(Ic::Files, "Duplicate", act(Action::DuplicateRequest(id)))
                    .sub(Ic::FolderSymlink, "Move to folder", Target::MoveRequest(id))
                    .sep()
                    .item(Ic::Copy, "Copy URL", act(Action::CopyUrl(id)))
                    .item(Ic::Terminal, "Copy as cURL", act(Action::CopyCurl(id)))
                    .sep()
                    .item(
                        Ic::Speedometer,
                        "Load test",
                        on_request(id, Message::QuickLoad),
                    );
                if let Some(c) = self.case() {
                    m.item(
                        Ic::PlusSquare,
                        format!("Add to {}", ellipsis(&c.name, 18)),
                        act(Action::AddToCase(id)),
                    );
                }
                m.sep().danger(
                    Ic::Trash,
                    "Delete request",
                    Some(Message::DeleteRequest(id)),
                );
                r.name.clone()
            }
            Target::MoveRequest(id) => {
                let id = *id;
                let Some(r) = self.by_id(id) else {
                    return (String::new(), m);
                };
                m.item(
                    Ic::ChevronLeft,
                    "Back",
                    Message::OpenMenu(Target::Request(id)),
                )
                .sep();
                let known = r
                    .folder_id
                    .filter(|f| self.workspace.folders.iter().any(|x| x.id == *f));
                let options = std::iter::once((None, "Unfiled".to_string())).chain(
                    self.workspace
                        .folders
                        .iter()
                        .map(|f| (Some(f.id), ellipsis(&f.name, 26))),
                );
                for (f, name) in options {
                    if f == known {
                        m.maybe(Ic::CheckLg, name, None);
                    } else {
                        m.item(Ic::Foldertwo, name, act(Action::MoveRequest(id, f)));
                    }
                }
                "Move to folder".to_string()
            }
            Target::Tab(id) => {
                let id = *id;
                let Some(r) = self.by_id(id) else {
                    return (String::new(), m);
                };
                let pos = self.tabs.iter().position(|t| *t == id).unwrap_or(0);
                m.item(Ic::X, "Close", Message::CloseTab(id))
                    .when(
                        self.tabs.len() > 1,
                        Ic::XSquare,
                        "Close other tabs",
                        act(Action::CloseOtherTabs(id)),
                    )
                    .when(
                        pos + 1 < self.tabs.len(),
                        Ic::ArrowBarRight,
                        "Close tabs to the right",
                        act(Action::CloseTabsRight(id)),
                    )
                    .item(Ic::XCircle, "Close all tabs", act(Action::CloseAllTabs))
                    .sep()
                    .item(Ic::Pencil, "Rename", act(Action::RenameRequest(id)))
                    .item(Ic::Files, "Duplicate", act(Action::DuplicateRequest(id)))
                    .item(Ic::Copy, "Copy URL", act(Action::CopyUrl(id)))
                    .item(Ic::Terminal, "Copy as cURL", act(Action::CopyCurl(id)))
                    .sep()
                    .item(Ic::PlusLg, "New request", Message::NewRequest)
                    .hint("Ctrl+N");
                r.name.clone()
            }
            Target::Url => {
                let Some(r) = self.req() else {
                    return (String::new(), m);
                };
                m.item(Ic::Copy, "Copy full URL", act(Action::CopyUrl(r.id)))
                    .when(
                        !r.path.is_empty(),
                        Ic::Files,
                        "Copy path",
                        Message::Copy(self.url_input(r)),
                    )
                    .item(Ic::Clipboard, "Paste URL or cURL", act(Action::PasteUrl))
                    .item(Ic::Terminal, "Copy as cURL", act(Action::CopyCurl(r.id)))
                    .sep()
                    .when(
                        !r.path.is_empty(),
                        Ic::Eraser,
                        "Clear path",
                        Message::Path(String::new()),
                    );
                "URL".to_string()
            }
            Target::Kv(h, i) => {
                let h = *h;
                let Some(r) = self.req() else {
                    return (String::new(), m);
                };
                let rows: Vec<(bool, &str, &str)> = if h {
                    r.headers
                        .iter()
                        .map(|e| (e.enabled, e.key.as_str(), e.value.as_str()))
                        .collect()
                } else {
                    r.params
                        .iter()
                        .map(|e| (e.enabled, e.key.as_str(), e.value.as_str()))
                        .collect()
                };
                let noun = if h { "header" } else { "parameter" };
                let mut title = if h { "Headers" } else { "Parameters" }.to_string();
                let row = i.and_then(|i| rows.get(i).map(|e| (i, *e)));
                if let Some((i, (on, k, v))) = row {
                    if !k.is_empty() {
                        title = k.to_string();
                    }
                    m.item(
                        if on { Ic::Square } else { Ic::CheckSquare },
                        if on { "Disable" } else { "Enable" },
                        Message::KvToggle(h, i, !on),
                    )
                    .item(Ic::Files, "Duplicate row", act(Action::DuplicateKv(h, i)))
                    .when(
                        !k.is_empty(),
                        Ic::Copy,
                        "Copy name",
                        Message::Copy(k.into()),
                    )
                    .when(
                        !v.is_empty(),
                        Ic::Copy,
                        "Copy value",
                        Message::Copy(v.into()),
                    )
                    .sep();
                }
                m.item(Ic::PlusLg, format!("Add {noun}"), Message::KvAdd(h));
                if !rows.is_empty() {
                    m.item(Ic::ListCheck, "Enable all", Message::KvToggleAll(h, true))
                        .item(Ic::ListUl, "Disable all", Message::KvToggleAll(h, false));
                }
                if let Some((i, _)) = row {
                    m.sep()
                        .danger(Ic::Trash, "Remove row", Some(Message::KvDelete(h, i)));
                }
                title
            }
            Target::Editor(e) => {
                let e = *e;
                let ed = self.editor_of(e);
                let all = editor_text(ed);
                let sel = ed.selection().filter(|s| !s.is_empty());
                m.when(sel.is_some(), Ic::Scissors, "Cut", act(Action::Cut(e)))
                    .hint("Ctrl+X")
                    .maybe(Ic::Copy, "Copy", sel.map(Message::Copy))
                    .hint("Ctrl+C")
                    .item(Ic::Clipboard, "Paste", act(Action::Paste(e)))
                    .hint("Ctrl+V")
                    .sep()
                    .when(
                        !all.is_empty(),
                        Ic::TextareaT,
                        "Select all",
                        Message::Editor(e, text_editor::Action::SelectAll),
                    )
                    .hint("Ctrl+A")
                    .when(
                        !all.is_empty(),
                        Ic::Files,
                        "Copy all",
                        Message::Copy(all.clone()),
                    );
                if e == Editor::Body && self.req().is_some_and(|r| r.body.kind == BodyKind::Json) {
                    m.item(Ic::Braces, "Format JSON", Message::FormatBody);
                }
                m.sep().danger(
                    Ic::Eraser,
                    "Clear",
                    (!all.is_empty()).then(|| act(Action::ClearEditor(e))),
                );
                match e {
                    Editor::Body => "Body",
                    Editor::Pre => "Pre-request script",
                    Editor::Post => "Post-response script",
                    Editor::Schema => "Response schema",
                    Editor::Scratch => "Scratch Pad",
                    Editor::Curl => "cURL",
                    Editor::Response => "Response",
                }
                .to_string()
            }
            Target::Response => {
                let Some(id) = self.active else {
                    return (String::new(), m);
                };
                match self.outcomes.get(&id) {
                    Some(Outcome::Done(resp)) => {
                        if let Some(sel) = self.response_ed.selection().filter(|s| !s.is_empty()) {
                            m.item(Ic::Copy, "Copy selection", Message::Copy(sel))
                                .hint("Ctrl+C");
                        }
                        let headers = resp
                            .headers
                            .iter()
                            .map(|(k, v)| format!("{k}: {v}"))
                            .collect::<Vec<_>>()
                            .join("\n");
                        m.when(
                            !resp.body_text.is_empty(),
                            Ic::Files,
                            "Copy body",
                            Message::Copy(resp.body_text.clone()),
                        )
                        .when(
                            !headers.is_empty(),
                            Ic::ListUl,
                            "Copy headers",
                            Message::Copy(headers),
                        )
                        .item(Ic::Copy, "Copy URL", Message::Copy(resp.url.clone()))
                        .sep();
                        for (v, n) in [
                            (ResponseView::Pretty, "Pretty"),
                            (ResponseView::Raw, "Raw"),
                            (ResponseView::Preview, "Preview"),
                            (ResponseView::Diff, "Diff"),
                        ] {
                            m.item(
                                if self.response_view == v {
                                    Ic::CheckLg
                                } else {
                                    Ic::Eye
                                },
                                n,
                                Message::ResponseView(v),
                            );
                        }
                        m.sep();
                    }
                    Some(Outcome::Failed(err)) => {
                        m.item(Ic::Copy, "Copy error", Message::Copy(err.clone()))
                            .sep();
                    }
                    _ => {}
                }
                if matches!(self.outcomes.get(&id), Some(Outcome::Pending(..))) {
                    m.item(Ic::StopFill, "Cancel request", Message::Cancel(id));
                } else {
                    m.item(Ic::ArrowClockwise, "Send again", Message::Send);
                    if self.outcomes.contains_key(&id) {
                        m.item(Ic::Eraser, "Clear response", act(Action::ClearResponse));
                    }
                }
                "Response".to_string()
            }
            Target::Cases => {
                m.item(Ic::PlusLg, "New test case", Message::NewCase)
                    .sep()
                    .item(
                        Ic::ArrowsAngleExpand,
                        "Expand all",
                        act(Action::CollapseCases(false)),
                    )
                    .item(
                        Ic::ArrowsAngleContract,
                        "Collapse all",
                        act(Action::CollapseCases(true)),
                    )
                    .sep()
                    .item(Ic::Save, "Save workspace", Message::Save)
                    .hint("Ctrl+S");
                "Load Test Cases".to_string()
            }
            Target::CaseFolder(name) => {
                let open = !self.collapsed_cases.contains(name);
                m.item(
                    Ic::PlusLg,
                    "New test case here",
                    act(Action::NewCaseIn(name.clone())),
                )
                .item(
                    if open {
                        Ic::ArrowsAngleContract
                    } else {
                        Ic::ArrowsAngleExpand
                    },
                    if open { "Collapse" } else { "Expand" },
                    Message::ToggleCaseFolder(name.clone()),
                );
                if name.is_empty() {
                    "Ungrouped".into()
                } else {
                    name.clone()
                }
            }
            Target::Case(i) => {
                let i = *i;
                let Some(c) = self.cases.get(i) else {
                    return (String::new(), m);
                };
                let running = self.running.as_ref().is_some_and(|r| r.case_id == c.id);
                if running {
                    m.item(Ic::StopFill, "Stop load test", Message::StopLoad);
                } else {
                    m.when(
                        self.running.is_none(),
                        Ic::PlayFill,
                        "Run load test",
                        on_case(i, Message::RunLoad),
                    );
                }
                m.sep()
                    .item(Ic::Pencil, "Rename", act(Action::RenameCase(i)))
                    .item(Ic::Files, "Duplicate", act(Action::DuplicateCase(i)))
                    .sep()
                    .item(
                        Ic::ListUl,
                        "Edit steps",
                        on_case(i, Message::LoadPanel(LoadPanel::Steps)),
                    )
                    .item(
                        Ic::Database,
                        "Test data",
                        on_case(i, Message::LoadPanel(LoadPanel::TestData)),
                    )
                    .item(
                        Ic::GraphUp,
                        "View report",
                        on_case(i, Message::LoadPanel(LoadPanel::Report)),
                    )
                    .item(
                        Ic::Terminal,
                        "CI/CD command",
                        on_case(i, Message::LoadPanel(LoadPanel::Cicd)),
                    )
                    .sep()
                    .danger(
                        Ic::Trash,
                        "Delete test case",
                        (!running).then(|| on_case(i, Message::DeleteCase)),
                    );
                c.name.clone()
            }
            Target::Steps => {
                m.item(Ic::PlusLg, "Add steps", act(Action::ShowPalette));
                "Steps".to_string()
            }
            Target::Step(i) => {
                let i = *i;
                let Some(c) = self.case() else {
                    return (String::new(), m);
                };
                let Some(s) = c.steps.get(i) else {
                    return (String::new(), m);
                };
                if self.view_step_editor(s).is_some() {
                    m.item(Ic::Pencil, "Edit", act(Action::EditStep(i)));
                }
                m.item(
                    if s.enabled {
                        Ic::ToggleOff
                    } else {
                        Ic::ToggleOn
                    },
                    if s.enabled { "Disable" } else { "Enable" },
                    Message::ToggleStep(i),
                )
                .item(Ic::Files, "Duplicate", act(Action::DuplicateStep(i)));
                let api = match &s.kind {
                    StepKind::ApiCall { request } => Some(request),
                    other => single_child_loop(other),
                };
                if let Some(r) = api {
                    m.item(Ic::ArrowRepeat, "Cycle loop mode", Message::StepLoop(i));
                    if self.by_id(r.id).is_some() {
                        m.item(
                            Ic::BoxArrowUpRight,
                            "Open source request",
                            act(Action::OpenSource(r.id)),
                        );
                    }
                }
                if let StepKind::CaseRef { case_id } = &s.kind {
                    if let Some(j) = self.cases.iter().position(|c| c.id == *case_id) {
                        m.item(
                            Ic::BoxArrowUpRight,
                            "Open referenced case",
                            Message::SelectCase(j),
                        );
                    }
                }
                m.sep()
                    .when(i > 0, Ic::ArrowUp, "Move up", Message::MoveStep(i, -1))
                    .when(
                        i + 1 < c.steps.len(),
                        Ic::ArrowDown,
                        "Move down",
                        Message::MoveStep(i, 1),
                    )
                    .item(Ic::PlusLg, "Add steps", act(Action::ShowPalette))
                    .sep()
                    .danger(Ic::Trash, "Remove step", Some(Message::DeleteStep(i)));
                format!("Step {} · {}", i + 1, s.label)
            }
            Target::EnvPicker => {
                for (i, e) in self.workspace.environments.iter().enumerate() {
                    m.item(
                        if i == self.env_index {
                            Ic::CheckLg
                        } else {
                            Ic::Layers
                        },
                        ellipsis(&e.name, 26),
                        Message::Env(i),
                    );
                }
                m.sep()
                    .item(Ic::Gear, "Manage environments", Message::ManageEnv);
                "Environment".to_string()
            }
            Target::Env(i) => {
                let i = *i;
                let Some(e) = self.workspace.environments.get(i) else {
                    return (String::new(), m);
                };
                m.when(
                    i != self.env_index,
                    Ic::CheckLg,
                    "Activate",
                    Message::Env(i),
                )
                .item(Ic::Files, "Duplicate", act(Action::DuplicateEnv(i)))
                .item(Ic::PlusLg, "New environment", Message::AddEnv)
                .sep()
                .danger(
                    Ic::Trash,
                    "Delete environment",
                    (self.workspace.environments.len() > 1).then(|| on_env(i, Message::DeleteEnv)),
                );
                e.name.clone()
            }
            Target::HistoryList => {
                use history::Msg as H;
                m.item(
                    Ic::FoldertwoOpen,
                    "Show APIs",
                    Message::History(H::Tab(history::SidebarTab::Apis)),
                )
                .sep()
                .danger(
                    Ic::Trash,
                    "Clear history",
                    (!self.history.entries.is_empty()).then(|| Message::History(H::Clear)),
                );
                "History".to_string()
            }
            Target::History(id) => {
                let id = *id;
                let Some(e) = self.history_entry(id) else {
                    return (String::new(), m);
                };
                use history::Msg as H;
                m.item(
                    Ic::BoxArrowUpRight,
                    "Open response",
                    Message::History(H::Open(id)),
                )
                .item(Ic::Copy, "Copy URL", Message::Copy(e.url.clone()));
                if let Some(r) = e.response() {
                    m.item(Ic::Files, "Copy body", Message::Copy(r.body_text));
                }
                m.sep().danger(
                    Ic::Trash,
                    "Remove from history",
                    Some(Message::History(H::Remove(id))),
                );
                e.path().to_string()
            }
            Target::Server(i) => {
                use settings::ServerMsg as S;
                let i = *i;
                let Some(s) = self.workspace.servers.get(i) else {
                    return (String::new(), m);
                };
                let is_default = self
                    .workspace
                    .default_server()
                    .is_some_and(|d| d.key == s.key);
                let url = self.env().map(|e| s.url(e.id)).unwrap_or("").to_string();
                m.when(
                    !is_default,
                    Ic::CheckLg,
                    "Set as default",
                    Message::Server(S::Default(i)),
                )
                .item(Ic::Files, "Duplicate", Message::Server(S::Duplicate(i)))
                .when(
                    !url.is_empty(),
                    Ic::Copy,
                    "Copy Base URL",
                    Message::Copy(url),
                )
                .sep()
                .when(
                    i > 0,
                    Ic::ArrowUp,
                    "Move up",
                    Message::Server(S::Move(i, -1)),
                )
                .when(
                    i + 1 < self.workspace.servers.len(),
                    Ic::ArrowDown,
                    "Move down",
                    Message::Server(S::Move(i, 1)),
                )
                .sep()
                .danger(
                    Ic::Trash,
                    "Delete server",
                    Some(Message::Server(S::Delete(i))),
                );
                s.name.clone()
            }
            Target::Var(i) => {
                let i = *i;
                let Some(v) = self.env().and_then(|e| e.variables.get(i)) else {
                    return (String::new(), m);
                };
                m.when(
                    !v.key.is_empty(),
                    Ic::Braces,
                    "Copy reference",
                    Message::Copy(format!("{{{{{}}}}}", v.key)),
                )
                .when(
                    !v.value.is_empty(),
                    Ic::Copy,
                    "Copy value",
                    Message::Copy(v.value.clone()),
                )
                .sep()
                .item(
                    Ic::ShieldLock,
                    if v.secret {
                        "Unmark as secret"
                    } else {
                        "Mark as secret"
                    },
                    Message::ToggleSecret(i),
                )
                .item(Ic::Files, "Duplicate", act(Action::DuplicateVar(i)))
                .item(Ic::PlusLg, "Add variable", Message::AddVar)
                .sep()
                .danger(Ic::Trash, "Remove variable", Some(Message::DeleteVar(i)));
                if v.key.is_empty() {
                    "Variable".into()
                } else {
                    v.key.clone()
                }
            }
        };
        (title, m)
    }

    fn view_menu(&self, open: &Open) -> Option<El<'_>> {
        let (title, menu) = self.menu_entries(&open.target);
        if menu.0.is_empty() {
            return None;
        }
        let mut list: Col<'_> = column![container(nowrap(
            text(ellipsis(&title, 30))
                .font(SEMIBOLD)
                .size(11)
                .color(MUTED)
        ))
        .padding([5, 8])]
        .spacing(1);

        for entry in menu.0 {
            match entry {
                Entry::Separator => {
                    list = list.push(container(hline()).padding([3, 4]));
                }
                Entry::Item {
                    icon: ic,
                    label: name,
                    hint,
                    msg,
                    danger,
                    submenu,
                } => {
                    let enabled = msg.is_some();
                    let fg = match (enabled, danger) {
                        (false, _) => OUTLINE_STRONG,
                        (true, true) => PRIMARY,
                        (true, false) => ON_SURFACE,
                    };
                    let ic_color = if enabled && !danger { MUTED } else { fg };
                    let mut r = row![
                        container(icon(ic, 12).color(ic_color)).center_x(16),
                        nowrap(small(name).color(fg)),
                        spacer(),
                    ]
                    .spacing(8)
                    .height(Length::Fill)
                    .align_y(Alignment::Center);
                    if submenu {
                        r = r.push(icon(Ic::ChevronRight, 10).color(MUTED));
                    } else if let Some(h) = hint {
                        r = r.push(nowrap(text(h).font(BODY).size(11).color(OUTLINE_STRONG)));
                    }
                    let press = msg.map(|m| match m {
                        Message::OpenMenu(t) => Message::MenuNav(t),
                        other => Message::MenuPick(Box::new(other)),
                    });
                    list = list.push(
                        button(r)
                            .width(Length::Fill)
                            .height(ROW)
                            .padding([0, 8])
                            .clip(true)
                            .style(move |_, status| button::Style {
                                background: matches!(
                                    status,
                                    button::Status::Hovered | button::Status::Pressed
                                )
                                .then(|| {
                                    if danger {
                                        PRIMARY_CONTAINER.into()
                                    } else {
                                        SURFACE_CONTAINER.into()
                                    }
                                }),
                                text_color: fg,
                                border: iced::border::rounded(4),
                                shadow: Default::default(),
                            })
                            .on_press_maybe(press),
                    );
                }
            }
        }

        Some(
            container(vscroll(list))
                .width(WIDTH)
                .max_height(560)
                .padding(4)
                .style(|_| container::Style {
                    background: Some(SURFACE.into()),
                    text_color: Some(ON_SURFACE),
                    border: iced::border::rounded(6).color(OUTLINE).width(1),
                    shadow: iced::Shadow {
                        color: Color::from_rgba8(15, 23, 42, 0.14),
                        offset: Vector::new(0.0, 6.0),
                        blur_radius: 18.0,
                    },
                })
                .into(),
        )
    }

    pub(super) fn with_menu<'a>(&'a self, base: El<'a>) -> El<'a> {
        let mut children = vec![base];
        let mut at = Point::ORIGIN;
        if let Some(open) = &self.menu {
            if let Some(menu) = self.view_menu(open) {
                children.push(menu);
                at = open.at;
            }
        }
        iced::Element::new(Host {
            children,
            at,
            cursor: &self.cursor,
        })
    }
}

/// Wraps the whole window so context menus can be placed in window coordinates.
struct Host<'a> {
    children: Vec<El<'a>>,
    at: Point,
    cursor: &'a Cell<Point>,
}

fn place(at: f32, len: f32, max: f32) -> f32 {
    let v = if at + len + MARGIN > max {
        at - len
    } else {
        at
    };
    v.clamp(MARGIN, (max - len - MARGIN).max(MARGIN))
}

impl Widget<Message, iced::Theme, iced::Renderer> for Host<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Host<'static>>()
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        self.children[0].as_widget().size()
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let base = self.children[0]
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits);
        let size = base.size();
        let mut nodes = vec![base];
        if let Some(menu) = self.children.get(1) {
            let inner = layout::Limits::new(
                Size::ZERO,
                Size::new(
                    (size.width - 2.0 * MARGIN).max(0.0),
                    (size.height - 2.0 * MARGIN).max(0.0),
                ),
            );
            let node = menu
                .as_widget()
                .layout(&mut tree.children[1], renderer, &inner);
            let s = node.size();
            let pos = Point::new(
                place(self.at.x, s.width, size.width),
                place(self.at.y, s.height, size.height),
            );
            nodes.push(node.move_to(pos));
        }
        layout::Node::with_children(size, nodes)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((child, state), l) in self
            .children
            .iter()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child.as_widget().operate(state, l, renderer, operation);
        }
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        use mouse::Event as M;
        let right = matches!(event, Event::Mouse(M::ButtonPressed(mouse::Button::Right)));
        if matches!(
            event,
            Event::Mouse(M::ButtonPressed(_) | M::ButtonReleased(_))
        ) {
            if let Some(p) = cursor.position() {
                self.cursor.set(p);
            }
        }

        let mut layouts = layout.children();
        let base_l = layouts.next().unwrap();
        let (base, rest) = self.children.split_first_mut().unwrap();
        let (base_t, rest_t) = tree.children.split_first_mut().unwrap();

        if let (Some(menu), Some(menu_l)) = (rest.first_mut(), layouts.next()) {
            let inside = cursor.is_over(menu_l.bounds());
            match &event {
                Event::Window(iced::window::Event::Unfocused | iced::window::Event::Resized(_)) => {
                    shell.publish(Message::CloseMenu);
                }
                Event::Mouse(M::ButtonPressed(_)) if !inside => {
                    shell.publish(Message::CloseMenu);
                    if right {
                        base.as_widget_mut().on_event(
                            base_t, event, base_l, cursor, renderer, clipboard, shell, viewport,
                        );
                    }
                    return event::Status::Captured;
                }
                Event::Mouse(M::WheelScrolled { .. }) if !inside => {
                    shell.publish(Message::CloseMenu);
                    return event::Status::Captured;
                }
                _ => {}
            }
            let status = menu.as_widget_mut().on_event(
                &mut rest_t[0],
                event.clone(),
                menu_l,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if matches!(event, Event::Mouse(_) | Event::Touch(_)) {
                // Let the content underneath drop its hover state.
                if matches!(event, Event::Mouse(M::CursorMoved { .. })) {
                    base.as_widget_mut().on_event(
                        base_t,
                        event,
                        base_l,
                        mouse::Cursor::Unavailable,
                        renderer,
                        clipboard,
                        shell,
                        viewport,
                    );
                }
                return event::Status::Captured;
            }
            if status == event::Status::Captured {
                return status;
            }
            return base.as_widget_mut().on_event(
                base_t,
                event,
                base_l,
                mouse::Cursor::Unavailable,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }

        base.as_widget_mut().on_event(
            base_t, event, base_l, cursor, renderer, clipboard, shell, viewport,
        )
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let i = self.children.len() - 1;
        let l = layout.children().nth(i).unwrap();
        self.children[i].as_widget().mouse_interaction(
            &tree.children[i],
            l,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let mut layouts = layout.children();
        let base_l = layouts.next().unwrap();
        let open = self.children.len() > 1;
        self.children[0].as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            base_l,
            if open {
                mouse::Cursor::Unavailable
            } else {
                cursor
            },
            viewport,
        );
        if let (Some(menu), Some(menu_l)) = (self.children.get(1), layouts.next()) {
            renderer.with_layer(layout.bounds(), |renderer| {
                menu.as_widget().draw(
                    &tree.children[1],
                    renderer,
                    theme,
                    style,
                    menu_l,
                    cursor,
                    viewport,
                );
            });
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        if self.children.len() > 1 {
            return None;
        }
        let l = layout.children().next().unwrap();
        self.children[0]
            .as_widget_mut()
            .overlay(&mut tree.children[0], l, renderer, translation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_actions_apply_and_close_menu() {
        let (mut app, _) =
            PulseBenchApp::with_store(Store::open(":memory:").unwrap(), ":memory:".into());
        let id = app.workspace.requests[0].id;
        let n = app.workspace.requests.len();
        let _ = app.update(Message::OpenMenu(Target::Request(id)));
        assert!(app.menu.is_some());
        let _ = app.update(Message::MenuPick(Box::new(act(Action::DuplicateRequest(
            id,
        )))));
        assert!(app.menu.is_none());
        assert_eq!(app.workspace.requests.len(), n + 1);
        let copy = app.workspace.requests[1].id;
        assert_ne!(copy, id);
        assert_eq!(app.active, Some(copy));

        let _ = app.update(act(Action::CloseOtherTabs(id)));
        assert_eq!(app.tabs, vec![id]);

        let cases = app.cases.len();
        let _ = app.update(act(Action::DuplicateCase(0)));
        assert_eq!(app.cases.len(), cases + 1);
        assert_ne!(app.cases[0].id, app.cases[1].id);

        let steps = app.case().unwrap().steps.len();
        let _ = app.update(act(Action::DuplicateStep(0)));
        assert_eq!(app.case().unwrap().steps.len(), steps + 1);

        let _ = app.update(act(Action::ClearEditor(Editor::Scratch)));
        assert!(editor_text(&app.scratch_ed).is_empty());
        let _ = app.update(act(Action::Pasted(Editor::Scratch, Some("hello".into()))));
        assert_eq!(app.workspace.scratch_pad, "hello");

        let _ = app.update(Message::OpenMenu(Target::Cases));
        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(app.menu.is_none());
    }

    #[test]
    fn menu_stays_inside_window() {
        assert_eq!(place(100.0, 200.0, 1000.0), 100.0);
        assert_eq!(place(950.0, 200.0, 1000.0), 750.0);
        assert_eq!(place(100.0, 990.0, 1000.0), MARGIN);
    }

    #[test]
    fn curl_export_round_trips() {
        let mut r = ApiRequest::new("t");
        r.method = HttpMethod::POST;
        r.path = "/v1/items".into();
        r.params.push(ParamEntry {
            enabled: true,
            key: "q".into(),
            value: "a b".into(),
            description: String::new(),
        });
        r.headers.push(HeaderEntry {
            enabled: true,
            key: "X-Test".into(),
            value: "{{TOKEN}}".into(),
            description: String::new(),
        });
        r.body.kind = BodyKind::Json;
        r.body.content = "{\"ok\":true}".into();
        let mut ctx = TemplateContext::default();
        ctx.insert("BASE_URL", "https://api.test/");
        ctx.insert("TOKEN", "abc");
        let curl = request_curl(&r, &ctx);
        assert!(curl.contains("https://api.test/v1/items?q=a+b"));
        assert!(curl.contains("X-Test: abc"));
        let back = parse_curl(&curl).unwrap();
        assert_eq!(back.method, HttpMethod::POST);
        assert_eq!(back.path, "/v1/items");
        assert_eq!(back.body.content, r#"{"ok":true}"#);
    }

    #[test]
    fn pasting_curl_fills_open_request() {
        let (mut app, _) =
            PulseBenchApp::with_store(Store::open(":memory:").unwrap(), ":memory:".into());
        let _ = app.update(Message::NewRequest);
        let id = app.active.unwrap();
        let n = app.workspace.requests.len();

        let _ = app.update(Message::PasteUrl("/v1/items".into()));
        assert_eq!(app.req().unwrap().path, "/v1/items");

        let cmd = "curl -X POST 'https://paste.test/v2?x=1' \\\n  -H 'X-A: b' \\\n  -d '{\"a\":1}'";
        let _ = app.update(Message::PastedUrl(
            id,
            "/v1/itemscurl ...".into(),
            Some(cmd.into()),
        ));
        let r = app.req().unwrap();
        assert_eq!(app.workspace.requests.len(), n);
        assert_eq!(r.id, id);
        assert_eq!(r.method, HttpMethod::POST);
        assert_eq!(app.url_input(r), "/v2?x=1");
        assert_eq!(r.headers[0].key, "X-A");
        assert_eq!(editor_text(&app.body_ed).trim(), r#"{"a":1}"#);

        let _ = app.update(Message::PastedUrl(id, "/curl".into(), Some("curl".into())));
        assert_eq!(app.req().unwrap().path, "/curl");
    }
}
