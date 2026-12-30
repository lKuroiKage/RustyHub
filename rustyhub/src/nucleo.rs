//! Il nucleo: un'icona vicino all'orologio che accende, spegne e sorveglia le mod. La finestra è un processo a parte.
use crate::{app, come_mod::Viva, config::*, definizione::{self, Definizione}, tasti, vassoio};
use rustyhub_mod::{DaMod, VersoMod};
use serde::{Serialize, de::DeserializeOwned};
use std::{cell::RefCell, collections::BTreeMap, io::{BufRead, Write}, os::windows::{io::AsRawHandle, process::CommandExt}, path::PathBuf, process::*, time::{Duration, Instant}};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{JobObjects::*, LibraryLoader::GetModuleHandleW, Registry::*, Threading::CREATE_NO_WINDOW},
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};
use windows_core::*;

const CLASSE: PCWSTR = w!("RustyHubNucleo");
const WM_ICONA: u32 = WM_APP + 1;
const WM_APRI: u32 = WM_APP + 2;
const WM_MOD: u32 = WM_APP + 3; // lparam: Box<(id, giro, Option<DaMod>)>
const WM_FINESTRA: u32 = WM_APP + 4; // lparam: Box<Option<DaFinestra>>
const WM_RINNOVATO: u32 = WM_APP + 5; // aggiornato da solo
const SILENZIO: Duration = Duration::from_secs(5);
const PARTENZA: Duration = Duration::from_secs(20);
const TENTATIVI: u32 = 3;
const AVVIO: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

thread_local!(static HUB: RefCell<Option<Hub>> = const { RefCell::new(None) });

/// Un processo avviato da noi, con cui si parla a righe JSON.
struct Figlio { processo: Child, input: Option<ChildStdin> }
impl Figlio {
    /// `ricevi` viene chiamata in un altro thread per ogni riga, e con None quando il processo finisce.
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
    /// Chiude l'input, che per una mod vuol dire "esci". Se dopo 3 secondi è ancora lì, la chiude Windows.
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

struct Hub { hwnd: HWND, job: HANDLE, dati: PathBuf, config: Config, moduli: Vec<Mod>, vive: BTreeMap<String, Viva>, finestra: Option<Figlio>, tic: Instant, pari: bool, icona: HICON, riavvia: Option<bool> } // da riavviare, e se riaprire la finestra

fn posta<T>(h: isize, m: u32, x: T) { unsafe { let _ = PostMessageW(Some(HWND(h as _)), m, WPARAM(0), LPARAM(Box::into_raw(Box::new(x)) as isize)); } }

impl Mod {
    fn nuova(def: Definizione) -> Mod { Mod { def, figlio: None, stato: StatoMod::default(), giro: 0, cadute: 0, da: Instant::now(), sentita: None } }
    fn ferma(&mut self, fase: Fase, testo: &str) { self.stato = StatoMod { fase, testo: testo.into(), pid: 0 }; if let Some(f) = self.figlio.take() { f.chiudi(); } }
}

impl Hub {
    fn impostazioni(&self, def: &Definizione) -> VersoMod {
        let mut valori = def.valori(&self.config.moduli.get(&def.id).cloned().unwrap_or_default().valori);
        valori.insert("_app".into(), self.config.app.iter().map(|(id, a)| app::prefisso(&self.dati, id, a)).collect::<Vec<_>>().into());
        VersoMod::Impostazioni { lingua: self.config.generali.lingua.clone(), valori }
    }
    fn a_tutte(&mut self) { for i in 0..self.moduli.len() { let m = self.impostazioni(&self.moduli[i].def); if let Some(f) = &mut self.moduli[i].figlio { f.invia(&m) } } }
    /// Lo mostra la barra, che conosce le icone delle app. Se l'app non ne ha una, si apre la sua finestra.
    fn menu_di(&mut self, id: &str) {
        let Some(a) = self.config.app.get(id) else { return };
        let nome = format!("menu:{}", app::prefisso(&self.dati, id, a));
        if !barra_con_icone(&self.moduli, &self.config) { app::apri(&app::programma(&self.dati, id, a)); return }
        unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
        if let Some(i) = self.trova("barra") && let Some(f) = &mut self.moduli[i].figlio { f.invia(&VersoMod::Azione { nome }) }
    }
    /// Per il menu: codice, nome, programma, se è aperta.
    fn app(&self) -> Vec<(String, String, PathBuf, bool)> {
        let aperti = app::processi();
        let mut v: Vec<_> = self.config.app.iter().map(|(id, a)| { let p = app::prefisso(&self.dati, id, a); (id.clone(), a.nome.clone(), app::programma(&self.dati, id, a), aperti.iter().any(|x| rustyhub_mod::fa_parte(&p, &x.1))) }).filter(|x| x.2.is_file()).collect();
        v.sort_by_key(|x| x.1.to_lowercase());
        v
    }
    fn trova(&self, id: &str) -> Option<usize> { self.moduli.iter().position(|m| m.def.id == id) }
    fn salva(&self) { let _ = self.config.salva(&self.dati); }

