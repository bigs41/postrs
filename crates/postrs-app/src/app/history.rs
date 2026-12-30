use std::cell::RefCell;
use std::path::Path;

use chrono::{DateTime, Local, NaiveDate, Utc};
use iced::widget::column;
use iced::Padding;
use postrs_formats::{line_diff, DiffLine, LineDiff, LineKind};
use postrs_store::{HistoryRecord, Store};
use serde::{Deserialize, Serialize};

use super::*;

const HISTORY_LIMIT: usize = 200;
const TEMP_LIMIT: usize = 30;
const BODY_LIMIT: usize = 256 * 1024;
const ROW_H: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidebarTab {
    #[default]
    Apis,
    History,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Tab(SidebarTab),
    Filter(String),
    Open(Uuid),
    Remove(Uuid),
    Clear,
    Compare(Uuid),
    Split(bool),
    Scrolled(f32, f32),
}

fn msg(m: Msg) -> Message {
    Message::History(m)
}

#[derive(Clone, Serialize, Deserialize)]
struct Snapshot {
    request: ApiRequest,
    response: Option<ExecutedRequest>,
    error: Option<String>,
}

pub(super) struct Entry {
    pub id: Uuid,
    pub request_id: Uuid,
    pub method: HttpMethod,
    pub url: String,
    pub status: u16,
    pub duration_ms: u64,
    pub at: DateTime<Local>,
    snapshot_json: String,
    snap: RefCell<Option<Snapshot>>,
}

impl Entry {
    fn ensure_snap(&self) {
        let mut slot = self.snap.borrow_mut();
        if slot.is_some() || self.snapshot_json.is_empty() {
            return;
        }
        if let Ok(s) = serde_json::from_str::<Snapshot>(&self.snapshot_json) {
            *slot = Some(s);
        }
    }

    pub(super) fn request(&self) -> Option<ApiRequest> {
        self.ensure_snap();
        self.snap
            .borrow()
            .as_ref()
            .map(|s| s.request.clone())
    }

    pub(super) fn response(&self) -> Option<ExecutedRequest> {
        self.ensure_snap();
        self.snap
            .borrow()
            .as_ref()
            .and_then(|s| s.response.clone())
    }

    pub(super) fn error(&self) -> Option<String> {
        self.ensure_snap();
        self.snap.borrow().as_ref().and_then(|s| s.error.clone())
    }

    pub(super) fn has_response(&self) -> bool {
        self.ensure_snap();
        if let Some(s) = self.snap.borrow().as_ref() {
            return s.response.is_some();
        }
        !self.snapshot_json.is_empty()
    }

    fn from_record(r: HistoryRecord) -> Self {
        let method = HttpMethod::from_str(&r.method);
        let at = r.created_at.with_timezone(&Local);
        let snap = if r.snapshot_json.is_empty() {
            Some(Snapshot {
                request: {
                    let mut req = ApiRequest::new("History");
                    req.id = r.request_id;
                    req.method = method;
                    req.path = r.url.clone();
                    req
                },
                response: Some(ExecutedRequest {
                    url: r.url.clone(),
                    status: r.status,
                    headers: Vec::new(),
                    size_bytes: r.response_snippet.len(),
                    body_text: r.response_snippet,
                    duration_ms: r.duration_ms,
                    from_cache: false,
                    test_results: Vec::new(),
                    script_logs: Vec::new(),
                }),
                error: None,
            })
        } else {
            None
        };
        Entry {
            id: r.id,
            request_id: r.request_id,
            method,
            url: r.url,
            status: r.status,
            duration_ms: r.duration_ms,
            at,
            snapshot_json: r.snapshot_json,
            snap: RefCell::new(snap),
        }
    }

    fn from_send(
        id: Uuid,
        request_id: Uuid,
        method: HttpMethod,
        url: String,
        status: u16,
        duration_ms: u64,
        at: DateTime<Local>,
        snap: Snapshot,
    ) -> Self {
        Entry {
            id,
            request_id,
            method,
            url,
            status,
            duration_ms,
            at,
            snapshot_json: String::new(),
            snap: RefCell::new(Some(snap)),
        }
    }

    pub fn path(&self) -> &str {
        match self.url.find("://") {
            Some(i) => {
                let rest = &self.url[i + 3..];
                rest.find('/').map(|j| &rest[j..]).unwrap_or("/")
            }
            None => &self.url,
        }
    }

