//! The Rustyard catalogue inside RustyHub: downloaded only when it changes, and for each program it picks the right file for this PC.
use crate::{app::{self, Aggiunta, Esito, Installato, Proposta}, config::{AppScelta, Notizie}, downloads};
use rustyhub_mod::serde_json::{self, Value};
use std::{collections::{BTreeMap, HashMap, VecDeque}, path::{Path, PathBuf}};

const INDICE: &str = "https://rustyard.store/api/v1/index.json";
const PAGINE: &str = "https://rustyard.store/apps/";

#[derive(Clone, Default, Debug)]
pub struct Voce {
    pub id: String, pub nome: String, pub descrizione: String, pub categoria: String, pub licenza: String, pub versione: String,
    pub stelle: u64, pub rust: u64, pub sostituisce: Vec<String>, chiavi: String,
    pub finestra: bool, pub nuovo: bool, pub vulnerabile: bool,
    pub progetto: String, pub sito: String, icona: String,
    pub setup: bool, file: String, indirizzo: String, pub peso: u64, impronta: String,
}
#[derive(Default)]
pub struct Catalogo { pub voci: Vec<Voce>, ritirate: Vec<(String, String)> } // app and version, empty if it applies to all

/// The one from last time, without asking the network.
pub fn salvato(dati: &Path) -> Option<Catalogo> { leggi(&std::fs::read(dati.join("negozio").join("indice.json")).ok()?) }
/// If it hasn't changed, or the network is missing, the previous one is used.
pub fn carica(dati: &Path) -> Esito<Catalogo> {
    let d = dati.join("negozio");
    let (indice, segno) = (d.join("indice.json"), d.join("versione.txt"));
    let prima = salvato(dati);
    let etag = if prima.is_some() { std::fs::read_to_string(&segno).unwrap_or_default() } else { String::new() };
    match app::chiedi(INDICE, 64 << 20, Some(&etag), |_| {}) {
        Ok(Some((b, nuovo))) => {
            let Some(c) = leggi(&b) else { return prima.ok_or("Rustyard ha dato una risposta inattesa.".into()) };
            // the old mark goes first: if writing stops halfway it's downloaded again
            let _ = std::fs::create_dir_all(&d).and_then(|_| std::fs::write(&segno, "")).and_then(|_| std::fs::write(&indice, &b)).and_then(|_| std::fs::write(&segno, nuovo));
            Ok(c)
        }
        _ => prima.ok_or("Non riesco a collegarmi a Rustyard. Controlla la connessione.".into()),
    }
}
impl Catalogo {
    /// The added apps that the store has, with their entry.
    pub fn loro<'a>(&'a self, app: &'a BTreeMap<String, AppScelta>) -> impl Iterator<Item = (&'a String, &'a Voce)> { app.iter().filter_map(|(k, a)| Some((k, self.voci.iter().find(|v| v.stessa(a) && !v.siamo_noi())?))) }
    /// The program of the catalogue an installed one is, if it has a window. True if more than the name matches: some names are common words.
    fn riconosci(&self, x: &Installato) -> Option<(&Voce, bool)> {
        self.voci.iter().filter(|v| v.finestra && !v.siamo_noi() && [&v.nome, &v.id].iter().any(|n| stesso_nome(&x.nome, n))).map(|v| (v, v.prove(x))).max_by_key(|v| v.1)
    }
    /// The programs on this PC that are in the catalogue and aren't in RustyHub yet. Nothing leaves the PC.
    /// Portable ones are looked for on the disks, until `vivo` says no.
    pub fn gia_sul_pc(&self, dati: &Path, mie: &BTreeMap<String, AppScelta>, vivo: impl Fn() -> bool, mut trovata: impl FnMut(String, AppScelta, Certezza)) {
        let mut viste: Vec<&str> = vec![];
        for x in app::installati() {
            let Some((v, sicura)) = self.riconosci(&x) else { continue };
            if viste.contains(&v.id.as_str()) { continue }
            let Some(exe) = app::exe_di(&x) else { continue };
            let sua = mie.iter().find(|(_, a)| v.stessa(a) || exe.as_os_str().eq_ignore_ascii_case(&a.exe));
            if sua.is_some_and(|(k, a)| app::programma(dati, k, a).is_file()) { continue }
            viste.push(&v.id);
            // one whose program had gone missing goes back to its own place
            let k = sua.map_or_else(|| { let mut k = v.id.clone(); while mie.contains_key(&k) { k += "-pc" } k }, |s| s.0.clone());
            let mut a = v.proposta(&k).app;
            a.in_start = sua.and_then(|s| s.1.in_start);
            (a.nelle_nascoste, a.da, a.versione, a.exe, a.come_mod) = (sua.is_some_and(|s| s.1.nelle_nascoste), String::new(), x.versione, exe.display().to_string(), sua.and_then(|s| s.1.come_mod));
            a.notizie.origine.clear(); // we didn't download it
            trovata(k, a, if sicura { Certezza::Sicura } else { Certezza::Nome })
        }
        for (v, exe) in self.portatili(dischi(), &vivo) {
            if viste.contains(&v.id.as_str()) || app::installatore(&exe) { continue }
            let sua = mie.iter().find(|(_, a)| v.stessa(a) || exe.as_os_str().eq_ignore_ascii_case(&a.exe));
            if sua.is_some_and(|(k, a)| app::programma(dati, k, a).is_file()) { continue }
            viste.push(&v.id);
            let k = sua.map_or_else(|| { let mut k = v.id.clone(); while mie.contains_key(&k) { k += "-pc" } k }, |s| s.0.clone());
            let mut a = v.proposta(&k).app;
            let numero = app::versione_file(&exe);
            a.in_start = sua.and_then(|s| s.1.in_start);
            (a.nelle_nascoste, a.da, a.versione, a.exe, a.come_mod) = (sua.is_some_and(|s| s.1.nelle_nascoste), String::new(), numero.strip_suffix(".0").filter(|n| *n != "0.0.0").unwrap_or_default().into(), exe.display().to_string(), sua.and_then(|s| s.1.come_mod));
            a.notizie.origine.clear();
            trovata(k, a, Certezza::Portatile)
        }
    }
}
impl Catalogo {
    /// Programs with the name of one in the catalogue, in the folders where people keep them: the nearest to the root first. Only names are read.
    fn portatili<'a>(&'a self, radici: Vec<PathBuf>, vivo: &'a impl Fn() -> bool) -> impl Iterator<Item = (&'a Voce, PathBuf)> + 'a {
        let (mut da, mut pronti) = (radici.into_iter().map(|r| (r, 0)).collect::<VecDeque<_>>(), vec![]);
        std::iter::from_fn(move || loop {
            if let Some(x) = pronti.pop() { return Some(x) }
            if !vivo() { return None }
            if da.is_empty() { return None }
            // several folders at once: the disk spends its time waiting
            let ora: Vec<_> = da.drain(..da.len().min(256)).collect();
            let fatte: Vec<_> = std::thread::scope(|s| ora.chunks(ora.len().div_ceil(8)).map(|c| s.spawn(move || c.iter().map(|(d, l)| self.guarda(d, *l)).collect::<Vec<_>>())).collect::<Vec<_>>().into_iter().filter_map(|h| h.join().ok()).flatten().collect());
            for (cartelle, programmi) in fatte { da.extend(cartelle); pronti.extend(programmi) }
            pronti.reverse(); // they leave from the end
        })
    }
    /// One folder: those inside it still to look at, and the programs of the catalogue.
    fn guarda(&self, d: &Path, livello: u8) -> (Vec<(PathBuf, u8)>, Vec<(&Voce, PathBuf)>) {
        let (mut cartelle, mut programmi) = (vec![], vec![]);
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(t) = e.file_type() else { continue };
            let n = e.file_name().to_string_lossy().to_lowercase();
            if t.is_dir() {
                if livello < 6 && !n.starts_with(['.', '$']) && !SALTA.contains(&n.as_str()) { cartelle.push((e.path(), livello + 1)) }
            } else if t.is_file() && let Some(n) = n.strip_suffix(".exe") && let Some(v) = self.voci.iter().find(|v| v.finestra && !v.siamo_noi() && [&v.nome, &v.id].iter().any(|x| stesso_nome(n, x))) { programmi.push((v, e.path())) }
        }
        (cartelle, programmi)
    }
}
/// Windows, what it installs, and folders full of files that aren't programs to open.
const SALTA: [&str; 9] = ["windows", "windows.old", "program files", "program files (x86)", "programdata", "appdata", "system volume information", "node_modules", "target"];
/// The folders of winget and the fixed disks. Not USB sticks or network drives.
fn dischi() -> Vec<PathBuf> {
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    let winget = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(r"Microsoft\WinGet\Packages"));
    let si = unsafe { GetLogicalDrives() };
    winget.into_iter().chain((0..26u8).filter(|i| si >> i & 1 == 1).map(|i| format!(r"{}:\", (b'A' + i) as char)).filter(|r| unsafe { GetDriveTypeW(&windows_core::HSTRING::from(r)) } == 3).map(PathBuf::from)).collect()
}
/// How sure we are that it's the one of the catalogue.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Certezza { Sicura, Nome, Portatile }
/// "Arke 0.15.2 (x64)" is Arke, "Arke Tools" isn't.
fn stesso_nome(installato: &str, nome: &str) -> bool {
    let (i, n) = (app::codice(installato), app::codice(nome));
    let numero = |p: &str| p.trim_start_matches('v').starts_with(|c: char| c.is_ascii_digit());
    // without Latin letters nothing is left to compare
    nome.chars().any(|c| c.is_ascii_alphanumeric()) && i.strip_prefix(&n).is_some_and(|r| r.is_empty() || r.starts_with('-') && r.split('-').all(|p| p.is_empty() || numero(p) || ["x64", "x86", "arm64", "bit", "version", "user", "machine", "windows", "win", "win32", "win64", "pc", "msvc", "portable"].contains(&p)))
}
/// "example.com" from any address, with or without www.
fn dominio(u: &str) -> String { let u = u.to_lowercase(); let u = u.split_once("://").map_or(u.as_str(), |x| x.1); u.trim_start_matches("www.").split(['/', '?', '#', ':']).next().unwrap().into() }
/// Downloads the programs of the added apps into `dove`, one folder each, together with the catalogue: to install them without the Internet.
pub fn raccogli(dati: &Path, app: &BTreeMap<String, AppScelta>, dove: &Path, fase: impl Fn(&'static str, u64), avanza: impl Fn(u64)) -> Esito<()> {
    let c = carica(dati)?;
    for (k, v) in c.loro(app) {
        fase("Scarico i programmi…", v.peso);
        let b = app::scarica_giusto(&v.proposta(k), &avanza)?;
        std::fs::create_dir_all(dove.join(k)).and_then(|_| std::fs::write(dove.join(k).join(&v.impronta), b)).map_err(app::disco)?;
    }
    std::fs::create_dir_all(dove).and_then(|_| std::fs::copy(dati.join("negozio").join("indice.json"), dove.join("indice.json"))).map_err(app::disco)?;
    fase("Preparo il file…", 0);
    Ok(())
}
/// The catalogue of an imported file, the one its programs match. Online the current one is downloaded right after.
pub fn accogli(dati: &Path, indice: &Path) {
    let mio = dati.join("negozio").join("indice.json");
    if std::fs::read(indice).ok().and_then(|b| leggi(&b)).is_none() { return }
    let _ = std::fs::create_dir_all(mio.parent().unwrap()).and_then(|_| std::fs::write(mio.with_file_name("versione.txt"), "")).and_then(|_| std::fs::copy(indice, mio).map(|_| ()));
}
/// The id of a page of the catalogue.
pub fn id_di(pagina: &str) -> Option<&str> { pagina.strip_prefix(PAGINE).map(|x| x.trim_end_matches('/')).filter(|x| !x.is_empty()) }
/// The versions Rustyard withdrew because they're dangerous.
pub fn ritirata(dati: &Path, pagina: &str, versione: &str) -> bool {
    let Some(id) = id_di(pagina) else { return false };
    carica(dati).is_ok_and(|c| tolta(&c.ritirate, id, versione))
}
fn tolta(r: &[(String, String)], id: &str, versione: &str) -> bool { r.iter().any(|(a, v)| a == id && (v.is_empty() || v.trim_start_matches('v') == versione.trim_start_matches('v'))) }

fn leggi(b: &[u8]) -> Option<Catalogo> {
    let j: Value = serde_json::from_slice(b).ok()?;
    let s = |v: &Value| v.as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    let nomi: HashMap<&str, &str> = j["incumbents"].as_array()?.iter().filter_map(|i| Some((i["id"].as_str()?, i["name"].as_str()?))).collect();
    let ritirate: Vec<_> = j["blocked"].as_array().into_iter().flatten().map(|b| (s(&b["app"]), s(&b["version"]))).collect();
    let mut voci: Vec<Voce> = j["apps"].as_array()?.iter().filter_map(|a| {
        let (m, t) = (&a["manifest"], &a["meta"]);
        if t["archived"] == true || !t["platforms"].as_array()?.iter().any(|p| p == "windows") { return None }
        let (id, versione) = (s(&m["id"]), s(&t["latest_version"]));
        if id.is_empty() || id != app::codice(&id) || tolta(&ritirate, &id, &versione) { return None }
        let (f, setup) = file(&m["install"]["windows"], t["assets"].as_array()?)?;
        let (indirizzo, impronta) = (s(&f["url"]), s(&f["digest"]).strip_prefix("sha256:").unwrap_or_default().to_lowercase());
        // without a checksum there's no telling whether it's the real one
        if !indirizzo.starts_with("https://github.com/") || impronta.len() != 64 { return None }
        let sito = |v: &Value| Some(s(v)).filter(|u| u.starts_with("https://"));
        let progetto = app::progetto(&s(&m["repository"]))?;
        Some(Voce {
            nome: s(&m["name"]), descrizione: if m["description"].is_string() { s(&m["description"]) } else { s(&t["description"]) }, categoria: s(&m["category"]), licenza: s(&t["license"]),
            stelle: t["stars"].as_u64().unwrap_or(0), rust: t["rust_percent"].as_u64().unwrap_or(0),
            sostituisce: m["alternatives_to"].as_array().into_iter().flatten().map(|x| { let n = x.as_str().map_or_else(|| s(if x["id"].is_string() { &x["id"] } else { &x["name"] }), String::from); nomi.get(n.as_str()).map_or(n, |n| n.to_string()) }).collect(),
            chiavi: t["keywords"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(" ").to_lowercase(),
            finestra: m["gui"] == true, nuovo: t["new_project"] == true, vulnerabile: t["advisories"].as_array().is_some_and(|v| !v.is_empty()),
            sito: sito(&t["homepage"]).unwrap_or_default(), icona: sito(&m["icon"]).or(sito(&t["icon"])).unwrap_or_else(|| format!("https://github.com/{}.png?size=128", progetto.split('/').next().unwrap())),
            progetto, setup, file: s(&f["name"]), indirizzo, peso: f["size"].as_u64().unwrap_or(0), impronta, id, versione,
        })
    }).collect();
    voci.sort_by_key(|v| std::cmp::Reverse(v.stelle));
    Some(Catalogo { voci, ritirate })
}
/// The one Rustyard points to; otherwise an installer first, then a standalone program. True if it's an installer.
fn file<'a>(come: &Value, tutti: &'a [Value]) -> Option<(&'a Value, bool)> {
    if let Some(m) = come["asset_pattern"].as_str() {
        let suoi: Vec<Value> = tutti.iter().filter(|f| f["name"].as_str().is_some_and(|n| combacia(m, n))).cloned().collect();
        let setup = matches!(come["type"].as_str(), Some("exe" | "msi" | "installer"));
        // if there's more than one, the one for this processor
        let n = if suoi.len() == 1 { suoi.first() } else { app::scegli(&suoi, setup).or_else(|| app::scegli(&suoi, !setup)) }?["name"].as_str()?.to_string();
        if [".exe", ".msi", ".zip"].iter().any(|e| n.to_lowercase().ends_with(e)) { return tutti.iter().find(|f| f["name"] == n.as_str()).map(|f| (f, setup)) }
    }
    let solo = |f: &&Value| f["name"].as_str().is_some_and(|n| { let n = n.to_lowercase(); n.ends_with(".exe") || n.contains("win") });
    app::scegli(tutti, true).map(|f| (f, true)).or_else(|| app::scegli(tutti, false).filter(solo).map(|f| (f, false)))
}
/// "Alacritty-*-portable.exe": the asterisk stands for any text.
fn combacia(modello: &str, nome: &str) -> bool {
    let (m, mut n) = (modello.to_lowercase(), nome.to_lowercase());
    let p: Vec<&str> = m.split('*').collect();
    if p.len() == 1 { return m == n }
    let (Some(r), true) = (n.strip_prefix(p[0]).map(String::from), n.len() + 1 >= m.len()) else { return false };
    n = r;
    for x in &p[1..p.len() - 1] { let Some(i) = n.find(x) else { return false }; n = n[i + x.len()..].into(); }
    n.ends_with(p[p.len() - 1])
}

impl Voce {
    /// Something besides the name: its site, its project, its author or exactly the latest version.
    fn prove(&self, x: &Installato) -> bool {
        let (d, autore) = (dominio(&x.sito), self.progetto.split('/').next().unwrap_or_default());
        app::progetto(&x.sito).is_some_and(|p| p.eq_ignore_ascii_case(&self.progetto)) || !d.is_empty() && d != "github.com" && d == dominio(&self.sito)
            || !x.editore.is_empty() && x.editore.eq_ignore_ascii_case(autore) || app::numeri(&x.versione).is_some_and(|v| v.len() > 1 && Some(v) == app::numeri(&self.versione))
    }
    pub fn pagina(&self) -> String { format!("{PAGINE}{}/", self.id) }
    /// Is it this one, among the added apps?
    pub fn stessa(&self, a: &AppScelta) -> bool { a.notizie.catalogo == self.pagina() || app::suo_progetto(a).eq_ignore_ascii_case(&self.progetto) }
    /// RustyHub itself, which is in the catalogue too.
    pub fn siamo_noi(&self) -> bool { self.progetto.eq_ignore_ascii_case(crate::self_update::PROGETTO) }
    /// How well it matches the search words, already lowercase. Zero if one is missing.
    pub fn punti(&self, parole: &[&str]) -> u32 {
        let (n, d, r) = (self.nome.to_lowercase(), self.descrizione.to_lowercase(), self.sostituisce.join(" ").to_lowercase());
        let stretto = r.replace(' ', "");
        parole.iter().map(|w| if n.starts_with(w) { 9 } else if n.contains(w) { 7 } else if r.contains(w) || stretto.contains(w) { 6 } else if self.chiavi.contains(w) { 3 } else if d.contains(w) { 2 } else { 0 })
            .try_fold(0, |s, p| (p > 0).then_some(s + p)).unwrap_or(0)
    }
    fn proposta(&self, id: &str) -> Proposta {
        let app = AppScelta {
            nome: self.nome.clone(), descrizione: self.descrizione.clone(), licenza: self.licenza.clone(), versione: self.versione.trim_start_matches('v').into(),
            da: if self.setup { String::new() } else { self.progetto.clone() }, ruolo: self.sostituisce.first().cloned().unwrap_or_default(),
            notizie: Notizie { progetto: self.progetto.clone(), sito: self.sito.clone(), catalogo: self.pagina(), origine: self.indirizzo.clone(), stelle: self.stelle, rust: self.rust },
            ..Default::default()
        };
        Proposta { id: id.into(), app, file: self.file.clone(), indirizzo: self.indirizzo.clone(), peso: self.peso, impronta: self.impronta.clone(), rust: true }
    }
    pub fn installa(&self, dati: &Path, id: &str, fase: impl Fn(&'static str, u64), avanza: impl Fn(u64)) -> Esito<Aggiunta> {
        let p = self.proposta(id);
        fase("Scarico…", p.peso);
        let r = if self.setup { app::installa_setup(&p, fase, avanza) } else { app::installa(dati, &p, avanza) };
        if r.is_ok() { let _ = std::fs::remove_file(app::scorta(dati, &self.impronta)); }
        r
    }
    /// Just the file, in the Downloads folder, without opening it.
    pub fn salva(&self, avanza: impl Fn(u64)) -> Esito<PathBuf> {
        let b = app::scarica_giusto(&self.proposta(&self.id), avanza)?;
        let n = Path::new(&self.file).file_name().ok_or("Rustyard ha dato una risposta inattesa.")?;
        let f = downloads::libero(&n.to_string_lossy()).ok_or("Non riesco a scrivere sul disco.")?;
        std::fs::write(&f, b).map_err(app::disco)?;
        // as a browser does: this way Windows knows it comes from the Internet
        let _ = std::fs::write(format!("{}:Zone.Identifier", f.display()), format!("[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl={}\r\nHostUrl={}\r\n", self.pagina(), self.indirizzo));
        Ok(f)
    }
    /// The icon file, downloaded only once.
    pub fn immagine(&self, dati: &Path) -> Option<Vec<u8>> {
        let f = dati.join("negozio").join("icone").join(app::sha256(self.icona.as_bytes()));
        if let Ok(b) = std::fs::read(&f) { return Some(b) }
        let b = app::scarica(&self.icona, 8 << 20, |_| {}).ok()?;
        let _ = std::fs::create_dir_all(f.parent()?).and_then(|_| std::fs::write(&f, &b));
        Some(b)
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use rustyhub_mod::serde_json::json;
    fn voce(manifest: Value, file: &[&str]) -> Value {
        let mut m = json!({ "id": "coso", "name": "Coso", "repository": "https://github.com/a/Coso", "gui": true, "alternatives_to": ["vscode", "Altro"] });
        for (k, v) in manifest.as_object().unwrap() { m[k] = v.clone() }
        let f: Vec<Value> = file.iter().map(|n| json!({ "name": n, "url": format!("https://github.com/a/Coso/{n}"), "size": 5, "digest": format!("sha256:{}", "a".repeat(64)) })).collect();
        json!({ "manifest": m, "meta": { "platforms": ["windows"], "stars": 7, "latest_version": "v1.2", "assets": f, "advisories": [] } })
    }
    fn lista(app: Vec<Value>, bloccate: Value) -> Vec<Voce> { leggi(json!({ "apps": app, "blocked": bloccate, "incumbents": [{ "id": "vscode", "name": "VS Code" }] }).to_string().as_bytes()).unwrap().voci }
    #[test]
    fn sceglie_e_scarta() {
        let uno = |m: Value, f: &[&str]| lista(vec![voce(m, f)], json!([])).pop().map(|v| (v.file, v.setup));
        let x = |f: &str, s| Some((f.to_string(), s));
        assert_eq!(uno(json!({}), &["c-arm64-setup.exe", "c-x64-setup.exe", "c-win-x64.zip"]), x("c-x64-setup.exe", true));
        assert_eq!(uno(json!({}), &["c-win-x64.zip", "c-linux.zip"]), x("c-win-x64.zip", false));
        assert_eq!(uno(json!({}), &["c.zip"]), None); // it doesn't say which system it's for
        assert_eq!(uno(json!({ "install": { "windows": { "type": "zip", "asset_pattern": "c-*portable.zip" } } }), &["c-arm64-portable.zip", "c-x64-portable.zip", "c-setup.exe"]), x("c-x64-portable.zip", false));
        assert_eq!(uno(json!({ "install": { "windows": { "type": "exe", "asset_pattern": "c-*-instalador.exe" } } }), &["c-1-instalador.exe"]), x("c-1-instalador.exe", true));
        assert_eq!(uno(json!({ "install": { "windows": { "type": "exe", "asset_pattern": "Zed-*.exe" } } }), &["Zed-aarch64.exe", "Zed-x86_64.exe"]), x("Zed-x86_64.exe", true));
        assert_eq!(uno(json!({ "id": "../x" }), &["c-setup.exe"]), None);
        assert!(lista(vec![voce(json!({}), &["c-setup.exe"])], json!([{ "app": "coso" }])).is_empty());
        assert!(lista(vec![voce(json!({}), &["c-setup.exe"])], json!([{ "app": "coso", "version": "1.2" }])).is_empty());
        assert_eq!(lista(vec![voce(json!({}), &["c-setup.exe"])], json!([{ "app": "coso", "version": "1.1" }])).len(), 1);
    }
    #[test]
    fn ricerca_e_modelli() {
        let v = lista(vec![voce(json!({}), &["c-setup.exe"])], json!([])).pop().unwrap();
        assert_eq!(v.sostituisce, ["VS Code", "Altro"]);
        assert!(v.punti(&["vscode"]) > 0 && v.punti(&["cos"]) > v.punti(&["vscode"]) && v.punti(&["cos", "zzz"]) == 0);
        for (m, n, si) in [("a-*.exe", "A-1.exe", true), ("a-*-x.exe", "a-x.exe", false), ("a.exe", "a.exe", true), ("a*b*c", "a1b2c", true), ("a*b*c", "a1c", false)] { assert_eq!(combacia(m, n), si, "{m} {n}") }
    }
    #[test]
    fn riconosce_le_installate() {
        for (i, n, si) in [("Arke", "Arke", true), ("Arke 0.15.2 (x64)", "Arke", true), ("Arke Tools", "Arke", false), ("Arkeo", "Arke", false), ("Cloudflare WARP", "Warp", false), ("Foo version v2.1", "foo", true), ("程序", "应用", false)] { assert_eq!(stesso_nome(i, n), si, "{i}") }
        let v = Voce { id: "warp".into(), nome: "Warp".into(), versione: "v1.4.6".into(), progetto: "Tizio/warp".into(), sito: "https://www.warp.dev/x".into(), finestra: true, ..Default::default() };
        let x = |sito: &str, editore: &str, versione: &str| Installato { nome: "Warp".into(), sito: sito.into(), editore: editore.into(), versione: versione.into(), ..Default::default() };
        let c = Catalogo { voci: vec![v.clone()], ritirate: vec![] };
        let prova = |x: Installato| c.riconosci(&x).map(|r| r.1);
        for x in [x("http://warp.dev", "", ""), x("https://github.com/tizio/Warp", "", ""), x("", "tizio", ""), x("", "", "1.4.6")] { assert_eq!(prova(x), Some(true)) }
        for x in [x("", "", ""), x("https://github.com/altro/warp", "Altro", "1.4.5"), x("https://altro.dev", "", "")] { assert_eq!(prova(x), Some(false)) }
        // portable programs, by file name: folders of Windows and of other tools are skipped
        let d = std::env::temp_dir().join(format!("rustyhub-portatili-{}", std::process::id()));
        for f in [r"Giochi\warp_1.4.6_x64.exe", r"Giochi\warp-tools.exe", r"Windows\warp.exe", r".git\warp.exe"] { let f = d.join(f); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, "").unwrap(); }
        let trovate: Vec<_> = c.portatili(vec![d.clone()], &|| true).map(|x| x.1).collect();
        assert_eq!(trovate, [d.join(r"Giochi\warp_1.4.6_x64.exe")]);
        assert_eq!(c.portatili(vec![d.clone()], &|| false).count(), 0);
        std::fs::remove_dir_all(d).unwrap();
        // without a window there is nothing to open
        assert!(Catalogo { voci: vec![Voce { finestra: false, ..v }], ritirate: vec![] }.riconosci(&x("", "", "")).is_none());
    }
    #[test]
    fn riconosce_se_stesso() {
        let noi = |r: &str| lista(vec![voce(json!({ "repository": r }), &["c-setup.exe"])], json!([])).pop().unwrap().siamo_noi();
        assert!(noi("https://github.com/lKuroiKage/RustyHub") && noi("https://github.com/lkuroikage/rustyhub"));
        assert!(!noi("https://github.com/altri/RustyHub"));
    }
    #[test]
    fn rilegge_il_salvato() {
        let d = std::env::temp_dir().join(format!("rustyhub-salvato-{}", std::process::id()));
        assert!(salvato(&d).is_none());
        std::fs::create_dir_all(d.join("negozio")).unwrap();
        let scrivi = |t: &str| std::fs::write(d.join("negozio").join("indice.json"), t).unwrap();
        scrivi("{ half a fi");
        assert!(salvato(&d).is_none());
        scrivi(&json!({ "apps": [voce(json!({}), &["c-setup.exe"])], "blocked": [], "incumbents": [] }).to_string());
        assert_eq!(salvato(&d).unwrap().voci.len(), 1);
        std::fs::remove_dir_all(d).unwrap();
    }
    /// The real catalogue: cargo test -p rustyhub catalogo_vero -- --ignored --nocapture
    #[test]
    #[ignore]
    fn catalogo_vero() {
        let d = std::env::temp_dir().join(format!("rustyhub-negozio-{}", std::process::id()));
        for _ in 0..2 { let t = std::time::Instant::now(); let c = carica(&d).unwrap(); println!("{} voci, {} con finestra, {} ritirate, {:?}", c.voci.len(), c.voci.iter().filter(|v| v.finestra).count(), c.ritirate.len(), t.elapsed()); }
        let c = carica(&d).unwrap();
        for i in ["arke", "argus", "zed", "palisades", "metaforge", "rustdeskforge", "opentaskbar", "alacritty"] { let v = c.voci.iter().find(|v| v.id == i).unwrap(); println!("{i}: {} setup={} {}", v.file, v.setup, v.sostituisce.join(", ")); }
        std::fs::remove_dir_all(d).unwrap();
    }
}
