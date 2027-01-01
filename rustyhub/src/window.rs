//! The window. It's a separate process: when closed it uses nothing.
use crate::{agent, app::{self, Aggiunta, Proposta}, app_data::{self, Trovate}, backup, sky::{self, Cielo}, config::*, usage::{self, Misure}, definition::{self, Campo, Definizione, Tipo}, language::{LINGUE, traduci}, news, pixels, icons, self_update, catalog::{self, Catalogo}, hotkeys, theme};
use eframe::egui::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{Foundation::HWND, Graphics::Dwm::*, System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess}, UI::WindowsAndMessaging::{HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetWindowPos, ShowWindow}};
use rustyhub_mod::Values as Valori;
use serde_json::Value;
use std::{collections::{BTreeMap, BTreeSet, HashMap, VecDeque}, io::{BufRead, Write}, path::PathBuf, sync::{Arc, mpsc}, time::{Duration, Instant}};

const ERRORE: Color32 = Color32::from_rgb(0xff, 0x8a, 0x78);
const VERDE: Color32 = Color32::from_rgb(0x7f, 0xd6, 0x8c);
/// Height of the tiles, and how far from them the background is bright again.
const ALTO: f32 = 246.;
/// The least room a column needs: this way "Internet Download Manager" fits.
const STRETTO: f32 = 214.;
const SFUMA: f32 = 110.;
const RUSTYARD: &str = "https://rustyard.store/";
const ESEMPIO: &str = include_str!("../resources/example.toml");
const HUB: &[u8] = include_bytes!("../resources/hub.svg");
const PONTE: &[u8] = include_bytes!("../resources/bridge.svg");
const VUOTA: &[u8] = include_bytes!("../resources/empty.svg");
const SFONDO: &[u8] = include_bytes!("../resources/background.png");
// Symbols: 2D and white
/// The pages of Settings: the page, its symbol, its name.
#[derive(Clone, Copy, PartialEq)]
enum Sezione { Generali, Tema, Mod, Backup, Aggiornamenti, Info }
const SEZIONI: [(Sezione, &str, &str); 6] = [(Sezione::Generali, "ingranaggio", "Generali"), (Sezione::Tema, "tavolozza", "Tema"), (Sezione::Mod, "quadri", "Mod e app"), (Sezione::Backup, "scatola", "Backup"), (Sezione::Aggiornamenti, "giro", "Aggiornamenti"), (Sezione::Info, "info", "Info")];
const ROTAIA: f32 = 56.; // the closed sidebar
const SIMBOLI: [(&str, &str); 17] = [
    ("tavolozza", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M10 2.500a7.500 7.500 0 1 0 0 15c1.300 0 1.900-.9 1.600-1.900-.4-1.300.4-2.300 1.700-2.300h1.700a2.500 2.500 0 0 0 2.500-2.600C17.300 6 14.100 2.500 10 2.500z"/><path d="M6.300 10.300v.01M7.700 6.700v.01M11.700 6.100v.01M14.300 8.900v.01" stroke-width="2.300"/></svg>"##),
    ("scatola", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M2.800 3.500h14.400v3.700H2.800zM4 7.200v9.300h12V7.200M8 10.500h4"/></svg>"##),
    ("giro", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M16.800 9A7 7 0 0 0 4.300 5.900L2.800 7.500M2.800 3.700v3.800h3.800M3.200 11a7 7 0 0 0 12.500 3.100l1.500-1.600M17.200 16.300v-3.800h-3.800"/></svg>"##),
    ("info", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><circle cx="10" cy="10" r="7.500"/><path d="M10 9.300v4.400M10 6.300v.01"/></svg>"##),
    ("chiudi", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="2.500" y="3.500" width="15" height="13" rx="2.200"/><path d="M7.600 7.600l4.800 4.800M12.400 7.600l-4.800 4.800"/></svg>"##),
    ("spegni", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="#fff" stroke-width="1.900" stroke-linecap="round"><path d="M10 2.500v7M6 5a6.700 6.700 0 1 0 8 0"/></svg>"##),
    ("freccia", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M10 16.500V4M4.800 9.200L10 4l5.200 5.200"/></svg>"##),
    ("cestino", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M3.500 5.500h13M7.500 5.300V3.500h5v1.800M5 5.500l.8 11.300h8.400L15 5.500M8.400 8.700l.2 5M11.600 8.700l-.2 5"/></svg>"##),
    ("campana", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M3.500 14.500h13c-1.300-1.300-1.800-2.600-1.800-5.500 0-3-1.900-5.200-4.700-5.200S5.300 6 5.300 9c0 2.900-.5 4.200-1.800 5.500zM8.300 17.200h3.400"/></svg>"##),
    ("apri", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M11.500 3H17v5.500M17 3l-8 8M8 4.500H4.500A1.500 1.500 0 0 0 3 6v9.500A1.500 1.500 0 0 0 4.500 17H14a1.500 1.500 0 0 0 1.500-1.500V12"/></svg>"##),
    ("copia", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="#fff" stroke-width="1.8" stroke-linejoin="round"><rect x="7" y="7" width="10" height="10" rx="1.800"/><path d="M13 7V4.800A1.800 1.800 0 0 0 11.200 3H4.800A1.800 1.800 0 0 0 3 4.800v6.400A1.800 1.800 0 0 0 4.800 13H7"/></svg>"##),
    ("github", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="#fff"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27s1.36.09 2 .27c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.01 8.01 0 0 0 16 8c0-4.42-3.58-8-8-8z"/></svg>"##),
    ("quadri", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="#fff"><path d="M3 2h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1zm9 0h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1zM3 11h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1v-5a1 1 0 0 1 1-1zm9 0h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-5a1 1 0 0 1-1-1v-5a1 1 0 0 1 1-1z"/></svg>"##),
    ("elenco", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="#fff"><path d="M3 3h14a1 1 0 0 1 0 2.2H3A1 1 0 0 1 3 3zm0 5.900h14a1 1 0 0 1 0 2.200H3a1 1 0 0 1 0-2.200zm0 5.900h14a1 1 0 0 1 0 2.200H3a1 1 0 0 1 0-2.200z"/></svg>"##),
    ("piu", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="#fff"><path d="M8.800 3a1.200 1.200 0 0 1 2.400 0v5.800H17a1.200 1.200 0 0 1 0 2.400h-5.800V17a1.200 1.200 0 0 1-2.400 0v-5.800H3a1.200 1.200 0 0 1 0-2.400h5.800z"/></svg>"##),
    ("globo", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="#fff" stroke-width="1.7"><circle cx="10" cy="10" r="8"/><ellipse cx="10" cy="10" rx="3.6" ry="8"/><path d="M2.600 7.200h14.800M2.600 12.800h14.800"/></svg>"##),
    ("ingranaggio", r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-10 -10 20 20" fill="#fff"><path fill-rule="evenodd" d="M6.240 -2.150L9.190 -1.950L9.190 1.950L6.240 2.150L4.980 4.330L6.290 6.990L2.900 8.940L1.260 6.480L-1.260 6.480L-2.900 8.940L-6.290 6.990L-4.980 4.330L-6.240 2.150L-9.190 1.950L-9.190 -1.950L-6.240 -2.150L-4.980 -4.330L-6.290 -6.990L-2.900 -8.940L-1.260 -6.480L1.260 -6.480L2.900 -8.940L6.290 -6.990L4.980 -4.330zM3.200 0A3.200 3.200 0 1 0-3.200 0 3.200 3.200 0 1 0 3.200 0z"/></svg>"##),
];

#[path = "store.rs"]
mod store;
#[path = "workshop.rs"]
mod workshop;
#[path = "setup.rs"]
mod setup;
#[path = "import.rs"]
mod import;
pub use setup::apri as installatore;

#[derive(Clone, PartialEq)]
enum Pagina { Negozio, Scheda(String), Casa, Voce(String), Aggiungi, Impostazioni, Installa, Officina }
/// What arrives from other threads.
enum Arrivo { Start(Vec<String>), Eliminata(String, bool, Result<(), String>), IconaMod(Result<crate::projects::Icona, String>), Trascinata(Result<Box<app::Trascinata>, String>), Provata(Result<String, String>), Salvate(Catalogo), Negozio(Result<Catalogo, String>), Vetrina(String, Stile, usize, Vec<u8>), Salvato(Result<PathBuf, String>), Nucleo(VersoFinestra), Icona(String, Stile, Option<(usize, [Vec<u8>; 3])>), Sito(String, Option<image::RgbaImage>), Versione(String, String, Option<(String, String)>, String), Riletta(String, String), Sfondo(Option<ColorImage>), File(Scelto, PathBuf),
    Trovata(Result<Proposta, String>, Option<String>), Hub(Result<Option<Proposta>, String>, bool), Rinnovato(Result<(), String>), Avanza(u64), NonChiusa, Fase(&'static str, u64), Aggiunta(Result<Aggiunta, String>), Esportato(Result<(), String>, bool), Importato(Result<Config, String>), Impostazioni(Vec<Trovate>, bool), Ripristinate(Result<String, String>), Tolta(String, bool), Disinstallata(String, Option<ComeMod>, Result<bool, String>), Scoperta(u64, import::Scoperta), Strumenti(Option<Result<(), String>>, (bool, bool)), Tema(Result<theme::Letto, String>) }
#[derive(Clone)]
enum Scelto { Editor, IconaMod, Sfondo, Campo(String, String), Voce(String, String), Programma, Esporta(bool), Importa, EsportaTema }

/// What an app's buttons do.
#[derive(Clone, Copy, PartialEq)]
enum Gesto { Apri, Chiudi, Termina, Impostazioni, Aggiorna, Installa }

#[derive(Clone, Copy)]
struct Colori { scuro: Color32, principale: Color32, chiaro: Color32, grigio: Color32, fondo: Color32, t: Color32, tessera: Color32, tenue: Color32, linea: Color32 }
impl Colori {
    fn da(p: &[String; 5]) -> Colori {
        let base = PALETTE[0].1;
        let [scuro, principale, chiaro, grigio, fondo] = std::array::from_fn(|i| Color32::from_hex(&p[i]).unwrap_or_else(|_| Color32::from_hex(base[i]).unwrap()));
        let t = if fondo.r() as f32 * 0.299 + fondo.g() as f32 * 0.587 + fondo.b() as f32 * 0.114 > 140. { Color32::from_rgb(20, 20, 20) } else { Color32::from_rgb(0xf4, 0xf1, 0xec) };
        let mix = |a: Color32, b: Color32, k: f32| { let m = |x: u8, y: u8| (x as f32 * k + y as f32 * (1. - k)).round() as u8; Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b())) };
        Colori { scuro, principale, chiaro, grigio, fondo, t, tessera: mix(fondo, t, 0.95), tenue: mix(grigio, t, 0.58), linea: mix(fondo, grigio, 0.8) }
    }
}

fn mono(corpo: f32) -> FontId { FontId::new(corpo, FontFamily::Monospace) }
fn grasso(corpo: f32) -> FontId { FontId::new(corpo, FontFamily::Name("grasso".into())) }
fn punti(corpo: f32) -> FontId { FontId::new(corpo, FontFamily::Name("punti".into())) }

/// RustyHub among the notices: no app can have this name.
const SE_STESSO: &str = "rustyhub:";
struct Finestra {
    hub: Option<Proposta>, cerco_hub: bool, sezione: Sezione, // new version of RustyHub; it's being looked for; the open page of Settings
    link: String, proposta: Option<(Proposta, bool)>, lavoro: Option<(&'static str, u64, u64)>, esito: Option<(bool, String)>, conferma: Option<PathBuf>,
    stile: Stile, viste: BTreeMap<String, AppScelta>, mancano: BTreeSet<String>, // apps already prepared, and those to download again
    strumenti: Option<(bool, bool)>, creo: bool, premi: Option<&'static str>, // Rust and Microsoft's tools; whether to install them; waiting for a shortcut, with what was wrong
    tema: Option<(theme::Letto, TextureHandle)>, // to confirm
    progetti: Vec<crate::projects::Progetto>, nuova: Option<workshop::Nuova>, elimino: Option<String>, chiedo_editor: Option<PathBuf>, trascinata: Option<app::Trascinata>, confermata: bool, riaccendi: Option<String>, // the mods being written; creating one; the code waiting for an editor; the dropped file, whether they said yes, and the mod turned off to replace it
    palette_aperta: bool, sfondo_aperto: bool, // parts of Settings that open
    leggo_novita: bool,
    chiedo_start: Option<(Option<String>, bool)>, start_basta: bool, start_lavora: bool, start_fatto: Option<Vec<String>>, // showing in Start: which app (none: all) and the new choice, "don't show again"; the last list of icons taken out
    chiedo_nascoste: Option<String>, // the app to show in the hidden tray, not confirmed yet
    esempi: Option<[Option<TextureHandle>; 2]>, // the icons of the two themes, glossy and pixel
    cerco: Option<import::Cerco>, // programs already on the PC
    importo: Option<import::Importo>, // just read from a file, to choose from
    esporto: Option<import::Esporto>, da_esportare: Vec<Trovate>, con_programmi: bool, // the apps' settings: to choose from, and chosen
    fresco: import::Fresco, togli: [bool; 2], // starting over: also the settings, also the mods
    resti: Option<(String, bool)>, // app just uninstalled; whether the leftover finder is being downloaded
    niente_rimasti: Option<bool>, // Some(false) while looking for it on GitHub, Some(true) if it can't be found any more
    vetrina: store::Vetrina, chiedo_icona: mpsc::Sender<(catalog::Voce, Stile)>,
    config: Config, stati: BTreeMap<String, StatoMod>, avvio: bool, chiedo_avvio: bool, chiedo_agente: bool, chiedo_strumenti: bool, collegata: bool, // chiedo_avvio: whether to start with Windows, never asked yet
    moduli: Vec<Definizione>, dati: PathBuf,
    pagina: Pagina, app: bool, filtro: String, scelte: Option<BTreeSet<String>>, bozze: HashMap<(String, String), String>,
    misure: Misure, storia: HashMap<String, VecDeque<f32>>, ultima: Instant,
    icone: HashMap<String, [TextureHandle; 3]>, simboli: HashMap<&'static str, TextureHandle>, siti: HashMap<String, Option<TextureHandle>>, nuove: HashMap<String, (String, String)>, chieste: HashMap<String, [String; 4]>, // on, faded and rusty
    foto: Option<ColorImage>, sfondo: Option<TextureHandle>, sfondo_per: Option<([String; 5], bool, Option<[u32; 3]>)>, ridotta: Option<ColorImage>, calma: pixels::Calma,
    /// Where the tiles are: those of the last drawing and the current ones.
    occupate: Vec<Rect>, occupo: Vec<Rect>, cielo: Cielo, tempo: f32,
    tx: mpsc::Sender<Arrivo>, rx: mpsc::Receiver<Arrivo>, sporco: bool, chiudo: bool, forza: Option<(String, Instant)>, titolo: Option<Color32>, hwnd: isize, col: Colori,
}

/// Brings the window into view. If Windows doesn't give it the focus, at least it stays above the others.
fn davanti(hwnd: isize) { unsafe {
    let h = HWND(hwnd as _);
    if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); }
    for z in [HWND_TOPMOST, HWND_NOTOPMOST] { let _ = SetWindowPos(h, Some(z), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
    let _ = SetForegroundWindow(h);
} }
/// Stops that process only if it's still RustyHub: Windows gives the numbers of closed programs to others.
/// After an update, the one still running is called `.vecchio`.
fn ferma_nucleo(p: u32, mio: &str) -> bool { unsafe {
    // while it's open, its number can't go to another
    let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, p) else { return false };
    let h = windows_core::Owned::new(h);
    app::percorso(p).is_some_and(|x| x.strip_suffix(".vecchio").unwrap_or(&x) == mio.strip_suffix(".vecchio").unwrap_or(mio)) && TerminateProcess(*h, 1).is_ok()
} }
/// Asks the core to quit. If it's frozen it stops it: Windows then closes mods and window.
fn esci() {
    std::thread::spawn(|| invia(DaFinestra::Esci));
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(8));
        if let (Some(p), Some(mio)) = (std::env::args().nth(2).and_then(|p| p.parse().ok()), app::percorso(std::process::id())) { ferma_nucleo(p, &mio); }
        std::process::exit(1);
    });
}
fn invia(m: DaFinestra) { let mut o = std::io::stdout().lock(); let _ = writeln!(o, "{}", serde_json::to_string(&m).unwrap()); let _ = o.flush(); }

pub fn apri() {
    let i = icons::svg(HUB, 64);
    let opz = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_title("RustyHub").with_inner_size([1120., 780.]).with_min_inner_size([420., 480.]).with_icon(IconData { rgba: i, width: 64, height: 64 }),
        centered: true, ..Default::default()
    };
    let r = eframe::run_native("RustyHub", opz, Box::new(|cc| Ok(Box::new(Finestra::nuova(cc)))));
    // happens on freshly installed PCs, while Windows uses its basic driver
    if r.is_err() {
        let l = Config::leggi(&dati()).generali.lingua;
        let t = windows_core::HSTRING::from(traduci(&l, "La finestra non si apre: installa il driver della scheda video e riprova."));
        unsafe { windows::Win32::UI::WindowsAndMessaging::MessageBoxW(None, &t, windows_core::w!("RustyHub"), windows::Win32::UI::WindowsAndMessaging::MB_ICONERROR); }
    }
}

fn caratteri() -> FontDefinitions {
    let mut f = FontDefinitions::empty();
    let peso = |d: &'static [u8], w: f32, giu: f32| Arc::new(FontData::from_static(d).tweak(FontTweak { coords: epaint::text::VariationCoords::new([(b"wght", w)]), y_offset_factor: giu, ..Default::default() }));
    let (cascadia, doto) = (include_bytes!("../resources/CascadiaMono.ttf"), include_bytes!("../resources/Doto.ttf"));
    f.font_data.insert("mono".into(), peso(cascadia, 400., 0.));
    f.font_data.insert("grasso".into(), peso(cascadia, 650., 0.));
    f.font_data.insert("punti".into(), peso(doto, 900., 0.));
    f.families.insert(FontFamily::Monospace, vec!["mono".into()]);
    f.families.insert(FontFamily::Proportional, vec!["mono".into()]);
    f.families.insert(FontFamily::Name("grasso".into()), vec!["grasso".into()]);
    f.families.insert(FontFamily::Name("punti".into()), vec!["punti".into(), "grasso".into()]);
    f
}
fn stile_base(ctx: &Context, c: Colori) {
    ctx.all_styles_mut(|s| {
        s.override_font_id = Some(mono(14.));
        s.interaction.selectable_labels = false;
        s.spacing.button_padding = vec2(13., 8.);
        s.spacing.item_spacing = vec2(12., 6.);
        s.spacing.interact_size = vec2(38., 36.);
        s.spacing.scroll = style::ScrollStyle { bar_width: 8., floating: false, ..style::ScrollStyle::solid() };
        let v = &mut s.visuals;
        v.override_text_color = Some(c.t);
        v.panel_fill = c.fondo; v.window_fill = c.tessera; v.extreme_bg_color = c.fondo; v.text_edit_bg_color = Some(c.fondo);
        v.window_stroke = Stroke::new(1., c.linea);
        v.selection.bg_fill = c.scuro; v.selection.stroke = Stroke::new(1., c.principale);
        v.hyperlink_color = c.chiaro;
        for (w, b) in [(&mut v.widgets.noninteractive, c.linea), (&mut v.widgets.inactive, c.linea), (&mut v.widgets.hovered, c.tenue), (&mut v.widgets.active, c.chiaro), (&mut v.widgets.open, c.tenue)] {
            w.bg_fill = c.linea; w.weak_bg_fill = c.tessera; w.bg_stroke = Stroke::new(1., b); w.fg_stroke = Stroke::new(1., c.t); w.corner_radius = 8.into(); w.expansion = 0.;
        }
    });
}

impl Finestra {
    fn nuova(cc: &eframe::CreationContext) -> Finestra {
        let ctx = cc.egui_ctx.clone();
        ctx.set_fonts(caratteri());

        let (tx, rx) = mpsc::channel();
        // The core talks through the input; if it closes, the window closes too
        let hwnd = match cc.window_handle().map(|h| h.as_raw()) { Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(), _ => 0 };
        let (t, c) = (tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            for r in std::io::stdin().lock().lines() {
                let Ok(r) = r else { break };
                match serde_json::from_str(&r) {
                    // egui stops while the window is minimised: it's brought back from here
                    Ok(VersoFinestra::Davanti) => davanti(hwnd),
                    Ok(m) => { let _ = t.send(Arrivo::Nucleo(m)); c.request_repaint(); }
                    Err(_) => {}
                }
            }
            std::process::exit(0);
        });
        let misure = Misure::default();
        let c = ctx.clone();
        usage::segui(misure.clone(), move || c.request_repaint());
        let simboli = SIMBOLI.iter().map(|(n, s)| (*n, trama(&ctx, n, 80, &icons::svg(s.as_bytes(), 80)))).collect();
        let dati = dati();
        let config = Config::leggi(&dati);
        let mut io = Finestra {
            hub: None, cerco_hub: false, sezione: Sezione::Generali,
            link: String::new(), proposta: None, lavoro: None, esito: None, conferma: None, strumenti: None, creo: false, premi: None, tema: None, progetti: vec![], nuova: None, elimino: None, chiedo_editor: None, trascinata: None, confermata: false, riaccendi: None, chiedo_start: None, start_basta: false, start_lavora: false, start_fatto: None, palette_aperta: false, sfondo_aperto: false, leggo_novita: false, chiedo_nascoste: None, esempi: None, cerco: None, importo: None, esporto: None, da_esportare: vec![], con_programmi: false, fresco: import::Fresco::No, togli: [true; 2], resti: None, niente_rimasti: None, vetrina: Default::default(), chiedo_icona: store::icone(dati.clone(), tx.clone(), ctx.clone()), stile: Stile::Cubik, viste: BTreeMap::new(), mancano: BTreeSet::new(),
            col: Colori::da(&config.generali.palette), config, stati: BTreeMap::new(), avvio: false, chiedo_avvio: false, chiedo_agente: false, chiedo_strumenti: false, collegata: false, moduli: vec![], dati,
            pagina: Pagina::Casa, app: false, filtro: String::new(), scelte: None, bozze: HashMap::new(), misure, storia: HashMap::new(), ultima: Instant::now(),
            icone: HashMap::new(), simboli, siti: HashMap::new(), nuove: HashMap::new(), chieste: HashMap::new(), foto: None, sfondo: None, sfondo_per: None, ridotta: None, calma: Default::default(), occupate: vec![], occupo: vec![], cielo: Cielo::nuovo(cc.gl.as_ref()), tempo: 40., tx, rx, sporco: false, chiudo: false, forza: None, titolo: None, hwnd,
        };
        if std::env::var_os("RUSTYHUB_TEST").is_some() && let Some(f) = std::env::var_os("RUSTYHUB_THEME") { io.leggi_tema(&ctx, f.into()) } // tests can't drag files
        if std::env::var_os("RUSTYHUB_TEST").is_some() && std::env::var_os("RUSTYHUB_FRESH").is_some() { io.fresco = import::Fresco::Chiedo } else if std::env::var_os("RUSTYHUB_TEST").is_some() && std::env::var_os("RUSTYHUB_EXPORT").is_some() { io.cerca_impostazioni(&ctx, false) }
        if std::env::var_os("RUSTYHUB_TEST").is_some() && std::env::var_os("RUSTYHUB_FIND").is_some() { io.cerca_sul_pc(&ctx) }
        if std::env::var_os("RUSTYHUB_TEST").is_some() && let Some(f) = std::env::var_os("RUSTYHUB_IMPORT") { let d = io.dati.clone(); io.lavora(&ctx, "Importo…", 0, move |_| Arrivo::Importato(backup::importa(&d, f.as_ref()))) }
        io.tutte_le_icone(&ctx);
        io.chiedo_avvio = !io.config.generali.avvio_chiesto;
        if io.config.generali.novita != env!("CARGO_PKG_VERSION") {
            // for someone who has just arrived everything is new
            io.leggo_novita = io.config.generali.configurato;
            io.config.generali.novita = env!("CARGO_PKG_VERSION").into();
            io.sporco = true;
        }
        if !io.config.generali.configurato {
            // with no mods around there's nothing to choose: start from the apps
            if io.moduli.is_empty() { io.config.generali.configurato = true; io.sporco = true; io.app = true } else { io.pagina = Pagina::Installa }
        }
        io.carica_sfondo(&ctx);
        if io.config.generali.aggiornamenti { io.guarda_hub(&ctx, false) }
        let (t, c) = (io.tx.clone(), ctx.clone());
        std::thread::spawn(move || { let _ = t.send(Arrivo::Strumenti(None, app::strumenti())); c.request_repaint(); });
        io
    }
    /// When opening, and when the style changes.
    fn tutte_le_icone(&mut self, ctx: &Context) {
        self.stile = self.config.generali.icone;
        for (id, d) in [("hub", HUB), ("ponte", PONTE), ("vuota", VUOTA)] { self.prepara_icona(ctx, id.into(), d.to_vec()) }
        self.via_vetrina();
        self.viste.clear();
        self.rileggi(ctx);
        self.guarda_app(ctx);
    }
    fn rileggi(&mut self, ctx: &Context) {
        self.moduli = definition::trova(&self.dati);
        for d in &self.moduli { self.prepara_icona(ctx, d.id.clone(), std::fs::read(d.cartella.join(&d.icona)).unwrap_or_default()) }
    }
    fn prepara_icona(&self, ctx: &Context, id: String, dati: Vec<u8>) {
        let (t, c, s) = (self.tx.clone(), ctx.clone(), self.stile);
        std::thread::spawn(move || { let r = filtra(&dati, s).or_else(|| filtra(VUOTA, s)); let _ = t.send(Arrivo::Icona(id, s, r)); c.request_repaint(); });
    }
    /// Icons, missing files and processes to follow, when the list of apps changes.
    fn guarda_app(&mut self, ctx: &Context) {
        if self.viste == self.config.app { return }
        self.viste = self.config.app.clone();
        self.mancano.clear();
        let mut l = self.misure.lock().unwrap();
        let prefissi: Vec<String> = self.viste.iter().map(|(id, a)| app::prefisso(&self.dati, id, a)).collect();
        l.app.retain(|k, _| prefissi.contains(k));
        for p in prefissi { l.app.entry(p).or_default(); }
        for (id, a) in &self.viste {
            let p = app::programma(&self.dati, id, a);
            if !p.is_file() { self.mancano.insert(id.clone()); }
            // once every time the window opens, and again if the app changes
            let chi = [&a.versione, &a.da, &a.notizie.progetto, &a.notizie.catalogo].map(String::clone);
            if p.is_file() && self.chieste.get(id) != Some(&chi) {
                self.chieste.insert(id.clone(), chi);
                let (t, c, id, a, chiedi) = (self.tx.clone(), ctx.clone(), id.clone(), a.clone(), self.config.generali.aggiornamenti);
                std::thread::spawn(move || { let (mia, nuova, serve) = app::aggiornamento(&a, &p, chiedi); let _ = t.send(Arrivo::Versione(id, mia, nuova, serve)); c.request_repaint(); });
            }
            self.icona_di(ctx, id, a);
            for h in [&a.notizie.origine, &a.notizie.catalogo].into_iter().filter_map(|u| app::host(u)).filter(|h| *h != "github.com") {
                if self.siti.contains_key(h) { continue }
                self.siti.insert(h.into(), None);
                let (t, c, d, h) = (self.tx.clone(), ctx.clone(), self.dati.clone(), h.to_string());
                std::thread::spawn(move || { let i = app::icona_sito(&d, &h); let _ = t.send(Arrivo::Sito(h, i)); c.request_repaint(); });
            }
        }
    }
    /// Coming back to the window: only the versions on this PC are read again, without the network.
    fn rileggi_versioni(&self, ctx: &Context) {
        let v: Vec<_> = self.config.app.iter().filter(|x| !self.mancano.contains(x.0)).map(|(id, a)| (id.clone(), a.clone(), app::programma(&self.dati, id, a), self.nuove.get(id).map_or(String::new(), |n| n.0.clone()))).collect();
        let (t, c) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || for (id, a, p, ultima) in v {
            let mia = app::versione_vera(&a, &p, &ultima);
            if mia != a.versione { let _ = t.send(Arrivo::Riletta(id, mia)); c.request_repaint(); }
        });
    }
    /// The app has this version: the arrow and the notice go away if they no longer apply.
    fn ha_versione(&mut self, id: String, mia: String) {
        let Some(a) = self.config.app.get_mut(&id) else { return };
        if self.nuove.get(&id).is_some_and(|n| !app::piu_nuova(&n.0, &mia)) { self.nuove.remove(&id); }
        if a.versione == mia { return }
        a.versione = mia;
        if let Some(c) = self.chieste.get_mut(&id) { c[0] = a.versione.clone() }
        invia(DaFinestra::App { app: Some(a.clone()), id });
    }
    /// If the program isn't on this PC: the icon that came with an imported file, or the one in the store.
    fn icona_di(&self, ctx: &Context, k: &str, a: &AppScelta) {
        let (t, c, s, d, k, a) = (self.tx.clone(), ctx.clone(), self.stile, self.dati.clone(), k.to_string(), a.clone());
        std::thread::spawn(move || {
            let p = app::programma(&d, &k, &a);
            let r = if p.is_file() { app::icona(&p).and_then(|i| filtra(&i, s)).or_else(|| filtra(VUOTA, s)) } else {
                std::fs::read(backup::icona(&d, &k)).ok().and_then(|i| filtra(&i, s)).or_else(|| filtra(&catalog::salvato(&d)?.voci.into_iter().find(|v| v.stessa(&a))?.immagine(&d)?, s))
            };
            let _ = t.send(Arrivo::Icona(format!("app:{k}"), s, r)); c.request_repaint();
        });
    }
    /// The catalogue has just arrived: now their icons can be found, and which ones can be installed from there.
    fn icone_mancanti(&mut self, ctx: &Context) {
        if let (Some(i), Some(c)) = (&mut self.importo, &self.vetrina.catalogo) { i.nello_store(c) }
        for (k, a) in self.config.app.iter().chain(self.importo.iter().flat_map(|i| i.app())) { if !app::programma(&self.dati, k, a).is_file() { self.icona_di(ctx, k, a) } }
    }
    fn carica_sfondo(&self, ctx: &Context) {
        let (t, c, f) = (self.tx.clone(), ctx.clone(), self.config.generali.sfondo.clone());
        std::thread::spawn(move || {
            let apri = |b: &[u8]| { let i = image::load_from_memory(b).ok()?; let i = if i.width().max(i.height()) > 2560 { i.thumbnail(2560, 2560) } else { i }.into_rgba8(); Some(ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i)) };
            let i = std::fs::read(&f).ok().and_then(|b| apri(&b)).or_else(|| apri(SFONDO));
            let _ = t.send(Arrivo::Sfondo(i)); c.request_repaint();
        });
    }

    fn t<'a>(&self, s: &'a str) -> &'a str { traduci(&self.config.generali.lingua, s) }
    /// Text written by a mod: its translation is in its own mod.toml.
    fn tm<'a>(&self, d: &'a Definizione, s: &'a str) -> &'a str { if self.config.generali.lingua == "en" { d.en.get(s).map_or_else(|| self.t(s), |x| x.as_str()) } else { d.it.get(s).map_or(s, |x| x.as_str()) } }
    /// What it's for, in a few words. If unknown, the description.
    fn serve<'a>(&self, d: &'a Definizione) -> &'a str { self.tm(d, if d.ruolo.is_empty() { &d.descrizione } else { &d.ruolo }) }
    fn come_mod(&self, id: &str) -> Option<ComeMod> { self.di_app(id)?.1.come_mod }
    /// Belongs in the list of apps: those used as mods are among the mods.
    fn tra_le_app(&self, id: &str) -> bool { if is_app(id) { self.come_mod(id).is_none() } else { self.si_apre(id) } }
    /// Has "Open" instead of the switch: apps, and mods that present themselves as apps.
    fn si_apre(&self, id: &str) -> bool { is_app(id) || self.moduli.iter().any(|d| d.id == id && d.app) }
    fn scelte_di(&self, id: &str) -> Scelte { if is_app(id) { return Scelte { installata: true, accesa: self.aperta(id).is_some_and(|x| x.2), ..Default::default() } } self.config.moduli.get(id).cloned().unwrap_or_default() }
    fn stato(&self, id: &str) -> StatoMod { if is_app(id) && self.stati.get(id).is_none_or(|s| s.fase != Fase::Bloccata) { return StatoMod { fase: if self.aperta(id).is_some() { Fase::Accesa } else { Fase::Spenta }, ..Default::default() } } self.stati.get(id).cloned().unwrap_or_default() }
    fn di_app(&self, id: &str) -> Option<(&str, &AppScelta)> { self.config.app.get_key_value(id.strip_prefix("app:")?).map(|(k, a)| (k.as_str(), a)) }
    /// Processes and resource use of an app, if it's open.
    fn aperta(&self, id: &str) -> Option<(Vec<u32>, usage::Misura, bool)> { let (k, a) = self.di_app(id)?; self.misure.lock().unwrap().app.get(&app::prefisso(&self.dati, k, a)).cloned().flatten() }
    fn misura(&self, id: &str) -> Option<usage::Misura> { if is_app(id) { return self.aperta(id).map(|x| x.1) } self.misure.lock().unwrap().pid.get(&self.stato(id).pid).copied().flatten() }
    /// Installed mods, then the apps: they share the same tile, with "app:" before the name.
    /// First the apps, which open, then the mods, which turn on and off.
    fn installate(&self) -> Vec<Definizione> {
        self.config.app.iter().map(|(id, a)| Definizione {
            id: format!("app:{id}"), nome: a.nome.clone(), descrizione: a.descrizione.clone(), ruolo: app::ruolo(a), en: if a.en.is_empty() { HashMap::new() } else { [(a.descrizione.clone(), a.en.clone())].into() }, it: HashMap::new(),
            programma: String::new(), icona: String::new(), app: false, richiede: vec![], impostazioni: vec![], cartella: PathBuf::new(),
        }).chain(self.moduli.iter().filter(|d| self.scelte_di(&d.id).installata).cloned()).collect()
    }
    fn vai(&mut self, p: Pagina) { self.premi = None; self.scelte = None; self.proposta = None; self.esito = None; self.conferma = None; let qui = matches!(p, Pagina::Negozio | Pagina::Scheda(_)); if p == Pagina::Casa || qui && !self.nel_negozio() { self.filtro.clear() } if !qui && self.nel_negozio() { self.via_vetrina() } self.pagina = p; }
    /// Turns a mod on or off; opens or closes an app.
    fn fai(&mut self, id: &str, g: Gesto) {
        if !is_app(id) {
            let si = g == Gesto::Apri;
            if self.scelte_di(id).accesa != si || self.stato(id).fase == Fase::Bloccata { self.accendi(id, si) }
            if si { invia(DaFinestra::Azione { id: id.into(), nome: "apri".into() }) } // if it's being turned on, it reads this as soon as it's ready
            return
        }
        let Some((k, a)) = self.di_app(id).map(|(k, a)| (k.to_string(), a.clone())) else { return };
        let x = app::prefisso(&self.dati, &k, &a);
        match g {
            Gesto::Apri => {
                if self.mancano.contains(&k) {
                    // it had its own installer: back to where it can be taken again
                    if a.da.is_empty() && let Some(v) = catalog::id_di(&a.notizie.catalogo) { return self.vai(Pagina::Scheda(v.into())) }
                    if a.da.is_empty() && !a.notizie.progetto.is_empty() { let _ = std::process::Command::new("explorer.exe").arg(format!("https://github.com/{}/releases/latest", a.notizie.progetto)).spawn(); return }
                    return self.vai(Pagina::Voce(id.into()))
                }
                let p = app::programma(&self.dati, &k, &a);
                std::thread::spawn(move || app::mostra(&x, &p)); // the Windows permission prompt must not stop the window
            }
            Gesto::Chiudi if self.forzo(id) => { self.forza = None; app::termina(&x) }
            Gesto::Chiudi => if let Some((pid, ..)) = self.aperta(id) && !app::chiudi(&pid) { self.forza = Some((id.into(), Instant::now())) },
            Gesto::Termina => app::termina(&x),
            Gesto::Impostazioni => {
                unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(windows::Win32::UI::WindowsAndMessaging::ASFW_ANY); }
                invia(DaFinestra::Menu { id: k })
            }
            Gesto::Aggiorna | Gesto::Installa => {} // done by whoever shows them
        }
    }
    /// It won't close: for a few seconds the button asks whether to force it.
    fn forzo(&self, id: &str) -> bool { self.forza.as_ref().is_some_and(|f| f.0 == id && f.1.elapsed() < Duration::from_secs(5)) }
    fn accendi(&mut self, id: &str, si: bool) {
        if !is_app(id) { self.config.moduli.entry(id.into()).or_default().accesa = si }
        invia(DaFinestra::Accendi { id: id.into(), si }) }
    /// "0.16.0 available" and the page to get it from.
    fn avviso(&self, id: &str) -> Option<(String, &str)> { self.nuove.get(id.strip_prefix("app:")?).map(|(v, u)| (format!("{v} {}", self.t("disponibile")), u.as_str())) }
    /// Notices not dismissed yet: app, name, current version, new version, page.
    fn avvisi(&self) -> Vec<[String; 5]> {
        let g = &self.config.generali;
        let hub = self.hub.iter().map(|p| [SE_STESSO, "RustyHub", env!("CARGO_PKG_VERSION"), &p.app.versione, ""].map(String::from));
        hub.chain(self.config.app.iter().filter_map(|(id, a)| { let (v, u) = self.nuove.get(id)?; Some([id, &a.nome, &a.versione, v, u].map(String::clone)) })).filter(|x| g.ignorate.get(&x[0]) != Some(&x[3])).collect()
    }
    /// Asks GitHub whether there's a newer RustyHub. `detto`: the user asked, and is waiting for an answer.
    fn guarda_hub(&mut self, ctx: &Context, detto: bool) {
        self.cerco_hub = true;
        let (t, c) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || { let _ = t.send(Arrivo::Hub(self_update::cerca(), detto)); c.request_repaint(); });
    }
    fn aggiorna_hub(&mut self, ctx: &Context) {
        let Some(p) = self.hub.clone().filter(|_| self.lavoro.is_none()) else { return };
        if self.pagina != Pagina::Impostazioni { self.vai(Pagina::Impostazioni) }
        self.sezione = Sezione::Aggiornamenti;
        self.lavora(ctx, "Scarico…", p.peso, move |avanza| Arrivo::Rinnovato(self_update::installa(&p, avanza)));
    }
    /// The bell: with a dot in the main colour only if there's something to read.
    fn campanella(&mut self, ui: &mut Ui) {
        let (c, v) = (self.col, self.avvisi());
        let r = self.simbolo(ui, "campana", self.t("Aggiornamenti"), false);
        if !v.is_empty() { ui.painter().circle(r.rect.right_top() + vec2(-9., 9.), 4., c.principale, Stroke::new(2., c.tessera)); }
        let (mut via, mut su, mut leggo) = (vec![], None, false);
        Popup::from_toggle_button_response(&r).close_behavior(PopupCloseBehavior::CloseOnClickOutside).align(RectAlign::BOTTOM_END).gap(6.).width(320.)
            .frame(Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(12).inner_margin(Margin::symmetric(16, 12))).show(|ui| {
            ui.set_width(320.);
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = 26.;
                ui.label(RichText::new(self.t("Aggiornamenti")).font(grasso(14.)));
                if ui.add(Button::new(RichText::new("(Patch Notes)").size(12.5).color(c.chiaro)).frame(false)).on_hover_cursor(CursorIcon::PointingHand).clicked() { leggo = true; ui.close() }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| if self.tastino(ui, "cestino", !v.is_empty(), self.t("Elimina tutti")) { via = v.clone() });
            });
            ui.add_space(4.);
            if v.is_empty() { self.piccolo(ui, self.t("Nessuna novità.")); }
            ui.spacing_mut().interact_size.y = 28.;
            for x in &v { ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.tastino(ui, "x", true, &format!("{} {}", self.t("Elimina"), x[1])) { via.push(x.clone()) }
                    if ui.add_enabled(self.lavoro.is_none(), Button::image(Image::new((self.simboli["freccia"].id(), vec2(14., 14.))).tint(c.t)).frame(false)).on_hover_text(format!("{} {}", self.t("Aggiorna"), x[1])).on_hover_cursor(CursorIcon::PointingHand).clicked() { su = Some(x[0].clone()); ui.close() }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| { ui.label(&x[1]); self.piccolo(ui, &format!("{} → {}", x[2], x[3])); });
                });
            }); }
        });
        if leggo { self.leggo_novita = true }
        for [id, _, _, n, _] in via { self.config.generali.ignorate.insert(id, n); self.sporco = true; }
        if let Some(id) = su { if id == SE_STESSO { self.aggiorna_hub(ui.ctx()) } else { self.aggiorna(ui.ctx(), &id, None) } }
    }
    fn migliaia(&self, n: u64) -> String { if n < 1000 { return n.to_string() } let t = format!("{:.1}k", n as f64 / 1000.); if self.config.generali.lingua == "it" { t.replace('.', ",") } else { t } }
    fn numeri(&self, id: &str) -> [String; 3] {
        self.misura(id).map_or(["–", "–", "–"].map(String::from), |m| self.scritti(m))
    }
    fn scritti(&self, m: usage::Misura) -> [String; 3] {
        let p = |x: f32| { let s = if x < 9.95 && x >= 0.05 { format!("{x:.1}") } else { format!("{x:.0}") }; format!("{}%", if self.config.generali.lingua == "it" { s.replace('.', ",") } else { s }) };
        [format!("{:.0} MB", m.mb), p(m.cpu), p(m.gpu)]
    }

    fn ricevi(&mut self, ctx: &Context) {
        while let Ok(a) = self.rx.try_recv() {
            match a {
                Arrivo::Nucleo(VersoFinestra::Stato { config, stati, avvio }) => {
                    if !self.sporco { self.config = config } else { self.config.moduli = config.moduli; self.config.app = config.app }
                    self.guarda_app(ctx);
                    self.stati = stati; self.avvio = avvio; self.collegata = true;
                    let pid: Vec<u32> = self.stati.values().map(|s| s.pid).filter(|p| *p != 0).chain(nostri()).collect();
                    let mut m = self.misure.lock().unwrap();
                    m.pid.retain(|p, _| pid.contains(p));
                    for p in pid { m.pid.entry(p).or_default(); }
                }
                Arrivo::Nucleo(VersoFinestra::Davanti) => {} // already done by whoever is listening
                Arrivo::Salvate(c) => { self.vetrina.nuovo(c); self.icone_mancanti(ctx) }
                Arrivo::Negozio(r) => { self.vetrina.cerco = false; match r { Ok(c) => { self.vetrina.quando = Some(Instant::now()); self.vetrina.nuovo(c); self.icone_mancanti(ctx) } Err(e) => self.esito = Some((true, e)) } }
                Arrivo::Vetrina(id, s, n, i) => if s == self.stile && self.vetrina.icone.contains(&id) { let x = trama(ctx, &id, n, &i); self.icone.insert(format!("rs:{id}"), [x.clone(), x.clone(), x]); },
                Arrivo::Salvato(r) => { self.lavoro = None; self.vetrina.in_corso = None; self.esito = Some(match r { Ok(f) => (false, format!("{} {}", self.t("Salvato in Download:"), f.file_name().unwrap_or_default().to_string_lossy())), Err(e) => (true, e) }) }
                Arrivo::Icona(id, s, Some((n, tre))) if s == self.stile => { self.icone.insert(id.clone(), tre.map(|v| trama(ctx, &id, n, &v))); }
                Arrivo::Icona(..) => {}
                Arrivo::Riletta(id, mia) => if self.lavoro.is_none() { self.ha_versione(id, mia) },
                Arrivo::Versione(id, mia, nuova, serve) => {
                    let Some(a) = self.config.app.get_mut(&id) else { continue };
                    match nuova.filter(|_| self.config.generali.aggiornamenti) { Some(n) => { self.nuove.insert(id.clone(), n); } None => { self.nuove.remove(&id); } }
                    let serve = if a.ruolo.is_empty() { serve } else { a.ruolo.clone() };
                    if a.versione != mia || a.ruolo != serve {
                        a.versione = mia;
                        a.ruolo = serve;
                        let a = a.clone();
                        if let Some(c) = self.chieste.get_mut(&id) { c[0] = a.versione.clone() }
                        invia(DaFinestra::App { id, app: Some(a) });
                    }
                }
                Arrivo::Sito(h, i) => { let i = i.map(|i| ctx.load_texture(&h, ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i), TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)))); self.siti.insert(h, i); }
                Arrivo::Sfondo(i) => { self.foto = i; self.sfondo_per = None; }
                Arrivo::File(Scelto::Sfondo, f) if theme::contiene(&f) => self.leggi_tema(ctx, f),
                Arrivo::File(Scelto::Sfondo, f) => { self.config.generali.sfondo = f.to_string_lossy().into(); self.sporco = true; self.carica_sfondo(ctx); }
                Arrivo::File(Scelto::EsportaTema, f) => if let Some(foto) = self.foto.clone() {
                    let g = self.config.generali.clone();
                    self.lavora(ctx, "Preparo l’immagine…", 0, move |_| {
                        let c = Colori::da(&g.palette);
                        let vista = if g.da_ricolorare() { ricolora(&foto, c) } else { foto.clone() };
                        Arrivo::Esportato(theme::esporta(&g, &foto, &vista, [c.scuro, c.principale, c.chiaro, c.grigio, c.fondo], &f), false)
                    });
                },
                Arrivo::Tema(Ok(l)) => { let t = ctx.load_texture("tema", l.anteprima.clone(), TextureOptions::LINEAR); self.tema = Some((l, t)); }
                Arrivo::Tema(Err(e)) => { self.vai(Pagina::Aggiungi); self.esito = Some((true, e)) }
                Arrivo::File(Scelto::Programma, f) => self.guarda_file(ctx, f),
                Arrivo::File(Scelto::IconaMod, f) => self.leggi_icona(ctx, f),
                Arrivo::Eliminata(id, accesa, r) => self.eliminata(ctx, id, accesa, r),
                Arrivo::IconaMod(r) => self.metti_icona(ctx, r),
                Arrivo::File(Scelto::Editor, f) => self.scegli_editor(f),
                Arrivo::Trascinata(Ok(x)) => self.mostra_trascinata(ctx, *x),
                Arrivo::Trascinata(Err(e)) => { self.vai(Pagina::Aggiungi); self.esito = Some((true, e)) }
                Arrivo::Start(negate) => {
                    self.start_lavora = false;
                    if !negate.is_empty() { self.esito = Some((true, "Senza il permesso di amministratore le icone in Start restano come prima.".into())) }
                    for id in negate { let Some(a) = self.config.app.get(&id).cloned() else { continue }; let si = !self.config.in_start(&a); self.tieni_in_start(&id, Some(si)); }
                    self.start_fatto = Some(crate::start_menu::da_togliere(&self.config)); // what was refused isn't asked again
                }
                Arrivo::Provata(r) => { self.lavoro = None; self.esito = Some(match r { Ok(id) => { self.accogli(ctx, &id); (false, "La mod è in RustyHub, accesa.".into()) } Err(e) => (true, e) }) }
                Arrivo::File(Scelto::Importa, f) => { let d = self.dati.clone(); self.lavora(ctx, "Importo…", 0, move |_| Arrivo::Importato(backup::importa(&d, &f))) }
                Arrivo::File(Scelto::Esporta(backup), f) => {
                    if backup && f.starts_with(&self.dati) { self.esito = Some((true, "Questa cartella sta per essere svuotata: scegline una diversa.".into())); continue }
                    let (d, c, app) = (self.dati.clone(), self.config.clone(), std::mem::take(&mut self.da_esportare));
                    let (t, x, programmi) = (self.tx.clone(), ctx.clone(), std::mem::take(&mut self.con_programmi));
                    self.lavora(ctx, "Preparo il file…", 0, move |avanza| Arrivo::Esportato(backup::esporta(&d, definition::accanto().as_deref(), &c, &app, |dove| {
                        if programmi { catalog::raccogli(&d, &c.app, dove, |f, n| { let _ = t.send(Arrivo::Fase(f, n)); x.request_repaint(); }, avanza) } else { Ok(()) }
                    }, &f), backup));
                }
                Arrivo::Avanza(n) => if let Some(l) = &mut self.lavoro { l.1 = n },
                Arrivo::NonChiusa => self.esito = Some((true, "Qualche app è avviata come amministratore: chiudila tu.".into())),
                Arrivo::Fase(t, n) => if self.lavoro.is_some() { self.lavoro = Some((t, 0, n)) },
                Arrivo::Hub(r, detto) => { self.cerco_hub = false; match r {
                    Ok(p) => { if detto && p.is_none() { self.esito = Some((false, "Hai già l’ultima versione.".into())) } self.hub = p }
                    Err(e) => if detto { self.esito = Some((true, e)) }
                } }
                Arrivo::Rinnovato(r) => { self.lavoro = None; self.esito = Some(match r { Ok(()) => { self.hub = None; self.chiudo = true; invia(DaFinestra::Riavvia); (false, "Riavvio RustyHub…".into()) } Err(e) => (true, e) }) }
                Arrivo::Trovata(r, quale) => { self.lavoro = None; self.niente_rimasti = self.niente_rimasti.filter(|_| r.is_err()).map(|_| true); match r {
                    Err(e) => { if let Some(r) = &mut self.resti { r.1 = false } self.esito = Some((true, e)) }
                    Ok(mut p) => {
                        if let Some(id) = &quale {
                            if !self.mancano.contains(id) && self.config.app.get(id).is_some_and(|a| a.versione == p.app.versione) { self.esito = Some((false, "Hai già l’ultima versione.".into())); continue }
                            p.id = id.clone();
                        } else if self.config.app.get(&p.id).is_some_and(|a| a.da != p.app.da) { p.id = app::codice(&p.app.da) }
                        self.proposta = Some((p, quale.is_some()));
                    }
                } }
                Arrivo::Aggiunta(r) => { self.lavoro = None;
                    let confermata = std::mem::take(&mut self.confermata);
                    if let Some(id) = self.riaccendi.take() && r.is_err() { self.accendi(&id, true) }
                    let vetrina = self.vetrina.in_corso.take();
                    match r {
                    Err(e) => { let e = match vetrina.and_then(|id| self.vetrina.catalogo.as_ref()?.voci.iter().find(|v| v.id == id)) { Some(v) => format!("{}: {}", v.nome, self.t(&e)), None => e }; self.esito = Some((true, e)) }
                    Ok(Aggiunta::Gia(id, v)) => { self.ha_versione(id, v); self.esito = Some((false, "Hai già l’ultima versione.".into())) }
                    Ok(Aggiunta::Mod(id)) if confermata => { self.accogli(ctx, &id); self.app = self.tra_le_app(&id); self.vai(Pagina::Voce(id)) }
                    Ok(Aggiunta::Mod(_)) => { self.rileggi(ctx); self.vai(Pagina::Installa) }
                    Ok(Aggiunta::App(mut id, mut a)) => {
                        // a new version from a file: the project it comes from stays the same
                        if app::nostra(&a) && a.da.is_empty() && let Some(v) = self.config.app.get(&id).filter(|v| app::nostra(v)) {
                            let mut n = AppScelta { exe: a.exe, versione: a.versione, ..v.clone() };
                            if a.notizie != Default::default() { n.notizie = a.notizie }
                            for (x, y) in [(&mut n.descrizione, a.descrizione), (&mut n.licenza, a.licenza)] { if x.is_empty() { *x = y } }
                            a = n;
                        }
                        if !app::nostra(&a) && self.config.app.get(&id).is_some_and(app::nostra) { id += "-pc" } // the one we downloaded stays
                        if self.mancano.contains(&id) && let Some(v) = self.config.app.get(&id).filter(|v| !v.ruolo.is_empty()) { a.ruolo = v.ruolo.clone() }
                        if a.in_start.is_none() { a.in_start = self.config.app.get(&id).and_then(|v| v.in_start) }
                        a.nelle_nascoste |= self.config.app.get(&id).is_some_and(|v| v.nelle_nascoste);
                        if a.come_mod.is_none() { a.come_mod = self.config.app.get(&id).and_then(|v| v.come_mod) }
                        self.config.app.insert(id.clone(), a.clone());
                        self.viste.remove(&id); // the program may have changed even with the same data
                        self.guarda_app(ctx);
                        if vetrina.is_none() { self.app = true; self.vai(Pagina::Voce(format!("app:{id}"))) }
                        invia(DaFinestra::App { id, app: Some(a) });
                        if self.cerca_rimasti().is_some() && let Some(r) = &mut self.resti { r.1 = false }
                    }
                } }
                Arrivo::Scoperta(giro, s) => self.scoperta(ctx, giro, s),
                Arrivo::Strumenti(r, ci) => {
                    self.strumenti = Some(ci);
                    if let Some(r) = r { self.lavoro = None; self.esito = Some(match r { Ok(()) => (false, "Rust è installato. Puoi creare le tue mod.".into()), Err(e) => (true, e) }) }
                }
                Arrivo::Tolta(id, si) => { self.lavoro = None; if si { self.config.app.remove(&id); self.guarda_app(ctx); invia(DaFinestra::App { id, app: None }); self.vai(Pagina::Casa) } else { self.esito = Some((true, "Non riesco a spostarla nel cestino.".into())) } }
                Arrivo::Disinstallata(id, come, r) => { self.lavoro = None; davanti(self.hwnd); match r {
                    Ok(true) => if let Some(a) = self.config.app.remove(&id) { self.guarda_app(ctx); invia(DaFinestra::App { id, app: None }); self.vai(Pagina::Casa); self.resti = Some((a.nome, false)) }
                    r => {
                        // it had been left free to close: back to how it was
                        if let Some(a) = self.config.app.get_mut(&id).filter(|a| a.come_mod != come) { a.come_mod = come; let app = Some(a.clone()); invia(DaFinestra::App { id, app }) }
                        self.esito = Some(match r { Err(e) => (true, e), _ => (false, "Disinstallazione annullata: l’app c’è ancora.".into()) });
                    }
                } }
                Arrivo::Esportato(Ok(()), true) => { self.lavoro = None; self.ricomincia() }
                Arrivo::Esportato(r, _) => { self.lavoro = None; self.esito = Some(match r { Ok(()) => (false, "Esportato.".into()), Err(e) => (true, e) }) }
                Arrivo::Impostazioni(t, backup) => { self.lavoro = None; self.prepara_esporto(ctx, t, backup) }
                Arrivo::Ripristinate(r) => { self.lavoro = None; self.esito = Some(match r { Ok(t) => (false, t), Err(e) => (true, e) }) }
                Arrivo::Importato(r) => { self.lavoro = None; match r {
                    Err(e) => self.esito = Some((true, e)),
                    Ok(c) => self.prepara_importo(ctx, c),
                } }
                Arrivo::File(Scelto::Voce(id, chiave), f) => {
                    let Some(d) = self.moduli.iter().find(|d| d.id == id) else { continue };
                    let Some(c) = d.impostazioni.iter().find(|c| c.chiave == chiave) else { continue };
                    let mut e = c.elenco(&d.valori(&self.scelte_di(&id).valori)[&chiave]);
                    let p = f.to_string_lossy().into_owned();
                    if e.iter().any(|x| c.percorso_di(x).eq_ignore_ascii_case(&p)) { continue } // it's already there
                    let mut x = c.nuovo.clone();
                    x.insert(c.percorso.clone(), p.into());
                    e.push(x);
                    self.imposta(&id, &chiave, e.into_iter().map(Value::Object).collect());
                }
                Arrivo::File(Scelto::Campo(id, chiave), f) => self.imposta(&id, &chiave, f.to_string_lossy().into_owned().into()),
            }
        }
    }
    /// One long job at a time, on another thread. `f` gets the function that reports progress.
    fn lavora(&mut self, ctx: &Context, testo: &'static str, tutto: u64, f: impl FnOnce(&dyn Fn(u64)) -> Arrivo + Send + 'static) {
        if self.lavoro.is_some() { return }
        self.lavoro = Some((testo, 0, tutto)); self.esito = None; self.proposta = None; self.conferma = None;
        let (t, c) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || { let a = f(&|n| { let _ = t.send(Arrivo::Avanza(n)); }); let _ = t.send(a); c.request_repaint(); });
    }
    fn controlla(&mut self, ctx: &Context, repo: String, quale: Option<String>) { self.lavora(ctx, "Chiedo a GitHub…", 0, move |_| Arrivo::Trovata(app::cerca(&repo, false), quale)) }
    /// Downloads the latest version and installs it. If its source is unknown, opens its page. From the store, stays there.
    fn aggiorna(&mut self, ctx: &Context, id: &str, vetrina: Option<String>) {
        let (Some(a), Some((_, u))) = (self.config.app.get(id).cloned(), self.nuove.get(id).cloned()) else { return };
        if self.lavoro.is_some() { return }
        if app::suo_progetto(&a).is_empty() || !app::nostra(&a) && !app::installata(&a) { return ctx.open_url(OpenUrl::new_tab(u)) }
        if vetrina.is_none() { self.app = true; self.vai(Pagina::Voce(format!("app:{id}"))) }
        let (t, c, d, id) = (self.tx.clone(), ctx.clone(), self.dati.clone(), id.to_string());
        let aperta = self.aperta(&format!("app:{id}")).is_some();
        self.lavora(ctx, "Chiedo a GitHub…", 0, move |avanza| {
            let mando = |a: &AppScelta| invia(DaFinestra::App { id: id.clone(), app: Some(a.clone()) });
            let r = app::aggiorna(&d, &id, &a, |f, n| {
                let _ = t.send(Arrivo::Fase(f, n)); c.request_repaint();
                // if it's kept always open, it must not reopen during the installation
                if n == 0 && a.come_mod.is_some() { mando(&AppScelta { come_mod: None, ..a.clone() }) }
            }, avanza);
            if r.is_err() && a.come_mod.is_some() { mando(&a) }
            // if it was open, the installer closed it
            if let Ok(Aggiunta::App(_, n)) = &r && aperta && !a.come_mod.is_some_and(|m| m.sempre) { app::mostra(&app::prefisso(&d, &id, n), &app::programma(&d, &id, n)) }
            Arrivo::Aggiunta(r)
        });
        self.vetrina.in_corso = vetrina;
    }
    fn installa_strumenti(&mut self, ctx: &Context) { self.lavora(ctx, "Completa l’installazione di Rust nella sua finestra…", 0, move |_| { let r = app::installa_strumenti(|_| {}); Arrivo::Strumenti(Some(r), app::strumenti()) }) }
    fn dal_pc(&mut self, ctx: &Context, f: PathBuf) {
        let d = self.dati.clone();
        let testo = if f.is_file() && app::installatore(&f) { "Completa l’installazione nella sua finestra…" } else { "Aggiungo…" };
        self.lavora(ctx, testo, 0, move |_| Arrivo::Aggiunta(app::dal_pc(&d, &f)));
    }
    fn leggi_tema(&self, ctx: &Context, f: PathBuf) {
        let (t, c) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || { let _ = t.send(Arrivo::Tema(theme::leggi(&f))); c.request_repaint(); });
    }
    /// The program that finds leftover files, if it's already among the apps.
    fn cerca_rimasti(&self) -> Option<PathBuf> {
        let (id, a) = self.config.app.iter().find(|(_, a)| [&a.da, &a.notizie.progetto].iter().any(|p| p.eq_ignore_ascii_case(app::RIMASTI)))?;
        Some(app::programma(&self.dati, id, a)).filter(|p| p.is_file())
    }
    fn azzurro(&self, testo: &str) -> Button<'static> { Button::new(RichText::new(testo).font(grasso(14.)).color(Color32::WHITE)).fill(Color32::from_rgb(0x1f, 0x6f, 0xc4)).stroke(Stroke::NONE) }
    /// The button for leftover files: opens the program, downloads it, or shows alternatives if it no longer exists. True if pressed.
    fn tasto_rimasti(&self, ui: &mut Ui) -> bool {
        let t = if self.cerca_rimasti().is_some() { "Controlla con RBU" } else if self.niente_rimasti == Some(true) { "Cerca un’alternativa" } else { "Scarica RBU" };
        ui.add_enabled(self.lavoro.is_none(), self.azzurro(self.t(t))).clicked()
    }
    fn scarica_rimasti(&mut self, ctx: &Context) {
        if self.niente_rimasti == Some(true) { return ctx.open_url(OpenUrl::new_tab(app::RIMASTI_ALTRI)) }
        self.controlla(ctx, app::RIMASTI.into(), None);
        self.niente_rimasti = Some(false);
    }
    /// After uninstalling: check what's left?
    fn domanda_resti(&mut self, ctx: &Context) {
        let Some((nome, false)) = self.resti.clone() else { return };
        let (c, programma) = (self.col, self.cerca_rimasti());
        let r = Modal::new(Id::unique("resti")).frame(Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(24)).show(ctx, |ui| {
            ui.set_width((ui.ctx().content_rect().width() - 90.).min(440.));
            ui.label(RichText::new(format!("{nome}: {}", self.t("disinstallata"))).font(grasso(18.)));
            ui.add_space(8.);
            ui.label(self.t("Vuoi controllare quali file ha lasciato sul PC?"));
            if programma.is_some() { self.sotto(ui, self.t("In RBU apri Tools, poi Find leftovers…, e incolla il nome: è già copiato.")); }
            ui.add_space(12.);
            ui.horizontal(|ui| { let si = self.tasto_rimasti(ui); if ui.button(self.t("No")).clicked() { Some(false) } else { si.then_some(true) } }).inner
        });
        let Some(si) = r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(false)) else { return };
        self.resti = None;
        if !si { return }
        if let Some(p) = programma { ctx.copy_text(nome); app::apri(&p); return }
        if self.niente_rimasti != Some(true) { self.vai(Pagina::Aggiungi); self.resti = Some((nome, true)); }
        self.scarica_rimasti(ctx);
    }
    /// The guide for a coding agent: what it is, before saving it.
    fn domanda_agente(&mut self, ctx: &Context) {
        let c = self.col;
        let r = Modal::new(Id::unique("agente")).frame(Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(24)).show(ctx, |ui| {
            ui.set_width((ui.ctx().content_rect().width() - 90.).min(440.));
            ui.label(RichText::new(self.t("Vuoi scaricare la guida per il tuo agente?")).font(grasso(18.)));
            ui.add_space(8.);
            self.sotto(ui, self.t("Un file solo con tutto quello che serve per creare una mod. Dallo a Claude Code, Codex, Gemini CLI, Cursor o simili e descrivi la mod che vuoi."));
            ui.add_space(6.);
            self.dentro_la_guida(ui);
            ui.add_space(4.);
            self.sotto(ui, self.t("Leggi il codice prima di accendere la mod: può fare tutto ciò che puoi fare tu."));
            ui.add_space(12.);
            ui.horizontal(|ui| if ui.add(self.primo(self.t("Scarica"))).clicked() { Some(true) } else if ui.button(self.t("Non ora")).clicked() { Some(false) } else { None }).inner
        });
        let Some(si) = r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(false)) else { return };
        self.chiedo_agente = false;
        if !si { return }
        self.esito = Some(match agent::salva() {
            Ok(f) => {
                let _ = std::os::windows::process::CommandExt::raw_arg(&mut std::process::Command::new("explorer.exe"), format!("/select,\"{}\"", f.display())).spawn();
                (false, format!("{} {}", self.t("Salvato in Download:"), f.file_name().unwrap_or_default().to_string_lossy()))
            }
            Err(e) => (true, e),
        });
    }
    /// The theme, applied at once behind the window, and whether to open with Windows. Asked only once, also to those who already had their settings.
    fn domanda_avvio(&mut self, ctx: &Context) {
        let c = self.col;
        let r = Modal::new(Id::unique("avvio")).frame(Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(24)).show(ctx, |ui| {
            ui.set_width((ui.ctx().content_rect().width() - 90.).min(440.));
            ui.label(RichText::new(self.t("Scegli un tema")).font(grasso(18.)));
            ui.add_space(8.);
            let ora = self.config.generali.a_pixel();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.;
                for (pixel, nome, f) in [(true, "Pixelated", punti(20.)), (false, "Glossy", grasso(17.))] { if self.carta(ui, pixel, nome, f, ora == Some(pixel)) { self.config.generali.scegli_tema(pixel); self.sporco = true } }
            });
            ui.add_space(18.);
            if self.avvio { return if ui.add(self.primo(self.t("Continua"))).clicked() { Some(false) } else { None } } // already on: only the theme is left
            ui.label(RichText::new(self.t("Vuoi far avviare RustyHub con Windows?")).font(grasso(18.)));
            ui.add_space(8.);
            self.sotto(ui, self.t("Resta tra le icone nascoste. Puoi cambiare tutto dalle impostazioni."));
            ui.add_space(12.);
            ui.horizontal(|ui| if ui.add(self.primo(self.t("Sì"))).clicked() { Some(true) } else if ui.button(self.t("No")).clicked() { Some(false) } else { None }).inner
        });
        let Some(si) = r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(false)) else { return };
        self.avvio_chiesto();
        if si { self.avvio = true; invia(DaFinestra::Avvio { si }) }
    }
    /// A theme to choose: RustyHub's icon in that style, and its name.
    fn carta(&mut self, ui: &mut Ui, pixel: bool, nome: &str, f: FontId, scelta: bool) -> bool {
        let c = self.col;
        let (z, r) = ui.allocate_exact_size(vec2(214., 128.), Sense::click());
        r.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, scelta, nome));
        if self.esempi.is_none() {
            let fai = |n, s| filtra(HUB, s).map(|(l, [v, ..])| trama(ui.ctx(), n, l, &v));
            self.esempi = Some([fai("tema-glossy", Stile::Cubik), filtra(HUB, Stile::Pixel).map(|(l, [v, ..])| ui.ctx().load_texture("tema-pixel", ColorImage::from_rgba_premultiplied([l, l], &v), TextureOptions::NEAREST))]);
        }
        let p = ui.painter();
        p.rect(z, 12., c.fondo, Stroke::new(if scelta { 2. } else { 1. }, if r.has_focus() { c.chiaro } else if scelta { c.principale } else if r.hovered() { c.grigio } else { c.linea }), StrokeKind::Inside);
        if let Some([glossy, pixelato]) = &self.esempi && let Some(i) = if pixel { pixelato } else { glossy } { p.image(i.id(), Rect::from_center_size(pos2(z.center().x, z.top() + 52.), vec2(64., 64.)), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), Color32::WHITE); }
        p.text(pos2(z.center().x, z.bottom() - 24.), Align2::CENTER_CENTER, nome, f, if scelta { c.t } else { c.tenue });
        r.on_hover_cursor(CursorIcon::PointingHand).clicked()
    }
    fn avvio_chiesto(&mut self) { self.chiedo_avvio = false; self.config.generali.avvio_chiesto = true; self.sporco = true; }
    /// Drawn, not a video: "Search this PC" pressed on the empty page, then in Settings, and the same window in the middle of both.
    fn esempio_cerca(&self, ui: &mut Ui) {
        let c = self.col;
        let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), 232.), Sense::hover());
        let inizio = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(Id::unique("esempio cerca"), Instant::now));
        if !ui.is_rect_visible(z) { return }
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        let t = inizio.elapsed().as_secs_f32() % 11.;
        let sale = |da: f32, a: f32| emath::easing::cubic_in_out(((t - da) / (a - da)).clamp(0., 1.));
        let tutto = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        let fuori = ui.painter().with_clip_rect(z.intersect(ui.clip_rect()));
        fuori.rect(z, 12., c.fondo, Stroke::new(1., c.linea), StrokeKind::Inside);
        let vela = sale(0., 0.3) - sale(10.5, 10.9);
        let con = |r: Rect, k: f32| { let mut p = fuori.with_clip_rect(r.intersect(fuori.clip_rect())); p.set_opacity(vela * k); p };
        let scrivi = |p: &Painter, o: Pos2, s: &str, f: FontId, col: Color32, l: f32| { let g = p.layout_job(una_riga(s, f, col, l)); p.galley(o, g, col); };
        // like the real buttons: full, outlined, plain
        let tasto = |p: &Painter, o: Pos2, s: &str, come: u8, a_destra: bool| {
            let g = p.layout_no_wrap(s.into(), grasso(9.5), if come == 0 { c.fondo } else { c.chiaro });
            let l = vec2(g.size().x + 14., 22.);
            let b = Rect::from_min_size(if a_destra { o - vec2(l.x, 0.) } else { o }, l);
            p.rect(b, 5., if come == 0 { c.chiaro } else { Color32::TRANSPARENT }, Stroke::new(1.2, c.chiaro), StrokeKind::Inside);
            p.galley(b.center() - g.size() / 2., g, c.chiaro);
            b
        };
        let testa = |p: &Painter, o: Pos2| {
            if let Some([a, ..]) = self.icone.get("hub") { p.image(a.id(), Rect::from_min_size(o, vec2(16., 16.)), tutto, Color32::WHITE); }
            scrivi(p, o + vec2(21., 1.), "RustyHub", punti(13.), c.t, 90.);
        };
        let diviso = sale(4.3, 5.);
        let finestra = Rect::from_center_size(z.center(), vec2(186., 144.));
        let mezzo = lerp(z.right()..=z.center().x, diviso);
        // the empty page: first alone, then it comes back on the right
        let casa = |k: f32, x: f32, da: f32| {
            let meta = da > z.left() + 1.; // half the width: one button under the other
            let p = con(Rect::from_min_max(pos2(da, z.top() + 1.), z.max - vec2(1., 1.)), k);
            testa(&p, pos2(x, z.top() + 12.));
            p.rect(Rect::from_min_max(pos2(x.min(da + 12.).max(z.left() + 12.) - 2., z.top() + 60.), pos2(z.right() - 10., z.top() + if meta { 162. } else { 138. })), 9., c.tessera, Stroke::new(1., c.linea), StrokeKind::Inside);
            p.rect(Rect::from_min_size(pos2(x - 2., z.top() + 35.), vec2(40., 19.)), 5., c.scuro, Stroke::new(1., c.principale), StrokeKind::Inside);
            scrivi(&p, pos2(x + 5., z.top() + 38.), self.t("Mod"), punti(11.), c.t, 40.);
            scrivi(&p, pos2(x + 45., z.top() + 38.), self.t("App"), punti(11.), c.tenue, 40.);
            scrivi(&p, pos2(x + 8., z.top() + 73.), self.t("Non hai ancora installato nessuna mod."), mono(9.5), c.tenue, z.right() - x - 24.);
            let a = tasto(&p, pos2(x + 8., z.top() + 98.), self.t("Aggiungi"), 0, false);
            tasto(&p, if meta { a.left_bottom() + vec2(0., 5.) } else { a.right_top() + vec2(5., 0.) }, self.t("Cerca nel PC"), 1, false)
        };
        // the new Settings, with the sidebar
        let impostazioni = |k: f32| {
            let p = con(Rect::from_min_max(z.min + vec2(1., 1.), pos2(mezzo, z.bottom() - 1.)), k);
            let x = z.left() + 12.;
            testa(&p, pos2(x, z.top() + 12.));
            let b = Rect::from_min_size(pos2(x - 2., z.top() + 36.), vec2(28., 6. * 24. + 6.));
            p.rect(b, 8., c.tessera, Stroke::new(1., c.linea), StrokeKind::Inside);
            for (i, (s, icona, _)) in SEZIONI.into_iter().enumerate() {
                let q = Rect::from_min_size(b.min + vec2(3., 4. + 24. * i as f32), vec2(22., 22.));
                if s == Sezione::Mod { p.rect(q, 5., c.scuro, Stroke::new(1., c.principale), StrokeKind::Inside); }
                p.image(self.simboli[icona].id(), Rect::from_center_size(q.center(), vec2(12., 12.)), tutto, if s == Sezione::Mod { c.t } else { c.tenue });
            }
            let f = Rect::from_min_max(pos2(b.right() + 6., b.top()), pos2(mezzo + 20. * diviso - 10., b.bottom()));
            p.rect(f, 9., c.tessera, Stroke::new(1., c.linea), StrokeKind::Inside);
            let largo = lerp(f.right() - 12.0..=finestra.left() - 7., diviso);
            scrivi(&p, f.min + vec2(12., 12.), self.t("Mod e app"), punti(12.), c.t, 130.);
            scrivi(&p, f.min + vec2(12., 45.), self.t("App che hai già"), mono(9.5), c.t, largo - f.left() - 12.);
            tasto(&p, pos2(largo, f.top() + lerp(39.0..=62., diviso)), self.t("Cerca nel PC"), 1, true)
        };
        // the mouse: goes to the button and presses it
        let mouse = |k: f32, da: f32, b: Rect| {
            let p = con(z, k);
            let o = (z.center() + vec2(70., 76.)).lerp(b.center() + vec2(6., 3.), sale(da, da + 0.8));
            let q = (t - da - 1.) / 0.45;
            if (0. ..1.).contains(&q) { p.circle_stroke(b.center() + vec2(6., 3.), 5. + 13. * q, Stroke::new(1.5, c.chiaro.gamma_multiply(1. - q))); }
            p.add(Shape::convex_polygon(vec![o, o + vec2(0., 13.), o + vec2(3.6, 9.8)], c.t, Stroke::new(1., c.fondo)));
            p.add(Shape::convex_polygon(vec![o, o + vec2(3.6, 9.8), o + vec2(9., 9.2)], c.t, Stroke::new(1., c.fondo)));
        };
        let cambio = sale(2.1, 2.5);
        if cambio < 1. { let b = casa(1. - cambio, z.left() + 14., z.left() + 1.); mouse(1. - cambio, 0.5, b) }
        if cambio > 0. { let b = impostazioni(cambio); mouse(cambio * (1. - sale(4., 4.3)), 2.7, b) }
        if diviso > 0. {
            casa(1., finestra.right() + 8. + (1. - diviso) * z.width() / 2., mezzo);
            con(z, diviso).vline(mezzo, z.y_range(), Stroke::new(1.5, c.principale));
        }
        // the same window for both, over the line
        let su = sale(5.1, 5.4);
        if su > 0. {
            let p = con(z, su);
            let f = finestra.translate(vec2(0., 8. * (1. - su)));
            p.rect(f, 10., c.tessera, Stroke::new(1., c.grigio), StrokeKind::Inside);
            scrivi(&p, f.min + vec2(11., 10.), self.t(if t < 7.1 { "Cerco le tue app in Rust…" } else { "3 app trovate" }), grasso(9.5), c.t, f.width() - 20.);
            let dentro = Rect::from_min_max(f.min + vec2(10., 30.), pos2(f.right() - 10., f.bottom() - 32.));
            let p2 = con(dentro, su);
            let mie: Vec<_> = self.config.app.iter().take(3).collect();
            let nate = [5.7, 6.2, 6.7].map(|q| sale(q, q + 0.3));
            for i in 0..3 {
                // each new one comes down from above and pushes the others
                let y = dentro.top() - 27. + nate[i..].iter().sum::<f32>() * 27.;
                let r = Rect::from_min_size(pos2(dentro.left(), y), vec2(dentro.width(), 24.));
                let spunta = sale(7.3 + 0.2 * (2 - i) as f32, 7.5 + 0.2 * (2 - i) as f32);
                p2.rect(r, 6., c.fondo, Stroke::new(1., c.linea.lerp_to_gamma(c.principale, spunta)), StrokeKind::Inside);
                let icona = mie.get(i).and_then(|(k, _)| self.icone.get(&format!("app:{k}"))).or_else(|| self.icone.get("vuota"));
                if let Some([a, ..]) = icona { p2.image(a.id(), Rect::from_center_size(pos2(r.left() + 14., r.center().y), vec2(17., 17.)), tutto, Color32::WHITE); }
                match mie.get(i) {
                    Some((_, a)) => scrivi(&p2, pos2(r.left() + 28., r.center().y - 6.5), &a.nome, mono(9.5), c.t, r.width() - 56.),
                    None => { p2.rect_filled(Rect::from_min_size(pos2(r.left() + 28., r.center().y - 3.), vec2([62., 46., 74.][i], 6.)), 3., c.grigio); }
                }
                let q = Rect::from_center_size(pos2(r.right() - 14., r.center().y), vec2(12., 12.));
                p2.rect(q, 3., c.fondo.lerp_to_gamma(c.principale, spunta), Stroke::new(1., c.grigio.lerp_to_gamma(c.principale, spunta)), StrokeKind::Inside);
                if spunta > 0.5 { p2.line(vec![q.center() + vec2(-3., 0.), q.center() + vec2(-1., 2.5), q.center() + vec2(3.2, -2.5)], Stroke::new(1.5, c.t)); }
            }
            tasto(&p, pos2(f.left() + 10., f.bottom() - 27.), self.t("Aggiungi"), 0, false);
        }
    }
    fn finestra_novita(&mut self, ctx: &Context) {
        let (c, en) = (self.col, self.config.generali.lingua == "en");
        let r = Modal::new(Id::unique("novita")).frame(Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(Margin { left: 24, right: 14, top: 20, bottom: 14 })).show(ctx, |ui| {
            ui.set_width((ui.ctx().content_rect().width() - 90.).min(520.));
            let mut via = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Patch Notes").font(grasso(20.)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (z, r) = ui.allocate_exact_size(vec2(32., 32.), Sense::click());
                    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, self.t("Chiudi")));
                    let (m, s) = (z.center(), Stroke::new(1.8, if r.hovered() || r.has_focus() { c.chiaro } else { c.t }));
                    for d in [vec2(5.5, 5.5), vec2(5.5, -5.5)] { ui.painter().line_segment([m - d, m + d], s); }
                    via = r.on_hover_cursor(CursorIcon::PointingHand).clicked();
                });
            });
            ui.add_space(8.);
            let alta = (ctx.content_rect().height() - 190.).clamp(160., 520.);
            ScrollArea::vertical().max_height(alta).min_scrolled_height(alta).auto_shrink([false, true]).show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 12.);
                ui.spacing_mut().item_spacing.y = 6.;
                for (i, v) in news::VERSIONI.iter().enumerate() {
                    if i > 0 { ui.add_space(10.); let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover()); ui.painter().rect_filled(z, 0., c.linea); ui.add_space(10.); }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(v.data(en)).font(grasso(15.)));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (bordo, testo) = if i == 0 { (c.principale, c.chiaro) } else { (c.linea, c.tenue) };
                            let g = ui.painter().layout_no_wrap(v.numero.into(), mono(12.), testo);
                            let (z, _) = ui.allocate_exact_size(vec2(g.size().x + 20., 24.), Sense::hover());
                            ui.painter().rect(z, 12., c.fondo, Stroke::new(1., bordo), StrokeKind::Inside);
                            ui.painter().galley(z.center() - g.size() / 2., g, testo);
                        });
                    });
                    if v.numero == "0.7.0" { ui.add_space(4.); self.esempio_cerca(ui) }
                    for (titolo, punti) in v.gruppi {
                        ui.add_space(4.);
                        ui.label(RichText::new(news::in_lingua(*titolo, en)).font(grasso(13.)).color(c.chiaro));
                        for p in *punti {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.;
                                let (z, _) = ui.allocate_exact_size(vec2(8., 17.), Sense::hover());
                                ui.painter().circle_filled(pos2(z.left() + 3., z.top() + 8.5), 2., c.tenue);
                                // the name of the new thing, before the colon, in bold
                                let (p, f) = (news::in_lingua(*p, en), TextStyle::Body.resolve(ui.style()));
                                let (nome, resto) = p.split_at(p.find(": ").map_or(0, |i| i + 1));
                                let mut j = text::LayoutJob::default();
                                if !nome.is_empty() { j.append(nome, 0., TextFormat { font_id: grasso(f.size), color: c.t, ..Default::default() }); }
                                j.append(resto, 0., TextFormat { font_id: f, color: c.t.gamma_multiply(0.85), ..Default::default() });
                                ui.add(Label::new(j).wrap());
                            });
                        }
                    }
                }
                ui.add_space(10.);
            });
            via
        });
        if r.inner || r.should_close() { self.leggo_novita = false; ctx.data_mut(|d| d.remove::<Instant>(Id::unique("esempio cerca"))) }
    }
    /// Before an app's own icon goes back to the hidden tray: what it does, shown with that app.
    fn domanda_nascoste(&mut self, ctx: &Context) {
        let Some(k) = self.chiedo_nascoste.clone() else { return };
        let c = self.col;
        let r = Modal::new(Id::unique("nascoste")).frame(Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(24)).show(ctx, |ui| {
            ui.set_width((ui.ctx().content_rect().width() - 90.).min(460.));
            ui.label(RichText::new(self.t("Mostra nelle icone nascoste")).font(grasso(18.)));
            ui.add_space(8.);
            self.sotto(ui, self.t("Attivalo solo se ti serve davvero quest’app nelle icone nascoste."));
            ui.add_space(12.);
            self.esempio_nascoste(ui, &format!("app:{k}"));
            ui.add_space(14.);
            ui.horizontal(|ui| if ui.add(self.primo(self.t("Attiva"))).clicked() { Some(true) } else if ui.button(self.t("Annulla")).clicked() { Some(false) } else { None }).inner
        });
        let Some(si) = r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(false)) else { return };
        self.chiedo_nascoste = None;
        if si && let Some(a) = self.config.app.get_mut(&k) { a.nelle_nascoste = true; let app = Some(a.clone()); invia(DaFinestra::App { id: k, app }) }
    }
    /// A small scene that repeats: the switch turns on and the app appears in the tray, then off and it goes away. Drawn here, so it has no file and takes the theme's colours.
    fn esempio_nascoste(&self, ui: &mut Ui, id: &str) {
        let c = self.col;
        let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), 148.), Sense::hover());
        let inizio = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(Id::unique(("esempio", id)), Instant::now));
        let t = inizio.elapsed().as_secs_f32() % 4.4;
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        let sale = |da: f32, a: f32| emath::easing::cubic_in_out(((t - da) / (a - da)).clamp(0., 1.));
        let (acceso, dentro) = (sale(1., 1.2) - sale(3.2, 3.4), sale(1.25, 1.55) - sale(3.45, 3.75));
        let mix = |a: Color32, b: Color32, k: f32| a.lerp_to_gamma(b, k);
        let p = ui.painter().with_clip_rect(z);
        p.rect(z, 12., c.fondo, Stroke::new(1., c.linea), StrokeKind::Inside);
        // the option
        let o = Rect::from_min_size(pos2(z.left() + 16., z.center().y - 21.), vec2(264., 42.));
        p.rect(o, 9., c.tessera, Stroke::new(1., c.linea), StrokeKind::Inside);
        p.galley(pos2(o.left() + 12., o.center().y - 8.), p.layout_job(una_riga(self.t("Mostra nelle icone nascoste"), mono(12.), c.t, 200.)), c.t);
        let s = Rect::from_center_size(pos2(o.right() - 28., o.center().y), vec2(32., 18.));
        p.rect(s, 9., mix(c.fondo, c.principale, acceso), Stroke::new(1., mix(c.grigio, c.principale, acceso)), StrokeKind::Inside);
        p.circle_filled(pos2(s.left() + 9. + 14. * acceso, s.center().y), 5.5, mix(c.grigio, c.t, acceso));
        // the click
        for q in [0.85, 3.05] { let k = (t - q) / 0.45; if (0. ..1.).contains(&k) { p.circle_stroke(s.center(), 8. + 14. * k, Stroke::new(1.5, c.chiaro.gamma_multiply(1. - k))); } }
        // the tray: the little arrow in the taskbar and the panel that opens above it
        let barra = Rect::from_min_max(pos2(z.right() - 158., z.bottom() - 32.), pos2(z.right() - 16., z.bottom() - 10.));
        p.rect_filled(barra, 6., c.tessera);
        let su = pos2(barra.left() + 20., barra.center().y);
        p.line(vec![su + vec2(-4., 2.), su + vec2(0., -2.), su + vec2(4., 2.)], Stroke::new(1.5, c.t));
        p.text(pos2(barra.right() - 10., barra.center().y), Align2::RIGHT_CENTER, "12:00", mono(11.), c.tenue);
        let v = Rect::from_min_size(pos2(barra.left(), z.top() + 14.), vec2(142., 92.));
        p.rect(v, 9., c.tessera, Stroke::new(1., c.linea), StrokeKind::Inside);
        for i in 0..6 {
            let m = pos2(v.left() + 29. + 42. * (i % 3) as f32, v.top() + 27. + 38. * (i / 3) as f32);
            if i < 4 { p.rect_filled(Rect::from_center_size(m, vec2(20., 20.)), 5., mix(c.tessera, c.grigio, 0.45)); }
            if i == 4 && dentro > 0. && let Some([a, ..]) = self.icone.get(id).or_else(|| self.icone.get("vuota")) {
                p.image(a.id(), Rect::from_center_size(m, Vec2::splat(30. * (0.6 + 0.4 * dentro))), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), Color32::WHITE.gamma_multiply(dentro));
            }
        }
    }
    /// The explanation first, unless they no longer want it.
    fn chiedi_start(&mut self, quale: Option<String>, si: bool) {
        if self.config.generali.start_detto[quale.is_none() as usize] { return self.decidi_start(quale, si) }
        self.start_basta = false;
        self.chiedo_start = Some((quale, si));
    }
    fn tieni_in_start(&mut self, id: &str, si: Option<bool>) {
        let Some(a) = self.config.app.get_mut(id).filter(|a| a.in_start != si) else { return };
        a.in_start = si;
        let app = Some(a.clone());
        invia(DaFinestra::App { id: id.into(), app });
    }
    /// For all, the choices made app by app are forgotten: that's what the window says.
    fn decidi_start(&mut self, quale: Option<String>, si: bool) {
        if let Some(id) = quale { return self.tieni_in_start(&id, Some(si)) }
        self.config.generali.in_start = Some(si);
        self.sporco = true;
        for id in self.config.app.keys().cloned().collect::<Vec<_>>() { self.tieni_in_start(&id, None) }
    }
    /// When the icons to take out change, for a choice made here or an app added or removed, Start follows. From the window, because Windows may ask for permission.
    fn segui_start(&mut self, ctx: &Context) {
        if !self.collegata || self.start_lavora { return }
        let ora = crate::start_menu::da_togliere(&self.config);
        if self.start_fatto.as_ref() == Some(&ora) { return }
        if self.start_fatto.replace(ora).is_none() { return } // the window has just opened: nothing has changed
        self.start_lavora = true;
        let (t, x, d, c) = (self.tx.clone(), ctx.clone(), self.dati.clone(), self.config.clone());
        std::thread::spawn(move || { let _ = t.send(Arrivo::Start(crate::start_menu::allinea(&d, &c, true))); x.request_repaint(); });
    }
    fn domanda_start(&mut self, ctx: &Context) {
        let Some((quale, si)) = self.chiedo_start.clone() else { return };
        let c = self.col;
        let mut basta = self.start_basta;
        let r = Modal::new(Id::unique("in start")).frame(Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(24)).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 90.).min(460.));
            ui.label(RichText::new(self.t(match (quale.is_some(), si) { (true, true) => "Mostrare l’app in Start?", (true, _) => "Togliere l’app da Start?", (_, true) => "Mostrare le app in Start?", _ => "Togliere le app da Start?" })).font(grasso(18.)));
            ui.add_space(8.);
            self.sotto(ui, self.t(if si { "L’icona torna nel menu Start, e resta anche in RustyHub." } else { "Sparisce solo l’icona nel menu Start. L’app resta installata e la apri da RustyHub." }));
            if quale.is_none() { self.sotto(ui, self.t("Vale per tutte le app che hai in RustyHub e per quelle che aggiungerai.")) }
            ui.add_space(12.);
            self.esempio_start(ui, quale.as_deref(), si);
            ui.add_space(10.);
            ui.scope(|ui| {
                let w = &mut ui.visuals_mut().widgets;
                for x in [&mut w.inactive, &mut w.hovered, &mut w.active] { x.bg_fill = c.fondo; x.bg_stroke = Stroke::new(1., c.grigio); x.fg_stroke = Stroke::new(2., c.chiaro); }
                ui.checkbox(&mut basta, self.t("Non mostrare più"));
            });
            ui.add_space(8.);
            ui.horizontal(|ui| if ui.add(self.primo(self.t(if si { "Mostra" } else { "Togli" }))).clicked() { Some(true) } else if ui.button(self.t("Annulla")).clicked() { Some(false) } else { None }).inner
        });
        self.start_basta = basta;
        let Some(fatto) = r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(false)) else { return };
        self.chiedo_start = None;
        if !fatto { return }
        if basta { self.config.generali.start_detto[quale.is_none() as usize] = true; self.sporco = true }
        self.decidi_start(quale, si);
    }
    /// The same small scene as the hidden tray, with the Start menu: the switch moves, and the icons come or go.
    fn esempio_start(&self, ui: &mut Ui, quale: Option<&str>, si: bool) {
        let c = self.col;
        let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), 158.), Sense::hover());
        let inizio = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(Id::unique(("esempio start", quale, si)), Instant::now));
        let t = inizio.elapsed().as_secs_f32() % 3.6;
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        let sale = |da: f32, a: f32| emath::easing::cubic_in_out(((t - da) / (a - da)).clamp(0., 1.));
        // from how it is now to how it will be
        let verso = |k: f32| if si { k } else { 1. - k };
        let acceso = verso(sale(1., 1.2));
        let mix = |a: Color32, b: Color32, k: f32| a.lerp_to_gamma(b, k);
        let p = ui.painter().with_clip_rect(z);
        p.rect(z, 12., c.fondo, Stroke::new(1., c.linea), StrokeKind::Inside);
        let menu = Rect::from_min_size(pos2(z.right() - 174., z.top() + 12.), vec2(158., 108.));
        let o = Rect::from_min_max(pos2(z.left() + 14., z.center().y - 21.), pos2(menu.left() - 14., z.center().y + 21.));
        p.rect(o, 9., c.tessera, Stroke::new(1., c.linea), StrokeKind::Inside);
        p.galley(pos2(o.left() + 12., o.center().y - 8.), p.layout_job(una_riga(self.t(if quale.is_some() { "Mostra in Start" } else { "Mostra le app in Start" }), mono(12.), c.t, o.width() - 64.)), c.t);
        let s = Rect::from_center_size(pos2(o.right() - 28., o.center().y), vec2(32., 18.));
        p.rect(s, 9., mix(c.fondo, c.principale, acceso), Stroke::new(1., mix(c.grigio, c.principale, acceso)), StrokeKind::Inside);
        p.circle_filled(pos2(s.left() + 9. + 14. * acceso, s.center().y), 5.5, mix(c.grigio, c.t, acceso));
        let k = (t - 0.85) / 0.45;
        if (0. ..1.).contains(&k) { p.circle_stroke(s.center(), 8. + 14. * k, Stroke::new(1.5, c.chiaro.gamma_multiply(1. - k))); }
        // the taskbar with the Start button, and the menu above it
        let barra = Rect::from_min_max(pos2(menu.left(), z.bottom() - 30.), pos2(menu.right(), z.bottom() - 9.));
        p.rect_filled(barra, 6., c.tessera);
        for (x, y) in [(0., 0.), (6., 0.), (0., 6.), (6., 6.)] { p.rect_filled(Rect::from_min_size(pos2(barra.center().x - 5.5 + x, barra.center().y - 5.5 + y), vec2(5., 5.)), 1., c.chiaro); }
        p.rect(menu, 9., c.tessera, Stroke::new(1., c.linea), StrokeKind::Inside);
        p.rect_filled(Rect::from_min_size(menu.min + vec2(14., 10.), vec2(130., 12.)), 6., c.fondo);
        // RustyHub always stays. The others are the person's own apps, or empty cubes
        let mie: Vec<String> = quale.map(String::from).into_iter().chain(self.config.app.keys().filter(|k| quale.is_none() && !app::nostra(&self.config.app[*k])).cloned()).take(3).map(|k| format!("app:{k}")).collect();
        let quante = if quale.is_some() { 1 } else { 3 };
        for i in 0..8 {
            let m = pos2(menu.left() + 25. + 36. * (i % 4) as f32, menu.top() + 44. + 38. * (i / 4) as f32);
            let disegna = |id: &str, k: f32| if let Some([a, ..]) = self.icone.get(id).or_else(|| self.icone.get("vuota")) && k > 0. { p.image(a.id(), Rect::from_center_size(m, Vec2::splat(30. * (0.6 + 0.4 * k))), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), Color32::WHITE.gamma_multiply(k)); };
            if i == 0 { disegna("hub", 1.) }
            else if i <= quante { let da = 1.25 + 0.12 * (i - 1) as f32; disegna(mie.get(i - 1).map_or("vuota", |x| x.as_str()), verso(sale(da, da + 0.3))) }
            else if i > 3 && i < 7 || quante == 1 && i < 7 { p.rect_filled(Rect::from_center_size(m, vec2(20., 20.)), 5., mix(c.tessera, c.grigio, 0.45)); }
        }
    }
    /// The theme is shown before it's used.
    fn domanda_tema(&mut self, ctx: &Context) {
        let Some((_, foto)) = &self.tema else { return };
        let c = self.col;
        let r = Modal::new(Id::unique("tema")).frame(Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(24)).show(ctx, |ui| {
            let l = (ctx.content_rect().width() - 100.).min(480.);
            ui.set_width(l);
            ui.label(RichText::new(self.t("Vuoi usare questo tema?")).font(grasso(18.)));
            ui.add_space(8.);
            ui.add(Image::new((foto.id(), vec2(l, l * 9. / 16.))).corner_radius(10));
            ui.add_space(4.);
            self.sotto(ui, self.t("Sostituisce lo sfondo e i colori di adesso."));
            ui.add_space(12.);
            ui.horizontal(|ui| {
                let si = ui.add(self.primo(self.t("Usa"))).clicked();
                if ui.button(self.t("Annulla")).clicked() { Some(false) } else { si.then_some(true) }
            }).inner
        });
        let Some(si) = r.inner.or_else(|| ctx.input(|i| i.key_pressed(Key::Escape)).then_some(false)) else { return };
        let Some((l, _)) = self.tema.take().filter(|_| si) else { return };
        match theme::usa(&self.dati, l, &mut self.config.generali) {
            Ok(()) => { self.sporco = true; self.carica_sfondo(ctx) }
            Err(e) => { self.vai(Pagina::Aggiungi); self.esito = Some((true, e)) }
        }
    }
    fn barra(&self, ui: &Ui, z: Rect, n: u64, tutto: u64) {
        ui.painter().rect_filled(z, 3., self.col.linea);
        // when there's no telling how long it takes, a stroke that comes and goes
        let (da, a) = if tutto > 0 { (0., (n as f32 / tutto as f32).min(1.)) } else { ui.ctx().request_repaint_after(Duration::from_millis(33)); let x = (ui.input(|i| i.time) * 1.5).sin() as f32 * 0.4 + 0.4; (x, x + 0.2) };
        ui.painter().rect_filled(Rect::from_x_y_ranges(z.left() + z.width() * da..=z.left() + z.width() * a, z.y_range()), 3., self.col.principale);
    }
    /// Job in progress, result of the last one, project found and waiting for confirmation.
    fn novita(&mut self, ui: &mut Ui) {
        let c = self.col;
        if let Some((testo, n, tutto)) = self.lavoro {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
            self.pannello(ui, |ui| {
                let chi = self.in_corso().map_or(String::new(), |n| format!("{n}: "));
                ui.label(chi + &if tutto > 0 { format!("{} {} / {}", self.t(testo), mega(n), mega(tutto)) } else { self.t(testo).to_string() });
                let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.), Sense::hover());
                self.barra(ui, z, n, tutto);
            });
        }
        if let Some((male, t)) = &self.esito { self.pannello(ui, |ui| ui.label(RichText::new(self.t(t)).color(if *male { ERRORE } else { c.t }))); }
        let Some((p, aggiorna)) = self.proposta.clone() else { return };
        let (mut si, mut no) = (false, false);
        self.pannello(ui, |ui| {
            ui.label(RichText::new(format!("{} {}", p.app.nome, p.app.versione)).font(grasso(18.)));
            self.sotto(ui, if self.config.generali.lingua == "en" && !p.app.en.is_empty() { &p.app.en } else { &p.app.descrizione });
            ui.add_space(4.);
            self.sotto(ui, &format!("github.com/{}", p.app.da));
            self.sotto(ui, &format!("{} · {}", p.file, mega(p.peso)));
            self.sotto(ui, &if p.app.licenza.is_empty() { self.t("Licenza sconosciuta").to_string() } else { format!("{} {}", self.t("Licenza"), p.app.licenza) });
            for (male, t) in [(p.impronta.is_empty(), self.t("Nessuna impronta pubblicata: non posso controllare che il file sia integro.")), (!p.rust, self.t("Non risulta scritto principalmente in Rust."))] { if male { ui.label(RichText::new(t).color(ERRORE)); } }
            ui.add_space(8.);
            ui.horizontal(|ui| { si = ui.add_enabled(!p.impronta.is_empty(), self.primo(if aggiorna { self.t("Scarica e aggiorna") } else { self.t("Scarica e aggiungi") })).clicked(); no = ui.button(self.t("Annulla")).clicked(); });
        });
        if si { let d = self.dati.clone(); self.lavora(ui.ctx(), "Scarico…", p.peso, move |a| Arrivo::Aggiunta(app::installa(&d, &p, a))) } else if no { self.proposta = None; self.resti = None }
    }
    fn impostazioni_app(&mut self, ui: &mut Ui, id: &str) {
        let Some((k, a)) = self.di_app(id).map(|(k, a)| (k.to_string(), a.clone())) else { return };
        let (manca, sicuro, nostra) = (self.mancano.contains(&k), self.conferma.as_deref() == Some(app::programma(&self.dati, &k, &a).as_path()), app::nostra(&a));
        let via = PathBuf::from("disinstalla");
        let (mut disinstalla, mut rimasti) = (false, false);
        let (mut cerca, mut togli, mut informa) = (false, false, false);
        let n = &a.notizie;
        let progetto = if n.progetto.is_empty() { &a.da } else { &n.progetto };
        let p = app::programma(&self.dati, &k, &a);
        let (mut come, mut ruolo, mut nascoste, mut chiedo) = (a.come_mod, app::ruolo(&a), a.nelle_nascoste, false);
        let chiave = (id.to_string(), "ruolo".to_string());
        let mut bozza = self.bozze.remove(&chiave).unwrap_or_else(|| ruolo.clone());
        let (mut scrivo, mut start, in_start) = (false, false, self.config.in_start(&a));
        self.pannello(ui, |ui| {
            self.riga(ui, true, self.t("A cosa serve"), "", |ui| {
                let r = ui.add(TextEdit::singleline(&mut bozza).desired_width(240.).margin(Margin::symmetric(11, 9)));
                if r.lost_focus() { ruolo = bozza.trim().into() }
                scrivo = r.has_focus();
            });
            self.riga(ui, false, self.t("Usa come mod"), "", |ui| if self.sw(ui, come.is_some(), self.t("Usa come mod")) { come = if come.is_some() { None } else { Some(ComeMod { sempre: true }) } });
            self.riga(ui, false, self.t("Mostra nelle icone nascoste"), self.t("Spento, per quest’app basta l’icona di RustyHub"), |ui| if self.sw(ui, nascoste, self.t("Mostra nelle icone nascoste")) { if nascoste { nascoste = false } else { chiedo = true } });
            if !nostra { self.riga(ui, false, self.t("Mostra in Start"), self.t("Spento, l’app si apre da RustyHub. L’icona torna in Start se togli l’app o RustyHub"), |ui| start = self.sw(ui, in_start, self.t("Mostra in Start"))); }
            if let Some(c) = &mut come { self.riga(ui, false, self.t("Tienila sempre aperta"), self.t("Parte con RustyHub e riparte se si chiude"), |ui| if self.sw(ui, c.sempre, self.t("Tienila sempre aperta")) { c.sempre = !c.sempre }); }
        });
        if scrivo { self.bozze.insert(chiave, bozza); }
        if chiedo { self.chiedo_nascoste = Some(k.clone()) }
        if start { return self.chiedi_start(Some(k), !in_start) }
        if come != a.come_mod || nascoste != a.nelle_nascoste || ruolo != app::ruolo(&a) {
            let n = AppScelta { come_mod: come, ruolo, nelle_nascoste: nascoste, ..a };
            self.config.app.insert(k.clone(), n.clone());
            return invia(DaFinestra::App { id: k, app: Some(n) });
        }
        self.pannello(ui, |ui| {
            ui.horizontal(|ui| {
                self.capitolo(ui, self.t("Informazioni"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| if progetto.is_empty() && n.catalogo.is_empty() { informa = ui.add_enabled(self.lavoro.is_none(), Button::new(self.t("Cerca informazioni"))).clicked() } else if !a.da.is_empty() { cerca = ui.add_enabled(self.lavoro.is_none(), Button::new(if manca { self.t("Scarica di nuovo") } else { self.t("Controlla aggiornamenti") })).clicked() });
            });
            ui.spacing_mut().item_spacing.y = 2.;
            ui.spacing_mut().interact_size.y = 26.;
            let v = if a.versione.is_empty() { self.t("Versione sconosciuta").to_string() } else { format!("{} {}", self.t("Versione"), a.versione) };
            let l = if a.licenza.is_empty() { self.t("Licenza sconosciuta").to_string() } else { format!("{} {}", self.t("Licenza"), a.licenza) };
            ui.horizontal_wrapped(|ui| {
                self.piccolo(ui, &format!("{v} · {l}"));
                if progetto.is_empty() { return }
                let mut nota = format!("github.com/{progetto}");
                if n.stelle > 0 { nota += &format!(" · {} {}", self.migliaia(n.stelle), self.t("stelle")) }
                if n.rust > 0 { nota += &format!(" · {}% Rust", n.rust) }
                ui.add_space(14.);
                self.link(ui, self.t("Pagina del progetto"), "", &nota, &format!("https://github.com/{progetto}"), false, false);
            });
            if let Some((t, u)) = self.avviso(id) { ui.horizontal(|ui| self.link(ui, self.t("Aggiornamenti"), "", &t, u, false, false)); }
            for (nome, u, globo, copia) in [(self.t("Sito"), &n.sito, true, false), (self.t("Scaricato da"), &n.origine, false, true), (self.t("Pagina su Rustyard"), &n.catalogo, false, false)] {
                if !u.is_empty() { ui.horizontal(|ui| self.link(ui, nome, if copia { nome } else { "" }, u.trim_start_matches("https://").trim_end_matches('/'), u, globo, copia)); }
            }
        });
        self.pannello(ui, |ui| {
            self.capitolo(ui, self.t("Sul PC"));
            self.riga(ui, true, self.t("Dove si trova"), &p.display().to_string(), |ui| if ui.add_enabled(!manca, Button::new(self.t("Apri la cartella"))).clicked() { apri_cartella(p.parent().unwrap().into()) });
            if !nostra && !manca {
                let certo = self.conferma.as_ref() == Some(&via);
                // messages are at the top of the page, out of sight from here
                let nota = self.lavoro.map(|l| l.0).or(self.esito.as_ref().map(|e| e.1.as_str())).map_or(self.t("Apre il disinstallatore dell’app"), |t| self.t(t));
                self.riga(ui, false, self.t("Disinstalla"), nota, |ui| disinstalla = ui.add_enabled(self.lavoro.is_none(), Button::new(if certo { RichText::new(self.t("Confermi?")).color(ERRORE) } else { RichText::new(self.t("Disinstalla")) })).clicked());
                self.riga(ui, false, self.t("Controllare quali file lascia sul PC?"), "", |ui| rimasti = self.tasto_rimasti(ui));
            }
            let nota = if nostra { self.t("La sua cartella va nel cestino, con le impostazioni che contiene") } else { self.t("Esce da RustyHub, il programma resta sul PC") };
            self.riga(ui, false, if nostra { self.t("Rimuovi") } else { self.t("Togli da RustyHub") }, nota, |ui| togli = ui.add_enabled(self.lavoro.is_none(), Button::new(if sicuro { RichText::new(self.t("Confermi?")).color(ERRORE) } else { RichText::new(self.t("Rimuovi")) })).clicked());
        });
        if informa { self.lavora(ui.ctx(), "Cerco le informazioni…", 0, move |_| Arrivo::Aggiunta(app::informazioni(a).map(|a| Aggiunta::App(k, a)))) }
        else if cerca { self.controlla(ui.ctx(), a.da.clone(), Some(k)) }
        else if rimasti { if let Some(r) = self.cerca_rimasti() { app::apri_con(&r, &format!("--target-path \"{}\"", p.display())); } else { self.scarica_rimasti(ui.ctx()) } }
        else if disinstalla && self.conferma.as_ref() != Some(&via) { self.conferma = Some(via) }
        else if disinstalla {
            let come = a.come_mod;
            // otherwise RustyHub would reopen it while it's being uninstalled
            if come.is_some_and(|c| c.sempre) {
                let n = AppScelta { come_mod: Some(ComeMod { sempre: false }), ..a.clone() };
                self.config.app.insert(k.clone(), n.clone());
                invia(DaFinestra::App { id: k.clone(), app: Some(n) });
            }
            self.lavora(ui.ctx(), "Completa la disinstallazione nella sua finestra…", 0, move |_| Arrivo::Disinstallata(k, come, app::disinstalla(&a)));
        }
        else if togli && !sicuro { self.conferma = Some(p) }
        else if togli {
            if self.aperta(id).is_some() && nostra { self.conferma = None; self.esito = Some((true, "L’app è aperta. Chiudila e riprova.".into())); return }
            let d = self.dati.clone();
            self.lavora(ui.ctx(), "Rimuovo…", 0, move |_| { let si = !nostra || app::cestina(&d, &k); Arrivo::Tolta(k, si) });
        }
    }
    fn imposta(&mut self, id: &str, chiave: &str, valore: Value) {
        self.config.moduli.entry(id.into()).or_default().valori.insert(chiave.into(), valore.clone());
        invia(DaFinestra::Imposta { id: id.into(), chiave: chiave.into(), valore });
    }
    fn scegli_file(&self, ctx: &Context, dove: Scelto, cartella: bool, filtri: &[String]) {
        let (t, c, filtri) = (self.tx.clone(), ctx.clone(), filtri.to_vec());
        std::thread::spawn(move || {
            let mut d = rfd::FileDialog::new();
            if !filtri.is_empty() { d = d.add_filter(filtri.join(", "), &filtri) }
            if let Some(f) = if let Scelto::Esporta(backup) = dove { d.set_file_name(if backup { "RustyHub backup.zip" } else { "RustyHub.zip" }).save_file() } else if matches!(dove, Scelto::EsportaTema) { d.set_file_name("RustyHub tema.png").save_file() } else if cartella { d.pick_folder() } else { d.pick_file() } { let _ = t.send(Arrivo::File(dove, f)); c.request_repaint(); }
        });
    }

    fn stile(&mut self, ctx: &Context) {
        let c = Colori::da(&self.config.generali.palette);
        self.col = c;
        stile_base(ctx, c);
        // Windows title bar in the same colour as the background
        if self.titolo != Some(c.fondo) { unsafe {
            let rgb = |c: Color32| c.r() as u32 | (c.g() as u32) << 8 | (c.b() as u32) << 16;
            let h = HWND(self.hwnd as _);
            for (a, v) in [(DWMWA_CAPTION_COLOR, rgb(c.fondo)), (DWMWA_TEXT_COLOR, rgb(c.tenue)), (DWMWA_BORDER_COLOR, rgb(c.linea))] { let _ = DwmSetWindowAttribute(h, a, &v as *const _ as _, 4); }
            self.titolo = Some(c.fondo);
        } }
    }

    fn sfondo(&mut self, ui: &mut Ui) {
        let (g, z, ctx) = (self.config.generali.clone(), ui.max_rect(), ui.ctx().clone());
        ui.painter().rect_filled(z, 0., self.col.fondo);
        if self.stile != g.icone { self.tutte_le_icone(&ctx) }
        let c = self.col;
        let colori = [c.scuro, c.principale, c.chiaro, c.grigio, c.fondo];
        // with squares it's redone when the window changes, so they all stay the same size
        let ppp = ctx.pixels_per_point();
        let lato = (pixels::LATO * ppp).round().max(1.);
        let area = [z.width() * ppp, z.height() * ppp].map(|v| v.round().max(1.));
        let per = (g.palette.clone(), g.ricolora, g.sfondo_pixel.then_some([area[0] as u32, area[1] as u32, lato as u32]));
        // in steps of one square: it rarely changes while scrolling
        let passo = |v: f32| (v * ppp / lato).round() * lato;
        let calma = pixels::Calma { zone: self.occupate.iter().map(|r| [r.left() - z.left(), r.top() - z.top(), r.right() - z.left(), r.bottom() - z.top()].map(passo)).collect(), sfuma: SFUMA * ppp };
        let nuovo = self.foto.is_some() && self.sfondo_per.as_ref() != Some(&per);
        if nuovo && let Some(f) = &self.foto {
            let colora = |i: &ColorImage| if g.da_ricolorare() { ricolora(i, c) } else { i.clone() };
            if g.sfondo_pixel { self.ridotta = Some(pixels::riduci(f, area, lato, colora)) }
            else { self.ridotta = None; self.sfondo = Some(ctx.load_texture("sfondo", colora(f), TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)))) }
            self.sfondo_per = Some(per);
        }
        if (nuovo || self.calma != calma) && let Some(r) = &self.ridotta {
            let i = pixels::scacchi(r, lato, g.con_palette().then_some(&pixels::tinte(colori)), &calma);
            match &mut self.sfondo { Some(s) if !nuovo => s.set(i, TextureOptions::NEAREST), s => *s = Some(ctx.load_texture("sfondo", i, TextureOptions::NEAREST)) }
        }
        self.calma = calma;
        if g.cielo { self.tempo += ctx.input(|i| i.stable_dt).min(0.1) * sky::VELOCITA; }
        self.cielo.disegna(ui.painter(), z.with_max_y(z.center().y), self.tempo, colori, g.sfondo_pixel.then(|| (lato, pixels::tinte(colori))), self.calma.clone());
        if let Some(s) = &self.sfondo {
            let t = s.resolution_vec2();
            let k = (z.width() / t.x).max(z.height() / t.y);
            let dove = if g.sfondo_pixel { Rect::from_min_size(z.min, t * lato / ppp) } else { Rect::from_center_size(z.center(), t * k) };
            ui.painter().image(s.id(), dove, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), Color32::WHITE);
        }
        // without squares a soft shadow is enough
        if !g.sfondo_pixel { for r in &self.occupate { ui.painter().add(epaint::RectShape::filled(r.expand(SFUMA / 2.), 16., c.fondo.gamma_multiply(0.7)).with_blur_width(SFUMA)); } }
        let visibile = ctx.input(|i| { let v = i.viewport(); v.minimized != Some(true) && v.occluded != Some(true) });
        if g.cielo && visibile { ctx.request_repaint_after(Duration::from_millis(if g.sfondo_pixel { 60 } else { 33 })) }
    }

    /// Notes where there's a row of tiles, to dim the background around it.
    fn occupa(&mut self, z: Rect, vista: Rect) {
        let z = z.intersect(vista);
        if !z.is_positive() { return }
        let tante = self.occupo.len() >= pixels::ZONE;
        match self.occupo.last_mut() {
            Some(u) if tante || (u.left() == z.left() && (u.right() - z.right()).abs() < 1. && z.top() - u.bottom() < 20.) => *u = u.union(z),
            _ => self.occupo.push(z),
        }
    }
    /// Icon inside `z`. When it turns off it first fades as a whole, then rust arrives in patches; the opposite when it turns on. An app left in the background isn't closed.
    fn icona(&self, p: &Painter, id: &str, z: Rect, accesa: bool) {
        let Some([a, scolorita, b]) = self.icone.get(id).or_else(|| self.icone.get("vuota")) else { return };
        let t = 1. - p.ctx().animate_bool_with_time(Id::unique(("ruggine", id)), accesa || self.aperta(id).is_some(), 0.9);
        if t == 0. || t == 1. { p.image(if t == 0. { a } else { b }.id(), z, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), Color32::WHITE); return }
        let (velo, r) = (emath::easing::cubic_in_out((t / 0.45).min(1.)), ((t - 0.45) / 0.55).max(0.));
        let mut strati = [a, scolorita, b].map(|x| Mesh::with_texture(x.id()));
        for i in 0..icons::PASSI * icons::PASSI {
            let (x, y) = (i % icons::PASSI, i / icons::PASSI);
            let angoli = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
            // with squares, a whole square changes at a time
            let c = angoli.map(|(u, v)| if self.stile == Stile::Pixel { icons::copre(x, y, r).round() } else { icons::copre(u, v, r) });
            let resta = c.iter().any(|c| *c < 1.);
            for (m, (serve, k)) in strati.iter_mut().zip([(resta, [1.; 4]), (resta, [velo; 4]), (c.iter().any(|c| *c > 0.), c)]) {
                if !serve { continue }
                let n = m.vertices.len() as u32;
                for ((u, v), k) in angoli.into_iter().zip(k) {
                    let uv = pos2(u as f32, v as f32) / icons::PASSI as f32;
                    m.vertices.push(epaint::Vertex { pos: z.min + uv.to_vec2() * z.size(), uv, color: Color32::from_white_alpha((k * 255.) as u8) });
                }
                m.add_triangle(n, n + 1, n + 2);
                m.add_triangle(n, n + 2, n + 3);
            }
        }
        for m in strati { p.add(m); }
    }
    fn simbolo(&self, ui: &mut Ui, nome: &str, aiuto: &str, premuto: bool) -> Response {
        let (z, r) = ui.allocate_exact_size(vec2(38., 38.), Sense::click());
        let c = self.col;
        ui.painter().rect(z, 8., if premuto { c.scuro } else { c.tessera }, Stroke::new(1., if premuto { c.principale } else if r.hovered() || r.has_focus() { c.tenue } else { c.linea }), StrokeKind::Inside);
        ui.painter().image(self.simboli[nome].id(), Rect::from_center_size(z.center(), vec2(20., 20.)), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), if premuto { Color32::WHITE } else { c.t });
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, premuto, aiuto));
        r.on_hover_text(aiuto).on_hover_cursor(CursorIcon::PointingHand)
    }
    fn interruttore(&self, ui: &mut Ui, z: Rect, si: bool, nome: &str) -> bool {
        let r = ui.interact(z, ui.scope_id().with((nome, "sw")), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        r.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, si, nome));
        let k = ui.ctx().animate_bool(r.id, si);
        let c = self.col;
        let h = z.height() / 2.;
        ui.painter().rect(z, h, if si { c.principale } else { c.fondo }, Stroke::new(1., if r.has_focus() { c.chiaro } else if si { c.principale } else { c.grigio }), StrokeKind::Inside);
        ui.painter().circle_filled(pos2(z.left() + h + (z.width() - 2. * h) * k, z.center().y), h - 4., if si { Color32::WHITE } else { c.tenue });
        r.clicked()
    }
    /// An app's buttons, with their widths. In tiles, where room is tight, close is an X.
    fn pulsanti(&self, ui: &Ui, id: &str, grande: bool) -> Vec<(Gesto, &str, f32)> {
        let manca = self.di_app(id).filter(|x| self.mancano.contains(x.0));
        let mut v = vec![(Gesto::Apri, match manca { Some((_, a)) if a.da.is_empty() && !a.notizie.catalogo.is_empty() => self.t("Installa"), Some((_, a)) if app::suo_progetto(a).is_empty() => self.t("Vedi"), Some(_) => self.t("Scarica"), None => self.t("Apri") })];
        if grande && manca.is_some_and(|(_, a)| app::suo_progetto(a).is_empty() && a.notizie.catalogo.is_empty()) { v.clear() } // already on its page, and nobody knows where it came from
        if !is_app(id) && self.scelte_di(id).accesa { v.push((Gesto::Chiudi, if grande { self.t("Chiudi") } else { "×" })) }
        match self.aperta(id) {
            Some((_, _, true)) => v.push((Gesto::Chiudi, if self.forzo(id) { self.t("Forza?") } else if grande { self.t("Chiudi") } else { "×" })),
            Some(_) if grande && !self.come_mod(id).is_some_and(|c| c.sempre) => v.push((Gesto::Termina, self.t("Termina"))),
            _ => {}
        }
        if grande && self.aperta(id).is_some() { v.push((Gesto::Impostazioni, "")) }
        if grande && self.lavoro.is_none() && manca.is_none() && self.avviso(id).is_some() { v.push((Gesto::Aggiorna, "")) }
        self.larghi(ui, v)
    }
    fn larghi<'a>(&self, ui: &Ui, v: Vec<(Gesto, &'a str)>) -> Vec<(Gesto, &'a str, f32)> {
        v.into_iter().map(|(g, t)| (g, t, if t.is_empty() { 30. } else { ui.painter().layout_no_wrap(t.into(), grasso(13.), self.col.t).size().x + 20. })).collect()
    }
    /// Draws them left to right starting at `da`.
    fn premi(&self, ui: &mut Ui, da: Pos2, id: &str, nome: &str, v: &[(Gesto, &str, f32)]) -> Option<Gesto> {
        let (c, mut x, mut o) = (self.col, da.x, None);
        for (g, t, l) in v {
            let z = Rect::from_min_size(pos2(x, da.y), vec2(*l, 28.));
            x += l + 6.;
            let nuova = self.avviso(id).map_or(String::new(), |x| format!("{}: {}", self.t("Aggiorna"), x.0));
            let aiuto = match g { Gesto::Aggiorna => &nuova, Gesto::Impostazioni => self.t("Impostazioni"), Gesto::Chiudi if self.forzo(id) => self.t("È avviata come amministratore. Quello che non hai salvato si perde"), Gesto::Chiudi => self.t("Chiudi"), _ => t };
            let r = ui.interact(z, ui.scope_id().with((id, *g as u8)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{aiuto} {nome}")));
            let primo = *g == Gesto::Apri;
            ui.painter().rect(z, 8., if primo { c.principale } else { c.fondo }, Stroke::new(1., if r.has_focus() || primo && r.hovered() { c.chiaro } else if primo { c.principale } else if r.hovered() { c.tenue } else { c.linea }), StrokeKind::Inside);
            if t.is_empty() { ui.painter().image(self.simboli[if *g == Gesto::Aggiorna { "freccia" } else { "ingranaggio" }].id(), Rect::from_center_size(z.center(), vec2(16., 16.)), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), c.t); }
            else { ui.painter().text(z.center(), Align2::CENTER_CENTER, t, grasso(13.), if *g == Gesto::Chiudi && self.forzo(id) { ERRORE } else if primo { c.fondo } else { c.t }); }
            if r.clicked() { o = Some(*g) }
            if aiuto != *t { r.on_hover_text(aiuto); }
        }
        o
    }
    fn sw(&self, ui: &mut Ui, si: bool, nome: &str) -> bool { let (_, z) = ui.allocate_space(vec2(42., 24.)); self.interruttore(ui, z, si, nome) }
    /// Less than `primo`, more than a plain one: outline and text in the main colour.
    fn secondo(&self, testo: &str) -> Button<'static> { Button::new(RichText::new(testo).font(grasso(14.)).color(self.col.chiaro)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.5, self.col.chiaro)) }
    fn primo(&self, testo: &str) -> Button<'static> { Button::new(RichText::new(testo).font(grasso(14.)).color(self.col.fondo)).fill(self.col.chiaro).stroke(Stroke::NONE) }

    fn pannello<R>(&self, ui: &mut Ui, f: impl FnOnce(&mut Ui) -> R) -> R {
        let r = Frame::new().fill(self.col.tessera).stroke(Stroke::new(1., self.col.linea)).corner_radius(16).inner_margin(Margin::symmetric(28, 24)).show(ui, |ui| { ui.set_width(ui.available_width()); f(ui) }).inner;
        ui.add_space(8.);
        r
    }
    fn titolo(&self, ui: &mut Ui, t: &str) { ui.label(RichText::new(t).font(punti(40.))); }
    fn sotto(&self, ui: &mut Ui, t: &str) { ui.label(RichText::new(t).color(self.col.tenue)); }
    fn piccolo(&self, ui: &mut Ui, t: &str) { ui.add(Label::new(RichText::new(t).size(12.5).color(self.col.tenue)).truncate()); }
    /// Small row: website icon, address, and an icon to open or copy it.
    fn link(&self, ui: &mut Ui, nome: &str, prima: &str, testo: &str, u: &str, globo: bool, copia: bool) {
        ui.spacing_mut().item_spacing.x = 8.;
        let c = self.col;
        let sito = app::host(u).filter(|_| !globo);
        let (i, tinta) = if sito == Some("github.com") { (&self.simboli["github"], c.t) } else { sito.and_then(|h| self.siti.get(h)?.as_ref()).map_or((&self.simboli["globo"], c.t), |i| (i, Color32::WHITE)) };
        let tutto = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        let (z, r) = ui.allocate_exact_size(vec2(16., 26.), Sense::hover());
        ui.painter().image(i.id(), Rect::from_center_size(z.center(), vec2(16., 16.)), tutto, tinta);
        r.on_hover_text(nome);
        // the text always leaves room for the button
        let g = ui.painter().layout_job(una_riga(&if prima.is_empty() { testo.to_string() } else { format!("{prima} {testo}") }, mono(12.5), c.tenue, ui.available_width() - 40.));
        ui.label(g).on_hover_text(u);
        let (z, r) = ui.allocate_exact_size(vec2(26., 26.), Sense::click());
        let quando = r.id.with("copiato");
        let fatto = ui.data(|d| d.get_temp::<Instant>(quando)).is_some_and(|t| t.elapsed() < Duration::from_secs(2));
        let aiuto = if fatto { self.t("Copiato") } else if copia { self.t("Copia il link") } else { self.t("Apri") };
        if r.hovered() || r.has_focus() { ui.painter().rect_filled(z, 6., c.linea); }
        ui.painter().image(self.simboli[if copia { "copia" } else { "apri" }].id(), Rect::from_center_size(z.center(), vec2(15., 15.)), tutto, if fatto { VERDE } else if r.hovered() { c.t } else { c.tenue });
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{aiuto} {nome}")));
        if r.clicked() {
            if copia { ui.ctx().copy_text(u.into()); ui.data_mut(|d| d.insert_temp(quando, Instant::now())); ui.ctx().request_repaint_after(Duration::from_millis(2100)) } else { ui.ctx().open_url(OpenUrl::new_tab(u)) }
        }
        r.on_hover_text(aiuto).on_hover_cursor(CursorIcon::PointingHand);
    }
    fn capitolo(&self, ui: &mut Ui, t: &str) { ui.label(RichText::new(t).font(grasso(14.))); ui.add_space(4.); }
    /// Settings row: name and explanation on the left, control on the right.
    fn riga<R>(&self, ui: &mut Ui, prima: bool, nome: &str, nota: &str, f: impl FnOnce(&mut Ui) -> R) -> R {
        if !prima { let z = ui.available_rect_before_wrap(); ui.painter().hline(z.x_range(), z.top(), Stroke::new(1., self.col.linea)); }
        ui.add_space(9.);
        // in a narrow window the control goes under the text, not over it
        if ui.available_width() < 360. {
            ui.vertical(|ui| { ui.spacing_mut().item_spacing.y = 1.; ui.label(nome); if !nota.is_empty() { ui.label(RichText::new(nota).size(13.).color(self.col.tenue)); } });
            ui.add_space(4.);
            let r = ui.allocate_ui_with_layout(vec2(ui.available_width(), 36.), Layout::right_to_left(Align::Min).with_main_wrap(true), f).inner;
            ui.add_space(5.);
            return r
        }
        let r = ui.horizontal(|ui| {
            let l = (ui.available_width() * 0.55).max(140.);
            ui.vertical(|ui| {
                ui.set_max_width(l); ui.spacing_mut().item_spacing.y = 1.;
                if nota.is_empty() { ui.add_space(8.) }
                ui.label(nome);
                if !nota.is_empty() { ui.label(RichText::new(nota).size(13.).color(self.col.tenue)); }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), f).inner
        }).inner;
        ui.add_space(5.);
        r
    }

    fn testata(&mut self, ui: &mut Ui) {
        let c = self.col;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            let g = ui.painter().layout_no_wrap("RustyHub".into(), punti(25.), c.t);
            let (z, r) = ui.allocate_exact_size(vec2(g.size().x + 59., 38.), Sense::click());
            ui.painter().rect(z, 10., c.tessera, Stroke::new(1., if r.hovered() { c.tenue } else { c.linea }), StrokeKind::Inside);
            self.icona(ui.painter(), "hub", Rect::from_min_size(z.min + vec2(5., 3.), vec2(32., 32.)), true);
            ui.painter().galley(pos2(z.left() + 47., z.center().y - g.size().y / 2.), g, c.t);
            let prima = !self.config.generali.configurato;
            if prima { return }
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() { self.vai(Pagina::Casa) }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.simbolo(ui, "ingranaggio", self.t("Impostazioni"), self.pagina == Pagina::Impostazioni).clicked() { self.vai(Pagina::Impostazioni) }
                if self.simbolo(ui, "globo", self.t("Catalogo"), self.nel_negozio()).clicked() { self.apri_negozio(ui.ctx()) }
                if self.simbolo(ui, "piu", self.t("Aggiungi"), self.pagina == Pagina::Aggiungi).clicked() { self.vai(Pagina::Aggiungi) }
                let e = self.config.generali.elenco;
                for (n, t, v) in [("elenco", self.t("Elenco"), true), ("quadri", self.t("Quadratoni"), false)] {
                    if self.simbolo(ui, n, t, e == v && !self.nel_negozio()).clicked() { self.config.generali.elenco = v; self.sporco = true; self.vai(Pagina::Casa) }
                    if v { ui.add_space(-9.) }
                }
                if self.config.generali.aggiornamenti { self.campanella(ui) }
                let aiuto = self.t("Cerca");
                let l = ui.available_width().min(170.);
                if l > 60. {
                    let r = ui.add(TextEdit::singleline(&mut self.filtro).hint_text(RichText::new(aiuto).color(c.tenue)).desired_width(l - 22.).margin(Margin::symmetric(11, 9)));
                    // not while choosing the shortcut in Settings
                    if self.premi.is_none() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) { r.request_focus() }
                    if r.changed() { self.pagina = if self.nel_negozio() { Pagina::Negozio } else { Pagina::Casa } }
                }
            });
        });
    }

    fn liste(&mut self, ui: &mut Ui, colonna: bool) -> bool {
        let c = self.col;
        let corpo = if colonna { 17. } else { 24. };
        let mut cambiata = false;
        let m = if colonna { Margin::ZERO } else { Margin::same(4) };
        let f = Frame::new().fill(if colonna { Color32::TRANSPARENT } else { c.tessera }).stroke(if colonna { Stroke::NONE } else { Stroke::new(1., c.linea) }).corner_radius(12).inner_margin(m);
        f.show(ui, |ui| {
            let mut dentro = |ui: &mut Ui| {
                ui.spacing_mut().item_spacing = vec2(4., 4.);
                for (app, n) in [(false, self.t("Mod")), (true, self.t("App"))] {
                    let g = ui.painter().layout_no_wrap(n.into(), punti(corpo), c.t);
                    let (z, r) = ui.allocate_exact_size(if colonna { vec2(50., 30.) } else { vec2(g.size().x + 36., 38.) }, Sense::click());
                    let r = r.on_hover_cursor(CursorIcon::PointingHand);
                    r.widget_info(|| WidgetInfo::selected(Role::Button, true, self.app == app, n));
                    if self.app == app { ui.painter().rect_filled(z, 8., c.scuro); }
                    ui.painter().galley_with_override_text_color(z.center() - g.size() / 2., g, if self.app == app { Color32::WHITE } else if r.hovered() || r.has_focus() { c.t } else { c.tenue });
                    if r.clicked() && self.app != app { self.app = app; cambiata = true; }
                }
            };
            if colonna { ui.vertical(&mut dentro); } else { ui.horizontal(&mut dentro); }
        });
        cambiata
    }

    fn fase(&self, id: &str, s: &StatoMod) -> (&'static str, bool) {
        if let Some((k, a)) = self.di_app(id).filter(|_| s.fase != Fase::Bloccata) { return if s.fase == Fase::Accesa { (if self.scelte_di(id).accesa { self.t("Aperta") } else { self.t("In background") }, false) } else if self.mancano.contains(k) { (if a.da.is_empty() { self.t("Non trovata") } else { self.t("Da scaricare") }, true) } else { (self.t("Chiusa"), false) } }
        let (t, male) = match s.fase { Fase::Spenta if self.si_apre(id) => ("Chiusa", false), Fase::Accesa if self.si_apre(id) => ("Aperta", false), Fase::Spenta => ("Spenta", false), Fase::Avvio => ("Si accende…", false), Fase::Accesa => ("Accesa", false), Fase::Errore => ("Da sistemare", true), Fase::Bloccata => ("Bloccata", true) };
        (self.t(t), male)
    }

    fn casa(&mut self, ui: &mut Ui) {
        let q = self.filtro.trim().to_lowercase();
        if self.lavoro.is_some() || self.esito.is_some() { self.novita(ui) }
        if q.is_empty() { self.liste(ui, false); ui.add_space(4.); }
        let l: Vec<Definizione> = self.installate().into_iter().filter(|d| if q.is_empty() { self.tra_le_app(&d.id) == self.app } else { format!("{} {}", self.tm(d, &d.nome), self.tm(d, &d.descrizione)).to_lowercase().contains(&q) }).collect();
        if l.is_empty() {
            let t = if !q.is_empty() { self.t("Nessun risultato tra le installate.") } else if self.app { self.t("Non hai ancora aggiunto nessuna app.") } else { self.t("Non hai ancora installato nessuna mod.") };
            let (mut va, mut store, mut cerca) = (false, false, false);
            self.pannello(ui, |ui| { self.sotto(ui, t); if q.is_empty() { ui.add_space(8.); ui.horizontal(|ui| { va = ui.add(self.primo(self.t("Aggiungi"))).clicked(); cerca = ui.add(self.secondo(self.t("Cerca nel PC"))).clicked(); store = ui.button(self.t("Visita lo store")).clicked(); }); } });
            if cerca { self.cerca_sul_pc(ui.ctx()) }
            if store { self.apri_negozio(ui.ctx()) }
            if va { self.vai(if self.app { Pagina::Aggiungi } else { Pagina::Installa }) }
            return;
        }
        if self.config.generali.elenco { return self.elenco(ui, &l) }
        let w = ui.available_width();
        let col = ((w + 12.) / STRETTO).floor().max(1.);
        let lato = (w - 12. * (col - 1.)) / col;
        ui.spacing_mut().item_spacing = vec2(12., 12.);
        for (i, g) in l.chunk_by(|a, b| self.si_apre(&a.id) == self.si_apre(&b.id)).map(<[Definizione]>::to_vec).collect::<Vec<_>>().iter().enumerate() {
            if i > 0 { let (z, _) = ui.allocate_exact_size(vec2(w, 2.), Sense::hover()); ui.painter().rect_filled(z, 1., self.col.grigio); }
            for r in g.chunks(col as usize) { let z = ui.horizontal(|ui| for d in r { self.tessera(ui, d, lato) }).response.rect; self.occupa(z, ui.clip_rect()) }
        }
    }
    fn tessera(&mut self, ui: &mut Ui, d: &Definizione, lato: f32) {
        let c = self.col;
        let (z, r) = ui.allocate_exact_size(vec2(lato, ALTO), Sense::click());
        let nome = self.tm(d, &d.nome).to_string();
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, &nome));
        let r = r.on_hover_cursor(CursorIcon::PointingHand);
        self.menu_mod(&r, d);
        let s = self.stato(&d.id);
        let accesa = self.scelte_di(&d.id).accesa;
        let (fase, male) = self.fase(&d.id, &s);
        let p = ui.painter().with_clip_rect(z.intersect(ui.clip_rect()));
        p.rect(z, 16., c.tessera, Stroke::new(1., if male { ERRORE } else if r.has_focus() { c.chiaro } else if r.hovered() { c.grigio } else { c.linea }), StrokeKind::Inside);
        let k = 1. + 0.06 * ui.ctx().animate_bool(r.id.with("su"), r.hovered());
        // mods are all at the same height, with dashes when off; a closed app shows no resource use and has its icon in the centre
        let vuota = self.tra_le_app(&d.id) && s.fase == Fase::Spenta && self.misura(&d.id).is_none();
        self.icona(&p, &d.id, Rect::from_center_size(pos2(z.center().x, z.top() + if vuota { 132. } else { 106. }), vec2(114., 114.) * k), accesa);
        let v = if self.si_apre(&d.id) { self.pulsanti(ui, &d.id, false) } else { vec![] };
        let l: f32 = v.iter().map(|x| x.2 + 6.).sum();
        p.galley(z.min + vec2(14., 12.), p.layout_job(una_riga(&nome, grasso(14.), c.t, lato - 28.)), c.t);
        let g = if vuota { let mut j = una_riga(self.serve(d), mono(13.), c.t, lato - 28.); (j.wrap.max_rows, j.wrap.break_anywhere) = (2, false); p.layout_job(j) } else { stretta(&p, self.serve(d), c.t, lato - 25.) };
        p.galley(z.min + vec2(14., 31.), g, c.t);
        let t = if male { ERRORE } else { c.tenue };
        p.galley(pos2(z.left() + 14., z.bottom() - 33.), p.layout_job(una_riga(fase, mono(13.), t, lato - 28. - if v.is_empty() { 48. } else { l })), t);
        if !vuota {
            let n = self.numeri(&d.id);
            let g: Vec<_> = [self.t("Memoria"), "CPU", "GPU"].into_iter().zip(n).map(|(e, n)| (p.layout_no_wrap(e.into(), mono(12.), c.tenue), p.layout_no_wrap(n, punti(18.), c.t))).collect();
            let lar: Vec<f32> = g.iter().map(|(a, b)| a.size().x.max(b.size().x)).collect();
            let vuoto = (lato - 28. - lar.iter().sum::<f32>()) / 2.;
            let mut x = z.left() + 14.;
            for ((a, b), w) in g.into_iter().zip(lar) { p.galley(pos2(x, z.top() + 162.), a, c.tenue); p.galley(pos2(x, z.top() + 178.), b, c.t); x += w + vuoto; }
        }
        if let Some(g) = self.premi(ui, pos2(z.right() - 6. - l, z.bottom() - 38.), &d.id, &nome, &v) { self.fai(&d.id, g) }
        else if v.is_empty() && self.interruttore(ui, Rect::from_min_size(pos2(z.right() - 54., z.bottom() - 36.), vec2(42., 24.)), accesa, &nome) { self.accendi(&d.id, !accesa) }
        else if r.clicked() { self.vai(Pagina::Voce(d.id.clone())) }
    }
    fn elenco(&mut self, ui: &mut Ui, l: &[Definizione]) {
        let (c, mut va, mut sw, mut gesto) = (self.col, None, None, None);
        let destra = if l.iter().any(|d| self.si_apre(&d.id)) { 150. } else { 80. };
        self.pannello(ui, |ui| {
            let w = ui.available_width();
            let x = [w - destra - 180., w - destra - 90., w - destra];
            let riga = |ui: &mut Ui, h: f32| { let (z, r) = ui.allocate_exact_size(vec2(w, h), Sense::click()); (z, r) };
            ui.spacing_mut().item_spacing.y = 0.;
            let (z, _) = riga(ui, 26.);
            ui.painter().text(z.left_top(), Align2::LEFT_TOP, self.t("Nome"), mono(13.), c.tenue);
            for (x, t) in x.into_iter().zip([self.t("Memoria"), "CPU", "GPU"]) { ui.painter().text(z.min + vec2(x, 0.), Align2::RIGHT_TOP, t, mono(13.), c.tenue); }
            for (i, d) in l.iter().enumerate() {
                if i > 0 && self.si_apre(&l[i - 1].id) != self.si_apre(&d.id) { riga(ui, 24.); }
                let (z, r) = riga(ui, 64.);
                let nome = self.tm(d, &d.nome);
                r.widget_info(|| WidgetInfo::labeled(Role::Button, true, nome));
                self.menu_mod(&r, d);
                let accesa = self.scelte_di(&d.id).accesa;
                let p = ui.painter();
                p.hline(z.x_range(), z.top(), Stroke::new(1., c.linea));
                self.icona(p, &d.id, Rect::from_min_size(z.min + vec2(0., 6.), vec2(52., 52.)), accesa);
                p.text(pos2(z.left() + 66., z.center().y - 9.), Align2::LEFT_CENTER, nome, grasso(14.), if r.hovered() || r.has_focus() { c.chiaro } else { c.t });
                p.galley(pos2(z.left() + 66., z.center().y + 2.), p.layout_job(una_riga(self.serve(d), mono(13.), c.tenue, x[0] - 146.)), c.tenue);
                for (x, t) in x.into_iter().zip(self.numeri(&d.id)) { p.text(pos2(z.left() + x, z.center().y), Align2::RIGHT_CENTER, t, mono(14.), c.t); }
                let v = if self.si_apre(&d.id) { self.pulsanti(ui, &d.id, false) } else { vec![] };
                let l: f32 = v.iter().map(|x| x.2 + 6.).sum();
                if let Some(g) = self.premi(ui, pos2(z.right() + 6. - l, z.center().y - 14.), &d.id, nome, &v) { gesto = Some((d.id.clone(), g)) }
                else if v.is_empty() && self.interruttore(ui, Rect::from_min_size(pos2(z.right() - 42., z.center().y - 12.), vec2(42., 24.)), accesa, nome) { sw = Some((d.id.clone(), !accesa)) }
                else if r.on_hover_cursor(CursorIcon::PointingHand).clicked() { va = Some(d.id.clone()) }
            }
            let (z, _) = riga(ui, 40.);
            ui.painter().hline(z.x_range(), z.top(), Stroke::new(1., c.linea));
            let m: Vec<_> = l.iter().filter_map(|d| self.misura(&d.id)).collect();
            let tot = [format!("{:.0} MB", m.iter().fold(0., |t, m| t + m.mb)), format!("{:.1}%", m.iter().fold(0., |t, m| t + m.cpu)), format!("{:.0}%", m.iter().fold(0., |t, m| t + m.gpu))];
            ui.painter().text(z.left_center() + vec2(0., 4.), Align2::LEFT_CENTER, self.t("Totale"), punti(22.), c.t);
            for (x, t) in x.into_iter().zip(tot) { ui.painter().text(pos2(z.left() + x, z.center().y + 4.), Align2::RIGHT_CENTER, if self.config.generali.lingua == "it" { t.replace('.', ",") } else { t }, punti(20.), c.t); }
        });
        if let Some((id, g)) = gesto { self.fai(&id, g) } else if let Some((id, si)) = sw { self.accendi(&id, si) } else if let Some(id) = va { self.vai(Pagina::Voce(id)) }
    }

    /// What can be closed now, among those with "Open", also in the background, or turned off, among those with a switch. Those to keep always open would start again.
    fn tutte(&self, app: bool) -> Vec<String> {
        self.installate().into_iter().map(|d| d.id).filter(|id| self.si_apre(id) == app && if is_app(id) { self.aperta(id).is_some() && !self.come_mod(id).is_some_and(|c| c.sempre) } else { self.scelte_di(id).accesa }).collect()
    }
    fn ferma_tutte(&mut self, ctx: &Context, app: bool) {
        for id in self.tutte(app) {
            let Some(x) = self.di_app(&id).map(|(k, a)| app::prefisso(&self.dati, k, a)) else { self.accendi(&id, false); continue };
            let (t, c) = (self.tx.clone(), ctx.clone());
            std::thread::spawn(move || if !app::ferma(&x) { let _ = t.send(Arrivo::NonChiusa); c.request_repaint(); });
        }
    }
    /// Two small buttons at the right end of `z`: the one under the mouse widens and says what it does. Returns where they start, and the one pressed.
    fn ferma(&self, ui: &mut Ui, z: Rect) -> (f32, Option<bool>) {
        let (c, chi) = (self.col, Id::unique("ferma"));
        let aperto = ui.ctx().data(|d| d.get_temp::<Option<bool>>(chi)).flatten();
        let voci = [(false, "spegni", self.t("Spegni tutte le mod")), (true, "chiudi", self.t("Chiudi tutte le app"))];
        // equally wide: going from one to the other, the mouse stays on it
        let largo = voci.iter().map(|v| ui.painter().layout_no_wrap(v.2.into(), grasso(13.), c.t).size().x).fold(0., f32::max) + 40.;
        let (mut x, mut sopra, mut fuoco, mut premuto) = (z.right() - 4., None, None, None);
        for (app, segno, testo) in voci {
            let l = 28. + (largo - 28.) * ui.ctx().animate_bool_with_time(chi.with(app), aperto == Some(app), 0.15);
            let b = Rect::from_min_max(pos2(x - l, z.center().y - 14.), pos2(x, z.center().y + 14.));
            x = b.left() - 6.;
            let serve = !self.tutte(app).is_empty();
            let r = ui.interact(b, chi.with((app, "b")), Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, serve, testo));
            if r.hovered() { sopra = Some(app) }
            if r.has_focus() { fuoco = Some(app) }
            let t = if serve { c.t } else { c.tenue };
            let p = ui.painter().with_clip_rect(b.intersect(ui.clip_rect()));
            p.rect(b, 8., c.fondo, Stroke::new(1., if r.has_focus() { c.chiaro } else if r.hovered() { c.tenue } else { c.linea }), StrokeKind::Inside);
            p.image(self.simboli[segno].id(), Rect::from_center_size(pos2(b.left() + 14., b.center().y), vec2(16., 16.)), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), t);
            if l > 29. { p.text(pos2(b.left() + 30., b.center().y), Align2::LEFT_CENTER, testo, grasso(13.), t); }
            if serve && r.on_hover_cursor(CursorIcon::PointingHand).clicked() { premuto = Some(app) }
        }
        let ora = sopra.or(fuoco);
        if ora != aperto { ui.ctx().data_mut(|d| d.insert_temp(chi, ora)); ui.ctx().request_repaint() }
        (x, premuto)
    }

    /// What RustyHub uses: core, window and mods that are on. Apps are separate programs.
    fn totale(&mut self, ui: &mut Ui) {
        let c = self.col;
        let m = self.misure.lock().unwrap().pid.values().flatten().fold(usage::Misura::default(), |t, m| usage::Misura { mb: t.mb + m.mb, cpu: t.cpu + m.cpu, gpu: t.gpu + m.gpu });
        let (z, _) = ui.allocate_exact_size(vec2(ui.available_width() - 6., 36.), Sense::hover());
        ui.painter().rect(z, 10., c.tessera, Stroke::new(1., c.linea), StrokeKind::Inside);
        let (x, premuto) = self.ferma(ui, z);
        let p = ui.painter();
        // in a narrow window the numbers matter more
        let inizio = if z.width() < 560. { z.left() - 60. } else { p.text(z.left_center() + vec2(14., 0.), Align2::LEFT_CENTER, self.t("Totale RustyHub"), grasso(13.), c.t).right() };
        let mut x = x - 8.;
        for (e, n) in [self.t("Memoria"), "CPU", "GPU"].into_iter().zip(self.scritti(m)).rev() {
            if x - inizio < 150. { break } // a narrow window, with a button open
            x = p.text(pos2(x, z.center().y), Align2::RIGHT_CENTER, n, punti(18.), c.t).left() - 8.;
            x = p.text(pos2(x, z.center().y), Align2::RIGHT_CENTER, e, mono(12.), c.tenue).left() - 24.;
        }
        if let Some(app) = premuto { self.ferma_tutte(ui.ctx(), app) }
    }

    fn voce(&mut self, ui: &mut Ui, id: &str) {
        let Some(d) = self.installate().into_iter().find(|d| d.id == id) else { return self.vai(Pagina::Casa) };
        let c = self.col;
        self.app = self.tra_le_app(id);
        let stretta = ui.available_width() < 620.;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.;
            if !stretta {
                Frame::new().fill(c.tessera).stroke(Stroke::new(1., c.linea)).corner_radius(16).inner_margin(6).show(ui, |ui| { ui.vertical(|ui| {
                    ui.set_width(50.); ui.spacing_mut().item_spacing.y = 4.;
                    if self.liste(ui, true) { self.vai(Pagina::Casa); }
                    let app = self.app;
                    let mut prima = None;
                    for x in self.installate() {
                        if self.tra_le_app(&x.id) != app { continue }
                        if prima.replace(self.si_apre(&x.id)).is_some_and(|p| p != self.si_apre(&x.id)) { let (z, _) = ui.allocate_exact_size(vec2(50., 9.), Sense::hover()); ui.painter().hline(z.x_range(), z.center().y, Stroke::new(1., c.grigio)); }
                        let (z, r) = ui.allocate_exact_size(vec2(50., 50.), Sense::click());
                        let r = r.on_hover_text(self.tm(&x, &x.nome)).on_hover_cursor(CursorIcon::PointingHand);
                        self.menu_mod(&r, &x);
                        let qui = x.id == d.id;
                        if qui || r.hovered() || r.has_focus() { ui.painter().rect(z, 11., if qui { c.fondo } else { c.linea }, Stroke::new(1., if qui { c.principale } else { c.linea }), StrokeKind::Inside); }
                        self.icona(ui.painter(), &x.id, z.shrink(4.), self.scelte_di(&x.id).accesa);
                        if r.clicked() { self.vai(Pagina::Voce(x.id.clone())) }
                    }
                }) });
            }
            ui.vertical(|ui| { self.scheda(ui, &d, stretta); if is_app(id) { self.novita(ui); self.impostazioni_app(ui, id) } else { self.impostazioni_di(ui, &d) } });
        });
    }
    fn scheda(&mut self, ui: &mut Ui, d: &Definizione, stretta: bool) {
        let c = self.col;
        let s = self.stato(&d.id);
        let accesa = self.scelte_di(&d.id).accesa;
        let (fase, male) = self.fase(&d.id, &s);
        if male && !s.testo.is_empty() {
            let mut riavvia = false;
            Frame::new().fill(c.tessera).stroke(Stroke::new(1., ERRORE)).corner_radius(16).inner_margin(Margin::symmetric(18, 12)).show(ui, |ui| ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if s.fase == Fase::Bloccata { riavvia = ui.button(self.t("Riavvia")).clicked(); }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(self.tm(d, &s.testo)).wrap()));
                });
            }));
            ui.add_space(8.);
            if riavvia { self.accendi(&d.id, true) }
        }
        let (mut premuto, mut gesto) = (false, None);
        self.pannello(ui, |ui| ui.horizontal(|ui| {
            let lato = if stretta { 110. } else { (ui.available_width() * 0.32).clamp(150., 250.) };
            let (z, _) = ui.allocate_exact_size(vec2(lato, lato), Sense::hover());
            self.icona(ui.painter(), &d.id, z, accesa);
            ui.add_space(if stretta { 4. } else { 20. });
            ui.vertical(|ui| {
                self.titolo(ui, self.tm(d, &d.nome));
                self.sotto(ui, self.tm(d, &d.descrizione));
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    if self.si_apre(&d.id) {
                        let v = self.pulsanti(ui, &d.id, true);
                        let (_, z) = ui.allocate_space(vec2(v.iter().map(|x| x.2 + 6.).sum(), 28.));
                        gesto = self.premi(ui, z.min, &d.id, self.tm(d, &d.nome), &v);
                    } else { let (_, z) = ui.allocate_space(vec2(42., 28.)); premuto = self.interruttore(ui, Rect::from_center_size(z.center(), vec2(42., 24.)), accesa, self.tm(d, &d.nome)); }
                    ui.add_space(4.);
                    ui.spacing_mut().item_spacing.x = 7.;
                    self.sotto(ui, &format!("{}:", self.t("Stato")));
                    ui.label(RichText::new(fase).color(if male { ERRORE } else if s.fase == Fase::Accesa && accesa { VERDE } else { c.t })); });
                ui.add_space(14.);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 30.;
                    for (e, n) in [self.t("Memoria"), "CPU", "GPU"].into_iter().zip(self.numeri(&d.id)) {
                        ui.vertical(|ui| { ui.spacing_mut().item_spacing.y = 0.; ui.label(RichText::new(e).size(13.).color(c.tenue)); ui.label(RichText::new(n).font(punti(32.))); });
                    }
                    self.onda(ui, &d.id);
                });
            });
        }));
        if premuto { self.accendi(&d.id, !accesa) }
        if let Some(g) = gesto {
            // from here "Download" asks GitHub right away
            let manca = self.di_app(&d.id).filter(|(k, a)| g == Gesto::Apri && self.mancano.contains(*k) && !a.da.is_empty()).map(|(k, a)| (k.to_string(), a.da.clone()));
            if let Some((k, da)) = manca { self.controlla(ui.ctx(), da, Some(k)) } else if g == Gesto::Aggiorna { if let Some(k) = d.id.strip_prefix("app:") { self.aggiorna(ui.ctx(), k, None) } } else { self.fai(&d.id, g) }
        }
    }
    /// CPU over the last minute: columns of dots, peaks in the main colour.
    fn onda(&self, ui: &mut Ui, id: &str) {
        let (z, r) = ui.allocate_exact_size(vec2(150., 52.), Sense::hover());
        r.on_hover_text(self.t("CPU nell’ultimo minuto"));
        let vuota = VecDeque::new();
        let s = self.storia.get(id).unwrap_or(&vuota);
        let max = s.iter().copied().fold(1f32, f32::max);
        for i in 0..20 {
            let v = (i + s.len()).checked_sub(20).map_or(0., |k| s[k]);
            let n = if v > 0. { 1 + (v / max * 5.9) as usize } else { 0 };
            for j in 0..7 {
                let p = pos2(z.left() + 4. + i as f32 * 7.4, z.bottom() - 4. - j as f32 * 7.2);
                ui.painter().circle_filled(p, 2.2, if j >= n { self.col.linea } else if n > 4 { self.col.principale } else { self.col.tenue });
            }
        }
    }
    fn impostazioni_di(&mut self, ui: &mut Ui, d: &Definizione) {
        let v = d.valori(&self.scelte_di(&d.id).valori);
        let mut nuovo: Option<(String, Value)> = None;
        self.pannello_mut(ui, |io, ui| {
            io.capitolo(ui, io.t("Impostazioni"));
            if d.impostazioni.is_empty() { io.sotto(ui, io.t("Questa mod non ha impostazioni.")) }
            for (i, f) in d.impostazioni.iter().filter(|f| f.tipo != Tipo::Elenco).enumerate() {
                let (nome, nota) = (io.tm(d, &f.nome).to_string(), io.tm(d, &f.descrizione).to_string());
                let mut bozza = io.bozze.remove(&(d.id.clone(), f.chiave.clone()));
                if let Some(x) = io.riga(ui, i == 0, &nome, &nota, |ui| io.campo(ui, d, f, &v, &nome, &mut bozza)) { nuovo = Some((f.chiave.clone(), x)) }
                if let Some(b) = bozza { io.bozze.insert((d.id.clone(), f.chiave.clone()), b); }
            }
        });
        for f in d.impostazioni.iter().filter(|f| f.tipo == Tipo::Elenco) { if let Some(x) = self.pannello(ui, |ui| self.elenco_voci(ui, d, f, &v[&f.chiave])) { nuovo = Some((f.chiave.clone(), x)) } }
        if let Some((k, x)) = nuovo { self.imposta(&d.id, &k, x) }
    }
    /// Items to turn on, sort, add and remove. Returns the new list, if it changed.
    fn elenco_voci(&self, ui: &mut Ui, d: &Definizione, f: &Campo, v: &Value) -> Option<Value> {
        let mut e = f.elenco(v);
        let prima = e.clone();
        self.capitolo(ui, self.tm(d, &f.nome));
        if !f.descrizione.is_empty() { self.sotto(ui, self.tm(d, &f.descrizione)); ui.add_space(6.); }
        let (mut scambia, mut togli) = (None, None);
        for i in 0..e.len() {
            let p = f.percorso_di(&e[i]).to_string();
            let nome = match f.fissa(&e[i]) {
                Some(x) => self.tm(d, &x.nome).to_string(),
                None => { let q = std::path::Path::new(&p); if f.aggiungi == "file" { q.file_stem() } else { q.file_name() }.map_or(p.clone(), |x| x.to_string_lossy().into()) }
            };
            let acceso = e[i].get("on").and_then(Value::as_bool);
            let cambia = self.riga(ui, i == 0, &nome, if p == nome { "" } else { &p }, |ui| {
                let s = acceso.is_some_and(|si| self.sw(ui, si, &nome));
                if self.tastino(ui, "giù", i + 1 < prima.len(), &format!("{} {nome}", self.t("Sposta dopo"))) { scambia = Some((i, i + 1)) }
                if self.tastino(ui, "su", i > 0, &format!("{} {nome}", self.t("Sposta prima"))) { scambia = Some((i, i - 1)) }
                if !p.is_empty() && self.tastino(ui, "x", true, &format!("{} {nome}", self.t("Togli"))) { togli = Some(i) }
                s
            });
            if cambia { e[i].insert("on".into(), (!acceso.unwrap()).into()); }
        }
        if let Some((a, b)) = scambia { e.swap(a, b) }
        if let Some(i) = togli { e.remove(i); }
        if !f.aggiungi.is_empty() {
            ui.add_space(8.);
            if ui.button(self.tm(d, &f.pulsante)).clicked() { self.scegli_file(ui.ctx(), Scelto::Voce(d.id.clone(), f.chiave.clone()), f.aggiungi != "file", &f.filtri) }
        }
        (e != prima).then(|| e.into_iter().map(Value::Object).collect())
    }
    /// Small button with an arrow or a cross.
    fn tastino(&self, ui: &mut Ui, segno: &str, attivo: bool, aiuto: &str) -> bool {
        let c = self.col;
        let (z, r) = ui.allocate_exact_size(vec2(26., 26.), if attivo { Sense::click() } else { Sense::hover() });
        r.widget_info(|| WidgetInfo::labeled(Role::Button, attivo, aiuto));
        if attivo && (r.hovered() || r.has_focus()) { ui.painter().rect(z, 7., c.fondo, Stroke::new(1., c.tenue), StrokeKind::Inside); }
        let (o, t) = (z.center(), Stroke::new(1.8, if attivo { c.t } else { c.linea }));
        match segno {
            "x" => for k in [1., -1.] { ui.painter().line_segment([o - vec2(4., 4. * k), o + vec2(4., 4. * k)], t); },
            "cestino" => { ui.painter().image(self.simboli["cestino"].id(), Rect::from_center_size(o, vec2(16., 16.)), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), if attivo { c.t } else { c.tenue.gamma_multiply(0.5) }); }
            _ => { let k = if segno == "su" { 1. } else { -1. }; ui.painter().line(vec![o + vec2(-5., 2.5 * k), o + vec2(0., -2.5 * k), o + vec2(5., 2.5 * k)], t); }
        }
        if !attivo { return false }
        r.on_hover_text(aiuto).on_hover_cursor(CursorIcon::PointingHand).clicked()
    }
    fn pannello_mut<R>(&mut self, ui: &mut Ui, f: impl FnOnce(&mut Self, &mut Ui) -> R) -> R {
        let r = Frame::new().fill(self.col.tessera).stroke(Stroke::new(1., self.col.linea)).corner_radius(16).inner_margin(Margin::symmetric(28, 24)).show(ui, |ui| { ui.set_width(ui.available_width()); f(self, ui) }).inner;
        ui.add_space(8.);
        r
    }
    /// The control of a setting. Returns the new value, if it changed.
    fn campo(&self, ui: &mut Ui, d: &Definizione, f: &Campo, v: &Valori, nome: &str, bozza: &mut Option<String>) -> Option<Value> {
        let valore = v.get(&f.chiave).cloned().unwrap_or_default();
        let testo = valore.as_str().unwrap_or_default().to_string();
        match f.tipo {
            Tipo::Interruttore => { let si = valore.as_bool().unwrap_or(false); self.sw(ui, si, nome).then_some((!si).into()) }
            Tipo::Testo => {
                let mut b = bozza.take().unwrap_or_else(|| testo.clone());
                let r = ui.add(TextEdit::singleline(&mut b).desired_width(240.).margin(Margin::symmetric(11, 9)));
                if r.lost_focus() && b != testo { return Some(b.into()) }
                if r.has_focus() { *bozza = Some(b) }
                None
            }
            Tipo::Scelta => {
                let mut n = None;
                ComboBox::from_id_salt((&d.id, &f.chiave)).selected_text(self.tm(d, &testo)).show_ui(ui, |ui| for o in &f.opzioni { if ui.selectable_label(*o == testo, self.tm(d, o)).clicked() { n = Some(o.clone().into()) } });
                n
            }
            Tipo::Numero => {
                let ora = valore.as_f64().unwrap_or(f.min);
                let mut n = bozza.take().and_then(|b| b.parse().ok()).unwrap_or(ora);
                ui.spacing_mut().slider_width = 180.;
                ui.visuals_mut().selection.bg_fill = self.col.principale;
                let r = ui.add(Slider::new(&mut n, f.min..=f.max).step_by(if f.passo > 0. { f.passo } else { 1. }).max_decimals(if f.passo.fract() == 0. { 0 } else { 2 }).suffix(&f.unita).trailing_fill(true).update_while_editing(false));
                r.widget_info(|| WidgetInfo::slider(true, n, nome));
                if r.dragged() { *bozza = Some(n.to_string()); return None } // applied when it's released
                (n != ora).then(|| if n.fract() == 0. { (n as i64).into() } else { n.into() })
            }
            Tipo::Elenco => None, // has a box of its own
            Tipo::File | Tipo::Cartella => {
                let cartella = f.tipo == Tipo::Cartella;
                if ui.button(self.t("Scegli…")).clicked() { self.scegli_file(ui.ctx(), Scelto::Campo(d.id.clone(), f.chiave.clone()), cartella, &f.filtri) }
                let togli = cartella && !testo.is_empty() && ui.button(self.t("Automatico")).clicked();
                let corto = std::path::Path::new(&testo).file_name().map_or(String::new(), |x| x.to_string_lossy().into());
                let vuoto = if cartella { self.t("Automatico") } else { self.t("Nessuno scelto") };
                let l = ui.available_width();
                ui.allocate_ui_with_layout(vec2(l, 24.), Layout::right_to_left(Align::Center), |ui| {
                    let r = ui.add(Label::new(RichText::new(if corto.is_empty() { vuoto } else { &corto }).color(self.col.tenue)).truncate());
                    if !testo.is_empty() { r.on_hover_text(&testo); }
                });
                togli.then(|| "".into())
            }
            Tipo::Azione => {
                let on = self.stato(&d.id).fase == Fase::Accesa;
                if ui.add_enabled(on, Button::new(self.tm(d, &f.pulsante))).clicked() { invia(DaFinestra::Azione { id: d.id.clone(), nome: f.chiave.clone() }) }
                None
            }
        }
    }

    fn installa(&mut self, ui: &mut Ui) {
        let prima = !self.config.generali.configurato;
        let mut scelte = self.scelte.take().unwrap_or_else(|| self.moduli.iter().filter(|d| prima || self.scelte_di(&d.id).installata).map(|d| d.id.clone()).collect());
        let (mut fatto, mut annulla, mut creo) = (false, false, self.creo);
        self.pannello(ui, |ui| {
            self.titolo(ui, if prima { self.t("Cosa vuoi installare?") } else { self.t("Aggiungi") });
            self.sotto(ui, if prima { self.t("Scegli da dove partire. Potrai cambiare idea dalle impostazioni.") } else { self.t("Togli la spunta a ciò che non ti serve. Le sue impostazioni restano salvate.") });
            ui.add_space(14.);
            for (app, t) in [(false, "Tue mod"), (true, "App")] {
                if !self.moduli.iter().any(|d| d.app == app) { continue }
                self.capitolo(ui, self.t(t));
                ui.add_space(6.);
                for d in self.moduli.iter().filter(|d| d.app == app) {
                    let si = scelte.contains(&d.id);
                    let r = self.scelta(ui, &d.id, self.tm(d, &d.nome), self.tm(d, &d.descrizione), si, true);
                    self.menu_mod(&r, d);
                    if r.clicked() { if si { scelte.remove(&d.id); } else { scelte.insert(d.id.clone()); } }
                }
                ui.add_space(14.);
            }
            self.capitolo(ui, self.t("Obbligatorie"));
            self.sotto(ui, self.t("Servono a far funzionare quello che hai scelto."));
            ui.add_space(6.);
            self.scelta(ui, "hub", "RustyHub", self.t("Accende, spegne e sorveglia tutto il resto."), true, false);
            if self.moduli.iter().any(|d| scelte.contains(&d.id) && d.richiede.iter().any(|r| r == "ponte")) { self.scelta(ui, "ponte", self.t("Ponte Obsidian"), self.t("Fa parlare il Blocco timer con il tuo vault."), true, false); }
            if self.strumenti.is_some_and(|s| s != (true, true)) {
                ui.add_space(12.);
                self.capitolo(ui, self.t("Facoltativo"));
                if self.scelta(ui, "vuota", self.t("Strumenti per creare mod"), self.t("Rust e gli strumenti di Microsoft, alcuni GB. Per usare le mod non servono."), creo, true).clicked() { creo = !creo }
            }
            ui.add_space(12.);
            ui.horizontal(|ui| {
                ui.label(if scelte.len() == 1 { self.t("1 scelta").to_string() } else { format!("{} {}", scelte.len(), self.t("scelte")) });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    fatto = ui.add_enabled(self.collegata, self.primo(if prima { self.t("Installa") } else { self.t("Applica") })).clicked();
                    if !prima { annulla = ui.button(self.t("Annulla")).clicked(); }
                });
            });
        });
        if fatto {
            self.config.generali.configurato = true;
            for d in &self.moduli { let si = scelte.contains(&d.id); let s = self.config.moduli.entry(d.id.clone()).or_default(); if si != s.installata { s.installata = si; s.accesa = si; } }
            invia(DaFinestra::Installa { id: scelte.into_iter().collect() });
            self.vai(Pagina::Casa);
            if std::mem::take(&mut creo) { self.vai(Pagina::Aggiungi); self.installa_strumenti(ui.ctx()) }
        } else if annulla { self.apri_officina(ui.ctx()) } else { self.scelte = Some(scelte) }
        self.creo = creo && !annulla;
    }
    /// Right-click on a mod: the folder it's in.
    fn menu_mod(&self, r: &Response, d: &Definizione) {
        if !is_app(&d.id) && menu_uno(r, self.t("Apri la cartella")) { apri_cartella(d.cartella.clone()) }
    }
    fn scelta(&self, ui: &mut Ui, id: &str, nome: &str, nota: &str, si: bool, attiva: bool) -> Response {
        let c = self.col;
        let (z, r) = ui.allocate_exact_size(vec2(ui.available_width(), 84.), if attiva { Sense::click() } else { Sense::hover() });
        r.widget_info(|| WidgetInfo::selected(Role::CheckBox, attiva, si, nome));
        let p = ui.painter();
        p.rect(z, 14., c.fondo, Stroke::new(1., if r.has_focus() { c.chiaro } else if si { c.principale } else if r.hovered() { c.grigio } else { c.linea }), StrokeKind::Inside);
        self.icona(p, id, Rect::from_min_size(z.min + vec2(8., 7.), vec2(70., 70.)), si);
        p.text(z.min + vec2(94., 24.), Align2::LEFT_TOP, nome, grasso(14.), c.t);
        p.galley(z.min + vec2(94., 44.), p.layout_job(una_riga(nota, mono(13.), c.tenue, z.width() - 150.)), c.tenue);
        self.spunta(p, pos2(z.right() - 28., z.center().y), si, attiva);
        if attiva { r.on_hover_cursor(CursorIcon::PointingHand) } else { r }
    }
    fn spunta(&self, p: &Painter, o: Pos2, si: bool, attiva: bool) {
        let c = self.col;
        let q = Rect::from_center_size(o, vec2(20., 20.));
        p.rect(q, 4., if si { if attiva { c.principale } else { c.grigio } } else { c.fondo }, Stroke::new(1., if si && attiva { c.principale } else { c.grigio }), StrokeKind::Inside);
        if si { p.line(vec![q.min + vec2(5., 10.), q.min + vec2(9., 14.), q.min + vec2(15., 6.)], Stroke::new(2., Color32::WHITE)); }
    }

    fn aggiungi(&mut self, ui: &mut Ui) {
        let (mut rileggi, mut cerca, mut strumenti, mut catalogo, mut agente, mut nuova) = (false, None, false, false, false, false);
        let mut link = std::mem::take(&mut self.link);
        self.pannello(ui, |ui| {
            self.titolo(ui, self.t("Aggiungi"));
            self.sotto(ui, self.t("Mod e app sono programmi veri e possono fare tutto ciò che puoi fare tu. Aggiungi solo quelle di cui ti fidi."));
            ui.add_space(10.);
            self.riga(ui, false, self.t("Da Rustyard"), self.t("Il catalogo di programmi in Rust"), |ui| if ui.button(self.t("Apri il catalogo")).clicked() { catalogo = true });
            self.riga(ui, false, self.t("Una mod che hai già"), self.t("Metti la sua cartella qui dentro, poi premi Rileggi"), |ui| {
                rileggi = ui.button(self.t("Rileggi")).clicked();
                if ui.button(self.t("Apri la cartella")).clicked() { apri_cartella(self.dati.join("mod")) }
            });
            self.riga(ui, false, self.t("Da un link"), self.t("Pagina GitHub del progetto"), |ui| {
                let si = ui.add_enabled(self.lavoro.is_none(), Button::new(self.t("Controlla"))).clicked();
                let r = ui.add(TextEdit::singleline(&mut link).hint_text(RichText::new(self.t("github.com/autore/progetto")).color(self.col.tenue)).desired_width((ui.available_width() - 24.).min(270.)).margin(Margin::symmetric(11, 9)));
                if si || r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { cerca = Some(link.clone()) }
            });
            self.riga(ui, false, self.t("Dal computer"), self.t("Un file .exe, .msi o .zip, oppure trascinalo nella finestra"), |ui| if ui.button(self.t("Scegli un file")).clicked() { self.scegli_file(ui.ctx(), Scelto::Programma, false, &["exe", "msi", "zip"].map(String::from)) });
        });
        self.link = link;
        self.novita(ui);
        self.pannello(ui, |ui| {
            self.capitolo(ui, self.t("App consigliate"));
            for (i, (repo, it, en, _)) in app::CONSIGLIATE.into_iter().enumerate() {
                let c_e = self.config.app.values().any(|a| a.da == repo || a.notizie.progetto == repo);
                self.riga(ui, i == 0, repo.split('/').nth(1).unwrap(), if self.config.generali.lingua == "en" { en } else { it }, |ui| if ui.add_enabled(!c_e && self.lavoro.is_none(), Button::new(if c_e { self.t("Già aggiunta") } else { self.t("Controlla") })).clicked() { cerca = Some(repo.into()) });
            }
        });
        if let Some(l) = cerca { match app::progetto(&l) { Some(p) => self.controlla(ui.ctx(), p, None), None => self.esito = Some((true, "Questo non è il link di un progetto GitHub.".into())) } }
        if rileggi { self.rileggi(ui.ctx()); match definition::sbagliata(&self.dati) { Some(e) => self.esito = Some((true, e)), None => self.vai(Pagina::Installa) } }
        self.pannello(ui, |ui| {
            ui.horizontal(|ui| {
                self.capitolo(ui, self.t("Crea una mod"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| { agente = ui.button(self.t("Chiedi al tuo agente")).clicked(); nuova = ui.add(self.secondo(self.t("Crea"))).clicked(); });
            });
            self.sotto(ui, self.t("Una mod è una cartella con un programma, un’immagine e il file mod.toml. RustyHub ne ricava il blocchetto e la pagina delle impostazioni."));
            ui.add_space(8.);
            if let Some(s) = self.strumenti {
                let nota = match s { (true, true) => self.t("Rust e gli strumenti di Microsoft ci sono già"), (true, _) => self.t("Rust c’è già, mancano gli strumenti di Microsoft: alcuni GB"), _ => self.t("Rust da rust-lang.org, 12 MB, più gli strumenti di Microsoft: alcuni GB") };
                self.riga(ui, false, self.t("Strumenti per creare mod"), nota, |ui| if s != (true, true) { strumenti = ui.add_enabled(self.lavoro.is_none(), Button::new(self.t("Installa"))).clicked() });
            }
            Frame::new().fill(self.col.fondo).corner_radius(10).inner_margin(16).show(ui, |ui| { ui.set_width(ui.available_width()); ui.add(Label::new(ESEMPIO.trim_end()).selectable(true)) });
        });
        if strumenti { self.chiedo_strumenti = true }
        if catalogo { self.apri_negozio(ui.ctx()) }
        if agente { self.chiedo_agente = true }
        if nuova { self.nuova = Some(Default::default()) }
    }

    /// The sidebar of Settings: symbols only, and with the mouse or the keyboard on it the names too. It opens over the page, which stays still.
    fn rotaia(&mut self, ctx: &Context, su: Pos2) {
        let (c, id) = (self.col, Id::unique("rotaia"));
        let (strato, alta) = (LayerId::new(Order::Middle, id), SEZIONI.len() as f32 * 44. + 12.);
        let nomi = SEZIONI.map(|(_, _, n)| ctx.fonts_mut(|f| f.layout_no_wrap(self.t(n).into(), mono(14.), c.t)));
        let larga = nomi.iter().map(|g| g.size().x).fold(0., f32::max) + 78.;
        let era = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        let z = Rect::from_min_size(su, vec2(if era { larga } else { ROTAIA }, alta));
        let sopra = ctx.pointer_hover_pos().is_some_and(|p| z.contains(p) && ctx.layer_id_at(p) == Some(strato));
        let fuoco = ctx.memory(|m| SEZIONI.iter().any(|s| m.has_focus(id.with(s.2))));
        let aperta = sopra || fuoco;
        ctx.data_mut(|d| d.insert_temp(id, aperta));
        let k = ctx.animate_bool_with_time(id.with("apre"), aperta, 0.13);
        let mut scelta = None;
        Area::new(id).order(Order::Middle).fixed_pos(su).constrain(false).show(ctx, |ui| {
            let (z, _) = ui.allocate_exact_size(vec2(lerp(ROTAIA..=larga, k), alta), Sense::hover());
            ui.painter().rect(z, 16., c.tessera, Stroke::new(1., if k > 0. { c.linea.lerp_to_gamma(c.grigio, k) } else { c.linea }), StrokeKind::Inside);
            for (i, (s, icona, nome)) in SEZIONI.into_iter().enumerate() {
                let b = Rect::from_min_size(z.min + vec2(8., 8. + 44. * i as f32), vec2(z.width() - 16., 40.));
                let (r, qui) = (ui.interact(b, id.with(nome), Sense::click()).on_hover_cursor(CursorIcon::PointingHand), s == self.sezione);
                r.widget_info(|| WidgetInfo::selected(Role::Button, true, qui, self.t(nome)));
                let forte = r.hovered() || r.has_focus();
                if qui || forte { ui.painter().rect(b, 9., if qui { c.scuro } else { c.fondo }, Stroke::new(1., if r.has_focus() { c.chiaro } else if qui { c.principale } else { c.linea }), StrokeKind::Inside); }
                let tinta = if qui || forte { c.t } else { c.tenue };
                let o = pos2(b.left() + 20., b.center().y);
                ui.painter().image(self.simboli[icona].id(), Rect::from_center_size(o, vec2(19., 19.)), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), tinta);
                if k > 0. { let g = nomi[i].clone(); ui.painter().with_clip_rect(b).galley_with_override_text_color(pos2(b.left() + 44., o.y - g.size().y / 2.), g, tinta.gamma_multiply(k)); }
                // a new version is waiting here
                if s == Sezione::Aggiornamenti && self.hub.is_some() { ui.painter().circle(o + vec2(9., -9.), 4., c.principale, Stroke::new(2., c.tessera)); }
                if r.clicked() { scelta = Some(s); r.surrender_focus() }
            }
        });
        if let Some(s) = scelta && s != self.sezione {
            self.sezione = s; self.premi = None; self.esito = None;
            if self.fresco == import::Fresco::Confermi { self.fresco = import::Fresco::No }
        }
    }
    /// A small heading that opens and closes what's under it. True if pressed.
    fn tendina(&self, ui: &mut Ui, aperta: bool, nome: &str) -> bool {
        let c = self.col;
        let g = ui.painter().layout_no_wrap(nome.into(), mono(12.5), c.tenue);
        let (z, r) = ui.allocate_exact_size(vec2(g.size().x + 24., 24.), Sense::click());
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, aperta, nome));
        let tinta = if r.hovered() || r.has_focus() { c.t } else { c.tenue };
        let (o, k) = (pos2(z.left() + 6., z.center().y), ui.ctx().animate_bool(r.id, aperta) * std::f32::consts::FRAC_PI_2);
        let gira = emath::Rot2::from_angle(k);
        ui.painter().line([vec2(-2., -4.), vec2(2., 0.), vec2(-2., 4.)].map(|v| o + gira * v).to_vec(), Stroke::new(1.6, tinta));
        ui.painter().galley_with_override_text_color(pos2(z.left() + 20., z.center().y - g.size().y / 2.), g, tinta);
        r.on_hover_cursor(CursorIcon::PointingHand).clicked()
    }
    /// The ready palettes, and the one to make by hand: its colours show only when it's open.
    fn scegli_palette(&self, ui: &mut Ui, g: &mut Generali, aperta: &mut bool) {
        let c = self.col;
        let pronta = PALETTE.iter().any(|p| g.palette == p.1);
        let (tutte, vuoto) = (PALETTE.len() + 1, 10.);
        let largo = ui.available_width();
        let colonne = (((largo + vuoto) / (132. + vuoto)) as usize).clamp(2, tutte);
        let lato = vec2((largo - vuoto * (colonne - 1) as f32) / colonne as f32, 92.);
        let (z, _) = ui.allocate_exact_size(vec2(largo, tutte.div_ceil(colonne) as f32 * (lato.y + vuoto) - vuoto), Sense::hover());
        for i in 0..tutte {
            let b = Rect::from_min_size(z.min + vec2((i % colonne) as f32 * (lato.x + vuoto), (i / colonne) as f32 * (lato.y + vuoto)), lato);
            let fatta = PALETTE.get(i);
            let nome = self.t(fatta.map_or("Personalizzata", |p| p.0));
            let scelta = fatta.map_or(!pronta, |p| g.palette == p.1);
            let r = ui.interact(b, ui.scope_id().with(("palette", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            r.widget_info(|| WidgetInfo::selected(Role::Button, true, scelta, nome));
            let forte = r.hovered() || r.has_focus();
            let s = Stroke::new(if scelta { 2. } else { 1. }, if scelta { c.chiaro } else if forte { c.tenue } else if fatta.is_some() { c.linea } else { c.grigio });
            let p = ui.painter();
            if fatta.is_some() { p.rect(b, 12., c.fondo, s, StrokeKind::Inside); } else { p.rect_filled(b, 12., c.fondo); workshop::tratteggio(p, b.shrink(1.), 11., s, 6., 5.); }
            let colori = fatta.map(|p| p.1.map(String::from)).or_else(|| if pronta { g.palette_mia.clone() } else { Some(g.palette.clone()) });
            if let Some(x) = &colori {
                let t = Rect::from_min_size(b.min + vec2(10., 10.), vec2((lato.x - 20.) / 5., 42.));
                for (i, x) in x.iter().enumerate() {
                    let raggio = CornerRadius { nw: if i == 0 { 7 } else { 0 }, sw: if i == 0 { 7 } else { 0 }, ne: if i == 4 { 7 } else { 0 }, se: if i == 4 { 7 } else { 0 } };
                    p.rect_filled(t.translate(vec2(i as f32 * t.width(), 0.)), raggio, Color32::from_hex(x).unwrap_or_default());
                }
                p.text(b.min + vec2(10., 62.), Align2::LEFT_TOP, nome, mono(if fatta.is_none() && lato.x < 140. { 12. } else { 14. }), c.t);
            } else {
                let o = b.center() - vec2(0., 11.);
                for d in [vec2(10., 0.), vec2(0., 10.)] { p.line_segment([o - d, o + d], Stroke::new(2.5, if forte { c.t } else { c.tenue })); }
                p.text(b.center() + vec2(0., 20.), Align2::CENTER_CENTER, nome, mono(13.), if forte { c.t } else { c.tenue });
            }
            if r.clicked() {
                // one made by hand before this box existed isn't lost
                if !pronta { g.palette_mia = Some(g.palette.clone()) }
                if let Some(p) = fatta { g.palette = p.1.map(String::from); *aperta = false } else {
                    *aperta = !*aperta || pronta;
                    if pronta && let Some(m) = &g.palette_mia { g.palette = m.clone() }
                }
            }
        }
        if !*aperta { return }
        ui.add_space(6.);
        let nomi = ["Scuro", "Principale", "Chiaro", "Grigio", "Fondo"];
        ui.horizontal_wrapped(|ui| for (i, n) in nomi.into_iter().enumerate() {
            let x = Color32::from_hex(&g.palette[i]).unwrap_or_default();
            let mut rgb = [x.r(), x.g(), x.b()];
            ui.allocate_ui_with_layout(vec2(84., 58.), Layout::top_down(Align::Center), |ui| {
                ui.set_width(84.);
                ui.spacing_mut().interact_size = vec2(64., 32.);
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    g.palette[i] = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
                    g.palette_mia = Some(g.palette.clone());
                }
                ui.label(RichText::new(self.t(n)).size(12.).color(c.tenue));
            });
        });
    }
    fn impostazioni(&mut self, ui: &mut Ui) {
        let c = self.col;
        let mut g = self.config.generali.clone();
        let (mut va, mut creo, mut guida, mut avvio, mut chiudi) = (false, false, false, None, false);
        let (mut start, in_start) = (false, self.config.generali.in_start.unwrap_or(false));
        let mut premi = self.premi;
        if premi.is_some() { for e in ui.input_mut(|i| std::mem::take(&mut i.events)) {
            let Event::Key { key, physical_key, pressed: true, modifiers: m, .. } = e else { continue };
            if key == Key::Escape { premi = None; break }
            let con = |k: Key| { let mut t = String::new(); for (si, n) in [(m.ctrl, "Ctrl+"), (m.alt, "Alt+"), (m.shift, "Shift+")] { if si { t += n } } t + k.name() };
            // with Shift, numbers become symbols: then the physical key counts
            let Some(t) = [Some(key), physical_key].into_iter().flatten().map(con).find(|t| hotkeys::leggi(t).is_some()) else { premi = Some("Servono due tasti tra Ctrl, Alt e Shift, più una lettera o un numero"); continue };
            if t != g.scorciatoia && !hotkeys::libera(&t) { premi = Some("La usa già un altro programma"); continue }
            g.scorciatoia = t;
            premi = None;
            break
        } }
        let (mut cerca, mut rinnova, mut ricarica) = (false, false, false);
        let (mut trova, mut esporta, mut leggo, mut fresco) = (false, false, false, self.fresco);
        let qui = self.sezione;
        let (mut palette_aperta, mut sfondo_aperto, mut esempi) = (self.palette_aperta, self.sfondo_aperto, None);
        let titolo = |ui: &mut Ui| { self.titolo(ui, self.t(SEZIONI.iter().find(|s| s.0 == qui).map_or("", |s| s.2))); ui.add_space(10.); };
        match qui {
        Sezione::Generali => self.pannello(ui, |ui| {
            titolo(ui);
            self.riga(ui, true, self.t("Lingua"), "", |ui| {
                let n = LINGUE.iter().find(|l| l.0 == g.lingua).map_or("Italiano", |l| l.1);
                ComboBox::from_id_salt("lingua").selected_text(n).show_ui(ui, |ui| for (k, n) in LINGUE { if ui.selectable_label(g.lingua == k, n).clicked() { g.lingua = k.into() } });
            });
            self.riga(ui, false, self.t("Avvia con Windows"), self.t("Una sola voce di avvio per tutte le mod"), |ui| if self.sw(ui, self.avvio, self.t("Avvia con Windows")) { avvio = Some(!self.avvio) });
            self.riga(ui, false, self.t("Mostra le app in Start"), self.t("Spento, le app che aggiungi a RustyHub non hanno l’icona anche nel menu Start"), |ui| if self.sw(ui, in_start, self.t("Mostra le app in Start")) { start = true });
            self.riga(ui, false, self.t("Scorciatoia per aprire RustyHub"), premi.map_or("", |x| self.t(x)), |ui| {
                let t = if premi.is_some() { self.t("Premi i tasti…") } else if g.scorciatoia.is_empty() { self.t("Scegli") } else { &g.scorciatoia };
                let scelta = premi.is_none() && !g.scorciatoia.is_empty();
                let b = ui.add(if scelta { Button::new(RichText::new(t).color(c.tenue.gamma_multiply(0.75))).fill(c.fondo) } else { Button::new(t) });
                if b.clicked() { premi = if premi.is_some() { None } else { Some("") }; b.surrender_focus() } else if premi.is_some() && b.clicked_elsewhere() { premi = None }
                if !g.scorciatoia.is_empty() && premi.is_none() && ui.add(rosso(self.t("Rimuovi"))).clicked() { g.scorciatoia.clear() }
            });
            self.riga(ui, false, self.t("Dove stanno le impostazioni"), &self.dati.display().to_string(), |ui| if ui.button(self.t("Apri la cartella")).clicked() { apri_cartella(self.dati.clone()) });
        }),
        Sezione::Aggiornamenti => self.pannello(ui, |ui| {
            titolo(ui);
            let nota = self.hub.as_ref().map_or(String::new(), |p| format!("{} {}", p.app.versione, self.t("disponibile")));
            self.riga(ui, true, concat!("RustyHub ", env!("CARGO_PKG_VERSION")), &nota, |ui| match &self.hub {
                Some(p) => rinnova = ui.add_enabled(self.lavoro.is_none() && !self.chiudo, self.primo(&format!("{} {}", self.t("Aggiorna alla"), p.app.versione))).clicked(),
                None => cerca = ui.add_enabled(!self.cerco_hub && self.lavoro.is_none() && !self.chiudo, Button::new(self.t("Controlla aggiornamenti"))).clicked(),
            });
            self.riga(ui, false, self.t("Aggiorna RustyHub da solo"), self.t("Quando parte. Scarica la versione nuova da GitHub, ne controlla l’impronta e si riavvia"), |ui| if self.sw(ui, g.da_solo, self.t("Aggiorna RustyHub da solo")) { g.da_solo = !g.da_solo });
            self.riga(ui, false, self.t("Avvisa se escono aggiornamenti"), self.t("Di RustyHub e delle app"), |ui| if self.sw(ui, g.aggiornamenti, self.t("Avvisa se escono aggiornamenti")) { g.aggiornamenti = !g.aggiornamenti });
        }),
        Sezione::Tema => self.pannello(ui, |ui| {
            titolo(ui);
            self.capitolo(ui, self.t("Palette"));
            self.scegli_palette(ui, &mut g, &mut palette_aperta);
            ui.add_space(6.);
            // they matter less with your own image: small rows
            let piccole = !g.sfondo.is_empty();
            let figli = ui.horizontal_top(|ui| {
                ui.add_space(22.);
                ui.vertical(|ui| {
                    if piccole { ui.spacing_mut().item_spacing.y = 4. }
                    if piccole && self.tendina(ui, sfondo_aperto, self.t("Opzioni dello sfondo")) { sfondo_aperto = !sfondo_aperto }
                    if piccole && !sfondo_aperto { return }
                    for (i, (n, nota, v)) in [("Usa i colori della palette", "Con Ruggine l’immagine resta com’è", &mut g.ricolora), ("Sfondo a pixel", "", &mut g.sfondo_pixel), ("Cielo in movimento", "Si vede solo se l’immagine ha una zona trasparente", &mut g.cielo)].into_iter().enumerate() {
                        let n = self.t(n);
                        let premuto = if piccole {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().interact_size.y = 22.;
                                self.piccolo(ui, n);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| { let (_, z) = ui.allocate_space(vec2(30., 18.)); self.interruttore(ui, z, *v, n) }).inner
                            }).inner
                        } else { self.riga(ui, i == 0, n, if nota.is_empty() { "" } else { self.t(nota) }, |ui| self.sw(ui, *v, n)) };
                        if premuto { *v = !*v }
                    }
                });
            }).response.rect;
            ui.painter().vline(figli.left() + 8., figli.y_range().shrink(4.), Stroke::new(2., c.grigio));
            ui.add_space(8.);
            let su = ui.cursor().min;
            let stretta = ui.available_width() < 360.;
            self.riga(ui, false, self.t("Icone"), "", |ui| {
                let nomi = [(Stile::Lucida, self.t("Lucide")), (Stile::Cubik, self.t("Cubik lucide")), (Stile::Pixel, self.t("Pixel"))];
                ComboBox::from_id_salt("icone").selected_text(nomi[g.icone as usize].1).show_ui(ui, |ui| for (k, n) in nomi { if ui.selectable_label(g.icone == k, n).clicked() { g.icone = k } });
            });
            // real icons next to the name show the chosen style: RustyHub's, and some well-known apps for customizing Windows
            let l = ui.painter().layout_no_wrap(self.t("Icone").into(), mono(14.), c.t).size().x;
            let (x, y) = (su.x + l + 32., if stretta { su.y + 19. } else { (su.y + ui.cursor().top()) / 2. });
            self.icona(ui.painter(), "hub", Rect::from_center_size(pos2(x, y), vec2(36., 36.)), true);
            esempi = Some((pos2(x + 46., y), su.x + ui.available_width() - if stretta { 20. } else { 210. }));
            ui.add_space(6.);
            let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.), Sense::hover());
            ui.painter().rect_filled(z, 1., c.grigio);
            ui.add_space(10.);
            self.capitolo(ui, self.t("Personalizzato"));
            self.riga(ui, true, self.t("Immagine"), self.t("Una qualsiasi, meglio se scura, oppure un tema. I temi si possono anche trascinare qui"), |ui| {
                if ui.button(self.t("Scegli un’immagine")).clicked() { self.scegli_file(ui.ctx(), Scelto::Sfondo, false, &["png", "jpg", "jpeg", "webp", "bmp"].map(String::from)) }
                if ui.add_enabled(!g.sfondo.is_empty(), Button::new(self.t("Ripristina"))).clicked() { g.sfondo.clear(); ricarica = true }
            });
            self.riga(ui, false, self.t("Esporta il tema"), self.t("Sfondo, colori e stile delle icone in una sola immagine, da condividere"), |ui| if ui.add_enabled(self.lavoro.is_none() && self.foto.is_some(), Button::new(self.t("Esporta"))).clicked() { self.scegli_file(ui.ctx(), Scelto::EsportaTema, false, &["png".into()]) });
        }),
        Sezione::Mod => self.pannello(ui, |ui| {
            titolo(ui);
            self.riga(ui, true, self.t("Tue mod"), self.t("Apri la cartella, continua a scriverle o scegli quali usare"), |ui| if ui.button(self.t("Gestisci")).clicked() { va = true });
            self.riga(ui, false, self.t("Crea una mod"), self.t("Scrivila tu, oppure falla fare a un’AI"), |ui| {
                if ui.button(self.t("Crea")).clicked() { creo = true }
                if ui.button(self.t("Scarica la guida")).clicked() { guida = true }
            });
            self.riga(ui, false, self.t("App che hai già"), self.t("Trova le app in Rust installate su questo PC e le porta in RustyHub, senza riscaricarle"), |ui| if ui.add_enabled(self.lavoro.is_none(), self.secondo(self.t("Cerca nel PC"))).clicked() { trova = true });
        }),
        Sezione::Backup => self.pannello(ui, |ui| {
            titolo(ui);
            self.sotto(ui, self.t("Porta tutto su un altro PC"));
            ui.add_space(4.);
            self.riga(ui, true, self.t("Esporta"), self.t("Impostazioni di RustyHub e delle app, mod, immagini e video in un solo file. Le app si riscaricano"), |ui| if ui.add_enabled(self.lavoro.is_none(), Button::new(self.t("Esporta"))).clicked() { esporta = true });
            self.riga(ui, false, self.t("Importa"), self.t("Scegli tu cosa prendere: quello che hai già resta. Usa solo file tuoi: contengono anche programmi"), |ui| if ui.add_enabled(self.lavoro.is_none(), Button::new(self.t("Importa"))).clicked() { self.scegli_file(ui.ctx(), Scelto::Importa, false, &["zip".into()]) });
            self.riga(ui, false, self.t("Fresh Start"), self.t("Svuota l’elenco delle app e, se vuoi, toglie anche impostazioni e mod. I programmi installati restano"), |ui| if fresco == import::Fresco::No {
                if ui.add_enabled(self.lavoro.is_none() && !self.chiudo, Button::new(self.t("Fresh Start"))).clicked() { fresco = import::Fresco::Confermi }
            } else {
                if ui.button(RichText::new(self.t("Ricomincia da zero")).color(ERRORE)).clicked() { fresco = import::Fresco::Chiedo }
                if ui.button(self.t("Annulla")).clicked() { fresco = import::Fresco::No }
            });
        }),
        Sezione::Info => self.pannello(ui, |ui| {
            titolo(ui);
            self.riga(ui, true, &format!("{} {}", self.t("Versione"), env!("CARGO_PKG_VERSION")), self.t("Non affiliato alla Rust Foundation"), |ui| if ui.button("Patch Notes").clicked() { leggo = true });
            self.riga(ui, false, self.t("Chiudi RustyHub"), self.t("Spegne tutte le mod. Funziona anche se qualcosa si è bloccato"), |ui| if ui.add_enabled(!self.chiudo, Button::new(RichText::new(if self.chiudo { self.t("Chiudo…") } else { self.t("Chiudi RustyHub") }).color(ERRORE))).clicked() { chiudi = true });
        }),
        }
        self.premi = premi;
        (self.palette_aperta, self.sfondo_aperto) = (palette_aperta, sfondo_aperto);
        if let Some((o, fine)) = esempi { self.icone_note(ui, o, fine) }
        self.novita(ui);
        if trova { self.cerca_sul_pc(ui.ctx()) }
        if leggo { self.leggo_novita = true }
        if esporta { self.cerca_impostazioni(ui.ctx(), false) }
        if fresco != self.fresco { self.fresco = fresco; self.togli = [true; 2]; self.esito = None }
        if g != self.config.generali {
            let cambia = g.aggiornamenti != self.config.generali.aggiornamenti;
            self.config.generali = g; self.sporco = true;
            if cambia { self.nuove.clear(); self.chieste.clear(); self.viste.clear(); self.guarda_app(ui.ctx()); if self.config.generali.aggiornamenti { self.guarda_hub(ui.ctx(), false) } }
        }
        if cerca { self.esito = None; self.guarda_hub(ui.ctx(), true) }
        if rinnova { self.aggiorna_hub(ui.ctx()) }
        if ricarica { self.carica_sfondo(ui.ctx()) }
        if start { self.chiedi_start(None, !in_start) }
        if va || creo { self.apri_officina(ui.ctx()) }
        if creo { self.crea_mod(ui.ctx()) }
        if guida { self.chiedo_agente = true }
        if chiudi { self.chiudo = true; esci() }
        if let Some(si) = avvio { self.avvio = si; invia(DaFinestra::Avvio { si }) }
    }
}

