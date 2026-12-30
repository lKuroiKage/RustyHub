# Instructions for coding agents

This folder is a RustyHub mod: a small Windows program in Rust that RustyHub turns on and off. As it comes, it's a working clock. Your job is to turn it into the mod the user asks for.

If the user hasn't said what the mod should do, ask before writing code.

## Files

| File | What it is |
|---|---|
| `mod.toml` | Name, icon and settings. RustyHub builds the tile and the settings page from it |
| `src/main.rs` | The program |
| `icon.svg` | The icon on the tile. RustyHub adds the 3D or pixel look |
| `Cargo.toml` | Dependencies. `rustyhub-mod` is the link to RustyHub |
| `try.ps1` | Builds the mod and copies it into RustyHub |

The full reference for `mod.toml` and the messages is `../CREATE-A-MOD.md`, also at https://github.com/lKuroiKage/RustyHub/blob/HEAD/CREATE-A-MOD.md. Read it before adding settings.

## Start a new mod

1. Work in a copy of this folder, placed next to it, unless the user already made one. If the copy goes somewhere else, fix the path of `rustyhub-mod` in `Cargo.toml`.
2. Change `name` in `Cargo.toml`.
3. In `mod.toml` change `id`, `name`, `description`, `role` and `program`. `program` is the `name` from `Cargo.toml` plus `.exe`.
4. In `src/main.rs` rename the window class `ClockMod`, then replace the clock with the new mod. Remove the settings and `windows` features you no longer use.
5. Draw a new `icon.svg` with a transparent background.

## Rules

- **Settings go in `mod.toml`.** Don't build a settings window. Every `key` in `mod.toml` is read in `src/main.rs`, and each has a default in both places.
- **Keep the link with RustyHub.** `main` calls `listen` and `ready`. `message` handles `Settings`, `Action`, `Ping` and `Quit`.
- **Answer `Ping` from the window's thread**, as the template does. After 5 seconds of silence RustyHub restarts the mod. Downloads, disk scans and other slow work go on another thread.
- **Quit within 2 seconds** of `Quit`, and first undo every change made to Windows: hidden windows, taskbar, wallpaper.
- **Standard output belongs to RustyHub.** Never use `println!`. For debug messages use `eprintln!`.
- **Problems the user can solve** go through `error("...")`, in plain words. Send `ready()` again once solved. Don't panic and don't open message boxes.
- **Stay light.** The mod is always on: no busy loops, redraw only when something changes, use the slowest timer that still looks right.
- **Don't edit `rustyhub-mod`** or other RustyHub files.
- **Ask the user first** before going online, starting with Windows, needing administrator rights, or touching files outside the mod's own data.

## Check your work

Build, then talk to the mod the way RustyHub does. In PowerShell, with your program's name and settings:

```powershell
cargo build --release
'{"type":"settings","language":"en","values":{"seconds":true}}', '{"type":"ping"}' | .\target\release\clock.exe | Out-Host
```

It must print `{"type":"ready"}` and `{"type":"alive"}`, then quit by itself. No other lines.

Then put it in RustyHub:

```powershell
powershell -ExecutionPolicy Bypass -File .\try.ps1
```

If it can't copy the files, the mod is on: ask the user to turn it off. The first time, tell the user to open **+** in RustyHub, press **Refresh**, tick the mod and press **Apply**. If `mod.toml` changed, RustyHub must be closed and reopened. Only the user can see the desktop, so ask how it looks.