    /// Porta ogni mod allo stato voluto: accesa se installata e accesa, altrimenti chiusa.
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
        match Figlio::avvia::<DaMod>(c, job, move |x| posta(hwnd, WM_MOD, (id.clone(), giro, x))) {
            Ok(mut f) => {
                f.invia(&msg);
                m.stato = StatoMod { fase: Fase::Avvio, testo: String::new(), pid: f.processo.id() };
                m.figlio = Some(f); m.da = Instant::now(); m.sentita = None;
            }
            Err(_) => m.stato = StatoMod { fase: Fase::Bloccata, testo: "Il programma della mod non parte.".into(), pid: 0 },
        }
    }
    /// La mod si è chiusa da sola o non risponde: riparte, ma non più di tre volte di fila.
    fn caduta(&mut self, i: usize, testo: &str) {
        let id = self.moduli[i].def.id.clone();
        let riavvia = self.config.moduli.get(&id).and_then(|s| s.valori.get("riavvia")).and_then(|v| v.as_bool()).unwrap_or(true);
        let m = &mut self.moduli[i];
        m.cadute += 1;
        if let Some(mut f) = m.figlio.take() { let _ = f.processo.kill(); let _ = f.processo.wait(); }
        if riavvia && m.cadute < TENTATIVI { self.avvia(i) } else { m.stato = StatoMod { fase: Fase::Bloccata, testo: testo.into(), pid: 0 }; }
    }

    /// Le app da tenere sempre aperte: vero se qualcosa è cambiato.
    fn guarda_app(&mut self) -> bool {
        let come: Vec<_> = self.config.app.iter().filter_map(|(id, a)| a.come_mod.filter(|c| c.sempre).map(|_| (id.clone(), app::prefisso(&self.dati, id, a), app::programma(&self.dati, id, a)))).collect();
        self.vive.retain(|id, _| come.iter().any(|c| c.0 == *id));
        // mentre il PC si spegne le app si chiudono da sole: non si riaprono
        if come.is_empty() || unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0 { return false }
        let (aperti, mut cambiato) = (app::processi(), false);
        for (id, x, p) in come {
            let v = self.vive.entry(id).or_default();
            let prima = v.stato.clone();
            if v.passo(aperti.iter().any(|y| rustyhub_mod::fa_parte(&x, &y.1)), p.is_file(), Instant::now()) { std::thread::spawn(move || app::apri(&p)); } // può far aspettare la domanda sui permessi
            cambiato |= v.stato != prima;
        }
        cambiato
    }
    /// Ogni secondo.
    fn sorveglia(&mut self) {
        let ora = Instant::now();
        // il PC era in sospensione: il silenzio non è colpa delle mod
        let sospeso = ora - self.tic > Duration::from_secs(4);
        self.tic = ora;
        let mut cambiato = false;
        for i in 0..self.moduli.len() {
            let m = &mut self.moduli[i];
            let Some(f) = &mut m.figlio else { continue };
            if sospeso { m.da = ora; if m.sentita.is_some() { m.sentita = Some(ora) } }
            let muta = match m.sentita { Some(t) => ora - t > SILENZIO, None => ora - m.da > PARTENZA };
            if muta { self.caduta(i, "Non risponde da 5 secondi."); cambiato = true; continue }
            f.invia(&VersoMod::Ping);
            if m.cadute > 0 && ora - m.da > Duration::from_secs(60) { m.cadute = 0 }
        }
        self.pari = !self.pari;
        if self.pari { cambiato |= self.guarda_app() }
        vassoio::nostre(if barra_con_icone(&self.moduli, &self.config) { vec![] } else { self.config.app.iter().map(|(id, a)| app::prefisso(&self.dati, id, a)).collect() });
        if cambiato { self.racconta() }
    }

