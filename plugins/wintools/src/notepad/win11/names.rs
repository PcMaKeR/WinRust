//! What a tab is called: on the tab, for a screen reader, and in the tip that opens when the pointer rests on it.
use super::PLUS;
use super::super::{place, state::*};
use crate::{gui::*, theme};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use winrust_common::t;

const READ: i32 = 128; // in UTF-16 units: how far into the text the first line is looked for
const SHOWN: usize = 40; // letters of it: a tab has room for no more

thread_local! {
    static TIP: Cell<isize> = const { Cell::new(0) };
    static TOLD: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) }; // the tip keeps only a pointer to its text
}

/// The first line with something in it. Reading stops anywhere, so half a letter at the end is dropped.
fn first_line(text: &[u16]) -> Option<String> {
    let text: String = char::decode_utf16(text.iter().copied()).filter_map(Result::ok).collect();
    let line = text.split(['\r', '\n', '\u{B}', '\u{C}', '\u{2028}', '\u{2029}']).map(str::trim).find(|l| !l.is_empty())?;
    Some(line.chars().take(SHOWN).map(|c| if c.is_control() { ' ' } else { c }).collect())
}

/// A tab without a file is called by its text. Only here: the window's title goes to the taskbar and a print job's to its queue.
pub fn title(d: &Doc) -> String {
    let mut line = None;
    if d.path.is_none() {
        place::read(d.edit as HWND, READ, |_, part| {
            line = first_line(part);
            false
        });
    }
    line.unwrap_or_else(|| name(d))
}

/// The tab's window text, which a screen reader says: the mark of unsaved text in words.
pub fn spoken(d: &Doc) -> String {
    let title = title(d);
    if !modified(d.edit as HWND) {
        return title;
    }
    format!("{title}, {}", t!("Изменён", "Modified", ar: "تم التعديل", ja: "変更あり", pt: "Modificado", zh: "已修改", cs: "Změněno", ko: "수정됨", tw: "已修改", uk: "Змінено", es: "Modificado", fr: "Modifié", de: "Geändert", tr: "Değiştirildi", pl: "Zmieniono"))
}

/// Where `theme::MENU` has the label of a command of the hidden menu.
pub fn row(id: usize) -> Option<usize> {
    let mut it: MENUITEMINFOW = unsafe { std::mem::zeroed() };
    (it.cbSize, it.fMask) = (size_of::<MENUITEMINFOW>() as u32, MIIM_DATA);
    (unsafe { GetMenuItemInfoW(BAR.get() as HMENU, id as u32, 0, &mut it) } != 0).then_some(it.dwItemData)
}

/// A command's name and key, as the hidden menu has them.
pub fn label(id: usize) -> Option<(String, String)> {
    let row = row(id)?;
    let text = theme::MENU.with_borrow(|m| m.get(row).map(|m| m.0.clone()))?;
    let (name, key) = text.split_once('\t').unwrap_or((&text, ""));
    Some((name.trim_end_matches('…').into(), key.into()))
}

/// The one tip of the window; it takes the light or dark of the style.
pub fn make_tip(h: HWND) {
    let style = WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX;
    let tip = unsafe { CreateWindowExW(0, TOOLTIPS_CLASSW, std::ptr::null(), style, 0, 0, 0, 0, h, std::ptr::null_mut(), GetModuleHandleW(std::ptr::null()), std::ptr::null()) };
    TIP.set(tip as isize);
    restyle();
}

pub fn restyle() {
    theme::child(TIP.get() as HWND);
}

/// `control` gets a tip, or none any more. Its text is asked for each time (-1, LPSTR_TEXTCALLBACK).
pub fn tip(control: HWND, on: bool) {
    let mut t: TTTOOLINFOW = unsafe { std::mem::zeroed() };
    (t.cbSize, t.uFlags, t.hwnd, t.uId, t.lpszText) = (size_of::<TTTOOLINFOW>() as u32, TTF_IDISHWND | TTF_SUBCLASS, main_h(), control as usize, -1isize as *mut u16);
    send(TIP.get() as HWND, if on { TTM_ADDTOOLW } else { TTM_DELTOOLW }, 0, &t as *const _ as isize);
}

/// TTN_GETDISPINFOW: a tab tells its file's whole path, a button what it does and the key that does it too.
pub fn tell(lp: LPARAM) {
    let info = unsafe { &mut *(lp as *mut NMTTDISPINFOW) };
    let control = info.hdr.idFrom as HWND;
    let told = match DOCS.with_borrow(|d| d.iter().find(|d| d.tab == control as isize).cloned()) {
        Some(d) => d.path.as_ref().map_or_else(|| title(&d), |p| p.display().to_string()),
        None if unsafe { GetDlgCtrlID(control) } == PLUS as i32 => label(1).map_or(String::new(), |(name, key)| format!("{name} ({key})")),
        None => text(control),
    };
    TOLD.with_borrow_mut(|t| {
        *t = w(&told);
        info.lpszText = t.as_mut_ptr();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notepad::{actions, tabs::new_tab};

    #[test]
    fn a_text_is_called_by_its_first_line() {
        let line = |s: &str| first_line(&s.encode_utf16().collect::<Vec<_>>());
        assert_eq!(line("Pazartesi 10:00\rBütçe"), Some("Pazartesi 10:00".into()));
        assert_eq!(line("\r\r  \t\r  ikinci\tsatır  \r"), Some("ikinci satır".into()));
        assert_eq!([line(""), line(" \r\n\u{B} ")], [None, None]);
        assert_eq!(line(&"ş".repeat(90)), Some("ş".repeat(40)));
        let cut: Vec<u16> = "a🙂".encode_utf16().take(2).collect();
        assert_eq!(first_line(&cut), Some("a".into()));
        assert_eq!(line(&"🙂".repeat(50)), Some("🙂".repeat(40)));
    }

    #[test]
    fn a_tab_says_its_name_and_whether_it_is_saved() {
        unsafe { windows_sys::Win32::System::LibraryLoader::LoadLibraryW(w("Msftedit.dll").as_ptr()) };
        let h = window("wr-names-test", "", 860, 600, actions::proc, MAIN, 0);
        new_tab();
        let said = || text(doc().tab as HWND);
        assert_eq!(said(), "Без имени");
        set_text(edit(), "\r\nпервая строка\r\nвторая");
        send(edit(), EM_SETMODIFY, 1, 0);
        titles();
        assert_eq!((said().as_str(), text(h).as_str()), ("первая строка, Изменён", "*Без имени — Блокнот"));
        DOCS.with_borrow_mut(|d| d[0].path = Some(r"C:\папка\заметки.txt".into()));
        send(edit(), EM_SETMODIFY, 0, 0);
        titles();
        assert_eq!(said(), "заметки.txt");
        let told = |control: isize| {
            let mut n: NMTTDISPINFOW = unsafe { std::mem::zeroed() };
            (n.hdr.idFrom, n.hdr.code) = (control as usize, TTN_GETDISPINFOW);
            send(h, WM_NOTIFY, 0, &mut n as *mut _ as isize);
            TOLD.with_borrow(|t| from_w(t))
        };
        assert_eq!(told(doc().tab), r"C:\папка\заметки.txt");
        assert_eq!(told(unsafe { GetDlgItem(h, PLUS as i32) } as isize), "Новая вкладка (Ctrl+N)");
        unsafe {
            DestroyWindow(h);
            DestroyMenu(BAR.get() as HMENU);
        }
    }
}
