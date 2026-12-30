use iced::widget::text_input;

use super::*;
use iced::widget::column;

impl PulseBenchApp {
    pub(super) fn view_settings(&self) -> El<'_> {
        let mut nav: Col<'_> =
            column![container(strong("Workspace Settings").color(MUTED)).padding([0, 8])]
                .spacing(6);
        for (ic, name, s) in [
            (Ic::Sliders, "General & Request", SettingsSection::General),
            (Ic::Globe, "Environments", SettingsSection::Environments),
            (Ic::Server, "Servers", SettingsSection::Servers),
            (Ic::ShieldLock, "Proxy & SSL", SettingsSection::Proxy),
            (Ic::Trash, "Workspace Cache", SettingsSection::Cache),
        ] {
            let active = self.section == s;
            nav = nav.push(
                button(
                    row![
                        icon(ic, 14).color(if active { PRIMARY } else { MUTED }),
                        label(name).color(if active { ON_SURFACE } else { MUTED })
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([9, 10])
                .style(btn(if active { Btn::Selected } else { Btn::Ghost }))
                .on_press(Message::Section(s)),
            );
        }
        let footer = container(
            container(
                column![
                    strong("PulseBench Runner"),
                    mono(concat!("v", env!("CARGO_PKG_VERSION"), " · Local")).color(MUTED)
                ]
                .spacing(4),
            )
            .padding(10)
            .width(Length::Fill)
            .style(card()),
        )
        .padding(12);

        let header = row![
            column![
                title("Workspace Settings"),
                body(format!(
                    "Configure request defaults, environments, HTTP proxy, TLS verification, and local cache for {}.",
                    self.workspace.settings.name
                ))
                .color(MUTED),
            ]
            .spacing(4)
            .width(Length::Fill),
            tip(action(Some(Ic::Save), "Save Settings", Btn::Primary, Some(Message::SaveSettings)), "Save settings (Ctrl+S)"),
        ]
        .spacing(16)
        .align_y(Alignment::Center);

        let section = match self.section {
            SettingsSection::General => self.settings_general(),
            SettingsSection::Environments => self.settings_envs(),
            SettingsSection::Servers => self.settings_servers(),
            SettingsSection::Proxy => self.settings_proxy(),
            SettingsSection::Cache => self.settings_danger(),
        };
        let main = vscroll(
            column![header, section]
                .spacing(16)
                .padding(24)
                .max_width(1200),
        )
        .id(scrollable::Id::new("settings"))
        .height(Length::Fill);

        row![sidebar(container(nav).padding(12), footer), main_pane(main)]
            .height(Length::Fill)
            .into()
    }

    fn settings_general(&self) -> El<'_> {
        let s = &self.workspace.settings;
        let (opts, sel) = self.env_choices(true);
        panel(
            "General & Request Defaults",
            "HTTP/1.1 · HTTP/2",
            column![
                row![
                    labeled(
                        "Workspace Name",
                        field("workspace", &s.name, Message::WorkspaceName)
                            .style(input(SURFACE_LOW))
                    ),
                    labeled(
                        "Active Environment",
                        pick(opts, sel, |c: Choice<usize>| Message::Env(c.value))
                            .width(Length::Fill)
                            .padding([9, 10])
                            .style(select(SURFACE_LOW, ON_SURFACE, true))
                    ),
                    labeled(
                        "Request Timeout (ms)",
                        field("5000", &self.buffers.timeout, Message::Timeout)
                            .style(input(SURFACE_LOW))
                    ),
                ]
                .spacing(12),
                row![
                    toggle_card(
                        "Follow HTTP Redirects",
                        "Automatically follow 301/302 responses up to 5 hops.",
                        s.follow_redirects,
                        Message::Setting(0)
                    ),
                    toggle_card(
                        "Send Cookie Jar",
                        "Persist session cookies across sequential requests.",
                        s.cookie_jar_enabled,
                        Message::Setting(1)
                    ),
                ]
                .spacing(12),
                row![
                    toggle_card(
                        "Cache GET Responses",
                        "Reuse recent GET responses for 60 seconds in the API client.",
                        s.default_cache_enabled,
                        Message::Setting(3)
                    ),
                    container(labeled(
                        "Max Concurrent Requests",
                        field("8", &self.buffers.concurrency, Message::Concurrency)
                            .style(input(SURFACE_LOW))
                    ))
                    .width(Length::Fill),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            ]
            .spacing(14),
        )
    }

    fn env_tabs(&self) -> Rw<'_> {
        let mut tabs: Rw<'_> = row![].spacing(6);
        for (i, e) in self.workspace.environments.iter().enumerate() {
            let tab = compact(
                None,
                ellipsis(&e.name, 24),
                if i == self.env_index {
                    Btn::Segment
                } else {
                    Btn::Ghost
                },
                Message::Env(i),
            );
            tabs = tabs.push(context(tab, Target::Env(i)));
        }
        tabs
    }

