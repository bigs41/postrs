use iced::alignment::Horizontal;
use iced::widget::{progress_bar, scrollable, text_input};
use iced::Padding;

use chrono::Local;
use postrs_http::TrafficLogEntry;
use postrs_load::{LoadReport, StepStats, TimelinePoint};

use super::*;
use iced::widget::column;

fn case_tone(s: &str) -> Color {
    match s {
        "PASS" => SUCCESS,
        "FAIL" => PRIMARY,
        "LOOP" => SECONDARY,
        "RUN" => WARNING,
        _ => OUTLINE_STRONG,
    }
}

fn kind_tag(kind: &StepKind) -> (&'static str, Color, Color) {
    if single_child_loop(kind).is_some() {
        return ("API", WARNING_CONTAINER, ON_WARNING_CONTAINER);
    }
    match kind {
        StepKind::ApiCall { .. } => ("API", WARNING_CONTAINER, ON_WARNING_CONTAINER),
        StepKind::Assert { .. } => ("ASSERT", PRIMARY_CONTAINER, ON_PRIMARY_CONTAINER),
        StepKind::Wait { .. } | StepKind::Delay { .. } => {
            ("WAIT", WARNING_CONTAINER, ON_WARNING_CONTAINER)
        }
        StepKind::Loop { .. } | StepKind::ForEach { .. } => {
            ("LOOP", SECONDARY_CONTAINER, ON_SECONDARY_CONTAINER)
        }
        StepKind::Condition { .. } => ("IF", SECONDARY_CONTAINER, ON_SECONDARY_CONTAINER),
        StepKind::Group { .. } => ("SUB", SECONDARY_CONTAINER, ON_SECONDARY_CONTAINER),
        StepKind::CaseRef { .. } => ("CASE", SECONDARY_CONTAINER, ON_SECONDARY_CONTAINER),
        StepKind::Script { .. } => ("SCRIPT", SUCCESS_CONTAINER, ON_SUCCESS_CONTAINER),
        StepKind::Extract { .. } => ("EXTRACT", SURFACE_HIGH, ON_SURFACE),
    }
}

