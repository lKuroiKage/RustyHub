//! Impostazioni salvate e messaggi tra il nucleo e la finestra.
use rustyhub_mod::Valori;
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

/// Aspetto e scelte generali.
/// Come si disegnano le icone: con la loro forma, su una piastrella o a quadretti.
#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Debug)]
#[serde(rename_all = "lowercase", from = "serde_json::Value")]
pub enum Stile { Lucida, #[default] Cubik, Pixel }
impl From<serde_json::Value> for Stile {
    /// Prima era solo un sì o no per i quadretti.
    fn from(v: serde_json::Value) -> Self { if v == "lucida" { Stile::Lucida } else if v == "pixel" || v == true { Stile::Pixel } else { Stile::Cubik } }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Generali {
    pub lingua: String,
    pub palette: [String; 5], // scuro, principale, chiaro, grigio, fondo
    pub sfondo: String,       // vuoto: quello incluso
    pub ricolora: bool,
    pub sfondo_pixel: bool,
    pub cielo: bool,
    #[serde(alias = "pixel")] pub icone: Stile,
    pub elenco: bool,
    pub scorciatoia: String, // apre RustyHub da qualsiasi programma, vuota se non c'è
    pub aggiornamenti: bool, // dice se esce una versione nuova di RustyHub o di un'app
    pub da_solo: bool,       // RustyHub si aggiorna da solo quando parte
    pub ignorate: BTreeMap<String, String>, // avvisi eliminati: app e versione
    pub configurato: bool, // la prima installazione è stata fatta
}
impl Generali {
    /// Lo sfondo va colorato con la palette: con Ruggine quello di RustyHub ce l'ha già.
    pub fn da_ricolorare(&self) -> bool { self.ricolora && self.palette != PALETTE[0].1 }
    /// Lo sfondo ha i colori della palette, non i suoi.
    pub fn con_palette(&self) -> bool { self.da_ricolorare() || self.sfondo.is_empty() && self.palette == PALETTE[0].1 }
}
impl Default for Generali {
    fn default() -> Self { Generali { lingua: "it".into(), palette: PALETTE[0].1.map(String::from), sfondo: String::new(), ricolora: true, sfondo_pixel: false, cielo: true, icone: Stile::Cubik, elenco: false, scorciatoia: String::new(), aggiornamenti: true, da_solo: false, ignorate: BTreeMap::new(), configurato: false } }
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Scelte { pub installata: bool, pub accesa: bool, pub valori: Valori }

/// Quello che dicono di un'app Rustyard o GitHub. Serve solo a mostrarlo.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Notizie {
    pub progetto: String, // "autore/progetto" su GitHub
    pub sito: String,
    pub catalogo: String, // la sua pagina su Rustyard
    pub origine: String,  // da dove è arrivato il file
    pub stelle: u64,
    pub rust: u64, // percentuale, 0 se non si sa
}

/// Un'app che sta tra le mod, per i programmi che lavorano in sottofondo. `accesa` è il nome che aveva prima.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct ComeMod { #[serde(alias = "accesa")] pub sempre: bool }

/// Un'app: programma completo di un altro autore.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct AppScelta {
    pub nome: String, pub descrizione: String, pub en: String, pub licenza: String,
    pub da: String, // "autore/progetto" su GitHub, vuoto se aggiunta dal PC
    pub versione: String,
    pub notizie: Notizie,
    pub ruolo: String, // cosa sostituisce, per esempio "File Explorer"
    #[serde(skip_serializing_if = "Option::is_none")] pub come_mod: Option<ComeMod>,
    pub exe: String, // relativo alla sua cartella in `app`, oppure intero per un programma del PC
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Config { pub generali: Generali, #[serde(rename = "mod")] pub moduli: BTreeMap<String, Scelte>, pub app: BTreeMap<String, AppScelta> }

/// `%APPDATA%\RustyHub`, oppure la cartella in `RUSTYHUB_DATI` per le prove.
pub fn dati() -> PathBuf {
    std::env::var_os("RUSTYHUB_DATI").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("RustyHub"))
}

impl Config {
    pub fn leggi(cartella: &Path) -> Config {
        let f = cartella.join("impostazioni.json");
        let Ok(t) = std::fs::read_to_string(&f) else { return Config { generali: Generali { lingua: crate::lingua::di_windows().into(), ..Default::default() }, ..Default::default() } };
        serde_json::from_str(&t).unwrap_or_else(|_| {
            let _ = std::fs::rename(&f, cartella.join("impostazioni-rovinate.json")); // non si butta via niente
            Config::default()
        })
    }
    /// Scrive un file a parte e poi lo scambia: se il disco dà errore, le impostazioni di prima restano intere.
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
    Generali { generali: Generali },
    Avvio { si: bool },
    /// Aggiunge o aggiorna un'app; senza dati la toglie.
    App { id: String, app: Option<AppScelta> },
    /// Apre il menu che l'app avrebbe vicino all'orologio.
    Menu { id: String },
    Esci,
    /// I file nuovi sono al loro posto: riparte con quelli.
    Riavvia,
    Importa { config: Config },
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn stile_delle_icone() {
        let g = |x: &str| serde_json::from_str::<Generali>(x).unwrap().icone;
        assert_eq!([g("{}"), g(r#"{"pixel":false}"#), g(r#"{"pixel":true}"#), g(r#"{"icone":"boh"}"#)], [Stile::Cubik, Stile::Cubik, Stile::Pixel, Stile::Cubik]);
        for x in [Stile::Lucida, Stile::Cubik, Stile::Pixel] { assert_eq!(g(&serde_json::to_string(&Generali { icone: x, ..Default::default() }).unwrap()), x) }
    }
    #[test]
    fn salva_e_rilegge() {
        let d = std::env::temp_dir().join(format!("rustyhub-prova-{}", std::process::id()));
        let mut c = Config { generali: Generali { lingua: crate::lingua::di_windows().into(), ..Default::default() }, ..Default::default() };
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