    fn settings_envs(&self) -> El<'_> {
        let tabs = self.env_tabs().push(compact(
            Some(Ic::PlusLg),
            "Add",
            Btn::Outline,
            Message::AddEnv,
        ));

        let mut col: Col<'_> = column![tabs.wrap()].spacing(12);
        if let Some(env) = self.env() {
            col = col.push(
                row![
                    field("Environment name", &env.name, Message::EnvName).font(MEDIUM),
                    compact(
                        None,
                        if self.reveal_secrets {
                            "Hide secrets"
                        } else {
                            "Show secrets"
                        },
                        Btn::Outline,
                        Message::RevealSecrets
                    ),
                    action(
                        Some(Ic::Trash),
                        "Delete",
                        Btn::Outline,
                        (self.workspace.environments.len() > 1).then_some(Message::DeleteEnv)
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
            let mut rows: Col<'_> = column![table_row(
                container(table_head(vec![
                    ("Variable", Length::FillPortion(2)),
                    ("Value", Length::FillPortion(4)),
                    ("", Length::Fixed(72.0))
                ]))
                .padding([6, 0]),
                SURFACE_LOW,
            )];
            for (i, v) in env.variables.iter().enumerate() {
                let line = table_row(
                    row![
                        text_input("NAME", &v.key)
                            .on_input(move |s| Message::EditVar(i, true, s))
                            .font(MONO)
                            .size(12)
                            .padding([5, 8])
                            .width(Length::FillPortion(2))
                            .style(bare_input(SECONDARY)),
                        text_input("value", &v.value)
                            .on_input(move |s| Message::EditVar(i, false, s))
                            .secure(v.secret && !self.reveal_secrets)
                            .font(MONO)
                            .size(12)
                            .padding([5, 8])
                            .width(Length::FillPortion(4))
                            .style(bare_input(ON_SURFACE)),
                        row![
                            mini_btn(
                                Ic::ShieldLock,
                                if v.secret { SECONDARY } else { OUTLINE_STRONG },
                                "Mark as secret",
                                Message::ToggleSecret(i)
                            ),
                            mini_btn(Ic::X, MUTED, "Remove variable", Message::DeleteVar(i)),
                        ]
                        .spacing(6)
                        .padding([0, 8])
                        .width(72),
                    ]
                    .align_y(Alignment::Center),
                    SURFACE,
                );
                rows = rows.push(context(line, Target::Var(i)));
            }
            if env.variables.is_empty() {
                rows = rows.push(table_row(
                    container(muted("No variables yet.")).padding([10, 12]),
                    SURFACE,
                ));
            }
            col = col.push(table(rows)).push(
                row![
                    compact(
                        Some(Ic::PlusLg),
                        "Add variable",
                        Btn::Outline,
                        Message::AddVar
                    ),
                    muted("Reference any variable as {{NAME}}."),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            );
        }
        panel(
            "Environments",
            format!("{} defined", self.workspace.environments.len()),
            col,
        )
    }

    fn settings_proxy(&self) -> El<'_> {
        let s = &self.workspace.settings;
        let mode = if s.proxy_url.trim().is_empty() {
            "TLS · Direct"
        } else {
            "TLS · Custom proxy"
        };
        panel(
            "Proxy & SSL",
            mode,
            row![
                toggle_card(
                    "Verify SSL Certificates",
                    "Enforce certificate chain validation on all calls.",
                    s.verify_ssl,
                    Message::Setting(2)
                ),
                container(labeled(
                    "HTTP/HTTPS Proxy URL",
                    field("http://127.0.0.1:8888", &s.proxy_url, Message::Proxy)
                        .style(input(SURFACE_LOW))
                ))
                .width(Length::Fill),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
    }

    fn settings_danger(&self) -> El<'_> {
        container(
            row![
                column![
                    heading("Reset Local Workspace Cache").color(PRIMARY),
                    muted("Clear Scratch Pad notes, cached response payloads, history and temporary datasets."),
                ]
                .spacing(4)
                .width(Length::Fill),
                action(Some(Ic::Trash), "Clear Workspace Cache", Btn::Danger, Some(Message::OpenModal(Modal::ConfirmClear))),
            ]
            .spacing(16)
            .align_y(Alignment::Center),
        )
        .padding(16)
        .width(Length::Fill)
        .style(boxed(DANGER_BG, PRIMARY, 6.0))
        .into()
    }
}

#[derive(Debug, Clone)]
pub enum ServerMsg {
    Add,
    Name(usize, String),
    Url(usize, String),
    Default(usize),
    Duplicate(usize),
    Move(usize, i32),
    Delete(usize),
}

fn srv(m: ServerMsg) -> Message {
    Message::Server(m)
}

impl PulseBenchApp {
    pub(super) fn add_server(&mut self, server: Server) {
        if self.workspace.servers.is_empty() {
            self.workspace.default_server = server.key.clone();
        }
        self.workspace.servers.push(server);
        self.dirty = true;
    }