impl PulseBenchApp {
    pub(super) fn view_load(&self) -> El<'_> {
        let main = match self.case() {
            Some(c) => self.view_case(c),
            None => context(
                empty(
                    Ic::Speedometer,
                    "No load test cases",
                    "Create one with the + button in the sidebar.",
                ),
                Target::Cases,
            ),
        };
        row![self.view_case_tree(), main_pane(main)]
            .height(Length::Fill)
            .into()
    }

    fn view_case_tree(&self) -> El<'_> {
        let filter = self.case_filter.trim().to_lowercase();
        let mut folders: Vec<&str> = Vec::new();
        for c in &self.cases {
            if !folders.contains(&c.folder.as_str()) {
                folders.push(&c.folder);
            }
        }
        let mut tree: Col<'_> = column![].spacing(8);
        for name in folders {
            let items: Vec<(usize, &LoadCase)> = self
                .cases
                .iter()
                .enumerate()
                .filter(|(_, c)| c.folder == name)
                .filter(|(_, c)| filter.is_empty() || c.name.to_lowercase().contains(&filter))
                .collect();
            if items.is_empty() {
                continue;
            }
            let open = !self.collapsed_cases.contains(name) || !filter.is_empty();
            let display = if name.is_empty() { "Ungrouped" } else { name };
            let head = button(
                row![
                    icon(
                        if open {
                            Ic::ChevronDown
                        } else {
                            Ic::ChevronRight
                        },
                        11
                    )
                    .color(MUTED),
                    nowrap(label(ellipsis(display, 28)).color(if open {
                        ON_SURFACE
                    } else {
                        MUTED
                    })),
                    spacer(),
                    mono(items.len().to_string()).color(MUTED),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([4, 4])
            .style(btn(Btn::Ghost))
            .on_press(Message::ToggleCaseFolder(name.to_string()));
            let mut group = column![context(head, Target::CaseFolder(name.to_string()))].spacing(4);
            if open {
                let mut leaves: Col<'_> = column![].spacing(3);
                for (i, c) in items {
                    let active = i == self.case_index;
                    let tone = case_tone(&c.status_label);
                    let status_color = if tone == OUTLINE_STRONG { MUTED } else { tone };
                    let item = button(
                        row![
                            dot(tone, 6),
                            nowrap(small(ellipsis(&c.name, 24)).color(if active {
                                ON_SURFACE
                            } else {
                                MUTED
                            })),
                            spacer(),
                            nowrap(mono(c.status_label.clone()).color(status_color)),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([5, 8])
                    .clip(true)
                    .style(btn(if active { Btn::Selected } else { Btn::Ghost }))
                    .on_press(Message::SelectCase(i));
                    leaves = leaves.push(context(item, Target::Case(i)));
                }
                group = group.push(container(leaves).padding(Padding::default().left(14)));
            }
            tree = tree.push(group);
        }

        let top = column![
            row![
                search(
                    "Filter test cases...",
                    &self.case_filter,
                    Message::CaseFilter
                ),
                icon_btn(Ic::PlusLg, Btn::Outline, "New test case", Message::NewCase),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            container(
                row![
                    icon(Ic::DiagramThree, 13).color(SECONDARY),
                    label("Load Test Cases"),
                    spacer(),
                    mono(self.cases.len().to_string()).color(MUTED)
                ]
                .spacing(7)
                .align_y(Alignment::Center)
            )
            .padding([0, 4]),
            hline(),
            tree,
        ]
        .spacing(10)
        .padding(12);

        let dataset = self
            .case()
            .and_then(|c| c.data_sets.first())
            .map(|d| ellipsis(&d.name, 24))
            .unwrap_or_else(|| "None".into());
        let footer = container(
            row![
                strong("Active Dataset").color(MUTED),
                spacer(),
                mono(dataset).color(SECONDARY)
            ]
            .align_y(Alignment::Center),
        )
        .padding(12)
        .width(Length::Fill)
        .style(fill(SURFACE));
        context(sidebar(top, footer), Target::Cases)
    }

    fn view_case<'a>(&'a self, c: &'a LoadCase) -> El<'a> {
        let target = self
            .selected_step
            .and_then(|i| c.steps.get(i))
            .and_then(api_call)
            .or_else(|| c.steps.iter().find_map(|s| single_child_loop(&s.kind)))
            .or_else(|| {
                c.steps
                    .iter()
                    .filter(|s| s.enabled)
                    .filter_map(api_call)
                    .find(|r| r.method != HttpMethod::GET)
            })
            .or_else(|| c.steps.iter().find_map(api_call));
        let mut left: Rw<'a> = row![]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Length::Fill);
        match target {
            Some(r) => {
                let url = container(
                    row![
                        self.base_picker(&r.base_url_key, Message::LoadBaseUrl),
                        container(nowrap(text(r.path.clone()).font(MONO).size(13)))
                            .width(Length::Fill)
                            .clip(true),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([4, 8])
                .width(Length::Fill)
                .style(card());
                left = left
                    .push(badge(
                        r.method.as_str(),
                        PRIMARY_CONTAINER,
                        ON_PRIMARY_CONTAINER,
                    ))
                    .push(url);
            }
            None => left = left.push(muted("Add an API step to choose a target.")),
        }

        let p = c.profile.preset;
        let preset = |n: &'static str, k: ProfilePreset| (n, p == k, Message::Preset(k));
        let run = if self.running.is_some() {
            action(
                Some(Ic::StopFill),
                "Stop",
                Btn::Danger,
                Some(Message::StopLoad),
            )
        } else {
            action(
                Some(Ic::PlayFill),
                "Run Load Test",
                Btn::Primary,
                Some(Message::RunLoad),
            )
        };
        let bar = container(
            row![
                left,
                segmented(
                    vec![
                        preset("Smoke", ProfilePreset::Smoke),
                        preset("Ramp-Up", ProfilePreset::RampUp),
                        preset("Spike", ProfilePreset::Spike),
                        preset("Soak", ProfilePreset::Soak),
                    ],
                    true,
                ),
                run
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding(12)
        .style(inset());

        let mut tabs: Rw<'a> = row![].spacing(4);
        for (n, t) in [
            ("Steps", LoadPanel::Steps),
            ("Test Data", LoadPanel::TestData),
            ("Report", LoadPanel::Report),
            ("CICD", LoadPanel::Cicd),
            ("Settings", LoadPanel::Settings),
        ] {
            let active = self.load_panel == t;
            tabs = tabs.push(
                button(nowrap(if active { strong(n) } else { label(n) }))
                    .padding([6, 12])
                    .style(btn(if active { Btn::Selected } else { Btn::Ghost }))
                    .on_press(Message::LoadPanel(t)),
            );
        }
        let tabs = container(tabs).padding(3).style(inset());

        let case_name = text_input("Case name", &c.name)
            .id("case-name")
            .on_input(Message::CaseName)
            .font(HEADLINE)
            .size(16)
            .width(((c.name.chars().count() as f32) * 8.6 + 16.0).clamp(100.0, 300.0))
            .padding([2, 6])
            .style(bare_input(ON_SURFACE));
        let nav = row![
            tabs,
            spacer(),
            context(case_name, Target::Case(self.case_index)),
            container(nowrap(mono(plural(c.steps.len(), "step")).color(MUTED)))
                .padding([3, 8])
                .style(pill(SECONDARY_CONTAINER, 4.0)),
            self.env_picker(),
            self.env_settings_btn(),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let panel = match self.load_panel {
            LoadPanel::Steps => self.view_steps(c),
            LoadPanel::TestData => self.view_data(c),
            LoadPanel::Report => self.view_report(c),
            LoadPanel::Cicd => self.view_cicd(c),
            LoadPanel::Settings => self.view_load_settings(c),
        };

        column![
            bar,
            column![nav, hline()].spacing(6),
            vscroll(container(panel).padding(Padding {
                right: 10.0,
                bottom: 16.0,
                ..Padding::ZERO
            }))
            .height(Length::Fill),
        ]
        .spacing(12)
        .padding(16)
        .into()
    }

    fn view_steps<'a>(&'a self, c: &'a LoadCase) -> El<'a> {
        let mut list: Col<'a> = column![].spacing(6);
        if c.steps.is_empty() {
            list = list.push(context(
                container(muted("This case has no steps yet. Add an API call below."))
                    .padding(16)
                    .width(Length::Fill)
                    .style(inset()),
                Target::Steps,
            ));
        }
        for (i, s) in c.steps.iter().enumerate() {
            list = list.push(self.view_step(i, s));
        }
        list = list.push(
            button(
                container(
                    row![
                        icon(Ic::PlusLg, 14),
                        text("Add Steps").font(SEMIBOLD).size(13)
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .center_x(Length::Fill),
            )
            .width(Length::Fill)
            .padding([9, 12])
            .style(btn(Btn::Link))
            .on_press(Message::ToggleAddSteps),
        );
        if self.add_steps {
            list = list.push(container(self.view_palette()).center_x(Length::Fill));
        }
        list.into()
    }

    fn describe(&self, s: &FlowStep) -> String {
        match &s.kind {
            StepKind::ApiCall { request } => request.path.clone(),
            StepKind::Assert { expr } => expr.clone(),
            StepKind::Wait { millis } | StepKind::Delay { millis } => format!("Wait {millis}ms"),
            StepKind::Loop { count, child_steps } => {
                format!("Repeat {} step(s) ×{count}", child_steps.len())
            }
            StepKind::ForEach { data_set_name, .. } => format!("For each row in {data_set_name}"),
            StepKind::Condition {
                expr, then_steps, ..
            } => {
                let then = then_steps
                    .first()
                    .map(|t| self.describe(t))
                    .unwrap_or_default();
                format!("if {expr} then {then}")
            }
            StepKind::Group { steps } => steps
                .first()
                .map(|t| format!("Subproc: {}", self.describe(t)))
                .unwrap_or_else(|| "Empty subproc".into()),
            StepKind::Script { source } => source.clone(),
            StepKind::CaseRef { case_id } => self
                .cases
                .iter()
                .find(|c| c.id == *case_id)
                .map(|c| format!("Ref: {}", c.name))
                .unwrap_or_else(|| "Missing test case".into()),
            StepKind::Extract {
                var_name,
                json_path,
            } => format!("{var_name} = {json_path}"),
        }
    }

    fn view_step<'a>(&'a self, i: usize, s: &'a FlowStep) -> El<'a> {
        let selected = self.selected_step == Some(i);
        let dragging = self.dragging == Some(i);
        let looped = single_child_loop(&s.kind);
        let (tag, bg, fg) = kind_tag(&s.kind);
        let (bg, fg) = if s.enabled {
            (bg, fg)
        } else {
            (SURFACE_CONTAINER, OUTLINE_STRONG)
        };
        let text_color = if s.enabled {
            ON_SURFACE
        } else {
            OUTLINE_STRONG
        };

        let grip =
            mouse_area(container(icon(Ic::GripVertical, 14).color(OUTLINE_STRONG)).padding(2))
                .on_press(Message::DragStart(i))
                .interaction(if dragging {
                    mouse::Interaction::Grabbing
                } else {
                    mouse::Interaction::Grab
                });

        let num = container(text((i + 1).to_string()).font(MONO).size(11).color(MUTED))
            .center(22)
            .style(boxed(SURFACE, OUTLINE, 11.0));

        let mut summary: Rw<'a> = row![badge(tag, bg, fg)]
            .spacing(10)
            .align_y(Alignment::Center);
        let api = match &s.kind {
            StepKind::ApiCall { request } => Some(request),
            _ => looped,
        };
        match api {
            Some(r) => {
                let m = method_tag(r.method).width(44);
                let m = if s.enabled {
                    m
                } else {
                    m.color(OUTLINE_STRONG)
                };
                summary = summary
                    .push(m)
                    .push(nowrap(mono(r.path.clone()).color(text_color)));
                match &s.kind {
                    StepKind::ForEach { data_set_name, .. } => {
                        let n = if self
                            .case()
                            .and_then(|c| c.data_sets.first())
                            .is_some_and(|d| &d.name == data_set_name)
                        {
                            self.data_preview.len()
                        } else {
                            0
                        };
                        summary = summary.push(badge(
                            format!("Loop ×{n} ({data_set_name})"),
                            SECONDARY_CONTAINER,
                            ON_SECONDARY_CONTAINER,
                        ));
                    }
                    StepKind::Loop { count, .. } => {
                        summary = summary.push(badge(
                            format!("Loop ×{count}"),
                            SECONDARY_CONTAINER,
                            ON_SECONDARY_CONTAINER,
                        ));
                    }
                    _ => {}
                }
            }
            None => summary = summary.push(nowrap(mono(self.describe(s)).color(text_color))),
        }

        let mut line: Rw<'a> = row![
            tip(grip, "Drag to reorder"),
            num,
            toggle(s.enabled, 16, move |_| Message::ToggleStep(i)),
            button(container(summary).width(Length::Fill).clip(true))
                .width(Length::Fill)
                .padding([3, 0])
                .style(btn(Btn::Tab))
                .on_press(Message::SelectStep(Some(i))),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        if selected {
            line = line
                .push(mini_btn(
                    Ic::ArrowUp,
                    MUTED,
                    "Move up",
                    Message::MoveStep(i, -1),
                ))
                .push(mini_btn(
                    Ic::ArrowDown,
                    MUTED,
                    "Move down",
                    Message::MoveStep(i, 1),
                ))
                .push(mini_btn(
                    Ic::Trash,
                    PRIMARY,
                    "Remove step",
                    Message::DeleteStep(i),
                ));
        }
        if api.is_some() {
            let tone = if !s.enabled {
                OUTLINE_STRONG
            } else if looped.is_some() {
                SECONDARY
            } else {
                SUCCESS
            };
            line = line.push(mini_btn(
                Ic::ArrowRepeat,
                tone,
                "Cycle loop mode: rows, ×3, off",
                Message::StepLoop(i),
            ));
        } else if matches!(s.kind, StepKind::Assert { .. }) {
            line = line.push(container(icon(Ic::CheckCircle, 14).color(SUCCESS)).padding(4));
        }

        let mut col = column![line].spacing(10);
        if selected {
            if let Some(ed) = self.view_step_editor(s) {
                col = col.push(hline()).push(ed);
            }
        }
        let outline = if selected || dragging || looped.is_some() {
            SECONDARY
        } else {
            OUTLINE
        };
        let card = container(col)
            .padding([8, 12])
            .width(Length::Fill)
            .style(boxed(SURFACE_LOW, outline, 6.0));
        let mut area = mouse_area(card).on_right_press(Message::OpenMenu(Target::Step(i)));
        if self.dragging.is_some() {
            area = area.on_enter(Message::DragOver(i));
        }
        area.into()
    }

    pub(super) fn view_step_editor<'a>(&'a self, s: &'a FlowStep) -> Option<El<'a>> {
        let one = |name, ph: &str| labeled(name, field(ph, &self.buffers.step, Message::StepValue));
        let two =
            |name, ph: &str| labeled(name, field(ph, &self.buffers.step2, Message::StepValue2));
        Some(match &s.kind {
            StepKind::ApiCall { request } => row![
                container(labeled(
                    "Method",
                    pick(
                        HttpMethod::ALL.to_vec(),
                        Some(request.method),
                        Message::StepMethod
                    )
                    .width(Length::Fill)
                    .font(MONO_BOLD)
                ))
                .width(130),
                one("Path", "/v1/resource/{{id}}"),
            ]
            .spacing(12)
            .into(),
            StepKind::Loop { .. } => {
                let mut r = row![container(one("Repeat count", "3")).width(140)].spacing(12);
                if single_child_loop(&s.kind).is_some() {
                    r = r.push(two("Path", "/v1/resource"));
                }
                r.into()
            }
            StepKind::ForEach { .. } if single_child_loop(&s.kind).is_some() => {
                two("Path", "/v1/resource")
            }
            StepKind::Wait { .. } | StepKind::Delay { .. } => one("Wait (ms)", "250"),
            StepKind::Assert { .. } => one("Assertion", "status == 200 && latency < 100ms"),
            StepKind::Condition { .. } => one("Run when", "status == 200"),
            StepKind::Script { .. } => one("Script", "set_env(\"key\", \"value\")"),
            StepKind::Extract { .. } => {
                row![one("Variable", "value"), two("JSON path", "$.data.id")]
                    .spacing(12)
                    .into()
            }
            _ => return None,
        })
    }

    fn view_palette(&self) -> El<'_> {
        let opt = |ic: Ic, color: Color, name: &'static str, t: StepTemplate| -> El<'_> {
            let picker = matches!(t, StepTemplate::Http | StepTemplate::CaseRef);
            let open = self.add_picker == Some(t);
            let mut r = row![
                icon(ic, 13).color(color),
                nowrap(small(name).color(ON_SURFACE))
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            if picker {
                r = r.push(spacer()).push(
                    icon(
                        if open {
                            Ic::ChevronDown
                        } else {
                            Ic::ChevronRight
                        },
                        11,
                    )
                    .color(MUTED),
                );
            }
            button(r)
                .width(Length::Fill)
                .padding([6, 8])
                .style(btn(if open { Btn::Segment } else { Btn::Ghost }))
                .on_press(Message::AddStep(t))
                .into()
        };
        fn group<'a>(name: &'static str, items: Vec<El<'a>>) -> El<'a> {
            column![
                container(strong(name).color(MUTED)).padding([0, 8]),
                iced::widget::Column::with_children(items).spacing(2)
            ]
            .spacing(6)
            .width(Length::Fill)
            .into()
        }
        let groups = row![
            group(
                "Request/Scene",
                vec![
                    opt(Ic::Globe, WARNING, "HTTP", StepTemplate::Http),
                    opt(
                        Ic::Link,
                        SECONDARY,
                        "Reference test cases",
                        StepTemplate::CaseRef
                    ),
                ]
            ),
            group(
                "Flow",
                vec![
                    opt(
                        Ic::SignpostSplit,
                        SECONDARY,
                        "Condition",
                        StepTemplate::Condition
                    ),
                    opt(Ic::ArrowRepeat, SECONDARY, "Loop", StepTemplate::Loop),
                    opt(
                        Ic::DiagramThree,
                        SECONDARY,
                        "Subproc",
                        StepTemplate::Subproc
                    ),
                    opt(Ic::Clock, WARNING, "Wait", StepTemplate::Wait),
                ]
            ),
            group(
                "Other",
                vec![
                    opt(Ic::PatchCheck, PRIMARY, "Assert", StepTemplate::Assert),
                    opt(Ic::CodeSlash, SUCCESS, "Script", StepTemplate::Script),
                    opt(
                        Ic::Database,
                        SECONDARY,
                        "Extract variable",
                        StepTemplate::Extract
                    ),
                ]
            ),
        ]
        .spacing(16);

        let mut col = column![groups].spacing(10);
        let mut picks: Col<'_> = column![].spacing(2);
        match self.add_picker {
            Some(StepTemplate::Http) => {
                for (i, r) in self.workspace.requests.iter().enumerate() {
                    picks = picks.push(
                        button(
                            row![
                                method_tag(r.method).width(44),
                                small(r.name.clone()),
                                spacer(),
                                mono(ellipsis(&r.path, 40)).color(MUTED)
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding([5, 8])
                        .style(btn(Btn::Tab))
                        .on_press(Message::AddRequestStep(i)),
                    );
                }
            }
            Some(_) => {
                for (i, c) in self
                    .cases
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != self.case_index)
                {
                    picks = picks.push(
                        button(row![icon(Ic::Link, 12), small(c.name.clone())].spacing(8))
                            .width(Length::Fill)
                            .padding([5, 8])
                            .style(btn(Btn::Tab))
                            .on_press(Message::AddCaseRef(i)),
                    );
                }
            }
            None => {}
        }
        if self.add_picker.is_some() {
            col = col
                .push(hline())
                .push(container(vscroll(picks)).max_height(200));
        }
        container(col)
            .padding(12)
            .max_width(720)
            .style(boxed(SURFACE, OUTLINE_STRONG, 8.0))
            .into()
    }

    fn view_data<'a>(&'a self, c: &'a LoadCase) -> El<'a> {
        let actions = row![
            icon(Ic::Table, 15).color(SECONDARY),
            heading("Test Data (Loop)"),
            badge(
                plural(self.data_preview.len(), "row"),
                SECONDARY_CONTAINER,
                ON_SECONDARY_CONTAINER
            ),
            spacer(),
            action(
                Some(Ic::Upload),
                "Import CSV / JSON / XML",
                Btn::Outline,
                Some(Message::ImportData)
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let Some(ds) = c.data_sets.first() else {
            return column![
                actions,
                container(empty(
                    Ic::Table,
                    "No dataset",
                    "Import a CSV, JSON or XML file to feed variables into each iteration."
                ))
                .height(280)
                .width(Length::Fill)
                .style(inset())
            ]
            .spacing(12)
            .into();
        };
        let columns = self.data_cols.clone();
        let vars = columns
            .iter()
            .map(|k| format!("{{{{{k}}}}}"))
            .collect::<Vec<_>>()
            .join(" · ");
        let mut head: Rw<'_> = row![container(strong("#").color(MUTED))
            .width(48)
            .padding([0, 8])];
        for k in &columns {
            head = head.push(
                container(nowrap(strong(ellipsis(k, 24)).color(MUTED)))
                    .width(Length::Fill)
                    .padding([0, 8])
                    .clip(true),
            );
        }
        let mut rows: Col<'_> = column![table_row(container(head).padding([6, 0]), SURFACE_LOW)];
        for (i, data) in self.data_preview.iter().enumerate().take(200) {
            let mut r: Rw<'_> = row![container(mono((i + 1).to_string()).color(MUTED))
                .width(48)
                .padding([0, 8])];
            for k in &columns {
                let v = data.get(k).map(String::as_str).unwrap_or("");
                r = r.push(
                    container(nowrap(mono(v.to_string())))
                        .width(Length::Fill)
                        .padding([0, 8])
                        .clip(true),
                );
            }
            rows = rows.push(table_row(container(r).padding([5, 0]), SURFACE));
        }
        column![
            actions.push(icon_btn(
                Ic::Trash,
                Btn::Outline,
                "Remove dataset",
                Message::RemoveData
            )),
            row![
                mono(ds.name.clone()).color(SECONDARY),
                muted(format!("Variables: {vars}"))
            ]
            .spacing(12),
            table(rows),
        ]
        .spacing(12)
        .into()
    }

    pub(super) fn data_columns(&self) -> Vec<String> {
        if let Some(DataSource::CsvFile { path }) = self
            .case()
            .and_then(|c| c.data_sets.first())
            .map(|d| &d.source)
        {
            if let Ok(file) = std::fs::File::open(path) {
                use std::io::BufRead;
                if let Some(Ok(first)) = std::io::BufReader::new(file).lines().next() {
                    let cols: Vec<String> = first
                        .split(',')
                        .map(|s| s.trim().trim_matches('"').to_string())
                        .collect();
                    if cols
                        .iter()
                        .all(|c| self.data_preview.first().is_some_and(|r| r.contains_key(c)))
                    {
                        return cols;
                    }
                }
            }
        }
        let mut cols: Vec<String> = self
            .data_preview
            .first()
            .map(|r| r.keys().cloned().collect())
            .unwrap_or_default();
        cols.sort();
        cols
    }

    fn view_report<'a>(&'a self, c: &'a LoadCase) -> El<'a> {
        let live = self
            .running
            .as_ref()
            .filter(|run| run.case_id == c.id);
        let report = self.reports.get(&c.name);
        let header = self.report_header_card(c, live, report);
        let tabs = report_subtabs(self.load_report_tab);

        let body: El<'a> = if let Some(run) = live {
            self.report_body_live(run)
        } else if let Some(r) = report {
            self.report_body_saved(c, r)
        } else {
            container(
                column![
                    report_profile_fields(self),
                    hline(),
                    container(empty(
                        Ic::Activity,
                        "No report yet",
                        "Run the load test to see live progress, charts, failures and per-endpoint breakdown.",
                    ))
                    .height(280),
                ]
                .spacing(14),
            )
            .padding(16)
            .style(card())
            .into()
        };

        column![header, tabs, body].spacing(12).into()
    }

    fn report_header_card<'a>(
        &'a self,
        c: &'a LoadCase,
        live: Option<&Running>,
        report: Option<&LoadReport>,
    ) -> El<'a> {
        let env = self.env_name();
        let vus = c.profile.virtual_users;
        let dur = format_duration(c.profile.duration_secs);
        let ramp = format_duration(c.profile.ramp_up_secs);
        let context = row![
            nowrap(label(env).color(SECONDARY)),
            mono("·").color(OUTLINE_STRONG),
            mono(format!("{vus} VU")).color(ON_SURFACE),
            mono("·").color(OUTLINE_STRONG),
            mono(dur).color(ON_SURFACE),
            mono("·").color(OUTLINE_STRONG),
            mono(format!("Ramp {ramp}")).color(MUTED),
            mono("·").color(OUTLINE_STRONG),
            container(nowrap(label(&c.name).color(ON_SURFACE)))
                .width(Length::Fill)
                .clip(true),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let (progress_label, progress_val, progress_max, chips) = if let Some(run) = live {
            let elapsed = run.started.elapsed().as_secs_f32();
            let max = run.duration.max(1) as f32;
            let (total, errors) = run.monitor.totals();
            let bytes = run.monitor.total_bytes();
            let pct_done = (elapsed / max * 100.0).clamp(0.0, 100.0);
            let label = format!(
                "Progress: Running load test — {:.0}% complete ({:.0}s / {})",
                pct_done,
                elapsed,
                format_duration(run.duration)
            );
            let chips = report_metric_chips(vus, total, errors, bytes, elapsed);
            (label, elapsed, max, chips)
        } else if let Some(r) = report {
            let bytes_est = (r.total_requests as u64).saturating_mul(900);
            let label = if r.passed_sla {
                "Progress: Completed — report ready".into()
            } else {
                "Progress: Completed — review failures and SLA".into()
            };
            let chips = report_metric_chips(
                vus,
                r.total_requests,
                r.total_errors,
                bytes_est,
                r.duration_secs as f32,
            );
            (label, r.duration_secs as f32, r.duration_secs.max(1.0) as f32, chips)
        } else {
            (
                "Progress: Ready to run".into(),
                0.0_f32,
                1.0,
                report_metric_chips(vus, 0, 0, 0, 0.0),
            )
        };

        container(
            column![
                context,
                row![container(nowrap(strong(progress_label).size(13)).width(Length::Fill)).clip(true)]
                    .spacing(8)
                    .align_y(Alignment::Center),
                progress_bar(0.0..=progress_max, progress_val).height(6),
                chips,
            ]
            .spacing(10),
        )
        .padding([14, 16])
        .width(Length::Fill)
        .style(card())
        .into()
    }

    fn report_body_live<'a>(&'a self, run: &'a Running) -> El<'a> {
        let elapsed = run.started.elapsed().as_secs_f32();
        let (total, errors) = run.monitor.totals();
        let (avg, min, max) = run.monitor.latency_summary();
        let rps = if elapsed > 0.0 {
            total as f64 / f64::from(elapsed)
        } else {
            0.0
        };
        let timeline: Vec<TimelinePoint> = run
            .monitor
            .timeline_buckets(run.started_at)
            .into_iter()
            .map(|(second, rps, p95_ms)| TimelinePoint {
                second,
                rps,
                p95_ms,
            })
            .collect();
        let peak = timeline.iter().map(|p| p.rps).fold(0.0, f64::max);
        let steps = live_step_stats(&run.monitor);
        let log = run.monitor.recent(80);

        self.report_tab_content(
            total,
            errors,
            avg,
            min as f64,
            max as f64,
            rps,
            peak,
            run.monitor.total_bytes(),
            elapsed,
            run.duration as f64,
            run.vus,
            &timeline,
            &steps,
            &log,
            None,
        )
    }

    fn report_body_saved<'a>(&'a self, c: &'a LoadCase, r: &'a LoadReport) -> El<'a> {
        let peak = r.timeline.iter().map(|p| p.rps).fold(0.0, f64::max);
        let sla = if r.sla_p95_ms > 0 {
            r.sla_p95_ms
        } else {
            c.profile.sla_p95_ms
        };
        let avg = if r.total_requests > 0 {
            (r.p50_ms + r.p95_ms) / 2.0
        } else {
            0.0
        };
        let steps: Vec<(String, StepStats)> = r.step_stats.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        self.report_tab_content(
            r.total_requests,
            r.total_errors,
            avg,
            r.p50_ms.min(r.max_ms),
            r.max_ms,
            r.throughput_rps,
            peak,
            r.total_requests.saturating_mul(900) as u64,
            r.duration_secs as f32,
            r.duration_secs,
            c.profile.virtual_users,
            &r.timeline,
            &steps,
            &[],
            Some(sla),
        )
    }

    fn report_tab_content<'a>(
        &'a self,
        total: u64,
        errors: u64,
        avg_ms: f64,
        min_ms: f64,
        max_ms: f64,
        tps: f64,
        peak_tps: f64,
        bytes: u64,
        elapsed_secs: f32,
        duration_secs: f64,
        vus: u32,
        timeline: &[TimelinePoint],
        steps: &[(String, StepStats)],
        log: &[TrafficLogEntry],
        sla_p95: Option<u64>,
    ) -> El<'a> {
        match self.load_report_tab {
            LoadReportTab::Overview => self.report_overview(
                total,
                errors,
                avg_ms,
                min_ms,
                max_ms,
                tps,
                peak_tps,
                bytes,
                elapsed_secs,
                duration_secs,
                timeline,
                steps,
                log,
            ),
            LoadReportTab::Failure => {
                self.report_failures(total, errors, steps, log)
            }
            LoadReportTab::Charts => self.report_charts(
                vus,
                timeline,
                tps,
                avg_ms,
                pct(errors, total),
                sla_p95,
            ),
        }
    }

    fn report_overview<'a>(
        &'a self,
        total: u64,
        errors: u64,
        avg_ms: f64,
        min_ms: f64,
        max_ms: f64,
        tps: f64,
        peak_tps: f64,
        bytes: u64,
        elapsed_secs: f32,
        duration_secs: f64,
        timeline: &[TimelinePoint],
        steps: &[(String, StepStats)],
        log: &[TrafficLogEntry],
    ) -> El<'a> {
        let kpis = report_summary_cards(total, errors, avg_ms, min_ms, max_ms, tps, peak_tps, bytes, elapsed_secs);
        let chart_h = 220.0;
        let chart = report_timeline_chart(timeline, chart_h);
        let legend = row![
            dot(SECONDARY, 8),
            muted("Throughput (req/s)"),
            Space::with_width(8),
            dot(PRIMARY, 8),
            muted("p95 latency (ms)"),
            spacer(),
            muted(format!("{duration_secs:.1}s window")),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let main = container(
            column![
                report_profile_fields(self),
                hline(),
                legend,
                chart
            ]
            .spacing(12),
        )
            .padding(16)
            .width(Length::Fill)
            .style(card());

        let log_panel = if log.is_empty() {
            None
        } else {
            Some(report_live_log(log))
        };

        let mut col: Col<'a> = column![kpis, main].spacing(12);
        col = col.push(report_endpoints_table(steps, total));
        if let Some(l) = log_panel {
            col = col.push(l);
        }
        col.into()
    }

    fn report_failures<'a>(
        &'a self,
        total: u64,
        errors: u64,
        steps: &[(String, StepStats)],
        log: &[TrafficLogEntry],
    ) -> El<'a> {
        let mut rows: Col<'a> = column![table_row(
            container(table_head(vec![
                ("Method", Length::FillPortion(1)),
                ("Endpoint / URL", Length::FillPortion(4)),
                ("Status", Length::FillPortion(1)),
                ("Latency", Length::FillPortion(1)),
                ("Error", Length::FillPortion(2)),
            ]))
            .padding([6, 0]),
            SURFACE_LOW,
        )];

        let mut count = 0_usize;
        for e in log.iter().rev() {
            if e.error.is_none() && e.status.unwrap_or(200) < 400 {
                continue;
            }
            rows = rows.push(report_log_row(e));
            count += 1;
            if count >= 100 {
                break;
            }
        }
        if count == 0 {
            for (name, st) in steps.iter().filter(|(_, s)| s.errors > 0) {
                let (method, path) = split_endpoint_label(name);
                rows = rows.push(table_row(
                    row![
                        method_cell(method),
                        cell(path.to_string(), 4, ON_SURFACE),
                        cell("—".into(), 1, PRIMARY),
                        cell("—".into(), 1, MUTED),
                        cell(
                            format!("{} failures", format_count(st.errors)),
                            2,
                            PRIMARY,
                        ),
                    ]
                    .padding([5, 0]),
                    SURFACE,
                ));
            }
        }
        if count == 0 && errors == 0 {
            rows = rows.push(table_row(
                container(muted("No failures recorded for this run.")).padding(16),
                SURFACE,
            ));
        }

        container(
            column![
                row![
                    heading("Failures & errors"),
                    spacer(),
                    badge(
                        format!("{:.2}% error rate", pct(errors, total)),
                        if errors > 0 {
                            PRIMARY_CONTAINER
                        } else {
                            SUCCESS_CONTAINER
                        },
                        if errors > 0 {
                            ON_PRIMARY_CONTAINER
                        } else {
                            ON_SUCCESS_CONTAINER
                        },
                    ),
                    badge(
                        format!("{} failed", format_count(errors)),
                        SURFACE_HIGH,
                        ON_SURFACE,
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                scrollable(table(rows)).height(Length::FillPortion(1)),
            ]
            .spacing(10)
            .height(Length::Fill),
        )
        .padding(16)
        .height(420)
        .style(card())
        .into()
    }

    fn report_charts<'a>(
        &'a self,
        vus: u32,
        timeline: &[TimelinePoint],
        tps: f64,
        avg_ms: f64,
        fail_pct: f64,
        sla_p95: Option<u64>,
    ) -> El<'a> {
        let filters = row![
            report_series_chip(format!("VU {vus}"), MUTED, true),
            report_series_chip(
                format!("Avg. resp. {:.0} ms", avg_ms),
                SECONDARY,
                true,
            ),
            report_series_chip(format!("TPS {:.1}", tps), SECONDARY, true),
            report_series_chip(
                format!("Failure {:.1}%", fail_pct),
                PRIMARY,
                fail_pct > 0.0,
            ),
            spacer(),
            sla_p95.map(|ms| muted(format!("SLA p95 < {ms} ms"))).unwrap_or_else(|| muted("")),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        container(
            column![
                report_profile_fields(self),
                hline(),
                filters,
                report_timeline_chart(timeline, 320.0),
            ]
            .spacing(12),
        )
        .padding(16)
        .style(card())
        .into()
    }

    fn view_cicd<'a>(&'a self, c: &'a LoadCase) -> El<'a> {
        let mut cmd = format!("pulsebench run --case=\"{}\"", c.name.replace('"', "\\\""));
        if let Some(DataSet {
            source: DataSource::CsvFile { path },
            ..
        }) = c.data_sets.first()
        {
            cmd.push_str(&format!(" --data=\"{path}\""));
        }
        cmd.push_str(&format!(
            " --vus={} --duration={}",
            c.profile.virtual_users,
            format_duration(c.profile.duration_secs)
        ));
        panel(
            "CI/CD Pipeline Command",
            "pulsebench CLI",
            column![
                container(mono(cmd.clone()).size(13))
                    .padding(14)
                    .width(Length::Fill)
                    .style(inset()),
                body(format!(
                    "The command exits with code 1 when p95 latency exceeds {} ms or the error rate exceeds {:.0}%.",
                    c.profile.sla_p95_ms,
                    c.profile.max_error_rate * 100.0
                ))
                .color(MUTED),
                row![
                    action(Some(Ic::Copy), "Copy command", Btn::Outline, Some(Message::Copy(cmd))),
                    action(Some(Ic::Save), "Save case", Btn::Outline, Some(Message::Save)),
                ]
                .spacing(8),
            ]
            .spacing(12),
        )
    }

    fn view_load_settings<'a>(&'a self, c: &'a LoadCase) -> El<'a> {
        let loop_mode: El<'a> = match c.data_sets.first() {
            Some(d) => pick(
                vec![
                    LoopMode::Sequential,
                    LoopMode::UniquePerVu,
                    LoopMode::Random,
                ],
                Some(d.loop_mode),
                Message::LoopMode,
            )
            .width(Length::Fill)
            .into(),
            None => compact(
                Some(Ic::Upload),
                "Import a dataset to set a loop mode",
                Btn::Outline,
                Message::ImportData,
            )
            .into(),
        };
        let engine = panel(
            "Load Engine Defaults",
            format!("{} users", c.profile.virtual_users),
            column![
                row![
                    labeled(
                        "Virtual Users",
                        field("150", &self.buffers.vus, Message::Vus)
                    ),
                    labeled(
                        "SLA p95 (ms)",
                        field("100", &self.buffers.sla, Message::Sla)
                    ),
                ]
                .spacing(12),
                row![
                    labeled(
                        "Test Duration",
                        field("60s", &self.buffers.duration, Message::Duration)
                    ),
                    labeled(
                        "Ramp-Up Period",
                        field("10s", &self.buffers.ramp, Message::Ramp)
                    ),
                ]
                .spacing(12),
                labeled("Dataset Loop Mode", loop_mode),
                hline(),
                row![
                    spacer(),
                    compact(
                        Some(Ic::Trash),
                        "Delete test case",
                        Btn::Danger,
                        Message::DeleteCase
                    ),
                    action(Some(Ic::Save), "Save", Btn::Primary, Some(Message::Save)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(12),
        );

        let envs = self.load_servers().push(compact(
            Some(Ic::Gear),
            "Manage environments",
            Btn::Outline,
            Message::ManageEnv,
        ));

        row![
            container(engine).width(Length::Fill),
            container(panel("Server (Base URL)", self.env_name(), envs)).width(Length::Fill),
        ]
        .spacing(16)
        .into()
    }
}

fn pct(n: u64, d: u64) -> f64 {
    if d == 0 {
        0.0
    } else {
        n as f64 * 100.0 / d as f64
    }
}

fn report_profile_fields(app: &PulseBenchApp) -> El<'_> {
    row![
        labeled(
            "Virtual Users (VUs)",
            field("150", &app.buffers.vus, Message::Vus),
        ),
        labeled(
            "Test Duration",
            field("60s", &app.buffers.duration, Message::Duration),
        ),
        labeled(
            "Ramp-Up Period",
            field("10s", &app.buffers.ramp, Message::Ramp),
        ),
    ]
    .spacing(12)
    .into()
}

fn report_subtabs(active: LoadReportTab) -> El<'static> {
    let tab = |name: &'static str, t: LoadReportTab| {
        let on = active == t;
        button(nowrap(if on { strong(name) } else { label(name) }))
            .padding([8, 14])
            .style(btn(if on { Btn::Selected } else { Btn::Ghost }))
            .on_press(Message::LoadReportTab(t))
    };
    row![
        tab("Overview", LoadReportTab::Overview),
        tab("Failure", LoadReportTab::Failure),
        tab("Charts & Report", LoadReportTab::Charts),
    ]
    .spacing(4)
    .into()
}

