//! Memoria, CPU e GPU dei processi delle mod. Si leggono solo mentre la finestra è aperta.
use std::{collections::HashMap, sync::{Arc, Mutex}, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, System::{Performance::*, ProcessStatus::*, Threading::*}};
use windows_core::*;

#[derive(Clone, Copy, Default, Debug)]
pub struct Misura { pub mb: f32, pub cpu: f32, pub gpu: f32 }
/// Mod per pid, app per inizio del percorso: un'app può avere più processi. Le app chiuse hanno None; il bool dice se hanno finestre in vista.
#[derive(Default)]
pub struct Lista { pub pid: HashMap<u32, Option<Misura>>, pub app: HashMap<String, Option<(Vec<u32>, Misura, bool)>> }
pub type Misure = Arc<Mutex<Lista>>;

pub fn segui(misure: Misure, avvisa: impl Fn() + Send + 'static) {
    std::thread::spawn(move || unsafe {
        let nuclei = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
        let (mut q, mut c) = (PDH_HQUERY::default(), PDH_HCOUNTER::default());
        PdhOpenQueryW(None, 0, &mut q);
        PdhAddEnglishCounterW(q, w!(r"\GPU Engine(*)\Utilization Percentage"), 0, &mut c);
        let mut prima: HashMap<u32, (Instant, u64)> = HashMap::new();
        loop {
            let gpu = if PdhCollectQueryData(q) == 0 { gpu(c) } else { HashMap::new() };
            let (pid, app): (Vec<u32>, Vec<String>) = { let l = misure.lock().unwrap(); (l.pid.keys().copied().collect(), l.app.keys().cloned().collect()) };
            let mut leggi = |p: u32| processo(p).map(|(mb, tempo)| {
                    let ora = Instant::now();
                    let cpu = prima.insert(p, (ora, tempo)).map_or(0., |(t, x)| (tempo.saturating_sub(x)) as f32 / 1e7 / (ora - t).as_secs_f32().max(0.001) / nuclei * 100.);
                    Misura { mb, cpu, gpu: gpu.get(&p).copied().unwrap_or(0.) }
                });
            for p in pid { let m = leggi(p); if let Some(x) = misure.lock().unwrap().pid.get_mut(&p) { *x = m; } }
            let tutti = if app.is_empty() { vec![] } else { crate::app::processi() };
            for a in app {
                let suoi: Vec<u32> = tutti.iter().filter(|p| rustyhub_mod::fa_parte(&a, &p.1)).map(|p| p.0).collect();
                let m = suoi.iter().filter_map(|p| leggi(*p)).fold(Misura::default(), |t, m| Misura { mb: t.mb + m.mb, cpu: t.cpu + m.cpu, gpu: t.gpu + m.gpu });
                if let Some(x) = misure.lock().unwrap().app.get_mut(&a) { *x = (!suoi.is_empty()).then(|| { let v = crate::app::in_vista(&suoi); (suoi, m, v) }); }
            }
            avvisa();
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

/// Memoria privata in uso, come in Gestione attività, e tempo di CPU in decimi di microsecondo.
unsafe fn processo(pid: u32) -> Option<(f32, u64)> { unsafe {
    let h = Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
    let mut m = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
    GetProcessMemoryInfo(*h, &mut m as *mut _ as _, m.cb).ok()?;
    let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    GetProcessTimes(*h, &mut a, &mut b, &mut k, &mut u).ok()?;
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    Some((m.PrivateWorkingSetSize as f32 / 1048576., n(k) + n(u)))
} }

/// Per ogni processo la parte di scheda video più usata, come in Gestione attività.
unsafe fn gpu(c: PDH_HCOUNTER) -> HashMap<u32, f32> { unsafe {
    let (mut n, mut quanti) = (0, 0);
    PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut n, &mut quanti, None);
    let mut b = vec![0u64; n as usize / 8 + 1];
    let p = b.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
    if n == 0 || PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut n, &mut quanti, Some(p)) != 0 { return HashMap::new() }
    let mut o: HashMap<u32, f32> = HashMap::new();
    for x in std::slice::from_raw_parts(p, quanti as usize) {
        let nome = x.szName.to_string().unwrap_or_default();
        let Some(pid) = nome.strip_prefix("pid_").and_then(|s| s.split('_').next()?.parse().ok()) else { continue };
        let v = o.entry(pid).or_default();
        *v = v.max(x.FmtValue.Anonymous.doubleValue as f32);
    }
    o
} }

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn misura_se_stesso() { unsafe {
        let (mb, t) = processo(std::process::id()).unwrap();
        assert!(mb > 0.1 && mb < 2000., "{mb}");
        let a = Instant::now();
        while a.elapsed() < Duration::from_millis(100) {}
        assert!(processo(std::process::id()).unwrap().1 > t);
        assert!(processo(4_000_000_000).is_none());
    } }
}