impl eframe::App for Finestra {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.ricevi(&ctx);
        if ctx.input(|i| i.events.contains(&Event::WindowFocused(true))) { self.rileggi_versioni(&ctx) }
        if self.ultima.elapsed() >= Duration::from_secs(3) {
            self.ultima = Instant::now();
            for d in &self.installate() { let v = self.misura(&d.id).map_or(0., |m| m.cpu); let s = self.storia.entry(d.id.clone()).or_default(); s.push_back(v); if s.len() > 20 { s.pop_front(); } }
        }
        self.stile(&ctx);
        self.sfondo(ui);
        self.occupo.clear();
        // themes, mods and apps can be dragged onto any page
        if let Some(f) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())) { if self.nuova.is_none() && tema_png(&f) { self.leggi_tema(&ctx, f) } else if self.lavoro.is_none() || self.nuova.is_some() { self.guarda_file(&ctx, f) } }
        Frame::new().inner_margin(Margin { left: 20, right: 12, top: 14, bottom: 0 }).show(ui, |ui| {
            self.testata(ui);
            ui.add_space(8.);
            let prima = self.pagina.clone();
            let casa = prima == Pagina::Casa;
            let imp = prima == Pagina::Impostazioni;
            let su = ui.cursor().min;
            Frame::new().inner_margin(Margin { left: if imp { ROTAIA as i8 + 10 } else { 0 }, ..Margin::ZERO }).show(ui, |ui| {
                ScrollArea::vertical().max_height(ui.available_height() - if casa { 56. } else { 0. }).id_salt(match &prima { Pagina::Voce(i) => i.as_str(), Pagina::Casa => "casa", Pagina::Aggiungi => "+", Pagina::Impostazioni => SEZIONI[self.sezione as usize].1, Pagina::Installa => "inst", Pagina::Officina => "officina", Pagina::Negozio => "negozio", Pagina::Scheda(i) => i.as_str() }).auto_shrink(false).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 6.);
                    match prima { Pagina::Casa => self.casa(ui), Pagina::Voce(id) => self.voce(ui, &id), Pagina::Aggiungi => self.aggiungi(ui), Pagina::Impostazioni => self.impostazioni(ui), Pagina::Installa => self.installa(ui), Pagina::Officina => self.officina(ui), Pagina::Negozio => self.negozio(ui), Pagina::Scheda(id) => self.scheda_negozio(ui, &id) }
                    ui.add_space(12.);
                });
            });
            if imp { self.rotaia(&ctx, su) }
            if casa { ui.add_space(4.); self.totale(ui) }
        });
        if self.occupo != self.occupate { self.occupate = self.occupo.clone(); ctx.request_repaint() }
        self.segui_start(&ctx);
        self.bersaglio(&ctx);
        if self.trascinata.is_some() { self.domanda_trascinata(&ctx) } else if self.nuova.is_some() { self.domanda_nuova(&ctx) } else if self.elimino.is_some() { self.domanda_elimina(&ctx) } else if self.chiedo_editor.is_some() { self.domanda_editor(&ctx) } else if self.chiedo_start.is_some() { self.domanda_start(&ctx) } else if self.chiedo_strumenti { self.domanda_strumenti(&ctx) } else if self.chiedo_nascoste.is_some() { self.domanda_nascoste(&ctx) } else if self.cerco.is_some() { self.domanda_cerco(&ctx) } else if self.importo.is_some() { self.domanda_importo(&ctx) } else if self.esporto.is_some() { self.domanda_esporto(&ctx) } else if self.fresco == import::Fresco::Chiedo { self.domanda_fresco(&ctx) } else if self.tema.is_some() { self.domanda_tema(&ctx) } else if matches!(self.resti, Some((_, false))) { self.domanda_resti(&ctx) } else if self.chiedo_avvio && self.collegata && self.config.generali.configurato { self.domanda_avvio(&ctx) } else if self.leggo_novita { self.finestra_novita(&ctx) } else if self.chiedo_agente { self.domanda_agente(&ctx) } else { self.domanda_negozio(&ctx) }
        self.prossima(&ctx);
        // While a colour is being dragged, don't save at every step
        if self.sporco && !ctx.input(|i| i.pointer.any_down()) { self.sporco = false; invia(DaFinestra::Generali { generali: self.config.generali.clone() }) }
    }
}