fn report_metric_chips(
    vus: u32,
    total: u64,
    errors: u64,
    bytes: u64,
    elapsed_secs: f32,
) -> El<'static> {
    let ok = total.saturating_sub(errors);
    let kb_per_req = if total > 0 {
        bytes as f64 / total as f64 / 1024.0
    } else {
        0.0
    };
    let success_pct = if total > 0 {
        ok as f64 * 100.0 / total as f64
    } else {
        100.0
    };
    let rps = if elapsed_secs > 0.0 {
        total as f64 / f64::from(elapsed_secs)
    } else {
        0.0
    };
    let chip = |label: &'static str, value: String| -> El<'static> {
        container(
            row![nowrap(mono(label).color(MUTED)), nowrap(strong(value).size(12))]
                .spacing(6),
        )
        .padding([5, 10])
        .style(pill(SURFACE_CONTAINER, 6.0))
        .into()
    };
    row![
        chip("VU", vus.to_string()),
        chip("Reqs", format_count(total)),
        chip("OK", format_count(ok)),
        chip("Data", format_bytes(bytes as usize)),
        chip("Avg size", format!("{kb_per_req:.1} KB/req")),
        chip("Success", format!("{success_pct:.1}%")),
        chip("TPS", format!("{rps:.1}")),
    ]
    .spacing(6)
    .wrap()
    .into()
}

