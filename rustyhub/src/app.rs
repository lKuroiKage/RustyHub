//! Apps: complete programs by other authors. RustyHub downloads them from their official GitHub page, checks the checksum,
//! opens them, updates them on request and removes them. Nothing is downloaded without confirmation.
use crate::{config::{AppScelta, Notizie}, downloads};
use rustyhub_mod::belongs_to;
use rustyhub_mod::serde_json::{self, Value};
use std::{ffi::c_void, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command};
use windows::Win32::{Foundation::*, Graphics::Gdi::*, Networking::WinHttp::*, Security::Cryptography::*, Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW}, System::{ProcessStatus::EnumProcesses, Registry::*, RemoteDesktop::ProcessIdToSessionId, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}};
use windows_core::*;

/// Suggested: address, description in Italian and in English, what it replaces.
pub const CONSIGLIATE: [(&str, &str, &str, &str); 3] = [
    ("Koimsurai/Arke", "Gestore di file veloce", "Fast file explorer", "File Explorer"),
    ("Ray-lea/Argus", "Gestione attività moderna", "Modern task manager", "Windows Task Manager"),
    ("gelenmedya/rustyfiles", "Gestore di file con schede e anteprime", "File manager with tabs and previews", "File Explorer"),
];
/// Finds files left after uninstalling. Downloaded only if the user asks; if it disappeared, RIMASTI_ALTRI lists alternatives.
pub const RIMASTI: &str = "5wi5wi/RBU-Rust-Bulk-Uninstaller";
pub const RIMASTI_ALTRI: &str = "https://rustyard.store/alternatives/revo-uninstaller/";
const MASSIMO: u64 = 600 << 20;
pub type Esito<T> = std::result::Result<T, String>;

/// What's shown before downloading.
#[derive(Clone, Debug, PartialEq)]
pub struct Proposta { pub id: String, pub app: AppScelta, pub file: String, pub indirizzo: String, pub peso: u64, pub impronta: String, pub rust: bool }
/// What was inside the added file.
#[derive(Debug, PartialEq)]
pub enum Aggiunta { App(String, AppScelta), Mod(String), Gia(String, String) } // Gia: nothing to install, it already has this version

pub fn codice(nome: &str) -> String {
    let s: String = nome.to_lowercase().chars().map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { '-' }).collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "app".into() } else { s }
}
/// "author/project" from a GitHub address, or already written that way.
pub fn progetto(testo: &str) -> Option<String> {
    let t = testo.trim().trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.");
    let t = match t.strip_prefix("github.com/") { Some(x) => x, None if t.matches('/').count() == 1 => t, None => return None };
    let mut p = t.split(['/', '?', '#']).filter(|x| !x.is_empty());
    let (a, b) = (p.next()?, p.next()?.trim_end_matches(".git"));
    let bene = |x: &str| !x.is_empty() && x != "." && x != ".." && x.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c));
    (bene(a) && bene(b) && !a.contains('.')).then(|| format!("{a}/{b}"))
}

/// The right file for this PC: 64-bit Windows. Without installation a single .exe first, then a .zip; with `setup` only installers.
pub fn scegli(file: &[Value], setup: bool) -> Option<&Value> {
    let punti = |f: &Value| -> Option<i32> {
        let n = f["name"].as_str()?.to_lowercase();
        let ha = |v: &[&str]| v.iter().any(|x| n.contains(x));
        if !(n.ends_with(".exe") || n.ends_with(if setup { ".msi" } else { ".zip" })) || ha(&["setup", "install"]) != setup && !n.ends_with(".msi") || ha(&["arm", "aarch", "linux", "mac", "osx", "darwin", "delta", "symbols", "pdb", "debug", "source", "i686", "x86-", "win32"]) { return None }
        Some(n.ends_with(".exe") as i32 * 4 + ha(&["x64", "x86_64", "amd64", "win64"]) as i32 * 2 + ha(&["portable", "win"]) as i32)
    };
    file.iter().filter_map(|f| Some((punti(f)?, f))).rev().max_by_key(|x| x.0).map(|x| x.1)
}
fn proposta(repo: &str, info: &Value, ultima: &Value, setup: bool) -> Esito<Proposta> {
    let f = scegli(ultima["assets"].as_array().map_or(&[], |v| v), setup).ok_or(if setup { "Questo progetto non offre un installatore per Windows." } else { "Questo progetto non offre una versione per Windows senza installazione." })?;
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let indirizzo = s(&f["browser_download_url"]);
    if !indirizzo.starts_with("https://github.com/") { return Err("GitHub ha dato una risposta inattesa.".into()) }
    let peso = f["size"].as_u64().unwrap_or(0);
    if peso > MASSIMO { return Err("Il file è troppo grande.".into()) }
    let nome = s(&info["name"]);
    let nota = CONSIGLIATE.iter().find(|c| c.0 == repo);
    Ok(Proposta {
        id: codice(&nome), file: s(&f["name"]), indirizzo, peso,
        impronta: s(&f["digest"]).strip_prefix("sha256:").unwrap_or_default().to_lowercase(),
        rust: info["language"] == "Rust",
        app: AppScelta { come_mod: None, nelle_nascoste: false, in_start: None, ruolo: String::new(),
            descrizione: nota.map_or_else(|| s(&info["description"]), |c| c.1.into()), en: nota.map_or(String::new(), |c| c.2.into()),
            licenza: s(&info["license"]["spdx_id"]).replace("NOASSERTION", ""), da: repo.into(), versione: s(&ultima["tag_name"]).trim_start_matches('v').into(), exe: String::new(), nome,
            notizie: Notizie { origine: s(&f["browser_download_url"]), ..da_github(info) },
        },
    })
}
pub fn cerca(repo: &str, setup: bool) -> Esito<Proposta> {
    let leggi = |coda: &str| -> Esito<Value> { serde_json::from_slice(&scarica(&format!("https://api.github.com/repos/{repo}{coda}"), 8 << 20, |_| {})?).map_err(|_| "GitHub ha dato una risposta inattesa.".into()) };
    let info = leggi("")?;
    // GitHub follows projects that change name: the saved address stays the real one
    let repo = info["full_name"].as_str().unwrap_or(repo).to_string();
    let mut p = proposta(&repo, &info, &leggi("/releases/latest")?, setup)?;
    p.app.ruolo = ruolo_di(&p.app.nome, &repo);
    Ok(p)
}

