//! The menu row behaves as a menu bar: a menu opens when its button goes down, the pointer or an arrow key takes an open one on to the
//! next, and Alt, F10 and letters work it from the keyboard.
use super::super::state::*;
use super::{GEAR, menu_draw::BY_KEY, menu_popup::{FIRST, same, track}, menus};
use crate::gui::*;
use std::{cell::Cell, ptr::null_mut};
use windows_sys::Win32::UI::Shell::DefSubclassProc;

pub const BUTTONS: [usize; 4] = [MENUS, MENUS + 1, MENUS + 2, GEAR];

thread_local! {
    static OPEN: Cell<usize> = const { Cell::new(0) }; // the button whose menu is open
    static NEXT: Cell<Option<(usize, bool)>> = const { Cell::new(None) }; // the one that takes over, and whether by a key
    static AT: Cell<(bool, bool)> = const { Cell::new((true, false)) }; // the highlighted row stands in the menu itself, it opens a submenu
    static POINTER: Cell<(i32, i32)> = const { Cell::new((0, 0)) }; // where it was last seen
}

fn button(id: usize) -> HWND {
    unsafe { GetDlgItem(main_h(), id as i32) }
}

/// Takes a message that is waiting already out of the queue.
pub fn skip(h: HWND, msg: u32) {
    unsafe { PeekMessageW(&mut std::mem::zeroed(), h, msg, msg, PM_REMOVE) };
}

/// Opens the menu of a button and carries out what is picked; `by_key` highlights its first row.
pub fn open(mut id: usize, mut by_key: bool) {
    if OPEN.get() != 0 {
        return;
    }
    let h = main_h();
    let mut at = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut at) };
    POINTER.set((at.x, at.y));
    skip(button(id), WM_CHAR); // of the Enter or Space that opens it: the menu would sound for it
    let mut flags = 0;
    let picked = loop {
        OPEN.set(id);
        AT.set((true, false));
        let mut r: RECT = unsafe { std::mem::zeroed() };
        unsafe {
            GetWindowRect(button(id), &mut r);
            if by_key {
                PostMessageW(h, WM_KEYDOWN, VK_DOWN as usize, 0);
            }
        }
        let (x, side) = if id == GEAR { (r.right, TPM_RIGHTALIGN) } else { (r.left, 0) };
        send(button(id), BM_SETSTATE, 1, 0);
        // never over the button, whatever room there is: letting it go would pick the row that came to lie there
        let picked = track(&menus::of(id), (x, r.bottom), TPM_VERTICAL | side | flags, 0, r);
        send(button(id), BM_SETSTATE, 0, 0);
        let Some(next) = NEXT.take() else { break picked };
        (id, by_key) = next;
        flags = TPM_NOANIMATION;
    };
    OPEN.set(0);
    if unsafe { IsWindow(h) } == 0 {
        return; // closed from elsewhere meanwhile
    }
    // the press on its own button that closed the menu must not open it again
    skip(button(id), WM_LBUTTONDOWN);
    skip(button(id), WM_LBUTTONDBLCLK);
    unsafe { SetFocus(edit()) }; // the next letters go into the text
    if picked != 0 {
        send(h, WM_COMMAND, picked, 0);
    }
}

/// WH_MSGFILTER of this thread: what an open menu is about to get. If another menu of the row is to take over, this one ends here
/// and `open` goes on with that.
pub unsafe extern "system" fn filter(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == MSGF_MENU as i32 {
        let m = unsafe { &*(lp as *const MSG) };
        if matches!(m.message, WM_KEYDOWN | WM_MOUSEMOVE) {
            BY_KEY.set(m.message == WM_KEYDOWN);
        }
        if let Some(next) = neighbour(m) {
            NEXT.set(Some((next, m.message == WM_KEYDOWN)));
            send(main_h(), WM_CANCELMODE, 0, 0); // at once; EndMenu would let this menu have the keys that wait already
            return 1;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, wp, lp) }
}

/// The button the pointer has gone to, or the next one when an arrow key leads out of the menu.
fn neighbour(m: &MSG) -> Option<usize> {
    let now = BUTTONS.iter().position(|&b| b == OPEN.get())?;
    let (in_menu, to_sub) = AT.get();
    let next = match (m.message, m.wParam as u16) {
        (WM_MOUSEMOVE, _) => {
            // Windows sends one also when a popup comes up beside a pointer that rests: a key may have led away from there
            let at = (m.pt.x, m.pt.y);
            let over = unsafe { WindowFromPoint(m.pt) };
            BUTTONS.iter().position(|&b| button(b) == over).filter(|_| at != POINTER.replace(at))?
        }
        (WM_KEYDOWN, VK_LEFT) if in_menu => (now + 3) % 4,
        (WM_KEYDOWN, VK_RIGHT) if !to_sub => (now + 1) % 4,
        _ => return None,
    };
    (next != now).then_some(BUTTONS[next])
}

/// WM_MENUSELECT.
pub fn selected(wp: WPARAM, lp: LPARAM) {
    let flags = (wp >> 16) as u32;
    AT.set((lp == FIRST.get(), flags != 0xFFFF && flags & MF_POPUP != 0));
}

/// The letter that opens each menu with Alt: the first of its title that no menu before it has.
fn letters(titles: &[String]) -> Vec<char> {
    let mut all: Vec<char> = Vec::new();
    for title in titles {
        let free = title.chars().find(|&c| c.is_alphabetic() && !all.iter().any(|&l| same(l, c)));
        all.push(free.unwrap_or('\0'));
    }
    all
}