fn report_summary_cards(
    total: u64,
    errors: u64,
    avg_ms: f64,
    min_ms: f64,
    max_ms: f64,
    tps: f64,
    peak_tps: f64,
    bytes: u64,
    elapsed_secs: f32,
) -> El<'static> {
    let fail_pct = pct(errors, total);
    let ok_rate = 100.0 - fail_pct;
    let bw = if elapsed_secs > 0.0 {
        bytes as f64 / f64::from(elapsed_secs) / 1024.0
    } else {
        0.0
    };
    row![
        container(
            column![
                label("Request summary").color(MUTED),
                row![
                    column![
                        nowrap(
                            text(format!("{fail_pct:.2}%"))
                                .font(MONO_BOLD)
                                .size(20)
                                .color(PRIMARY),
                        ),
                        muted("Failure rate"),
                        muted(format!("Failed: {}", format_count(errors))),
                        muted(format!("Total: {}", format_count(total))),
                    ]
                    .spacing(4)
                    .width(Length::FillPortion(1)),
                    column![
                        muted(format!("Success: {ok_rate:.2}%")),
                        success_rate_bar(ok_rate),
                        muted(format!("{:.0} ms avg latency", avg_ms)),
                    ]
                    .spacing(6)
                    .width(Length::FillPortion(2)),
                ]
                .spacing(16)
                .align_y(Alignment::Center),
            ]
            .spacing(8),
        )
        .padding(12)
        .width(Length::Fill)
        .style(card()),
        kpi(
            "Response time",
            format!("{avg_ms:.1} ms"),
            SECONDARY,
            format!("Min {:.0} · Max {:.0}", min_ms, max_ms),
            MUTED,
        ),
        kpi(
            "TPS",
            format!("{tps:.1}"),
            ON_SURFACE,
            format!("Peak {:.1}", peak_tps),
            SUCCESS,
        ),
        kpi(
            "Traffic",
            format!("{bw:.1} KB/s"),
            ON_SURFACE,
            format!("{} transferred", format_bytes(bytes as usize)),
            MUTED,
        ),
    ]
    .spacing(12)
    .into()
}