    fn da_mod(&mut self, id: &str, giro: u32, x: Option<DaMod>) {
        let Some(i) = self.trova(id) else { return };
        let m = &mut self.moduli[i];
        if m.giro != giro || m.figlio.is_none() { return } // arriva da un processo già sostituito
        m.sentita = Some(Instant::now());
        match x {
            Some(DaMod::Vivo) => return,
            Some(DaMod::Pronta) => { m.stato.fase = Fase::Accesa; m.stato.testo.clear() }
            Some(DaMod::Errore { testo }) => { m.stato.fase = Fase::Errore; m.stato.testo = testo.chars().take(300).collect() }
            Some(DaMod::Salva { chiave, valore }) => { self.config.moduli.entry(id.into()).or_default().valori.insert(chiave, valore); self.salva() }
            None => self.caduta(i, "Si è chiusa da sola più volte."),
        }
        self.racconta();
    }

    fn da_finestra(&mut self, x: Option<DaFinestra>) {
        match x {
            None => { self.finestra = None; if self.riavvia.is_some() { unsafe { PostQuitMessage(0) } } return }
            Some(DaFinestra::Accendi { id, si }) => if let Some(id) = id.strip_prefix("app:") { self.vive.remove(id); self.guarda_app(); } else { // riprova dopo un blocco
                self.config.moduli.entry(id.clone()).or_default().accesa = si;
                if let Some(i) = self.trova(&id) && self.moduli[i].stato.fase == Fase::Bloccata { self.moduli[i].stato = StatoMod::default(); self.moduli[i].cadute = 0 }
                self.allinea();
            }
            Some(DaFinestra::Imposta { id, chiave, valore }) => {
                self.config.moduli.entry(id.clone()).or_default().valori.insert(chiave, valore);
                if let Some(i) = self.trova(&id) { let m = self.impostazioni(&self.moduli[i].def); if let Some(f) = &mut self.moduli[i].figlio { f.invia(&m) } }
            }
            Some(DaFinestra::Azione { id, nome }) => { if let Some(i) = self.trova(&id) && let Some(f) = &mut self.moduli[i].figlio { f.invia(&VersoMod::Azione { nome }) } return }
            Some(DaFinestra::Menu { id }) => return self.menu_di(&id),
            Some(DaFinestra::Esci) => { unsafe { PostQuitMessage(0) } return }
            Some(DaFinestra::Riavvia) => { self.riavvia = Some(true); unsafe { PostQuitMessage(0) } return }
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
            Some(DaFinestra::Generali { generali }) => {
                let lingua = generali.lingua != self.config.generali.lingua;
                if generali.scorciatoia != self.config.generali.scorciatoia { tasti::registra(Some(self.hwnd), &generali.scorciatoia); }
                self.config.generali = generali;
                if lingua { self.a_tutte() }
            }
            Some(DaFinestra::App { id, app }) => { match app { Some(a) => { self.config.app.insert(id, a); } None => { self.config.app.remove(&id); } } self.a_tutte(); self.guarda_app(); }
            Some(DaFinestra::Importa { config }) => {
                // si aspetta che le vecchie siano chiuse: due barre insieme si darebbero fastidio
                let attese: Vec<_> = self.moduli.iter_mut().filter_map(|m| m.figlio.take()).map(Figlio::chiudi).collect();
                for a in attese { let _ = a.join(); }
                self.config = config;
                self.config.generali.configurato = true;
                tasti::registra(Some(self.hwnd), &self.config.generali.scorciatoia);
                self.moduli = definizione::trova(&self.dati).into_iter().map(Mod::nuova).collect();
                self.allinea();
                self.vive.clear();
                self.guarda_app();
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

    /// Mod aggiunte nella cartella mentre RustyHub era acceso.
    fn nuove(&mut self) { for d in definizione::trova(&self.dati) { if self.trova(&d.id).is_none() { self.moduli.push(Mod::nuova(d)) } } }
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

/// L'icona del programma, come immagine per il menu.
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

/// La barra è accesa e raccoglie le icone nascoste.
fn barra_con_icone(m: &[Mod], c: &Config) -> bool {
    m.iter().any(|m| m.def.id == "barra" && m.figlio.is_some()) && !c.moduli.get("barra").and_then(|b| b.valori.get("widget")?.as_array()).is_some_and(|w| w.iter().any(|w| w["id"] == "nascoste" && w["on"] == false))
}

/// Un'app chiusa si apre con un clic. Una aperta ha tre scelte: mostrala, il suo menu, termina.
/// Le voci delle app partono da 100, quattro numeri ciascuna.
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
            if !sempre(id) { // ripartirebbe da sola
                let _ = AppendMenuW(s, MF_SEPARATOR, 0, None);
                let _ = AppendMenuW(s, MF_STRING, v + 2, if en { w!("End") } else { w!("Termina") });
            }
            let _ = AppendMenuW(m, MF_POPUP, s.0 as usize, &nome); // si chiude insieme a m
        } else { let _ = AppendMenuW(m, MF_STRING, v, &nome); }
        if let Some(b) = figura(p) { let _ = SetMenuItemInfoW(m, 2 + i as u32, true, &MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_BITMAP, hbmpItem: b, ..Default::default() }); figure.push(b) }
    }
    if !app.is_empty() { let _ = AppendMenuW(m, MF_SEPARATOR, 0, None); }
    let _ = AppendMenuW(m, MF_STRING, 2, if en { w!("Quit and turn off all mods") } else { w!("Esci e spegni tutte le mod") });
    let _ = SetMenuDefaultItem(m, 1, 0);
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let _ = SetForegroundWindow(h); // altrimenti il menu non si chiude cliccando fuori
    let scelta = TrackPopupMenuEx(m, (TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD).0, p.x, p.y, h, None).0 as usize;
    let _ = DestroyMenu(m);
    for b in figure { let _ = DeleteObject(b.into()); }
    // aprire può far aspettare la domanda di Windows sui permessi: in un altro thread, altrimenti le mod sembrano bloccate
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

/// Legge o cambia la voce di avvio dell'utente.
fn avvio_con_windows(metti: Option<bool>) -> bool { unsafe {
    let nome = w!("RustyHub");
    match metti {
        Some(true) => if let Ok(e) = std::env::current_exe() {
            let v: Vec<u16> = format!("\"{}\"\0", e.display()).encode_utf16().collect();
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, AVVIO, nome, REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2);
        },
        Some(false) => { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, AVVIO, nome); }
        None => {}
    }
    RegGetValueW(HKEY_CURRENT_USER, AVVIO, nome, RRF_RT_REG_SZ, None, None, None).is_ok()
} }

