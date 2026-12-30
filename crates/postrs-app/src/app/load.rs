use iced::widget::{canvas, progress_bar, text_input};
use iced::Padding;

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
        let config = row![
            labeled(
                "Virtual Users (VUs)",
                field("150", &self.buffers.vus, Message::Vus)
            ),
            labeled(
                "Test Duration",
                field("60s", &self.buffers.duration, Message::Duration)
            ),
            labeled(
                "Ramp-Up Period",
                field("10s", &self.buffers.ramp, Message::Ramp)
            ),
        ]
        .spacing(12);

        if let Some(run) = &self.running {
            if run.case_id == c.id {
                let elapsed = run.started.elapsed().as_secs_f32();
                let (total, errors) = run.monitor.totals();
                let rps = if elapsed > 0.0 {
                    total as f32 / elapsed
                } else {
                    0.0
                };
                return column![
                    row![
                        kpi(
                            "Requests",
                            format_count(total),
                            ON_SURFACE,
                            "completed".into(),
                            MUTED
                        ),
                        kpi(
                            "Throughput",
                            format!("{} req/s", format_count(rps as u64)),
                            SECONDARY,
                            "average".into(),
                            MUTED
                        ),
                        kpi(
                            "Errors",
                            format_count(errors),
                            PRIMARY,
                            format!("{:.2}%", pct(errors, total)),
                            MUTED
                        ),
                        kpi(
                            "Elapsed",
                            format!("{:.0}s", elapsed),
                            ON_SURFACE,
                            format!("of {}", format_duration(run.duration)),
                            MUTED
                        ),
                    ]
                    .spacing(12),
                    container(
                        column![
                            config,
                            hline(),
                            strong(format!(
                                "Running {} virtual users…",
                                c.profile.virtual_users
                            )),
                            progress_bar(0.0..=run.duration.max(1) as f32, elapsed).height(8),
                        ]
                        .spacing(14)
                    )
                    .padding(16)
                    .style(card()),
                ]
                .spacing(12)
                .into();
            }
        }

        let Some(r) = self.reports.get(&c.name) else {
            return container(
                column![
                    config,
                    hline(),
                    container(empty(
                        Ic::Activity,
                        "No report yet",
                        "Adjust the profile above and run the load test to see throughput, latency and status codes.",
                    ))
                    .height(260),
                ]
                .spacing(14),
            )
            .padding(16)
            .style(card())
            .into();
        };

        let sla = if r.sla_p95_ms > 0 {
            r.sla_p95_ms
        } else {
            c.profile.sla_p95_ms
        };
        let peak = r.timeline.iter().map(|p| p.rps).fold(0.0, f64::max);
        let sla_ok = r.p95_ms <= sla as f64;
        let kpis = row![
            kpi(
                "Throughput",
                format!("{} req/s", format_count(r.throughput_rps.round() as u64)),
                ON_SURFACE,
                format!("Peak {}", format_count(peak as u64)),
                SUCCESS
            ),
            kpi(
                "p95 Latency",
                format!("{:.1} ms", r.p95_ms),
                SECONDARY,
                format!("SLA < {sla}ms"),
                if sla_ok { SUCCESS } else { PRIMARY }
            ),
            kpi(
                "p99 Latency",
                format!("{:.1} ms", r.p99_ms),
                ON_SURFACE,
                format!("Max {:.0} ms", r.max_ms),
                MUTED
            ),
            kpi(
                "Error Rate",
                format!("{:.2}%", pct(r.total_errors, r.total_requests)),
                PRIMARY,
                format!(
                    "{} / {}",
                    format_count(r.total_errors),
                    format_count(r.total_requests)
                ),
                MUTED
            ),
        ]
        .spacing(12);

        let legend = row![
            dot(SECONDARY, 8),
            muted("Throughput (req/s)"),
            Space::with_width(8),
            dot(PRIMARY, 8),
            muted("p95 latency (ms)"),
            spacer(),
            muted(format!("{:.1}s run", r.duration_secs)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let chart: El<'a> = if r.timeline.is_empty() {
            container(muted("No traffic was recorded."))
                .center(Length::Fill)
                .height(240)
                .into()
        } else {
            canvas(chart::Timeline {
                points: r.timeline.clone(),
            })
            .width(Length::Fill)
            .height(240)
            .into()
        };

        let left = container(column![config, hline(), legend, chart].spacing(14))
            .padding(16)
            .width(Length::FillPortion(7))
            .style(card());

        let mut pct_rows: Col<'a> = column![table_row(
            container(row![
                label("Percentile").color(MUTED),
                spacer(),
                label("Latency").color(MUTED)
            ])
            .padding([6, 12]),
            SURFACE_LOW,
        )];
        for (n, v) in [
            ("p50", r.p50_ms),
            ("p95", r.p95_ms),
            ("p99", r.p99_ms),
            ("max", r.max_ms),
        ] {
            pct_rows = pct_rows.push(table_row(
                container(row![mono(n), spacer(), mono(format!("{v:.1} ms"))]).padding([6, 12]),
                SURFACE,
            ));
        }

        let mut statuses: Vec<_> = r.status_counts.iter().collect();
        statuses.sort_by(|a, b| b.1.cmp(a.1));
        let mut dist: Col<'a> = column![heading("HTTP Status Distribution")].spacing(8);
        for (s, n) in statuses {
            dist = dist.push(
                container(
                    row![
                        status_badge(*s),
                        spacer(),
                        mono(format!(
                            "{} ({:.2}%)",
                            format_count(*n),
                            pct(*n, r.total_requests)
                        ))
                    ]
                    .align_y(Alignment::Center),
                )
                .padding(8)
                .style(inset()),
            );
        }

        let right = column![
            container(
                column![
                    row![
                        heading("Latency Percentiles"),
                        spacer(),
                        mono(format!("n = {}", format_count(r.total_requests))).color(MUTED)
                    ]
                    .align_y(Alignment::Center),
                    table(pct_rows),
                ]
                .spacing(10)
            )
            .padding(12)
            .style(card()),
            container(dist)
                .padding(12)
                .width(Length::Fill)
                .style(card()),
        ]
        .spacing(12)
        .width(Length::FillPortion(5));

        let mut steps: Vec<_> = r.step_stats.iter().collect();
        steps.sort_by(|a, b| b.1.requests.cmp(&a.1.requests));
        let mut step_rows: Col<'a> = column![table_row(
            container(table_head(vec![
                ("Endpoint", Length::FillPortion(5)),
                ("Requests", Length::FillPortion(1)),
                ("Errors", Length::FillPortion(1)),
                ("p95", Length::FillPortion(1)),
            ]))
            .padding([6, 0]),
            SURFACE_LOW,
        )];
        for (name, st) in steps {
            let cell = |s: String, w: u16, fg: Color| {
                container(nowrap(mono(s).color(fg)))
                    .width(Length::FillPortion(w))
                    .padding([0, 8])
                    .clip(true)
            };
            step_rows = step_rows.push(table_row(
                row![
                    cell(name.clone(), 5, ON_SURFACE),
                    cell(format_count(st.requests), 1, ON_SURFACE),
                    cell(
                        format_count(st.errors),
                        1,
                        if st.errors > 0 { PRIMARY } else { MUTED }
                    ),
                    cell(format!("{:.0} ms", st.p95_ms), 1, ON_SURFACE),
                ]
                .padding([6, 0]),
                SURFACE,
            ));
        }

        let verdict = if r.passed_sla {
            badge("SLA PASSED", SUCCESS_CONTAINER, ON_SUCCESS_CONTAINER)
        } else {
            badge("SLA FAILED", PRIMARY_CONTAINER, ON_PRIMARY_CONTAINER)
        };

        column![
            kpis,
            row![left, right].spacing(16),
            row![heading("Per-endpoint"), verdict]
                .spacing(10)
                .align_y(Alignment::Center),
            table(step_rows),
        ]
        .spacing(12)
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