fn success_rate_bar(ok_rate: f64) -> El<'static> {
    let pct = ok_rate.clamp(0.0, 100.0) as f32;
    let ok_portion = (pct * 10.0).round() as u16;
    let fail_portion = 1000_u16.saturating_sub(ok_portion);
    let track = SURFACE_CONTAINER;
    let mut bar = row![].height(8);
    if ok_portion > 0 {
        bar = bar.push(
            container(Space::new(Length::FillPortion(ok_portion), 8))
                .height(8)
                .style(fill(SUCCESS)),
        );
    }
    if fail_portion > 0 {
        bar = bar.push(
            container(Space::new(Length::FillPortion(fail_portion), 8))
                .height(8)
                .style(fill(track)),
        );
    }
    container(bar)
        .width(Length::Fill)
        .height(8)
        .clip(true)
        .style(inset())
        .into()
}

fn y_axis_ticks(max: f64, color: Color, plot_h: f32) -> El<'static> {
    let mut col: Col<'static> = column![]
        .height(plot_h)
        .width(38);
    for i in (0..=4).rev() {
        let v = max * i as f64 / 4.0;
        col = col.push(
            container(mono(format!("{v:.0}")).size(10).color(color))
                .height(Length::FillPortion(1))
                .width(Length::Fill)
                .align_x(Horizontal::Right)
                .center_y(Length::Fill),
        );
    }
    col.into()
}

