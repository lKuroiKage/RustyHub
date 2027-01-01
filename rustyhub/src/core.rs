//! The core: an icon next to the clock that turns mods on and off and watches over them. The window is a separate process.
use crate::{app, as_mod::Viva, config::*, definition::{self, Definizione}, hotkeys, tray};
use rustyhub_mod::{ModMessage, HubMessage};
use serde::{Serialize, de::DeserializeOwned};
use std::{cell::RefCell, collections::BTreeMap, io::{BufRead, Write}, os::windows::{io::AsRawHandle, process::CommandExt}, path::PathBuf, process::*, time::{Duration, Instant}};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{JobObjects::*, LibraryLoader::GetModuleHandleW, Registry::*, Threading::CREATE_NO_WINDOW},
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};
use windows_core::*;

pub const CLASSE: PCWSTR = w!("RustyHubNucleo");
/// WM_COMMAND number of "Quit" in the menu.
pub const CHIUDI: usize = 2;
const WM_ICONA: u32 = WM_APP + 1;
const WM_APRI: u32 = WM_APP + 2;
const WM_MOD: u32 = WM_APP + 3; // lparam: Box<(id, giro, Option<ModMessage>)>
const WM_FINESTRA: u32 = WM_APP + 4; // lparam: Box<Option<DaFinestra>>
const WM_RINNOVATO: u32 = WM_APP + 5; // updated by itself
const SILENZIO: Duration = Duration::from_secs(5);
const PARTENZA: Duration = Duration::from_secs(20);
const TENTATIVI: u32 = 3;
const AVVIO: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

thread_local!(static HUB: RefCell<Option<Hub>> = const { RefCell::new(None) });

/// A process we started, which we talk to in lines of JSON.
struct Figlio { processo: Child, input: Option<ChildStdin> }
impl Figlio {
    /// `ricevi` is called on another thread for every line, and with None when the process ends.
    fn avvia<T: DeserializeOwned>(mut c: Command, job: HANDLE, ricevi: impl Fn(Option<T>) + Send + 'static) -> std::io::Result<Figlio> {
        let mut p = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn()?;
        unsafe { let _ = AssignProcessToJobObject(job, HANDLE(p.as_raw_handle())); }
        let (input, output) = (p.stdin.take(), p.stdout.take().unwrap());
        std::thread::spawn(move || {
            for r in std::io::BufReader::new(output).lines() { let Ok(r) = r else { break }; if let Ok(m) = serde_json::from_str(&r) { ricevi(Some(m)) } }
            ricevi(None);
        });
        Ok(Figlio { processo: p, input })
    }
    fn invia(&mut self, m: &impl Serialize) { if let Some(i) = &mut self.input { let _ = writeln!(i, "{}", serde_json::to_string(m).unwrap()); } }
    /// Closes the input, which tells a mod to quit. If it's still there after 3 seconds, Windows closes it.
    fn chiudi(mut self) -> std::thread::JoinHandle<()> {
        self.input = None;
        std::thread::spawn(move || {
            for _ in 0..60 { if let Ok(Some(_)) = self.processo.try_wait() { return } std::thread::sleep(Duration::from_millis(50)); }
            let _ = self.processo.kill();
            let _ = self.processo.wait();
        })
    }
}

struct Mod { def: Definizione, figlio: Option<Figlio>, stato: StatoMod, giro: u32, cadute: u32, da: Instant, sentita: Option<Instant> }

struct Hub { hwnd: HWND, job: HANDLE, dati: PathBuf, config: Config, moduli: Vec<Mod>, vive: BTreeMap<String, Viva>, finestra: Option<Figlio>, tic: Instant, pari: bool, icona: HICON, riavvia: Option<bool>, da_zero: Option<(bool, bool)> } // to be restarted, and whether to reopen the window; starting over, whether settings and mods go too

fn posta<T>(h: isize, m: u32, x: T) { unsafe { let _ = PostMessageW(Some(HWND(h as _)), m, WPARAM(0), LPARAM(Box::into_raw(Box::new(x)) as isize)); } }

impl Mod {
    fn nuova(def: Definizione) -> Mod { Mod { def, figlio: None, stato: StatoMod::default(), giro: 0, cadute: 0, da: Instant::now(), sentita: None } }
    fn ferma(&mut self, fase: Fase, testo: &str) { self.stato = StatoMod { fase, testo: testo.into(), pid: 0 }; if let Some(f) = self.figlio.take() { f.chiudi(); } }
}

