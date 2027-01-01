//! The guide to give to a coding agent: instructions, reference and the whole template in a single file.
use crate::{app::{Esito, disco}, downloads, self_update::PROGETTO};
use std::path::PathBuf;

pub const NOME: &str = "RustyHub-mod-guide.md";
const COLLEGAMENTO: &str = r#"rustyhub-mod = { path = "../rustyhub-mod" }"#;
const FILE: [(&str, &str, &str); 5] = [
    ("Cargo.toml", "toml", include_str!("../../template/Cargo.toml")),
    ("mod.toml", "toml", include_str!("../../template/mod.toml")),
    ("src/main.rs", "rust", include_str!("../../template/src/main.rs")),
    ("icon.svg", "svg", include_str!("../../template/icon.svg")),
    ("try.ps1", "powershell", include_str!("../../template/try.ps1")),
];

fn guida() -> String {
    let versione = env!("CARGO_PKG_VERSION");
    let mut t = format!("# Build a RustyHub mod

You are a coding agent. The person who gave you this file wants a mod for RustyHub {versione} on Windows. If they haven't described it yet, ask what it should do. Talk to them in their own language.

This file has everything you need: the rules, the files to start from and the full reference. Where the later parts mention \"this folder\", the template or a copy of it, they mean the folder you create here:

1. Create a new folder named after the mod, in the place the person prefers, and write the files of \"The template\" below into it.
2. Leave the `rustyhub-mod` line of `Cargo.toml` as it is: Cargo downloads it from GitHub, so you don't need the RustyHub source.
3. Turn the clock into the mod, following the rules, and check it the way they explain.

It needs Rust with Microsoft's C++ build tools. If they're missing, ask the person to open **+** in RustyHub and install them under **Create a mod**.

---

{}
---

# The template
", include_str!("../../template/AGENTS.md"));
    for (nome, tipo, testo) in FILE {
        let testo = testo.replace("\r\n", "\n").replace(COLLEGAMENTO, &format!(r#"rustyhub-mod = {{ git = "https://github.com/{PROGETTO}", tag = "v{versione}" }}"#)).replace("# The link to RustyHub: this says where the rustyhub-mod folder is.", "# The link to RustyHub.");
        t += &format!("\n## `{nome}`\n\n```{tipo}\n{}\n```\n", testo.trim_end());
    }
    t + "\n---\n\n" + include_str!("../../CREATE-A-MOD.md")
}
/// In bytes, to say it before downloading.
pub fn peso() -> usize { guida().len() }
/// Saves it in the Downloads folder.
pub fn salva() -> Esito<PathBuf> {
    let f = downloads::libero(NOME).ok_or("Non riesco a scrivere sul disco.")?;
    std::fs::write(&f, guida().replace("\r\n", "\n")).map_err(disco)?;
    Ok(f)
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn guida_completa() {
        let g = guida();
        for (nome, _, _) in FILE { assert!(g.contains(&format!("## `{nome}`")), "{nome}") }
        assert!(g.contains("tag = \"v") && !g.contains("path = \"../rustyhub-mod\""));
        assert!(g.contains("# Instructions for coding agents") && g.contains("## Talking to RustyHub"));
        assert_eq!(g.matches("\n```").count() % 2, 0);
    }
}
