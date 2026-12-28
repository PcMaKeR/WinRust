//! The commands upstream's Notepad does not have, and their numbers.
use super::super::{actions::zoom, state::*, tabs::{save, switch}};
use super::{options, page_setup, recent, tab_proc::index};
use crate::gui::*;
use winrust_common::style;

pub const WRAP_AROUND: usize = 30620;
pub const NEW_WINDOW: usize = 30621;
pub const SAVE_ALL: usize = 30622;
pub const PAGE: usize = 30623;
pub const CLOSE_WINDOW: usize = 30624;
pub const STATUS_BAR: usize = 30625;
pub const CLEAR: usize = 30627;
pub const CLOSE_OTHERS: usize = 30628; // these two only from a tab's menu
pub const CLOSE_RIGHT: usize = 30629;
const TAB: usize = 30630; // + 1..=9: Ctrl with that digit
pub const RECENT_FILE: usize = 30640; // + 0..=9
pub const LOOK: usize = 30650; // + 0..=3: options::THEMES
pub const IN_TABS: usize = 30654;
pub const IN_WINDOWS: usize = 30655;
pub const KEEP_RECENT: usize = 30656;

/// The keys for them, for `gui::run`.
pub fn keys() -> impl Iterator<Item = (bool, u16, usize)> {
    let own = [(SHIFT | b'N' as u16, NEW_WINDOW), (SHIFT | b'W' as u16, CLOSE_WINDOW), (VK_ADD, 15), (VK_SUBTRACT, 16), (VK_NUMPAD0, 17)];
    own.into_iter().chain((1..=9).map(|n| (b'0' as u16 + n, TAB + n as usize))).map(|(key, id)| (true, key, id))
}

/// What upstream's `command` does not know.
pub fn command(id: usize) {
    match id {
        NEW_WINDOW => new_window(),
        SAVE_ALL => save_all(),
        PAGE => page_setup::choose(),
        CLOSE_WINDOW => { send(main_h(), WM_CLOSE, 0, 0); }
        STATUS_BAR => {
            options::flip_status();
            layout();
        }
        CLEAR => recent::clear(),
        WRAP_AROUND => options::flip_wraps(),
        IN_TABS | IN_WINDOWS => options::set("files", if id == IN_TABS { "tab" } else { "window" }),
        KEEP_RECENT => {
            let on = !options::recent();
            options::set("recent", if on { "1" } else { "0" });
            if !on {
                recent::clear();
            }
        }
        _ if (TAB + 1..=TAB + 9).contains(&id) => digit(id - TAB),
        _ if (RECENT_FILE..RECENT_FILE + recent::MOST).contains(&id) => recent::open(id - RECENT_FILE),
        _ if (LOOK..LOOK + 4).contains(&id) => {
            options::set("theme", options::THEMES[id - LOOK]);
            every_notepad(style::msg());
        }
        _ => {}
    }
}

fn new_window() {
    let started = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg("notepad").spawn());
    if let Err(e) = started {
        info(main_h(), &e.to_string());
    }
}

/// The changed tabs one after another. One that is not saved (cancelled, or an error) ends it and stays in front.
fn save_all() {
    let back = doc().tab as HWND;
    let changed: Vec<isize> = DOCS.with_borrow(Clone::clone).iter().filter(|d| modified(d.edit as HWND)).map(|d| d.tab).collect();
    for tab in changed {
        let Some(i) = index(tab as HWND) else { continue };
        switch(i);
        if !save(false) {
            return;
        }
    }
    if let Some(i) = index(back) {
        switch(i);
    }
}

/// The new look reaches the other Notepad windows too.
fn every_notepad(msg: u32) {
    let class = w("wintools-notepad");
    let mut h: HWND = std::ptr::null_mut();
    loop {
        h = unsafe { FindWindowExW(std::ptr::null_mut(), h, class.as_ptr(), std::ptr::null()) };
        if h.is_null() {
            break;
        }
        unsafe { PostMessageW(h, msg, 0, 0) };
    }
}

/// Ctrl with a digit key: that tab, 9 the last one. The key may be the layout's "+" or "-", which zoom.
fn digit(n: usize) {
    let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
    if let Some(step) = zoom_key(n, shift, |c| unsafe { VkKeyScanW(c as u16) }) {
        return zoom(step);
    }
    let all = DOCS.with_borrow(Vec::len);
    let i = if n == 9 { all.wrapping_sub(1) } else { n - 1 };
    if i < all {
        switch(i);
    }
}

/// `scan` tells a letter's key and, in the high byte, whether it takes Shift.
fn zoom_key(digit: usize, shift: bool, scan: impl Fn(char) -> i16) -> Option<i32> {
    let key = (b'0' as usize + digit + if shift { 0x100 } else { 0 }) as i16;
    [('+', 10), ('-', -10)].into_iter().find(|&(c, _)| scan(c) == key).map(|(_, step)| step)
}

#[test]
fn ctrl_with_a_digit_brings_its_tab_and_9_the_last() {
    super::tab_proc::tests::with_tabs(4, |all| {
        let go = |n| {
            command(TAB + n);
            doc().tab
        };
        assert_eq!([go(2), go(9), go(7), go(1)], [all[1], all[3], all[3], all[0]]);
    });
}

#[test]
fn save_all_stops_at_the_first_tab_that_is_not_saved() {
    let path = std::env::temp_dir().join(format!("wr-save-all-{}.txt", std::process::id()));
    super::tab_proc::tests::with_tabs(3, |all| {
        let edits = DOCS.with_borrow(|d| [d[0].edit, d[1].edit, d[2].edit].map(|e| e as HWND));
        let change = |i: usize, s: &str| {
            set_text(edits[i], s);
            send(edits[i], EM_SETMODIFY, 1, 0);
        };
        DOCS.with_borrow_mut(|d| d[0].path = Some(path.clone()));
        change(0, "bir");
        change(2, "üç"); // it has no file, and "Save as" is cancelled
        switch(1);
        save_all();
        assert_eq!((std::fs::read_to_string(&path).unwrap().as_str(), doc().tab), ("bir", all[2]));
        assert_eq!(edits.map(modified), [false, false, true]);
        send(edits[2], EM_SETMODIFY, 0, 0);
        change(0, "iki");
        switch(1);
        save_all();
        assert_eq!((std::fs::read_to_string(&path).unwrap().as_str(), doc().tab), ("iki", all[1]), "back where it was");
    });
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_digit_key_that_types_plus_or_minus_zooms() {
    let turkish = |c| if c == '+' { 0x134 } else { 0xBD }; // Q: Shift+4, a key of its own
    let french = |c| if c == '+' { 0x1BB } else { 0x36 }; // the 6 key without Shift
    let nowhere = |_| -1;
    let all = |shift, scan: fn(char) -> i16| (1..=9).filter_map(|n| zoom_key(n, shift, scan).map(|step| (n, step))).collect::<Vec<_>>();
    assert_eq!([all(true, turkish), all(false, turkish)], [vec![(4, 10)], vec![]]);
    assert_eq!([all(true, french), all(false, french)], [vec![], vec![(6, -10)]]);
    assert_eq!([all(true, nowhere), all(false, nowhere)], [vec![], vec![]]);
}
