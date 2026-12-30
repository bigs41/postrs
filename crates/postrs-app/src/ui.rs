use iced::widget::text::{IntoFragment, Wrapping};
use iced::widget::{
    button, checkbox, column, container, horizontal_space, mouse_area, pick_list, radio, row,
    scrollable, text, text_editor, text_input, toggler, tooltip, Button, Column, Row, Scrollable,
    Space, Text, TextInput,
};
use iced::{Alignment, Color, Element, Length, Padding};
use iced_fonts::{Bootstrap, BOOTSTRAP_FONT};

use crate::app::Message;
use crate::theme::{self, Btn, *};

pub type El<'a> = Element<'a, Message>;
pub type Col<'a> = Column<'a, Message>;
pub type Rw<'a> = Row<'a, Message>;
pub type Pick<'a, T> = pick_list::PickList<'a, T, Vec<T>, T, Message>;

pub fn glyph(i: Bootstrap) -> char {
    i.to_string().chars().next().unwrap_or('?')
}

pub fn icon<'a>(i: Bootstrap, size: u16) -> Text<'a> {
    text(i.to_string()).font(BOOTSTRAP_FONT).size(size)
}

pub fn label<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    text(s).font(MEDIUM).size(12)
}

pub fn strong<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    text(s).font(SEMIBOLD).size(12)
}

pub fn body<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    text(s).font(BODY).size(13)
}

pub fn small<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    text(s).font(BODY).size(12)
}

pub fn muted<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    text(s).font(BODY).size(12).color(MUTED)
}

pub fn mono<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    text(s).font(MONO).size(12)
}

pub fn heading<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    text(s).font(HEADLINE).size(16).color(ON_SURFACE)
}

pub fn title<'a>(s: impl IntoFragment<'a>) -> Text<'a> {
    text(s).font(HEADLINE_BOLD).size(20).color(ON_SURFACE)
}

pub fn nowrap(t: Text<'_>) -> Text<'_> {
    t.wrapping(Wrapping::None)
}

pub fn spacer() -> Space {
    horizontal_space()
}

pub fn method_tag<'a>(m: postrs_core::HttpMethod) -> Text<'a> {
    let s = m.as_str();
    let short = match s {
        "DELETE" => "DEL",
        "OPTIONS" => "OPT",
        "PATCH" => "PTCH",
        _ => s,
    };
    nowrap(text(short).font(MONO_BOLD).size(12).color(method_color(s)))
}

pub fn badge<'a>(s: impl Into<String>, bg: Color, fg: Color) -> El<'a> {
    container(nowrap(text(s.into()).font(MONO_BOLD).size(11).color(fg)))
        .padding([2, 7])
        .style(pill(bg, 4.0))
        .into()
}

pub fn status_badge<'a>(status: u16) -> El<'a> {
    let (bg, fg) = status_tone(status);
    let s = if status == 0 {
        "ERROR".to_string()
    } else {
        format!("{status} {}", status_text(status))
    };
    badge(s.trim().to_string(), bg, fg)
}

pub fn status_text(s: u16) -> &'static str {
    match s {
        200 => "OK",
        201 => "CREATED",
        202 => "ACCEPTED",
        204 => "NO CONTENT",
        301 => "MOVED",
        302 => "FOUND",
        304 => "NOT MODIFIED",
        400 => "BAD REQUEST",
        401 => "UNAUTHORIZED",
        403 => "FORBIDDEN",
        404 => "NOT FOUND",
        405 => "NOT ALLOWED",
        409 => "CONFLICT",
        422 => "INVALID",
        429 => "LIMIT",
        500 => "SERVER ERROR",
        502 => "BAD GATEWAY",
        503 => "UNAVAILABLE",
        504 => "TIMEOUT",
        _ => "",
    }
}

pub fn dot<'a>(c: Color, size: u16) -> El<'a> {
    container(Space::new(size, size))
        .style(pill(c, 99.0))
        .into()
}

pub fn hline<'a>() -> El<'a> {
    container(Space::new(Length::Fill, 1))
        .style(fill(OUTLINE))
        .into()
}

pub fn vline<'a>() -> El<'a> {
    container(Space::new(1, Length::Fill))
        .style(fill(OUTLINE))
        .into()
}

pub fn band<'a>(content: impl Into<El<'a>>, bg: Color, padding: impl Into<Padding>) -> El<'a> {
    column![
        container(content)
            .width(Length::Fill)
            .padding(padding)
            .style(fill(bg)),
        hline()
    ]
    .into()
}