impl Hub {
    fn impostazioni(&self, def: &Definizione) -> HubMessage {
        let mut valori = def.valori(&self.config.moduli.get(&def.id).cloned().unwrap_or_default().valori);
        valori.insert("_app".into(), self.config.app.iter().map(|(id, a)| app::prefisso(&self.dati, id, a)).collect::<Vec<_>>().into());
        HubMessage::Settings { language: self.config.generali.lingua.clone(), values: valori }
    }
    fn a_tutte(&mut self) { for i in 0..self.moduli.len() { let m = self.impostazioni(&self.moduli[i].def); if let Some(f) = &mut self.moduli[i].figlio { f.invia(&m) } } }
    /// The bar shows it, since it knows the apps' icons. If the app has none, its window opens.
    fn menu_di(&mut self, id: &str) {
        let Some(a) = self.config.app.get(id) else { return };
        let nome = format!("menu:{}", app::prefisso(&self.dati, id, a));
        if !barra_con_icone(&self.moduli, &self.config) { app::apri(&app::programma(&self.dati, id, a)); return }
        unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
        if let Some(i) = self.trova("barra") && let Some(f) = &mut self.moduli[i].figlio { f.invia(&HubMessage::Action { name: nome }) }
    }
    /// For the menu: id, name, program, whether it's open.
    fn app(&self) -> Vec<(String, String, PathBuf, bool)> {
        let aperti = app::processi();
        let mut v: Vec<_> = self.config.app.iter().map(|(id, a)| { let p = app::prefisso(&self.dati, id, a); (id.clone(), a.nome.clone(), app::programma(&self.dati, id, a), aperti.iter().any(|x| rustyhub_mod::belongs_to(&p, &x.1))) }).filter(|x| x.2.is_file()).collect();
        v.sort_by_key(|x| x.1.to_lowercase());
        v
    }
    fn trova(&self, id: &str) -> Option<usize> { self.moduli.iter().position(|m| m.def.id == id) }
    /// Only what needs no permission: the window takes care of the rest. An update of an app may have put its icon back.
    fn guarda_start(&self) { let (d, c) = (self.dati.clone(), self.config.clone()); std::thread::spawn(move || crate::start_menu::allinea(&d, &c, false)); }
    fn salva(&self) { let _ = self.config.salva(&self.dati); }

    /// Brings every mod to the state it should have: on if installed and turned on, closed otherwise.
    fn allinea(&mut self) {
        for i in 0..self.moduli.len() {
            let voluta = self.config.moduli.get(&self.moduli[i].def.id).is_some_and(|s| s.installata && s.accesa);
            let m = &mut self.moduli[i];
            if !voluta { m.cadute = 0; if m.stato.fase != Fase::Spenta { m.ferma(Fase::Spenta, "") } }
            else if m.figlio.is_none() && m.stato.fase != Fase::Bloccata { self.avvia(i) }
        }
    }
    fn avvia(&mut self, i: usize) {
        let msg = self.impostazioni(&self.moduli[i].def);
        let (hwnd, job) = (self.hwnd.0 as isize, self.job);
        let m = &mut self.moduli[i];
        m.giro += 1;
        let (id, giro) = (m.def.id.clone(), m.giro);
        let mut c = Command::new(m.def.cartella.join(&m.def.programma));
        c.current_dir(&m.def.cartella);
        match Figlio::avvia::<ModMessage>(c, job, move |x| posta(hwnd, WM_MOD, (id.clone(), giro, x))) {
            Ok(mut f) => {
                f.invia(&msg);
                m.stato = StatoMod { fase: Fase::Avvio, testo: String::new(), pid: f.processo.id() };
                m.figlio = Some(f); m.da = Instant::now(); m.sentita = None;
            }
            Err(_) => m.stato = StatoMod { fase: Fase::Bloccata, testo: "Il programma della mod non parte.".into(), pid: 0 },
        }
    }
    /// The mod closed by itself or doesn't answer: it restarts, but no more than three times in a row.
    fn caduta(&mut self, i: usize, testo: &str) {
        let id = self.moduli[i].def.id.clone();
        let riavvia = self.config.moduli.get(&id).and_then(|s| s.valori.get("restart").or(s.valori.get("riavvia"))).and_then(|v| v.as_bool()).unwrap_or(true);
        let m = &mut self.moduli[i];
        m.cadute += 1;
        if let Some(mut f) = m.figlio.take() { let _ = f.processo.kill(); let _ = f.processo.wait(); }
        if riavvia && m.cadute < TENTATIVI { self.avvia(i) } else { m.stato = StatoMod { fase: Fase::Bloccata, testo: testo.into(), pid: 0 }; }
    }

