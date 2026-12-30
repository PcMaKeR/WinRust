//! Peek (Aero Peek) on the preview cards: while the pointer rests on a card, its window shows in place at full size and
//! every other window turns to glass, as on the Windows taskbar. Leaving the card, clicking or closing the previews ends it.
//! Windows' own "Enable Peek" (Performance Options) turns it off here too.

use super::*;
use super::preview_state::{PV, PVWND, PreviewCard};
use windows_sys::Win32::System::LibraryLoader::GetProcAddress;

const TIMER: usize = 0x7EE; // on the preview popup, with its own callback: pv_proc never sees it
const TICK_MS: u32 = 100;
const DELAY_MS: u64 = 500; // Windows' own pause before it peeks

thread_local! {
    static AIM: Cell<(HWND, u64)> = const { Cell::new((null_mut(), 0)) }; // the card's window under the pointer, since when
    static ON: Cell<HWND> = const { Cell::new(null_mut()) }; // the window peeked at now
}

/// `DwmpActivateLivePreview`, dwmapi.dll ordinal 113, undocumented. Windows 7 takes (on, window, topmost, type), 8 and
/// later a fifth zero; on x64 an extra register argument is ignored, so one call fits all. Type 1: a window, not the desktop.
type Activate = unsafe extern "system" fn(u32, HWND, HWND, u32, usize) -> i32;

fn api() -> Option<Activate> {
    static F: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let f = *F.get_or_init(|| unsafe {
        let dll = i18n::load_system_dll("dwmapi.dll"); // stays loaded
        if dll.is_null() { 0 } else { GetProcAddress(dll, 113 as *const u8).map_or(0, |f| f as usize) }
    });
    // SAFETY: the export at that ordinal has had this calling convention since Windows 7
    (f != 0).then(|| unsafe { std::mem::transmute::<usize, Activate>(f) })
}

fn enabled() -> bool {
    i18n::reg::get_dword(r"HKCU\Software\Microsoft\Windows\DWM", "EnableAeroPeek") != Some(0)
}

#[derive(Debug, PartialEq, Eq)]
enum Step { Stop, Wait, Show }

/// `aimed` since `since` is what the pointer went onto, `under` what it is on now, `on` what is peeked at.
fn step(aimed: HWND, since: u64, under: HWND, on: HWND, now: u64, down: bool) -> Step {
    if aimed.is_null() || under != aimed || down {
        Step::Stop
    } else if on != aimed && now.saturating_sub(since) >= DELAY_MS {
        Step::Show
    } else {
        Step::Wait
    }
}

fn window_of(card: &PreviewCard) -> HWND {
    match *card {
        PreviewCard::Window(w) => w,
        PreviewCard::Group { focus, .. } => focus,
    }
}

/// The window of preview card `sel`, null for none.
fn card_window(sel: Option<usize>) -> HWND {
    PV.with_borrow(|p| sel.and_then(|k| p.cards.get(k)).map_or(null_mut(), window_of))
}

/// The window of the card under the pointer: None off the popup, Some(null) between its cards.
unsafe fn under_pointer(pv: HWND) -> Option<HWND> {
    let (mut pt, mut r) = (POINT { x: 0, y: 0 }, zeroed::<RECT>());
    GetCursorPos(&mut pt);
    windows_sys::Win32::Graphics::Gdi::ScreenToClient(pv, &mut pt);
    GetClientRect(pv, &mut r);
    let inside = IsWindowVisible(pv) != 0 && pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom;
    inside.then(|| card_window(PV.with_borrow(|p| card_at(&p.rects, pt.x, pt.y))))
}

/// Our bars, dock, island and this popup (all topmost) stay in sight during the peek, as the Windows taskbar does.
/// Marked here rather than where each is made: bars come and go with monitors and settings.
unsafe fn keep_ours_in_sight() {
    unsafe extern "system" fn each(w: HWND, _: LPARAM) -> i32 {
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        if pid == windows_sys::Win32::System::Threading::GetCurrentProcessId() && GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 {
            let on: i32 = 1;
            DwmSetWindowAttribute(w, windows_sys::Win32::Graphics::Dwm::DWMWA_EXCLUDED_FROM_PEEK as u32, (&raw const on).cast(), 4);
        }
        1
    }
    EnumWindows(Some(each), 0);
}

unsafe fn show(pv: HWND, w: HWND) {
    if let Some(activate) = api().filter(|_| enabled() && IsWindow(w) != 0) {
        if ON.get().is_null() { keep_ours_in_sight(); }
        ON.set(w);
        activate(1, w, pv, 1, 0);
    }
}

/// The pointer moved over the preview popup `pv`, onto card `sel` (None: between the cards).
pub(super) unsafe fn hover(pv: HWND, sel: Option<usize>) {
    let w = card_window(sel);
    if AIM.get().0 == w || w.is_null() && !ON.get().is_null() { return; } // the peek holds across the gap to the next card
    if w.is_null() { return stop(); }
    AIM.set((w, now_ms()));
    if !ON.get().is_null() { show(pv, w); } // already peeking: on to the next card at once, like Windows
    SetTimer(pv, TIMER, TICK_MS, Some(tick));
}

unsafe extern "system" fn tick(pv: HWND, _: u32, _: usize, _: u32) {
    let (aimed, since) = AIM.get();
    let under = match under_pointer(pv) {
        Some(w) if w.is_null() && !ON.get().is_null() => aimed, // between the cards: the peek holds
        Some(w) => w,
        None => null_mut(),
    };
    match step(aimed, since, under, ON.get(), now_ms(), mouse_down()) {
        Step::Stop => stop(),
        Step::Show => show(pv, aimed),
        Step::Wait => {}
    }
}

/// Ends the peek and its wait: the windows come back as they were.
pub(crate) unsafe fn stop() {
    AIM.set((null_mut(), 0));
    let pv = PVWND.get();
    if !pv.is_null() { KillTimer(pv, TIMER); }
    if !ON.replace(null_mut()).is_null() && let Some(activate) = api() {
        activate(0, null_mut(), null_mut(), 1, 0);
    }
}

#[test]
fn peek_waits_on_the_card_then_shows_and_stops_off_it() {
    let (a, b) = (1 as HWND, 2 as HWND);
    assert_eq!(step(a, 1000, a, null_mut(), 1200, false), Step::Wait);
    assert_eq!(step(a, 1000, a, null_mut(), 1500, false), Step::Show);
    assert_eq!(step(a, 1000, a, a, 9000, false), Step::Wait, "already shown");
    assert_eq!(step(a, 1000, b, a, 9000, false), Step::Stop, "another card: its own wait starts with the move");
    assert_eq!(step(a, 1000, null_mut(), a, 9000, false), Step::Stop, "off the cards");
    assert_eq!(step(a, 1000, a, a, 9000, true), Step::Stop, "a click");
    assert_eq!(step(null_mut(), 0, a, null_mut(), 9000, false), Step::Stop);
}
