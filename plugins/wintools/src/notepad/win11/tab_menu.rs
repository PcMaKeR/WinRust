//! The right-click menu of a tab. It acts on that tab by its window: others may go or move while the menu is open.
use super::super::{actions::{WM_CLOSE_TAB, command}, state::*, tabs::close_tab};
use super::{commands::{CLOSE_OTHERS, CLOSE_RIGHT}, menu_popup::track, menus, tab_proc::index};
use crate::{draw, gui::*};

const CLOSE: usize = 10;

/// `lp`: the screen point, or -1 from the keyboard.
pub fn open(tab: HWND, lp: LPARAM) {
    let Some(i) = index(tab) else { return };
    let n = DOCS.with_borrow(Vec::len);
    let (mut at, mut r) = (draw::point(lp), unsafe { std::mem::zeroed::<RECT>() });
    if lp as i32 == -1 {
        unsafe { GetWindowRect(tab, &mut r) };
        at = (r.left, r.bottom);
    }
    let mut rows = menus::rows(&[1, 0, CLOSE, CLOSE_OTHERS, CLOSE_RIGHT, 0, 29]);
    for row in &mut rows {
        row.grey = row.id == CLOSE_OTHERS && n == 1 || row.id == CLOSE_RIGHT && i + 1 == n;
    }
    match track(&rows, at, TPM_RIGHTBUTTON, px(280), RECT::default()) {
        0 => {}
        CLOSE => unsafe { PostMessageW(main_h(), WM_CLOSE_TAB, tab as usize, 0); }, // not from inside its own procedure
        CLOSE_OTHERS => close_each(tab, |_, _| true),
        CLOSE_RIGHT => close_each(tab, |i, at| i > at),
        id => command(id),
    }
}

/// Closes the tabs `which` picks by their place and that of `tab`. One that stays (cancelled, or not saved) ends it.
fn close_each(tab: HWND, which: fn(usize, usize) -> bool) {
    let Some(at) = index(tab) else { return };
    let tabs = DOCS.with_borrow(|d| d.iter().enumerate().filter(|(i, _)| *i != at && which(*i, at)).map(|(_, d)| d.tab as HWND).collect::<Vec<_>>());
    for tab in tabs {
        if let Some(i) = index(tab) {
            close_tab(i);
        }
        if index(tab).is_some() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tab_proc::tests::with_tabs, *};

    #[test]
    fn closing_several_tabs_keeps_the_clicked_one_and_stops_at_one_that_stays() {
        with_tabs(5, |all| {
            let left = || (DOCS.with_borrow(|d| d.iter().map(|d| d.tab).collect::<Vec<_>>()), CUR.get());
            close_each(all[2] as HWND, |i, at| i > at);
            assert_eq!(left(), (all[..3].to_vec(), 2), "those to the right");
            crate::notepad::tabs::switch(2);
            send(edit(), EM_SETMODIFY, 1, 0);
            close_each(all[1] as HWND, |_, _| true); // the question is answered with "Cancel"
            assert_eq!(left(), (all[1..3].to_vec(), 1), "the unsaved one is still there, in front");
            send(edit(), EM_SETMODIFY, 0, 0);
            close_each(all[1] as HWND, |_, _| true);
            assert_eq!(left(), (vec![all[1]], 0));
        });
    }
}
