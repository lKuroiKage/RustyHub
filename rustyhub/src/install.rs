//! Installing and removing RustyHub for the current user: its folder, the Start menu and the Windows list of apps.
//! The installer is this same program with "setup" in its file name.
use crate::{app::Esito, config::{Config, dati}, core, language::traduci};
use std::path::{Path, PathBuf};
use windows::Win32::{
    Foundation::*,
    System::{Com::*, Registry::*, Threading::*},
    UI::{Shell::{IShellLinkW, ShellLink}, WindowsAndMessaging::*},
};
use windows_core::*;

const VOCE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\RustyHub");
const DISCO: &str = "Non riesco a scrivere sul disco.";

fn base(v: &str) -> PathBuf { PathBuf::from(std::env::var_os(v).unwrap_or_default()) }
pub fn programma() -> PathBuf { base("LOCALAPPDATA").join(r"Programs\RustyHub\rustyhub.exe") }
fn collegamento() -> PathBuf { base("APPDATA").join(r"Microsoft\Windows\Start Menu\Programs\RustyHub.lnk") }
/// "RustyHub-Setup.exe", and also "RustyHub-Setup (1).exe".
pub fn da_installatore(f: &Path) -> bool { f.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("setup")) }

pub fn installa() -> Esito<()> {
    let b = std::env::current_exe().and_then(std::fs::read).map_err(|_| DISCO)?;
    ferma()?;
    let p = programma();
    scrivi(&p, &b).map_err(|_| DISCO)?;
    collega(&p, &collegamento()).map_err(|_| DISCO)?;
    registra(&p, b.len());
    core::avvio_segue(&p);
    Ok(())
}
/// Written separately and then swapped: if the disk fails, the previous program stays whole.
fn scrivi(p: &Path, b: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(p.parent().unwrap())?;
    let nuovo = p.with_extension("exe.nuovo");
    std::fs::write(&nuovo, b)?;
    std::fs::rename(nuovo, p)
}
pub fn collega(p: &Path, dove: &Path) -> Result<()> { unsafe {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    l.SetPath(&HSTRING::from(p))?;
    l.SetWorkingDirectory(&HSTRING::from(p.parent().unwrap()))?;
    l.cast::<IPersistFile>()?.Save(&HSTRING::from(dove), true)
} }
/// The entry in the "Installed apps" list of Windows.
fn registra(p: &Path, peso: usize) { unsafe {
    let (exe, cartella) = (p.display().to_string(), p.parent().unwrap().display().to_string());
    for (n, v) in [(w!("DisplayName"), "RustyHub"), (w!("DisplayVersion"), env!("CARGO_PKG_VERSION")), (w!("Publisher"), "lKuroiKage"), (w!("DisplayIcon"), &exe), (w!("InstallLocation"), &cartella),
        (w!("URLInfoAbout"), &format!("https://github.com/{}", crate::self_update::PROGETTO)), (w!("UninstallString"), &format!("\"{exe}\" --uninstall"))] {
        let t: Vec<u16> = v.encode_utf16().chain([0]).collect();
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, VOCE, n, REG_SZ.0, Some(t.as_ptr() as _), t.len() as u32 * 2);
    }
    for (n, v) in [(w!("NoModify"), 1u32), (w!("NoRepair"), 1), (w!("EstimatedSize"), peso as u32 / 1024)] { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, VOCE, n, REG_DWORD.0, Some(&v as *const _ as _), 4); }
} }
/// After RustyHub has updated itself, Windows must show the new version.
pub fn rinfresca() {
    let p = programma();
    if !std::env::current_exe().is_ok_and(|e| e.as_os_str().eq_ignore_ascii_case(p.as_os_str())) { return }
    if unsafe { RegGetValueW(HKEY_CURRENT_USER, VOCE, w!("UninstallString"), RRF_RT_REG_SZ, None, None, None) }.is_err() { return }
    if let Ok(m) = p.metadata() { registra(&p, m.len() as usize) }
}
/// Asks the running RustyHub to quit, with its mods, and waits for it.
fn ferma() -> Esito<()> { unsafe {
    if std::env::var_os("RUSTYHUB_DATA").is_some() { return Ok(()) } // a test copy leaves the real one alone
    let Ok(h) = FindWindowW(core::CLASSE, None) else { return Ok(()) };
    let mut pid = 0;
    GetWindowThreadProcessId(h, Some(&mut pid));
    let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return Err("Chiudi RustyHub e riprova.".into()) };
    let p = Owned::new(p);
    let _ = PostMessageW(Some(h), WM_COMMAND, WPARAM(core::CHIUDI), LPARAM(0));
    if WaitForSingleObject(*p, 15_000) == WAIT_OBJECT_0 { Ok(()) } else { Err("Chiudi RustyHub e riprova.".into()) }
} }

pub fn lingua() -> String { Config::leggi(&dati()).generali.lingua }
pub fn messaggio(t: &str, come: MESSAGEBOX_STYLE) -> bool { unsafe { MessageBoxW(None, &HSTRING::from(t), w!("RustyHub"), come | MB_SETFOREGROUND) == IDYES } }

/// Started by Windows. Mods, added apps and settings stay in their folder.
pub fn disinstalla() {
    let l = lingua();
    let t = |s| traduci(&l, s).to_string();
    if !messaggio(&format!("{}\n\n{}\n{}", t("Vuoi disinstallare RustyHub?"), t("Le mod, le app aggiunte e le impostazioni restano qui:"), dati().display()), MB_YESNO | MB_ICONQUESTION) { return }
    if let Err(e) = ferma() { messaggio(&t(&e), MB_ICONERROR); return }
    // the icons taken out of Start go back while there is still a program that can do it
    crate::start_menu::rimetti_tutto(&dati(), &Config::leggi(&dati()));
    let p = programma();
    // a running program can't be deleted, but it can be moved: Windows empties that folder by itself
    if p.is_file() && std::fs::rename(&p, std::env::temp_dir().join(format!("rustyhub-{}.exe", std::process::id()))).is_err() { messaggio(&t(DISCO), MB_ICONERROR); return }
    core::avvio_via(&p);
    let _ = std::fs::remove_file(collegamento());
    unsafe { let _ = RegDeleteKeyW(HKEY_CURRENT_USER, VOCE); }
    let _ = std::env::set_current_dir(std::env::temp_dir()); // otherwise the folder stays busy
    let _ = std::fs::remove_dir(p.parent().unwrap()); // only if nothing else is inside
    messaggio(&t("RustyHub è stato disinstallato."), MB_ICONINFORMATION);
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn riconosce_il_nome() {
        for n in ["RustyHub-Setup.exe", "RustyHub-Setup (1).exe", r"C:\x\rustyhub-setup.EXE"] { assert!(da_installatore(Path::new(n)), "{n}") }
        for n in ["rustyhub.exe", "RustyHub-x86-64.exe", r"C:\setup\rustyhub.exe"] { assert!(!da_installatore(Path::new(n)), "{n}") }
    }
    #[test]
    fn copia_e_collegamento() {
        let d = std::env::temp_dir().join(format!("rustyhub-installa-{}", std::process::id()));
        let p = d.join(r"Programs\RustyHub\rustyhub.exe");
        for b in [&b"prima"[..], b"dopo"] { scrivi(&p, b).unwrap(); assert_eq!(std::fs::read(&p).unwrap(), b); }
        assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
        let l = d.join("RustyHub.lnk");
        collega(&p, &l).unwrap();
        assert!(std::fs::read(&l).unwrap().starts_with(&[0x4c, 0, 0, 0]));
        std::fs::remove_dir_all(d).unwrap();
    }
}
