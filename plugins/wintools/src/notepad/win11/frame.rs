//! The window's own frame, after rust-settings' chrome.rs: the tabs stand where the title bar was. The caption buttons are painted
//! here and answered as Windows' own, so snap layouts, the system menu, dragging and double clicks keep working.
use super::{look::{icons, look}, strip::{self, LEFT}};
use super::super::state::*;
use crate::{anim::mix, draw, gui::*};
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style::rgb;

const BUTTON: i32 = 46; // a caption button's width
pub const BUTTONS: i32 = 3 * BUTTON;
const SMALLEST: (i32, i32) = (440, 260);

thread_local! {
    /// The caption button under the pointer and the one held down, as HT* codes; 0 = none.
    static AT: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

/// The caption buttons in a window `cx` wide.
fn buttons(cx: i32) -> [(u32, RECT); 3] {
    [(HTMINBUTTON, 3), (HTMAXBUTTON, 2), (HTCLOSE, 1)].map(|(code, n)| {
        (code, RECT { left: cx - px(BUTTON * n), top: 0, right: cx - px(BUTTON * (n - 1)), bottom: px(STRIP) })
    })
}

/// What a point no control covers is for Windows.
fn hit_at(x: i32, y: i32, cx: i32, zoomed: bool) -> u32 {
    let button = buttons(cx).into_iter().find(|(_, r)| draw::inside(r, (x, y)));
    match button {
        Some((code, _)) if zoomed || y >= px(4) || code == HTCLOSE => code,
        _ if !zoomed && y < px(6) => HTTOP,
        _ if y >= px(STRIP) => HTCLIENT,
        _ if x < px(LEFT) => HTSYSMENU,
        _ => HTCAPTION,
    }
}

/// The frame's messages; None leaves one to the others.
pub unsafe fn message(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let code = wp as u32;
    let button = matches!(code, HTMINBUTTON | HTMAXBUTTON | HTCLOSE);
    let set = |new| {
        if AT.replace(new) != new {
            strip::follow();
        }
    };
    unsafe {
        match msg {
            // Windows' borders stay at the sides and below, where they resize; a maximized window hangs over the screen by its border
            WM_NCCALCSIZE if wp != 0 => {
                let sizes = lp as *mut NCCALCSIZE_PARAMS;
                let top = (*sizes).rgrc[0].top;
                let done = DefWindowProcW(h, msg, wp, lp);
                (*sizes).rgrc[0].top = top + if IsZoomed(h) != 0 { GetSystemMetrics(SM_CYSIZEFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER) } else { 0 };
                Some(done)
            }
            WM_NCHITTEST => {
                let done = DefWindowProcW(h, msg, wp, lp);
                if done != HTCLIENT as LRESULT {
                    return Some(done);
                }
                let (x, y) = draw::point(lp);
                let mut at = POINT { x, y };
                ScreenToClient(h, &mut at);
                Some(hit_at(at.x, at.y, client(h).0, IsZoomed(h) != 0) as LRESULT)
            }
            WM_GETMINMAXINFO => {
                (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(SMALLEST.0), y: px(SMALLEST.1) };
                Some(0)
            }
            WM_NCMOUSEMOVE => {
                set((if button { code } else { 0 }, AT.get().1));
                let mut leave = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
                TrackMouseEvent(&mut leave);
                button.then_some(0)
            }
            WM_NCMOUSELEAVE => {
                set((0, 0));
                None
            }
            // Windows' own answer would draw its old buttons over ours
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if button => {
                set((code, code));
                Some(0)
            }
            WM_NCLBUTTONUP if button => {
                let held = AT.get().1;
                set((code, 0));
                if held == code {
                    let command = match code {
                        HTMINBUTTON => SC_MINIMIZE,
                        HTMAXBUTTON if IsZoomed(h) != 0 => SC_RESTORE,
                        HTMAXBUTTON => SC_MAXIMIZE,
                        _ => SC_CLOSE,
                    };
                    PostMessageW(h, WM_SYSCOMMAND, command as usize, 0);
                }
                Some(0)
            }
            WM_NCACTIVATE => {
                ACTIVE.set(wp != 0);
                strip::follow();
                None
            }
            _ => None,
        }
    }
}

/// The icon and the caption buttons in the band of the tabs.
pub fn paint(dc: HDC, r: RECT) {
    let (k, h, (at, held)) = (look(), main_h(), AT.get());
    unsafe {
        let icon = send(h, WM_GETICON, ICON_SMALL as usize, 0) as HICON;
        DrawIconEx(dc, px(16), px(12), icon, px(16), px(16), 0, std::ptr::null_mut(), DI_NORMAL);
    }
    let f = icons(10);
    for (code, b) in buttons(r.right) {
        let glyph = match code {
            HTMINBUTTON => "\u{E921}",
            HTMAXBUTTON if unsafe { IsZoomed(h) } != 0 => "\u{E923}",
            HTMAXBUTTON => "\u{E922}",
            _ => "\u{E8BB}",
        };
        let mut ink = if ACTIVE.get() { k.text } else { k.inactive };
        if at == code {
            let red = rgb(0xC4, 0x2B, 0x1C); // Windows' own, but not in a contrast theme
            let ((hover, pressed), hot) = if code == HTCLOSE && k.hot_text.is_none() {
                ((red, mix(red, k.strip, 0.1)), rgb(255, 255, 255))
            } else {
                (k.strip_button, k.hot_text.unwrap_or(k.text))
            };
            draw::fill(dc, &b, if held == code { pressed } else { hover });
            ink = hot;
        }
        draw::text(dc, glyph, b, ink, &f, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    }
}

#[test]
fn the_strip_answers_as_a_title_bar() {
    let at = |x, y, zoomed| hit_at(px(x), px(y), px(1000), zoomed);
    let normal = [(980, 2), (930, 20), (930, 2), (880, 20), (20, 20), (500, 20), (500, 3), (500, 60), (980, 60)].map(|(x, y)| at(x, y, false));
    assert_eq!(normal, [HTCLOSE, HTMAXBUTTON, HTTOP, HTMINBUTTON, HTSYSMENU, HTCAPTION, HTTOP, HTCLIENT, HTCLIENT]);
    assert_eq!([(930, 2), (500, 3), (20, 0)].map(|(x, y)| at(x, y, true)), [HTMAXBUTTON, HTCAPTION, HTSYSMENU]);
}

#[test]
fn a_whole_click_on_a_caption_button_gives_its_command() {
    let h = window("wr-frame-test", "", 860, 600, super::super::actions::proc, MAIN, 0);
    unsafe {
        let (mut r, mut top): (RECT, POINT) = (std::mem::zeroed(), std::mem::zeroed());
        GetWindowRect(h, &mut r);
        ClientToScreen(h, &mut top);
        assert_eq!(top.y, r.top, "no title bar is left above the tabs");
        let icon = (top.y + px(20)) << 16 | (top.x + px(20)) & 0xFFFF;
        assert_eq!(send(h, WM_NCHITTEST, 0, icon as isize) as u32, HTSYSMENU);
        let commands = [(HTMAXBUTTON, HTMAXBUTTON), (HTMAXBUTTON, HTCLOSE), (HTMINBUTTON, HTMINBUTTON), (HTCLOSE, HTCLOSE)].map(|(down, up)| {
            send(h, WM_NCLBUTTONDOWN, down as usize, 0);
            send(h, WM_NCLBUTTONUP, up as usize, 0);
            let mut m: MSG = std::mem::zeroed();
            if PeekMessageW(&mut m, h, WM_SYSCOMMAND, WM_SYSCOMMAND, PM_REMOVE) != 0 { m.wParam as u32 } else { 0 }
        });
        assert_eq!(commands, [SC_MAXIMIZE, 0, SC_MINIMIZE, SC_CLOSE]);
        DestroyWindow(h);
        DestroyMenu(BAR.get() as HMENU);
    }
}