fn report_timeline_chart(timeline: &[TimelinePoint], height: f32) -> El<'static> {
    if timeline.is_empty() {
        return container(muted("Waiting for samples…"))
            .center(Length::Fill)
            .height(height)
            .into();
    }
    let plot = chart::Timeline {
        points: timeline.to_vec(),
    };
    let s = plot.scale();
    let x_band = 18.0_f32;
    let plot_h = (height - x_band).max(48.0);
    let plot_canvas = chart::timeline_plot(&plot.points, plot_h);

    row![
        y_axis_ticks(s.max_rps, SECONDARY, plot_h),
        column![
            plot_canvas,
            container(
                row![
                    mono(format!("{}s", s.first)).size(10).color(MUTED),
                    spacer(),
                    mono(format!("{}s", s.last)).size(10).color(MUTED),
                ]
                .align_y(Alignment::Center),
            )
            .height(x_band)
            .width(Length::Fill),
        ]
        .width(Length::Fill),
        y_axis_ticks(s.max_p95, PRIMARY, plot_h),
    ]
    .height(height)
    .align_y(Alignment::Center)
    .into()
}

fn report_series_chip(label: String, color: Color, on: bool) -> El<'static> {
    let bg = if on { SECONDARY_CONTAINER } else { SURFACE_CONTAINER };
    let fg = if on { ON_SECONDARY_CONTAINER } else { MUTED };
    container(
        row![
            dot(color, 8),
            nowrap(mono(label).size(11).color(fg)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([4, 10])
    .style(pill(bg, 12.0))
    .into()
}

fn split_endpoint_label(label: &str) -> (&str, &str) {
    label.split_once(' ').unwrap_or(("API", label))
}

fn method_cell(method: &str) -> El<'static> {
    let m = method.to_string();
    container(nowrap(mono(m).size(11).color(method_color(method))))
        .padding([2, 0])
        .into()
}

fn cell(s: String, portion: u16, fg: Color) -> El<'static> {
    container(nowrap(mono(s).color(fg)))
        .width(Length::FillPortion(portion))
        .padding([0, 6])
        .clip(true)
        .into()
}

