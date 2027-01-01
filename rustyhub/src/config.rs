//! Saved settings, and messages between the core and the window.
use rustyhub_mod::Values as Valori;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, path::{Path, PathBuf}};

pub const PALETTE: [(&str, [&str; 5]); 5] = [
    ("Ruggine", ["#6a2b09", "#c5620b", "#fcb861", "#6f7781", "#040404"]),
    ("Grafite", ["#2b3138", "#8b96a3", "#e8edf3", "#6f7781", "#07090d"]),
    ("Bosco", ["#123a26", "#2f8f5b", "#9be8b8", "#6c7a74", "#030604"]),
    ("Ghiaccio", ["#0d2a4a", "#2a7bc4", "#9dd6ff", "#6b7785", "#03060b"]),
    ("Viola", ["#2f1c5e", "#7e63c6", "#c9b6ff", "#77728a", "#08060f"]),
];

/// Look and general choices.
/// How icons are drawn: with their own shape, on a tile or in squares.
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Debug)]
#[serde(rename_all = "lowercase", from = "serde_json::Value")]
pub enum Stile { Lucida, #[default] Cubik, Pixel }
impl From<serde_json::Value> for Stile {
    /// It used to be just a yes or no for squares.
    fn from(v: serde_json::Value) -> Self { if v == "lucida" { Stile::Lucida } else if v == "pixel" || v == true { Stile::Pixel } else { Stile::Cubik } }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Generali {
    pub lingua: String,
    pub palette: [String; 5], // dark, main, light, grey, background
    #[serde(skip_serializing_if = "Option::is_none")] pub palette_mia: Option<[String; 5]>, // the one made by hand: stays while trying the others
    pub editor: String,       // the program that opens the code of a mod, empty for the suggested one
    pub sfondo: String,       // empty: the included one
    pub ricolora: bool,
    pub sfondo_pixel: bool,
    pub cielo: bool,
    #[serde(alias = "pixel")] pub icone: Stile,
    pub elenco: bool,
    pub scorciatoia: String, // opens RustyHub from any program, empty if there's none
    pub aggiornamenti: bool, // tells when a new version of RustyHub or of an app is out
    pub da_solo: bool,       // RustyHub updates itself when it starts
    pub ignorate: BTreeMap<String, String>, // dismissed notices: app and version
    pub configurato: bool, // the first setup is done
    pub avvio_chiesto: bool, // already asked whether to start with Windows
    #[serde(skip_serializing_if = "Option::is_none")] pub in_start: Option<bool>, // whether apps keep their icon in the Start menu. None: settings from before this choice existed
    pub start_detto: [bool; 2], // the explanation isn't wanted any more: for one app, for all
    pub novita: String,      // the version whose news were already shown
}
impl Generali {
    /// The two themes offered at the first start: true for the one made of pixels. None if it was changed by hand.
    pub fn a_pixel(&self) -> Option<bool> { match (self.icone, self.sfondo_pixel) { (Stile::Pixel, true) => Some(true), (Stile::Cubik, false) => Some(false), _ => None } }
    /// Pixels look right with a sky that moves. The other theme leaves the sky as it is.
    pub fn scegli_tema(&mut self, pixel: bool) {
        (self.icone, self.sfondo_pixel) = (if pixel { Stile::Pixel } else { Stile::Cubik }, pixel);
        self.cielo |= pixel;
    }
    /// The background needs the palette's colours: with Rust, RustyHub's already has them.
    pub fn da_ricolorare(&self) -> bool { self.ricolora && self.palette != PALETTE[0].1 }
    /// The background has the palette's colours, not its own.
    pub fn con_palette(&self) -> bool { self.da_ricolorare() || self.sfondo.is_empty() && self.palette == PALETTE[0].1 }
}
impl Default for Generali {
    fn default() -> Self { Generali { lingua: "it".into(), palette: PALETTE[0].1.map(String::from), palette_mia: None, editor: String::new(), sfondo: String::new(), ricolora: true, sfondo_pixel: false, cielo: true, icone: Stile::Cubik, elenco: false, scorciatoia: String::new(), aggiornamenti: true, da_solo: false, ignorate: BTreeMap::new(), configurato: false, avvio_chiesto: false, in_start: None, start_detto: [false; 2], novita: String::new() } }
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Scelte { pub installata: bool, pub accesa: bool, pub valori: Valori }

/// What Rustyard or GitHub say about an app. Only for display.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Notizie {
    pub progetto: String, // "author/project" on GitHub
    pub sito: String,
    pub catalogo: String, // its page on Rustyard
    pub origine: String,  // where the file came from
    pub stelle: u64,
    pub rust: u64, // percentage, 0 if unknown
}

/// An app that sits among the mods, for programs that work in the background. `accesa` is its previous name.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct ComeMod { #[serde(alias = "accesa")] pub sempre: bool }

/// An app: a complete program by another author.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct AppScelta {
    pub nome: String, pub descrizione: String, pub en: String, pub licenza: String,
    pub da: String, // "author/project" on GitHub, empty if added from the PC
    pub versione: String,
    pub notizie: Notizie,
    pub ruolo: String, // what it replaces, for example "File Explorer"
    #[serde(skip_serializing_if = "Option::is_none")] pub come_mod: Option<ComeMod>,
    #[serde(skip_serializing_if = "std::ops::Not::not")] pub nelle_nascoste: bool, // its own icon stays in the hidden tray
    #[serde(skip_serializing_if = "Option::is_none")] pub in_start: Option<bool>, // whether its icon stays in the Start menu. None: as in Settings
    pub exe: String, // relative to its folder in `app`, or complete for a program on the PC
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Config { pub generali: Generali, #[serde(rename = "mod")] pub moduli: BTreeMap<String, Scelte>, pub app: BTreeMap<String, AppScelta> }

/// `%APPDATA%\RustyHub`, or the folder in `RUSTYHUB_DATA` for tests.
pub fn dati() -> PathBuf {
    std::env::var_os("RUSTYHUB_DATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("RustyHub"))
}

impl Config {
    /// Whether this app's icon stays in the Start menu.
    pub fn in_start(&self, a: &AppScelta) -> bool { a.in_start.or(self.generali.in_start).unwrap_or(false) }
    /// Updating RustyHub must not make icons disappear: the apps already here keep theirs, new ones follow the setting.
    pub fn prima_di_start(&mut self) -> bool {
        if self.generali.in_start.is_some() { return false }
        for a in self.app.values_mut() { a.in_start.get_or_insert(true); }
        self.generali.in_start = Some(false);
        true
    }
    pub fn leggi(cartella: &Path) -> Config {
        let f = cartella.join("impostazioni.json");
        let Ok(t) = std::fs::read_to_string(&f) else { return Config { generali: Generali { lingua: crate::language::di_windows().into(), ..Default::default() }, ..Default::default() } };
        serde_json::from_str(&t).unwrap_or_else(|_| {
            let _ = std::fs::rename(&f, cartella.join("impostazioni-rovinate.json")); // nothing is thrown away
            Config::default()
        })
    }
    /// Writes a separate file and then swaps it: if the disk fails, the previous settings stay whole.
    pub fn salva(&self, cartella: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(cartella)?;
        let (f, nuovo) = (cartella.join("impostazioni.json"), cartella.join("impostazioni.json.nuovo"));
        std::fs::write(&nuovo, serde_json::to_string_pretty(self).unwrap())?;
        std::fs::rename(nuovo, f)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Fase { #[default] Spenta, Avvio, Accesa, Errore, Bloccata }

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
pub struct StatoMod { pub fase: Fase, pub testo: String, pub pid: u32 }

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum VersoFinestra {
    Stato { config: Config, stati: BTreeMap<String, StatoMod>, avvio: bool },
    Davanti,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum DaFinestra {
    Accendi { id: String, si: bool },
    Imposta { id: String, chiave: String, valore: Value },
    Azione { id: String, nome: String },
    Installa { id: Vec<String> },
    /// Its files are in the Recycle Bin: forget it.
    Elimina { id: String },
    Generali { generali: Generali },
    Avvio { si: bool },
    /// Adds or updates an app; without data it removes it.
    App { id: String, app: Option<AppScelta> },
    /// Opens the menu the app would have next to the clock.
    Menu { id: String },
    Esci,
    /// The new files are in place: restart with those.
    Riavvia,
    /// What RustyHub saved goes to the Recycle Bin, and it starts again. Its own settings and the mods only if asked.
    Ricomincia { impostazioni: bool, moduli: bool },
    Importa { config: Config },
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn temi_del_primo_avvio() {
        let mut g = Generali { cielo: false, ..Default::default() };
        assert_eq!(g.a_pixel(), Some(false));
        g.scegli_tema(true);
        assert_eq!((g.a_pixel(), g.cielo), (Some(true), true));
        g.scegli_tema(false);
        assert_eq!((g.a_pixel(), g.cielo), (Some(false), true));
        g.sfondo_pixel = true;
        assert_eq!(g.a_pixel(), None);
    }
    #[test]
    fn stile_delle_icone() {
        let g = |x: &str| serde_json::from_str::<Generali>(x).unwrap().icone;
        assert_eq!([g("{}"), g(r#"{"pixel":false}"#), g(r#"{"pixel":true}"#), g(r#"{"icone":"boh"}"#)], [Stile::Cubik, Stile::Cubik, Stile::Pixel, Stile::Cubik]);
        for x in [Stile::Lucida, Stile::Cubik, Stile::Pixel] { assert_eq!(g(&serde_json::to_string(&Generali { icone: x, ..Default::default() }).unwrap()), x) }
    }
    #[test]
    fn salva_e_rilegge() {
        let d = std::env::temp_dir().join(format!("rustyhub-prova-{}", std::process::id()));
        let mut c = Config { generali: Generali { lingua: crate::language::di_windows().into(), ..Default::default() }, ..Default::default() };
        assert_eq!(Config::leggi(&d), c);
        c.moduli.entry("timer".into()).or_default().valori.insert("x".into(), 12.into());
        c.salva(&d).unwrap();
        assert_eq!(Config::leggi(&d), c);
        std::fs::write(d.join("impostazioni.json"), "{rotto").unwrap();
        assert_eq!(Config::leggi(&d), Config::default());
        assert!(d.join("impostazioni-rovinate.json").exists());
        std::fs::write(d.join("impostazioni.json"), r#"{"generali":{"lingua":"en"},"futuro":1}"#).unwrap();
        assert_eq!(Config::leggi(&d).generali.lingua, "en");
        std::fs::remove_dir_all(d).unwrap();
    }
}
