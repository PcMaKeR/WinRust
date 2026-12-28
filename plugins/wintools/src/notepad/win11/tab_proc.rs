//! The pointer on a tab: a press brings the tab to the front and lets it be dragged to another place, the close box lights up, and
//! only a press and a release inside that box close the tab.
use super::super::{state::*, tabs::switch};
use super::{handover, names, strip, tab_menu};
use crate::{draw, gui::*};
use std::cell::Cell;
use windows_sys::Win32::{Graphics::Gdi::{InvalidateRect, MapWindowPoints}, UI::Shell::DefSubclassProc};

thread_local! {
    // the tab whose close box is under the pointer, went down with it, was pressed and let go
    static OVER: Cell<isize> = const { Cell::new(0) };
    static DOWN: Cell<isize> = const { Cell::new(0) };
    static CLOSE: Cell<isize> = const { Cell::new(0) };
    static HELD: Cell<isize> = const { Cell::new(0) }; // the tab the pointer holds and may drag
}

pub fn over_box(tab: HWND) -> bool {
    OVER.get() == tab as isize
}

/// Whether a tab is held and may be dragged.
pub fn held() -> bool {
    HELD.get() != 0
}

/// Whether the click a tab just told of was on its close box. Asking forgets it.
pub fn close_pressed(tab: HWND) -> bool {
    CLOSE.take() == tab as isize
}

fn redraw(h: HWND) {
    unsafe { InvalidateRect(h, std::ptr::null(), 0) };
}

pub fn index(tab: HWND) -> Option<usize> {
    DOCS.with_borrow(|d| d.iter().position(|d| d.tab == tab as isize))
}

/// Which tab is the current one after the one at `from` went to `to`.
fn moved_active(active: usize, from: usize, to: usize) -> usize {
    if active == from {
        to
    } else if from < active && active <= to {
        active - 1
    } else if to <= active && active < from {
        active + 1
    } else {
        active
    }
}

/// The held tab goes where the pointer is. The order and the current tab change together, before any message is sent.
fn drag(tab: HWND, lp: LPARAM) {
    let (x, y) = draw::point(lp);
    let mut at = POINT { x, y };
    unsafe { MapWindowPoints(tab, main_h(), &mut at, 1) };
    let Some(from) = index(tab) else { return };
    let to = strip::dragged(from, at.x);
    if to != from {
        DOCS.with_borrow_mut(|d| {
            let one = d.remove(from);
            d.insert(to, one);
        });
        CUR.set(moved_active(CUR.get(), from, to));
        layout();
        switch(CUR.get()); // draws them all and keeps the new order
    }
}

/// Subclass 61 of every tab.
pub unsafe extern "system" fn tab_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let here = |yes: bool| if yes { h as isize } else { 0 };
    let on_box = || draw::inside(&strip::close_box(h), draw::point(lp));
    let held = HELD.get() == h as isize;
    match msg {
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            let new = here(msg == WM_MOUSEMOVE && !held && on_box());
            if OVER.replace(new) != new {
                redraw(h);
            }
            if held && msg == WM_MOUSEMOVE {
                drag(h, lp);
            }
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if on_box() => DOWN.set(h as isize),
        // the button itself never sees this press: it would tell of a click only when it ends
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            if let Some(i) = index(h) {
                switch(i);
                unsafe { SetCapture(h) };
                HELD.set(h as isize);
            }
            return 0;
        }
        WM_LBUTTONUP if held => {
            unsafe { ReleaseCapture() };
            return 0;
        }
        WM_LBUTTONUP => CLOSE.set(here(DOWN.take() == h as isize && on_box())),
        WM_CAPTURECHANGED => {
            HELD.set(0);
            handover::again();
        }
        WM_CONTEXTMENU => {
            tab_menu::open(h, lp);
            return 0;
        }
        WM_DESTROY => {
            names::tip(h, false);
            if held {
                HELD.set(0); // WM_CAPTURECHANGED may not come any more
                handover::again();
            }
        }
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

