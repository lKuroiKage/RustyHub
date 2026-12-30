//! RustyHub: un'icona sola per accendere, configurare e sorvegliare le mod. Non affiliato alla Rust Foundation.
#![windows_subsystem = "windows"]
mod app;
mod cielo;
mod come_mod;
mod config;
mod consumi;
mod definizione;
mod finestra;
mod lingua;
mod nucleo;
mod retino;
mod rilievo;
mod rinnova;
mod negozio;
mod scaricati;
mod tasti;
mod tema;
mod valigia;
mod vassoio;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--finestra") => return finestra::apri(),
        Some("--version" | "-V") => return scrivi(concat!("rustyhub ", env!("CARGO_PKG_VERSION"))),
        Some("--help" | "-h") => return scrivi("RustyHub: one icon to run and configure Windows mods and Rust apps.\n\nUsage: rustyhub [--version | --help]\n\nWithout options it starts next to the clock."),
        _ => {}
    }
    let _ = nucleo::avvia(std::env::args().nth(1).as_deref() == Some("--apri"));
}
/// Un programma con finestre non ha un terminale suo: usa quello da cui è partito, se c'è.
fn scrivi(t: &str) {
    use std::io::Write;
    unsafe { let _ = windows::Win32::System::Console::AttachConsole(windows::Win32::System::Console::ATTACH_PARENT_PROCESS); }
    let _ = writeln!(std::io::stdout(), "{t}");
}
