//! RustyHub che aggiorna sé stesso: scarica la versione nuova, controlla che parta e la mette al posto di questa.
//! Le mod aggiunte e le impostazioni non si toccano. Poi il nucleo si riavvia.
use crate::app::{self, Esito, Proposta};
use std::{os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command, time::Duration};

const PROGETTO: &str = "lKuroiKage/RustyHub";
const PROGRAMMA: &str = "rustyhub.exe";
const CARTELLA: &str = "Non posso scrivere nella cartella di RustyHub.";

/// La versione nuova, se c'è. Non scarica nulla.
pub fn cerca() -> Esito<Option<Proposta>> { app::cerca(PROGETTO, false).map(|p| Some(p).filter(|p| app::piu_nuova(&p.app.versione, env!("CARGO_PKG_VERSION")))) }

pub fn installa(p: &Proposta, avanza: impl Fn(u64)) -> Esito<()> {
    if p.impronta.is_empty() { return Err("Nessuna impronta pubblicata: non posso controllare che il file sia integro.".into()) }
    let qui = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf())).ok_or("Non trovo la cartella di RustyHub.")?;
    let b = app::scarica_giusto(p, avanza)?;
    let prova = qui.join(".rustyhub-nuovo"); // sullo stesso disco: basta spostare i file
    let r = (|| -> Esito<()> {
        let _ = std::fs::remove_dir_all(&prova);
        std::fs::create_dir_all(&prova).map_err(|_| CARTELLA)?;
        let zip = prova.join("scaricato.zip");
        std::fs::write(&zip, &b).map_err(|_| CARTELLA)?;
        app::estrai(&zip, &prova)?;
        std::fs::remove_file(&zip).map_err(|_| CARTELLA)?;
        let exe = app::file_in(&prova).into_iter().filter(|f| f.file_name().is_some_and(|n| n == PROGRAMMA)).min_by_key(|f| f.components().count());
        let exe = exe.filter(|e| parte(e, &p.app.versione)).ok_or("La versione nuova non parte su questo PC. C’è ancora quella di prima.")?;
        sostituisci(exe.parent().unwrap(), &qui).map_err(|_| CARTELLA.into())
    })();
    let _ = std::fs::remove_dir_all(&prova);
    r
}
/// Il programma scaricato si avvia davvero ed è la versione promessa.
fn parte(exe: &Path, versione: &str) -> bool {
    Command::new(exe).arg("--version").creation_flags(0x0800_0000).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == format!("rustyhub {versione}"))
}
fn vecchio(f: &Path) -> PathBuf { let mut n = f.as_os_str().to_owned(); n.push(".vecchio"); n.into() }
/// Un programma aperto non si può sovrascrivere, ma si può rinominare. Se qualcosa va storto torna tutto com'era.
fn sostituisci(da: &Path, a: &Path) -> std::io::Result<()> {
    let mut fatti: Vec<(PathBuf, bool)> = vec![];
    let r = app::file_in(da).into_iter().try_for_each(|f| {
        let x = a.join(f.strip_prefix(da).unwrap());
        std::fs::create_dir_all(x.parent().unwrap())?;
        let _ = std::fs::remove_file(vecchio(&x));
        let cera = x.is_file();
        if cera { std::fs::rename(&x, vecchio(&x))? }
        fatti.push((x.clone(), cera));
        std::fs::rename(&f, &x)
    });
    for (x, cera) in fatti.iter().rev() {
        if r.is_ok() { let _ = std::fs::remove_file(vecchio(x)); continue }
        let _ = std::fs::remove_file(x);
        if *cera { let _ = std::fs::rename(vecchio(x), x); }
    }
    r
}
/// Toglie il programma di prima, appena ha finito di chiudersi.
pub fn pulisci() {
    let Some(v) = std::env::current_exe().ok().map(|e| vecchio(&e.with_file_name(PROGRAMMA))).filter(|v| v.is_file()) else { return };
    std::thread::spawn(move || for _ in 0..40 { if std::fs::remove_file(&v).is_ok() { break } std::thread::sleep(Duration::from_millis(500)) });
}
/// Per chi lo ha attivato: poco dopo l'avvio, e di nuovo se manca la rete. Vero se la versione nuova è pronta.
pub fn da_solo() -> bool {
    for attesa in [20, 300, 900] {
        std::thread::sleep(Duration::from_secs(attesa));
        match cerca().and_then(|p| p.map(|p| installa(&p, |_| {})).transpose()) { Ok(x) => return x.is_some(), Err(_) => {} }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scambio_e_ritorno() {
        let d = std::env::temp_dir().join(format!("rustyhub-rinnova-{}", std::process::id()));
        let (n, q) = (d.join("n"), d.join("q"));
        let scrivi = |p: PathBuf, t: &str| { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap() };
        let leggi = |p: &str| std::fs::read_to_string(q.join(p)).unwrap();
        for (p, t) in [("rustyhub.exe", "nuovo"), ("LICENSE", "nuova"), ("mod/x/x.exe", "x")] { scrivi(n.join(p), t) }
        for (p, t) in [("rustyhub.exe", "prima"), ("mod/mia/mia.exe", "mia")] { scrivi(q.join(p), t) }
        sostituisci(&n, &q).unwrap();
        assert_eq!([leggi("rustyhub.exe"), leggi("LICENSE"), leggi("mod/x/x.exe"), leggi("mod/mia/mia.exe")], ["nuovo", "nuova", "x", "mia"]);
        assert!(!q.join("rustyhub.exe.vecchio").exists());
        // un file che non si può spostare: torna tutto com'era
        for (p, t) in [("rustyhub.exe", "terzo"), ("LICENSE", "terza"), ("nuovo.txt", "z")] { scrivi(n.join(p), t) }
        use std::os::windows::fs::OpenOptionsExt;
        for bloccato in ["LICENSE", "rustyhub.exe"] {
            let fermo = std::fs::OpenOptions::new().read(true).share_mode(1).open(q.join(bloccato)).unwrap();
            assert!(sostituisci(&n, &q).is_err());
            drop(fermo);
            assert_eq!([leggi("rustyhub.exe"), leggi("LICENSE")], ["nuovo", "nuova"]);
            assert!(!q.join("nuovo.txt").exists() && !app::file_in(&q).iter().any(|f| f.extension().is_some_and(|e| e == "vecchio")));
            for (p, t) in [("rustyhub.exe", "terzo"), ("LICENSE", "terza"), ("nuovo.txt", "z")] { scrivi(n.join(p), t) }
        }
        assert!(!parte(&q.join("rustyhub.exe"), "1.0"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
