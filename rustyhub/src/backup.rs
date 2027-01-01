//! Export and import: settings, mods and the chosen images or videos, in a single .zip file, with the settings of the chosen apps. Apps are downloaded again.
use crate::{app::{copia, estrai, tar}, app_data::{self, Trovate}, config::Config};
use rustyhub_mod::serde_json::{self, Value};
use std::path::Path;

/// The mods and the apps' settings that just arrived, in `mod` and `app`, until it's chosen which ones to take.
pub const ARRIVATE: &str = "arrivate.tmp";
const SEGNO: &str = "{file}/";
const FILE: [&str; 15] = ["png", "jpg", "jpeg", "webp", "bmp", "svg", "ico", "gif", "mp4", "mkv", "mov", "webm", "avi", "wmv", "m4v"];

/// Goes through every text in the settings. The bar's shelf is a temporary spot: its files stay out.
fn testi(v: &mut Value, f: &mut impl FnMut(&mut String)) {
    match v {
        Value::String(s) => f(s),
        Value::Array(a) => a.iter_mut().for_each(|x| testi(x, f)),
        Value::Object(o) => o.iter_mut().filter(|x| x.0 != "ripiano").for_each(|x| testi(x.1, f)),
        _ => {}
    }
}
/// The icon of an app that may not be on this PC, from an imported file.
pub fn icona(dati: &Path, k: &str) -> std::path::PathBuf { dati.join("icone").join(format!("{k}.png")) }
fn con_cartella<T>(p: &Path, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let _ = std::fs::remove_dir_all(p);
    let r = std::fs::create_dir_all(p).map_err(|_| "Non riesco a scrivere sul disco.".into()).and_then(|_| f());
    let _ = std::fs::remove_dir_all(p);
    r
}

/// `accanto` holds the mods next to the program: on another PC there is only the added ones' folder, so they all go there.
pub fn esporta(dati: &Path, accanto: Option<&Path>, c: &Config, app: &[Trovate], programmi: impl FnOnce(&Path) -> Result<(), String>, dest: &Path) -> Result<(), String> {
    let t = dati.join("esporta.tmp");
    con_cartella(&t, || {
        let mut v = serde_json::to_value(c).unwrap();
        let (mut n, mut male) = (0, false);
        std::fs::create_dir_all(t.join("file")).map_err(|_| "Non riesco a scrivere sul disco.")?;
        testi(&mut v, &mut |s| {
            let p = Path::new(s.as_str());
            if !p.is_absolute() || !p.is_file() || !p.extension().is_some_and(|e| FILE.contains(&e.to_string_lossy().to_lowercase().as_str())) { return }
            let nome = format!("{n}-{}", p.file_name().unwrap().to_string_lossy());
            let a = t.join("file").join(&nome);
            // a link on the same disk: a big video isn't copied twice
            male |= std::fs::hard_link(p, &a).is_err() && std::fs::copy(p, a).is_err();
            n += 1;
            *s = format!("{SEGNO}{nome}");
        });
        std::fs::write(t.join("impostazioni.json"), serde_json::to_string_pretty(&v).unwrap()).map_err(|_| "Non riesco a scrivere sul disco.")?;
        // the ones next to the program win, as when RustyHub looks for them
        for m in [Some(dati.join("mod").as_path()), accanto].into_iter().flatten().filter(|m| m.is_dir()) { male |= copia(m, &t.join("mod")).is_err() }
        std::fs::create_dir_all(t.join("icone")).map_err(|_| "Non riesco a scrivere sul disco.")?;
        // whoever imports sees them before the apps are installed
        for (k, a) in &c.app { if let Some(i) = crate::app::icona(&crate::app::programma(dati, k, a)).or_else(|| std::fs::read(icona(dati, k)).ok()) { male |= std::fs::write(icona(&t, k), i).is_err() } }
        app_data::esporta(app, &t.join("app-dati"))?;
        programmi(&t.join("programmi"))?;
        let nuovo = dest.with_extension("nuovo.zip");
        if male || !tar(&["-a".as_ref(), "-cf".as_ref(), nuovo.as_ref(), "-C".as_ref(), t.as_ref(), ".".as_ref()]) || std::fs::rename(&nuovo, dest).is_err() { let _ = std::fs::remove_file(nuovo); return Err("Non riesco a scrivere sul disco.".into()) }
        Ok(())
    })
}

