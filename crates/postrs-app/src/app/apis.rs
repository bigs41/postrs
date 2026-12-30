use iced::widget::{checkbox, text_input};
use iced::Padding;

use super::*;
use iced::widget::column;

impl PulseBenchApp {
    pub(super) fn view_apis(&self) -> El<'_> {
        let main: El<'_> = match self.req() {
            Some(r) => column![
                self.view_tabs(),
                self.view_url_bar(r),
                self.view_request(r),
                self.view_response(r),
            ]
            .into(),
            None => column![
                self.view_tabs(),
                context(
                    empty(
                        Ic::Braces,
                        "No request open",
                        "Pick an API from the sidebar, or press Ctrl+N to create a new request.",
                    ),
                    Target::Directory,
                )
            ]
            .into(),
        };
        row![self.view_directory(), main_pane(main)]
            .height(Length::Fill)
            .into()
    }

    fn view_directory(&self) -> El<'_> {
        let filter = self.filter.trim().to_lowercase();
        let matches = |r: &&ApiRequest| {
            filter.is_empty()
                || r.name.to_lowercase().contains(&filter)
                || r.path.to_lowercase().contains(&filter)
                || r.method.as_str().to_lowercase() == filter
        };

        let mut tree: Col<'_> = column![].spacing(10);
        let mut shown = 0;
        for f in &self.workspace.folders {
            let items: Vec<_> = self
                .workspace
                .requests
                .iter()
                .filter(|r| r.folder_id == Some(f.id))
                .filter(matches)
                .collect();
            if !filter.is_empty() && items.is_empty() {
                continue;
            }
            shown += items.len();
            let open = !self.collapsed.contains(&f.id) || !filter.is_empty();
            let head: El<'_> = if self.renaming == Some(f.id) {
                text_input("Folder name", &f.name)
                    .id("folder-rename")
                    .on_input(Message::FolderName)
                    .on_submit(Message::FinishRename)
                    .size(12)
                    .padding([5, 8])
                    .style(input(SURFACE))
                    .into()
            } else {
                let id = f.id;
                let header = button(
                    row![
                        icon(
                            if open {
                                Ic::FoldertwoOpen
                            } else {
                                Ic::Foldertwo
                            },
                            13
                        )
                        .color(MUTED),
                        nowrap(label(ellipsis(&f.name, 28)).color(ON_SURFACE)),
                        spacer(),
                        mono(items.len().to_string()).color(MUTED),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([4, 4])
                .style(btn(Btn::Ghost))
                .on_press(Message::ToggleFolder(id));
                context(header, Target::Folder(id))
            };
            let mut group = column![head].spacing(3);
            if self.renaming == Some(f.id) {
                group = group.push(
                    row![
                        compact(None, "Done", Btn::Outline, Message::FinishRename),
                        compact(
                            Some(Ic::Trash),
                            "Remove folder",
                            Btn::Ghost,
                            Message::DeleteFolder(f.id)
                        ),
                    ]
                    .spacing(4),
                );
            }
            if open {
                for r in items {
                    group = group.push(self.view_dir_item(r));
                }
            }
            tree = tree.push(group);
        }

        let known: HashSet<Uuid> = self.workspace.folders.iter().map(|f| f.id).collect();
        let loose: Vec<_> = self
            .workspace
            .requests
            .iter()
            .filter(|r| r.folder_id.is_none_or(|id| !known.contains(&id)))
            .filter(matches)
            .collect();
        if !loose.is_empty() {
            shown += loose.len();
            let mut group =
                column![container(nowrap(label("Unfiled").color(MUTED))).padding(4)].spacing(3);
            for r in loose {
                group = group.push(self.view_dir_item(r));
            }
            tree = tree.push(group);
        }
        if shown == 0 && !filter.is_empty() {
            tree = tree.push(container(muted("No APIs match your filter.")).padding(8));
        }

        let top = column![
            row![
                search("Filter APIs...", &self.filter, Message::Filter),
                icon_btn(
                    Ic::PlusLg,
                    Btn::Outline,
                    "New request (Ctrl+N)",
                    Message::NewRequest
                ),
                icon_btn(
                    Ic::FolderPlus,
                    Btn::Outline,
                    "New folder",
                    Message::NewFolder
                ),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            tree,
            hline(),
            column![
                row![
                    icon(Ic::PencilSquare, 13).color(SECONDARY),
                    label("Scratch Pad").color(SECONDARY),
                    spacer(),
                    strong("Local").color(MUTED),
                ]
                .spacing(7)
                .padding([0, 4])
                .align_y(Alignment::Center),
                context(
                    editor(&self.scratch_ed, "Jot down notes here", |a| {
                        Message::Editor(Editor::Scratch, a)
                    })
                    .height(84)
                    .padding(8)
                    .style(editor_style(SURFACE)),
                    Target::Editor(Editor::Scratch),
                ),
            ]
            .spacing(8),
        ]
        .spacing(12)
        .padding(12);

        let footer = container(
            row![
                compact(
                    Some(Ic::Terminal),
                    "Import cURL",
                    Btn::Outline,
                    Message::OpenModal(Modal::Import)
                ),
                spacer(),
                compact(
                    Some(Ic::Share),
                    "Share Docs",
                    Btn::Outline,
                    Message::OpenModal(Modal::Docs)
                ),
            ]
            .align_y(Alignment::Center),
        )
        .padding(12);

        let (panel, target) = match self.history.tab {
            history::SidebarTab::Apis => (El::from(top), Target::Directory),
            history::SidebarTab::History => (self.view_history(), Target::HistoryList),
        };
        let side = container(row![
            column![
                self.view_sidebar_tabs(),
                vscroll(container(panel).width(Length::Fill)).height(Length::Fill),
                hline(),
                footer
            ]
            .width(Length::Fill),
            vline()
        ])
        .width(320)
        .height(Length::Fill)
        .style(fill(SURFACE_LOW));
        context(side, target)
    }

    fn view_dir_item<'a>(&self, r: &'a ApiRequest) -> El<'a> {
        let active = self.active == Some(r.id);
        let item = button(
            row![
                method_tag(r.method).width(44),
                nowrap(small(ellipsis(&r.name, 28)).color(if active { ON_SURFACE } else { MUTED })),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([5, 8])
        .clip(true)
        .style(btn(if active { Btn::Selected } else { Btn::Ghost }))
        .on_press(Message::SelectRequest(r.id));
        context(item, Target::Request(r.id))
    }

    fn view_tabs(&self) -> El<'_> {
        let mut tabs: Rw<'_> = row![].spacing(4).align_y(Alignment::End);
        for &id in &self.tabs {
            let Some(r) = self.by_id(id) else { continue };
            let active = self.active == Some(id);
            let pending = matches!(self.outcomes.get(&id), Some(Outcome::Pending(..)));
            let mut inner = row![method_tag(r.method)]
                .spacing(8)
                .align_y(Alignment::Center);
            inner = inner.push(nowrap(label(ellipsis(&r.name, 24)).color(if active {
                ON_SURFACE
            } else {
                MUTED
            })));
            if pending {
                inner = inner.push(dot(SECONDARY, 6));
            }
            let tab = row![
                button(inner)
                    .padding([7, 0])
                    .style(btn(Btn::Tab))
                    .on_press(Message::SelectRequest(id)),
                mini_btn(Ic::X, MUTED, "Close tab (Ctrl+W)", Message::CloseTab(id)),
            ]
            .spacing(6)
            .align_y(Alignment::Center);
            let tab =
                container(tab)
                    .padding([0, 10])
                    .style(move |_| iced::widget::container::Style {
                        background: active.then(|| SURFACE.into()),
                        border: iced::Border {
                            color: OUTLINE,
                            width: if active { 1.0 } else { 0.0 },
                            radius: iced::border::top(6),
                        },
                        ..Default::default()
                    });
            tabs = tabs.push(
                mouse_area(tab)
                    .on_middle_press(Message::CloseTab(id))
                    .on_right_press(Message::OpenMenu(Target::Tab(id))),
            );
        }
        band(
            row![
                hscroll(
                    row![
                        tabs,
                        mini_btn(
                            Ic::PlusLg,
                            MUTED,
                            "Open new request tab",
                            Message::NewRequest
                        )
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .width(Length::Fill),
                container(
                    row![self.env_settings_btn(), self.env_picker()]
                        .spacing(6)
                        .align_y(Alignment::Center),
                )
                .padding(Padding::default().bottom(4)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            SURFACE_LOW,
            Padding {
                top: 6.0,
                right: 12.0,
                bottom: 0.0,
                left: 12.0,
            },
        )
    }

    fn view_url_bar<'a>(&'a self, r: &'a ApiRequest) -> El<'a> {
        let pending = matches!(self.outcomes.get(&r.id), Some(Outcome::Pending(..)));
        let method = pick(HttpMethod::ALL.to_vec(), Some(r.method), Message::Method)
            .font(MONO_BOLD)
            .text_size(13)
            .padding([8, 12])
            .style(select(SURFACE_LOW, method_color(r.method.as_str()), true));

        let absolute = r.path.starts_with("http://") || r.path.starts_with("https://");
        let path_input = text_input("/path or full URL", &self.url_input(r))
            .id("url-input")
            .on_input(Message::Path)
            .on_paste(Message::PasteUrl)
            .on_submit(Message::Send)
            .font(MONO)
            .size(13)
            .padding([4, 2])
            .width(Length::Fill)
            .style(bare_input(ON_SURFACE));

        let mut url: Rw<'_> = row![]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        if !absolute {
            url = url.push(
                container(self.base_picker(&r.base_url_key, Message::BaseUrl))
                    .width(Length::FillPortion(2))
                    .clip(true),
            );
        }
        url = url
            .push(
                container(path_input)
                    .width(Length::FillPortion(if absolute { 1 } else { 3 }))
                    .clip(true),
            )
            .push(
                container(nowrap(mono("http/1.1").color(MUTED)))
                    .clip(true),
            );

        let send = if pending {
            action(
                Some(Ic::StopFill),
                "Cancel",
                Btn::Danger,
                Some(Message::Cancel(r.id)),
            )
        } else {
            action(Some(Ic::Send), "Send", Btn::Primary, Some(Message::Send))
        };

        band(
            row![
                method,
                context(
                    container(url)
                        .padding([4, 8])
                        .width(Length::Fill)
                        .clip(true)
                        .style(card()),
                    Target::Url,
                ),
                row![
                    tip(send, "Send request (Enter)"),
                    tip(
                        action(None, "Save", Btn::Outline, Some(Message::Save)),
                        "Save workspace (Ctrl+S)"
                    ),
                    action(
                        Some(Ic::Speedometer),
                        "Load Test",
                        Btn::Accent,
                        Some(Message::QuickLoad)
                    ),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            SURFACE,
            [12, 16],
        )
    }

    fn view_request<'a>(&'a self, r: &'a ApiRequest) -> El<'a> {
        let params = r
            .params
            .iter()
            .filter(|p| p.enabled && !p.key.is_empty())
            .count();
        let headers = r
            .headers
            .iter()
            .filter(|h| h.enabled && !h.key.is_empty())
            .count();
        let has_body = r.body.kind != BodyKind::None && !r.body.content.trim().is_empty();

        let tab = |name: &'static str, p: RequestPanel, extra: Option<El<'a>>| -> El<'a> {
            let active = self.panel == p;
            let mut inner = row![nowrap(label(name).color(if active {
                ON_SURFACE
            } else {
                MUTED
            }))]
            .spacing(5)
            .align_y(Alignment::Center);
            if let Some(e) = extra {
                inner = inner.push(e);
            }
            let underline: El<'a> = if active {
                container(Space::new(Length::Fill, 2))
                    .style(fill(PRIMARY))
                    .into()
            } else {
                Space::new(Length::Fill, 2).into()
            };
            mouse_area(
                column![
                    container(inner).padding([2, 2]),
                    Space::with_height(6),
                    underline
                ]
                .width(Length::Shrink),
            )
            .on_press(Message::RequestPanel(p))
            .interaction(mouse::Interaction::Pointer)
            .into()
        };
        let count =
            |n: usize| (n > 0).then(|| -> El<'a> { mono(format!("({n})")).color(PRIMARY).into() });
        let flag = |on: bool| on.then(|| dot(SUCCESS, 6));

        let tabs = row![
            tab("Params", RequestPanel::Params, count(params)),
            tab("Headers", RequestPanel::Headers, count(headers)),
            tab("Body", RequestPanel::Body, flag(has_body)),
            tab(
                "Auth",
                RequestPanel::Auth,
                flag(!matches!(
                    r.auth.auth_type,
                    AuthType::Inherit | AuthType::None
                ))
            ),
            tab(
                "Pre-request",
                RequestPanel::PreRequest,
                flag(!r.pre_request_script.trim().is_empty())
            ),
            tab(
                "Post-response",
                RequestPanel::PostResponse,
                flag(!r.post_response_script.trim().is_empty())
            ),
            tab("Docs", RequestPanel::Docs, None),
        ]
        .spacing(18);

        let panel: El<'a> = match self.panel {
            RequestPanel::Params => self.view_kv(r, false),
            RequestPanel::Headers => self.view_kv(r, true),
            RequestPanel::Body => self.view_body(r),
            RequestPanel::Auth => self.view_auth(r),
            RequestPanel::PreRequest => context(
                editor(
                    &self.pre_ed,
                    "set_env(\"request_id\", \"req-1\")\nset_header(\"X-Request-Id\", env(\"request_id\"))",
                    |a| Message::Editor(Editor::Pre, a),
                )
                .height(Length::Fill),
                Target::Editor(Editor::Pre),
            ),
            RequestPanel::PostResponse => context(
                editor(
                    &self.post_ed,
                    "test(\"Status is 200\", response.status == 200)",
                    |a| Message::Editor(Editor::Post, a),
                )
                .height(Length::Fill),
                Target::Editor(Editor::Post),
            ),
            RequestPanel::Docs => self.view_docs(r),
        };

        column![
            band(
                row![hscroll(tabs).width(Length::Fill), self.view_request_meta(r)]
                    .spacing(12)
                    .align_y(Alignment::Center),
                SURFACE_LOW,
                Padding {
                    top: 6.0,
                    right: 16.0,
                    bottom: 0.0,
                    left: 16.0
                },
            ),
            container(panel)
                .padding([12, 16])
                .width(Length::Fill)
                .height(
                    if matches!(
                        self.panel,
                        RequestPanel::Params | RequestPanel::Headers | RequestPanel::Auth
                    ) {
                        Length::Shrink
                    } else {
                        Length::Fixed(210.0)
                    }
                ),
            hline(),
        ]
        .into()
    }

    fn view_request_meta<'a>(&'a self, r: &'a ApiRequest) -> El<'a> {
        let mut folders = vec![Choice::new(None, "Unfiled")];
        folders.extend(
            self.workspace
                .folders
                .iter()
                .map(|f| Choice::new(Some(f.id), f.name.clone())),
        );
        let sel = folders
            .iter()
            .find(|c| c.value == r.folder_id)
            .or(folders.first())
            .cloned();
        container(
            row![
                text_input("Request name", &r.name)
                    .id("request-name")
                    .on_input(Message::RequestName)
                    .size(12)
                    .font(MEDIUM)
                    .width(150)
                    .padding([3, 6])
                    .style(bare_input(ON_SURFACE)),
                pick(
                    folders,
                    sel,
                    |c: Choice<Option<Uuid>>| Message::MoveRequest(c.value)
                )
                .text_size(11)
                .padding([3, 6])
                .style(select(Color::TRANSPARENT, MUTED, false)),
                mini_btn(
                    Ic::Trash,
                    MUTED,
                    "Delete request",
                    Message::DeleteRequest(r.id)
                ),
            ]
            .spacing(4)
            .padding(Padding::default().bottom(4))
            .align_y(Alignment::Center),
        )
        .into()
    }

    fn view_kv<'a>(&'a self, r: &'a ApiRequest, headers: bool) -> El<'a> {
        let items: Vec<(bool, &str, &str, &str)> = if headers {
            r.headers
                .iter()
                .map(|h| {
                    (
                        h.enabled,
                        h.key.as_str(),
                        h.value.as_str(),
                        h.description.as_str(),
                    )
                })
                .collect()
        } else {
            r.params
                .iter()
                .map(|h| {
                    (
                        h.enabled,
                        h.key.as_str(),
                        h.value.as_str(),
                        h.description.as_str(),
                    )
                })
                .collect()
        };
        let all = !items.is_empty() && items.iter().all(|i| i.0);
        let w = Length::Fill;
        let header = row![
            if items.is_empty() {
                El::from(Space::with_width(40))
            } else {
                checkbox_(all, move |v| Message::KvToggleAll(headers, v))
            },
            table_head(vec![
                (if headers { "Header Name" } else { "Parameter" }, w),
                ("Value", w),
                ("Description", w)
            ]),
            Space::with_width(34),
        ]
        .padding([5, 0])
        .align_y(Alignment::Center);
        let mut rows: Col<'a> = column![table_row(header, SURFACE_LOW)];

        for (i, (on, k, v, d)) in items.iter().enumerate() {
            let cell = |ph: &str, val: &str, f: KvField| {
                let fg = if !on {
                    OUTLINE_STRONG
                } else if val.contains("{{") {
                    SECONDARY
                } else if f == KvField::Description {
                    MUTED
                } else {
                    ON_SURFACE
                };
                text_input(ph, val)
                    .on_input(move |s| Message::KvEdit(headers, i, f, s))
                    .font(if f == KvField::Description {
                        BODY
                    } else {
                        MONO
                    })
                    .size(12)
                    .padding([3, 8])
                    .width(w)
                    .style(bare_input(fg))
            };
            let line = table_row(
                row![
                    checkbox_(*on, move |b| Message::KvToggle(headers, i, b)),
                    cell("name", k, KvField::Key),
                    cell("value", v, KvField::Value),
                    cell("description", d, KvField::Description),
                    container(mini_btn(
                        Ic::X,
                        MUTED,
                        "Remove row",
                        Message::KvDelete(headers, i)
                    ))
                    .center_x(34),
                ]
                .align_y(Alignment::Center),
                SURFACE,
            );
            rows = rows.push(context(line, Target::Kv(headers, Some(i))));
        }
        if items.is_empty() {
            rows = rows.push(table_row(
                container(muted(if headers {
                    "No headers yet."
                } else {
                    "No query parameters yet."
                }))
                .padding([10, 12]),
                SURFACE,
            ));
        }
        column![
            context(
                container(vscroll(table(rows))).max_height(200),
                Target::Kv(headers, None),
            ),
            compact(
                Some(Ic::PlusLg),
                if headers {
                    "Add header"
                } else {
                    "Add parameter"
                },
                Btn::Ghost,
                Message::KvAdd(headers)
            ),
        ]
        .spacing(4)
        .into()
    }

    fn view_body<'a>(&'a self, r: &'a ApiRequest) -> El<'a> {
        let kinds = [
            (BodyKind::None, "None"),
            (BodyKind::Json, "JSON"),
            (BodyKind::Text, "Text"),
            (BodyKind::FormUrlEncoded, "Form URL-encoded"),
        ];
        let mut bar: Rw<'a> = row![].spacing(4).align_y(Alignment::Center);
        for (k, n) in kinds {
            bar = bar.push(compact(
                None,
                n,
                if r.body.kind == k {
                    Btn::Segment
                } else {
                    Btn::Ghost
                },
                Message::BodyKind(k),
            ));
        }
        bar = bar.push(spacer());
        if r.body.kind == BodyKind::Json {
            bar = bar.push(compact(
                Some(Ic::Braces),
                "Format",
                Btn::Ghost,
                Message::FormatBody,
            ));
        }
        let placeholder = match r.body.kind {
            BodyKind::FormUrlEncoded => "key=value&other=1",
            BodyKind::Text => "Plain text body",
            _ => "{\n  \"key\": \"value\"\n}",
        };
        column![
            bar,
            context(
                editor(&self.body_ed, placeholder, |a| Message::Editor(
                    Editor::Body,
                    a
                ))
                .height(Length::Fill),
                Target::Editor(Editor::Body),
            )
        ]
        .spacing(8)
        .into()
    }

    fn view_auth<'a>(&'a self, r: &'a ApiRequest) -> El<'a> {
        let types = vec![
            Choice::new(AuthType::Inherit, "No additional auth"),
            Choice::new(AuthType::Bearer, "Bearer token"),
            Choice::new(AuthType::Basic, "Basic auth"),
            Choice::new(AuthType::ApiKey, "API key"),
            Choice::new(AuthType::Cookie, "Cookie"),
        ];
        let kind = match r.auth.auth_type {
            AuthType::None => AuthType::Inherit,
            t => t,
        };
        let sel = types.iter().find(|c| c.value == kind).cloned();
        let a = &r.auth;
        let f = |name, ph, val: &str, i: u8, secret: bool| {
            labeled(
                name,
                field(ph, val, move |s| Message::AuthField(i, s))
                    .secure(secret && !val.contains("{{")),
            )
        };
        let fields: El<'a> = match kind {
            AuthType::Bearer => f("Token", "{{PB_API_TOKEN}}", &a.bearer_token, 0, true),
            AuthType::Basic => row![
                f("Username", "user", &a.basic_username, 1, false),
                f("Password", "password", &a.basic_password, 2, true),
            ]
            .spacing(12)
            .into(),
            AuthType::ApiKey => column![
                row![
                    f("Key", "X-API-Key", &a.api_key_name, 3, false),
                    f("Value", "value", &a.api_key_value, 4, true),
                ]
                .spacing(12),
                checkbox("Send in header", a.api_key_in_header)
                    .on_toggle(Message::AuthKeyInHeader)
                    .size(14)
                    .text_size(12)
                    .style(check),
            ]
            .spacing(8)
            .into(),
            AuthType::Cookie => row![
                f("Name", "session", &a.cookie_name, 5, false),
                f("Value", "value", &a.cookie_value, 6, true),
            ]
            .spacing(12)
            .into(),
            _ => {
                let note = match r
                    .headers
                    .iter()
                    .find(|h| h.enabled && h.key.eq_ignore_ascii_case("authorization"))
                {
                    Some(h) => format!(
                        "Using the Authorization header already set on this request: {}",
                        h.value
                    ),
                    None => "This request is sent without extra authentication.".into(),
                };
                container(body(note).color(MUTED))
                    .padding(Padding::default().top(24))
                    .into()
            }
        };
        row![
            container(labeled(
                "Auth type",
                pick(types, sel, |c: Choice<AuthType>| Message::AuthType(c.value))
                    .width(Length::Fill)
            ))
            .width(220),
            fields
        ]
        .spacing(16)
        .padding(Padding::default().bottom(8))
        .into()
    }

    fn view_docs<'a>(&'a self, r: &'a ApiRequest) -> El<'a> {
        row![
            column![
                labeled(
                    "Description",
                    field(
                        "What does this endpoint do?",
                        &r.description,
                        Message::Description
                    )
                    .font(BODY)
                ),
                row![
                    compact(
                        Some(Ic::ClockHistory),
                        "Snapshot version",
                        Btn::Outline,
                        Message::Snapshot
                    ),
                    compact(
                        Some(Ic::Copy),
                        "Copy docs",
                        Btn::Outline,
                        Message::Copy(postrs_docs::render_markdown_doc(r))
                    ),
                ]
                .spacing(8),
                muted("Responses are validated against this JSON Schema after each send."),
            ]
            .spacing(10)
            .width(Length::FillPortion(2)),
            container(
                column![
                    label("Response schema"),
                    context(
                        editor(
                            &self.schema_ed,
                            "{ \"type\": \"object\", \"required\": [\"id\"] }",
                            |a| Message::Editor(Editor::Schema, a)
                        )
                        .height(Length::Fill),
                        Target::Editor(Editor::Schema),
                    )
                ]
                .spacing(6)
            )
            .width(Length::FillPortion(3))
            .height(Length::Fill),
        ]
        .spacing(16)
        .height(Length::Fill)
        .into()
    }

    fn view_response<'a>(&'a self, r: &'a ApiRequest) -> El<'a> {
        let outcome = self.outcomes.get(&r.id);
        let mut bar: Rw<'a> = row![nowrap(label("Response").color(ON_SURFACE))]
            .spacing(10)
            .align_y(Alignment::Center);
        if let Some(Outcome::Done(resp)) = outcome {
            bar = bar.push(status_badge(resp.status)).push(nowrap(
                mono(format!("{} ms", resp.duration_ms)).color(ON_SURFACE),
            ));
            if self.response_view != ResponseView::Diff {
                bar = bar
                    .push(mono("·").color(OUTLINE_STRONG))
                    .push(nowrap(mono(format_bytes(resp.size_bytes)).color(MUTED)));
            }
            if resp.from_cache {
                bar = bar.push(badge("CACHED", SECONDARY_CONTAINER, ON_SECONDARY_CONTAINER));
            }
            if self.response_view == ResponseView::Diff {
                if let Some(cmp) = self.view_compare_bar(r.id) {
                    bar = bar.push(cmp);
                }
            }
        }
        bar = row![container(bar).width(Length::Fill).clip(true)]
            .spacing(10)
            .align_y(Alignment::Center);
        if let Some(Outcome::Done(resp)) = outcome {
            bar = bar.push(mini_btn(
                Ic::Copy,
                MUTED,
                "Copy response body",
                Message::Copy(resp.body_text.clone()),
            ));
            let v = self.response_view;
            bar = bar.push(segmented(
                vec![
                    (
                        "Pretty",
                        v == ResponseView::Pretty,
                        Message::ResponseView(ResponseView::Pretty),
                    ),
                    (
                        "Raw",
                        v == ResponseView::Raw,
                        Message::ResponseView(ResponseView::Raw),
                    ),
                    (
                        "Preview",
                        v == ResponseView::Preview,
                        Message::ResponseView(ResponseView::Preview),
                    ),
                    (
                        "Diff",
                        v == ResponseView::Diff,
                        Message::ResponseView(ResponseView::Diff),
                    ),
                ],
                false,
            ));
        }

        let content: El<'a> = match outcome {
            None => empty(
                Ic::Send,
                "No response yet",
                "Send the request to see the status, timing and body here.",
            ),
            Some(Outcome::Pending(..)) => empty(
                Ic::ClockHistory,
                "Sending request…",
                "Waiting for the server to respond.",
            ),
            Some(Outcome::Failed(e)) => container(
                container(
                    row![
                        icon(Ic::XCircle, 16).color(PRIMARY),
                        column![
                            strong("Request failed").size(13).color(PRIMARY),
                            body(e.clone()).color(ON_SURFACE),
                            muted("Check the base URL, your connection, proxy and SSL settings."),
                        ]
                        .spacing(6),
                    ]
                    .spacing(12),
                )
                .padding(16)
                .width(Length::Fill)
                .style(boxed(DANGER_BG, PRIMARY_CONTAINER, 6.0)),
            )
            .height(Length::Fill)
            .into(),
            Some(Outcome::Done(_)) if self.response_view == ResponseView::Diff => {
                self.view_diff(r.id)
            }
            Some(Outcome::Done(resp)) => {
                let mut col: Col<'a> = column![].spacing(8).height(Length::Fill);
                if !resp.test_results.is_empty() {
                    let mut tests: Rw<'a> = row![].spacing(6);
                    for (name, ok) in &resp.test_results {
                        let (bg, fg) = if *ok {
                            (SUCCESS_CONTAINER, ON_SUCCESS_CONTAINER)
                        } else {
                            (PRIMARY_CONTAINER, ON_PRIMARY_CONTAINER)
                        };
                        tests = tests.push(badge(
                            format!(
                                "{} {}",
                                if *ok { "PASS" } else { "FAIL" },
                                ellipsis(name, 70)
                            ),
                            bg,
                            fg,
                        ));
                    }
                    col = col.push(tests.wrap());
                }
                for l in resp.script_logs.iter().take(3) {
                    col = col.push(mono(format!("> {}", ellipsis(l, 160))).color(MUTED));
                }
                if self.response_view == ResponseView::Preview {
                    col = col.push(self.view_preview(resp));
                } else if resp.body_text.is_empty() {
                    col = col.push(empty(
                        Ic::FileEarmarkText,
                        "Empty body",
                        "The server returned no response body.",
                    ));
                } else {
                    if resp.body_text.len() > RESPONSE_LIMIT {
                        col = col.push(muted(
                            "Showing the first 100 KB. Use copy to get the full body.",
                        ));
                    }
                    col = col.push(
                        editor(&self.response_ed, "", |a| {
                            Message::Editor(Editor::Response, a)
                        })
                        .height(Length::Fill),
                    );
                }
                col.into()
            }
        };

        context(
            column![
                band(container(bar).center_y(28), SURFACE_LOW, [8, 16]),
                container(content)
                    .padding([12, 16])
                    .width(Length::Fill)
                    .height(Length::Fill),
            ]
            .height(Length::Fill),
            Target::Response,
        )
    }

    fn view_preview<'a>(&'a self, resp: &'a ExecutedRequest) -> El<'a> {
        let mut rows: Col<'a> = column![table_row(
            container(table_head(vec![
                ("Response header", Length::FillPortion(2)),
                ("Value", Length::FillPortion(5))
            ]))
            .padding([5, 0]),
            SURFACE_LOW,
        )];
        rows = rows.push(table_row(
            row![
                container(mono("Request URL").color(MUTED))
                    .width(Length::FillPortion(2))
                    .padding([0, 8]),
                container(mono(resp.url.clone()).color(SECONDARY))
                    .width(Length::FillPortion(5))
                    .padding([0, 8]),
            ]
            .padding([4, 0]),
            SURFACE,
        ));
        for (k, v) in &resp.headers {
            rows = rows.push(table_row(
                row![
                    container(mono(k.as_str()).color(MUTED))
                        .width(Length::FillPortion(2))
                        .padding([0, 8]),
                    container(mono(v.as_str()))
                        .width(Length::FillPortion(5))
                        .padding([0, 8]),
                ]
                .padding([4, 0]),
                SURFACE,
            ));
        }

        let mut summary = String::new();
        match serde_json::from_str::<serde_json::Value>(&resp.body_text) {
            Ok(serde_json::Value::Object(m)) => {
                for (k, v) in m.iter().take(40) {
                    let s = match v {
                        serde_json::Value::Array(a) => format!("[{}]", plural(a.len(), "item")),
                        serde_json::Value::Object(o) => format!("{{{}}}", plural(o.len(), "field")),
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    summary.push_str(&format!("{k}: {}\n", ellipsis(&s, 120)));
                }
            }
            Ok(serde_json::Value::Array(a)) => {
                summary = format!("Array with {}", plural(a.len(), "item"))
            }
            Ok(v) => summary = v.to_string(),
            Err(_) => {
                summary = resp.body_text.chars().take(2000).collect();
            }
        }

        row![
            container(vscroll(table(rows)))
                .width(Length::FillPortion(3))
                .height(Length::Fill),
            container(
                column![
                    strong("Body summary"),
                    vscroll(container(mono(summary).line_height(1.6)).width(Length::Fill))
                        .height(Length::Fill)
                ]
                .spacing(8)
            )
            .padding(12)
            .width(Length::FillPortion(2))
            .height(Length::Fill)
            .style(inset()),
        ]
        .spacing(12)
        .height(Length::Fill)
        .into()
    }
}
