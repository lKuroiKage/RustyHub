//! Export and import: settings, added mods and the chosen images or videos, in a single .zip file. Apps are downloaded again.
use crate::{app::{copia, estrai, tar}, config::Config};
use rustyhub_mod::serde_json::{self, Value};
use std::path::Path;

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
fn con_cartella<T>(p: &Path, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    let _ = std::fs::remove_dir_all(p);
    let r = std::fs::create_dir_all(p).map_err(|_| "Non riesco a scrivere sul disco.".into()).and_then(|_| f());
    let _ = std::fs::remove_dir_all(p);
    r
}

pub fn esporta(dati: &Path, c: &Config, dest: &Path) -> Result<(), String> {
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
        if dati.join("mod").is_dir() { male |= copia(&dati.join("mod"), &t.join("mod")).is_err() }
        let nuovo = dest.with_extension("nuovo.zip");
        if male || !tar(&["-a".as_ref(), "-cf".as_ref(), nuovo.as_ref(), "-C".as_ref(), t.as_ref(), ".".as_ref()]) || std::fs::rename(&nuovo, dest).is_err() { let _ = std::fs::remove_file(nuovo); return Err("Non riesco a scrivere sul disco.".into()) }
        Ok(())
    })
}

/// Returns the settings to use instead of the current ones, which are saved in `impostazioni-prima.json`.
pub fn importa(dati: &Path, zip: &Path) -> Result<Config, String> {
    let t = dati.join("importa.tmp");
    con_cartella(&t, || {
        estrai(zip, &t)?;
        let no = || "Questo file non è stato esportato da RustyHub.".to_string();
        let testo = std::fs::read_to_string(t.join("impostazioni.json")).map_err(|_| no())?;
        let mut v: Value = serde_json::from_str(&testo).map_err(|_| no())?;
        if !v["generali"].is_object() || !v["mod"].is_object() { return Err(no()) }
        testi(&mut v, &mut |s| if let Some(n) = s.strip_prefix(SEGNO) { *s = if n.contains(['/', '\\', ':']) || n == ".." { String::new() } else { dati.join("file").join(n).display().to_string() } });
        let mut c: Config = serde_json::from_value(v).map_err(|_| no())?;
        // it may be someone else's: nothing starts by itself, whoever imports it turns on what they trust
        c.moduli.values_mut().for_each(|m| m.accesa = false);
        c.app.values_mut().filter_map(|a| a.come_mod.as_mut()).for_each(|m| m.sempre = false);
        for d in ["file", "mod"] {
            for f in crate::app::file_in(&t.join(d)) {
                let a = dati.join(d).join(f.strip_prefix(t.join(d)).unwrap());
                let peso = |p: &Path| std::fs::metadata(p).map_or(0, |m| m.len());
                std::fs::create_dir_all(a.parent().unwrap()).map_err(|_| "Non riesco a scrivere sul disco.")?;
                // a wallpaper that is playing can't be overwritten: if it's already the same file, fine
                if std::fs::copy(&f, &a).is_err() && peso(&a) != peso(&f) { return Err("Una mod è accesa e blocca un file. Spegni le mod e riprova.".into()) }
            }
        }
        let ora = dati.join("impostazioni.json");
        if ora.exists() { std::fs::copy(ora, dati.join("impostazioni-prima.json")).map_err(|_| "Non riesco a scrivere sul disco.")?; }
        Ok(c)
    })
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::config::ComeMod;
    use serde_json::json;
    #[test]
    fn va_e_torna_su_un_altro_pc() {
        let d = std::env::temp_dir().join(format!("rustyhub-valigia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (a, b, zip) = (d.join("a"), d.join("b"), d.join("tutto.zip"));
        std::fs::create_dir_all(a.join("mod/mia")).unwrap();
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
        esporta(&a, &c, &zip).unwrap();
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
        assert!(b.join("mod/mia/mod.toml").exists());
        assert!(importa(&b, &a.join("nota.md")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
