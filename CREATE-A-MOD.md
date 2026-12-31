# Make a mod

A mod is a folder with a program, an icon and `mod.toml`. RustyHub builds its tile and settings page from that file, so you don't have to draw any window.

A mod is a real program with your own permissions. RustyHub can't restrict it.

## Start from the template

You need [Rust](https://rustup.rs) (RustyHub can install it for you: **+**, **Create a mod**) and the RustyHub source. The template is a clock in a corner of the screen.

1. Copy the `template` folder next to the original and name it after your mod, for example `weather`. If you put it elsewhere, fix the path of `rustyhub-mod` in `Cargo.toml`.
2. In `Cargo.toml` change `name`. In `mod.toml` change `id`, `name` and `program`, which is the `name` from `Cargo.toml` plus `.exe`.
3. From the mod's folder:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\try.ps1
   ```

4. In RustyHub open **+**, press **Refresh**, tick the mod and press **Apply**: it turns on right away. Errors in `mod.toml` show up there.

After each code change: turn the mod off, run `try.ps1` again, turn it back on. If you change `mod.toml`, close and reopen RustyHub.

### With a coding agent

The quickest way: in RustyHub open **+** and press **Ask your agent** next to **Create a mod**. It saves a single file with the instructions, this guide and the template. Give it to your agent and describe the mod.

If you have the RustyHub source, open your copy of the template in Claude Code, Gemini CLI, Codex, Cursor or a similar agent and describe the mod, for example "show today's weather in a corner". The instructions are in `AGENTS.md`; `CLAUDE.md` and `GEMINI.md` only point to it, so change that one. Read the code before you turn the mod on: it runs with your permissions.

## `mod.toml`

| Key | Meaning |
|---|---|
| `id` | Lowercase letters, digits and hyphens. Unique among mods |
| `name`, `description` | Shown on the tile and page |
| `role` | Optional. What it is for or what it replaces, in a few words: shown under the name |
| `version` | Used by `try.ps1 -Zip` for the file name |
| `program` | The `.exe`, in the same folder |
| `icon` | svg, png, jpg, webp or bmp. RustyHub adds the 3D or pixel look |

Each `[[settings]]` block is a row on the settings page, with `key`, `name`, `type`, `default` and an optional `description`:

| `type` | Shows | Value |
|---|---|---|
| `switch` | On/off switch | `true` / `false` |
| `text` | Text field | text |
| `choice` | Menu listing `options` | one of the options |
| `number` | Slider with `min`, `max`, `step` (1 if missing) and `unit` | number |
| `file` | File picker, `filters` = extensions | path, empty if none |
| `folder` | Folder picker | path, empty for automatic |
| `action` | A button labelled `button` | none: the mod gets an `action` message |
| `list` | A panel of items to switch on, reorder, add and remove | list of objects |

For `list`, all optional:

- `items`: the fixed items, `{ id = "…", name = "…", on = true }`. They are saved as `{"id":"…","on":true}`
- `add`: `"file"` or `"folder"`, with `button` as the button label. It also needs `path`, the key that stores the chosen path
- `new`: the rest of an added item. With `on = true` it gets a switch too

See [template/mod.toml](template/mod.toml) for a full example.

The key `restart` is special: when `false`, RustyHub doesn't restart the mod if it freezes.

RustyHub is also available in Italian. To translate your mod, add an `[it]` section with the Italian version of each text, errors included: `"Big clock" = "Orologio grande"`.

## Talking to RustyHub

RustyHub starts the program and writes one JSON message per line to its standard input; the mod answers on standard output. In Rust, `rustyhub-mod` does this; in other languages these lines are all you need.

| From RustyHub | When |
|---|---|
| `{"type":"settings","language":"en","values":{…}}` | At start and on every change, always all settings. Plus `_app`: the paths of the apps added to RustyHub |
| `{"type":"action","name":"colour"}` | A button was pressed |
| `{"type":"ping"}` | Every second |
| `{"type":"quit"}`, or input closed | The mod must quit within 2 seconds |

| From the mod | In Rust | Meaning |
|---|---|---|
| `{"type":"ready"}` | `ready()` | Working. Send it again once an error is solved |
| `{"type":"alive"}` | `alive()` | Reply to ping |
| `{"type":"error","text":"…"}` | `error("…")` | On, but can't work: the text shows on its page |
| `{"type":"save","key":"…","value":…}` | `save("…", …)` | Remember something decided inside the mod |

- **Answer pings from the main thread**, the window's one, so RustyHub notices a freeze. After 5 seconds of silence it restarts the mod; the third time in a row it leaves it off.
- **Write nothing else to standard output.** Use `eprintln!` for debug messages.

## Publish it

1. `powershell -ExecutionPolicy Bypass -File .\try.ps1 -Zip` prepares `id-version.zip`.
2. Create a release in your GitHub project and attach **only that file**: if there is also a loose `.exe`, RustyHub picks that one and treats it as an app.
3. Keep `setup`, `install`, `debug`, `source`, `arm`, `linux` and `mac` out of the zip name: RustyHub skips those files.

To get it, people paste the project link into **+**. To update it they do the same again, with the mod turned off.