fn icona(lato: i32) -> Result<HICON> { unsafe {
    let mut p = crate::rilievo::svg(include_bytes!("../risorse/hub.svg"), lato as u32);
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
            // il menu resta aperto a lungo e nel frattempo arrivano altri messaggi: non si tiene occupato l'Hub
            WM_RBUTTONUP => { let mut x = None; con(|a| x = Some((a.config.generali.lingua == "en", a.app()))); if let Some((en, app)) = x { menu(h, en, app) } }
            _ => {}
        },
        WM_COMMAND => match w.0 & 0xffff { 1 => con(|a| a.apri_finestra()), 2 => { let _ = DestroyWindow(h); } _ => {} },
        WM_APRI | WM_HOTKEY => con(|a| a.apri_finestra()),
        WM_MOD => { let (id, g, x) = *Box::from_raw(l.0 as *mut (String, u32, Option<DaMod>)); con(|a| a.da_mod(&id, g, x)) }
        WM_FINESTRA => { let x = *Box::from_raw(l.0 as *mut Option<DaFinestra>); con(|a| a.da_finestra(x)) }
        // con la finestra aperta si aspetta che venga chiusa
        WM_RINNOVATO => con(|a| { a.riavvia = Some(false); if a.finestra.is_none() { PostQuitMessage(0) } }),
        WM_TIMER => con(|a| a.sorveglia()),
        WM_DESTROY | WM_ENDSESSION => PostQuitMessage(0),
        _ if m == RegisterWindowMessageW(w!("TaskbarCreated")) => con(|a| a.icona(NIM_ADD)), // Explorer è ripartito
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
} }