/// Subclass 66 of every tab, the "+" and the arrows: a press on one that is let go outside it would leave the keyboard there.
pub unsafe extern "system" fn let_go(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let done = unsafe { DefSubclassProc(h, msg, wp, lp) };
    if msg == WM_LBUTTONUP && unsafe { GetFocus() } == h {
        unsafe { SetFocus(edit()) };
    }
    done
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::notepad::{actions, tabs::new_tab};

    /// A Notepad window nobody sees, with `n` new tabs.
    pub fn with_tabs(n: usize, test: impl FnOnce(Vec<isize>)) {
        unsafe { windows_sys::Win32::System::LibraryLoader::LoadLibraryW(w("Msftedit.dll").as_ptr()) };
        let h = window("wr-tab-test", "", 860, 600, actions::proc, MAIN, 0);
        (0..n).for_each(|_| new_tab());
        test(tabs());
        unsafe {
            DestroyWindow(h);
            DestroyMenu(BAR.get() as HMENU);
        }
    }

    fn tabs() -> Vec<isize> {
        DOCS.with_borrow(|d| d.iter().map(|d| d.tab).collect())
    }

    fn mouse(tab: isize, msg: u32, x: i32) {
        send(tab as HWND, msg, 0, (px(16) << 16 | x & 0xFFFF) as isize);
    }

    #[test]
    fn only_a_whole_click_on_the_close_box_closes_a_tab() {
        with_tabs(3, |tabs| {
            let click = |i: usize, down: i32, up: i32| {
                mouse(tabs[i], WM_LBUTTONDOWN, down);
                mouse(tabs[i], WM_LBUTTONUP, up);
                DOCS.with_borrow(|d| (d.len(), d[CUR.get()].tab))
            };
            let (title, cross) = (px(20), client(tabs[0] as HWND).0 - px(20));
            assert_eq!(click(0, title, title), (3, tabs[0]));
            assert_eq!(click(1, cross, title), (3, tabs[1]));
            assert_eq!(click(2, title, cross), (3, tabs[2]));
            assert_eq!(click(0, cross, cross), (2, tabs[1]));
        });
    }

    #[test]
    fn a_pressed_tab_comes_to_the_front_and_goes_with_the_pointer() {
        with_tabs(4, |all| {
            let [a, b, c, d] = all[..] else { panic!() };
            let width = client(a as HWND).0;
            let current = || doc().tab;
            mouse(b, WM_MOUSEMOVE, width * 3); // not held
            mouse(b, WM_LBUTTONDOWN, width / 4);
            assert_eq!((current(), tabs()), (b, vec![a, b, c, d]), "the press alone");
            mouse(b, WM_MOUSEMOVE, width * 5 / 4);
            assert_eq!(tabs(), [a, b, c, d], "not past the neighbour's middle");
            mouse(b, WM_MOUSEMOVE, width * 7 / 4);
            assert_eq!((current(), tabs()), (b, vec![a, c, b, d]));
            mouse(b, WM_MOUSEMOVE, -width * 2 + width / 4); // its window stands one further now
            assert_eq!((current(), tabs()), (b, vec![b, a, c, d]));
            mouse(b, WM_LBUTTONUP, width / 4);
            mouse(b, WM_MOUSEMOVE, width * 3);
            assert_eq!((current(), tabs()), (b, vec![b, a, c, d]), "let go");
            let left = |tab: isize| {
                let mut at = POINT { x: 0, y: 0 };
                unsafe { MapWindowPoints(tab as HWND, main_h(), &mut at, 1) };
                at.x
            };
            assert!([b, a, c, d].windows(2).all(|two| left(two[0]) + width == left(two[1])));
        });
    }

    #[test]
    fn the_current_tab_stays_the_current_one_whichever_moves() {
        for (active, from, to) in (0..5).flat_map(|a| (0..5).flat_map(move |f| (0..5).map(move |t| (a, f, t)))) {
            let mut order = vec![0, 1, 2, 3, 4];
            let one = order.remove(from);
            order.insert(to, one);
            assert_eq!(order[moved_active(active, from, to)], active, "{active} {from} {to}");
        }
    }
}