fn report_log_row(e: &TrafficLogEntry) -> El<'static> {
    let status = e
        .status
        .map(|s| s.to_string())
        .unwrap_or_else(|| "ERR".into());
    let status_fg = match e.status {
        Some(s) if s < 400 => SUCCESS,
        Some(_) => PRIMARY,
        None => PRIMARY,
    };
    let err = e.error.as_deref().unwrap_or("HTTP error");
    table_row(
        row![
            method_cell(&e.method),
            cell(e.url.clone(), 4, ON_SURFACE),
            cell(status, 1, status_fg),
            cell(format!("{} ms", e.duration_ms), 1, MUTED),
            cell(ellipsis(err, 48), 2, PRIMARY),
        ]
        .padding([5, 0]),
        SURFACE,
    )
}

fn live_step_stats(monitor: &postrs_http::TrafficMonitor) -> Vec<(String, StepStats)> {
    use std::collections::HashMap;
    let mut map: HashMap<String, (u64, u64, f64, f64, f64)> = HashMap::new();
    for e in monitor.recent(500) {
        let key = format!("{} {}", e.method, e.url);
        let failed = e.error.is_some() || e.status.unwrap_or(0) >= 400;
        let entry = map.entry(key).or_insert((0, 0, f64::MAX, 0.0, 0.0));
        entry.0 += 1;
        entry.1 += u64::from(failed);
        let ms = e.duration_ms as f64;
        entry.2 = entry.2.min(ms);
        entry.3 = entry.3.max(ms);
        entry.4 += ms;
    }
    let mut out: Vec<_> = map
        .into_iter()
        .map(|(name, (req, err, min, max, sum))| {
            let avg = if req > 0 { sum / req as f64 } else { 0.0 };
            (
                name,
                StepStats {
                    requests: req,
                    errors: err,
                    avg_ms: avg,
                    min_ms: if min == f64::MAX { 0.0 } else { min },
                    max_ms: max,
                    p95_ms: max,
                },
            )
        })
        .collect();
    out.sort_by(|a, b| b.1.requests.cmp(&a.1.requests));
    out
}

