//! An app used as a mod sits among the mods but doesn't turn off: RustyHub can only keep it open. It can't talk to it: it only knows whether it's open.
use crate::config::{Fase, StatoMod};
use std::time::{Duration, Instant};

const PARTENZA: Duration = Duration::from_secs(20);
const TENTATIVI: u32 = 3;

pub struct Viva { pub stato: StatoMod, da: Instant, cadute: u32 }
impl Default for Viva { fn default() -> Viva { Viva { stato: StatoMod::default(), da: Instant::now(), cadute: 0 } } }
impl Viva {
    fn metti(&mut self, fase: Fase, testo: &str) { self.stato = StatoMod { fase, testo: testo.into(), pid: 0 } }
    /// Updates the state. True if it should be started now.
    pub fn passo(&mut self, aperta: bool, esiste: bool, ora: Instant) -> bool {
        if aperta {
            if self.stato.fase != Fase::Accesa { self.metti(Fase::Accesa, ""); self.da = ora } else if ora - self.da > Duration::from_secs(60) { self.cadute = 0 }
            return false;
        }
        if !esiste { self.metti(Fase::Bloccata, "Il suo programma non c’è più."); return false }
        match self.stato.fase {
            Fase::Bloccata => return false,
            Fase::Avvio if ora - self.da < PARTENZA => return false,
            // no more attempts: permission may have been denied, and Windows would ask again
            Fase::Avvio => { self.metti(Fase::Bloccata, "Il suo programma non parte."); return false }
            Fase::Accesa => {
                self.cadute += 1;
                if self.cadute >= TENTATIVI { self.metti(Fase::Bloccata, "Si è chiusa da sola più volte."); return false }
            }
            Fase::Spenta | Fase::Errore => {}
        }
        self.metti(Fase::Avvio, "");
        self.da = ora;
        true
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn parte_cade_e_riparte() {
        let (mut v, t) = (Viva::default(), Instant::now());
        let s = |n| t + Duration::from_secs(n);
        assert!(v.passo(false, true, s(1)) && !v.passo(false, true, s(3)) && v.stato.fase == Fase::Avvio);
        assert!(!v.passo(true, true, s(5)) && v.stato.fase == Fase::Accesa);
        assert!(v.passo(false, true, s(7)) && !v.passo(true, true, s(9)) && v.passo(false, true, s(11)) && !v.passo(true, true, s(13)));
        assert!(!v.passo(false, true, s(15)) && v.stato.fase == Fase::Bloccata); // third time in a row
        // open for a long time: old crashes no longer count
        let mut v = Viva::default();
        v.passo(false, true, s(0)); v.passo(true, true, s(1));
        for n in 1..6 { v.passo(true, true, s(n * 100)); assert!(v.passo(false, true, s(n * 100 + 1))); v.passo(true, true, s(n * 100 + 2)); }
    }
    #[test]
    fn non_insiste() {
        let t = Instant::now();
        let s = |n| t + Duration::from_secs(n);
        let mut v = Viva::default();
        assert!(v.passo(false, true, s(0)) && !v.passo(false, true, s(30)) && v.stato.fase == Fase::Bloccata && !v.passo(false, true, s(90)));
        assert!(!v.passo(true, true, s(91)) && v.stato.fase == Fase::Accesa); // permission given late
        assert!(!Viva::default().passo(false, false, s(0))); // program removed
        assert!(!Viva::default().passo(true, true, s(0))); // already open: don't open another
    }
    #[test]
    fn scelte_vecchie() {
        let f = |t: &str| rustyhub_mod::serde_json::from_str::<crate::config::ComeMod>(t).unwrap().sempre;
        assert!(f(r#"{"accesa":true,"riavvia":true}"#) && !f(r#"{"accesa":false,"riavvia":true}"#) && f(r#"{"sempre":true}"#));
    }
}