    /// The apps to keep always open: true if something changed.
    fn guarda_app(&mut self) -> bool {
        let come: Vec<_> = self.config.app.iter().filter_map(|(id, a)| a.come_mod.filter(|c| c.sempre).map(|_| (id.clone(), app::prefisso(&self.dati, id, a), app::programma(&self.dati, id, a)))).collect();
        self.vive.retain(|id, _| come.iter().any(|c| c.0 == *id));
        // apps close by themselves while the PC shuts down: don't reopen them
        if come.is_empty() || unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0 { return false }
        let (aperti, mut cambiato) = (app::processi(), false);
        for (id, x, p) in come {
            let v = self.vive.entry(id).or_default();
            let prima = v.stato.clone();
            if v.passo(aperti.iter().any(|y| rustyhub_mod::belongs_to(&x, &y.1)), p.is_file(), Instant::now()) { std::thread::spawn(move || app::apri(&p)); } // the permission prompt can keep it waiting
            cambiato |= v.stato != prima;
        }
        cambiato
    }
    /// Every second.
    fn sorveglia(&mut self) {
        let ora = Instant::now();
        // the PC was asleep: the silence isn't the mods' fault
        let sospeso = ora - self.tic > Duration::from_secs(4);
        self.tic = ora;
        let mut cambiato = false;
        for i in 0..self.moduli.len() {
            let m = &mut self.moduli[i];
            let Some(f) = &mut m.figlio else { continue };
            if sospeso { m.da = ora; if m.sentita.is_some() { m.sentita = Some(ora) } }
            let muta = match m.sentita { Some(t) => ora - t > SILENZIO, None => ora - m.da > PARTENZA };
            if muta { self.caduta(i, "Non risponde da 5 secondi."); cambiato = true; continue }
            f.invia(&HubMessage::Ping);
            if m.cadute > 0 && ora - m.da > Duration::from_secs(60) { m.cadute = 0 }
        }
        self.pari = !self.pari;
        if self.pari { cambiato |= self.guarda_app() }
        tray::nostre(if barra_con_icone(&self.moduli, &self.config) { vec![] } else { self.config.app.iter().filter(|x| !x.1.nelle_nascoste).map(|(id, a)| app::prefisso(&self.dati, id, a)).collect() });
        if cambiato { self.racconta() }
    }

    fn da_mod(&mut self, id: &str, giro: u32, x: Option<ModMessage>) {
        let Some(i) = self.trova(id) else { return };
        let m = &mut self.moduli[i];
        if m.giro != giro || m.figlio.is_none() { return } // comes from a process that has already been replaced
        m.sentita = Some(Instant::now());
        match x {
            Some(ModMessage::Alive) => return,
            Some(ModMessage::Ready) => { m.stato.fase = Fase::Accesa; m.stato.testo.clear() }
            Some(ModMessage::Error { text: testo }) => { m.stato.fase = Fase::Errore; m.stato.testo = testo.chars().take(300).collect() }
            Some(ModMessage::Save { key: chiave, value: valore }) => { self.config.moduli.entry(id.into()).or_default().valori.insert(chiave, valore); self.salva() }
            None => self.caduta(i, "Si è chiusa da sola più volte."),
        }
        self.racconta();
    }

