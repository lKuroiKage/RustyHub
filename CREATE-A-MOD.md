# Make a mod

[Italiano](CREARE-UNA-MOD.md)

A mod is a folder with a program, an icon and `mod.toml`. From that file RustyHub builds its tile and settings page: you don't draw any window.

A mod is a real program with your own permissions. RustyHub can't restrict it.

## Start from the template

You need [Rust](https://rustup.rs) and the RustyHub source. The template is a clock in a corner of the screen.

1. Copy the `modello` folder next to the original and name it after your mod, for example `weather`. If you put it elsewhere, fix the path of `rustyhub-mod` in `Cargo.toml`.
2. In `Cargo.toml` change `name`. In `mod.toml` change `id`, `nome` (name) and `programma` (program), which is that same `name` plus `.exe`.
3. From the mod's folder:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\prova.ps1
   ```

4. In RustyHub open **+**, press **Reload**, tick the mod and press **Apply**: it turns on right away. Errors in `mod.toml` show up there.

After each code change: turn the mod off, run `prova.ps1` again, turn it back on. If you change `mod.toml`, close and reopen RustyHub.

## `mod.toml`

Key names are in Italian.

| Key | Meaning |
|---|---|
| `id` | Lowercase letters, digits and hyphens. Unique among mods |
| `nome`, `descrizione` | Name and description shown on the tile and page |
| `ruolo` | Optional. What it is for or what it replaces, in a few words: shown under the name |
| `versione` | Version, used by `prova.ps1 -Zip` for the file name |
| `programma` | The `.exe`, in the same folder |
| `icona` | Icon: svg, png, jpg, webp or bmp. RustyHub adds the 3D look |

Each `[[impostazioni]]` block is a settings row, with `chiave` (key), `nome`, optional `descrizione`, `tipo` (type) and `predefinito` (default):

| `tipo` | Shows | Value |
|---|---|---|
| `interruttore` | On/off switch | `true` / `false` |
| `testo` | Text field | text |
| `scelta` | Menu listing `opzioni` | one of the options |
| `numero` | Slider with `min`, `max`, `passo` (step, 1 if missing) and `unita` (unit) | number |
| `file` | File picker, `filtri` = extensions | path, empty if none |
| `cartella` | Folder picker | path, empty for automatic |
| `azione` | A button labelled `pulsante` | none: the mod gets an `azione` message |
| `elenco` | A panel of items to switch on, reorder, add and remove | list of objects |

For `elenco`, all optional:

- `voci`: the fixed items, `{ id = "…", nome = "…", acceso = true }`. They are saved as `{"id":"…","on":true}`
- `aggiungi`: `"file"` or `"cartella"` (folder), with `pulsante` as the button label. It also needs `percorso`, the key that stores the chosen path
- `nuovo`: the rest of an added item. With `on = true` it gets a switch too

See [modello/mod.toml](modello/mod.toml) for a full example.

The key `riavvia` is special: when `false`, RustyHub doesn't restart the mod if it freezes.

Text is written in Italian, with the English version of each string, errors included, under `[en]`. If you only write English, skip `[en]`.

## Talking to RustyHub

RustyHub starts the program and writes one JSON message per line to its standard input; the mod answers on standard output. In Rust, `rustyhub-mod` does this; in other languages these lines are all you need.

| From RustyHub | When |
|---|---|
| `{"tipo":"impostazioni","lingua":"it","valori":{…}}` | At start and on every change, always all settings. Plus `_app`: the paths of the apps added to RustyHub |
| `{"tipo":"azione","nome":"colore"}` | A button was pressed |
| `{"tipo":"ping"}` | Every second |
| `{"tipo":"esci"}`, or input closed | The mod must quit within 2 seconds |

| From the mod | In Rust | Meaning |
|---|---|---|
| `{"tipo":"pronta"}` | `pronta()` | Working. Send it again once an error is solved |
| `{"tipo":"vivo"}` | `vivo()` | Reply to ping |
| `{"tipo":"errore","testo":"…"}` | `errore("…")` | On, but can't work: the text shows on its page |
| `{"tipo":"salva","chiave":"…","valore":…}` | `salva("…", …)` | Remember something decided inside the mod |

- **Answer pings from the main thread**, the window's one, so RustyHub notices a freeze. After 5 seconds of silence it restarts the mod; the third time in a row it leaves it off.
- **Write nothing else to standard output.** Use `eprintln!` for debug messages.

## Publish it

1. `powershell -ExecutionPolicy Bypass -File .\prova.ps1 -Zip` prepares `id-version.zip`.
2. Create a release in your GitHub project and attach **only that file**: if there is also a loose `.exe`, RustyHub picks that one and treats it as an app.
3. Keep `setup`, `install`, `debug`, `source`, `arm`, `linux` and `mac` out of the zip name: RustyHub skips those files.

To get it, people paste the project link into **+**. To update it they do the same again, with the mod turned off.