/// Returns the settings of the file, to choose from. The current ones are saved in `impostazioni-prima.json`. Nothing that was there is replaced.
pub fn importa(dati: &Path, zip: &Path) -> Result<Config, String> {
    let t = dati.join("importa.tmp");
    con_cartella(&t, || {
        estrai(zip, &t)?;
        let no = || "Questo file non è stato esportato da RustyHub.".to_string();
        let testo = std::fs::read_to_string(t.join("impostazioni.json")).map_err(|_| no())?;
        let mut v: Value = serde_json::from_str(&testo).map_err(|_| no())?;
        if !v["generali"].is_object() || !v["mod"].is_object() { return Err(no()) }
        testi(&mut v, &mut |s| if let Some(n) = s.strip_prefix(SEGNO) { *s = if n.contains(['/', '\\', ':']) || n == ".." { String::new() } else { posto(&t.join("file").join(n), &dati.join("file")).display().to_string() } });
        let mut c: Config = serde_json::from_value(v).map_err(|_| no())?;
        // it may be someone else's: nothing starts by itself, whoever imports it turns on what they trust
        c.moduli.values_mut().for_each(|m| m.accesa = false);
        c.app.values_mut().filter_map(|a| a.come_mod.as_mut()).for_each(|m| m.sempre = false);
        for d in ["file", "icone"] {
            for f in crate::app::file_in(&t.join(d)) {
                let a = if d == "file" { posto(&f, &dati.join(d)) } else { dati.join(d).join(f.file_name().unwrap()) };
                if a.exists() && peso(&a) == peso(&f) { continue }
                std::fs::create_dir_all(a.parent().unwrap()).and_then(|_| std::fs::copy(&f, &a)).map_err(|_| "Non riesco a scrivere sul disco.")?;
            }
        }
        crate::catalog::accogli(dati, &t.join("programmi").join("indice.json"));
        let ora = dati.join("impostazioni.json");
        if ora.exists() { std::fs::copy(ora, dati.join("impostazioni-prima.json")).map_err(|_| "Non riesco a scrivere sul disco.")?; }
        let _ = std::fs::remove_dir_all(dati.join(ARRIVATE));
        std::fs::create_dir_all(dati.join(ARRIVATE)).map_err(|_| "Non riesco a scrivere sul disco.")?;
        for (d, a) in [("mod", "mod"), ("app-dati", "app"), ("programmi", "programmi")] { if t.join(d).is_dir() { std::fs::rename(t.join(d), dati.join(ARRIVATE).join(a)).map_err(|_| "Non riesco a scrivere sul disco.")? } }
        Ok(c)
    })
}

