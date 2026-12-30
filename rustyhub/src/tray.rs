//! RustyHub's apps are opened from here: their icons next to the clock are removed, hidden ones included.
//! When the bar collects the icons it takes care of this, and the list that arrives here is empty.
use crate::app::{percorso, pid};
use rustyhub_mod::belongs_to;
use std::{collections::HashMap, sync::{Mutex, MutexGuard, Once}, time::Duration};
use windows::Win32::{Foundation::*, System::Registry::*, UI::{Shell::*, WindowsAndMessaging::*}};
use windows_core::*;

/// The apps, in the form `belongs_to` expects, and those whose icon we removed: program and process.
struct Stato { app: Vec<String>, tolte: Vec<(String, u32)> }
static STATO: Mutex<Stato> = Mutex::new(Stato { app: vec![], tolte: vec![] });
fn stato() -> MutexGuard<'static, Stato> { STATO.lock().unwrap_or_else(|e| e.into_inner()) }

/// The current apps. Those no longer in the list get their icon back.
pub fn nostre(app: Vec<String>) {
    static PARTI: Once = Once::new();
    if !app.is_empty() { PARTI.call_once(|| { std::thread::spawn(|| { let mut v = Visti::default(); loop { v.giro(); std::thread::sleep(Duration::from_secs(1)) } }); }) }
    let mut s = stato();
    if s.app == app { return }
    s.app = app;
    let Stato { app, tolte } = &mut *s;
    tolte.retain(|(p, n)| { let resta = app.iter().any(|a| belongs_to(a, p)); if !resta { rimetti(*n) } resta });
}
/// Asks the app to send its icon again, as Windows does when Explorer restarts. With a GUID there's no telling which window owns it: they all hear it.
fn rimetti(pid: u32) { for (_, h) in finestre(&[pid]) { unsafe { let _ = PostMessageW(Some(HWND(h as _)), RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0)); } } }