fn testo(v: &Value) -> String { v.as_str().unwrap_or_default().trim().into() }
/// Only real addresses: they end up in a button.
fn sito(v: &Value) -> String { let t = testo(v); if t.starts_with("https://") { t } else { String::new() } }
/// What it replaces according to Rustyard: first what it replaces completely.
fn sostituisce(i: &Value) -> String { i["replaces"].as_array().and_then(|v| v.iter().find(|x| x["relation"] == "direct").or(v.first())).map_or(String::new(), |x| testo(&x["name"])) }
/// For a GitHub project: GitHub doesn't say, Rustyard does if it knows it.
fn ruolo_di(nome: &str, progetto_suo: &str) -> String { catalogo(&codice(nome)).filter(|i| progetto(&testo(&i["repository"])).is_some_and(|p| p.eq_ignore_ascii_case(progetto_suo))).map_or(String::new(), |i| sostituisce(&i)) }
/// The saved one, or what's already known without the network.
pub fn ruolo(a: &AppScelta) -> String { if a.ruolo.is_empty() { CONSIGLIATE.iter().find(|c| c.0.split('/').nth(1).is_some_and(|n| n.eq_ignore_ascii_case(&a.nome))).map_or(String::new(), |c| c.3.into()) } else { a.ruolo.clone() } }
fn da_github(i: &Value) -> Notizie { Notizie { progetto: testo(&i["full_name"]), sito: sito(&i["homepage"]), stelle: i["stargazers_count"].as_u64().unwrap_or(0), ..Default::default() } }
fn da_rustyard(i: &Value) -> Notizie {
    Notizie { progetto: progetto(&testo(&i["repository"])).unwrap_or_default(), sito: sito(&i["homepage"]), catalogo: sito(&i["page"]), stelle: i["stars"].as_u64().unwrap_or(0), rust: i["rust_percent"].as_u64().unwrap_or(0), ..Default::default() }
}
fn json(indirizzo: &str) -> Option<Value> { serde_json::from_slice(&scarica(indirizzo, 8 << 20, |_| {}).ok()?).ok() }
fn catalogo(id: &str) -> Option<Value> { json(&format!("https://rustyard.store/api/v1/apps/{id}.json")).filter(|v| v["id"].is_string()) }
/// "arke.page" from "https://arke.page/x". It also becomes a file name.
pub fn host(u: &str) -> Option<&str> { u.strip_prefix("https://")?.split(['/', '?', '#']).next().filter(|h| h.contains('.') && !h.contains("..") && h.bytes().all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))) }
/// A website's icon, downloaded only once.
pub fn icona_sito(dati: &Path, host: &str) -> Option<image::RgbaImage> {
    let f = dati.join("siti").join(host);
    let b = match std::fs::read(&f) { Ok(b) => b, Err(_) => scarica(&format!("https://{host}/favicon.ico"), 1 << 20, |_| {}).ok()? };
    let i = image::load_from_memory(&b).ok()?;
    if !f.exists() { let _ = std::fs::create_dir_all(f.parent()?); let _ = std::fs::write(&f, &b); }
    Some(i.thumbnail(64, 64).into_rgba8())
}
/// "arke" from "https://rustyard.store/apps/arke/".
fn nel_catalogo(u: &str) -> Option<&str> { u.strip_prefix("https://rustyard.store/apps/")?.split('/').next().filter(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c)) && !x.contains("..")) }
fn riempi(a: &mut AppScelta, i: &Value, n: Notizie) {
    if a.descrizione.is_empty() { a.descrizione = testo(&i["description"]) }
    if a.licenza.is_empty() { a.licenza = i["license"].as_str().or_else(|| i["license"]["spdx_id"].as_str()).unwrap_or_default().replace("NOASSERTION", "") }
    if a.ruolo.is_empty() { a.ruolo = sostituisce(i) }
    if a.ruolo.is_empty() && n.catalogo.is_empty() && !n.progetto.is_empty() { a.ruolo = ruolo_di(&a.nome, &n.progetto) }
    a.notizie = Notizie { origine: std::mem::take(&mut a.notizie.origine), ..n };
}
/// After installing: where the file came from and what's known about it. If the network is missing it doesn't matter.
fn completa(a: &mut AppScelta, [pagina, file]: [String; 2]) {
    // the page, if it says which app it is; the address of GitHub files expires after a few minutes instead
    a.notizie.origine = if pagina.trim_end_matches('/').matches('/').count() > 2 || file.is_empty() || file.contains("githubusercontent.com/") { pagina.clone() } else { file };
    if let Some(i) = nel_catalogo(&pagina).and_then(catalogo) { return riempi(a, &i, da_rustyard(&i)) }
    if pagina.starts_with("https://github.com/") && let Some(i) = progetto(&pagina).and_then(|p| json(&format!("https://api.github.com/repos/{p}"))) { riempi(a, &i, da_github(&i)) }
}
/// For an installed app, on request: from the project if known, otherwise from the name.
pub fn informazioni(mut a: AppScelta) -> Esito<AppScelta> {
    if !a.da.is_empty() && let Some(i) = json(&format!("https://api.github.com/repos/{}", a.da)) { riempi(&mut a, &i, da_github(&i)); return Ok(a) }
    let i = catalogo(&codice(&a.nome)).filter(|i| testo(&i["name"]).eq_ignore_ascii_case(&a.nome)).ok_or("Rustyard non conosce questa app.")?;
    riempi(&mut a, &i, da_rustyard(&i));
    Ok(a)
}