fn peso(p: &Path) -> u64 { std::fs::metadata(p).map_or(0, |m| m.len()) }
/// Where an image or a video goes. A different one with the same name may be in use: that one stays.
fn posto(f: &Path, dove: &Path) -> std::path::PathBuf {
    let n = f.file_name().unwrap_or_default().to_string_lossy();
    std::iter::once(dove.join(&*n)).chain((2..).map(|i| dove.join(format!("{i}-{n}")))).find(|a| !a.exists() || peso(a) == peso(f)).unwrap()
}
/// Puts a mod that was chosen in its place.
pub fn metti_mod(cartella: &Path, dati: &Path) -> Result<(), String> {
    let dove = dati.join("mod").join(cartella.file_name().unwrap());
    for f in crate::app::file_in(cartella) {
        let a = dove.join(f.strip_prefix(cartella).unwrap());
        std::fs::create_dir_all(a.parent().unwrap()).map_err(|_| "Non riesco a scrivere sul disco.")?;
        // a mod that is on can't be overwritten: if it's already the same file, fine
        if std::fs::copy(&f, &a).is_err() && peso(&a) != peso(&f) { return Err("Una mod è accesa e blocca un file. Spegni le mod e riprova.".into()) }
    }
    Ok(())
}
/// The program of an app that was chosen: installing it from the store will find it already here.
pub fn metti_programma(dati: &Path, k: &str) {
    for f in crate::app::file_in(&dati.join(ARRIVATE).join("programmi").join(k)) {
        let a = crate::app::scorta(dati, &f.file_name().unwrap().to_string_lossy());
        let _ = std::fs::create_dir_all(a.parent().unwrap()).and_then(|_| std::fs::rename(&f, a));
    }
}
/// Moves the folder away in one go, so it's all or nothing.
fn sposta(dati: &Path) -> Option<std::path::PathBuf> {
    let a = (1..).map(|i| dati.with_file_name(format!("RustyHub-prima-{i}"))).find(|p| !p.exists())?;
    // an antivirus may be reading a file for a moment
    (0..20).any(|_| std::fs::rename(dati, &a).is_ok() || { std::thread::sleep(std::time::Duration::from_millis(250)); false }).then_some(a)
}
/// To start over. If the Recycle Bin doesn't take it, the folder stays next to the new one: nothing is lost.
pub fn svuota(dati: &Path, c: &Config, impostazioni: bool, moduli: bool) -> bool {
    !dati.exists() || sposta(dati).is_some_and(|p| { if tieni(&p, dati, c, impostazioni, moduli).is_ok() { crate::app::nel_cestino(&p); } true })
}
/// Takes back from the old folder what was not to be removed.
fn tieni(prima: &Path, dati: &Path, c: &Config, impostazioni: bool, moduli: bool) -> std::io::Result<()> {
    if impostazioni && moduli { return Ok(()) }
    std::fs::create_dir_all(dati)?;
    // the images and videos belong to both
    for (d, si) in [("mod", !moduli), ("file", true)] { if si && prima.join(d).is_dir() { std::fs::rename(prima.join(d), dati.join(d))? } }
    let mut n = Config { app: Default::default(), ..c.clone() };
    if impostazioni { n.generali = crate::config::Generali { lingua: crate::language::di_windows().into(), configurato: true, novita: env!("CARGO_PKG_VERSION").into(), ..Default::default() } }
    if moduli { n.moduli.clear() }
    n.salva(dati)
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::config::ComeMod;
    use serde_json::json;
    #[test]
    fn sposta_tutto_o_niente() {
        let d = std::env::temp_dir().join(format!("rustyhub-zero-{}", std::process::id()));
        let dati = d.join("RustyHub");
        for n in 1..3 {
            std::fs::create_dir_all(dati.join("mod")).unwrap();
            std::fs::write(dati.join("mod/x"), "x").unwrap();
            let a = sposta(&dati).unwrap();
            assert!(a.ends_with(format!("RustyHub-prima-{n}")) && a.join("mod/x").exists() && !dati.exists());
        }
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn tiene_quello_che_non_si_toglie() {
        let d = std::env::temp_dir().join(format!("rustyhub-tieni-{}", std::process::id()));
        let mut c = Config::default();
        c.generali.scorciatoia = "x".into();
        c.moduli.entry("barra".into()).or_default().accesa = true;
        c.app.insert("arke".into(), Default::default());
        for (i, (impostazioni, moduli)) in [(true, false), (false, true), (false, false), (true, true)].into_iter().enumerate() {
            let (p, n) = (d.join(format!("p{i}")), d.join(format!("n{i}")));
            for x in ["mod/barra", "file", "app/arke"] { std::fs::create_dir_all(p.join(x)).unwrap() }
            tieni(&p, &n, &c, impostazioni, moduli).unwrap();
            if impostazioni && moduli { assert!(!n.exists()); continue }
            let l = Config::leggi(&n);
            assert!(l.app.is_empty() && !n.join("app").exists() && n.join("file").exists());
            assert_eq!((l.generali.scorciatoia.is_empty(), l.moduli.is_empty(), !n.join("mod/barra").exists()), (impostazioni, moduli, moduli));
        }
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn va_e_torna_su_un_altro_pc() {
        let d = std::env::temp_dir().join(format!("rustyhub-valigia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (a, b, zip) = (d.join("a"), d.join("b"), d.join("tutto.zip"));
        let accanto = d.join("programma/mod");
        for x in [a.join("mod/mia"), a.join("mod/barra"), accanto.join("barra")] { std::fs::create_dir_all(x).unwrap() }
        for (f, t) in [("mod.toml", "y"), ("barra.exe", "programma")] { std::fs::write(accanto.join("barra").join(f), t).unwrap() }
        std::fs::write(a.join("mod/barra/dati.toml"), "dati").unwrap();
        std::fs::create_dir_all(&b).unwrap();
        for (f, t) in [("mod/mia/mod.toml", "x"), ("film è.mkv", "video"), ("nota.md", "privata")] { std::fs::write(a.join(f), t).unwrap() }
        let p = |f: &str| a.join(f).display().to_string();
        let mut c = Config::default();
        c.generali.lingua = "en".into();
        let s = c.moduli.entry("barra".into()).or_default();
        (s.installata, s.accesa) = (true, true);
        s.valori.insert("cartelle".into(), json!([{ "percorso": p(""), "icona": p("film è.mkv") }]));
        s.valori.insert("ripiano".into(), json!([p("film è.mkv")]));
        s.valori.insert("altro".into(), json!(p("nota.md")));
        c.app.insert("coso".into(), crate::config::AppScelta { exe: "coso.exe".into(), da: "a/coso".into(), come_mod: Some(ComeMod { sempre: true }), ..Default::default() });
        let dell_app = Trovate { id: "coso".into(), file: vec![(a.join("nota.md"), "roaming/coso/nota.md".into())], peso: 7 };
        std::fs::create_dir_all(a.join("icone")).unwrap();
        std::fs::write(icona(&a, "coso"), "png").unwrap();
        esporta(&a, Some(&accanto), &c, &[dell_app], |d| { std::fs::create_dir_all(d.join("coso")).unwrap(); std::fs::write(d.join("coso/abc"), "exe").unwrap(); Ok(()) }, &zip).unwrap();
        assert!(esporta(&a, None, &c, &[], |_| Err("rete".into()), &d.join("no.zip")).is_err() && !d.join("no.zip").exists());
        assert!(!a.join("esporta.tmp").exists() && a.join("film è.mkv").exists());
        std::fs::write(b.join("impostazioni.json"), "prima").unwrap();
        let n = importa(&b, &zip).unwrap();
        c.app.get_mut("coso").unwrap().come_mod = Some(ComeMod { sempre: false }); // the rest is the same, but nothing starts by itself
        assert_eq!((n.generali.lingua.as_str(), &n.app), ("en", &c.app));
        assert!(n.moduli["barra"].installata && !n.moduli["barra"].accesa);
        let v = &n.moduli["barra"].valori;
        assert_eq!(std::fs::read_to_string(v["cartelle"][0]["icona"].as_str().unwrap()).unwrap(), "video");
        assert_eq!((&v["ripiano"][0], &v["altro"]), (&json!(p("film è.mkv")), &json!(p("nota.md")))); // not copied
        assert_eq!(std::fs::read_to_string(b.join("impostazioni-prima.json")).unwrap(), "prima");
        assert!(!b.join("mod").exists() && !b.join("programmi").exists()); // until it's chosen
        metti_programma(&b, "coso");
        assert_eq!(std::fs::read_to_string(crate::app::scorta(&b, "abc")).unwrap(), "exe");
        for m in ["mia", "barra"] { metti_mod(&b.join(ARRIVATE).join("mod").join(m), &b).unwrap() }
        assert!(b.join("mod/mia/mod.toml").exists());
        // a different file with the same name stays, the same one isn't copied twice
        let video = |c: &Config| c.moduli["barra"].valori["cartelle"][0]["icona"].as_str().unwrap().to_string();
        assert_eq!(video(&importa(&b, &zip).unwrap()), video(&n));
        std::fs::write(video(&n), "un altro").unwrap();
        let altro = video(&importa(&b, &zip).unwrap());
        assert_eq!((std::fs::read_to_string(video(&n)).unwrap(), std::fs::read_to_string(altro).unwrap()), ("un altro".into(), "video".into()));
        assert_eq!(std::fs::read_to_string(b.join(ARRIVATE).join("app/coso/roaming/coso/nota.md")).unwrap(), "privata");
        assert_eq!(std::fs::read_to_string(icona(&b, "coso")).unwrap(), "png");
        // also the mods next to the program, together with their data
        for (f, t) in [("mod.toml", "y"), ("barra.exe", "programma"), ("dati.toml", "dati")] { assert_eq!(std::fs::read_to_string(b.join("mod/barra").join(f)).unwrap(), t) }
        assert!(importa(&b, &a.join("nota.md")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