    fn da_finestra(&mut self, x: Option<DaFinestra>) {
        match x {
            None => { self.finestra = None; if self.riavvia.is_some() { unsafe { PostQuitMessage(0) } } return }
            Some(DaFinestra::Accendi { id, si }) => if let Some(id) = id.strip_prefix("app:") { self.vive.remove(id); self.guarda_app(); } else { // try again after it was stopped
                self.config.moduli.entry(id.clone()).or_default().accesa = si;
                if let Some(i) = self.trova(&id) && self.moduli[i].stato.fase == Fase::Bloccata { self.moduli[i].stato = StatoMod::default(); self.moduli[i].cadute = 0 }
                self.allinea();
            }
            Some(DaFinestra::Imposta { id, chiave, valore }) => {
                self.config.moduli.entry(id.clone()).or_default().valori.insert(chiave, valore);
                if let Some(i) = self.trova(&id) { let m = self.impostazioni(&self.moduli[i].def); if let Some(f) = &mut self.moduli[i].figlio { f.invia(&m) } }
            }
            Some(DaFinestra::Azione { id, nome }) => { if let Some(i) = self.trova(&id) && let Some(f) = &mut self.moduli[i].figlio { f.invia(&HubMessage::Action { name: nome }) } return }
            Some(DaFinestra::Menu { id }) => return self.menu_di(&id),
            Some(DaFinestra::Esci) => { unsafe { PostQuitMessage(0) } return }
            Some(DaFinestra::Riavvia) => { self.riavvia = Some(true); unsafe { PostQuitMessage(0) } return }
            Some(DaFinestra::Ricomincia { impostazioni, moduli }) => { (self.riavvia, self.da_zero) = (Some(true), Some((impostazioni, moduli))); unsafe { PostQuitMessage(0) } return }
            Some(DaFinestra::Installa { id }) => {
                self.nuove();
                for m in &self.moduli {
                    let s = self.config.moduli.entry(m.def.id.clone()).or_default();
                    let si = id.contains(&m.def.id);
                    if si != s.installata { s.installata = si; s.accesa = si; }
                }
                self.config.generali.configurato = true;
                self.allinea();
            }
            Some(DaFinestra::Elimina { id }) => {
                if let Some(i) = self.trova(&id) { self.moduli.remove(i).ferma(Fase::Spenta, ""); }
                self.config.moduli.remove(&id);
            }
            Some(DaFinestra::Generali { generali }) => {
                let lingua = generali.lingua != self.config.generali.lingua;
                if generali.scorciatoia != self.config.generali.scorciatoia { hotkeys::registra(Some(self.hwnd), &generali.scorciatoia); }
                self.config.generali = generali;
                if lingua { self.a_tutte() }
                self.guarda_start();
            }
            Some(DaFinestra::App { id, app }) => { match app { Some(a) => { self.config.app.insert(id, a); } None => { self.config.app.remove(&id); } } self.a_tutte(); self.guarda_app(); self.guarda_start(); }
            Some(DaFinestra::Importa { config }) => {
                // wait for the old ones to close: two bars at once would get in each other's way
                let attese: Vec<_> = self.moduli.iter_mut().filter_map(|m| m.figlio.take()).map(Figlio::chiudi).collect();
                for a in attese { let _ = a.join(); }
                self.config = config;
                self.config.generali.configurato = true;
                self.config.generali.in_start.get_or_insert(false);
                hotkeys::registra(Some(self.hwnd), &self.config.generali.scorciatoia);
                self.moduli = definition::trova(&self.dati).into_iter().map(Mod::nuova).collect();
                self.allinea();
                self.vive.clear();
                self.guarda_app();
                self.guarda_start();
            }
            Some(DaFinestra::Avvio { si }) => { avvio_con_windows(Some(si)); }
        }
        self.salva();
        self.racconta();
    }

    fn racconta(&mut self) {
        let Some(f) = &mut self.finestra else { return };
        let stati: BTreeMap<_, _> = self.moduli.iter().map(|m| (m.def.id.clone(), m.stato.clone())).chain(self.vive.iter().map(|(id, v)| (format!("app:{id}"), v.stato.clone()))).collect();
        f.invia(&VersoFinestra::Stato { config: self.config.clone(), stati, avvio: avvio_con_windows(None) });
    }

    /// Mods added to the folder while RustyHub was running. One that is off may also have been rebuilt with other settings.
    fn nuove(&mut self) { for d in definition::trova(&self.dati) { match self.trova(&d.id) { None => self.moduli.push(Mod::nuova(d)), Some(i) if self.moduli[i].figlio.is_none() => self.moduli[i].def = d, _ => {} } } }
    fn apri_finestra(&mut self) {
        if let Some(f) = &mut self.finestra {
            unsafe { let _ = AllowSetForegroundWindow(f.processo.id()); }
            return f.invia(&VersoFinestra::Davanti);
        }
        self.nuove();
        let Ok(exe) = std::env::current_exe() else { return };
        let mut c = Command::new(exe);
        c.arg("--finestra").arg(std::process::id().to_string());
        let h = self.hwnd.0 as isize;
        if let Ok(f) = Figlio::avvia(c, self.job, move |x: Option<DaFinestra>| posta(h, WM_FINESTRA, x)) {
            unsafe { let _ = AllowSetForegroundWindow(f.processo.id()); }
            self.finestra = Some(f);
            self.racconta();
        }
    }

