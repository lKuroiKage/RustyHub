//! Un'app usata come mod sta tra le mod ma non si spegne: RustyHub può solo tenerla aperta. Non le può parlare: sa solo se è aperta.
use crate::config::{Fase, StatoMod};
use std::time::{Duration, Instant};

const PARTENZA: Duration = Duration::from_secs(20);
const TENTATIVI: u32 = 3;

pub struct Viva { pub stato: StatoMod, da: Instant, cadute: u32 }
impl Default for Viva { fn default() -> Viva { Viva { stato: StatoMod::default(), da: Instant::now(), cadute: 0 } } }
impl Viva {
    fn metti(&mut self, fase: Fase, testo: &str) { self.stato = StatoMod { fase, testo: testo.into(), pid: 0 } }
    /// Aggiorna lo stato. Vero se adesso va avviata.
    pub fn passo(&mut self, aperta: bool, esiste: bool, ora: Instant) -> bool {
        if aperta {
            if self.stato.fase != Fase::Accesa { self.metti(Fase::Accesa, ""); self.da = ora } else if ora - self.da > Duration::from_secs(60) { self.cadute = 0 }
            return false;
        }
        if !esiste { self.metti(Fase::Bloccata, "Il suo programma non c’è più."); return false }
        match self.stato.fase {
            Fase::Bloccata => return false,
            Fase::Avvio if ora - self.da < PARTENZA => return false,
            // niente altri tentativi: può essere un permesso negato, e Windows lo chiederebbe di nuovo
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
        assert!(!v.passo(false, true, s(15)) && v.stato.fase == Fase::Bloccata); // terza volta di fila
        // aperta a lungo: le cadute vecchie non contano più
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
        assert!(!v.passo(true, true, s(91)) && v.stato.fase == Fase::Accesa); // permesso dato tardi
        assert!(!Viva::default().passo(false, false, s(0))); // programma tolto
        assert!(!Viva::default().passo(true, true, s(0))); // già aperta: non se ne apre un'altra
    }
    #[test]
    fn scelte_vecchie() {
        let f = |t: &str| rustyhub_mod::serde_json::from_str::<crate::config::ComeMod>(t).unwrap().sempre;
        assert!(f(r#"{"accesa":true,"riavvia":true}"#) && !f(r#"{"accesa":false,"riavvia":true}"#) && f(r#"{"sempre":true}"#));
    }
}
