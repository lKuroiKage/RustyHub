//! La cartella Download, e da dove arriva un file scaricato.
use std::path::{Path, PathBuf};
use windows::Win32::{Foundation::HANDLE, System::Com::CoTaskMemFree, UI::Shell::{FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath}};

/// `RUSTYHUB_SCARICATI` serve alle prove.
pub fn cartella() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("RUSTYHUB_SCARICATI") { return Some(d.into()) }
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None::<HANDLE>).ok()?;
        let d = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        d.map(PathBuf::from)
    }
}
/// La pagina di partenza e l'indirizzo del file, senza la parte dopo il "?": può contenere chiavi personali.
pub fn indirizzi(f: &Path) -> [String; 2] { leggi_indirizzi(&std::fs::read_to_string(format!("{}:Zone.Identifier", f.display())).unwrap_or_default()) }
fn leggi_indirizzi(t: &str) -> [String; 2] {
    ["ReferrerUrl=", "HostUrl="].map(|k| t.lines().find_map(|r| r.trim().strip_prefix(k)).filter(|u| u.starts_with("https://")).map(|u| u.split(['?', '#']).next().unwrap().to_string()).unwrap_or_default())
}
#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn da_dove_arriva() {
        assert_eq!(leggi_indirizzi("ReferrerUrl=https://rustyard.store/apps/arke/\r\nHostUrl=https://x.y/z?sig=segreto"), ["https://rustyard.store/apps/arke/", "https://x.y/z"]);
        assert_eq!(leggi_indirizzi("ReferrerUrl=file:///c:/x"), ["", ""]);
    }
}
