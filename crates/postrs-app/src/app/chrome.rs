use iced::widget::{column, tooltip};
use iced::{window, Padding};

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowCmd {
    Minimize,
    ToggleMaximize,
    Close,
    Drag,
    Resize(Edge),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Edge {
    fn cursor(self) -> mouse::Interaction {
        use mouse::Interaction as I;
        match self {
            Edge::Left | Edge::Right => I::ResizingHorizontally,
            Edge::Top | Edge::Bottom => I::ResizingVertically,
            Edge::TopLeft | Edge::BottomRight => I::ResizingDiagonallyDown,
            Edge::TopRight | Edge::BottomLeft => I::ResizingDiagonallyUp,
        }
    }
}

#[cfg(windows)]
fn native_resize(id: window::Id, edge: Edge) -> Task<Message> {
    #[link(name = "user32")]
    extern "system" {
        fn ReleaseCapture() -> i32;
        fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
    }
    const WM_NCLBUTTONDOWN: u32 = 0x00A1;
    let hit = match edge {
        Edge::Left => 10,
        Edge::Right => 11,
        Edge::Top => 12,
        Edge::TopLeft => 13,
        Edge::TopRight => 14,
        Edge::Bottom => 15,
        Edge::BottomLeft => 16,
        Edge::BottomRight => 17,
    };
    window::run_with_handle(id, move |handle| {
        if let window::raw_window_handle::RawWindowHandle::Win32(h) = handle.as_raw() {
            // SAFETY: the handle belongs to this live window and is used on the UI thread.
            unsafe {
                ReleaseCapture();
                PostMessageW(h.hwnd.get(), WM_NCLBUTTONDOWN, hit, 0);
            }
        }
    })
    .discard()
}

#[cfg(not(windows))]
fn native_resize(_: window::Id, _: Edge) -> Task<Message> {
    Task::none()
}

impl PulseBenchApp {
    pub(super) fn window_cmd(&mut self, cmd: WindowCmd) -> Task<Message> {
        let cmd = if cmd == WindowCmd::Drag {
            let now = Instant::now();
            let double = self
                .title_press
                .is_some_and(|t| now.duration_since(t) < Duration::from_millis(350));
            self.title_press = (!double).then_some(now);
            if double {
                WindowCmd::ToggleMaximize
            } else {
                cmd
            }
        } else {
            cmd
        };
        window::get_oldest().and_then(move |id| match cmd {
            WindowCmd::Minimize => window::minimize(id, true),
            WindowCmd::ToggleMaximize => {
                window::toggle_maximize(id).chain(window::get_maximized(id).map(Message::Maximized))
            }
            WindowCmd::Close => Task::done(Message::Exit(id)),
            WindowCmd::Drag => window::drag(id),
            WindowCmd::Resize(e) => native_resize(id, e),
        })
    }

    pub(super) fn view_header(&self) -> El<'_> {
        let logo = container(icon(Ic::LightningChargeFill, 15).color(SURFACE))
            .center(28)
            .style(pill(PRIMARY, 6.0));
        let ws = container(mono(ellipsis(&self.workspace.settings.name, 40)).color(ON_SURFACE))
            .padding([4, 8])
            .style(boxed(SURFACE_CONTAINER, OUTLINE, 4.0));

        let mut r = row![
            logo,
            text("PulseBench")
                .font(HEADLINE_BOLD)
                .size(16)
                .color(ON_SURFACE),
            container(Space::new(1, 16)).style(fill(OUTLINE)),
            muted("Workspace:"),
            ws,
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        if self.dirty {
            r = r.push(compact(None, "Unsaved changes", Btn::Ghost, Message::Save));
        }

        let control = |ic: Ic, size: u16, hint: &'static str, cmd: WindowCmd| -> El<'_> {
            let close = cmd == WindowCmd::Close;
            tip(
                button(container(icon(ic, size)).center(Length::Fill))
                    .width(32)
                    .height(28)
                    .padding(0)
                    .style(move |t, s| {
                        let mut st = btn(Btn::Ghost)(t, s);
                        if close && matches!(s, button::Status::Hovered | button::Status::Pressed) {
                            st.background = Some(PRIMARY.into());
                            st.text_color = SURFACE;
                        }
                        st
                    })
                    .on_press(Message::Window(cmd)),
                hint,
            )
        };
        let (max_icon, max_hint) = if self.maximized {
            (Ic::WindowStack, "Restore")
        } else {
            (Ic::Square, "Maximize")
        };
        let controls = row![
            control(Ic::DashLg, 15, "Minimize", WindowCmd::Minimize),
            control(max_icon, 11, max_hint, WindowCmd::ToggleMaximize),
            control(Ic::XLg, 12, "Close", WindowCmd::Close),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        mouse_area(band(
            r.push(spacer()).push(controls),
            SURFACE,
            Padding {
                top: 8.0,
                right: 12.0,
                bottom: 8.0,
                left: 20.0,
            },
        ))
        .on_press(Message::Window(WindowCmd::Drag))
        .into()
    }

    pub(super) fn view_rail(&self) -> El<'_> {
        let item = |ic: Ic, name: &'static str, mode: AppMode| -> El<'_> {
            let active = self.mode == mode;
            tooltip(
                button(container(icon(ic, 18)).center(Length::Fill))
                    .width(36)
                    .height(36)
                    .padding(0)
                    .style(move |t, s| {
                        let mut st = btn(if active { Btn::Selected } else { Btn::Ghost })(t, s);
                        if active {
                            st.text_color = PRIMARY;
                        } else if st.background.is_some() {
                            st.background = Some(SURFACE.into());
                        }
                        st
                    })
                    .on_press(Message::Mode(mode)),
                container(small(name).color(SURFACE))
                    .padding([4, 8])
                    .style(pill(ON_SURFACE, 4.0)),
                tooltip::Position::Right,
            )
            .gap(8)
            .into()
        };
        row![
            container(
                column![
                    item(Ic::HexagonHalf, "APIs", AppMode::Apis),
                    item(Ic::Speedometer, "Load Test", AppMode::LoadTest),
                    item(Ic::Gear, "Settings", AppMode::Settings),
                ]
                .spacing(4)
                .align_x(Alignment::Center)
            )
            .padding([8, 0])
            .center_x(48)
            .height(Length::Fill)
            .style(fill(SURFACE_LOW)),
            vline(),
        ]
        .into()
    }

    pub(super) fn view_resize_edges(&self) -> El<'_> {
        const T: u16 = 4;
        const C: u16 = 10;
        let grip = |e: Edge, w: Length, h: Length| -> El<'_> {
            mouse_area(Space::new(w, h))
                .on_press(Message::Window(WindowCmd::Resize(e)))
                .interaction(e.cursor())
                .into()
        };
        let c = Length::Fixed(C as f32);
        let t = Length::Fixed(T as f32);
        let f = Length::Fill;
        column![
            row![
                grip(Edge::TopLeft, c, c),
                grip(Edge::Top, f, t),
                grip(Edge::TopRight, c, c)
            ],
            row![
                grip(Edge::Left, t, f),
                Space::new(f, f),
                grip(Edge::Right, t, f)
            ]
            .height(f),
            row![
                grip(Edge::BottomLeft, c, c),
                grip(Edge::Bottom, f, t),
                grip(Edge::BottomRight, c, c)
            ]
            .align_y(Alignment::End),
        ]
        .width(f)
        .height(f)
        .into()
    }
}
