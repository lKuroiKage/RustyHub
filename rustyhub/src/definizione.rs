//! `mod.toml`: cosa dichiara una mod. Da qui RustyHub ricava blocchetto e pagina delle impostazioni.
use rustyhub_mod::Valori;
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, path::{Path, PathBuf}};

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Tipo { Interruttore, Testo, Scelta, File, Cartella, Azione, Numero, Elenco }

#[derive(Deserialize, Clone, Debug)]
pub struct Campo {
    pub chiave: String,
    pub nome: String,
    #[serde(default)] pub descrizione: String,
    pub tipo: Tipo,
    #[serde(default)] pub predefinito: Value,
    #[serde(default)] pub opzioni: Vec<String>, // per "scelta"
    #[serde(default)] pub filtri: Vec<String>,  // per "file": estensioni
    #[serde(default)] pub pulsante: String,     // per "azione" e per aggiungere a un "elenco"
    #[serde(default)] pub min: f64,             // per "numero", con max, passo e unita
    #[serde(default)] pub max: f64,
    #[serde(default)] pub passo: f64,
    #[serde(default)] pub unita: String,
    #[serde(default)] pub voci: Vec<VoceFissa>, // per "elenco": si accendono e si ordinano, non si tolgono
    #[serde(default)] pub aggiungi: String,     // per "elenco": "file" o "cartella", vuoto se non si può
    #[serde(default)] pub percorso: String,     // per "elenco": dove va il percorso nella voce aggiunta
    #[serde(default)] pub nuovo: Valori,        // per "elenco": il resto della voce aggiunta
}
#[derive(Deserialize, Clone, Debug)]
pub struct VoceFissa { pub id: String, pub nome: String, #[serde(default)] pub acceso: bool }
impl Campo {
    pub fn fissa(&self, x: &Valori) -> Option<&VoceFissa> { self.voci.iter().find(|v| x.get("id").and_then(Value::as_str) == Some(&v.id)) }
    pub fn percorso_di<'a>(&self, x: &'a Valori) -> &'a str { x.get(&self.percorso).and_then(Value::as_str).unwrap_or_default() }
    /// Le voci salvate, poi quelle fisse che mancano: una versione nuova della mod può portarne altre.
    pub fn elenco(&self, v: &Value) -> Vec<Valori> {
        let mut o: Vec<Valori> = v.as_array().into_iter().flatten().filter_map(|x| x.as_object()).filter(|x| self.fissa(x).is_some() || !self.percorso_di(x).is_empty()).cloned().collect();
        for f in &self.voci { if !o.iter().any(|x| self.fissa(x).is_some_and(|y| y.id == f.id)) { o.push([("id".to_string(), Value::from(f.id.clone())), ("on".to_string(), f.acceso.into())].into_iter().collect()) } }
        o
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct Definizione {
    pub id: String,
    pub nome: String,
    #[serde(default)] pub descrizione: String,
    #[serde(default)] pub ruolo: String, // a cosa serve, in due parole
    pub programma: String,
    #[serde(default)] pub icona: String,
    #[serde(default)] pub app: bool, // sta tra le app: "Apri" esegue l'azione "apri" invece di accenderla e basta
    #[serde(default)] pub richiede: Vec<String>,
    #[serde(default)] pub impostazioni: Vec<Campo>,
    #[serde(default)] pub en: HashMap<String, String>,
    #[serde(skip)] pub cartella: PathBuf,
}

impl Definizione {
    pub fn leggi(cartella: &Path) -> Result<Definizione, String> {
        let t = std::fs::read_to_string(cartella.join("mod.toml")).map_err(|e| e.to_string())?;
        Self::da_testo(&t, cartella)
    }
    fn da_testo(t: &str, cartella: &Path) -> Result<Definizione, String> {
        let mut d: Definizione = toml::from_str(t).map_err(|e| e.message().to_string())?;
        if d.id.is_empty() || !d.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') { return Err(format!("id non valido: {:?}", d.id)) }
        // Programma e icona devono stare nella cartella della mod
        for f in [&d.programma, &d.icona] {
            if f.contains(['/', '\\', ':']) || f == ".." { return Err(format!("{f:?} deve essere un file nella cartella della mod")) }
        }
        if !d.programma.to_lowercase().ends_with(".exe") { return Err("programma deve essere un file .exe".into()) }
        for c in &d.impostazioni {
            if c.tipo == Tipo::Numero && c.min >= c.max { return Err(format!("{}: min deve essere minore di max", c.chiave)) }
            if c.tipo == Tipo::Elenco && !c.aggiungi.is_empty() && (c.percorso.is_empty() || !["file", "cartella"].contains(&c.aggiungi.as_str())) { return Err(format!("{}: aggiungi vuole \"file\" o \"cartella\", e anche percorso", c.chiave)) }
        }
        d.cartella = cartella.into();
        Ok(d)
    }
    /// Impostazioni salvate, completate con i valori predefiniti.
    pub fn valori(&self, salvati: &Valori) -> Valori {
        let mut v: Valori = self.impostazioni.iter().filter(|c| c.tipo != Tipo::Azione).map(|c| (c.chiave.clone(), c.predefinito.clone())).collect();
        v.extend(salvati.clone());
        v
    }
}

/// Mod incluse accanto al programma e mod aggiunte dall'utente. Se due hanno lo stesso id vale la prima.
pub fn trova(dati: &Path) -> Vec<Definizione> {
    let accanto = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("mod")));
    let mut trovate: Vec<Definizione> = vec![];
    for base in accanto.into_iter().chain([dati.join("mod")]) {
        let mut c: Vec<_> = std::fs::read_dir(base).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("mod.toml").is_file()).collect();
        c.sort();
        for p in c { if let Ok(d) = Definizione::leggi(&p) && trovate.iter().all(|x| x.id != d.id) { trovate.push(d) } }
    }
    // le nostre nell'ordine del progetto, poi le altre per nome
    trovate.sort_by_key(|d| (["wallpaper", "timer", "barra", "finestre", "midi"].iter().position(|x| *x == d.id).unwrap_or(9), d.nome.to_lowercase()));
    trovate
}