    pub(super) fn update_server(&mut self, m: ServerMsg) -> Task<Message> {
        let env = self.env().map(|e| e.id);
        let ws = &mut self.workspace;
        match m {
            ServerMsg::Add => {
                let n = ws.servers.len() + 1;
                self.add_server(Server::new(format!("Server {n}")));
                return Task::none();
            }
            ServerMsg::Name(i, name) => {
                if let Some(s) = ws.servers.get_mut(i) {
                    s.name = name;
                }
            }
            ServerMsg::Url(i, url) => {
                if let (Some(s), Some(env)) = (ws.servers.get_mut(i), env) {
                    s.set_url(env, url);
                }
            }
            ServerMsg::Default(i) => {
                if let Some(s) = ws.servers.get(i) {
                    ws.default_server = s.key.clone();
                }
            }
            ServerMsg::Duplicate(i) => {
                if let Some(src) = ws.servers.get(i) {
                    let mut s = Server::new(format!("{} copy", src.name));
                    s.urls = src.urls.clone();
                    ws.servers.insert(i + 1, s);
                }
            }
            ServerMsg::Move(i, dir) => {
                let j = i as i64 + dir as i64;
                if j >= 0 && (j as usize) < ws.servers.len() && i < ws.servers.len() {
                    if let Some(d) = ws.default_server().map(|s| s.key.clone()) {
                        ws.default_server = d;
                    }
                    ws.servers.swap(i, j as usize);
                }
            }
            ServerMsg::Delete(i) => {
                if i < ws.servers.len() {
                    let gone = ws.servers.remove(i);
                    if ws.default_server == gone.key {
                        ws.default_server = ws
                            .servers
                            .first()
                            .map(|s| s.key.clone())
                            .unwrap_or_default();
                    }
                }
            }
        }
        self.dirty = true;
        Task::none()
    }

    fn settings_servers(&self) -> El<'_> {
        let Some(env) = self.env() else {
            return panel(
                "Server (Base URL)",
                "",
                muted("Add an environment first to set a Base URL."),
            );
        };
        let default = self.workspace.default_server().map(|s| s.key.as_str());
        let default_w = Length::Fixed(72.0);
        let name_w = Length::FillPortion(2);
        let url_w = Length::FillPortion(3);