/// "v1.2.0-beta" becomes [1, 2]: trailing zeros don't count.
pub fn numeri(v: &str) -> Option<Vec<u64>> {
    let mut n = v.trim().trim_start_matches(['v', 'V']).split(['-', '+', ' ']).next()?.split('.').map(|p| p.parse().ok()).collect::<Option<Vec<u64>>>()?;
    while n.last() == Some(&0) { n.pop(); }
    Some(n)
}
pub fn piu_nuova(ultima: &str, mia: &str) -> bool { matches!((numeri(ultima), numeri(mia)), (Some(a), Some(b)) if a > b) }
/// The current version according to Windows: many apps update by themselves.
fn versione_ora(a: &AppScelta) -> String {
    if nostra(a) { return a.versione.clone() }
    voce(a).map(|x| x.versione).filter(|v| !v.is_empty()).unwrap_or_else(|| a.versione.clone())
}
/// As above, for apps that update without telling Windows: the number written in the program counts only if it's exactly the latest version, since many leave a wrong one there.
pub fn versione_vera(a: &AppScelta, exe: &Path, ultima: &str) -> String {
    let v = versione_ora(a);
    if piu_nuova(ultima, &v) && numeri(&versione_file(exe)) == numeri(ultima) { ultima.trim().trim_start_matches(['v', 'V']).into() } else { v }
}
/// The version written in a program, empty if there's none.
pub fn versione_file(p: &Path) -> String { unsafe {
    let p = HSTRING::from(p);
    let mut b = vec![0u8; GetFileVersionInfoSizeW(&p, None) as usize];
    if b.is_empty() || GetFileVersionInfoW(&p, None, b.len() as u32, b.as_mut_ptr() as _).is_err() { return String::new() }
    let (mut i, mut l) = (std::ptr::null_mut(), 0);
    if !VerQueryValueW(b.as_ptr() as _, w!(r"\"), &mut i, &mut l).as_bool() || (l as usize) < size_of::<VS_FIXEDFILEINFO>() { return String::new() }
    let i = (i as *const VS_FIXEDFILEINFO).read_unaligned();
    format!("{}.{}.{}.{}", i.dwFileVersionMS >> 16, i.dwFileVersionMS & 0xffff, i.dwFileVersionLS >> 16, i.dwFileVersionLS & 0xffff)
} }
/// Its entry in "Installed apps": valid only if it leads to the same program.
fn voce(a: &AppScelta) -> Option<Installato> {
    let suo = |p: &Path| p.as_os_str().eq_ignore_ascii_case(&a.exe);
    installati().into_iter().find(|x| suo(Path::new(x.icona.split(',').next().unwrap().trim_matches('"'))) || codice(&x.nome) == codice(&a.nome) && exe_di(x).is_some_and(|p| suo(&p)))
}
/// Windows knows it: its installer can update it. Otherwise it's a portable program, and an installer would put a second one next to it.
pub fn installata(a: &AppScelta) -> bool { voce(a).is_some() }
/// Program and arguments from the uninstall command, which is written in many different ways.
fn comando(c: &str) -> Option<(PathBuf, String)> {
    let c = c.trim();
    let (p, resto) = if let Some(x) = c.strip_prefix('"') { x.split_once('"')? } else {
        // without quotes the path may have spaces: it ends at the first ".exe" that exists
        let fine: Vec<usize> = c.to_ascii_lowercase().match_indices(".exe").map(|x| x.0 + 4).filter(|i| c[*i..].is_empty() || c[*i..].starts_with(' ')).collect();
        let i = fine.iter().find(|i| Path::new(&c[..**i]).is_file()).or(fine.first()).copied().unwrap_or(c.find(' ').unwrap_or(c.len()));
        c.split_at(i)
    };
    if p.is_empty() { return None }
    let resto = resto.trim();
    if ["msiexec", "msiexec.exe"].iter().any(|m| p.eq_ignore_ascii_case(m)) || p.to_lowercase().ends_with(r"\system32\msiexec.exe") {
        // with /I it would open the change dialog, not the removal
        let codice = resto.split_once('{').and_then(|x| x.1.split_once('}')).map(|x| x.0)?;
        return Some((PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\msiexec.exe"), format!("/X{{{codice}}}")))
    }
    Some((p.into(), resto.into()))
}
/// Starts the app's uninstaller, with its own windows, and waits. False if the app is still there at the end.
pub fn disinstalla(a: &AppScelta) -> Esito<bool> {
    let x = voce(a).ok_or("Windows non conosce un disinstallatore per quest’app.")?;
    let (p, argomenti) = comando(&x.disinstalla).ok_or("Windows non conosce un disinstallatore per quest’app.")?;
    let prima: Vec<u32> = processi().into_iter().map(|p| p.0).collect();
    avvia_e_aspetta(&p, &argomenti).map_err(|_| "Disinstallazione non avviata.")?;
    // many go on from a copy in a temporary folder, to be able to delete themselves too
    let continua = || processi().iter().any(|(n, p)| !prima.contains(n) && p.contains(r"\temp\"));
    let ce = || installati().iter().any(|y| y.chiave == x.chiave && !y.nome.is_empty());
    let mut fermo = 0;
    for _ in 0..3600 {
        let ancora = continua();
        if !ancora && !ce() { return Ok(true) }
        fermo = if ancora { 0 } else { fermo + 1 };
        if fermo > 8 { break }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Ok(!ce())
}
/// The installed version and, if there's a newer one, which and where to get it. Then what it replaces, if unknown. Asks only those already known to publish it, and downloads nothing. Without `chiedi` it only looks at the PC.
pub fn aggiornamento(a: &AppScelta, exe: &Path, chiedi: bool) -> (String, Option<(String, String)>, String) {
    let mia = versione_ora(a);
    if !chiedi { return (mia, None, String::new()) }
    let progetto = suo_progetto(a);
    let mut serve = String::new();
    let ultima = if let Some(i) = nel_catalogo(&a.notizie.catalogo).and_then(catalogo) { if a.ruolo.is_empty() { serve = sostituisce(&i) } Some((testo(&i["latest_version"]), a.notizie.catalogo.clone())) }
        else if !progetto.is_empty() { json(&format!("https://api.github.com/repos/{progetto}/releases/latest")).map(|i| (testo(&i["tag_name"]), format!("https://github.com/{progetto}/releases/latest"))) }
        else { None };
    let mia = ultima.as_ref().map_or(mia, |u| versione_vera(a, exe, &u.0));
    let nuova = ultima.filter(|u| piu_nuova(&u.0, &mia)).map(|(v, u)| (v.trim_start_matches('v').to_string(), u));
    (mia, nuova, serve)
}

struct Rete(*mut c_void);
impl Drop for Rete { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }
pub fn scarica(indirizzo: &str, massimo: u64, avanza: impl Fn(u64)) -> Esito<Vec<u8>> { chiedi(indirizzo, massimo, None, avanza)?.map(|x| x.0).ok_or("GitHub ha dato una risposta inattesa.".into()) }
/// With `etag`, even empty, the file arrives compressed and comes back with its mark. None if it's still the one already downloaded.
pub fn chiedi(indirizzo: &str, massimo: u64, etag: Option<&str>, avanza: impl Fn(u64)) -> Esito<Option<(Vec<u8>, String)>> {
    // in tests, a file from here instead of the one online
    if std::env::var_os("RUSTYHUB_TEST").is_some() && let Some(d) = std::env::var_os("RUSTYHUB_NET") && let Ok(b) = std::fs::read(Path::new(&d).join(indirizzo.rsplit('/').next().unwrap_or_default())) {
        for i in 1..=20 { std::thread::sleep(std::time::Duration::from_millis(100)); avanza(b.len() as u64 * i / 20) }
        return Ok(Some((b, String::new())))
    }
    unsafe {
    let no = |_| "Non riesco a collegarmi a GitHub.".to_string();
    let (casa, via) = indirizzo.strip_prefix("https://").and_then(|x| x.split_once('/')).ok_or("Indirizzo non valido.")?;
    let apri = |h: *mut c_void| if h.is_null() { Err("Non riesco a collegarmi a GitHub.".to_string()) } else { Ok(Rete(h)) };
    let s = apri(WinHttpOpen(w!("windows-app"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
    let c = apri(WinHttpConnect(s.0, &HSTRING::from(casa), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
    let r = apri(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(format!("/{via}")), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
    let mut testa = None;
    if let Some(e) = etag {
        WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DECOMPRESSION, Some(&WINHTTP_DECOMPRESSION_FLAG_GZIP.to_ne_bytes())).map_err(no)?;
        if !e.is_empty() { testa = Some(format!("If-None-Match: {}", e.trim()).encode_utf16().collect::<Vec<u16>>()) }
    }
    WinHttpSendRequest(r.0, testa.as_deref(), None, 0, 0, 0).map_err(no)?;
    WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(no)?;
    let (mut stato, mut l) = (0u32, 4u32);
    WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut stato as *mut _ as _), &mut l, std::ptr::null_mut()).map_err(no)?;
    match stato { 200 => {} 304 => return Ok(None), 404 => return Err("Progetto non trovato, o senza versioni pubblicate.".into()), 403 | 429 => return Err("GitHub ha ricevuto troppe richieste. Riprova tra un’ora.".into()), _ => return Err("GitHub ha dato una risposta inattesa.".into()) }
    let mut segno = String::new();
    if etag.is_some() {
        let (mut t, mut l) = ([0u16; 256], 512u32);
        if WinHttpQueryHeaders(r.0, WINHTTP_QUERY_ETAG, None, Some(t.as_mut_ptr() as _), &mut l, std::ptr::null_mut()).is_ok() { segno = String::from_utf16_lossy(&t[..l as usize / 2]) }
    }
    let (mut o, mut b) = (vec![], vec![0u8; 256 << 10]);
    loop {
        let mut n = 0;
        WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n).map_err(no)?;
        if n == 0 { return Ok(Some((o, segno))) }
        o.extend_from_slice(&b[..n as usize]);
        if o.len() as u64 > massimo { return Err("Il file è troppo grande.".into()) }
        avanza(o.len() as u64);
    }
} }
pub fn sha256(d: &[u8]) -> String { unsafe {
    let mut h = [0u8; 32];
    if BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, d, &mut h).is_err() { return String::new() }
    h.iter().map(|b| format!("{b:02x}")).collect()
} }

/// The programs of an imported file, still to be installed. Their checksum is their name.
pub fn scorta(dati: &Path, impronta: &str) -> PathBuf { dati.join("programmi").join(impronta) }
pub fn scarica_giusto(p: &Proposta, avanza: impl Fn(u64)) -> Esito<Vec<u8>> {
    // without a checksum there's no telling whether it's the real one
    if p.impronta.is_empty() { return Err("Nessuna impronta pubblicata: non posso controllare che il file sia integro.".into()) }
    let giusto = |b: &[u8]| b.len() as u64 == p.peso && sha256(b) == p.impronta;
    // it may have come with an imported file
    if let Ok(b) = std::fs::read(scorta(&crate::config::dati(), &p.impronta)) && giusto(&b) { avanza(p.peso); return Ok(b) }
    let b = scarica(&p.indirizzo, MASSIMO, avanza)?;
    if !giusto(&b) { return Err("Il file scaricato non corrisponde a quello pubblicato. Non l’ho installato.".into()) }
    Ok(b)
}
/// The project to get new versions from, empty if unknown.
pub fn suo_progetto(a: &AppScelta) -> &str { if a.da.is_empty() { &a.notizie.progetto } else { &a.da } }
/// Brings an app to the latest version, from its GitHub project. `fase` says what it's doing and how much there is to download.
pub fn aggiorna(dati: &Path, id: &str, a: &AppScelta, fase: impl Fn(&'static str, u64), avanza: impl Fn(u64)) -> Esito<Aggiunta> {
    let mut p = cerca(suo_progetto(a), !nostra(a))?;
    // many apps update by themselves, even while it's downloading here
    let gia = || Some(versione_vera(a, &programma(dati, id, a), &p.app.versione)).filter(|v| !piu_nuova(&p.app.versione, v)).map(|v| Aggiunta::Gia(id.into(), v));
    if let Some(x) = gia() { return Ok(x) }
    if crate::catalog::ritirata(dati, &a.notizie.catalogo, &p.app.versione) { return Err("Rustyard ha ritirato questa versione perché non è sicura. Resta quella che hai.".into()) }
    fase("Scarico…", p.peso);
    let b = scarica_giusto(&p, avanza)?;
    if let Some(x) = gia() { return Ok(x) }
    if nostra(a) {
        p.id = id.into();
        return metti(dati, &p, &b).map(|x| match x { Aggiunta::App(_, n) => Aggiunta::App(id.into(), AppScelta { versione: n.versione, exe: n.exe, ..a.clone() }), x => x })
    }
    fase("Installo…", 0);
    esegui_aggiornamento(id, a, &p.file, &b)
}
/// As above, for an installed app: it succeeds only if Windows says the version changed.
fn esegui_aggiornamento(id: &str, a: &AppScelta, nome: &str, b: &[u8]) -> Esito<Aggiunta> {
    let prima = versione_ora(a);
    esegui_setup(nome, b, || Some(versione_ora(a)).filter(|v| piu_nuova(v, &prima)))?
        .map(|versione| Aggiunta::App(id.into(), AppScelta { versione, ..a.clone() })).ok_or("L’aggiornamento non è stato completato. C’è ancora la versione di prima.".into())
}
/// Downloads an installer, runs it and finds what it installed.
pub fn installa_setup(p: &Proposta, fase: impl Fn(&'static str, u64), avanza: impl Fn(u64)) -> Esito<Aggiunta> {
    let b = scarica_giusto(p, avanza)?;
    fase("Installo…", 0);
    let (id, prima) = (codice(&p.app.nome), installati());
    let (x, exe) = esegui_setup(&p.file, &b, || installato_da(&id, &prima, &installati()).and_then(|x| exe_di(&x).map(|e| (x, e))))?.ok_or("L’installazione non è stata completata.")?;
    Ok(Aggiunta::App(p.id.clone(), AppScelta { versione: if x.versione.is_empty() { p.app.versione.clone() } else { x.versione }, exe: exe.display().to_string(), ..p.app.clone() }))
}
/// Runs an installer that has already been checked, waits for `fatto` to say something and then puts it in the Recycle Bin.
fn esegui_setup<T>(nome: &str, b: &[u8], fatto: impl Fn() -> Option<T>) -> Esito<Option<T>> {
    let d = std::env::temp_dir().join(format!("rustyhub-setup-{}-{}", std::process::id(), codice(nome)));
    std::fs::create_dir_all(&d).map_err(disco)?;
    let f = d.join(Path::new(nome).file_name().ok_or("GitHub ha dato una risposta inattesa.")?);
    let r = std::fs::write(&f, b).map_err(disco).and_then(|_| if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("msi")) {
        let m = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\msiexec.exe");
        avvia_e_aspetta(&m, &format!("/i \"{}\" /passive /norestart", f.display()))
    } else { avvia_e_aspetta(&f, silenzioso(b)) });
    let mut o = None;
    // some installers close shortly before they've finished
    if r.is_ok() { for i in 0..20 { if i > 0 { std::thread::sleep(std::time::Duration::from_millis(500)) } o = fatto(); if o.is_some() { break } } }
    if nel_cestino(&f) { let _ = std::fs::remove_dir(&d); }
    r.map(|_| o)
}
/// How to ask an installer to work by itself: NSIS and Inno Setup. The others show their windows.
fn silenzioso(b: &[u8]) -> &'static str {
    let ha = |s: &[u8]| b[..b.len().min(4 << 20)].windows(s.len()).any(|x| x == s);
    if ha(b"NullsoftInst") { "/S" } else if ha(b"JR.Inno.Setup") || ha(b"Inno Setup Setup Data") { "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART" } else { "" }
}

/// Downloads, checks and puts it in place.
pub fn installa(dati: &Path, p: &Proposta, avanza: impl Fn(u64)) -> Esito<Aggiunta> { metti(dati, p, &scarica_giusto(p, avanza)?) }
fn metti(dati: &Path, p: &Proposta, b: &[u8]) -> Esito<Aggiunta> {
    let prova = dati.join("app").join(format!("{}.nuovo", p.id));
    let r = (|| {
        let _ = std::fs::remove_dir_all(&prova);
        std::fs::create_dir_all(&prova).map_err(disco)?;
        let f = prova.join(if p.file.to_lowercase().ends_with(".zip") { "scaricato.zip".into() } else { format!("{}.exe", p.id) });
        std::fs::write(&f, b).map_err(disco)?;
        if f.extension().is_some_and(|e| e == "zip") { estrai(&f, &prova)?; std::fs::remove_file(&f).map_err(disco)?; }
        sistema(dati, &prova, &p.id, p.app.clone())
    })();
    let _ = std::fs::remove_dir_all(&prova);
    r
}
/// A file from the PC: an installer is run, any other .exe stays where it is, a .zip is copied into RustyHub's folder.
pub fn dal_pc(dati: &Path, f: &Path) -> Esito<Aggiunta> { aggiungi(dati, f).map(|x| match x { Aggiunta::App(id, mut a) => { completa(&mut a, downloads::indirizzi(f)); Aggiunta::App(id, a) } x => x }) }
/// What a dropped or chosen file is, to show it before adding it.
#[derive(Debug)]
pub struct Trascinata { pub file: PathBuf, pub id: Option<String>, pub nome: String, pub descrizione: String, pub setup: bool, pub icona: Option<Vec<u8>> } // id: only for mods
pub fn riconosci(dati: &Path, f: &Path) -> Esito<Trascinata> {
    let nome = f.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let da_mod = |d: &Path| crate::definition::Definizione::leggi(d).map_err(|_| "Il file mod.toml di questa mod non è valido.".to_string())
        .map(|m| Trascinata { file: f.into(), icona: std::fs::read(d.join(&m.icona)).ok(), id: Some(m.id), nome: m.nome, descrizione: m.descrizione, setup: false });
    if f.is_dir() { return if f.join("mod.toml").is_file() { da_mod(f) } else { Err("In questa cartella non c’è una mod: manca mod.toml.".into()) } }
    let tipo = f.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if !["exe", "msi", "zip"].contains(&tipo.as_str()) { return Err("Serve un file .exe, .msi o .zip, oppure la cartella di una mod.".into()) }
    if tipo != "zip" { return Ok(Trascinata { setup: installatore(f), icona: if tipo == "exe" { icona(f) } else { None }, file: f.into(), id: None, nome, descrizione: String::new() }) }
    let prova = dati.join("app").join(format!("{}.guardo", codice(&nome)));
    let _ = std::fs::remove_dir_all(&prova);
    let r = std::fs::create_dir_all(&prova).map_err(disco).and_then(|_| estrai(f, &prova)).and_then(|_| {
        if let Some(d) = mod_in(&prova) { return da_mod(&d) }
        let exe = programma_in(&prova, &codice(&nome)).ok_or("Qui dentro non c’è un programma.")?;
        Ok(Trascinata { file: f.into(), id: None, icona: icona(&exe), nome: nome.clone(), descrizione: String::new(), setup: false })
    });
    let _ = std::fs::remove_dir_all(&prova);
    r
}
/// The folder with mod.toml least buried in other folders.
fn mod_in(d: &Path) -> Option<PathBuf> { file_in(d).into_iter().filter(|f| f.file_name().is_some_and(|n| n == "mod.toml")).min_by_key(|f| f.components().count()).and_then(|f| Some(f.parent()?.into())) }
/// The program with the app's name, otherwise the first one least buried in folders.
fn programma_in(d: &Path, id: &str) -> Option<PathBuf> {
    let nome = |f: &Path| codice(&f.file_stem().unwrap_or_default().to_string_lossy());
    let exe = file_in(d).into_iter().filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")))
        .min_by_key(|f| { let n = nome(f); (!(n == id || id.starts_with(&n) || n.starts_with(id)), f.components().count(), n) })?;
    // next to a command-line program there may be the one with a window
    let gui = exe.with_file_name(format!("{}-gui.exe", exe.file_stem().unwrap_or_default().to_string_lossy()));
    Some(if gui.is_file() { gui } else { exe })
}
fn aggiungi(dati: &Path, f: &Path) -> Esito<Aggiunta> {
    if f.is_dir() { return crate::projects::metti_cartella(dati, f).map(Aggiunta::Mod) }
    let nome = f.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let (id, app) = (codice(&nome), AppScelta { nome, ..Default::default() });
    if installatore(f) { return esegui_installatore(f) }
    if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
        return Ok(Aggiunta::App(id, AppScelta { exe: f.display().to_string(), ..app }))
    }
    let prova = dati.join("app").join(format!("{id}.nuovo"));
    let _ = std::fs::remove_dir_all(&prova);
    let r = std::fs::create_dir_all(&prova).map_err(disco).and_then(|_| estrai(f, &prova)).and_then(|_| sistema(dati, &prova, &id, app));
    let _ = std::fs::remove_dir_all(&prova);
    r
}
/// From the name, or from the marks NSIS, Inno Setup, WiX and Squirrel leave at the start of the file.
pub fn installatore(f: &Path) -> bool {
    use std::io::Read;
    if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("msi")) { return true }
    let nome = codice(&f.file_stem().unwrap_or_default().to_string_lossy());
    if nome.split('-').any(|p| ["setup", "install", "installer"].contains(&p)) { return true }
    let mut b = vec![];
    let _ = std::fs::File::open(f).and_then(|x| x.take(4 << 20).read_to_end(&mut b));
    [&b"NullsoftInst"[..], b"JR.Inno.Setup", b".wixburn", b"SquirrelTemp"].iter().any(|s| b.windows(s.len()).any(|x| x == *s))
}
const RUSTUP: &str = "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe";
/// To make mods: whether Rust and Microsoft's build tools are there.
pub fn strumenti() -> (bool, bool) {
    let cartella = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let rust = cartella("CARGO_HOME").or_else(|| Some(cartella("USERPROFILE")?.join(".cargo"))).is_some_and(|d| d.join(r"bin\cargo.exe").is_file());
    let ms = cartella("ProgramFiles(x86)").is_some_and(|d| Command::new(d.join(r"Microsoft Visual Studio\Installer\vswhere.exe"))
        .args(["-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"]).creation_flags(CREATE_NO_WINDOW.0).output().is_ok_and(|o| !o.stdout.trim_ascii().is_empty()));
    (rust, ms)
}
/// The official Rust installer, checked. It offers Microsoft's tools by itself, if they're missing.
pub fn installa_strumenti(avanza: impl Fn(u64)) -> Esito<()> {
    let rete = |_| "Non riesco a collegarmi a rust-lang.org.".to_string();
    let impronta = String::from_utf8(scarica(&format!("{RUSTUP}.sha256"), 1024, |_| {}).map_err(rete)?).unwrap_or_default();
    let b = scarica(RUSTUP, 64 << 20, avanza).map_err(rete)?;
    if !stessa(&impronta, &sha256(&b)) { return Err("Il file scaricato non corrisponde a quello pubblicato. Non l’ho installato.".into()) }
    let d = std::env::temp_dir().join(format!("rustyhub-rust-{}", std::process::id()));
    std::fs::create_dir_all(&d).map_err(disco)?;
    let f = d.join("rustup-init.exe");
    let r = std::fs::write(&f, &b).map_err(disco).and_then(|_| avvia_e_aspetta(&f, ""));
    let _ = std::fs::remove_dir_all(&d);
    r?;
    if strumenti().0 { Ok(()) } else { Err("Rust non risulta installato.".into()) }
}
/// The checksum file may also contain the program's name.
fn stessa(pubblicata: &str, vera: &str) -> bool { vera.len() == 64 && pubblicata.split_whitespace().next().is_some_and(|x| x.eq_ignore_ascii_case(vera)) }
/// An installed program, as in the "Installed apps" list of Windows.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Installato { pub chiave: String, pub nome: String, pub versione: String, pub icona: String, pub cartella: String, pub disinstalla: String, pub editore: String, pub sito: String }
pub fn installati() -> Vec<Installato> { unsafe {
    let mut o = vec![];
    for (radice, vista) in [(HKEY_CURRENT_USER, KEY_WOW64_64KEY), (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY), (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY)] {
        let mut k = HKEY::default();
        if RegOpenKeyExW(radice, w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall"), None, KEY_READ | vista, &mut k).is_err() { continue }
        for i in 0.. {
            let (mut n, mut l) = ([0u16; 256], 256);
            if RegEnumKeyExW(k, i, Some(PWSTR(n.as_mut_ptr())), &mut l, None, None, None, None).is_err() { break }
            let sotto = HSTRING::from_wide(&n[..l as usize]);
            let intero = |nome: PCWSTR| {
                let (mut b, mut l) = ([0u16; 1024], 2048);
                if RegGetValueW(k, &sotto, nome, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut l)).is_err() { return String::new() }
                String::from_utf16_lossy(&b[..(l as usize / 2).saturating_sub(1)]).trim().to_string()
            };
            let v = |nome| intero(nome).trim_matches('"').to_string();
            o.push(Installato { chiave: format!("{} {} {sotto}", radice.0 as usize, vista.0), nome: v(w!("DisplayName")), versione: v(w!("DisplayVersion")), icona: v(w!("DisplayIcon")), cartella: v(w!("InstallLocation")), disinstalla: intero(w!("UninstallString")), editore: v(w!("Publisher")), sito: v(w!("URLInfoAbout")) });
        }
        let _ = RegCloseKey(k);
    }
    o
} }
/// What it installed: new or changed entries, ideally with the installer's name. If nothing changed it was already installed, and only the name counts.
fn installato_da(id: &str, prima: &[Installato], dopo: &[Installato]) -> Option<Installato> {
    let suo = |x: &&Installato| { let n = codice(&x.nome); !x.nome.is_empty() && (id == n || id.starts_with(&format!("{n}-"))) };
    let nuovi: Vec<_> = dopo.iter().filter(|x| !x.nome.is_empty() && !prima.contains(x)).collect();
    nuovi.iter().copied().find(suo).or(nuovi.first().copied()).or_else(|| dopo.iter().find(suo)).cloned()
}
pub fn exe_di(x: &Installato) -> Option<PathBuf> {
    let buono = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && p.is_file() && !codice(&p.file_stem().unwrap_or_default().to_string_lossy()).starts_with("unins");
    let icona = PathBuf::from(x.icona.rsplit_once(',').map_or(x.icona.as_str(), |i| i.0).trim_matches('"'));
    // .msi files keep just a copy of the icon there
    if buono(&icona) && !installatore(&icona) && !x.icona.to_lowercase().contains(r"\windows\installer\") { return Some(icona) }
    let id = codice(&x.nome);
    // if it doesn't say where it went, it's usually in a folder with its own name
    let cartella = if !x.cartella.is_empty() { PathBuf::from(&x.cartella) } else {
        [("ProgramFiles", ""), ("LOCALAPPDATA", "Programs"), ("LOCALAPPDATA", ""), ("ProgramFiles(x86)", "")].iter().filter_map(|(v, d)| Some(PathBuf::from(std::env::var_os(v)?).join(d).join(&x.nome))).find(|d| !x.nome.is_empty() && d.is_dir())?
    };
    file_in(&cartella).into_iter().filter(|p| buono(p)).min_by_key(|p| { let n = codice(&p.file_stem().unwrap_or_default().to_string_lossy()); (!(id.starts_with(&n) || n.starts_with(&id)), p.components().count(), n) })
}
/// Runs it as administrator, after Windows has asked. True if it did its job.
pub fn amministratore(f: &Path, argomenti: &str) -> bool { unsafe {
    let (file, argomenti) = (HSTRING::from(f), HSTRING::from(argomenti));
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpVerb: w!("runas"), lpFile: PCWSTR(file.as_ptr()), lpParameters: PCWSTR(argomenti.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
    if ShellExecuteExW(&mut i).is_err() || i.hProcess.is_invalid() { return false }
    let p = Owned::new(i.hProcess);
    WaitForSingleObject(*p, INFINITE);
    let mut esito = 1;
    GetExitCodeProcess(*p, &mut esito).is_ok() && esito == 0
} }
fn avvia_e_aspetta(f: &Path, argomenti: &str) -> Esito<()> {
    unsafe {
        let (file, dove, argomenti) = (HSTRING::from(f), HSTRING::from(f.parent().unwrap_or(f)), HSTRING::from(argomenti));
        let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpFile: PCWSTR(file.as_ptr()), lpParameters: PCWSTR(argomenti.as_ptr()), lpDirectory: PCWSTR(dove.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
        if ShellExecuteExW(&mut i).is_err() || i.hProcess.is_invalid() { return Err("Installazione non avviata.".into()) }
        let p = Owned::new(i.hProcess);
        WaitForSingleObject(*p, INFINITE);
    }
    Ok(())
}
/// Starts it with its windows and waits for it to finish.
fn esegui_installatore(f: &Path) -> Esito<Aggiunta> {
    let prima = installati();
    avvia_e_aspetta(f, "")?;
    let id = codice(&f.file_stem().unwrap_or_default().to_string_lossy());
    // some installers close shortly before they've finished
    for _ in 0..10 {
        let x = installato_da(&id, &prima, &installati());
        if let Some((x, exe)) = x.and_then(|x| exe_di(&x).map(|e| (x, e))) { return Ok(Aggiunta::App(codice(&x.nome), AppScelta { nome: x.nome, versione: x.versione, exe: exe.display().to_string(), ..Default::default() })) }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Err("Non trovo un programma appena installato. Se l’installazione è riuscita, scegli qui il suo .exe.".into())
}
pub fn disco(e: std::io::Error) -> String { if e.raw_os_error() == Some(32) || e.kind() == std::io::ErrorKind::PermissionDenied { "L’app è aperta. Chiudila e riprova.".into() } else { "Non riesco a scrivere sul disco.".into() } }
/// `tar` comes with Windows, opens zips and never leaves the given folder.
pub fn tar(argomenti: &[&std::ffi::OsStr]) -> bool {
    let t = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\tar.exe");
    Command::new(t).args(argomenti).creation_flags(CREATE_NO_WINDOW.0).status().is_ok_and(|s| s.success())
}
pub fn estrai(zip: &Path, dove: &Path) -> Esito<()> { if tar(&["-xf".as_ref(), zip.as_ref(), "-C".as_ref(), dove.as_ref()]) { Ok(()) } else { Err("Non riesco ad aprire questo file .zip.".into()) } }

pub fn file_in(d: &Path) -> Vec<PathBuf> {
    let (mut o, mut da) = (vec![], vec![d.to_path_buf()]);
    while let Some(d) = da.pop() { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { match e.file_type() { Ok(t) if t.is_dir() => da.push(e.path()), Ok(t) if t.is_file() => o.push(e.path()), _ => {} } } }
    o
}
/// Copies over what's there: portable apps often keep their settings next to the program.
pub fn copia(da: &Path, a: &Path) -> std::io::Result<()> {
    for f in file_in(da) { let x = a.join(f.strip_prefix(da).unwrap()); std::fs::create_dir_all(x.parent().unwrap())?; std::fs::copy(&f, x)?; }
    Ok(())
}
/// Up to 6 seconds: a mod that has just been turned off may still be closing.
pub fn riprova<T>(f: impl Fn() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 0..24 { if let Ok(x) = f() { return Ok(x) } std::thread::sleep(std::time::Duration::from_millis(250)) }
    f()
}
fn sistema(dati: &Path, prova: &Path, id: &str, app: AppScelta) -> Esito<Aggiunta> {
    if let Some(cartella) = &mod_in(prova) {
        let d = crate::definition::Definizione::leggi(cartella).map_err(|_| "Il file mod.toml di questa mod non è valido.")?;
        riprova(|| copia(cartella, &dati.join("mod").join(&d.id))).map_err(disco)?;
        return Ok(Aggiunta::Mod(d.id));
    }
    let exe = &programma_in(prova, id).ok_or("Qui dentro non c’è un programma.")?;
    let dove = dati.join("app").join(id);
    // if it's open nothing is touched: half old and half new files wouldn't work
    if !aperti(&prefisso(dati, id, &app)).is_empty() { return Err("L’app è aperta. Chiudila e riprova.".into()) }
    copia(prova, &dove).map_err(disco)?;
    Ok(Aggiunta::App(id.into(), AppScelta { exe: exe.strip_prefix(prova).unwrap().display().to_string(), ..app }))
}

/// The program to open. The path is relative if the app is in RustyHub's folder.
pub fn programma(dati: &Path, id: &str, a: &AppScelta) -> PathBuf { dati.join("app").join(id).join(&a.exe) }
/// Ours: downloaded or copied by us. Otherwise it's a program on the PC, which isn't touched.
pub fn nostra(a: &AppScelta) -> bool { !Path::new(&a.exe).is_absolute() }
/// Folder or program, to compare with `belongs_to`.
pub fn prefisso(dati: &Path, id: &str, a: &AppScelta) -> String { if nostra(a) { format!("{}\\", dati.join("app").join(id).display()) } else { a.exe.clone() }.replace('/', "\\").to_lowercase() }

/// The user's processes. Not the Windows services: they keep running even with the app closed.
pub fn processi() -> Vec<(u32, String)> { pid().into_iter().filter_map(|p| Some((p, percorso(p)?))).collect() }
pub fn pid() -> Vec<u32> { unsafe {
    let (mut v, mut n) = (vec![0u32; 4096], 0);
    if EnumProcesses(v.as_mut_ptr(), v.len() as u32 * 4, &mut n).is_err() { return vec![] }
    v.truncate(n as usize / 4);
    v
} }
/// The program of one of the user's processes, lowercase.
pub fn percorso(p: u32) -> Option<String> { unsafe {
    let mut sessione = 0;
    if ProcessIdToSessionId(p, &mut sessione).is_err() || sessione == 0 { return None }
    let h = Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, p).ok()?);
    let (mut b, mut l) = ([0u16; 1024], 1024);
    QueryFullProcessImageNameW(*h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut l).ok()?;
    Some(String::from_utf16_lossy(&b[..l as usize]).to_lowercase())
} }
pub fn aperti(prefisso: &str) -> Vec<u32> { processi().into_iter().filter(|p| belongs_to(prefisso, &p.1)).map(|p| p.0).collect() }
pub fn apri(p: &Path) -> bool { apri_con(p, "") }
pub fn apri_con(p: &Path, argomenti: &str) -> bool { unsafe {
    // like a double click: if the program wants administrator rights, Windows asks
    ShellExecuteW(None, w!("open"), &HSTRING::from(p), &HSTRING::from(argomenti), &HSTRING::from(p.parent().unwrap_or(p)), SW_SHOWNORMAL).0 as isize > 32
} }
/// Its visible windows, topmost first. Helper windows, visible only to Windows, don't count.
fn finestre(pid: &[u32]) -> Vec<HWND> { unsafe {
    extern "system" fn una(h: HWND, l: LPARAM) -> BOOL { unsafe {
        let (o, mut p) = (&mut *(l.0 as *mut (&[u32], Vec<HWND>)), 0);
        GetWindowThreadProcessId(h, Some(&mut p));
        if o.0.contains(&p) && IsWindowVisible(h).as_bool() && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0 { o.1.push(h) }
        true.into()
    } }
    let mut o = (pid, vec![]);
    let _ = EnumWindows(Some(una), LPARAM(&mut o as *mut _ as isize));
    o.1
} }
/// Asks its windows to close, like the X: the app can still ask to save.
/// False if Windows doesn't allow it: it happens with apps started as administrator.
pub fn chiudi(pid: &[u32]) -> bool { let mut si = false; for h in finestre(pid) { si |= unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok() } si }
/// False if all its windows are hidden: many apps, closed with the X, stay next to the clock.
pub fn in_vista(pid: &[u32]) -> bool { !finestre(pid).is_empty() }
/// Brings the app to the front. If that fails it opens it again: single-instance apps show themselves.
pub fn mostra(prefisso: &str, p: &Path) { unsafe {
    if let Some(&h) = finestre(&aperti(prefisso)).first() && (!IsIconic(h).as_bool() || ShowWindowAsync(h, SW_RESTORE).as_bool()) && SetForegroundWindow(h).as_bool() { return }
    apri(p);
} }
/// Ends an app left in the background. Processes are read again now: an old number may have passed to another program.
pub fn termina(prefisso: &str) { for p in aperti(prefisso) { unsafe { if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, p) { let _ = TerminateProcess(h, 0); let _ = CloseHandle(h); } } } }
/// Closes it for good: first like the X, then it ends what stays in the background. If a window remains it's probably asking to save, and it's left alone.
/// False if Windows doesn't allow it.
pub fn ferma(prefisso: &str) -> bool {
    let attesa = std::time::Duration::from_millis(150);
    let pid = aperti(prefisso);
    if in_vista(&pid) {
        if !chiudi(&pid) { return false }
        // without windows it may still be saving: a couple of seconds to finish by itself
        let mut nascosta = 0;
        for _ in 0..40 {
            std::thread::sleep(attesa);
            let pid = aperti(prefisso);
            if pid.is_empty() { return true }
            nascosta = if in_vista(&pid) { 0 } else { nascosta + 1 };
            if nascosta > 13 { break }
        }
        if nascosta <= 13 { return true }
    }
    termina(prefisso);
    (0..10).any(|_| aperti(prefisso).is_empty() || { std::thread::sleep(attesa); false })
}
/// Puts the app's folder in the Recycle Bin.
pub fn cestina(dati: &Path, id: &str) -> bool { nel_cestino(&dati.join("app").join(id)) }
pub fn nel_cestino(d: &Path) -> bool { unsafe {
    if !d.exists() { return true }
    let da: Vec<u16> = d.display().to_string().replace('/', "\\").encode_utf16().chain([0, 0]).collect();
    let mut o = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(da.as_ptr()), fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16, ..Default::default() };
    SHFileOperationW(&mut o) == 0 && !d.exists()
} }

/// The program's icon, large, as a PNG image.
pub fn icona(p: &Path) -> Option<Vec<u8>> { unsafe {
    let mut nome = [0u16; 260];
    for (i, c) in p.to_str()?.encode_utf16().take(259).enumerate() { nome[i] = c }
    let mut h = [HICON::default()];
    if PrivateExtractIconsW(&nome, 0, 256, 256, Some(&mut h), None, 0) != 1 || h[0].is_invalid() { return None }
    let l = 256;
    let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -l, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let dc = CreateCompatibleDC(None);
    let mut bit = std::ptr::null_mut();
    let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bit, None, 0);
    let mut o = None;
    if let Ok(b) = bmp {
        let prima = SelectObject(dc, b.into());
        if DrawIconEx(dc, 0, 0, h[0], l, l, 0, None, DI_NORMAL).is_ok() {
            let _ = GdiFlush();
            let mut v = std::slice::from_raw_parts(bit as *const u8, (l * l * 4) as usize).to_vec();
            // Windows gives colours already multiplied by alpha
            for c in v.chunks_exact_mut(4) { c.swap(0, 2); let a = c[3] as u32; if a > 0 { for x in &mut c[..3] { *x = (*x as u32 * 255 / a).min(255) as u8 } } }
            let mut png = std::io::Cursor::new(vec![]);
            o = image::RgbaImage::from_raw(l as u32, l as u32, v).and_then(|i| i.write_to(&mut png, image::ImageFormat::Png).ok()).map(|_| png.into_inner());
        }
        SelectObject(dc, prima);
        let _ = DeleteObject(b.into());
    }
    let _ = DeleteDC(dc);
    let _ = DestroyIcon(h[0]);
    o
} }

#[cfg(test)]
mod prove {
    use super::*;
    use serde_json::json;
    fn cartella(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("rustyhub-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    #[test]
    fn riconosce_gli_indirizzi() {
        for t in ["https://github.com/Koimsurai/Arke", "github.com/Koimsurai/Arke/releases/tag/v1", " Koimsurai/Arke ", "https://github.com/Koimsurai/Arke.git"] { assert_eq!(progetto(t).as_deref(), Some("Koimsurai/Arke"), "{t}") }
        for t in ["", "Arke", "https://rustyard.store/x", "https://esempio.it/a/b", "a/..", "rustyard.store/arke", "a b/c"] { assert_eq!(progetto(t), None, "{t}") }
    }
    #[test]
    fn sceglie_il_file_giusto() {
        let quale = |v: &[&str], setup| scegli(&v.iter().map(|n| json!({ "name": n })).collect::<Vec<_>>(), setup).map(|f| f["name"].as_str().unwrap().to_string());
        let (s, i) = (|v: &[&str]| quale(v, false), |v: &[&str]| quale(v, true));
        assert_eq!(i(&["Argus_0.10.1_arm64-setup.exe", "Argus_0.10.1_x64-setup.exe", "Argus_0.10.1_x64.exe", "latest.json"]).as_deref(), Some("Argus_0.10.1_x64-setup.exe"));
        assert_eq!(i(&["arke-0.15.2-arm64-setup.exe", "arke-0.15.2-setup.exe", "arke-0.15.2-setup.exe.sha256", "arke.exe", "install.sh"]).as_deref(), Some("arke-0.15.2-setup.exe"));
        assert_eq!(i(&["rbu-0.8.0-aarch64-setup.exe", "rbu-0.8.0-x86_64-pc-windows-msvc.zip", "rbu-0.8.0-x86_64-setup.exe"]).as_deref(), Some("rbu-0.8.0-x86_64-setup.exe"));
        assert_eq!(i(&["x.zip", "x.exe"]), None);
        // our loose .exe has this name because updates must take the .zip, in older versions too
        assert_eq!(s(&["RustyHub-0.5.2-x86_64-pc-windows-msvc.zip", "RustyHub-Setup.exe", "RustyHub-x86-64.exe"]).as_deref(), Some("RustyHub-0.5.2-x86_64-pc-windows-msvc.zip"));
        assert_eq!(s(&["arke-0.15.2-arm64.exe", "arke-0.15.2-setup.exe", "arke-0.15.2.exe", "arke-0.15.2.exe.sha256", "arke.exe"]).as_deref(), Some("arke-0.15.2.exe"));
        assert_eq!(s(&["Argus_0.10.0_arm64.exe", "Argus_0.10.0_x64-setup.exe", "Argus_0.10.0_x64.exe"]).as_deref(), Some("Argus_0.10.0_x64.exe"));
        assert_eq!(s(&["rustyfiles-osx-Portable.zip", "rustyfiles-win-arm64-Portable.zip", "rustyfiles-win-Portable.zip", "rustyfiles-win-Setup.exe"]).as_deref(), Some("rustyfiles-win-Portable.zip"));
        assert_eq!(s(&["x-linux-x86_64.zip", "x-setup.exe", "x.dmg"]), None);
    }
    /// The number in the program counts only if it's the latest version: a wrong one must not hide an update.
    #[test]
    fn aggiornata_da_sola() {
        let exe = Path::new(r"C:\Windows\System32\whoami.exe");
        let v = versione_file(exe);
        assert!(numeri(&v).is_some_and(|n| n.len() > 1) && versione_file(Path::new(r"C:\non\esiste.exe")).is_empty());
        let a = AppScelta { versione: "1.0".into(), exe: "finta.exe".into(), ..Default::default() };
        assert_eq!(versione_vera(&a, exe, &format!("v{v}")), v);
        for u in ["2.0", "99.0", "0.9", "", "nightly"] { assert_eq!(versione_vera(&a, exe, u), "1.0", "{u}") }
    }
    /// An installer that ends without changing anything isn't an update, and leaves no files around.
    #[test]
    fn aggiornamento_non_riuscito() {
        let b = std::fs::read(r"C:\Windows\System32\whoami.exe").unwrap();
        assert_eq!((silenzioso(&b), silenzioso(b"..NullsoftInst.."), silenzioso(b"")), ("", "/S", ""));
        let a = AppScelta { nome: "Finta".into(), versione: "1.0".into(), exe: r"C:\non\esiste.exe".into(), ..Default::default() };
        assert!(esegui_aggiornamento("finta", &a, "finta-setup.exe", &b).unwrap_err().starts_with("L’aggiornamento"));
        assert!(!std::env::temp_dir().join(format!("rustyhub-setup-{}-finta-setup-exe", std::process::id())).exists());
    }
    #[test]
    fn impronta_e_proposta() {
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let info = json!({ "name": "Coso", "description": "x", "language": "C++", "license": null });
        let u = |i: &str| json!({ "tag_name": "v1.2", "assets": [{ "name": "coso.exe", "size": 3, "digest": "sha256:AB", "browser_download_url": i }] });
        let p = proposta("a/Coso", &info, &u("https://github.com/a/Coso/x.exe"), false).unwrap();
        assert_eq!((p.id.as_str(), p.app.versione.as_str(), p.impronta.as_str(), p.rust, p.app.licenza.as_str()), ("coso", "1.2", "ab", false, ""));
        assert!(proposta("a/Coso", &info, &u("https://altrove.it/x.exe"), false).is_err());
        // without a checksum nothing is downloaded
        let d = std::env::temp_dir().join(format!("rustyhub-senza-impronta-{}", std::process::id()));
        assert!(installa(&d, &Proposta { impronta: String::new(), ..p }, |_| {}).is_err_and(|e| e.starts_with("Nessuna impronta")) && !d.exists());
    }
    #[test]
    fn zip_app_mod_e_aggiornamento() {
        let d = cartella("zip");
        let zip = |nome: &str, file: &[(&str, &str)]| {
            let s = d.join(format!("s-{nome}")); std::fs::create_dir_all(&s).unwrap();
            for (f, t) in file { let p = s.join(f); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); }
            let z = d.join(format!("{nome}.zip"));
            assert!(tar(&["-a".as_ref(), "-cf".as_ref(), z.as_ref(), "-C".as_ref(), s.as_ref(), ".".as_ref()]));
            z
        };
        let dati = d.join("dati");
        let Aggiunta::App(id, a) = dal_pc(&dati, &zip("Coso", &[("Update.exe", "u"), ("coso.exe", "1"), ("current/coso.exe", "c")])).unwrap() else { panic!() };
        assert_eq!((id.as_str(), a.exe.as_str(), nostra(&a)), ("coso", "coso.exe", true));
        // an update changes the program and keeps the app's settings
        std::fs::write(dati.join("app/coso/mie.json"), "{}").unwrap();
        std::fs::write(d.join("s-Coso/coso.exe"), "2").unwrap();
        dal_pc(&dati, &zip("Coso", &[("altro.txt", "")])).unwrap();
        assert_eq!(std::fs::read_to_string(programma(&dati, &id, &a)).unwrap(), "2");
        assert!(dati.join("app/coso/mie.json").exists() && !dati.join("app/coso.nuovo").exists());
        let m = dal_pc(&dati, &zip("una-mod", &[("dentro/mod.toml", "id='orologio'\nnome='O'\nprogramma='o.exe'"), ("dentro/o.exe", "")])).unwrap();
        assert_eq!(m, Aggiunta::Mod("orologio".into()));
        assert!(dati.join("mod/orologio/o.exe").exists());
        assert!(dal_pc(&dati, &zip("vuoto", &[("a.txt", "")])).is_err());
        std::fs::write(d.join("rotto.zip"), "no").unwrap();
        assert!(dal_pc(&dati, &d.join("rotto.zip")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
    /// A hostile .zip must not write outside its folder.
    #[test]
    fn zip_ostile() {
        let d = cartella("ostile");
        let crc = |b: &[u8]| !b.iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB88320 } else { c >> 1 }));
        // tar doesn't create these files: the .zip is written by hand, one file at a time. With `legame` it's a link
        let zip = |file: &[(&str, &str, bool)]| {
            let (mut o, mut indice) = (vec![], vec![]);
            for (n, t, legame) in file {
                let mut c = vec![10, 0, 0, 0, 0, 0, 0, 0, 0, 0];
                for x in [crc(t.as_bytes()), t.len() as u32, t.len() as u32] { c.extend(x.to_le_bytes()) }
                c.extend((n.len() as u16).to_le_bytes()); c.extend([0, 0]);
                let dove = o.len() as u32;
                o.extend(b"PK\x03\x04"); o.extend(&c); o.extend(n.as_bytes()); o.extend(t.as_bytes());
                indice.extend(b"PK\x01\x02\x14\x03"); indice.extend(&c); indice.extend([0; 6]);
                indice.extend(((if *legame { 0o120777u32 } else { 0o100644 }) << 16).to_le_bytes()); indice.extend(dove.to_le_bytes()); indice.extend(n.as_bytes());
            }
            let (n, inizio) = (file.len() as u16, o.len() as u32);
            o.extend(&indice); o.extend(b"PK\x05\x06\0\0\0\0"); o.extend(n.to_le_bytes()); o.extend(n.to_le_bytes()); o.extend((indice.len() as u32).to_le_bytes()); o.extend(inizio.to_le_bytes()); o.extend([0, 0]);
            o
        };
        let dati = d.join("dati");
        let assoluto = d.join("fuori.txt").display().to_string();
        let prova = |nome: &str, file: &[(&str, &str, bool)]| { let z = d.join(format!("{nome}.zip")); std::fs::write(&z, zip(file)).unwrap(); dal_pc(&dati, &z).is_ok() };
        assert!(prova("buono", &[("buono.exe", "x", false)])); // the hand-written .zip is valid
        for (i, n) in ["../fuori.txt", "../../../fuori.txt", "..\\..\\..\\fuori.txt", "a/../../../../fuori.txt", &assoluto, &assoluto.replace('\\', "/"), "/fuori.txt"].into_iter().enumerate() { prova(&format!("o{i}"), &[("coso.exe", "x", false), (n, "x", false)]); }
        prova("legame", &[("coso.exe", "x", false), ("l", "../../..", true), ("l/fuori.txt", "x", false)]);
        prova("legame2", &[("coso.exe", "x", false), ("l", &d.display().to_string(), true), ("l/fuori.txt", "x", false)]);
        for p in [&d, &dati, &dati.join("app")] { assert!(!p.join("fuori.txt").exists(), "uscito in {}", p.display()) }
        assert!(!Path::new("/fuori.txt").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn riconosce_gli_installatori() {
        let d = cartella("inst");
        let f = |n: &str, t: &[u8]| { let p = d.join(n); std::fs::write(&p, t).unwrap(); installatore(&p) };
        assert!(f("Argus_0.10.0_x64-setup.exe", b"") && f("Coso Installer.exe", b"") && f("coso.exe", b"MZ....NullsoftInst.."));
        assert!(!f("argus.exe", b"MZ") && !f("reinstallato.exe", b"MZ") && !installatore(Path::new(r"C:\Windows\explorer.exe")));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn impronta_di_rust() {
        let x = sha256(b"abc");
        assert!(stessa(&x, &x) && stessa(&format!("{} *rustup-init.exe\n", x.to_uppercase()), &x));
        for p in ["", " ", "<html>", &x[..63]] { assert!(!stessa(p, &x), "{p}") }
        assert!(!stessa("", ""));
    }
    #[test]
    fn versioni() {
        for (a, b) in [("v0.16.0", "0.15.2"), ("0.10.0", "0.9.9"), ("1.0.1", "1.0"), ("2", "1.9.9")] { assert!(piu_nuova(a, b) && !piu_nuova(b, a), "{a} {b}") }
        for (a, b) in [("1.0", "1.0.0"), ("v0.15.2", "0.15.2"), ("nightly", "1.0"), ("1.0", ""), ("", "1.0")] { assert!(!piu_nuova(a, b), "{a} {b}") }
    }
    #[test]
    fn legge_le_notizie() {
        assert_eq!(host("https://arke.page/x?y"), Some("arke.page"));
        for u in ["http://arke.page", "https://a@b.it/", "https://../x", "https://a.b:80/", ""] { assert_eq!(host(u), None, "{u}") }
        assert_eq!(nel_catalogo("https://rustyard.store/apps/arke/"), Some("arke"));
        for u in ["https://rustyard.store/", "https://rustyard.store/apps/", "https://altro.it/apps/arke/", "https://rustyard.store/apps/../x"] { assert_eq!(nel_catalogo(u), None) }
        let i = serde_json::json!({"id":"arke","description":"File","license":"AGPL-3.0","stars":30767,"rust_percent":99,"repository":"https://github.com/Koimsurai/Arke","homepage":"javascript:x","replaces":[{"name":"A","relation":"partial"},{"name":"B","relation":"direct"}],"page":"https://rustyard.store/apps/arke/"});
        let mut a = AppScelta { notizie: Notizie { origine: "https://o".into(), ..Default::default() }, ..Default::default() };
        riempi(&mut a, &i, da_rustyard(&i));
        assert_eq!((a.descrizione.as_str(), a.licenza.as_str(), a.ruolo.as_str()), ("File", "AGPL-3.0", "B"));
        a.ruolo = "Mio".into(); riempi(&mut a, &i, da_rustyard(&i)); assert_eq!(ruolo(&a), "Mio"); // the one written by hand stays
        assert_eq!(ruolo(&AppScelta { nome: "argus".into(), ..Default::default() }), "Windows Task Manager");
        assert_eq!(sostituisce(&serde_json::json!({"replaces":[]})) + &ruolo(&AppScelta { nome: "Coso".into(), ..Default::default() }), "");
        assert_eq!(sostituisce(&serde_json::json!({"replaces":[{"name":"C","relation":"partial"}]})), "C");
        assert_eq!(a.notizie, Notizie { progetto: "Koimsurai/Arke".into(), sito: "".into(), catalogo: "https://rustyard.store/apps/arke/".into(), origine: "https://o".into(), stelle: 30767, rust: 99 });
    }
    /// Needs the network: `cargo test -p rustyhub notizie_vere -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn notizie_vere() {
        let nuova = |n: &str| AppScelta { nome: n.into(), ..Default::default() };
        println!("argus per nome: {:?}", informazioni(nuova("Argus")));
        println!("inventata: {:?}", informazioni(nuova("Coso Inventato")));
        for u in ["https://rustyard.store/apps/arke/", "https://github.com/Ray-lea/Argus/releases"] { let mut a = nuova("x"); completa(&mut a, [u.into(), "https://release-assets.githubusercontent.com/x".into()]); println!("{u}: {a:?}") }
    }
    #[test]
    fn trova_cosa_ha_installato() {
        let v = |n: &str, ver: &str| Installato { chiave: n.into(), nome: n.into(), versione: ver.into(), ..Default::default() };
        let (id, prima) = ("argus-0-10-0-x64-setup", [v("Altro", "1"), v("Arg", "1")]);
        let c = |dopo: &[Installato]| installato_da(id, &prima, dopo).map(|x| x.nome);
        assert_eq!(c(&prima), None); // cancelled
        assert_eq!(c(&[v("Altro", "2"), v("Arg", "1"), v("Argus", "0.10.0")]).as_deref(), Some("Argus")); // meanwhile another one was updated
        assert_eq!(c(&[v("Altro", "1"), v("Arg", "1"), v("Nome diverso", "1")]).as_deref(), Some("Nome diverso"));
        assert_eq!(installato_da(id, &[v("Argus", "1")], &[v("Argus", "1")]).map(|x| x.nome).as_deref(), Some("Argus")); // it was already there
        assert!(!installati().is_empty());
    }
    #[test]
    fn sceglie_il_programma_con_la_finestra() {
        let (d, z) = (cartella("gui"), cartella("gui-zip"));
        for n in ["rbu.exe", "rbu-gui.exe"] { std::fs::write(z.join(n), "x").unwrap() }
        let Ok(Aggiunta::App(_, a)) = sistema(&d, &z, "rbu-rust-bulk-uninstaller", AppScelta::default()) else { panic!() };
        assert_eq!(a.exe, "rbu-gui.exe");
        for x in [d, z] { std::fs::remove_dir_all(x).unwrap() }
    }
    #[test]
    fn comandi_di_disinstallazione() {
        let c = |x: &str| comando(x).map(|(p, a)| (p.display().to_string(), a));
        let s = |p: &str, a: &str| Some((p.to_string(), a.to_string()));
        assert_eq!(c(r#""C:\Program Files\Argus\uninstall.exe""#), s(r"C:\Program Files\Argus\uninstall.exe", ""));
        assert_eq!(c(r#""C:\a b\u.exe" --uninstall -x"#), s(r"C:\a b\u.exe", "--uninstall -x"));
        assert_eq!(c(r"C:\Program Files\Una App\unins000.exe /x"), s(r"C:\Program Files\Una App\unins000.exe", "/x"));
        assert_eq!(c(r"winget uninstall --product-code Deno"), s("winget", "uninstall --product-code Deno"));
        let m = c("MsiExec.exe /I{AB-12}").unwrap();
        assert!(m.0.to_lowercase().ends_with(r"system32\msiexec.exe") && m.1 == "/X{AB-12}");
        assert_eq!([c(""), c("\"\""), c("msiexec.exe /x")], [None, None, None]);
        assert!(disinstalla(&AppScelta { nome: "Non esiste xyz".into(), exe: r"C:\niente\xyz.exe".into(), ..Default::default() }).is_err());
    }
    #[test]
    fn icona_e_processi() {
        let e = Path::new(r"C:\Windows\explorer.exe");
        assert!(icona(e).unwrap().starts_with(b"\x89PNG"));
        assert!(icona(Path::new(r"C:\niente.exe")).is_none());
        // among the services (session 0, as on GitHub) it must not be found
        let (io, mut sessione) = (std::process::id(), 0);
        unsafe { ProcessIdToSessionId(io, &mut sessione) }.unwrap();
        assert_eq!(aperti(&std::env::current_exe().unwrap().display().to_string().to_lowercase()).contains(&io), sessione != 0);
    }
    /// Really reads GitHub, without downloading programs.
    #[test]
    #[ignore]
    fn github_vero() {
        for c in CONSIGLIATE { let p = cerca(c.0, false).unwrap(); println!("{} {} | {} | {:.1} MB | {} | impronta {}", p.app.nome, p.app.versione, p.file, p.peso as f64 / 1e6, p.app.licenza, p.impronta.len()); assert!(p.rust && p.impronta.len() == 64); }
        println!("{:?}", cerca("rust-lang/questo-non-esiste-xyz", false).unwrap_err());
    }
}