pub fn action<'a>(
    ic: Option<Bootstrap>,
    s: impl Into<String>,
    kind: Btn,
    msg: Option<Message>,
) -> Button<'a, Message> {
    let mut r = row![].spacing(6).align_y(Alignment::Center);
    if let Some(i) = ic {
        r = r.push(icon(i, 13));
    }
    r = r.push(nowrap(text(s.into()).font(SEMIBOLD).size(13)));
    button(r)
        .padding([7, 12])
        .style(btn(kind))
        .on_press_maybe(msg)
}

pub fn compact<'a>(
    ic: Option<Bootstrap>,
    s: impl Into<String>,
    kind: Btn,
    msg: Message,
) -> Button<'a, Message> {
    let mut r = row![].spacing(5).align_y(Alignment::Center);
    if let Some(i) = ic {
        r = r.push(icon(i, 12));
    }
    r = r.push(nowrap(text(s.into()).font(SEMIBOLD).size(12)));
    button(r).padding([5, 9]).style(btn(kind)).on_press(msg)
}

pub fn tip<'a>(content: impl Into<El<'a>>, hint: &'static str) -> El<'a> {
    tooltip(
        content.into(),
        container(small(hint).color(SURFACE))
            .padding([4, 8])
            .style(pill(ON_SURFACE, 4.0)),
        tooltip::Position::Bottom,
    )
    .gap(4)
    .into()
}

pub fn icon_btn<'a>(i: Bootstrap, kind: Btn, hint: &'static str, msg: Message) -> El<'a> {
    tip(
        button(container(icon(i, 14)).center(Length::Fill))
            .width(30)
            .height(30)
            .padding(0)
            .style(btn(kind))
            .on_press(msg),
        hint,
    )
}

pub fn mini_btn<'a>(i: Bootstrap, color: Color, hint: &'static str, msg: Message) -> El<'a> {
    tip(
        button(icon(i, 13).color(color))
            .padding(4)
            .style(btn(Btn::Ghost))
            .on_press(msg),
        hint,
    )
}

pub fn field<'a>(
    placeholder: &str,
    value: &str,
    on: impl Fn(String) -> Message + 'a,
) -> TextInput<'a, Message> {
    text_input(placeholder, value)
        .on_input(on)
        .size(13)
        .padding([8, 10])
        .font(MONO)
        .style(input(SURFACE))
}

pub fn labeled<'a>(name: &'static str, content: impl Into<El<'a>>) -> El<'a> {
    column![label(name), content.into()]
        .spacing(6)
        .width(Length::Fill)
        .into()
}

pub fn search<'a>(
    placeholder: &str,
    value: &str,
    on: fn(String) -> Message,
) -> TextInput<'a, Message> {
    text_input(placeholder, value)
        .on_input(on)
        .size(12)
        .padding([7, 9])
        .icon(text_input::Icon {
            font: BOOTSTRAP_FONT,
            code_point: glyph(Bootstrap::Search),
            size: Some(12.0.into()),
            spacing: 8.0,
            side: text_input::Side::Left,
        })
        .style(input(SURFACE))
}

pub fn editor<'a>(
    content: &'a text_editor::Content,
    placeholder: &'static str,
    on: impl Fn(text_editor::Action) -> Message + 'a,
) -> iced::widget::TextEditor<'a, iced::advanced::text::highlighter::PlainText, Message> {
    text_editor(content)
        .placeholder(placeholder)
        .on_action(on)
        .font(MONO)
        .size(12)
        .padding(12)
        .line_height(1.5)
        .style(theme::editor_style(SURFACE_LOW))
}

pub fn pick<'a, T>(
    options: Vec<T>,
    selected: Option<T>,
    on: impl Fn(T) -> Message + 'a,
) -> Pick<'a, T>
where
    T: ToString + PartialEq + Clone,
{
    pick_list(options, selected, on)
        .text_size(12)
        .padding([8, 10])
        .font(MEDIUM)
        .handle(pick_list::Handle::Static(pick_list::Icon {
            font: BOOTSTRAP_FONT,
            code_point: glyph(Bootstrap::ChevronDown),
            size: Some(10.0.into()),
            line_height: iced::widget::text::LineHeight::default(),
            shaping: iced::widget::text::Shaping::Basic,
        }))
        .style(select(SURFACE, ON_SURFACE, true))
        .menu_style(menu)
}

pub fn toggle<'a>(on: bool, size: u16, f: impl Fn(bool) -> Message + 'a) -> El<'a> {
    toggler(on).on_toggle(f).size(size).style(switch).into()
}

pub fn checkbox_<'a>(on: bool, f: impl Fn(bool) -> Message + 'a) -> El<'a> {
    container(
        checkbox("", on)
            .on_toggle(f)
            .size(14)
            .spacing(0)
            .style(check),
    )
    .center_x(40)
    .into()
}

