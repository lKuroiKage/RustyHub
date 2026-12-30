# RustyHub

[English](README.md)

Un'icona sola, vicino all'orologio, per accendere, configurare e sorvegliare le mod di Windows 11 e aprire le app scritte in Rust.

- **Store:** il catalogo di [Rustyard](https://rustyard.store) dentro l'app. Install scarica il programma dal suo autore, ne controlla l'impronta e lo installa. **Gli installatori partono in silenzio dopo un solo clic**, quando lo permettono; per i progetti nuovi o con vulnerabilità note c'è una conferma in più. L'impronta dice che il file è quello pubblicato, non che è sicuro.
- **Mod:** programmi che cambiano Windows, ognuno in un processo a parte: se si blocca, RustyHub lo riavvia. Non ce ne sono di incluse: si aggiungono o si creano.
- **App:** si aggiungono da un link GitHub o da un file. RustyHub controlla l'impronta del file scaricato, mostra i consumi e le aggiorna solo se lo chiedi. RustyHub può anche aggiornare sé stesso: è spento finché non lo attivi.
- **Esporta e importa:** impostazioni, mod e immagini in un file solo.
- Italiano e inglese.

Provato solo su Windows 11 a 64 bit. Non affiliato alla Rust Foundation.

![Lo Store di RustyHub](immagini/store.png)

## Installare

Scarica lo zip da [Releases](../../releases/latest), estrailo dove vuoi tenerlo e apri `rustyhub.exe`. Non serve altro. Il programma non è firmato, quindi SmartScreen di Windows può avvisarti. Le impostazioni stanno in `%APPDATA%\RustyHub`.

## Creare una mod

Un programma, un'icona e un file `mod.toml`: RustyHub disegna da solo la pagina delle impostazioni. Istruzioni in [CREARE-UNA-MOD.md](CREARE-UNA-MOD.md), punto di partenza in [`modello`](modello).

## Compilare

Serve [Rust](https://rustup.rs) con gli strumenti di Visual Studio per C++.

```powershell
cargo build --release
powershell -ExecutionPolicy Bypass -File .\assembla.ps1
```

`assembla.ps1` prepara la cartella `RustyHub` accanto al progetto. `pacchetto.ps1` crea invece lo zip da pubblicare.

Per le prove: `cargo test --workspace`; `cargo build --profile prova` è più veloce; `RUSTYHUB_DATI` sposta le impostazioni (di solito in `%APPDATA%\RustyHub`) in un'altra cartella; `RUSTYHUB_PROVA=1` serve alle prove automatiche.

| Cartella | Contenuto |
|---|---|
| `rustyhub` | Il nucleo (icona, sorveglianza) e la finestra, che è lo stesso exe con `--finestra`. `app.rs` cerca, scarica e apre le app; `valigia.rs` esporta e importa |
| `rustyhub-mod` | Collegamento tra RustyHub e una mod: righe JSON su input e output |
| `modello` | Mod di esempio da copiare |

## Licenze

Il codice è [MIT](LICENSE). Contiene i font Doto ([OFL](rustyhub/risorse/Doto-OFL.txt)) e Cascadia Mono ([OFL](rustyhub/risorse/CascadiaMono-OFL.txt)). Le licenze delle librerie sono nel file `LICENZE-COMPONENTI.txt` del pacchetto. Le app consigliate non sono incluse: ognuna si scarica dal suo autore, con la sua licenza.
