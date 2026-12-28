//! The pointer on a tab: its close box lights up, and only a press and a release inside that box close the tab.
use super::super::state::*;
use super::strip;
use crate::{draw, gui::*};
use std::cell::Cell;
use windows_sys::Win32::{Graphics::Gdi::InvalidateRect, UI::Shell::DefSubclassProc};

thread_local! {
    // the tab whose close box is under the pointer, went down with it, was pressed and let go
    static OVER: Cell<isize> = const { Cell::new(0) };
    static DOWN: Cell<isize> = const { Cell::new(0) };
    static CLOSE: Cell<isize> = const { Cell::new(0) };
}

pub fn over_box(tab: HWND) -> bool {
    OVER.get() == tab as isize
}

/// Whether the click a tab just told of was on its close box. Asking forgets it.
pub fn close_pressed(tab: HWND) -> bool {
    CLOSE.take() == tab as isize
}

fn redraw(h: HWND) {
    unsafe { InvalidateRect(h, std::ptr::null(), 0) };
}

/// Subclass 61 of every tab.
pub unsafe extern "system" fn tab_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let here = |yes: bool| if yes { h as isize } else { 0 };
    let on_box = || strip::close_box(h).is_some_and(|b| draw::inside(&b, draw::point(lp)));
    match msg {
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            let new = here(msg == WM_MOUSEMOVE && on_box());
            if OVER.replace(new) != new {
                redraw(h);
            }
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => DOWN.set(here(on_box())),
        WM_LBUTTONUP => CLOSE.set(here(DOWN.take() == h as isize && on_box())),
        _ => return unsafe { DefSubclassProc(h, msg, wp, lp) },
    }
    let was = strip::hot(h);
    let done = unsafe { DefSubclassProc(h, msg, wp, lp) };
    if strip::hot(h) != was {
        // the line between two tabs is the left one's and goes while either is under the pointer
        let left = DOCS.with_borrow(|all| all.windows(2).find(|two| two[1].tab == h as isize).map(|two| two[0].tab));
        if let Some(left) = left {
            redraw(left as HWND);
        }
    }
    done
}

#[test]
fn only_a_whole_click_on_the_close_box_closes_a_tab() {
    use super::super::{actions, tabs::new_tab};
    unsafe { windows_sys::Win32::System::LibraryLoader::LoadLibraryW(w("Msftedit.dll").as_ptr()) };
    let h = window("wr-tab-test", "", 860, 600, actions::proc, MAIN, 0);
    (0..3).for_each(|_| new_tab());
    let tabs = DOCS.with_borrow(|d| d.iter().map(|d| d.tab).collect::<Vec<_>>());
    let click = |i: usize, down: i32, up: i32| {
        for (msg, x) in [(WM_LBUTTONDOWN, down), (WM_LBUTTONUP, up)] {
            send(tabs[i] as HWND, msg, 0, (px(16) << 16 | x) as isize);
        }
        DOCS.with_borrow(|d| (d.len(), d[CUR.get()].tab))
    };
    let (title, cross) = (px(20), client(tabs[0] as HWND).0 - px(20));
    assert_eq!(click(0, title, title), (3, tabs[0]));
    assert_eq!(click(1, cross, title), (3, tabs[1]));
    assert_eq!(click(2, title, cross), (3, tabs[2]));
    assert_eq!(click(0, cross, cross), (2, tabs[1]));
    unsafe {
        DestroyWindow(h);
        DestroyMenu(BAR.get() as HMENU);
    }
}
