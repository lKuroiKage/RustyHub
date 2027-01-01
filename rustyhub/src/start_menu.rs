//! An app's icon out of the Start menu. Its shortcut is moved aside, never deleted, and goes back when the app or RustyHub is removed.
use crate::{app::{self, file_in}, config::Config, install::messaggio, language::traduci};
use std::{path::{Path, PathBuf}, sync::Mutex};
use windows::Win32::{System::Com::*, UI::{Shell::{IShellLinkW, ShellLink}, WindowsAndMessaging::{MB_ICONQUESTION, MB_YESNO}}};
use windows_core::*;

static UNO_ALLA_VOLTA: Mutex<()> = Mutex::new(());

/// Where shortcuts are shown, and where they wait.
struct Posto { start: PathBuf, via: PathBuf }
fn prova() -> bool { std::env::var_os("RUSTYHUB_DATA").is_some() }
fn mio(dati: &Path) -> Posto {
    if prova() { return Posto { start: dati.join("menu-mio"), via: dati.join("start") } }
    Posto { start: PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Start Menu\Programs"), via: dati.join("start") }
}
/// Everyone's: changing it takes administrator rights.
fn di_tutti(dati: &Path) -> Posto {
    if prova() { return Posto { start: dati.join("menu-tutti"), via: dati.join("start-tutti") } }
    let d = PathBuf::from(std::env::var_os("ProgramData").unwrap_or_default());
    Posto { start: d.join(r"Microsoft\Windows\Start Menu\Programs"), via: d.join(r"RustyHub\Start") }
}

/// The same program is always written the same way: Windows also has short names, such as RUNNER~1, and shortcuts use the long ones.
fn chiave(p: &str) -> String {
    let p = p.replace('/', "\\");
    let mut b = [0u16; 1024];
    let n = if p.contains('~') { unsafe { windows::Win32::Storage::FileSystem::GetLongPathNameW(&HSTRING::from(&p), Some(&mut b)) as usize } } else { 0 };
    if n > 0 && n < b.len() { String::from_utf16_lossy(&b[..n]).to_lowercase() } else { p.to_lowercase() }
}
/// The program a shortcut opens.
fn bersaglio(f: &Path) -> Option<String> { unsafe {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(f), STGM_READ).ok()?;
    let mut b = [0u16; 1024];
    l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
    let t = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?]);
    (!t.is_empty()).then(|| chiave(&t))
} }
/// Shortcuts and their programs. Not the ones that run when Windows starts: those aren't icons in the menu.
fn collegamenti(d: &Path) -> Vec<(PathBuf, String)> {
    file_in(d).into_iter().filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) && !f.strip_prefix(d).is_ok_and(|r| r.iter().next().is_some_and(|x| x.eq_ignore_ascii_case("Startup"))))
        .filter_map(|f| { let b = bersaglio(&f)?; Some((f, b)) }).collect()
}
fn sposta(f: &Path, a: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(a.parent().unwrap())?;
    std::fs::rename(f, a).or_else(|_| { std::fs::copy(f, a)?; std::fs::remove_file(f) })
}
/// Uninstalled: its icon would open nothing. On a drive that isn't connected now, it may still be there.
fn sparito(exe: &str) -> bool { let p = Path::new(exe); !p.exists() && p.ancestors().last().is_some_and(Path::exists) }

impl Posto {
    fn nascondi(&self, exe: &[String]) -> std::io::Result<()> {
        for (f, b) in collegamenti(&self.start) { if exe.contains(&b) { sposta(&f, &self.via.join(f.strip_prefix(&self.start).unwrap()))? } }
        Ok(())
    }
    fn mostra(&self, exe: &[String]) -> std::io::Result<()> {
        for (f, b) in collegamenti(&self.via) {
            if !exe.contains(&b) { continue }
            let a = self.start.join(f.strip_prefix(&self.via).unwrap());
            // an update of the app may have put it back already
            if a.exists() || sparito(&b) { std::fs::remove_file(&f)? } else { sposta(&f, &a)? }
        }
        Ok(())
    }
    fn nascosti(&self) -> Vec<String> { let mut v: Vec<_> = collegamenti(&self.via).into_iter().map(|x| x.1).collect(); v.sort(); v.dedup(); v }
}

/// Everyone's shortcuts, through a copy of RustyHub that asks Windows for permission.
fn con_permesso(dati: &Path, cosa: &str, exe: &[String]) -> bool {
    let p = di_tutti(dati);
    if exe.is_empty() { return true }
    if prova() { return if cosa == "nascondi" { p.nascondi(exe) } else { p.mostra(exe) }.is_ok() }
    let Ok(io) = std::env::current_exe() else { return false };
    let argomenti = format!("--start {cosa} {}", exe.iter().map(|e| format!("\"{e}\"")).collect::<Vec<_>>().join(" "));
    app::amministratore(&io, &argomenti)
}
/// That copy: it only touches everyone's menu.
pub fn aiutante(a: &[String]) -> i32 {
    let p = di_tutti(Path::new(""));
    let Some((cosa, exe)) = a.split_first() else { return 1 };
    if prova() { return 1 }
    match cosa.as_str() { "nascondi" => p.nascondi(exe), "mostra" => p.mostra(exe), _ => return 1 }.map_or(1, |_| 0)
}

