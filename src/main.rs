#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod files;
mod session;
mod ssh;
mod terminal;

use cpui::{Appearance, Color, Options, Theme};

fn main() -> Result<(), cpui::Error> {
    let theme = Theme {
        background: Color::hex(0x10151c),
        surface: Color::hex(0x171e28),
        muted: Color::hex(0x202b38),
        border: Color::hex(0x2a3543),
        border_strong: Color::hex(0x3b4a5d),
        ..Theme::dark().with_accent(Color::hex(0x86d6b2))
    };
    let options = Options::new("Zero Terminal")
        .size(1180, 740)
        .min_size(800, 480)
        .appearance(Appearance::Dark)
        .theme(theme);
    cpui::run(options, app::Workspace::default())
}
