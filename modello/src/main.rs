//! Una mod completa e piccola: l'ora in un angolo dello schermo.
//! Le parti che servono a ogni mod sono `ascolta` e `pronta` in `main`, e le quattro risposte in `messaggio`.
#![windows_subsystem = "windows"]
use rustyhub_mod::{VersoMod, ascolta, pronta, salva, vivo};
use std::cell::RefCell;
use windows::{Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime}, UI::{HiDpi::*, WindowsAndMessaging::*}}, core::w};

const DA_RUSTYHUB: u32 = WM_APP;
const COLORI: [u32; 4] = [0xffffff, 0x61b8fc, 0x8fe08a, 0xffc27a]; // blu, verde, rosso

#[derive(Default)]
struct Orologio { secondi: bool, angolo: String, colore: usize }
thread_local! { static IO: RefCell<Orologio> = RefCell::default(); }

/// Quello che dice RustyHub. Gira nel thread della finestra: se la mod si blocca smette di rispondere, e RustyHub la riavvia.
fn messaggio(h: HWND, m: VersoMod) {
    match m {
        // tutte le impostazioni, all'avvio e a ogni modifica
        VersoMod::Impostazioni { valori, .. } => IO.with_borrow_mut(|io| {
            io.secondi = valori.get("secondi").and_then(|v| v.as_bool()).unwrap_or(true);
            io.angolo = valori.get("angolo").and_then(|v| v.as_str()).unwrap_or_default().into();
            io.colore = valori.get("colore").and_then(|v| v.as_u64()).unwrap_or(0) as usize % COLORI.len();
        }),
        // premuto un pulsante di tipo "azione"
        VersoMod::Azione { nome } if nome == "colore" => IO.with_borrow_mut(|io| {
            io.colore = (io.colore + 1) % COLORI.len();
            salva("colore", io.colore); // torna tra le impostazioni al prossimo avvio
        }),
        VersoMod::Azione { .. } => {}
        VersoMod::Ping => return vivo(),
        VersoMod::Esci => return unsafe { let _ = DestroyWindow(h); },
    }
    posiziona(h);
}

fn posiziona(h: HWND) { unsafe {
    let s = GetDpiForWindow(h) as i32;
    let (l, a) = (300 * s / 96, 90 * s / 96);
    let mut z = RECT::default(); // schermo principale senza la barra di Windows
    let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut z as *mut _ as _), Default::default());
    let angolo = IO.with_borrow(|io| io.angolo.clone());
    let x = if angolo.contains("sinistra") { z.left } else { z.right - l };
    let y = if angolo.contains("alto") { z.top } else { z.bottom - a };
    let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, y, l, a, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    let _ = InvalidateRect(Some(h), None, true);
} }

fn disegna(h: HWND) { unsafe {
    let t = GetLocalTime();
    let (testo, colore) = IO.with_borrow(|io| (if io.secondi { format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond) } else { format!("{:02}:{:02}", t.wHour, t.wMinute) }, COLORI[io.colore]));
    let mut p = PAINTSTRUCT::default();
    let dc = BeginPaint(h, &mut p);
    let mut z = RECT::default();
    let _ = GetClientRect(h, &mut z);
    let font = CreateFontW(z.bottom * 2 / 3, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, NONANTIALIASED_QUALITY, 0, w!("Segoe UI"));
    let prima = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(colore));
    DrawTextW(dc, &mut testo.encode_utf16().collect::<Vec<_>>(), &mut z, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    SelectObject(dc, prima);
    let _ = DeleteObject(font.into());
    let _ = EndPaint(h, &p);
} }

extern "system" fn finestra(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    match m {
        DA_RUSTYHUB => messaggio(h, *Box::from_raw(l.0 as *mut VersoMod)),
        WM_TIMER => { let _ = InvalidateRect(Some(h), None, true); }
        WM_DISPLAYCHANGE => posiziona(h),
        WM_PAINT => disegna(h),
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
} }

fn main() -> windows::core::Result<()> { unsafe {
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let modulo = GetModuleHandleW(None)?.into();
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(finestra), hInstance: modulo, lpszClassName: w!("ModOrologio"), hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() });
    // sempre in primo piano, non prende i clic; il nero diventa trasparente
    let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("ModOrologio"), w!("Orologio"), WS_POPUP, 0, 0, 0, 0, None, None, Some(modulo), None)?;
    SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_COLORKEY)?;
    SetTimer(Some(h), 1, 250, None);

    let dove = h.0 as isize; // i messaggi arrivano in un altro thread e passano a quello della finestra
    ascolta(move |m| { let _ = PostMessageW(Some(HWND(dove as _)), DA_RUSTYHUB, WPARAM(0), LPARAM(Box::into_raw(Box::new(m)) as isize)); });
    pronta();

    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
    Ok(())
} }
