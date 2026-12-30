#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod seed;
mod theme;
mod ui;

use app::PulseBenchApp;
use iced::{window, Size};
use tracing_subscriber::EnvFilter;

fn main() -> iced::Result {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()))
        .try_init();

    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut settings = window::Settings {
        size: Size::new(1440.0, 900.0),
        min_size: Some(Size::new(1200.0, 720.0)),
        decorations: false,
        exit_on_close_request: false,
        ..Default::default()
    };
    #[cfg(windows)]
    {
        settings.platform_specific.undecorated_shadow = true;
    }

    let mut application =
        iced::application("PulseBench", PulseBenchApp::update, PulseBenchApp::view)
            .subscription(PulseBenchApp::subscription)
            .theme(PulseBenchApp::theme)
            .default_font(theme::BODY)
            .antialiasing(false)
            .window(settings)
            .centered()
            .font(iced_fonts::BOOTSTRAP_FONT_BYTES);
    for font in theme::FONTS {
        application = application.font(font);
    }
    application.run_with(PulseBenchApp::new)
}
