//! The mods someone is writing: each one is a folder with everything Cargo needs, ready to open in an editor or to give to a coding agent.
use crate::{app::{Esito, disco, file_in, riprova}, definition::{self, Definizione}};
use std::{os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command};

/// The editor RustyHub suggests: VS Code rebuilt in Rust. Its project, and its page in the store.
pub const EDITOR: &str = "rokartur/rscode";
pub const EDITOR_STORE: &str = "rscode";
/// Names Cargo or Windows don't accept for a program, or already taken by the libraries.
const PRESI: &str = " as async await break const continue crate dyn else enum extern false fn for gen if impl in let loop match mod move mut pub ref return self static struct super trait true try type unsafe use where while abstract become box do final macro override priv typeof unsized virtual yield test core std alloc proc-macro build deps examples incremental con prn aux nul serde windows rustyhub rustyhub-mod ";

pub struct Progetto { pub def: Definizione }
/// The image picked for a new mod: its name in the folder, and what goes in it.
pub type Icona = (&'static str, Vec<u8>);
pub const OROLOGIO: &[u8] = include_bytes!("../../template/icon.svg");

/// Outside AppData, where it's easy to find, and not in Documents, which OneDrive may copy online with every build.
pub fn cartella() -> PathBuf {
    if std::env::var_os("RUSTYHUB_DATA").is_some() { return crate::config::dati().join("progetti") }
    PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("RustyHub mods")
}
pub fn elenco() -> Vec<Progetto> {
    let mut o: Vec<_> = std::fs::read_dir(cartella()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("Cargo.toml").is_file()).filter_map(|p| Some(Progetto { def: Definizione::leggi(&p).ok()? })).collect();
    o.sort_by_key(|p| p.def.nome.to_lowercase());
    o
}
/// "Città più bella" becomes "citta-piu-bella".
pub fn codice(nome: &str) -> String {
    let mut s = String::new();
    for c in nome.to_lowercase().chars() {
        let c = match c { 'à' | 'á' | 'â' | 'ä' | 'ã' => 'a', 'è' | 'é' | 'ê' | 'ë' => 'e', 'ì' | 'í' | 'î' | 'ï' => 'i', 'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o', 'ù' | 'ú' | 'û' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', c if c.is_ascii_lowercase() || c.is_ascii_digit() => c, _ => '-' };
        if c != '-' || !s.is_empty() && !s.ends_with('-') { s.push(c) }
        if s.len() >= 40 { break }
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { return s }
    if s.as_bytes()[0].is_ascii_digit() || PRESI.contains(&format!(" {s} ")) { format!("mod-{s}") } else { s }
}
/// Inside quotes, in a file people will read: simpler to leave out what would break it.
fn pulito(t: &str) -> String { t.chars().map(|c| if c == '"' { '\'' } else if c.is_control() || c == '\\' { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ") }

/// An SVG stays as it is. Any other image becomes a small PNG: an icon doesn't need more, and nothing else that was in a photo goes along.
pub fn icona(f: &Path) -> Esito<Icona> {
    const NO: &str = "Non riesco a usare questa immagine come icona. Prova con un .svg o un .png.";
    if std::fs::metadata(f).map_err(disco)?.len() > 50 << 20 { return Err(NO.into()) }
    let b = std::fs::read(f).map_err(disco)?;
    let r = if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) { ("icon.svg", b) } else {
        let i = image::load_from_memory(&b).map_err(|_| NO)?;
        let i = if i.width().max(i.height()) > 512 { i.thumbnail(512, 512) } else { i };
        let mut o = std::io::Cursor::new(vec![]);
        i.into_rgba8().write_to(&mut o, image::ImageFormat::Png).map_err(|_| NO)?;
        ("icon.png", o.into_inner())
    };
    if crate::icons::valida(&r.1) { Ok(r) } else { Err(NO.into()) }
}

/// The folder's files. The library that talks to RustyHub is included, so the project doesn't depend on what is online.
fn file(id: &str, nome: &str, descrizione: &str, icona: Option<Icona>) -> Vec<(&'static str, Vec<u8>)> {
    let classe: String = id.split('-').map(|p| { let mut c = p.chars(); c.next().map_or(String::new(), |x| x.to_ascii_uppercase().to_string() + c.as_str()) }).collect();
    let vuole = if descrizione.trim().is_empty() { "They haven't described it yet: ask before writing code".into() } else { descrizione.trim().lines().map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n") };
    let breve = pulito(descrizione.trim().lines().next().unwrap_or_default());
    let n = |t: &str| t.replace("\r\n", "\n");
    let sua = icona.is_some();
    let (logo, disegno) = icona.unwrap_or_else(|| ("icon.svg", n(include_str!("../../template/icon.svg")).into_bytes()));
    let mut o: Vec<_> = vec![
        ("Cargo.toml", n(include_str!("../../template/Cargo.toml")).replace("# RustyHub mod template. Instructions: CREATE-A-MOD.md\n", "# Instructions: CREATE-A-MOD.md\n").replace("name = \"clock\"", &format!("name = \"{id}\"")).replace("this says where the rustyhub-mod folder is", "its folder is in here").replace("../rustyhub-mod", "rustyhub-mod")),
        ("mod.toml", n(include_str!("../../template/mod.toml")).replace("id = \"clock\" ", &format!("id = \"{id}\" ")).replace("\"Big clock\"", &format!("\"{}\"", pulito(nome))).replace("\"The time in a corner of your screen.\"", &format!("\"{breve}\"")).replace("\"Desktop clock\"", "\"\"").replace("\"clock.exe\"", &format!("\"{id}.exe\"")).replace("\"icon.svg\"", &format!("\"{logo}\""))),
        ("src/main.rs", n(include_str!("../../template/src/main.rs")).replace("ClockMod", &format!("{classe}Mod"))),
        ("try.ps1", include_str!("../../template/try.ps1").into()),
        ("AGENTS.md", n(include_str!("../../template/AGENTS.md")).replace("../CREATE-A-MOD.md", "CREATE-A-MOD.md")
            .replacen("\n## Files\n", &format!("\nRustyHub has already prepared this folder for the mod \"{}\": names and ids are set, so skip \"Start a new mod\" up to the program's code. What the person wants:\n\n{vuole}\n\n## Files\n", pulito(nome)), 1)
            .replace("Draw a new `icon.svg` with a transparent background", if sua { "Keep the icon: the person chose it" } else { "Draw a new `icon.svg` with a transparent background" }).replace("| `icon.svg` |", &format!("| `{logo}` |"))),
        ("CLAUDE.md", n(include_str!("../../template/CLAUDE.md"))), ("GEMINI.md", n(include_str!("../../template/GEMINI.md"))),
        ("CREATE-A-MOD.md", n(include_str!("../../CREATE-A-MOD.md"))),
        (".gitignore", "target/\n*.zip\nbuild-log.txt\n".into()),
        ("rustyhub-mod/Cargo.toml", format!("# The link between a mod and RustyHub. It comes with RustyHub: no need to change it.\n[package]\nname = \"rustyhub-mod\"\nversion = \"{}\"\nedition = \"2024\"\nlicense = \"MIT\"\n\n[dependencies]\nserde = {{ version = \"1\", features = [\"derive\"] }}\nserde_json = \"1\"\n", env!("CARGO_PKG_VERSION"))),
        ("rustyhub-mod/src/lib.rs", n(include_str!("../../rustyhub-mod/src/lib.rs"))),
    ].into_iter().map(|(f, t): (_, String)| (f, t.into_bytes())).collect();
    o.push((logo, disegno));
    o
}
/// A working mod, a clock, to turn into the one they want. Never writes over something that's already there.
pub fn crea(dati: &Path, nome: &str, descrizione: &str, icona: Option<Icona>) -> Esito<PathBuf> {
    let id = codice(nome);
    if id.is_empty() { return Err("Dai un nome alla mod.".into()) }
    let d = cartella().join(&id);
    if d.exists() || definition::trova(dati).iter().any(|m| m.id == id) { return Err("C’è già una mod con questo nome.".into()) }
    for (f, t) in file(&id, nome, descrizione, icona) {
        let f = d.join(f);
        std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(f, t)).map_err(disco)?;
    }
    Ok(d)
}

fn cargo() -> Option<PathBuf> {
    let casa = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".cargo")))?;
    Some(casa.join(r"bin\cargo.exe")).filter(|p| p.is_file())
}
/// The first error, short enough to be read in the window.
fn primo_errore(t: &str) -> Option<String> {
    let mut r = t.lines().skip_while(|l| !l.starts_with("error"));
    let e = r.next()?;
    let dove = r.next().filter(|l| l.trim_start().starts_with("-->")).map_or(String::new(), |l| format!("\n{}", l.trim()));
    Some(format!("{}{dove}", e.chars().take(300).collect::<String>()))
}
/// Compiles it. Everything Cargo said stays in build-log.txt, also useful to a coding agent.
pub fn compila(d: &Path) -> Esito<()> {
    let Some(c) = cargo() else { return Err("Rust non risulta installato.".into()) };
    let casa = std::env::var("USERPROFILE").unwrap_or_default();
    // without this the user's name would stay written inside the program
    let o = Command::new(c).args(["build", "--release", "--color", "never", "--target-dir"]).arg(d.join("target")).current_dir(d)
        .env("CARGO_ENCODED_RUSTFLAGS", format!("--remap-path-prefix={casa}=~")).creation_flags(0x0800_0000).output().map_err(|_| "Rust non risulta installato.")?;
    let t = String::from_utf8_lossy(&o.stderr);
    let _ = std::fs::write(d.join("build-log.txt"), t.as_bytes());
    if o.status.success() { Ok(()) } else { Err(primo_errore(&t).unwrap_or_else(|| "La compilazione non è riuscita: leggi build-log.txt nella cartella.".into())) }
}
/// Puts the compiled files among RustyHub's mods. If the mod has just been turned off, waits for it to close.
pub fn metti(dati: &Path, d: &Path) -> Esito<String> {
    let m = Definizione::leggi(d)?;
    let dove = dati.join("mod").join(&m.id);
    std::fs::create_dir_all(&dove).map_err(disco)?;
    let exe = d.join(r"target\release").join(&m.programma);
    if !exe.is_file() { return Err("In mod.toml, program dev’essere il nome in Cargo.toml più .exe.".into()) }
    riprova(|| std::fs::copy(&exe, dove.join(&m.programma))).map_err(|_| "La mod è ancora accesa. Spegnila e riprova.")?;
    for f in ["mod.toml", &m.icona] { if !f.is_empty() { std::fs::copy(d.join(f), dove.join(f)).map_err(disco)?; } }
    Ok(m.id)
}
/// A folder that already has the program inside: what a mod needs, without its source code.
pub fn metti_cartella(dati: &Path, d: &Path) -> Esito<String> {
    let m = Definizione::leggi(d)?;
    if !d.join(&m.programma).is_file() { return if d.join("target/release").join(&m.programma).is_file() { metti(dati, d) } else { Err("Questa mod non è ancora compilata: manca il suo .exe.".into()) } }
    let dove = dati.join("mod").join(&m.id);
    for f in file_in(d) {
        let r = f.strip_prefix(d).unwrap();
        if ["target", "src", ".git", "rustyhub-mod"].iter().any(|x| r.starts_with(x)) { continue }
        let a = dove.join(r);
        std::fs::create_dir_all(a.parent().unwrap()).and_then(|_| riprova(|| std::fs::copy(&f, &a))).map_err(|_| "Non riesco a copiare la mod. Se è accesa, spegnila e riprova.")?;
    }
    Ok(m.id)
}

/// Moves a mod to the Recycle Bin: its project, if it was written here, and the copy RustyHub uses.
/// The project goes first: if an editor is holding it, nothing has been touched yet.
pub fn cestina(id: &str, progetto: Option<&Path>, usata: Option<&Path>) -> Esito<()> {
    for d in [progetto, usata].into_iter().flatten() { if !Definizione::leggi(d).is_ok_and(|m| m.id == id) { return Err("Non riesco a spostarla nel cestino.".into()) } }
    if let Some(d) = usata && let Ok(m) = Definizione::leggi(d) {
        let p = d.join(&m.programma);
        if p.is_file() { riprova(|| std::fs::OpenOptions::new().write(true).open(&p)).map_err(|_| "La mod è ancora accesa. Spegnila e riprova.")?; }
    }
    if let Some(d) = progetto {
        // what Cargo built can weigh hundreds of MB and can be made again: in the bin it would only take up space
        let t = d.join("target");
        if t.join("CACHEDIR.TAG").is_file() { let _ = std::fs::remove_dir_all(t); }
        if !crate::app::nel_cestino(d) { return Err("Un altro programma sta usando la cartella del progetto. Chiudilo e riprova.".into()) }
    }
    if usata.is_some_and(|d| !crate::app::nel_cestino(d)) { return Err("Non riesco a spostarla nel cestino.".into()) }
    Ok(())
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn nomi() {
        for (a, b) in [("Città più bella!", "citta-piu-bella"), ("  Mio__Orologio ", "mio-orologio"), ("3D", "mod-3d"), ("match", "mod-match"), ("windows", "mod-windows"), ("🙂", ""), ("", ""), ("..\\x", "x")] { assert_eq!(codice(a), b, "{a}") }
        assert!(codice(&"a b".repeat(60)).len() <= 44);
    }
    #[test]
    fn progetto_completo() {
        let f = file("mio-orologio", "Il \"mio\" orologio\\", "Mostra l'ora\ne la data", None);
        let t = |n: &str| String::from_utf8(f.iter().find(|x| x.0 == n).unwrap().1.clone()).unwrap();
        assert!(t("icon.svg").contains("<svg") && t("AGENTS.md").contains("Draw a new `icon.svg`"));
        let d = std::env::temp_dir().join(format!("rustyhub-progetto-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("mod.toml"), t("mod.toml")).unwrap();
        let m = Definizione::leggi(&d).unwrap();
        std::fs::remove_dir_all(d).unwrap();
        assert_eq!([&m.id, &m.nome, &m.descrizione, &m.ruolo, &m.programma], ["mio-orologio", "Il 'mio' orologio", "Mostra l'ora", "", "mio-orologio.exe"]);
        let c: toml::Value = toml::from_str(&t("Cargo.toml")).unwrap();
        assert_eq!((c["package"]["name"].as_str(), c["dependencies"]["rustyhub-mod"]["path"].as_str()), (Some("mio-orologio"), Some("rustyhub-mod")));
        toml::from_str::<toml::Value>(&t("rustyhub-mod/Cargo.toml")).unwrap();
        assert!(t("src/main.rs").contains("MioOrologioMod") && !t("src/main.rs").contains("ClockMod"));
        assert!(t("AGENTS.md").contains("> Mostra l'ora\n> e la data") && !t("AGENTS.md").contains("../CREATE"));
    }
    #[test]
    fn icona_scelta() {
        let d = std::env::temp_dir().join(format!("rustyhub-icona-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        image::RgbImage::from_pixel(1600, 900, image::Rgb([200, 90, 20])).save(d.join("foto.jpg")).unwrap();
        image::RgbaImage::new(64, 64).save(d.join("vuota.png")).unwrap();
        std::fs::write(d.join("LOGO.SVG"), OROLOGIO).unwrap();
        std::fs::write(d.join("testo.png"), "ciao").unwrap();
        let (n, b) = icona(&d.join("foto.jpg")).unwrap();
        let i = image::load_from_memory(&b).unwrap();
        assert_eq!((n, i.width(), i.height()), ("icon.png", 512, 288));
        assert_eq!(icona(&d.join("LOGO.SVG")).unwrap(), ("icon.svg", OROLOGIO.to_vec()));
        for f in ["vuota.png", "testo.png", "manca.png"] { assert!(icona(&d.join(f)).is_err(), "{f}") }
        for (f, t) in file("x", "X", "", Some((n, b.clone()))) { if !f.contains('/') { std::fs::write(d.join(f), t).unwrap() } }
        assert_eq!(Definizione::leggi(&d).unwrap().icona, "icon.png");
        assert!(std::fs::read(d.join("icon.png")).unwrap() == b && !d.join("icon.svg").exists());
        let a = std::fs::read_to_string(d.join("AGENTS.md")).unwrap();
        assert!(a.contains("Keep the icon") && a.contains("| `icon.png` |") && !a.contains("icon.svg"));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn errore_breve() {
        assert_eq!(primo_errore("   Compiling x\nwarning: y\nerror[E0308]: mismatched types\n --> src\\main.rs:3:5\n  |\n").unwrap(), "error[E0308]: mismatched types\n--> src\\main.rs:3:5");
        assert_eq!(primo_errore("bene"), None);
    }
}
#[cfg(test)]
mod dal_vero {
    /// Needs Rust and the network: cargo test -- --ignored crea_e_compila
    #[test]
    #[ignore]
    fn crea_e_compila() {
        let dati = crate::config::dati();
        assert!(std::env::var_os("RUSTYHUB_DATA").is_some());
        let d = super::crea(&dati, "Città 3", "Mostra l'ora", Some(("icon.png", b"prova".to_vec()))).unwrap();
        assert!(super::crea(&dati, "Città 3", "", None).is_err());
        super::compila(&d).unwrap();
        assert_eq!(super::metti(&dati, &d).unwrap(), "citta-3");
        assert!(dati.join("mod/citta-3/citta-3.exe").is_file());
        assert_eq!(std::fs::read(dati.join("mod/citta-3/icon.png")).unwrap(), b"prova");
        std::fs::write(d.join("src/main.rs"), "fn main() { let x: u8 = \"a\"; }").unwrap();
        assert!(super::compila(&d).unwrap_err().starts_with("error[E0308]"));
        // in the Recycle Bin, but never a folder that isn't that mod
        let usata = dati.join("mod/citta-3");
        let altra = super::crea(&dati, "Altra", "", None).unwrap();
        assert!(super::cestina("citta-3", Some(&altra), Some(&usata)).is_err() && altra.exists() && usata.exists());
        let casa = std::env::var("USERPROFILE").unwrap();
        assert!(!std::fs::read(dati.join("mod/citta-3/citta-3.exe")).unwrap().windows(casa.len()).any(|w| w == casa.as_bytes()));
        super::cestina("citta-3", Some(&d), Some(&usata)).unwrap();
        assert!(!d.exists() && !usata.exists());
        super::cestina("altra", Some(&altra), None).unwrap();
        assert!(!altra.exists());
    }
}