fn menu_for(c: u32) -> Option<usize> {
    let c = char::from_u32(c).filter(|c| c.is_alphabetic())?;
    let titles: Vec<String> = BUTTONS[..3].iter().map(|&b| text(button(b))).collect();
    letters(&titles).iter().position(|&l| same(l, c)).map(|i| BUTTONS[i])
}

/// WM_SYSCOMMAND with SC_KEYMENU: Alt or F10 alone goes to the row and back to the text, a letter opens its menu. False: Windows' own.
pub fn key(c: LPARAM) -> bool {
    if let Some(id) = menu_for(c as u32) {
        open(id, true);
        return true;
    }
    if c == 0 {
        let in_row = BUTTONS.contains(&(unsafe { GetDlgCtrlID(GetFocus()) } as usize));
        send(main_h(), WM_CHANGEUISTATE, (UIS_CLEAR | UISF_HIDEFOCUS << 16) as usize, 0); // the outline shows which one has the keyboard
        unsafe { SetFocus(if in_row { edit() } else { button(BUTTONS[0]) }) };
    }
    c == 0
}

/// Subclass 63 of the buttons in `BUTTONS`.
pub unsafe extern "system" fn button_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, id: usize) -> LRESULT {
    let beside = |step| {
        let i = BUTTONS.iter().position(|&b| b == id).unwrap_or(0);
        unsafe { SetFocus(button(BUTTONS[(i + step) % 4])) };
    };
    match msg {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => open(id, false),
        WM_KEYDOWN => match wp as u16 {
            VK_LEFT => beside(3),
            VK_RIGHT => beside(1),
            VK_DOWN | VK_RETURN | VK_SPACE => open(id, true),
            VK_ESCAPE | VK_TAB => { unsafe { SetFocus(edit()) }; }
            _ => {}
        },
        WM_CHAR => {
            if let Some(id) = menu_for(wp as u32) {
                open(id, true);
            }
        }
        _ => return unsafe { DefSubclassProc(h, msg, wp, lp) },
    }
    0
}

/// Subclass 64 of a text, called for a find field too: rich edit keeps Alt with a letter for itself. Letters of no menu stay with it (Alt+X).
pub unsafe extern "system" fn text_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if msg == WM_SYSCHAR && menu_for(wp as u32).is_some() {
        unsafe { PostMessageW(main_h(), WM_SYSCOMMAND, SC_KEYMENU as usize, wp as isize) };
        return 0;
    }
    unsafe { DefSubclassProc(h, msg, wp, lp) }
}

#[cfg(test)]
mod tests {
    use super::{super::{options, tab_proc::tests::with_tabs}, *};

    /// They wait in the queue until a menu opens and takes them. The Escapes end one that would wait for more.
    fn keys(keys: &[u16]) {
        keys.iter().chain(&[VK_ESCAPE; 3]).for_each(|&k| unsafe { PostMessageW(main_h(), WM_KEYDOWN, k as usize, 0); });
    }

    fn pump() {
        let mut m: MSG = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe { DispatchMessageW(&m) };
        }
    }

    #[test]
    fn each_menu_has_a_letter_of_its_own() {
        let letters = |titles: [&str; 3]| letters(&titles.map(String::from));
        assert_eq!(letters(["Dosya", "Düzenle", "Görünüm"]), ['D', 'ü', 'G']);
        assert_eq!(letters(["File", "Edit", "View"]), ['F', 'E', 'V']);
        assert_eq!(letters(["Aa", "a", "Ä"]), ['A', '\0', 'Ä']);
    }

    #[test]
    fn a_press_opens_a_menu_and_the_arrow_keys_go_on_to_the_next() {
        with_tabs(1, |_| {
            keys(&[VK_RIGHT, VK_RIGHT, VK_DOWN, VK_DOWN, VK_RETURN]); // by way of Edit to the second row of View
            send(button(MENUS), WM_LBUTTONDOWN, 1, 0);
            assert!(!options::status(), "the status bar is off");
            pump();
            keys(&[VK_LEFT, VK_LEFT]); // round the end, by way of the gear
            open(MENUS, false);
            assert_eq!((OPEN.get(), options::status()), (0, false));
            pump();
            keys(&[VK_DOWN, VK_RIGHT, VK_RIGHT, VK_LEFT, VK_DOWN, VK_DOWN, VK_RETURN]); // Zoom opens beside, leads out to the gear, and back
            open(MENUS + 2, false);
            assert!(options::status(), "on again");
            pump();
        });
    }

    #[test]
    fn alt_goes_to_the_row_and_back_and_its_letters_open_the_menus() {
        with_tabs(1, |_| {
            let focus = || unsafe { GetFocus() };
            let f10 = || {
                send(focus(), WM_SYSKEYDOWN, VK_F10 as usize, 0);
                send(focus(), WM_SYSKEYUP, VK_F10 as usize, 0);
            };
            unsafe { SetFocus(edit()) };
            f10();
            assert_eq!(focus(), button(MENUS));
            send(focus(), WM_KEYDOWN, VK_LEFT as usize, 0);
            assert_eq!(focus(), button(GEAR));
            f10();
            assert_eq!(focus(), edit());
            // the tests speak Russian: "Вид" is View
            send(edit(), WM_SYSCHAR, 'в' as usize, 1 << 29);
            keys(&[VK_DOWN, VK_DOWN, VK_RETURN]);
            pump();
            assert!(!options::status(), "the second row of View");
            assert_eq!(focus(), edit());
            assert!(!key('ж' as isize), "a letter of no menu is left to Windows");
        });
    }
}