    fn time(&self) -> String {
        self.at.format("%H:%M:%S").to_string()
    }

    fn when(&self) -> String {
        let today = Local::now().date_naive();
        let day = self.at.date_naive();
        if day == today {
            self.time()
        } else if today.pred_opt() == Some(day) {
            format!("Yesterday {}", self.time())
        } else {
            self.at.format("%d %b %H:%M").to_string()
        }
    }

    fn status_label(&self) -> String {
        format!("{} {}", self.status, status_text(self.status))
            .trim()
            .to_string()
    }
}

#[derive(Default)]
pub(super) struct History {
    pub tab: SidebarTab,
    pub filter: String,
    pub entries: Vec<Entry>,
    /// The history entry currently shown as each request's response.
    shown: HashMap<Uuid, Uuid>,
    inflight: HashMap<Uuid, (ApiRequest, Instant)>,
    compare: HashMap<Uuid, Uuid>,
    unified: bool,
    diff: Option<(Uuid, Uuid, LineDiff)>,
    scroll: (f32, f32),
}

fn day_label(day: NaiveDate) -> String {
    let today = Local::now().date_naive();
    if day == today {
        "Today".into()
    } else if today.pred_opt() == Some(day) {
        "Yesterday".into()
    } else {
        day.format("%a, %d %b %Y").to_string()
    }
}

fn code_badge<'a>(status: u16) -> El<'a> {
    let (bg, fg) = status_tone(status);
    let s = if status == 0 {
        "ERR".to_string()
    } else {
        status.to_string()
    };
    tag(s, bg, fg)
}

fn tag<'a>(s: impl Into<String>, bg: Color, fg: Color) -> El<'a> {
    container(nowrap(text(s.into()).font(MONO).size(11).color(fg)))
        .padding([1, 6])
        .style(pill(bg, 4.0))
        .into()
}

fn ephemeral_db(path: &Path) -> bool {
    path.to_str()
        .is_some_and(|p| p == ":memory:" || p.contains("mode=memory"))
}

fn diff_text(body: &str) -> String {
    let mut end = body.len().min(RESPONSE_LIMIT);
    while !body.is_char_boundary(end) {
        end -= 1;
    }
    pretty_json(&body[..end])
}

impl PulseBenchApp {
    pub(super) fn load_history(&mut self) {
        self.history = History {
            entries: self
                .store
                .list_history(self.workspace.id, HISTORY_LIMIT)
                .unwrap_or_default()
                .into_iter()
                .map(Entry::from_record)
                .collect(),
            ..History::default()
        };
    }

    pub(super) fn track_send(&mut self, req: &ApiRequest) {
        self.history
            .inflight
            .insert(req.id, (req.clone(), Instant::now()));
        self.history.shown.remove(&req.id);
    }