fn trama(ctx: &Context, nome: &str, n: usize, p: &[u8]) -> TextureHandle { ctx.load_texture(nome, ColorImage::from_rgba_premultiplied([n, n], p), TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear))) }
fn filtra(dati: &[u8], s: Stile) -> Option<(usize, [Vec<u8>; 3])> { if s == Stile::Pixel { icons::pixel(dati) } else { icons::rilievo(dati, s == Stile::Cubik) } }
/// The core and this window.
fn nostri() -> impl Iterator<Item = u32> { std::env::args().nth(2).and_then(|p| p.parse().ok()).into_iter().chain([std::process::id()]) }
fn rosso(t: &str) -> Button<'static> { Button::new(RichText::new(t).color(ERRORE)).stroke(Stroke::new(1., ERRORE)) }
fn tema_png(f: &std::path::Path) -> bool { f.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) }
fn is_app(id: &str) -> bool { id.starts_with("app:") }
fn mega(n: u64) -> String { format!("{:.0} MB", n as f64 / 1048576.) }
/// One line at 13; if it doesn't fit, at 12, and only then it's shortened.
fn stretta(p: &Painter, t: &str, c: Color32, l: f32) -> std::sync::Arc<Galley> { let g = p.layout_no_wrap(t.into(), mono(13.), c); if g.size().x <= l { g } else { p.layout_job(una_riga(t, mono(12.), c, l)) } }
fn una_riga(t: &str, f: FontId, c: Color32, l: f32) -> text::LayoutJob { let mut j = text::LayoutJob::simple_singleline(t.into(), f, c); j.wrap = text::TextWrapping::truncate_at_width(l.max(20.)); j }
/// Right-click with a single item. True if it was chosen.
fn menu_uno(r: &Response, voce: &str) -> bool { let mut si = false; r.context_menu(|ui| if ui.button(voce).clicked() { si = true; ui.close() }); si }
fn apri_cartella(p: PathBuf) { let _ = std::fs::create_dir_all(&p); let _ = std::process::Command::new("explorer.exe").arg(p).spawn(); }

