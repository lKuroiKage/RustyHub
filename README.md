# RustyHub

[Italiano](README.it.md)

One icon next to the clock to turn on, configure and watch over Windows 11 mods, and to open apps written in Rust.

- **Store:** the [Rustyard](https://rustyard.store) catalogue inside the app. Install downloads a program from its author, checks its checksum and installs it. **Installers run silently after a single click**, when they support it; new projects and those with known vulnerabilities ask for one more confirmation. The checksum shows the file is the published one, not that it is safe.
- **Mods:** programs that change Windows, each in its own process: if one freezes, RustyHub restarts it. None are included: add them or make your own.
- **Apps:** add them from a GitHub link or a file. RustyHub checks the downloaded file's checksum, shows resource use and updates them only when you ask. RustyHub can also update itself: it’s off until you turn it on.
- **Export and import:** settings, mods and images in a single file.
- Italian and English.

Only tested on 64-bit Windows 11. Not affiliated with the Rust Foundation.

![The RustyHub store](immagini/store.png)

## Install

Download the zip from [Releases](../../releases/latest), extract it where you want to keep it and open `rustyhub.exe`. Nothing else to install. The program is not signed, so Windows SmartScreen may warn you. Settings are kept in `%APPDATA%\RustyHub`.

## Make a mod

A program, an icon and a `mod.toml` file: RustyHub draws the settings page for you. See [CREATE-A-MOD.md](CREATE-A-MOD.md) and start from [`modello`](modello), the template.

## Build

You need [Rust](https://rustup.rs) with the Visual Studio C++ build tools.

```powershell
cargo build --release
powershell -ExecutionPolicy Bypass -File .\assembla.ps1
```

`assembla.ps1` prepares a `RustyHub` folder next to the project. `pacchetto.ps1` creates the zip for a release instead.

For testing: `cargo test --workspace`; `RUSTYHUB_DATI` moves the settings (normally in `%APPDATA%\RustyHub`) to another folder; `RUSTYHUB_PROVA=1` is for automated tests. Code and comments are in Italian.

## Licences

The code is [MIT](LICENSE). It includes the fonts Doto ([OFL](rustyhub/risorse/Doto-OFL.txt)) and Cascadia Mono ([OFL](rustyhub/risorse/CascadiaMono-OFL.txt)). Library licences are in `LICENZE-COMPONENTI.txt` inside the release. Suggested apps are not included: each is downloaded from its author, under its own licence.
