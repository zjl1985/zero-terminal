#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod files;
mod local_shell;
mod session;
mod ssh;
mod terminal;
mod theme;

use cpui::Options;

fn main() -> Result<(), cpui::Error> {
    let options = Options::new("Zero Terminal")
        .size(1180, 740)
        .min_size(800, 480)
        .integrated_title_bar(true)
        .themes(theme::light(), theme::dark());
    cpui::run(options, app::Workspace::default())
}