pub fn avvia(apri: bool) -> Result<()> { unsafe {
    // con RUSTYHUB_DATI è una prova, che può stare accanto a quello vero
    if std::env::var_os("RUSTYHUB_DATI").is_none() && let Ok(h) = FindWindowW(CLASSE, None) { // già acceso: si apre la sua finestra
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        return PostMessageW(Some(h), WM_APRI, WPARAM(0), LPARAM(0));
    }
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
    let inst = GetModuleHandleW(None)?;
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: CLASSE, ..Default::default() });
    let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, CLASSE, w!("RustyHub"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
    // Se RustyHub si chiude male, Windows chiude anche mod e finestra
    let job = CreateJobObjectW(None, None)?;
    let mut lim = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    lim.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK; // il browser aperto dalla finestra resta fuori
    SetInformationJobObject(job, JobObjectExtendedLimitInformation, &lim as *const _ as _, size_of_val(&lim) as u32)?;
    let dati = dati();
    let config = Config::leggi(&dati);
    let moduli = definizione::trova(&dati).into_iter().map(Mod::nuova).collect();
    let mut hub = Hub { hwnd, job, dati, config, moduli, vive: BTreeMap::new(), finestra: None, tic: Instant::now(), pari: false, icona: icona(GetSystemMetrics(SM_CXSMICON))?, riavvia: None };
    hub.icona(NIM_ADD);
    tasti::registra(Some(hwnd), &hub.config.generali.scorciatoia);
    hub.allinea();
    hub.guarda_app();
    if apri || !hub.config.generali.configurato { hub.apri_finestra() }
    crate::rinnova::pulisci();
    if hub.config.generali.da_solo {
        let h = hwnd.0 as isize;
        std::thread::spawn(move || if crate::rinnova::da_solo() { let _ = PostMessageW(Some(HWND(h as _)), WM_RINNOVATO, WPARAM(0), LPARAM(0)); });
    }
    HUB.with(|a| *a.borrow_mut() = Some(hub));
    SetTimer(Some(hwnd), 1, 1000, None);
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
    if let Some(mut hub) = HUB.with(|a| a.borrow_mut().take()) {
        hub.icona(NIM_DELETE);
        vassoio::nostre(vec![]);
        let attese: Vec<_> = hub.moduli.iter_mut().filter_map(|m| m.figlio.take()).chain(hub.finestra.take()).map(Figlio::chiudi).collect();
        for a in attese { let _ = a.join(); }
        if let Some(apri) = hub.riavvia {
            let _ = DestroyWindow(hwnd); // altrimenti quello nuovo crederebbe di essere già acceso
            if let Ok(e) = std::env::current_exe() { let _ = Command::new(e).args(apri.then_some("--apri")).spawn(); }
        }
    }
    Ok(())
} }