/// Gives the background the palette's colours: from the background one for dark areas to the light one for bright areas.
fn ricolora(f: &ColorImage, c: Colori) -> ColorImage {
    let v = |c: Color32| [c.r() as f32, c.g() as f32, c.b() as f32];
    let ch = v(c.chiaro);
    let tappe = [(0., v(c.fondo)), (0.2, v(c.scuro)), (0.45, v(c.principale)), (0.78, ch), (1., ch.map(|x| x + (255. - x) * 0.6))];
    let tabella: Vec<[f32; 3]> = (0..256).map(|i| { let t = i as f32 / 255.; let k = tappe.iter().position(|x| x.0 >= t).unwrap().max(1); let ((a, x), (b, y)) = (tappe[k - 1], tappe[k]); std::array::from_fn(|n| x[n] + (y[n] - x[n]) * (t - a) / (b - a)) }).collect();
    let mut o = f.clone();
    for p in o.pixels_mut() { let [r, g, b, a] = p.to_srgba_unmultiplied(); if a > 0 { let l = tabella[r.max(g).max(b) as usize]; *p = Color32::from_rgba_unmultiplied(l[0] as u8, l[1] as u8, l[2] as u8, a) } }
    o
}

#[cfg(test)]
mod prove {
    use super::*;
    /// With real programs: another one is left alone, ours is stopped, also with the name it has after an update.
    #[test]
    fn ferma_solo_il_nucleo() {
        let d = std::env::temp_dir().join(format!("rustyhub-nucleo-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for f in ["hub.exe", "hub.exe.vecchio"] {
            std::fs::copy(r"C:\Windows\System32\ping.exe", d.join(f)).unwrap();
            let mut c = std::os::windows::process::CommandExt::creation_flags(std::process::Command::new(d.join(f)).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()), 0x0800_0000).spawn().unwrap();
            let suo = app::percorso(c.id()).unwrap();
            let mio = suo.trim_end_matches(".vecchio");
            assert!(!ferma_nucleo(c.id(), r"c:\altro\hub.exe") && c.try_wait().unwrap().is_none(), "{f}");
            assert!(ferma_nucleo(c.id(), mio), "{f}");
            c.wait().unwrap();
        }
        std::fs::remove_dir_all(d).unwrap();
    }
    /// A real theme to look at: DOVE=file.png cargo test -p rustyhub tema_vero -- --ignored
    #[test]
    #[ignore]
    fn tema_vero() {
        let i = image::load_from_memory(SFONDO).unwrap().into_rgba8();
        let foto = ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], &i);
        let g = Generali { palette: PALETTE[3].1.map(String::from), ..Default::default() };
        let c = Colori::da(&g.palette);
        theme::esporta(&g, &foto, &ricolora(&foto, c), [c.scuro, c.principale, c.chiaro, c.grigio, c.fondo], std::path::Path::new(&std::env::var("DOVE").unwrap())).unwrap();
    }
}

