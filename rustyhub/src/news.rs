//! What's new in each version, newest first: shown once after an update, and from Settings.
//! Add the new version here together with RELEASE_NOTES.md. Each text is in Italian and in English.
type Testo = (&'static str, &'static str);
pub struct Versione { pub numero: &'static str, giorno: u8, mese: u8, anno: u16, pub gruppi: &'static [(Testo, &'static [Testo])] }
const NUOVO: Testo = ("Nuovo", "New");
const MIGLIORATO: Testo = ("Migliorato", "Improved");
const RISOLTO: Testo = ("Risolto", "Fixed");
const MESI: [Testo; 12] = [("gennaio", "January"), ("febbraio", "February"), ("marzo", "March"), ("aprile", "April"), ("maggio", "May"), ("giugno", "June"), ("luglio", "July"), ("agosto", "August"), ("settembre", "September"), ("ottobre", "October"), ("novembre", "November"), ("dicembre", "December")];

pub fn in_lingua(t: Testo, inglese: bool) -> &'static str { if inglese { t.1 } else { t.0 } }
impl Versione {
    pub fn data(&self, inglese: bool) -> String {
        let (g, m, a) = (self.giorno, in_lingua(MESI[self.mese as usize - 1], inglese), self.anno);
        if inglese { format!("{m} {g}, {a}") } else { format!("{g} {m} {a}") }
    }
}

pub const VERSIONI: &[Versione] = &[
    Versione { numero: "0.7.0", giorno: 1, mese: 1, anno: 2027, gruppi: &[
        (NUOVO, &[
            ("Cerca nel PC: trova le app in Rust che hai già, anche portatili, e le porta in RustyHub senza riscaricarle.", "Search this PC: finds the Rust apps you already have, portable ones too, and brings them into RustyHub with no new download."),
            ("Crea una mod: scegli nome e icona, e RustyHub prepara la cartella. Scrivi il codice, poi Prova in RustyHub la compila e la accende. Se non ti serve più, la sposti nel Cestino.", "Create a mod: choose its name and icon, and RustyHub prepares the folder. Write the code, then Try in RustyHub builds it and turns it on. When you no longer need it, move it to the Recycle Bin."),
            ("Trascina una mod o un’app sulla finestra: RustyHub la riconosce e ti chiede conferma.", "Drag a mod or an app onto the window: RustyHub recognises it and asks you to confirm."),
            ("Al primo avvio scegli il tema: Pixelated o Glossy.", "Pick a theme at the first start: Pixelated or Glossy."),
            ("Mostra nelle icone nascoste: nella pagina di un’app, se ti serve ancora la sua icona.", "Show in hidden tray: in an app’s page, if you still need its icon there."),
            ("Mostra in Start: le app che aggiungi lasciano il menu Start. Puoi tenerle con un interruttore, per tutte o una alla volta.", "Show in Start: the apps you add leave the Start menu. Keep them there with a switch, for all of them or one at a time."),
            ("Impostazioni più ordinate: le sezioni stanno in una barra laterale, che si apre passandoci sopra.", "Tidier Settings: the sections are in a sidebar that opens when you point at it."),
            ("Palette personalizzata: ha il suo riquadro, e resta lì anche se ne provi altre.", "Custom palette: it has its own box, and stays there while you try the others."),
            ("Patch Notes: le novità dopo ogni aggiornamento. Le ritrovi nella campanella e nelle impostazioni.", "Patch Notes: what’s new after every update. Find them again in the bell and in Settings."),
        ]),
        (RISOLTO, &[
            ("Se un’app si è già aggiornata da sola, RustyHub se ne accorge e toglie l’avviso.", "If an app has already updated itself, RustyHub notices and removes the notice."),
            ("Aggiornare un’app portatile apre la sua pagina, invece di installarne una seconda copia.", "Updating a portable app opens its page, instead of installing a second copy."),
        ]),
    ] },
    Versione { numero: "0.6.0", giorno: 31, mese: 12, anno: 2026, gruppi: &[
        (NUOVO, &[
            ("Quando importi, scegli tu quali mod e app prendere. Quello che hai già resta.", "When you import, you choose which mods and apps to take. What you already have stays."),
            ("Puoi esportare anche le impostazioni delle app e i loro programmi.", "You can export your apps’ settings and their programs too."),
            ("Fresh Start: ricominci da zero, con un backup prima.", "Fresh Start: start over, with a backup first."),
            ("Due pulsanti in basso a destra: chiudi tutte le app, spegni tutte le mod.", "Two buttons at the bottom right: close all the apps, turn off all the mods."),
        ]),
        (RISOLTO, &[
            ("Il file esportato contiene tutte le tue mod.", "The exported file includes all your mods."),
            ("Su un PC nuovo, le app con un installatore mostrano Installa.", "On a new PC, apps with their own installer show Install."),
        ]),
    ] },
    Versione { numero: "0.5.3", giorno: 31, mese: 12, anno: 2026, gruppi: &[
        (NUOVO, &[
            ("Un vero installatore per RustyHub.", "A real installer for RustyHub."),
            ("Chiedi al tuo agente: un file pronto per far creare una mod a un agente AI.", "Ask your agent: one file ready for an AI agent to make a mod."),
        ]),
        (MIGLIORATO, &[("Lo store si apre più in fretta.", "The store opens faster.")]),
        (RISOLTO, &[
            ("Importando le impostazioni, le mod restano spente finché non le accendi tu.", "Importing settings leaves mods turned off until you turn them on."),
            ("Un file senza impronta pubblicata non viene installato.", "A download without a published checksum is refused."),
        ]),
    ] },
    Versione { numero: "0.5.2", giorno: 30, mese: 12, anno: 2026, gruppi: &[
        (NUOVO, &[
            ("RustyHub in un solo file .exe.", "RustyHub in a single .exe file."),
            ("Le mod possono avere i testi in più lingue.", "Mods can have their texts in more than one language."),
        ]),
    ] },
];

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn note_della_versione() {
        assert_eq!(VERSIONI[0].numero, env!("CARGO_PKG_VERSION"), "write what's new in this version");
        assert!(VERSIONI.windows(2).all(|v| crate::app::piu_nuova(v[0].numero, v[1].numero)));
        assert!(VERSIONI.iter().all(|v| (1..=12).contains(&v.mese) && (1..=31).contains(&v.giorno)));
        assert_eq!((VERSIONI[1].data(false), VERSIONI[1].data(true)), ("31 dicembre 2026".into(), "December 31, 2026".into()));
    }
}