/// The programs whose icon must not be in Start. Not the ones in RustyHub's folder: they never had one.
pub fn da_togliere(c: &Config) -> Vec<String> { c.app.values().filter(|a| !app::nostra(a) && !c.in_start(a)).map(|a| chiave(&a.exe)).collect() }
/// Brings Start to what the settings say. Icons of apps that are no longer in RustyHub go back too.
/// `chiedi`: something was just changed in the window, so Windows may ask for permission.
/// Returns the apps left as they were because permission was denied.
pub fn allinea(dati: &Path, c: &Config, chiedi: bool) -> Vec<String> {
    let _g = UNO_ALLA_VOLTA.lock();
    let via = da_togliere(c);
    let (io, tutti) = (mio(dati), di_tutti(dati));
    let torna = |p: &Posto| -> Vec<String> { p.nascosti().into_iter().filter(|e| !via.contains(e)).collect() };
    let _ = io.mostra(&torna(&io));
    if !via.is_empty() { let _ = io.nascondi(&via); }
    if !chiedi { return vec![] }
    let mut negati = vec![];
    let vanno: Vec<String> = if via.is_empty() { vec![] } else { collegamenti(&tutti.start).into_iter().map(|x| x.1).filter(|e| via.contains(e)).collect() };
    if !con_permesso(dati, "nascondi", &vanno) { negati.extend(vanno) }
    let tornano: Vec<String> = torna(&tutti).into_iter().filter(|e| !sparito(e)).collect();
    let (nostre, andate): (Vec<_>, Vec<_>) = tornano.iter().cloned().partition(|e| c.app.values().any(|a| chiave(&a.exe) == *e));
    while !con_permesso(dati, "mostra", &tornano) {
        // for an app that stays, its switch goes back. Nobody else would ever put back the icon of one that left
        if andate.is_empty() || !messaggio(traduci(&c.generali.lingua, "Per rimettere le icone in Start serve il permesso di amministratore. Vuoi riprovare?"), MB_YESNO | MB_ICONQUESTION) { negati.extend(nostre); break }
    }
    c.app.iter().filter(|(_, a)| negati.contains(&chiave(&a.exe))).map(|(k, _)| k.clone()).collect()
}
/// RustyHub is leaving, or starting over: everything goes back.
pub fn rimetti_tutto(dati: &Path, c: &Config) { allinea(dati, &Config { app: Default::default(), ..c.clone() }, true); }

#[cfg(test)]
mod prove {
    use super::*;
    /// Uninstalling and starting over. It needs its own folder: RUSTYHUB_DATA=… cargo test -- --ignored rimette_tutto
    #[test]
    #[ignore]
    fn rimette_tutto() {
        assert!(prova());
        let d = crate::config::dati();
        let exe = d.join("una.exe");
        for (i, p) in [mio(&d), di_tutti(&d)].iter().enumerate() { std::fs::create_dir_all(&p.start).unwrap(); std::fs::write(&exe, "x").unwrap(); crate::install::collega(&exe, &p.start.join(format!("{i}.lnk"))).unwrap(); }
        let visibili = || [mio(&d), di_tutti(&d)].iter().map(|p| collegamenti(&p.start).len()).sum::<usize>();
        let a = crate::config::AppScelta { exe: exe.display().to_string(), ..Default::default() };
        let c = Config { app: [("una".to_string(), a)].into_iter().collect(), ..Default::default() };
        allinea(&d, &c, true);
        assert_eq!(visibili(), 0);
        rimetti_tutto(&d, &c);
        assert_eq!(visibili(), 2);
        // one that keeps its icon, and one that is no longer here
        allinea(&d, &c, true);
        let mut si = c.clone();
        si.app.get_mut("una").unwrap().in_start = Some(true);
        allinea(&d, &si, true);
        assert_eq!(visibili(), 2);
    }
    #[test]
    fn va_e_torna() {
        let d = std::env::temp_dir().join(format!("rustyhub-start-{}", std::process::id()));
        let p = Posto { start: d.join("menu"), via: d.join("via") };
        let (a, b) = (d.join("Uno.exe"), d.join("due.exe"));
        for x in [&a, &b] { std::fs::create_dir_all(&d).unwrap(); std::fs::write(x, "x").unwrap(); }
        let c = |f: &str, e: &Path| { let f = p.start.join(f); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); crate::install::collega(e, &f).unwrap(); };
        c("Uno.lnk", &a); c(r"Gruppo\Uno.lnk", &a); c("Due.lnk", &b); c(r"Startup\Uno.lnk", &a);
        let ce = |f: &str| p.start.join(f).is_file();
        let e = [chiave(&a.display().to_string())];
        let prima = std::fs::read(p.start.join("Uno.lnk")).unwrap();
        p.nascondi(&e).unwrap();
        assert!(!ce("Uno.lnk") && !ce(r"Gruppo\Uno.lnk") && ce("Due.lnk") && ce(r"Startup\Uno.lnk"));
        assert_eq!(p.nascosti(), e);
        p.mostra(&["altro".into()]).unwrap();
        assert!(!ce("Uno.lnk"));
        p.mostra(&e).unwrap();
        assert!(ce(r"Gruppo\Uno.lnk") && p.nascosti().is_empty());
        assert_eq!(std::fs::read(p.start.join("Uno.lnk")).unwrap(), prima);
        // uninstalled while hidden: nothing to put back
        p.nascondi(&e).unwrap();
        std::fs::remove_file(&a).unwrap();
        p.mostra(&e).unwrap();
        assert!(!ce("Uno.lnk") && p.nascosti().is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }
}