    pub(super) fn record_history(&mut self, id: Uuid, outcome: &Outcome) -> Task<Message> {
        let Some((request, started)) = self.history.inflight.remove(&id) else {
            return Task::none();
        };
        let (response, error, url, status, duration_ms) = match outcome {
            Outcome::Done(r) => {
                let mut r = (**r).clone();
                if r.body_text.len() > BODY_LIMIT {
                    let mut end = BODY_LIMIT;
                    while !r.body_text.is_char_boundary(end) {
                        end -= 1;
                    }
                    r.body_text.truncate(end);
                }
                let (u, s, d) = (r.url.clone(), r.status, r.duration_ms);
                (Some(r), None, u, s, d)
            }
            Outcome::Failed(e) => (
                None,
                Some(e.clone()),
                context::request_url(&request, &self.ctx()),
                0,
                started.elapsed().as_millis() as u64,
            ),
            Outcome::Pending(..) => return Task::none(),
        };
        let snap = Snapshot {
            request,
            response,
            error,
        };
        let record_id = Uuid::new_v4();
        let created_at = Utc::now();
        let snippet: String = snap
            .response
            .as_ref()
            .map(|r| r.body_text.chars().take(500).collect())
            .unwrap_or_default();
        let method = snap.request.method;
        let entry_url = url.clone();
        self.history.shown.insert(id, record_id);
        self.history.compare.remove(&id);
        self.history.entries.insert(
            0,
            Entry::from_send(
                record_id,
                id,
                method,
                entry_url,
                status,
                duration_ms,
                created_at.with_timezone(&Local),
                snap.clone(),
            ),
        );
        self.history.entries.truncate(HISTORY_LIMIT);

        let workspace_id = self.workspace.id;
        let record = HistoryRecord {
            id: record_id,
            request_id: id,
            method: method.as_str().into(),
            url: url.clone(),
            status,
            duration_ms,
            response_snippet: snippet.clone(),
            snapshot_json: String::new(),
            created_at,
        };
        if ephemeral_db(&self.db_path) {
            let mut record = record;
            record.snapshot_json = serde_json::to_string(&snap).unwrap_or_default();
            let _ = self
                .store
                .insert_history(workspace_id, &record, HISTORY_LIMIT);
            return Task::none();
        }

        let db_path = self.db_path.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    let mut record = record;
                    record.snapshot_json =
                        serde_json::to_string(&snap).unwrap_or_default();
                    Store::open(&db_path)
                        .and_then(|store| store.insert_history(workspace_id, &record, HISTORY_LIMIT))
                        .map_err(|e| e.to_string())
                })
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r)
            },
            |result| {
                if let Err(e) = result {
                    tracing::warn!("history persist failed: {e}");
                }
                Message::Noop
            },
        )
    }

    pub(super) fn forget_history(&mut self) {
        self.history.entries.clear();
        self.history.shown.clear();
        self.history.compare.clear();
        self.history.diff = None;
    }

    pub(super) fn history_entry(&self, id: Uuid) -> Option<&Entry> {
        self.history.entries.iter().find(|e| e.id == id)
    }

    fn temp_history(&self, request: Uuid) -> Vec<&Entry> {
        let mut list: Vec<&Entry> = self
            .history
            .entries
            .iter()
            .filter(|e| e.request_id == request && e.has_response())
            .take(TEMP_LIMIT)
            .collect();
        if let Some(c) = self.current_entry(request) {
            if !list.iter().any(|e| e.id == c.id) {
                list.push(c);
            }
        }
        list
    }

    fn current_entry(&self, request: Uuid) -> Option<&Entry> {
        let shown = self.history.shown.get(&request)?;
        self.history_entry(*shown).filter(|e| e.has_response())
    }

    fn compare_entry(&self, request: Uuid) -> Option<&Entry> {
        let current = self.current_entry(request)?;
        let list = self.temp_history(request);
        self.history
            .compare
            .get(&request)
            .and_then(|c| list.iter().find(|e| e.id == *c && e.id != current.id))
            .or_else(|| {
                list.iter()
                    .skip_while(|e| e.id != current.id)
                    .nth(1)
                    .or_else(|| list.iter().find(|e| e.id != current.id))
            })
            .copied()
    }

    pub(super) fn sync_diff(&mut self) {
        if self.response_view != ResponseView::Diff {
            return;
        }
        let pair = self.active.and_then(|id| {
            if !matches!(self.outcomes.get(&id), Some(Outcome::Done(_))) {
                return None;
            }
            Some((self.compare_entry(id)?.id, self.current_entry(id)?.id))
        });
        let Some((old, new)) = pair else {
            self.history.diff = None;
            return;
        };
        if matches!(&self.history.diff, Some((o, n, _)) if *o == old && *n == new) {
            return;
        }
        let body = |id| {
            self.history_entry(id)
                .and_then(|e| e.response())
                .map(|r| diff_text(&r.body_text))
                .unwrap_or_default()
        };
        let d = line_diff(&body(old), &body(new));
        self.history.diff = Some((old, new, d));
    }

    pub(super) fn update_history(&mut self, m: Msg) -> Task<Message> {
        match m {
            Msg::Tab(t) => self.history.tab = t,
            Msg::Filter(f) => self.history.filter = f,
            Msg::Open(id) => {
                let Some(e) = self.history_entry(id) else {
                    return Task::none();
                };
                let rid = e.request_id;
                let method = e.method;
                let url = e.url.clone();
                let path = e.path().to_string();
                let response = e.response();
                let error = e.error();
                let request = e.request();
                let outcome = match (response, error) {
                    (Some(r), _) => Outcome::Done(Box::new(r)),
                    (None, Some(err)) => Outcome::Failed(err),
                    _ => Outcome::Failed("History entry has no response".into()),
                };
                if self.by_id(rid).is_none() {
                    let mut r = request.unwrap_or_else(|| {
                        let mut r = ApiRequest::new(path);
                        r.method = method;
                        r.path = url;
                        r
                    });
                    r.id = rid;
                    r.folder_id = None;
                    self.workspace.requests.push(r);
                    self.dirty = true;
                }
                if !matches!(self.outcomes.get(&rid), Some(Outcome::Pending(..))) {
                    self.outcomes.insert(rid, outcome);
                    self.history.shown.insert(rid, id);
                    self.history.compare.remove(&rid);
                }
                self.select(rid);
            }
            Msg::Remove(id) => {
                let _ = self.store.delete_history(id);
                self.history.entries.retain(|e| e.id != id);
                self.sync_diff();
            }
            Msg::Clear => {
                if let Err(e) = self.store.clear_history(self.workspace.id) {
                    return self.fail(e.to_string());
                }
                self.forget_history();
                return self.notify("History cleared");
            }
            Msg::Compare(id) => {
                if let Some(r) = self.active {
                    self.history.compare.insert(r, id);
                    self.sync_diff();
                }
            }
            Msg::Split(split) => {
                self.history.unified = !split;
                self.history.scroll.0 = 0.0;
                return scrollable::snap_to(
                    scrollable::Id::new("diff"),
                    scrollable::RelativeOffset::START,
                );
            }
            Msg::Scrolled(y, h) => self.history.scroll = (y, h),
        }
        Task::none()
    }

    pub(super) fn view_sidebar_tabs(&self) -> El<'_> {
        let tab = |ic: Ic, name: &'static str, t: SidebarTab, count: Option<usize>| -> El<'_> {
            let active = self.history.tab == t;
            let fg = if active { ON_SURFACE } else { MUTED };
            let mut inner = row![
                icon(ic, 13).color(if active { PRIMARY } else { MUTED }),
                nowrap(label(name).color(fg)),
            ]
            .spacing(6)
            .align_y(Alignment::Center);
            if let Some(n) = count {
                inner = inner.push(mono(n.to_string()).color(MUTED));
            }
            let underline: El<'_> = container(Space::new(Length::Fill, 2))
                .style(fill(if active { PRIMARY } else { Color::TRANSPARENT }))
                .into();
            mouse_area(
                column![
                    container(inner).center_x(Length::Fill).padding([4, 0]),
                    Space::with_height(4),
                    underline
                ]
                .width(Length::Fill),
            )
            .on_press(msg(Msg::Tab(t)))
            .interaction(mouse::Interaction::Pointer)
            .into()
        };
        column![
            row![
                tab(Ic::FoldertwoOpen, "APIs", SidebarTab::Apis, None),
                tab(
                    Ic::ClockHistory,
                    "History",
                    SidebarTab::History,
                    Some(self.history.entries.len())
                ),
            ]
            .spacing(4)
            .padding(Padding {
                top: 6.0,
                right: 12.0,
                bottom: 0.0,
                left: 12.0
            }),
            hline()
        ]
        .into()
    }

    pub(super) fn view_history(&self) -> El<'_> {
        let filter = self.history.filter.trim().to_lowercase();
        let mut list: Col<'_> = column![].spacing(10);
        let mut groups: Vec<(NaiveDate, Vec<&Entry>)> = Vec::new();
        for e in &self.history.entries {
            if !filter.is_empty()
                && !e.url.to_lowercase().contains(&filter)
                && e.method.as_str().to_lowercase() != filter
                && !e.status.to_string().starts_with(&filter)
            {
                continue;
            }
            let day = e.at.date_naive();
            match groups.last_mut() {
                Some((d, items)) if *d == day => items.push(e),
                _ => groups.push((day, vec![e])),
            }
        }
        let shown = self
            .active
            .and_then(|a| self.history.shown.get(&a))
            .copied();
        for (i, (day, items)) in groups.iter().enumerate() {
            if i > 0 {
                list = list.push(hline());
            }
            let mut group = column![row![
                nowrap(label(day_label(*day)).color(MUTED)),
                spacer(),
                mono(items.len().to_string()).color(MUTED)
            ]
            .padding(4)
            .align_y(Alignment::Center)]
            .spacing(4);
            for e in items {
                let active = shown == Some(e.id);
                let item = button(
                    column![
                        row![
                            method_tag(e.method),
                            container(nowrap(mono(e.path()).color(ON_SURFACE)))
                                .width(Length::Fill)
                                .clip(true),
                            code_badge(e.status),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                        row![
                            muted(e.time()),
                            spacer(),
                            mono(format!("{} ms", e.duration_ms)).color(MUTED)
                        ]
                        .align_y(Alignment::Center),
                    ]
                    .spacing(4),
                )
                .width(Length::Fill)
                .padding([6, 8])
                .style(btn(if active { Btn::Selected } else { Btn::Ghost }))
                .on_press(msg(Msg::Open(e.id)));
                group = group.push(context(item, Target::History(e.id)));
            }
            list = list.push(group);
        }
        if groups.is_empty() {
            list = list.push(
                container(
                    column![
                        icon(Ic::ClockHistory, 22).color(OUTLINE_STRONG),
                        muted(if filter.is_empty() {
                            "No requests sent yet."
                        } else {
                            "No history matches your filter."
                        }),
                    ]
                    .spacing(8)
                    .align_x(Alignment::Center),
                )
                .center_x(Length::Fill)
                .padding([32, 0]),
            );
        }
        column![
            row![
                search("Filter history...", &self.history.filter, |f| msg(
                    Msg::Filter(f)
                )),
                icon_btn(Ic::Trash, Btn::Outline, "Clear history", msg(Msg::Clear)),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            list,
        ]
        .spacing(12)
        .padding(12)
        .into()
    }

    pub(super) fn view_compare_bar(&self, request: Uuid) -> Option<El<'_>> {
        let current = self.current_entry(request)?;
        let old = self.compare_entry(request)?;
        let opts: Vec<Choice<Uuid>> = self
            .temp_history(request)
            .into_iter()
            .filter(|e| e.id != current.id)
            .map(|e| {
                Choice::new(
                    e.id,
                    format!("vs. {} ({} · {} ms)", e.when(), e.status, e.duration_ms),
                )
            })
            .collect();
        let sel = opts.iter().find(|c| c.value == old.id).cloned();
        let mut r = row![
            container(Space::new(1, 16)).style(fill(OUTLINE)),
            icon(Ic::ArrowLeftRight, 13).color(SECONDARY),
            pick(opts, sel, |c: Choice<Uuid>| msg(Msg::Compare(c.value)))
                .font(MONO)
                .text_size(11)
                .padding([4, 8]),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        if let Some((_, _, d)) = &self.history.diff {
            r = r
                .push(tag(
                    format!("+{}", d.added),
                    SUCCESS_CONTAINER,
                    ON_SUCCESS_CONTAINER,
                ))
                .push(tag(
                    format!("-{}", d.removed),
                    PRIMARY_CONTAINER,
                    ON_PRIMARY_CONTAINER,
                ));
        }
        Some(r.into())
    }

    pub(super) fn view_diff(&self, request: Uuid) -> El<'_> {
        let Some(current) = self.current_entry(request) else {
            return empty(
                Ic::FileDiff,
                "No recorded response",
                "Send the request again to start comparing responses.",
            );
        };
        let old = self.compare_entry(request);
        let split = !self.history.unified;

        let mut head: Rw<'_> = row![].spacing(10).align_y(Alignment::Center);
        if let Some(o) = old {
            head = head
                .push(nowrap(
                    strong(format!("Old: {} ({} ms)", o.when(), o.duration_ms))
                        .color(ON_PRIMARY_CONTAINER),
                ))
                .push(icon(Ic::ArrowRight, 11).color(OUTLINE_STRONG));
        }
        head = head
            .push(nowrap(
                strong(format!(
                    "Current: {} ({} ms)",
                    current.when(),
                    current.duration_ms
                ))
                .color(ON_SUCCESS_CONTAINER),
            ))
            .push(spacer())
            .push(segmented(
                vec![
                    ("Side-by-Side", split, msg(Msg::Split(true))),
                    ("Unified", !split, msg(Msg::Split(false))),
                ],
                false,
            ));

        let list = self.temp_history(request);
        let mut items: Col<'_> = column![].spacing(4).padding(4);
        for e in &list {
            let is_current = e.id == current.id;
            let is_old = old.is_some_and(|o| o.id == e.id);
            let marker = if is_current {
                tag("Current", SUCCESS_CONTAINER, ON_SUCCESS_CONTAINER)
            } else if is_old {
                tag("Old", PRIMARY_CONTAINER, ON_PRIMARY_CONTAINER)
            } else {
                code_badge(e.status)
            };
            let day = e.at.date_naive();
            let meta = if day == Local::now().date_naive() {
                format!("{} · {} ms", e.status_label(), e.duration_ms)
            } else {
                format!("{} · {} ms", day_label(day), e.duration_ms)
            };
            let body = column![
                row![nowrap(mono(e.time()).color(ON_SURFACE)), spacer(), marker]
                    .spacing(4)
                    .align_y(Alignment::Center),
                nowrap(text(meta).font(MONO).size(11).color(MUTED)),
            ]
            .spacing(3);
            let item = button(body)
                .width(Length::Fill)
                .padding([5, 8])
                .clip(true)
                .style(move |t, s| {
                    if is_current {
                        let mut st = btn(Btn::Selected)(t, button::Status::Active);
                        st.border.color = OUTLINE;
                        st
                    } else if is_old {
                        button::Style {
                            background: Some(SECONDARY_CONTAINER.scale_alpha(0.5).into()),
                            text_color: ON_SURFACE,
                            border: iced::border::rounded(6).color(SECONDARY).width(1),
                            shadow: Default::default(),
                        }
                    } else {
                        btn(Btn::Ghost)(t, s)
                    }
                })
                .on_press_maybe((!is_current).then(|| msg(Msg::Compare(e.id))));
            items = items.push(context(item, Target::History(e.id)));
        }
        let temp = column![
            container(
                row![
                    strong("Temp History").color(MUTED),
                    spacer(),
                    mono(list.len().to_string()).color(MUTED)
                ]
                .align_y(Alignment::Center)
            )
            .padding([6, 12]),
            hline(),
            vscroll(items).height(Length::Fill),
        ];

        let body: El<'_> = match (old, &self.history.diff) {
            (Some(o), Some((_, _, d))) => self.view_diff_lines(o, current, d),
            _ => empty(
                Ic::FileDiff,
                "Nothing to compare yet",
                "Send this request again to compare it with the previous response.",
            ),
        };

        container(
            column![
                band(head, SURFACE_LOW, [4, 12]),
                row![
                    container(temp)
                        .width(224)
                        .height(Length::Fill)
                        .style(fill(SURFACE_LOW)),
                    vline(),
                    container(body).width(Length::Fill).height(Length::Fill),
                ]
                .height(Length::Fill),
            ]
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(1)
        .clip(true)
        .style(card())
        .into()
    }

    fn view_diff_lines<'a>(&'a self, old: &'a Entry, new: &'a Entry, d: &'a LineDiff) -> El<'a> {
        let split = !self.history.unified;
        let total = if split { d.rows.len() } else { d.unified.len() };
        let (y, h) = self.history.scroll;
        let visible = ((h.max(900.0) / ROW_H) as usize) + 20;
        let start = ((y / ROW_H) as usize).saturating_sub(10).min(total);
        let end = (start + visible).min(total);
        let digits = d.rows.len().max(1).to_string().len().max(2) as f32;
        let gutter = digits * 8.0 + 6.0;

        let mut rows: Col<'a> = column![Space::with_height(start as f32 * ROW_H)];
        for i in start..end {
            let line: El<'a> = if split {
                let r = &d.rows[i];
                row![
                    diff_cell(r.old.as_ref(), gutter),
                    container(Space::new(1, ROW_H)).style(fill(OUTLINE)),
                    diff_cell(r.new.as_ref(), gutter),
                ]
                .into()
            } else {
                diff_cell(Some(&d.unified[i]), gutter)
            };
            rows = rows.push(line);
        }
        rows = rows.push(Space::with_height((total - end) as f32 * ROW_H));

        let scroller = vscroll(rows.width(Length::Fill))
            .id(scrollable::Id::new("diff"))
            .on_scroll(|v| msg(Msg::Scrolled(v.absolute_offset().y, v.bounds().height)))
            .width(Length::Fill)
            .height(Length::Fill);

        let mut col: Col<'a> = column![].height(Length::Fill);
        if split {
            let title = |name: &str, e: &Entry| -> El<'a> {
                let size = e.response().map(|r| r.size_bytes).unwrap_or(0);
                container(
                    row![
                        nowrap(strong(format!("{name} ({})", e.when())).color(MUTED)),
                        spacer(),
                        nowrap(mono(format_bytes(size)).color(MUTED)),
                    ]
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([5, 12])
                .clip(true)
                .style(fill(SURFACE_LOW))
                .into()
            };
            col = col
                .push(row![
                    title("Old Response", old),
                    container(Space::new(1, 26)).style(fill(OUTLINE)),
                    title("Current Response", new)
                ])
                .push(hline());
        }
        if d.added == 0 && d.removed == 0 {
            col = col.push(band(
                muted("Both responses are identical."),
                SURFACE_LOW,
                [5, 12],
            ));
        }
        col.push(scroller).into()
    }
}