fn report_endpoints_table(steps: &[(String, StepStats)], total: u64) -> El<'static> {
    let mut step_rows: Col<'_> = column![table_row(
        container(table_head(vec![
            ("Method", Length::FillPortion(1)),
            ("Test step / URL", Length::FillPortion(4)),
            ("Samples", Length::FillPortion(1)),
            ("Failed", Length::FillPortion(1)),
            ("Fail %", Length::FillPortion(1)),
            ("Avg (ms)", Length::FillPortion(1)),
            ("Min", Length::FillPortion(1)),
            ("Max", Length::FillPortion(1)),
            ("p95", Length::FillPortion(1)),
        ]))
        .padding([6, 0]),
        SURFACE_LOW,
    )];
    if steps.is_empty() {
        step_rows = step_rows.push(table_row(
            container(muted("No endpoint samples yet.")).padding(12),
            SURFACE,
        ));
    }
    for (name, st) in steps {
        let (method, path) = split_endpoint_label(name);
        let fail_pct = pct(st.errors, st.requests);
        let fail_fg = if st.errors > 0 { PRIMARY } else { SUCCESS };
        step_rows = step_rows.push(table_row(
            row![
                method_cell(method),
                cell(ellipsis(path, 56), 4, ON_SURFACE),
                cell(format_count(st.requests), 1, ON_SURFACE),
                cell(format_count(st.errors), 1, if st.errors > 0 { PRIMARY } else { MUTED }),
                cell(format!("{fail_pct:.1}%"), 1, fail_fg),
                cell(format!("{:.0}", st.avg_ms), 1, ON_SURFACE),
                cell(format!("{:.0}", st.min_ms), 1, MUTED),
                cell(format!("{:.0}", st.max_ms), 1, MUTED),
                cell(format!("{:.0}", st.p95_ms), 1, ON_SURFACE),
            ]
            .padding([5, 0]),
            SURFACE,
        ));
    }
    container(
        column![
            row![
                heading("Performance by endpoint"),
                spacer(),
                muted(format!("{total} total samples")),
            ]
            .align_y(Alignment::Center),
            scrollable(table(step_rows)).height(220),
        ]
        .spacing(8),
    )
    .padding(16)
    .style(card())
    .into()
}

fn report_live_log(log: &[TrafficLogEntry]) -> El<'static> {
    let mut rows: Col<'_> = column![table_row(
        container(table_head(vec![
            ("Time", Length::FillPortion(1)),
            ("Method", Length::FillPortion(1)),
            ("URL", Length::FillPortion(3)),
            ("Status", Length::FillPortion(1)),
            ("ms", Length::FillPortion(1)),
        ]))
        .padding([6, 0]),
        SURFACE_LOW,
    )];
    for e in log.iter().rev().take(40) {
        let status = e
            .status
            .map(|s| s.to_string())
            .unwrap_or_else(|| "ERR".into());
        rows = rows.push(table_row(
            row![
                cell(
                    e.at.with_timezone(&Local).format("%H:%M:%S").to_string(),
                    1,
                    MUTED,
                ),
                method_cell(&e.method),
                cell(ellipsis(&e.url, 64), 3, ON_SURFACE),
                cell(status, 1, ON_SURFACE),
                cell(e.duration_ms.to_string(), 1, MUTED),
            ]
            .padding([4, 0]),
            SURFACE,
        ));
    }
    container(
        column![
            heading("Live request stream"),
            scrollable(table(rows)).height(160),
        ]
        .spacing(8),
    )
    .padding(16)
    .style(card())
    .into()
}

fn kpi<'a>(name: &'static str, value: String, fg: Color, note: String, note_fg: Color) -> El<'a> {
    container(
        column![
            label(name).color(MUTED),
            nowrap(text(value).font(MONO_BOLD).size(18).color(fg)),
            nowrap(strong(note).color(note_fg)),
        ]
        .spacing(4),
    )
    .padding(12)
    .width(Length::Fill)
    .clip(true)
    .style(card())
    .into()
}