#[cfg(test)]
mod prove_menu {
    use super::*;
    #[test]
    fn tasto_destro() {
        let ctx = Context::default();
        let scelte = std::cell::Cell::new((0, 0)); // menu item, click on the tile
        let passo = |eventi: Vec<Event>| {
            let i = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600., 400.))), events: eventi, ..Default::default() };
            let mut o = ctx.run_ui(i, |ui| {
                let (_, r) = ui.allocate_exact_size(vec2(200., 200.), Sense::click());
                let (a, b) = scelte.get();
                scelte.set((a + menu_uno(&r, "Apri la cartella") as i32, b + r.clicked() as i32));
            });
            o.textures_delta.clear(); // nothing is really drawn here
            o.shapes.iter().find_map(|s| if let Shape::Text(t) = &s.shape { (t.galley.text() == "Apri la cartella").then(|| t.pos + t.galley.size() / 2.) } else { None })
        };
        let clic = |p: Pos2, button| [true, false].map(|pressed| Event::PointerButton { pos: p, button, pressed, modifiers: Modifiers::NONE });
        let p = pos2(80., 90.);
        assert!(passo(vec![Event::PointerMoved(p)]).is_none());
        let [giu, su] = clic(p, PointerButton::Secondary);
        passo(vec![giu]); passo(vec![su]);
        let voce = passo(vec![]).expect("il menu non si apre");
        passo(vec![Event::PointerMoved(voce)]);
        let [giu, su] = clic(voce, PointerButton::Primary);
        passo(vec![giu]); passo(vec![su]);
        passo(vec![]);
        assert_eq!(scelte.get(), (1, 0));
        assert!(passo(vec![]).is_none(), "il menu resta aperto");
    }
}
