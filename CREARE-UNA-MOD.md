# Creare una mod

[English](CREATE-A-MOD.md)

Una mod è una cartella con un programma, un'icona e `mod.toml`. Da quel file RustyHub ricava blocchetto e pagina delle impostazioni: non devi disegnare nessuna finestra.

Una mod è un programma vero, con i tuoi stessi permessi. RustyHub non può limitarla.

## Partire dal modello

Servono [Rust](https://rustup.rs) e il codice di RustyHub. Il modello è un orologio in un angolo dello schermo.

1. Copia la cartella `modello` accanto all'originale e dalle il nome della tua mod, per esempio `meteo`. Se la metti altrove, in `Cargo.toml` correggi il percorso di `rustyhub-mod`.
2. In `Cargo.toml` cambia `name`. In `mod.toml` cambia `id`, `nome` e `programma`, che è il `name` di prima con `.exe`.
3. Dalla cartella della mod:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\prova.ps1
   ```

4. In RustyHub apri **+**, premi **Rileggi**, spunta la mod e premi **Applica**: si accende subito. Se `mod.toml` ha un errore, compare lì.

Dopo ogni modifica al codice: spegni la mod, rilancia `prova.ps1`, riaccendila. Se cambi `mod.toml`, chiudi e riapri RustyHub.

## `mod.toml`

| Voce | Significato |
|---|---|
| `id` | Minuscole, cifre e trattini. Diverso da ogni altra mod |
| `nome`, `descrizione` | Quello che si legge nel blocchetto e nella pagina |
| `ruolo` | Facoltativo. A cosa serve o cosa sostituisce, in due parole: si legge sotto il nome |
| `versione` | La usa `prova.ps1 -Zip` per il nome del file |
| `programma` | Il file `.exe`, nella stessa cartella |
| `icona` | svg, png, jpg, webp o bmp. RustyHub aggiunge il rilievo da solo |

Ogni blocco `[[impostazioni]]` è una riga della pagina, con `chiave`, `nome`, `descrizione` (facoltativa), `tipo` e `predefinito`:

| `tipo` | Cosa compare | Valore |
|---|---|---|
| `interruttore` | Acceso o spento | `true` / `false` |
| `testo` | Campo di testo | testo |
| `scelta` | Menu con le `opzioni` | una delle opzioni |
| `numero` | Cursore, con `min`, `max`, `passo` (1 se manca) e `unita` | numero |
| `file` | Scelta di un file, con `filtri` = estensioni | percorso, vuoto se manca |
| `cartella` | Scelta di una cartella | percorso, vuoto se automatica |
| `azione` | Un `pulsante` | nessuno: arriva il messaggio `azione` |
| `elenco` | Un riquadro di voci da accendere, ordinare, aggiungere e togliere | lista di oggetti |

Per `elenco`, tutti facoltativi:

- `voci`: quelle fisse, `{ id = "…", nome = "…", acceso = true }`. Si salvano come `{"id":"…","on":true}`
- `aggiungi`: `"file"` o `"cartella"`, con il testo del `pulsante`. Vuole anche `percorso`, la chiave in cui salvare il percorso scelto
- `nuovo`: il resto della voce aggiunta. Con `on = true` ha anche l'interruttore

Un esempio completo è [modello/mod.toml](modello/mod.toml).

La chiave `riavvia` è speciale: se è `false`, RustyHub non riaccende la mod quando si blocca.

Sotto `[en]` va la traduzione inglese di ogni testo, compresi gli errori.

## Parlare con RustyHub

RustyHub avvia il programma e gli scrive sullo standard input, una riga JSON per messaggio. La mod risponde sullo standard output. In Rust ci pensa `rustyhub-mod`; in un altro linguaggio bastano queste righe.

| Da RustyHub | Quando |
|---|---|
| `{"tipo":"impostazioni","lingua":"it","valori":{…}}` | All'avvio e a ogni modifica, sempre tutte. In più `_app`: i percorsi delle app aggiunte a RustyHub |
| `{"tipo":"azione","nome":"colore"}` | Premuto un pulsante |
| `{"tipo":"ping"}` | Ogni secondo |
| `{"tipo":"esci"}`, o input chiuso | La mod deve chiudersi entro 2 secondi |

| Dalla mod | In Rust | Significato |
|---|---|---|
| `{"tipo":"pronta"}` | `pronta()` | Funziona. Va mandato anche dopo un errore risolto |
| `{"tipo":"vivo"}` | `vivo()` | Risposta al ping |
| `{"tipo":"errore","testo":"…"}` | `errore("…")` | Accesa, ma non può lavorare: il testo compare nella pagina |
| `{"tipo":"salva","chiave":"…","valore":…}` | `salva("…", …)` | Ricorda qualcosa deciso dentro la mod |

- **Rispondi al ping dal thread principale**, quello della finestra: così, se si blocca, RustyHub se ne accorge. Dopo 5 secondi di silenzio la riavvia; alla terza volta di fila la lascia spenta.
- **Non scrivere altro sullo standard output.** Per i messaggi di prova usa `eprintln!`.

## Pubblicarla

1. `powershell -ExecutionPolicy Bypass -File .\prova.ps1 -Zip` prepara `id-versione.zip`.
2. Nel tuo progetto GitHub crea una release e allega **solo quel file**: se c'è anche un `.exe` sciolto, RustyHub sceglie quello e lo tratta come un'app.
3. Evita nel nome dello zip le parole `setup`, `install`, `debug`, `source`, `arm`, `linux`, `mac`: RustyHub scarta quei file.

Chi la vuole incolla il link del progetto in **+**. Per aggiornarla ripete lo stesso passaggio, con la mod spenta.
