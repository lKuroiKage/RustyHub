<h1><img src="images/icon.png" width="44" align="top" alt=""> RustyHub</h1>

**A dashboard for your Rust apps and mods.** Less clutter on your desktop, everything under control from one place.

[![Listed on Rustyard](https://rustyard.store/badge.svg)](https://rustyard.store/apps/rustyhub/) <a href="https://ko-fi.com/E0L22DLOD4"><img src="https://ko-fi.com/img/githubbutton_sm.svg" height="20" alt="Support me on Ko-fi"></a>

### [⬇ Download the installer](https://github.com/lKuroiKage/RustyHub/releases/latest/download/RustyHub-Setup.exe)

For 64-bit Windows 11. It installs just for you, without administrator rights, and you can remove it from the Windows settings like any other app.

Rather not install it? [This single .exe](https://github.com/lKuroiKage/RustyHub/releases/latest/download/RustyHub-x86-64.exe) runs from any folder.

Prefer the terminal? Paste this into PowerShell:

```powershell
$f = "$env:TEMP\RustyHub-Setup.exe"; curl.exe -fL -o $f https://github.com/lKuroiKage/RustyHub/releases/latest/download/RustyHub-Setup.exe; if ($?) { & $f }
```

RustyHub isn't signed, so Windows may show a SmartScreen warning the first time. Checksums and a zip with everything are on the [releases page](https://github.com/lKuroiKage/RustyHub/releases/latest).

## One icon for all your Rust apps

![The icons of the Rust apps fly from the hidden tray into RustyHub, while the other icons stay](images/tray.gif)

Tired of a tray full of icons? Add your Rust apps to RustyHub and their icons leave the hidden tray. RustyHub takes their place.

Every other icon stays where it is, and closing RustyHub brings the hidden ones back. The flying icons are just for this GIF: in the app they simply disappear.

## Turn your mods on and off

![Turning a wallpaper mod and a top bar mod on and off from RustyHub](images/mods.gif)

Each mod runs in its own process, and you can see how much memory, CPU and GPU it uses. If one freezes, RustyHub restarts it. Close RustyHub and your desktop goes back to how it was.

The wallpaper and the bar in this GIF are personal mods and don't come with RustyHub. They're here to show what a mod can do: the next one can be yours.

## Make your own mods

![Writing a mod.toml file and turning on the new mod](images/create.gif)

Never made a mod? RustyHub installs the tools for you: Rust, and Microsoft's build tools if they're missing. In Settings, **Mods and apps**, press **Create**: RustyHub prepares a folder with a small working clock, the [template](template), to change into your mod. **Try in RustyHub** builds it and turns it on.

Prefer to describe it in words? Press **+**, then **Ask your agent** next to **Create a mod**: RustyHub saves one file to give to Claude Code, Codex, Gemini CLI, Cursor or another coding agent. It holds the template and the [instructions](template/AGENTS.md): what to change, what to leave alone and how to test the mod.

A mod is a program, an icon and a `mod.toml` file. RustyHub turns that file into a tile and a settings page, so you never have to draw a window. The full guide is in [CREATE-A-MOD.md](CREATE-A-MOD.md).

## Open the apps you already have

![Arke opens on the desktop with one click in RustyHub, and one click closes all its windows](images/apps.gif)

Already use Rust apps such as Arke or Argus? Press **+** and drag the `.exe` onto the page. You can open them, close all their windows with one click, see what they use and update them from the same window.

## Find new ones

![The Rustyard catalogue inside RustyHub](images/store.png)

The [Rustyard](https://rustyard.store) catalogue is built in: hundreds of apps written in Rust, installed with one click. You can also paste any GitHub link.

RustyHub downloads each app from its author and compares its checksum with the published one. That shows the file is the original, not that it's safe: install only what you trust. When an installer supports it, it runs silently after your click.

## Themes

![The same window in the pixel theme and in the glossy theme](images/themes.gif)

- **Pixel:** icons and background made of little squares.
- **Glossy:** smooth icons with a 3D finish and a sharp background.

Switch between them at any time, mix the two, pick another palette or use your own picture. A theme can be shared as a single image: drag it onto RustyHub to use it.

## Good to know

- **Moving to another PC:** settings, mods, images and your apps' own settings go into a single file. When you import it, you choose what to keep, and missing apps are installed for you.
- **Updates:** apps update only when you ask. RustyHub can update itself, but that's off until you turn it on.
- **Languages:** English and Italian.
- **Your data:** settings stay in `%APPDATA%\RustyHub`. No account, no telemetry: RustyHub only goes online for Rustyard, GitHub and the icons of your apps' websites.
- Mods and apps are real programs and can do anything you can do. Only add the ones you trust.

## Build it yourself

You need [Rust](https://rustup.rs) with the Visual Studio C++ build tools.

```powershell
cargo build --release
powershell -ExecutionPolicy Bypass -File .\build.ps1
```

`build.ps1` prepares a `RustyHub` folder next to the project. `package.ps1` creates the files for a release.

To run the tests: `cargo test --workspace`. `RUSTYHUB_DATA` moves the settings to another folder, and `RUSTYHUB_TEST=1` is for automated tests.

## Licence

[MIT](LICENSE). RustyHub includes the fonts Doto ([OFL](rustyhub/resources/Doto-OFL.txt)) and Cascadia Mono ([OFL](rustyhub/resources/CascadiaMono-OFL.txt)). The licences of all libraries are in `THIRD-PARTY-LICENSES.txt`, in every release. Apps in the catalogue belong to their authors and have their own licences.

Not affiliated with the Rust Foundation.
