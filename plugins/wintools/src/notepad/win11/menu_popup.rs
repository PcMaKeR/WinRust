//! A popup menu of Notepad: its rows are made each time it opens, so they show what is so now, and its frame is drawn over Windows' own.
use super::super::state::main_h;
use super::{look::look, menu_draw};
use crate::{draw, gui::*, theme};
use std::{cell::{Cell, RefCell}, ptr::null_mut, rc::Rc};
use windows_sys::Win32::{Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*}, UI::Shell::{DefSubclassProc, SetWindowSubclass}};
use winrust_common::style;

/// A command; a submenu, if it has rows of its own; a line, if it has no name.
#[derive(Default)]
pub struct Row {
    pub id: usize,
    pub name: String,
    pub key: String,
    pub grey: bool,
    pub check: Option<bool>, // None: no switch
    pub rows: Vec<Row>,
}

/// What a row of an open menu points to. It begins as MSAAMENUINFO does: a screen reader finds its words there.
#[repr(C)]
pub struct Kept {
    sign: u32,
    len: u32,
    words: *const u16,
    text: Vec<u16>,
    pub name: String,
    pub key: String,
    pub sub: bool,
    pub gutter: bool,
    pub width: i32, // of the whole popup
}

thread_local! {
    static KEPT: RefCell<Vec<Rc<Kept>>> = const { RefCell::new(Vec::new()) };
    pub static FIRST: Cell<isize> = const { Cell::new(0) }; // the menu opened last, not one of its submenus
}

impl Kept {
    fn new(row: &Row, gutter: bool, width: i32) -> Rc<Self> {
        let text = w(format!("{}\t{}", row.name, row.key).trim_end_matches('\t'));
        Rc::new(Kept { sign: 0xAA0D_F00D, len: text.len() as u32 - 1, words: text.as_ptr(), text, name: row.name.clone(), key: row.key.clone(), sub: !row.rows.is_empty(), gutter, width })
    }
}

/// The row behind an item's data; None: a line. The menu of the text and the list of encodings count theirs in `theme::MENU`.
pub fn kept(data: usize) -> Option<Rc<Kept>> {
    if let Some(ours) = KEPT.with_borrow(|k| k.iter().find(|k| Rc::as_ptr(k) as usize == data).cloned()) {
        return (!ours.name.is_empty()).then_some(ours);
    }
    let (text, gutter) = theme::MENU.with_borrow(|m| m.get(data).cloned()).filter(|m| !m.0.is_empty())?;
    let (name, key) = text.split_once('\t').unwrap_or((&text, ""));
    let row = [Row { name: name.into(), key: key.into(), check: gutter.then_some(false), ..Row::default() }];
    Some(Kept::new(&row[0], gutter, menu_draw::width(&row)))
}

fn popup(rows: &[Row], narrowest: i32) -> HMENU {
    let m = unsafe { CreatePopupMenu() };
    let (gutter, width) = (rows.iter().any(|r| r.check.is_some()), menu_draw::width(rows).max(narrowest));
    for row in rows {
        let (line, kept) = (row.name.is_empty(), Kept::new(row, gutter, width));
        let mut it: MENUITEMINFOW = unsafe { std::mem::zeroed() };
        it.cbSize = size_of::<MENUITEMINFOW>() as u32;
        it.fMask = MIIM_FTYPE | MIIM_ID | MIIM_DATA | MIIM_STATE | if line { 0 } else { MIIM_STRING };
        it.fType = MFT_OWNERDRAW | if line { MFT_SEPARATOR } else { 0 };
        it.fState = if row.grey { MFS_GRAYED } else { 0 } | if row.check == Some(true) { MFS_CHECKED } else { 0 };
        (it.wID, it.dwItemData, it.dwTypeData) = (row.id as u32, Rc::as_ptr(&kept) as usize, kept.words.cast_mut());
        if kept.sub {
            (it.fMask, it.hSubMenu) = (it.fMask | MIIM_SUBMENU, popup(&row.rows, 0));
        }
        unsafe { InsertMenuItemW(m, u32::MAX, 1, &it) };
        KEPT.with_borrow_mut(|k| k.push(kept));
    }
    m
}

/// Opens the rows at a point of the screen, but not over `apart`: the command picked, or 0.
pub fn track(rows: &[Row], (x, y): (i32, i32), flags: u32, narrowest: i32, apart: RECT) -> usize {
    let before = KEPT.with_borrow(Vec::len);
    let m = popup(rows, narrowest);
    FIRST.set(m as isize);
    let apart = TPMPARAMS { cbSize: size_of::<TPMPARAMS>() as u32, rcExclude: apart };
    let id = unsafe { TrackPopupMenuEx(m, TPM_RETURNCMD | flags, x, y, main_h(), &apart) };
    unsafe { DestroyMenu(m) };
    KEPT.with_borrow_mut(|k| k.truncate(before));
    id as usize
}

fn item(m: HMENU, i: i32) -> Option<MENUITEMINFOW> {
    let mut it: MENUITEMINFOW = unsafe { std::mem::zeroed() };
    (it.cbSize, it.fMask) = (size_of::<MENUITEMINFOW>() as u32, MIIM_FTYPE | MIIM_DATA | MIIM_STATE);
    (unsafe { GetMenuItemInfoW(m, i as u32, 1, &mut it) } != 0).then_some(it)
}