        let mut rows: Col<'_> = column![table_row(
            container(table_head(vec![
                ("Default", default_w),
                ("Server Name", name_w),
                ("Base URL", url_w)
            ]))
            .padding([6, 0]),
            SURFACE_LOW,
        )];
        for (i, s) in self.workspace.servers.iter().enumerate() {
            let is_default = default == Some(s.key.as_str());
            let name = row![
                text_input("Server name", &s.name)
                    .on_input(move |v| srv(ServerMsg::Name(i, v)))
                    .font(BODY)
                    .size(13)
                    .padding([6, 8])
                    .width(Length::Fill)
                    .style(bare_input(ON_SURFACE)),
                button(icon(Ic::ThreeDots, 13))
                    .padding([4, 8])
                    .style(btn(Btn::Ghost))
                    .on_press(Message::OpenMenu(Target::Server(i))),
            ]
            .spacing(4)
            .align_y(Alignment::Center);
            let line = table_row(
                row![
                    tip(
                        radio_(is_default, default_w, srv(ServerMsg::Default(i))),
                        if is_default {
                            "Default server"
                        } else {
                            "Set as default server"
                        },
                    ),
                    name.width(name_w),
                    text_input("https://api.example.com", s.url(env.id))
                        .on_input(move |v| srv(ServerMsg::Url(i, v)))
                        .font(MONO)
                        .size(12)
                        .padding([7, 8])
                        .width(url_w)
                        .style(bare_input(ON_SURFACE)),
                ]
                .align_y(Alignment::Center),
                SURFACE,
            );
            rows = rows.push(context(line, Target::Server(i)));
        }
        if self.workspace.servers.is_empty() {
            rows = rows.push(table_row(
                container(muted("No servers yet. Add one to set a Base URL.")).padding([10, 12]),
                SURFACE,
            ));
        }

        let add = button(
            row![
                icon(Ic::PlusCircle, 14).color(SUCCESS),
                nowrap(label("Add Server")),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([5, 9])
        .style(btn(Btn::Ghost))
        .on_press(srv(ServerMsg::Add));

        container(
            column![
                row![
                    heading("Server (Base URL)"),
                    mono(ellipsis(&env.name, 30)).color(MUTED),
                    spacer(),
                    add
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                hline(),
                self.env_tabs().wrap(),
                table(rows),
                muted("Each server keeps its own Base URL for every environment. Switch environments above to edit their URLs."),
            ]
            .spacing(12),
        )
        .padding(16)
        .width(Length::Fill)
        .style(card())
        .into()
    }

    pub(super) fn load_servers(&self) -> Col<'_> {
        let mut col: Col<'_> = column![].spacing(8);
        if let Some(env) = self.env() {
            for (i, s) in self.workspace.servers.iter().enumerate() {
                col = col.push(
                    row![
                        container(nowrap(label(ellipsis(&s.name, 20)).color(MUTED)))
                            .width(150)
                            .clip(true),
                        field("https://", s.url(env.id), move |v| srv(ServerMsg::Url(
                            i, v
                        )))
                        .style(input(SURFACE_LOW)),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                );
            }
        }
        col
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers_are_separate_from_variables() {
        let (mut app, _) =
            PulseBenchApp::with_store(Store::open(":memory:").unwrap(), ":memory:".into());
        assert!(app
            .env()
            .unwrap()
            .variables
            .iter()
            .all(|v| !v.key.starts_with("BASE_URL")));
        let _ = app.update(srv(ServerMsg::Add));
        let i = app.workspace.servers.len() - 1;
        let _ = app.update(srv(ServerMsg::Url(i, "https://new.test".into())));
        let _ = app.update(srv(ServerMsg::Default(i)));
        assert_eq!(app.ctx().vars["BASE_URL"], "https://new.test");
        let opts = base_urls(&app.workspace, app.env());
        let sel = selected_base(&app.workspace, &opts, "BASE_URL").unwrap();
        assert_eq!(sel.label, "https://new.test");
        let _ = app.update(srv(ServerMsg::Delete(i)));
        assert_eq!(app.ctx().vars["BASE_URL"], "https://api.pulsebench.dev");
    }

    #[test]
    fn settings_sections_open_separately() {
        let (mut app, _) =
            PulseBenchApp::with_store(Store::open(":memory:").unwrap(), ":memory:".into());
        let _ = app.update(Message::ManageServers);
        assert!(app.mode == AppMode::Settings);
        assert_eq!(app.section, SettingsSection::Servers);
        for s in [
            SettingsSection::General,
            SettingsSection::Environments,
            SettingsSection::Servers,
            SettingsSection::Proxy,
            SettingsSection::Cache,
        ] {
            let _ = app.update(Message::Section(s));
            assert_eq!(app.section, s);
            let _ = app.view_settings();
        }
    }
}
