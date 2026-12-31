//! The apps' own settings. Each app keeps them in the user's folders, almost always in one with its name: they're found there, exported and put back.
use crate::{app::{self, codice, file_in}, config::AppScelta};
use std::path::{Path, PathBuf};

/// What was found of an app: each file, and where it goes in the export.
pub struct Trovate { pub id: String, pub file: Vec<(PathBuf, PathBuf)>, pub peso: u64 }
type Basi = Vec<(&'static str, PathBuf)>;
/// Where apps keep their settings. In the export each place has its own name: the user's folder changes from PC to PC.
pub fn basi() -> Basi {
    [("roaming", "APPDATA", ""), ("local", "LOCALAPPDATA", ""), ("config", "USERPROFILE", ".config"), ("home", "USERPROFILE", "")].iter().filter_map(|(n, v, d)| Some((*n, PathBuf::from(std::env::var_os(v)?).join(d)))).collect()
}
fn lettere(s: &str) -> String { s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() }
/// Its possible names, and its author.
fn nomi(k: &str, a: &AppScelta) -> (Vec<String>, String) {
    let (autore, progetto) = app::suo_progetto(a).split_once('/').unwrap_or_default();
    let exe = Path::new(&a.exe).file_stem().unwrap_or_default().to_string_lossy();
    let mut n: Vec<_> = [k, &a.nome, progetto, &exe].iter().map(|x| lettere(x)).collect();
    // names that would take someone else's folder
    n.retain(|x| x.len() > 2 && !["app", "apps", "windows", "microsoft", "programs", "packages", "temp", "config", "local", "rustyhub"].contains(&x.as_str()));
    (n, lettere(autore))
}
/// `Arke`, `dev.argus.taskmanager`, and in the user's folder only `.arke`.
fn sua(base: &str, cartella: &str, nomi: &[String]) -> bool {
    let c = if base == "home" { let Some(c) = cartella.strip_prefix('.') else { return false }; c } else { cartella };
    let pezzi: Vec<&str> = c.split('.').collect();
    nomi.contains(&lettere(c)) || pezzi.len() > 2 && pezzi[1..].iter().any(|p| nomi.contains(&lettere(p)))
}
/// Also `Author\App`.
fn ammessa(base: &str, relativo: &Path, nomi: &[String], autore: &str) -> bool {
    let mut p = relativo.iter().map(|x| x.to_string_lossy());
    let (Some(a), b) = (p.next(), p.next()) else { return false };
    sua(base, &a, nomi) || base != "home" && !autore.is_empty() && lettere(&a) == autore && b.is_some_and(|b| nomi.contains(&lettere(&b)))
}
/// Rebuilt by the app, or programs: an export only carries settings.
fn inutile(f: &Path) -> bool {
    f.iter().any(|x| { let x = x.to_string_lossy().to_lowercase(); x.contains("cache") || ["log", "logs", "temp", "tmp", "thumbs", "thumbnails", "crashpad", "crashes", "lock", "lockfile"].contains(&x.as_str()) })
        || f.extension().is_some_and(|e| ["exe", "dll", "msi", "sys", "com", "scr", "bat", "cmd", "ps1", "vbs", "lnk", "log", "lock", "tmp"].contains(&e.to_string_lossy().to_lowercase().as_str()))
}
fn cartelle(d: &Path) -> Vec<PathBuf> { std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect() }

pub fn trova(basi: &Basi, k: &str, a: &AppScelta) -> Option<Trovate> {
    let (nomi, autore) = nomi(k, a);
    let mut t = Trovate { id: k.into(), file: vec![], peso: 0 };
    for (n, base) in basi {
        let va = |d: &PathBuf| ammessa(n, d.strip_prefix(base).unwrap(), &nomi, &autore);
        let mut trovate = vec![];
        for d in cartelle(base) { if va(&d) { trovate.push(d) } else if !autore.is_empty() && d.file_name().is_some_and(|x| lettere(&x.to_string_lossy()) == autore) { trovate.extend(cartelle(&d).into_iter().filter(va)) } }
        for d in trovate {
            // here the app itself is installed: it gets downloaded again
            if std::fs::read_dir(&d).into_iter().flatten().flatten().any(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"))) { continue }
            for f in file_in(&d) {
                let r = f.strip_prefix(base).unwrap().to_path_buf();
                if inutile(&r) { continue }
                t.peso += std::fs::metadata(&f).map_or(0, |m| m.len());
                t.file.push((f, Path::new(n).join(r)));
            }
        }
    }
    (!t.file.is_empty()).then_some(t)
}
/// Into the folder that becomes the exported file.
pub fn esporta(t: &[Trovate], dove: &Path) -> Result<(), String> {
    for (f, r, id) in t.iter().flat_map(|t| t.file.iter().map(|(f, r)| (f, r, &t.id))) {
        let a = dove.join(id).join(r);
        let e = std::fs::create_dir_all(a.parent().unwrap()).and_then(|_| std::fs::copy(f, a));
        if e.is_err() && f.exists() { return Err("Un’app è aperta e blocca un file. Chiudila e riprova.".into()) }
    }
    Ok(())
}
/// Puts them back. What was there goes to `prima`. False if something is missing, for example because the app is open.
pub fn ripristina(basi: &Basi, da: &Path, prima: &Path, k: &str, a: &AppScelta) -> bool {
    if codice(k) != k { return false } // the file may be someone else's: only in the app's own folders
    let (nomi, autore) = nomi(k, a);
    let mut bene = true;
    for (n, base) in basi {
        let da = da.join(k).join(n);
        for f in file_in(&da) {
            let r = f.strip_prefix(&da).unwrap();
            if !ammessa(n, r, &nomi, &autore) || r.components().count() < 2 || inutile(r) { continue }
            let (a, vecchio) = (base.join(r), prima.join(k).join(n).join(r));
            let copia = |x: &Path, y: &Path| std::fs::create_dir_all(y.parent().unwrap()).and_then(|_| std::fs::copy(x, y)).is_ok();
            if a.exists() && !copia(&a, &vecchio) { bene = false; continue }
            // the pending changes of the database that was there would ruin the one that arrives
            for coda in ["-wal", "-shm"] {
                let con = |p: &Path| { let mut x = p.as_os_str().to_owned(); x.push(coda); PathBuf::from(x) };
                if con(&a).exists() && !con(&f).exists() { bene &= copia(&con(&a), &con(&vecchio)) && std::fs::remove_file(con(&a)).is_ok() }
            }
            bene &= copia(&f, &a);
        }
    }
    bene
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::config::Notizie;
    #[test]
    fn vanno_e_tornano_solo_le_sue() {
        let d = std::env::temp_dir().join(format!("rustyhub-dati-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let pc = |n: &str| -> Basi { [("roaming", "r"), ("local", "l"), ("home", "h")].map(|(b, x)| (b, d.join(n).join(x))).to_vec() };
        let scrivi = |f: &str, t: &str| { let f = d.join(f); std::fs::create_dir_all(f.parent().unwrap()).unwrap(); std::fs::write(f, t).unwrap() };
        let argus = AppScelta { nome: "Argus".into(), exe: r"C:\x\argus.exe".into(), notizie: Notizie { progetto: "Ray-lea/Argus".into(), ..Default::default() }, ..Default::default() };
        for f in ["r/dev.argus.taskmanager/preferences.json", "l/Ray-lea/Argus/db", "h/.argus/x.toml", "r/dev.argus.taskmanager/logs/a.txt", "l/dev.argus.taskmanager/GPUCache/b", "r/dev.argus.taskmanager/y.bat", "r/Altro/argus/z", "l/Ray-lea/Altra/z", "h/argus/foto.png", "l/argus/argus.exe", "l/argus/z"] { scrivi(&format!("a/{f}"), "nuovo") }
        let t = trova(&pc("a"), "argus", &argus).unwrap();
        let mut v: Vec<_> = t.file.iter().map(|f| f.1.display().to_string().replace('\\', "/")).collect();
        v.sort();
        assert_eq!(v, ["home/.argus/x.toml", "local/Ray-lea/Argus/db", "roaming/dev.argus.taskmanager/preferences.json"]);
        assert_eq!(t.peso, 15);
        esporta(&[t], &d.join("file")).unwrap();
        scrivi("b/r/dev.argus.taskmanager/preferences.json", "vecchio");
        scrivi("b/l/Ray-lea/Argus/db-wal", "vecchio");
        scrivi("file/argus/roaming/Startup/cattivo.txt", "no"); // a file made by hand can't write elsewhere
        assert!(ripristina(&pc("b"), &d.join("file"), &d.join("prima"), "argus", &argus));
        let leggi = |f: &str| std::fs::read_to_string(d.join(f)).unwrap_or_default();
        for f in ["b/r/dev.argus.taskmanager/preferences.json", "b/l/Ray-lea/Argus/db", "b/h/.argus/x.toml"] { assert_eq!(leggi(f), "nuovo") }
        assert_eq!((leggi("prima/argus/roaming/dev.argus.taskmanager/preferences.json"), leggi("prima/argus/local/Ray-lea/Argus/db-wal")), ("vecchio".into(), "vecchio".into()));
        assert!(!d.join("b/r/Startup").exists() && !d.join("b/l/Ray-lea/Argus/db-wal").exists());
        assert!(!ripristina(&pc("b"), &d.join("file"), &d.join("prima"), "x/argus", &argus)); // not a plain name
        assert!(trova(&pc("a"), "app", &AppScelta { nome: "App".into(), ..Default::default() }).is_none());
        std::fs::remove_dir_all(d).unwrap();
    }
}
