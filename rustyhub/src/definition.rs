//! `mod.toml`: what a mod declares. RustyHub builds its tile and settings page from this. The Italian keys of older mods still work.
use rustyhub_mod::Values as Valori;
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, path::{Path, PathBuf}};

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    #[serde(rename = "switch", alias = "interruttore")] Interruttore,
    #[serde(rename = "text", alias = "testo")] Testo,
    #[serde(rename = "choice", alias = "scelta")] Scelta,
    File,
    #[serde(rename = "folder", alias = "cartella")] Cartella,
    #[serde(rename = "action", alias = "azione")] Azione,
    #[serde(rename = "number", alias = "numero")] Numero,
    #[serde(rename = "list", alias = "elenco")] Elenco,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Campo {
    #[serde(rename = "key", alias = "chiave")] pub chiave: String,
    #[serde(rename = "name", alias = "nome")] pub nome: String,
    #[serde(rename = "description", alias = "descrizione", default)] pub descrizione: String,
    #[serde(rename = "type", alias = "tipo")] pub tipo: Tipo,
    #[serde(rename = "default", alias = "predefinito", default)] pub predefinito: Value,
    #[serde(rename = "options", alias = "opzioni", default)] pub opzioni: Vec<String>, // for "choice"
    #[serde(rename = "filters", alias = "filtri", default)] pub filtri: Vec<String>,  // for "file": extensions
    #[serde(rename = "button", alias = "pulsante", default)] pub pulsante: String,     // for "action", and to add to a "list"
    #[serde(default)] pub min: f64,             // for "number", with max, step and unit
    #[serde(default)] pub max: f64,
    #[serde(rename = "step", alias = "passo", default)] pub passo: f64,
    #[serde(rename = "unit", alias = "unita", default)] pub unita: String,
    #[serde(rename = "items", alias = "voci", default)] pub voci: Vec<VoceFissa>, // for "list": they can be turned on and sorted, not removed
    #[serde(rename = "add", alias = "aggiungi", default)] pub aggiungi: String,     // for "list": "file" or "folder", empty if not possible
    #[serde(rename = "path", alias = "percorso", default)] pub percorso: String,     // for "list": where the path goes in the added item
    #[serde(rename = "new", alias = "nuovo", default)] pub nuovo: Valori,        // for "list": the rest of the added item
}
#[derive(Deserialize, Clone, Debug)]
pub struct VoceFissa { pub id: String, #[serde(rename = "name", alias = "nome")] pub nome: String, #[serde(rename = "on", alias = "acceso", default)] pub acceso: bool }
impl Campo {
    pub fn fissa(&self, x: &Valori) -> Option<&VoceFissa> { self.voci.iter().find(|v| x.get("id").and_then(Value::as_str) == Some(&v.id)) }
    pub fn percorso_di<'a>(&self, x: &'a Valori) -> &'a str { x.get(&self.percorso).and_then(Value::as_str).unwrap_or_default() }
    /// The saved items, then the fixed ones that are missing: a new version of the mod may bring more.
    pub fn elenco(&self, v: &Value) -> Vec<Valori> {
        let mut o: Vec<Valori> = v.as_array().into_iter().flatten().filter_map(|x| x.as_object()).filter(|x| self.fissa(x).is_some() || !self.percorso_di(x).is_empty()).cloned().collect();
        for f in &self.voci { if !o.iter().any(|x| self.fissa(x).is_some_and(|y| y.id == f.id)) { o.push([("id".to_string(), Value::from(f.id.clone())), ("on".to_string(), f.acceso.into())].into_iter().collect()) } }
        o
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct Definizione {
    pub id: String,
    #[serde(rename = "name", alias = "nome")] pub nome: String,
    #[serde(rename = "description", alias = "descrizione", default)] pub descrizione: String,
    #[serde(rename = "role", alias = "ruolo", default)] pub ruolo: String, // what it's for, in a few words
    #[serde(rename = "program", alias = "programma")] pub programma: String,
    #[serde(rename = "icon", alias = "icona", default)] pub icona: String,
    #[serde(default)] pub app: bool, // sits among the apps: "Open" runs the "apri" action instead of just turning it on
    #[serde(rename = "requires", alias = "richiede", default)] pub richiede: Vec<String>,
    #[serde(rename = "settings", alias = "impostazioni", default)] pub impostazioni: Vec<Campo>,
    #[serde(default)] pub en: HashMap<String, String>,
    #[serde(default)] pub it: HashMap<String, String>,
    #[serde(skip)] pub cartella: PathBuf,
}

impl Definizione {
    pub fn leggi(cartella: &Path) -> Result<Definizione, String> {
        let t = std::fs::read_to_string(cartella.join("mod.toml")).map_err(|e| e.to_string())?;
        Self::da_testo(&t, cartella)
    }
    fn da_testo(t: &str, cartella: &Path) -> Result<Definizione, String> {
        let mut d: Definizione = toml::from_str(t).map_err(|e| e.message().to_string())?;
        if d.id.is_empty() || !d.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') { return Err(format!("invalid id: {:?}", d.id)) }
        // Program and icon must be in the mod's folder
        for f in [&d.programma, &d.icona] {
            if f.contains(['/', '\\', ':']) || f == ".." { return Err(format!("{f:?} must be a file in the mod's folder")) }
        }
        if !d.programma.to_lowercase().ends_with(".exe") { return Err("program must be an .exe file".into()) }
        for c in &d.impostazioni {
            if c.tipo == Tipo::Numero && c.min >= c.max { return Err(format!("{}: min must be lower than max", c.chiave)) }
            if c.tipo == Tipo::Elenco && !c.aggiungi.is_empty() && (c.percorso.is_empty() || !["file", "folder", "cartella"].contains(&c.aggiungi.as_str())) { return Err(format!("{}: add must be \"file\" or \"folder\", and it needs path too", c.chiave)) }
        }
        d.cartella = cartella.into();
        Ok(d)
    }
    /// Saved settings, completed with the default values.
    pub fn valori(&self, salvati: &Valori) -> Valori {
        let mut v: Valori = self.impostazioni.iter().filter(|c| c.tipo != Tipo::Azione).map(|c| (c.chiave.clone(), c.predefinito.clone())).collect();
        v.extend(salvati.clone());
        v
    }
}

/// Mods included next to the program and mods added by the user. If two have the same id the first one wins.
/// The mods that come in the same folder as the program.
pub fn accanto() -> Option<PathBuf> { std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("mod"))) }
pub fn trova(dati: &Path) -> Vec<Definizione> {
    let mut trovate: Vec<Definizione> = vec![];
    for base in accanto().into_iter().chain([dati.join("mod")]) {
        let mut c: Vec<_> = std::fs::read_dir(base).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("mod.toml").is_file()).collect();
        c.sort();
        for p in c { if let Ok(d) = Definizione::leggi(&p) && trovate.iter().all(|x| x.id != d.id) { trovate.push(d) } }
    }
    // ours in the project's order, then the others by name
    trovate.sort_by_key(|d| (["wallpaper", "timer", "barra", "finestre", "midi"].iter().position(|x| *x == d.id).unwrap_or(9), d.nome.to_lowercase()));
    trovate
}

