use iced::font::Weight;
use iced::widget::{
    button, checkbox, container, overlay::menu, pick_list, radio, scrollable, text_editor,
    text_input, toggler,
};
use iced::{border, color, Color, Font, Theme};

pub const PRIMARY: Color = color!(0xB91C1C);
pub const PRIMARY_HOVER: Color = color!(0x991B1B);
pub const PRIMARY_CONTAINER: Color = color!(0xFEE2E2);
pub const ON_PRIMARY_CONTAINER: Color = color!(0x7F1D1D);
pub const DANGER_BG: Color = color!(0xFEF7F7);
pub const SECONDARY: Color = color!(0x4338CA);
pub const SECONDARY_HOVER: Color = color!(0x3730A3);
pub const SECONDARY_CONTAINER: Color = color!(0xE0E7FF);
pub const ON_SECONDARY_CONTAINER: Color = color!(0x312E81);
pub const SUCCESS: Color = color!(0x15803D);
pub const SUCCESS_CONTAINER: Color = color!(0xDCFCE7);
pub const ON_SUCCESS_CONTAINER: Color = color!(0x14532D);
pub const WARNING: Color = color!(0xB45309);
pub const WARNING_CONTAINER: Color = color!(0xFEF3C7);
pub const ON_WARNING_CONTAINER: Color = color!(0x78350F);
pub const SURFACE: Color = color!(0xFFFFFF);
pub const SURFACE_LOW: Color = color!(0xF8FAFC);
pub const SURFACE_CONTAINER: Color = color!(0xF1F5F9);
pub const SURFACE_HIGH: Color = color!(0xE2E8F0);
pub const OUTLINE: Color = color!(0xE2E8F0);
pub const OUTLINE_STRONG: Color = color!(0x94A3B8);
pub const ON_SURFACE: Color = color!(0x0F172A);
pub const MUTED: Color = color!(0x475569);

pub const FONTS: [&[u8]; 7] = [
    include_bytes!("../assets/fonts/IBMPlexSans-400.ttf"),
    include_bytes!("../assets/fonts/IBMPlexSans-500.ttf"),
    include_bytes!("../assets/fonts/IBMPlexSans-600.ttf"),
    include_bytes!("../assets/fonts/SpaceMono-400.ttf"),
    include_bytes!("../assets/fonts/SpaceMono-700.ttf"),
    include_bytes!("../assets/fonts/Manrope-600.ttf"),
    include_bytes!("../assets/fonts/Manrope-700.ttf"),
];

const fn weighted(name: &'static str, weight: Weight) -> Font {
    let mut f = Font::with_name(name);
    f.weight = weight;
    f
}

pub const BODY: Font = weighted("IBM Plex Sans", Weight::Normal);
pub const MEDIUM: Font = weighted("IBM Plex Sans", Weight::Medium);
pub const SEMIBOLD: Font = weighted("IBM Plex Sans", Weight::Semibold);
pub const MONO: Font = weighted("Space Mono", Weight::Normal);
pub const MONO_BOLD: Font = weighted("Space Mono", Weight::Bold);
pub const HEADLINE: Font = weighted("Manrope", Weight::Semibold);
pub const HEADLINE_BOLD: Font = weighted("Manrope", Weight::Bold);

pub fn app_theme() -> Theme {
    Theme::custom(
        "PulseBench".into(),
        iced::theme::Palette {
            background: SURFACE,
            text: ON_SURFACE,
            primary: SECONDARY,
            success: SUCCESS,
            danger: PRIMARY,
        },
    )
}

pub fn method_color(method: &str) -> Color {
    match method {
        "GET" => SUCCESS,
        "POST" => PRIMARY,
        "PUT" | "PATCH" => SECONDARY,
        "DELETE" => WARNING,
        _ => MUTED,
    }
}

pub fn status_tone(status: u16) -> (Color, Color) {
    match status {
        200..=299 => (SUCCESS_CONTAINER, ON_SUCCESS_CONTAINER),
        100..=199 | 300..=399 => (SECONDARY_CONTAINER, ON_SECONDARY_CONTAINER),
        400..=499 => (WARNING_CONTAINER, ON_WARNING_CONTAINER),
        _ => (PRIMARY_CONTAINER, ON_PRIMARY_CONTAINER),
    }
}

pub fn fill(bg: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(bg.into()),
        text_color: Some(ON_SURFACE),
        ..Default::default()
    }
}

pub fn boxed(bg: Color, outline: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(bg.into()),
        text_color: Some(ON_SURFACE),
        border: border::rounded(radius).color(outline).width(1),
        ..Default::default()
    }
}

pub fn pill(bg: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(bg.into()),
        border: border::rounded(radius),
        ..Default::default()
    }
}

pub fn card() -> impl Fn(&Theme) -> container::Style {
    boxed(SURFACE, OUTLINE, 6.0)
}

pub fn inset() -> impl Fn(&Theme) -> container::Style {
    boxed(SURFACE_LOW, OUTLINE, 6.0)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    Primary,
    Accent,
    Outline,
    Ghost,
    Selected,
    Danger,
    Tab,
    Segment,
    Link,
}

