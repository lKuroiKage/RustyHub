//! The shortcut that opens RustyHub from any program, written like "Ctrl+Alt+R".
use windows::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};

/// None if it can't be used. It takes two of Ctrl, Alt and Shift, or every program would lose Ctrl+S and the like;
/// with F1-F12 one is enough.
pub fn leggi(s: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut p: Vec<&str> = s.split('+').collect();
    let t = p.pop()?;
    let mut m = HOT_KEY_MODIFIERS(0);
    for x in &p { m |= match *x { "Ctrl" => MOD_CONTROL, "Alt" => MOD_ALT, "Shift" => MOD_SHIFT, _ => return None } }
    let f = t.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=12).contains(n));
    let vk = match (f, t.as_bytes()) {
        (Some(n), _) => VK_F1.0 as u32 + n - 1,
        (_, [c]) if c.is_ascii_uppercase() || c.is_ascii_digit() => *c as u32,
        _ if t == "Space" => VK_SPACE.0 as u32,
        _ => return None,
    };
    let bastano = m.0.count_ones() >= if f.is_some() { 1 } else { 2 };
    (bastano && s != "Alt+F4").then_some((m, vk))
}
/// Replaces the previous one. False if another program already uses it.
pub fn registra(h: Option<HWND>, s: &str) -> bool { unsafe {
    let _ = UnregisterHotKey(h, 1);
    leggi(s).is_some_and(|(m, vk)| RegisterHotKey(h, 1, m | MOD_NOREPEAT, vk).is_ok())
} }
/// Tries to take it and lets it go right away.
pub fn libera(s: &str) -> bool { let si = registra(None, s); unsafe { let _ = UnregisterHotKey(None, 1); } si }

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn solo_combinazioni_sicure() {
        assert_eq!(leggi("Ctrl+Alt+R"), Some((MOD_CONTROL | MOD_ALT, 'R' as u32)));
        assert_eq!(leggi("Alt+F12"), Some((MOD_ALT, VK_F12.0 as u32)));
        assert!(leggi("Ctrl+Shift+Space").is_some() && leggi("Ctrl+Alt+Shift+1").is_some());
        for s in ["", "R", "Ctrl+S", "Shift+A", "F5", "Alt+F4", "Ctrl+Alt+", "Ctrl+Alt+Up", "Ctrl+Alt+F13", "Ctrl+Ctrl+S", "Win+Alt+R", "ctrl+alt+r"] { assert_eq!(leggi(s), None, "{s}") }
    }
}