pub fn radio_<'a>(on: bool, width: Length, msg: Message) -> El<'a> {
    let dot = radio("", true, Some(on), {
        let msg = msg.clone();
        move |_| msg
    })
    .size(14)
    .spacing(0)
    .text_size(1)
    .style(radio_style);
    mouse_area(container(dot).center_x(width).padding([6, 0]))
        .on_press(msg)
        .interaction(iced::mouse::Interaction::Pointer)
        .into()
}

pub fn vscroll<'a>(content: impl Into<El<'a>>) -> Scrollable<'a, Message> {
    scrollable(content)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new().width(6).scroller_width(6),
        ))
        .style(scroll)
}

pub fn hscroll<'a>(content: impl Into<El<'a>>) -> Scrollable<'a, Message> {
    scrollable(content)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(0).scroller_width(0),
        ))
        .style(scroll)
}

pub fn segmented<'a>(items: Vec<(&'static str, bool, Message)>, accent: bool) -> El<'a> {
    let mut r = row![].spacing(3).align_y(Alignment::Center);
    for (s, active, msg) in items {
        let kind = match (active, accent) {
            (true, true) => Btn::Accent,
            (true, false) => Btn::Segment,
            _ => Btn::Ghost,
        };
        let (v, h) = if accent { (5, 11) } else { (3, 9) };
        r = r.push(
            button(nowrap(if active { strong(s) } else { label(s) }))
                .padding([v, h])
                .style(btn(kind))
                .on_press(msg),
        );
    }
    container(r).padding(3).style(card()).into()
}

pub fn panel<'a>(
    name: &'static str,
    aside: impl Into<String>,
    content: impl Into<El<'a>>,
) -> El<'a> {
    container(
        column![
            row![heading(name), spacer(), mono(aside.into()).color(MUTED)]
                .align_y(Alignment::Center),
            hline(),
            content.into(),
        ]
        .spacing(12),
    )
    .padding(16)
    .width(Length::Fill)
    .style(card())
    .into()
}

pub fn toggle_card<'a>(name: &'static str, desc: &'static str, on: bool, msg: Message) -> El<'a> {
    container(
        row![
            column![strong(name).color(ON_SURFACE), muted(desc)]
                .spacing(6)
                .width(Length::Fill),
            toggle(on, 20, move |_| msg.clone()),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding([12, 12])
    .width(Length::Fill)
    .style(inset())
    .into()
}

pub fn sidebar<'a>(top: impl Into<El<'a>>, footer: impl Into<El<'a>>) -> El<'a> {
    container(row![
        column![
            vscroll(container(top).width(Length::Fill)).height(Length::Fill),
            hline(),
            footer.into()
        ]
        .width(Length::Fill),
        vline()
    ])
    .width(320)
    .height(Length::Fill)
    .style(fill(SURFACE_LOW))
    .into()
}

pub fn main_pane<'a>(content: impl Into<El<'a>>) -> El<'a> {
    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(fill(SURFACE))
        .into()
}

pub fn empty<'a>(ic: Bootstrap, name: impl Into<String>, desc: impl Into<String>) -> El<'a> {
    container(
        column![
            icon(ic, 28).color(OUTLINE_STRONG),
            text(name.into()).font(HEADLINE).size(15).color(ON_SURFACE),
            body(desc.into()).color(MUTED).center(),
        ]
        .spacing(8)
        .max_width(420)
        .align_x(Alignment::Center),
    )
    .center(Length::Fill)
    .padding(24)
    .into()
}

pub fn table_head<'a>(cols: Vec<(&'static str, Length)>) -> Rw<'a> {
    let mut r: Rw<'a> = row![].align_y(Alignment::Center);
    for (c, w) in cols {
        r = r.push(container(strong(c).color(MUTED)).width(w).padding([0, 8]));
    }
    r
}

pub fn table_row<'a>(content: impl Into<El<'a>>, bg: Color) -> El<'a> {
    column![
        container(content)
            .width(Length::Fill)
            .padding([2, 0])
            .style(fill(bg)),
        hline()
    ]
    .into()
}

pub fn table<'a>(rows: Col<'a>) -> El<'a> {
    container(rows)
        .width(Length::Fill)
        .padding(1)
        .style(card())
        .into()
}

pub fn format_bytes(n: usize) -> String {
    match n {
        0..=1023 => format!("{n} B"),
        1024..=1_048_575 => format!("{:.2} KB", n as f64 / 1024.0),
        _ => format!("{:.2} MB", n as f64 / 1_048_576.0),
    }
}

pub fn format_count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

pub fn ellipsis(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