fn diff_cell(line: Option<&DiffLine>, gutter: f32) -> El<'_> {
    let Some(l) = line else {
        return container(Space::new(Length::Fill, ROW_H))
            .style(fill(SURFACE_LOW))
            .into();
    };
    let (bg, fg, sign) = match l.kind {
        LineKind::Same => (SURFACE, MUTED, " "),
        LineKind::Removed => (PRIMARY_CONTAINER, ON_PRIMARY_CONTAINER, "-"),
        LineKind::Added => (SUCCESS_CONTAINER, ON_SUCCESS_CONTAINER, "+"),
    };
    let shown: &str = match l.text.char_indices().nth(400) {
        Some((i, _)) => &l.text[..i],
        None => &l.text,
    };
    let shown = if shown.contains('\t') {
        std::borrow::Cow::Owned(shown.replace('\t', "  "))
    } else {
        std::borrow::Cow::Borrowed(shown)
    };
    container(
        row![
            container(nowrap(mono(l.number.to_string()).color(fg))).align_right(gutter),
            container(text(sign).font(MONO_BOLD).size(12).color(fg)).center_x(20),
            nowrap(mono(shown).color(fg)),
        ]
        .align_y(Alignment::Center),
    )
    .padding([0, 8])
    .width(Length::Fill)
    .center_y(ROW_H)
    .clip(true)
    .style(fill(bg))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send(app: &mut PulseBenchApp, body: &str) {
        let req = app.req().unwrap().clone();
        app.track_send(&req);
        let token = Uuid::new_v4();
        let (_, handle) = Task::<Message>::none().abortable();
        app.outcomes.insert(req.id, Outcome::Pending(token, handle));
        let resp = ExecutedRequest {
            url: "https://api.test/v1/items".into(),
            status: 200,
            headers: Vec::new(),
            body_text: body.into(),
            duration_ms: 12,
            size_bytes: body.len(),
            from_cache: false,
            test_results: Vec::new(),
            script_logs: Vec::new(),
        };
        let _ = app.update(Message::Finished(req.id, token, Ok(Box::new(resp))));
    }

    #[test]
    fn history_feeds_response_diff() {
        let (mut app, _) =
            PulseBenchApp::with_store(Store::open(":memory:").unwrap(), ":memory:".into());
        let id = app.active.unwrap();
        send(&mut app, "{\"a\":1}");
        let _ = app.update(Message::ResponseView(ResponseView::Diff));
        assert!(app.history.diff.is_none());
        send(&mut app, "{\"a\":2}");
        send(&mut app, "{\"a\":3}");
        let first = app.history.entries[2].id;
        let second = app.history.entries[1].id;
        assert_eq!(app.compare_entry(id).unwrap().id, second);
        let _ = app.update(msg(Msg::Compare(first)));
        let (old, _, d) = app.history.diff.as_ref().unwrap();
        assert_eq!((*old, d.added, d.removed), (first, 1, 1));

        let _ = app.update(msg(Msg::Open(first)));
        assert_eq!(app.current_entry(id).unwrap().id, first);

        app.load_history();
        assert_eq!(app.history.entries.len(), 3);
        assert_eq!(app.history.entries[0].path(), "/v1/items");
        let _ = app.update(msg(Msg::Clear));
        assert!(app
            .store
            .list_history(app.workspace.id, 10)
            .unwrap()
            .is_empty());
    }
}
