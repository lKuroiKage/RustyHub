//! Collegamento tra una mod e RustyHub.
//!
//! RustyHub avvia il programma della mod e gli parla con righe JSON: scrive sul suo standard input e legge
//! il suo standard output. Quando l'input si chiude, la mod deve chiudersi.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::io::{BufRead, Write};

pub use serde_json;
pub type Valori = Map<String, Value>;

/// Da RustyHub alla mod.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum VersoMod {
    /// Tutte le impostazioni. Arriva all'avvio e a ogni modifica.
    Impostazioni { lingua: String, valori: Valori },
    /// Premuto un pulsante di tipo "azione".
    Azione { nome: String },
    /// Ogni secondo. Rispondere con [`vivo`] dal thread principale: se resta bloccato, RustyHub riavvia la mod.
    Ping,
    /// RustyHub si chiude o la mod è stata spenta.
    Esci,
}

/// Dalla mod a RustyHub.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum DaMod {
    Pronta,
    /// La mod è accesa ma non può lavorare: il testo compare nella sua pagina.
    Errore { testo: String },
    Vivo,
    /// Ricorda un'impostazione decisa dentro la mod, per esempio una posizione.
    Salva { chiave: String, valore: Value },
}

fn scrivi(m: &DaMod) {
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "{}", serde_json::to_string(m).unwrap());
    let _ = o.flush();
}
pub fn pronta() { scrivi(&DaMod::Pronta) }
pub fn errore(testo: impl Into<String>) { scrivi(&DaMod::Errore { testo: testo.into() }) }
pub fn vivo() { scrivi(&DaMod::Vivo) }
pub fn salva(chiave: &str, valore: impl Into<Value>) { scrivi(&DaMod::Salva { chiave: chiave.into(), valore: valore.into() }) }

/// Legge i messaggi in un thread a parte e li consegna a `ricevi`, che deve passarli al thread principale.
/// Dopo `Esci` la mod ha 2 secondi per chiudersi da sola.
pub fn ascolta(ricevi: impl Fn(VersoMod) + Send + 'static) {
    std::thread::spawn(move || {
        for riga in std::io::stdin().lock().lines() {
            let Ok(riga) = riga else { break };
            match serde_json::from_str(&riga) {
                Ok(VersoMod::Esci) => break,
                Ok(m) => ricevi(m),
                Err(_) => {} // messaggio di una versione più nuova: si ignora
            }
        }
        ricevi(VersoMod::Esci);
        std::thread::sleep(std::time::Duration::from_secs(2));
        std::process::exit(0);
    });
}

/// Il processo fa parte dell'app? `app` è una voce di `_app`: una cartella che finisce con `\`, oppure un programma. Tutto minuscolo.
///
/// Un programma installato in una cartella sua porta con sé gli altri della stessa cartella, e quelli con lo stesso inizio
/// nelle cartelle accanto: `Argus\argus.exe` lavora con `Argus Privileged\...\argus-admin.exe`.
pub fn fa_parte(app: &str, processo: &str) -> bool {
    if app.ends_with('\\') { return processo.starts_with(app) }
    if app == processo { return true }
    let Some((cartella, nome)) = app.rsplit_once('\\') else { return false };
    let sua = cartella.rsplit_once('\\').is_some_and(|(sopra, _)| ["program files", "program files (x86)", "programs", "local"].contains(&sopra.rsplit('\\').next().unwrap_or("")));
    let Some(resto) = processo.strip_prefix(cartella).filter(|_| sua) else { return false };
    let base = nome.trim_end_matches(".exe");
    resto.starts_with('\\') || resto.starts_with(' ') && processo.rsplit('\\').next().and_then(|n| n.strip_prefix(base)).is_some_and(|n| n.starts_with(['-', '_', '.']))
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn processi_della_stessa_app() {
        let a = r"c:\program files\argus\argus.exe";
        for p in [a, r"c:\program files\argus\aiuto.exe", r"c:\program files\argus privileged\runtime\x\argus-admin.exe"] { assert!(fa_parte(a, p), "{p}") }
        for p in [r"c:\program files\argus privileged\altro.exe", r"c:\program files\argus privileged\argusto.exe", r"c:\program files\argusmonitor\argus-x.exe", ""] { assert!(!fa_parte(a, p), "{p}") }
        // una cartella con dentro di tutto non è dell'app
        assert!(!fa_parte(r"c:\users\io\downloads\coso.exe", r"c:\users\io\downloads\altro.exe") && !fa_parte(r"c:\windows\system32\charmap.exe", r"c:\windows\system32\cmd.exe"));
        assert!(fa_parte(r"d:\app\arke\", r"d:\app\arke\bin\x.exe") && !fa_parte(r"d:\app\arke\", r"d:\app\arke2\x.exe"));
    }
    #[test]
    fn formato_delle_righe() {
        assert_eq!(serde_json::to_string(&DaMod::Errore { testo: "x".into() }).unwrap(), r#"{"tipo":"errore","testo":"x"}"#);
        assert_eq!(serde_json::from_str::<VersoMod>(r#"{"tipo":"ping"}"#).unwrap(), VersoMod::Ping);
    }
}