/// What doesn't need reading again every second: the programs of known processes and the known icons.
#[derive(Default)]
struct Visti { programmi: HashMap<u32, Option<String>>, aperti: Vec<(u32, String)>, note: Vec<(String, Icona)>, giri: u32 }
impl Visti { fn giro(&mut self) {
    let app = stato().app.clone();
    if app.is_empty() { return }
    self.programmi = pid().into_iter().map(|p| (p, self.programmi.remove(&p).unwrap_or_else(|| percorso(p)))).collect();
    let mut aperti: Vec<_> = self.programmi.iter().filter_map(|(n, p)| Some((*n, p.clone()?))).filter(|p| app.iter().any(|a| belongs_to(a, &p.1))).collect();
    aperti.sort();
    self.giri += 1;
    // an icon never seen before joins the list shortly after the app starts
    if self.aperti != aperti { self.giri = 0 }
    if self.giri < 5 || self.giri % 10 == 0 { self.note = if aperti.is_empty() { vec![] } else { conosciute() } }
    self.aperti = aperti;
    let (aperti, note) = (&self.aperti, &self.note);
    let finestre = if note.is_empty() { vec![] } else { finestre(&aperti.iter().map(|p| p.0).collect::<Vec<_>>()) };
    for (pid, p) in aperti {
        for (_, id) in note.iter().filter(|n| stesso(&n.0, p)) {
            for h in finestre.iter().filter(|f| f.0 == *pid).map(|f| f.1) {
                let mut s = stato();
                // meanwhile the app may have been removed from RustyHub
                if !s.app.iter().any(|a| belongs_to(a, p)) || !togli(h, id) { continue }
                if !s.tolte.iter().any(|t| t.1 == *pid) { s.tolte.push((p.clone(), *pid)) }
            }
        }
    }
    stato().tolte.retain(|t| aperti.iter().any(|p| p.0 == t.1));
} }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Icona { Numero(u32), Guid(GUID) }
/// True if Windows had that icon.
fn togli(h: isize, i: &Icona) -> bool {
    let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: HWND(h as _), ..Default::default() };
    match i { Icona::Numero(u) => n.uID = *u, Icona::Guid(g) => { n.uFlags = NIF_GUID; n.guidItem = *g } }
    unsafe { Shell_NotifyIconW(NIM_DELETE, &n) }.as_bool()
}
/// The icons Windows has seen so far: program and number, or GUID. It's the list in Settings, Taskbar.
fn conosciute() -> Vec<(String, Icona)> { unsafe {
    let (mut v, mut k) = (vec![], HKEY::default());
    if RegOpenKeyExW(HKEY_CURRENT_USER, w!(r"Control Panel\NotifyIconSettings"), None, KEY_READ, &mut k).is_err() { return v }
    for i in 0.. {
        let (mut n, mut l) = ([0u16; 256], 256);
        if RegEnumKeyExW(k, i, Some(PWSTR(n.as_mut_ptr())), &mut l, None, None, None, None).is_err() { break }
        let sotto = HSTRING::from_wide(&n[..l as usize]);
        let testo = |nome| {
            let (mut b, mut l) = ([0u16; 1024], 2048);
            RegGetValueW(k, &sotto, nome, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut l)).is_ok().then(|| String::from_utf16_lossy(&b[..(l as usize / 2).saturating_sub(1)]))
        };
        let Some(p) = testo(w!("ExecutablePath")) else { continue };
        let guid = testo(w!("IconGuid")).and_then(|g| guid(&g));
        let (mut u, mut l) = (0u32, 4);
        let numero = RegGetValueW(k, &sotto, w!("UID"), RRF_RT_REG_DWORD, None, Some(&mut u as *mut _ as _), Some(&mut l)).is_ok().then_some(Icona::Numero(u));
        if let Some(i) = guid.map(Icona::Guid).or(numero) { v.push((p.to_lowercase(), i)) }
    }
    let _ = RegCloseKey(k);
    v
} }
fn guid(t: &str) -> Option<GUID> { u128::from_str_radix(&t.trim_matches(['{', '}']).replace('-', ""), 16).ok().filter(|g| *g != 0).map(GUID::from_u128) }
/// System folders are written as `{GUID}\rest`.
fn stesso(nota: &str, processo: &str) -> bool { match nota.strip_prefix('{').and_then(|n| n.split_once('}')) { Some((_, resto)) => resto.len() > 1 && processo.ends_with(resto), None => nota == processo } }
/// All windows of these processes, even those that only receive messages.
fn finestre(pid: &[u32]) -> Vec<(u32, isize)> { unsafe {
    let mut v = vec![];
    for sopra in [None, Some(HWND_MESSAGE)] {
        let mut dopo = None;
        while let Ok(h) = FindWindowExW(sopra, dopo, None, None) {
            let mut p = 0;
            GetWindowThreadProcessId(h, Some(&mut p));
            if pid.contains(&p) { v.push((p, h.0 as isize)) }
            dopo = Some(h);
        }
    }
    v
} }

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn riconosce_il_programma() {
        assert!(stesso(r"c:\a\arke.exe", r"c:\a\arke.exe") && !stesso(r"c:\a\arke.exe", r"c:\b\arke.exe"));
        assert!(stesso(r"{6d809377-6af0-444b-8957-a3773f02200e}\argus\argus.exe", r"c:\program files\argus\argus.exe"));
        assert!(!stesso(r"{6d809377-6af0-444b-8957-a3773f02200e}\argus\argus.exe", r"c:\program files\altro\argus.exe") && !stesso("{x}", r"c:\a.exe"));
        assert_eq!(guid("{0CAA9B7E-74ED-8890-A7B4-8161052A40F6}"), Some(GUID::from_u128(0x0CAA9B7E_74ED_8890_A7B4_8161052A40F6)));
        assert_eq!([guid(""), guid("{no}"), guid("{00000000-0000-0000-0000-000000000000}")], [None; 3]);
    }
}