    fn icona(&self, come: NOTIFY_ICON_MESSAGE) { unsafe {
        let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.hwnd, uID: 1, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP, uCallbackMessage: WM_ICONA, hIcon: self.icona, ..Default::default() };
        for (i, c) in "RustyHub".encode_utf16().enumerate() { n.szTip[i] = c }
        let _ = Shell_NotifyIconW(come, &n);
    } }
}

/// The program's icon, as an image for the menu.
fn figura(p: &std::path::Path) -> Option<HBITMAP> { unsafe {
    let mut i = SHFILEINFOW::default();
    if SHGetFileInfoW(&HSTRING::from(p), Default::default(), Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_SMALLICON) == 0 { return None }
    let l = GetSystemMetrics(SM_CXSMICON);
    let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -l, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let dc = CreateCompatibleDC(None);
    let b = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut std::ptr::null_mut(), None, 0).ok();
    if let Some(b) = b { let prima = SelectObject(dc, b.into()); let _ = DrawIconEx(dc, 0, 0, i.hIcon, l, l, 0, None, DI_NORMAL); SelectObject(dc, prima); }
    let _ = DeleteDC(dc);
    let _ = DestroyIcon(i.hIcon);
    b
} }

/// The bar is on and collects the hidden icons.
fn barra_con_icone(m: &[Mod], c: &Config) -> bool {
    m.iter().any(|m| m.def.id == "barra" && m.figlio.is_some()) && !c.moduli.get("barra").and_then(|b| b.valori.get("widget")?.as_array()).is_some_and(|w| w.iter().any(|w| w["id"] == "nascoste" && w["on"] == false))
}

/// A closed app opens with one click. An open one has three choices: show it, its menu, end it.
/// The apps' items start at 100, four numbers each.
fn menu(h: HWND, en: bool, app: Vec<(String, String, PathBuf, bool)>) { unsafe {
    let Ok(m) = CreatePopupMenu() else { return };
    let _ = AppendMenuW(m, MF_STRING, 1, if en { w!("Open RustyHub") } else { w!("Apri RustyHub") });
    let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
    let mut figure = vec![];
    for (i, (id, nome, p, aperta)) in app.iter().enumerate() {
        let v = 100 + i * 4;
        let nome = HSTRING::from(nome.replace('&', "&&"));
        if *aperta && let Ok(s) = CreatePopupMenu() {
            let _ = AppendMenuW(s, MF_STRING, v, if en { w!("Show") } else { w!("Mostra") });
            let _ = AppendMenuW(s, MF_STRING, v + 1, if en { w!("Settings") } else { w!("Impostazioni") });
            if !sempre(id) { // it would start again by itself
                let _ = AppendMenuW(s, MF_SEPARATOR, 0, None);
                let _ = AppendMenuW(s, MF_STRING, v + 2, if en { w!("End") } else { w!("Termina") });
            }
            let _ = AppendMenuW(m, MF_POPUP, s.0 as usize, &nome); // closes together with m
        } else { let _ = AppendMenuW(m, MF_STRING, v, &nome); }
        if let Some(b) = figura(p) { let _ = SetMenuItemInfoW(m, 2 + i as u32, true, &MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_BITMAP, hbmpItem: b, ..Default::default() }); figure.push(b) }
    }
    if !app.is_empty() { let _ = AppendMenuW(m, MF_SEPARATOR, 0, None); }
    let _ = AppendMenuW(m, MF_STRING, 2, if en { w!("Quit and turn off all mods") } else { w!("Esci e spegni tutte le mod") });
    let _ = SetMenuDefaultItem(m, 1, 0);
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let _ = SetForegroundWindow(h); // otherwise the menu doesn't close when you click outside
    let scelta = TrackPopupMenuEx(m, (TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD).0, p.x, p.y, h, None).0 as usize;
    let _ = DestroyMenu(m);
    for b in figure { let _ = DeleteObject(b.into()); }
    // opening can wait for the Windows permission prompt: on another thread, or the mods look frozen
    let suo = scelta.checked_sub(100).map(|x| x % 4);
    if let Some((id, _, p, _)) = scelta.checked_sub(100).and_then(|i| app.into_iter().nth(i / 4)) {
        match suo {
            Some(1) => con(|a| a.menu_di(&id)),
            Some(2) => con(|a| if let Some(x) = a.config.app.get(&id) { app::termina(&app::prefisso(&a.dati, &id, x)) }),
            _ => {
                let mut x = String::new();
                con(|a| if let Some(y) = a.config.app.get(&id) { x = app::prefisso(&a.dati, &id, y) });
                std::thread::spawn(move || app::mostra(&x, &p));
            }
        }
    }
    else if scelta != 0 { let _ = PostMessageW(Some(h), WM_COMMAND, WPARAM(scelta), LPARAM(0)); }
} }