/// The first folder with a wrong `mod.toml`, and why: whoever writes a mod must be able to understand it.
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
            if !p.exists() { continue } // not in the public copy
            let d = Definizione::leggi(&p).unwrap();
            assert_eq!(d.id, m);
            assert_eq!(d.valori(&Valori::new())["riavvia"], true);
            // every text shown has a translation, except words that are the same in both languages
            for t in d.impostazioni.iter().flat_map(|c| [&c.nome, &c.descrizione, &c.pulsante].into_iter().chain(&c.opzioni).chain(c.voci.iter().map(|v| &v.nome))).chain([&d.descrizione]) {
                assert!(t.is_empty() || ["Video", "Volume"].contains(&t.as_str()) || d.en.contains_key(t), "manca la traduzione di {t:?}");
            }
        }
    }
    #[test]
    fn modello_valido() {
        let d = Definizione::leggi(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../template")).unwrap();
        assert_eq!((d.nome.as_str(), d.impostazioni.len(), d.valori(&Valori::new())["restart"].as_bool()), ("Big clock", 4, Some(true)));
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
    fn chiavi_nelle_due_lingue() {
        let it = "id='x'\nnome='X'\nprogramma='x.exe'\n[[impostazioni]]\nchiave='n'\nnome='N'\ntipo='numero'\nmin=1\nmax=9\npasso=2\npredefinito=3";
        let en = "id='x'\nname='X'\nprogram='x.exe'\n[[settings]]\nkey='n'\nname='N'\ntype='number'\nmin=1\nmax=9\nstep=2\ndefault=3";
        let [a, b] = [it, en].map(|t| format!("{:?}", Definizione::da_testo(t, Path::new(".")).unwrap()));
        assert_eq!(a, b);
    }
    #[test]
    fn dice_cosa_non_va() {
        let d = std::env::temp_dir().join(format!("rustyhub-sbagliata-{}", std::process::id()));
        std::fs::create_dir_all(d.join("mod/mia")).unwrap();
        std::fs::write(d.join("mod/mia/mod.toml"), "id = 'mia'\nnome = 'x'").unwrap();
        let e = sbagliata(&d).unwrap();
        assert!(e.starts_with("mia: ") && e.contains("program"), "{e}");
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
