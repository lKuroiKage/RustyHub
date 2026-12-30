//! Le app di RustyHub si aprono da qui: le loro icone vicino all'orologio si tolgono, anche tra quelle nascoste.
//! Quando la barra raccoglie le icone lo fa lei, e l'elenco che arriva qui è vuoto.
use crate::app::{percorso, pid};
use rustyhub_mod::fa_parte;
use std::{collections::HashMap, sync::{Mutex, MutexGuard, Once}, time::Duration};
use windows::Win32::{Foundation::*, System::Registry::*, UI::{Shell::*, WindowsAndMessaging::*}};
use windows_core::*;

/// Le app, come le vuole `fa_parte`, e quelle a cui abbiamo tolto l'icona: programma e processo.
struct Stato { app: Vec<String>, tolte: Vec<(String, u32)> }
static STATO: Mutex<Stato> = Mutex::new(Stato { app: vec![], tolte: vec![] });
fn stato() -> MutexGuard<'static, Stato> { STATO.lock().unwrap_or_else(|e| e.into_inner()) }

/// Le app di adesso. A quelle che non ci sono più torna l'icona.
pub fn nostre(app: Vec<String>) {
    static PARTI: Once = Once::new();
    if !app.is_empty() { PARTI.call_once(|| { std::thread::spawn(|| { let mut v = Visti::default(); loop { v.giro(); std::thread::sleep(Duration::from_secs(1)) } }); }) }
    let mut s = stato();
    if s.app == app { return }
    s.app = app;
    let Stato { app, tolte } = &mut *s;
    tolte.retain(|(p, n)| { let resta = app.iter().any(|a| fa_parte(a, p)); if !resta { rimetti(*n) } resta });
}
/// Chiede all'app di mandare di nuovo la sua icona, come fa Windows quando Esplora file riparte. Con un GUID non si sa di quale finestra sia: lo sentono tutte.
fn rimetti(pid: u32) { for (_, h) in finestre(&[pid]) { unsafe { let _ = PostMessageW(Some(HWND(h as _)), RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0)); } } }

/// Ciò che non serve rileggere ogni secondo: i programmi dei processi già visti e le icone conosciute.
#[derive(Default)]
struct Visti { programmi: HashMap<u32, Option<String>>, aperti: Vec<(u32, String)>, note: Vec<(String, Icona)>, giri: u32 }
impl Visti { fn giro(&mut self) {
    let app = stato().app.clone();
    if app.is_empty() { return }
    self.programmi = pid().into_iter().map(|p| (p, self.programmi.remove(&p).unwrap_or_else(|| percorso(p)))).collect();
    let mut aperti: Vec<_> = self.programmi.iter().filter_map(|(n, p)| Some((*n, p.clone()?))).filter(|p| app.iter().any(|a| fa_parte(a, &p.1))).collect();
    aperti.sort();
    self.giri += 1;
    // un'icona mai vista prima entra nell'elenco poco dopo l'avvio dell'app
    if self.aperti != aperti { self.giri = 0 }
    if self.giri < 5 || self.giri % 10 == 0 { self.note = if aperti.is_empty() { vec![] } else { conosciute() } }
    self.aperti = aperti;
    let (aperti, note) = (&self.aperti, &self.note);
    let finestre = if note.is_empty() { vec![] } else { finestre(&aperti.iter().map(|p| p.0).collect::<Vec<_>>()) };
    for (pid, p) in aperti {
        for (_, id) in note.iter().filter(|n| stesso(&n.0, p)) {
            for h in finestre.iter().filter(|f| f.0 == *pid).map(|f| f.1) {
                let mut s = stato();
                // intanto l'app può essere uscita da RustyHub
                if !s.app.iter().any(|a| fa_parte(a, p)) || !togli(h, id) { continue }
                if !s.tolte.iter().any(|t| t.1 == *pid) { s.tolte.push((p.clone(), *pid)) }
            }
        }
    }
    stato().tolte.retain(|t| aperti.iter().any(|p| p.0 == t.1));
} }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Icona { Numero(u32), Guid(GUID) }
/// Vero se Windows aveva quell'icona.
fn togli(h: isize, i: &Icona) -> bool {
    let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: HWND(h as _), ..Default::default() };
    match i { Icona::Numero(u) => n.uID = *u, Icona::Guid(g) => { n.uFlags = NIF_GUID; n.guidItem = *g } }
    unsafe { Shell_NotifyIconW(NIM_DELETE, &n) }.as_bool()
}
/// Le icone che Windows ha visto finora: programma e numero, o GUID. È l'elenco di Impostazioni, Barra delle applicazioni.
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
/// Le cartelle di sistema sono scritte come `{GUID}\resto`.
fn stesso(nota: &str, processo: &str) -> bool { match nota.strip_prefix('{').and_then(|n| n.split_once('}')) { Some((_, resto)) => resto.len() > 1 && processo.ends_with(resto), None => nota == processo } }
/// Tutte le finestre di questi processi, anche quelle che servono solo a ricevere messaggi.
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
