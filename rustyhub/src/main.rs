//! RustyHub: a single icon to run, configure and watch over mods. Not affiliated with the Rust Foundation.
#![windows_subsystem = "windows"]
mod agent;
mod app;
mod app_data;
mod sky;
mod as_mod;
mod config;
mod usage;
mod install;
mod definition;
mod window;
mod language;
mod core;
mod pixels;
mod icons;
mod self_update;
mod catalog;
mod downloads;
mod hotkeys;
mod theme;
mod backup;
mod tray;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--finestra") => return window::apri(),
        Some("--uninstall") => return install::disinstalla(),
        Some("--version" | "-V") => return scrivi(concat!("rustyhub ", env!("CARGO_PKG_VERSION"))),
        Some("--help" | "-h") => return scrivi("RustyHub: a dashboard for your Rust apps and mods.\n\nUsage: rustyhub [--version | --help | --uninstall]\n\nWithout options it starts next to the clock."),
        _ => {}
    }
    if std::env::current_exe().is_ok_and(|e| install::da_installatore(&e)) { return window::installatore() }
    let _ = core::avvia(std::env::args().nth(1).as_deref() == Some("--apri"));
}
/// A windowed program has no terminal of its own: it uses the one it was started from, if any.
fn scrivi(t: &str) {
    use std::io::Write;
    unsafe { let _ = windows::Win32::System::Console::AttachConsole(windows::Win32::System::Console::ATTACH_PARENT_PROCESS); }
    let _ = writeln!(std::io::stdout(), "{t}");
}