fn sempre(id: &str) -> bool { let mut si = false; con(|a| si = a.config.app.get(id).is_some_and(|x| x.come_mod.is_some_and(|c| c.sempre))); si }

/// Reads or changes the user's startup entry.
fn avvio_con_windows(metti: Option<bool>) -> bool { unsafe {
    let nome = w!("RustyHub");
    match metti {
        Some(true) => if let Ok(e) = std::env::current_exe() { avvia_questo(&e) },
        Some(false) => { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, AVVIO, nome); }
        None => {}
    }
    RegGetValueW(HKEY_CURRENT_USER, AVVIO, nome, RRF_RT_REG_SZ, None, None, None).is_ok()
} }

fn avvia_questo(p: &std::path::Path) { unsafe {
    let v: Vec<u16> = format!("\"{}\"\0", p.display()).encode_utf16().collect();
    let _ = RegSetKeyValueW(HKEY_CURRENT_USER, AVVIO, w!("RustyHub"), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2);
} }
/// After installing: whoever already had it start with Windows gets the installed one.
pub fn avvio_segue(p: &std::path::Path) { if avvio_con_windows(None) { avvia_questo(p) } }
/// After uninstalling: a copy kept elsewhere keeps its own entry.
pub fn avvio_via(p: &std::path::Path) {
    let (mut b, mut l) = ([0u16; 1024], 2048);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, AVVIO, w!("RustyHub"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut l)) };
    if r.is_ok() && String::from_utf16_lossy(&b).trim_end_matches('\0').trim_matches('"').eq_ignore_ascii_case(&p.display().to_string()) { avvio_con_windows(Some(false)); }
}

fn icona(lato: i32) -> Result<HICON> { unsafe {
    let mut p = crate::icons::svg(include_bytes!("../resources/hub.svg"), lato as u32);
    p.chunks_exact_mut(4).for_each(|c| c.swap(0, 2));
    let colore = CreateBitmap(lato, lato, 1, 32, Some(p.as_ptr() as _));
    let maschera = CreateBitmap(lato, lato, 1, 1, None);
    let i = CreateIconIndirect(&ICONINFO { fIcon: true.into(), hbmMask: maschera, hbmColor: colore, ..Default::default() });
    let _ = DeleteObject(colore.into()); let _ = DeleteObject(maschera.into());
    i
} }

fn con(f: impl FnOnce(&mut Hub)) { HUB.with(|a| if let Ok(mut a) = a.try_borrow_mut() && let Some(a) = a.as_mut() { f(a) }) }

extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    match m {
        WM_ICONA => match l.0 as u32 {
            WM_LBUTTONUP => con(|a| a.apri_finestra()),
            // the menu stays open for long and other messages arrive meanwhile: don't keep the Hub borrowed
            WM_RBUTTONUP => { let mut x = None; con(|a| x = Some((a.config.generali.lingua == "en", a.app()))); if let Some((en, app)) = x { menu(h, en, app) } }
            _ => {}
        },
        WM_COMMAND => match w.0 & 0xffff { 1 => con(|a| a.apri_finestra()), CHIUDI => { let _ = DestroyWindow(h); } _ => {} },
        WM_APRI | WM_HOTKEY => con(|a| a.apri_finestra()),
        WM_MOD => { let (id, g, x) = *Box::from_raw(l.0 as *mut (String, u32, Option<ModMessage>)); con(|a| a.da_mod(&id, g, x)) }
        WM_FINESTRA => { let x = *Box::from_raw(l.0 as *mut Option<DaFinestra>); con(|a| a.da_finestra(x)) }
        // with the window open, wait until it's closed
        WM_RINNOVATO => con(|a| { a.riavvia = Some(false); if a.finestra.is_none() { PostQuitMessage(0) } }),
        WM_TIMER => con(|a| a.sorveglia()),
        WM_DESTROY | WM_ENDSESSION => PostQuitMessage(0),
        _ if m == RegisterWindowMessageW(w!("TaskbarCreated")) => con(|a| a.icona(NIM_ADD)), // Explorer has restarted
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
} }

pub fn avvia(apri: bool) -> Result<()> { unsafe {
    // with RUSTYHUB_DATA it's a test copy, which can run next to the real one
    if std::env::var_os("RUSTYHUB_DATA").is_none() && let Ok(h) = FindWindowW(CLASSE, None) { // already running: open its window
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        return PostMessageW(Some(h), WM_APRI, WPARAM(0), LPARAM(0));
    }
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
    let inst = GetModuleHandleW(None)?;
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: CLASSE, ..Default::default() });
    let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, CLASSE, w!("RustyHub"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
    // If RustyHub crashes, Windows closes the mods and the window too
    let job = CreateJobObjectW(None, None)?;
    let mut lim = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    lim.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK; // the browser opened from the window stays out of it
    SetInformationJobObject(job, JobObjectExtendedLimitInformation, &lim as *const _ as _, size_of_val(&lim) as u32)?;
    let dati = dati();
    let mut config = Config::leggi(&dati);
    if config.prima_di_start() && dati.join("impostazioni.json").is_file() { let _ = config.salva(&dati); }
    let moduli = definition::trova(&dati).into_iter().map(Mod::nuova).collect();
    let mut hub = Hub { hwnd, job, dati, config, moduli, vive: BTreeMap::new(), finestra: None, tic: Instant::now(), pari: false, icona: icona(GetSystemMetrics(SM_CXSMICON))?, riavvia: None, da_zero: None };
    hub.icona(NIM_ADD);
    hotkeys::registra(Some(hwnd), &hub.config.generali.scorciatoia);
    hub.allinea();
    hub.guarda_app();
    hub.guarda_start();
    if apri || !hub.config.generali.configurato { hub.apri_finestra() }
    crate::self_update::pulisci();
    crate::install::rinfresca();
    if hub.config.generali.da_solo {
        let h = hwnd.0 as isize;
        std::thread::spawn(move || if crate::self_update::da_solo() { let _ = PostMessageW(Some(HWND(h as _)), WM_RINNOVATO, WPARAM(0), LPARAM(0)); });
    }
    HUB.with(|a| *a.borrow_mut() = Some(hub));
    SetTimer(Some(hwnd), 1, 1000, None);
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
    if let Some(mut hub) = HUB.with(|a| a.borrow_mut().take()) {
        hub.icona(NIM_DELETE);
        tray::nostre(vec![]);
        let attese: Vec<_> = hub.moduli.iter_mut().filter_map(|m| m.figlio.take()).chain(hub.finestra.take()).map(Figlio::chiudi).collect();
        for a in attese { let _ = a.join(); }
        // mods and window are closed: nobody is using those files any more
        if let Some((impostazioni, moduli)) = hub.da_zero {
            crate::start_menu::rimetti_tutto(&hub.dati, &hub.config);
            if crate::backup::svuota(&hub.dati, &hub.config, impostazioni, moduli) { if impostazioni && std::env::var_os("RUSTYHUB_DATA").is_none() { avvio_con_windows(Some(false)); } }
            else { crate::install::messaggio(crate::language::traduci(&hub.config.generali.lingua, "Un file è in uso: non ho tolto niente. Chiudi le app e riprova."), MB_ICONERROR); }
        }
        if let Some(apri) = hub.riavvia {
            let _ = DestroyWindow(hwnd); // otherwise the new one would think it's already running
            if let Ok(e) = std::env::current_exe() { let _ = Command::new(e).args(apri.then_some("--apri")).spawn(); }
        }
    }
    Ok(())
} }