pub fn btn(kind: Btn) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, fg, outline): (Option<Color>, Color, Option<Color>) = match kind {
            Btn::Primary => (
                Some(if hover { PRIMARY_HOVER } else { PRIMARY }),
                SURFACE,
                Some(PRIMARY),
            ),
            Btn::Accent => (
                Some(if hover { SECONDARY_HOVER } else { SECONDARY }),
                SURFACE,
                Some(SECONDARY),
            ),
            Btn::Outline => (
                Some(if hover { SURFACE_CONTAINER } else { SURFACE }),
                ON_SURFACE,
                Some(OUTLINE),
            ),
            Btn::Ghost => (
                hover.then_some(SURFACE_CONTAINER),
                if hover { ON_SURFACE } else { MUTED },
                None,
            ),
            Btn::Selected => (Some(SURFACE), ON_SURFACE, Some(OUTLINE)),
            Btn::Danger => (
                Some(if hover { PRIMARY_CONTAINER } else { SURFACE }),
                PRIMARY,
                Some(PRIMARY),
            ),
            Btn::Tab => (None, if hover { ON_SURFACE } else { MUTED }, None),
            Btn::Segment => (Some(SURFACE_CONTAINER), ON_SURFACE, None),
            Btn::Link => (
                Some(if hover { SECONDARY_CONTAINER } else { SURFACE }),
                SECONDARY,
                Some(SECONDARY),
            ),
        };
        let radius = if matches!(kind, Btn::Segment) {
            4.0
        } else {
            6.0
        };
        let mut style = button::Style {
            background: bg.map(Into::into),
            text_color: fg,
            border: border::rounded(radius)
                .width(if outline.is_some() { 1 } else { 0 })
                .color(outline.unwrap_or(Color::TRANSPARENT)),
            shadow: Default::default(),
        };
        if status == button::Status::Disabled {
            style.text_color = style.text_color.scale_alpha(0.5);
            style.background = style.background.map(|b| b.scale_alpha(0.5));
        }
        style
    }
}

pub fn input(bg: Color) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| text_input::Style {
        background: bg.into(),
        border: border::rounded(6).width(1).color(match status {
            text_input::Status::Focused => SECONDARY,
            text_input::Status::Hovered => OUTLINE_STRONG,
            _ => OUTLINE,
        }),
        icon: MUTED,
        placeholder: OUTLINE_STRONG,
        value: ON_SURFACE,
        selection: SECONDARY_CONTAINER,
    }
}

pub fn bare_input(fg: Color) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| text_input::Style {
        background: if status == text_input::Status::Focused {
            SURFACE.into()
        } else {
            Color::TRANSPARENT.into()
        },
        border: border::rounded(4)
            .width(if status == text_input::Status::Focused {
                1
            } else {
                0
            })
            .color(SECONDARY_CONTAINER),
        icon: MUTED,
        placeholder: OUTLINE_STRONG,
        value: fg,
        selection: SECONDARY_CONTAINER,
    }
}

pub fn editor_style(bg: Color) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
    move |_, status| text_editor::Style {
        background: bg.into(),
        border: border::rounded(6).width(1).color(match status {
            text_editor::Status::Focused => SECONDARY,
            _ => OUTLINE,
        }),
        icon: MUTED,
        placeholder: OUTLINE_STRONG,
        value: ON_SURFACE,
        selection: SECONDARY_CONTAINER,
    }
}

pub fn select(
    bg: Color,
    fg: Color,
    outlined: bool,
) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    move |_, status| pick_list::Style {
        text_color: fg,
        placeholder_color: OUTLINE_STRONG,
        handle_color: MUTED,
        background: bg.into(),
        border: border::rounded(5)
            .width(if outlined { 1 } else { 0 })
            .color(match status {
                pick_list::Status::Opened => SECONDARY,
                _ => OUTLINE,
            }),
    }
}

pub fn menu(_: &Theme) -> menu::Style {
    menu::Style {
        background: SURFACE.into(),
        border: border::rounded(6).width(1).color(OUTLINE),
        text_color: ON_SURFACE,
        selected_text_color: ON_SECONDARY_CONTAINER,
        selected_background: SECONDARY_CONTAINER.into(),
    }
}

pub fn switch(_: &Theme, status: toggler::Status) -> toggler::Style {
    let on = match status {
        toggler::Status::Active { is_toggled } | toggler::Status::Hovered { is_toggled } => {
            is_toggled
        }
        toggler::Status::Disabled => false,
    };
    toggler::Style {
        background: if on { SECONDARY } else { SURFACE_HIGH },
        background_border_width: 0.0,
        background_border_color: Color::TRANSPARENT,
        foreground: SURFACE,
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
    }
}

pub fn check(_: &Theme, status: checkbox::Status) -> checkbox::Style {
    let on = match status {
        checkbox::Status::Active { is_checked }
        | checkbox::Status::Hovered { is_checked }
        | checkbox::Status::Disabled { is_checked } => is_checked,
    };
    checkbox::Style {
        background: if on { PRIMARY } else { SURFACE }.into(),
        icon_color: SURFACE,
        border: border::rounded(3)
            .width(1)
            .color(if on { PRIMARY } else { OUTLINE_STRONG }),
        text_color: Some(ON_SURFACE),
    }
}

pub fn radio_style(_: &Theme, status: radio::Status) -> radio::Style {
    let (on, hovered) = match status {
        radio::Status::Active { is_selected } => (is_selected, false),
        radio::Status::Hovered { is_selected } => (is_selected, true),
    };
    radio::Style {
        background: if hovered {
            SECONDARY_CONTAINER
        } else {
            SURFACE
        }
        .into(),
        dot_color: SECONDARY,
        border_width: 1.5,
        border_color: if on || hovered {
            SECONDARY
        } else {
            OUTLINE_STRONG
        },
        text_color: Some(ON_SURFACE),
    }
}

pub fn scroll(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
        rail.background = None;
        rail.scroller.color = SURFACE_HIGH.scale_alpha(1.0);
        rail.scroller.border = border::rounded(4);
    }
    if !matches!(status, scrollable::Status::Active) {
        style.vertical_rail.scroller.color = OUTLINE_STRONG;
        style.horizontal_rail.scroller.color = OUTLINE_STRONG;
    }
    style
}
