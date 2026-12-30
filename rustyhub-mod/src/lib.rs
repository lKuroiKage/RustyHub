//! The link between a mod and RustyHub.
//!
//! RustyHub starts the mod's program and talks to it in lines of JSON: it writes to the mod's standard input and
//! reads its standard output. When the input closes, the mod must quit.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::io::{BufRead, Write};

pub use serde_json;
pub type Values = Map<String, Value>;

/// From RustyHub to the mod.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum HubMessage {
    /// All settings. Sent at start and on every change.
    Settings { language: String, values: Values },
    /// An "action" button was pressed.
    Action { name: String },
    /// Every second. Answer with [`alive`] from the main thread: if it gets stuck, RustyHub restarts the mod.
    Ping,
    /// RustyHub is closing or the mod was turned off.
    Quit,
}

/// From the mod to RustyHub.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ModMessage {
    Ready,
    /// The mod is on but can't work: the text shows on its page.
    Error { text: String },
    Alive,
    /// Remembers a setting decided inside the mod, such as a position.
    Save { key: String, value: Value },
}

fn write(m: &ModMessage) {
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "{}", serde_json::to_string(m).unwrap());
    let _ = o.flush();
}
pub fn ready() { write(&ModMessage::Ready) }
pub fn error(text: impl Into<String>) { write(&ModMessage::Error { text: text.into() }) }
pub fn alive() { write(&ModMessage::Alive) }
pub fn save(key: &str, value: impl Into<Value>) { write(&ModMessage::Save { key: key.into(), value: value.into() }) }

/// Reads messages on a separate thread and hands them to `receive`, which must pass them to the main thread.
/// After `Quit` the mod has 2 seconds to close by itself.
pub fn listen(receive: impl Fn(HubMessage) + Send + 'static) {
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            match serde_json::from_str(&line) {
                Ok(HubMessage::Quit) => break,
                Ok(m) => receive(m),
                Err(_) => {} // a message from a newer version: ignored
            }
        }
        receive(HubMessage::Quit);
        std::thread::sleep(std::time::Duration::from_secs(2));
        std::process::exit(0);
    });
}

/// Is this process part of the app? `app` is an entry of `_app`: a folder ending with `\`, or a program. All lowercase.
///
/// A program installed in its own folder brings along the others in that folder, and those starting with the same name
/// in the folders next to it: `Argus\argus.exe` works with `Argus Privileged\...\argus-admin.exe`.
pub fn belongs_to(app: &str, process: &str) -> bool {
    if app.ends_with('\\') { return process.starts_with(app) }
    if app == process { return true }
    let Some((folder, name)) = app.rsplit_once('\\') else { return false };
    let own = folder.rsplit_once('\\').is_some_and(|(above, _)| ["program files", "program files (x86)", "programs", "local"].contains(&above.rsplit('\\').next().unwrap_or("")));
    let Some(rest) = process.strip_prefix(folder).filter(|_| own) else { return false };
    let base = name.trim_end_matches(".exe");
    rest.starts_with('\\') || rest.starts_with(' ') && process.rsplit('\\').next().and_then(|n| n.strip_prefix(base)).is_some_and(|n| n.starts_with(['-', '_', '.']))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn processes_of_the_same_app() {
        let a = r"c:\program files\argus\argus.exe";
        for p in [a, r"c:\program files\argus\helper.exe", r"c:\program files\argus privileged\runtime\x\argus-admin.exe"] { assert!(belongs_to(a, p), "{p}") }
        for p in [r"c:\program files\argus privileged\other.exe", r"c:\program files\argus privileged\argusto.exe", r"c:\program files\argusmonitor\argus-x.exe", ""] { assert!(!belongs_to(a, p), "{p}") }
        // a folder full of unrelated things doesn't belong to the app
        assert!(!belongs_to(r"c:\users\me\downloads\thing.exe", r"c:\users\me\downloads\other.exe") && !belongs_to(r"c:\windows\system32\charmap.exe", r"c:\windows\system32\cmd.exe"));
        assert!(belongs_to(r"d:\app\arke\", r"d:\app\arke\bin\x.exe") && !belongs_to(r"d:\app\arke\", r"d:\app\arke2\x.exe"));
    }
    #[test]
    fn line_format() {
        assert_eq!(serde_json::to_string(&ModMessage::Error { text: "x".into() }).unwrap(), r#"{"type":"error","text":"x"}"#);
        assert_eq!(serde_json::from_str::<HubMessage>(r#"{"type":"ping"}"#).unwrap(), HubMessage::Ping);
    }
}