/// La prima cartella con un `mod.toml` sbagliato, e perché: chi scrive una mod deve poterlo capire.
pub fn sbagliata(dati: &Path) -> Option<String> {
    std::fs::read_dir(dati.join("mod")).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).find_map(|p| Some(format!("{}: {}", p.file_name()?.to_string_lossy(), Definizione::leggi(&p).err()?)))
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn mod_incluse_valide() {
        for m in ["wallpaper", "timer", "barra", "finestre", "midi"] {
            let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mod").join(m);
            if !p.exists() { continue } // nella copia pubblica non ci sono
            let d = Definizione::leggi(&p).unwrap();
            assert_eq!(d.id, m);
            assert_eq!(d.valori(&Valori::new())["riavvia"], true);
            // ogni testo mostrato ha la traduzione, tranne le parole uguali nelle due lingue
            for t in d.impostazioni.iter().flat_map(|c| [&c.nome, &c.descrizione, &c.pulsante].into_iter().chain(&c.opzioni).chain(c.voci.iter().map(|v| &v.nome))).chain([&d.descrizione]) {
                assert!(t.is_empty() || ["Video", "Volume"].contains(&t.as_str()) || d.en.contains_key(t), "manca la traduzione di {t:?}");
            }
        }
    }
    #[test]
    fn modello_valido() {
        let d = Definizione::leggi(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../modello")).unwrap();
        for t in d.impostazioni.iter().flat_map(|c| [&c.nome, &c.descrizione, &c.pulsante].into_iter().chain(&c.opzioni)).chain([&d.nome, &d.descrizione, &d.ruolo]) { assert!(t.is_empty() || d.en.contains_key(t), "manca la traduzione di {t:?}") }
    }
    #[test]
    fn elenco_di_voci() {
        let d = Definizione::da_testo("id='x'\nnome='x'\nprogramma='x.exe'\n[[impostazioni]]\nchiave='w'\nnome='W'\ntipo='elenco'\nvoci=[{id='a',nome='A',acceso=true},{id='b',nome='B'}]\naggiungi='file'\npercorso='file'\nnuovo={id='app',on=true}", Path::new(".")).unwrap();
        let c = &d.impostazioni[0];
        let e = c.elenco(&serde_json::json!([{ "id": "b", "on": true }, { "id": "app", "file": "C:\\x.exe" }, { "id": "ignota" }, 3]));
        assert_eq!(e.iter().map(|x| x["id"].as_str().unwrap()).collect::<Vec<_>>(), ["b", "app", "a"]);
        assert_eq!(c.elenco(&Value::Null).iter().map(|x| x["on"] == true).collect::<Vec<_>>(), [true, false]);
        assert!(Definizione::da_testo("id='x'\nnome='x'\nprogramma='x.exe'\n[[impostazioni]]\nchiave='n'\nnome='N'\ntipo='numero'", Path::new(".")).is_err());
    }
    #[test]
    fn dice_cosa_non_va() {
        let d = std::env::temp_dir().join(format!("rustyhub-sbagliata-{}", std::process::id()));
        std::fs::create_dir_all(d.join("mod/mia")).unwrap();
        std::fs::write(d.join("mod/mia/mod.toml"), "id = 'mia'\nnome = 'x'").unwrap();
        let e = sbagliata(&d).unwrap();
        assert!(e.starts_with("mia: ") && e.contains("programma"), "{e}");
        std::fs::write(d.join("mod/mia/mod.toml"), "id = 'mia'\nnome = 'x'\nprogramma = 'a.exe'").unwrap();
        assert_eq!(sbagliata(&d), None);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn rifiuta_percorsi_fuori_dalla_cartella() {
        let t = |id: &str, p: &str| Definizione::da_testo(&format!("id='{id}'\nnome='x'\nprogramma='{p}'"), Path::new("."));
        assert!(t("orologio", "orologio.exe").is_ok());
        assert!(t("orologio", r"..\altro.exe").is_err());
        assert!(t("orologio", r"C:\Windows\cmd.exe").is_err());
        assert!(t("../x", "a.exe").is_err());
        assert!(t("x", "a.bat").is_err());
    }
}