/// WM_MENUCHAR: the row that begins with `c`; with several, the next one below the highlighted.
pub fn by_letter(m: HMENU, c: char) -> LRESULT {
    let n = unsafe { GetMenuItemCount(m) }.max(0);
    let begins = |it: &MENUITEMINFOW| it.fState & MFS_GRAYED == 0 && kept(it.dwItemData).is_some_and(|k| k.name.chars().next().is_some_and(|first| same(first, c)));
    let hits: Vec<i32> = (0..n).filter(|&i| item(m, i).is_some_and(|it| begins(&it))).collect();
    let now = (0..n).find(|&i| item(m, i).is_some_and(|it| it.fState & MFS_HILITE != 0)).unwrap_or(-1);
    match hits[..] {
        [] => 0, // Windows' own answer: a sound
        [one] => one as isize | (MNC_EXECUTE as isize) << 16,
        _ => *hits.iter().find(|&&i| i > now).unwrap_or(&hits[0]) as isize | (MNC_SELECT as isize) << 16,
    }
}

pub fn same(a: char, b: char) -> bool {
    a.to_lowercase().eq(b.to_lowercase())
}

/// WH_CBT of this thread: the window of a popup menu is met before anything of it is drawn.
pub unsafe extern "system" fn born(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == HCBT_CREATEWND as i32 && GetClassLongW(wp as HWND, GCW_ATOM) == 0x8000 {
            SetWindowSubclass(wp as HWND, Some(frame), 65, 0);
        }
        CallNextHookEx(null_mut(), code, wp, lp)
    }
}

/// Subclass 65 of a popup menu's window: once Windows has drawn its frame, ours covers it.
unsafe extern "system" fn frame(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if msg == WM_ERASEBKGND && owner_drawn(h) {
        let (right, bottom) = client(h);
        draw::fill(wp as HDC, &RECT { left: 0, top: 0, right, bottom }, look().menu.back);
        return 1;
    }
    let done = unsafe { DefSubclassProc(h, msg, wp, lp) };
    match msg {
        WM_NCPAINT if owner_drawn(h) => unsafe {
            let dc = GetWindowDC(h);
            edge(h, dc);
            ReleaseDC(h, dc);
        },
        WM_PRINT if lp as i32 & PRF_NONCLIENT != 0 && owner_drawn(h) => edge(h, wp as HDC), // while it fades in
        _ => {}
    }
    done
}

fn menu(h: HWND) -> HMENU {
    send(h, 0x1E1 /* MN_GETHMENU */, 0, 0) as HMENU
}

/// The window menu and those of a file dialog are Windows' own.
fn owner_drawn(h: HWND) -> bool {
    item(menu(h), 0).is_some_and(|it| it.fType & MFT_OWNERDRAW != 0)
}

fn edge(h: HWND, dc: HDC) {
    let k = look();
    let round: u32 = if style::style().square() { 1 } else { 2 };
    unsafe {
        for (attribute, value) in [(33, round), (34, k.menu.edge)] {
            DwmSetWindowAttribute(h, attribute, (&raw const value).cast(), 4); // the corners and the line round them; Windows 10 has neither
        }
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(h, &mut r);
        let (cx, cy) = (r.right - r.left, r.bottom - r.top);
        for i in 0..(cx - client(h).0) / 2 {
            let brush = CreateSolidBrush(if i == 0 { k.menu.edge } else { k.menu.back });
            FrameRect(dc, &RECT { left: i, top: i, right: cx - i, bottom: cy - i }, brush);
            DeleteObject(brush);
        }
        // the lines between groups go from edge to edge, but not in a menu that scrolls: there they move and this strip does not
        let m = menu(h);
        let place = |i: i32| {
            let mut at: RECT = std::mem::zeroed();
            GetMenuItemRect(null_mut(), m, i as u32, &mut at);
            at
        };
        let last = GetMenuItemCount(m) - 1;
        let lines = if place(last).bottom <= r.bottom { last } else { 0 };
        for i in (0..lines).filter(|&i| item(m, i).is_some_and(|it| it.fType & MFT_SEPARATOR != 0)) {
            let y = place(i).top - r.top + px(1);
            draw::fill(dc, &RECT { left: 1, top: y, right: cx - 1, bottom: y + 1 }, k.menu.line);
        }
    }
}

#[test]
fn a_letter_picks_its_row_and_goes_round_among_several() {
    let rows = [("Aç", false), ("", false), ("Kes", true), ("Kaydet", false), ("Kapat", false)];
    let m = popup(&rows.map(|(name, grey)| Row { id: 1, name: name.into(), grey, ..Row::default() }), 0);
    let answer = |c| (by_letter(m, c) as u32 & 0xFFFF, by_letter(m, c) as u32 >> 16);
    assert_eq!(answer('a'), (0, MNC_EXECUTE));
    assert_eq!(answer('K'), (3, MNC_SELECT), "not the grey one");
    let mut it = item(m, 3).unwrap();
    (it.fMask, it.fState) = (MIIM_STATE, MFS_HILITE);
    unsafe { SetMenuItemInfoW(m, 3, 1, &it) };
    assert_eq!(answer('k'), (4, MNC_SELECT));
    assert_eq!(answer('x'), (0, 0));
    unsafe { DestroyMenu(m) };
}
