//! The Downloads folder, and where a downloaded file comes from.
use std::path::{Path, PathBuf};
use windows::Win32::{Foundation::HANDLE, System::Com::CoTaskMemFree, UI::Shell::{FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath}};

/// `RUSTYHUB_DOWNLOADS` is for tests.
pub fn cartella() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("RUSTYHUB_DOWNLOADS") { return Some(d.into()) }
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None::<HANDLE>).ok()?;
        let d = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        d.map(PathBuf::from)
    }
}
/// Where to save a file with this name, without replacing one that is already there.
pub fn libero(nome: &str) -> Option<PathBuf> {
    let (d, n) = (cartella()?, Path::new(nome));
    let (base, est) = (n.file_stem()?.to_string_lossy(), n.extension().unwrap_or_default().to_string_lossy());
    std::iter::once(d.join(n)).chain((1..).map(|i| d.join(format!("{base} ({i}).{est}")))).find(|f| !f.exists())
}
/// The page it started from and the file's address, without the part after "?": it can hold personal keys.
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
