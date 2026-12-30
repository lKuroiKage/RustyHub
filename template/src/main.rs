//! A complete, small mod: the time in a corner of the screen.
//! Every mod needs `listen` and `ready` in `main`, and the four answers in `message`.
#![windows_subsystem = "windows"]
use rustyhub_mod::{HubMessage, alive, listen, ready, save};
use std::cell::RefCell;
use windows::{Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime}, UI::{HiDpi::*, WindowsAndMessaging::*}}, core::w};

const FROM_RUSTYHUB: u32 = WM_APP;
const COLOURS: [u32; 4] = [0xffffff, 0x61b8fc, 0x8fe08a, 0xffc27a]; // blue, green, red

#[derive(Default)]
struct Clock { seconds: bool, corner: String, colour: usize }
thread_local! { static CLOCK: RefCell<Clock> = RefCell::default(); }

/// What RustyHub says. It runs on the window's thread: if the mod freezes it stops answering, and RustyHub restarts it.
fn message(h: HWND, m: HubMessage) {
    match m {
        // all settings, at start and on every change
        HubMessage::Settings { values, .. } => CLOCK.with_borrow_mut(|c| {
            c.seconds = values.get("seconds").and_then(|v| v.as_bool()).unwrap_or(true);
            c.corner = values.get("corner").and_then(|v| v.as_str()).unwrap_or_default().into();
            c.colour = values.get("colour").and_then(|v| v.as_u64()).unwrap_or(0) as usize % COLOURS.len();
        }),
        // an "action" button was pressed
        HubMessage::Action { name } if name == "colour" => CLOCK.with_borrow_mut(|c| {
            c.colour = (c.colour + 1) % COLOURS.len();
            save("colour", c.colour); // comes back with the settings next time
        }),
        HubMessage::Action { .. } => {}
        HubMessage::Ping => return alive(),
        HubMessage::Quit => return unsafe { let _ = DestroyWindow(h); },
    }
    place(h);
}

fn place(h: HWND) { unsafe {
    let s = GetDpiForWindow(h) as i32;
    let (width, height) = (300 * s / 96, 90 * s / 96);
    let mut r = RECT::default(); // main screen without the Windows taskbar
    let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as _), Default::default());
    let corner = CLOCK.with_borrow(|c| c.corner.clone());
    let x = if corner.contains("left") { r.left } else { r.right - width };
    let y = if corner.contains("Top") { r.top } else { r.bottom - height };
    let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, y, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    let _ = InvalidateRect(Some(h), None, true);
} }

fn draw(h: HWND) { unsafe {
    let t = GetLocalTime();
    let (text, colour) = CLOCK.with_borrow(|c| (if c.seconds { format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond) } else { format!("{:02}:{:02}", t.wHour, t.wMinute) }, COLOURS[c.colour]));
    let mut p = PAINTSTRUCT::default();
    let dc = BeginPaint(h, &mut p);
    let mut r = RECT::default();
    let _ = GetClientRect(h, &mut r);
    let font = CreateFontW(r.bottom * 2 / 3, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, NONANTIALIASED_QUALITY, 0, w!("Segoe UI"));
    let before = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, COLORREF(colour));
    DrawTextW(dc, &mut text.encode_utf16().collect::<Vec<_>>(), &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    SelectObject(dc, before);
    let _ = DeleteObject(font.into());
    let _ = EndPaint(h, &p);
} }

extern "system" fn window(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    match m {
        FROM_RUSTYHUB => message(h, *Box::from_raw(l.0 as *mut HubMessage)),
        WM_TIMER => { let _ = InvalidateRect(Some(h), None, true); }
        WM_DISPLAYCHANGE => place(h),
        WM_PAINT => draw(h),
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
} }

fn main() -> windows::core::Result<()> { unsafe {
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let module = GetModuleHandleW(None)?.into();
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(window), hInstance: module, lpszClassName: w!("ClockMod"), hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() });
    // always on top, lets clicks through; black becomes transparent
    let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("ClockMod"), w!("Clock"), WS_POPUP, 0, 0, 0, 0, None, None, Some(module), None)?;
    SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_COLORKEY)?;
    SetTimer(Some(h), 1, 250, None);

    let target = h.0 as isize; // messages arrive on another thread and move to the window's one
    listen(move |m| { let _ = PostMessageW(Some(HWND(target as _)), FROM_RUSTYHUB, WPARAM(0), LPARAM(Box::into_raw(Box::new(m)) as isize)); });
    ready();

    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
    Ok(())
} }
