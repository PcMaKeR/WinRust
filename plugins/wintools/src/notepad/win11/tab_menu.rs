//! The right-click menu of a tab. It acts on that tab by its window: others may go or move while the menu is open.
use super::super::{actions::{WM_CLOSE_TAB, command}, state::*, tabs::close_tab};
use super::tab_proc::index;
use crate::{draw, gui::*, theme};
use std::cell::Cell;
use winrust_common::t;

const CLOSE: usize = 10;
const OTHERS: usize = 30628;
const RIGHT: usize = 30629;

thread_local!(static OWN: Cell<usize> = const { Cell::new(0) }); // the first of the two labels the hidden menu does not have

/// `lp`: the screen point, or -1 from the keyboard.
pub fn open(tab: HWND, lp: LPARAM) {
    let Some(i) = index(tab) else { return };
    let n = DOCS.with_borrow(Vec::len);
    let (mut at, mut r) = (draw::point(lp), unsafe { std::mem::zeroed::<RECT>() });
    if lp as i32 == -1 {
        unsafe { GetWindowRect(tab, &mut r) };
        at = (r.left, r.bottom);
    }
    match track(&[(1, false), (0, false), (CLOSE, false), (OTHERS, n == 1), (RIGHT, i + 1 == n), (0, false), (29, false)], at) {
        0 => {}
        CLOSE => unsafe { PostMessageW(main_h(), WM_CLOSE_TAB, tab as usize, 0); }, // not from inside its own procedure
        OTHERS => close_each(tab, |_, _| true),
        RIGHT => close_each(tab, |i, at| i > at),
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

fn track(rows: &[(usize, bool)], (x, y): (i32, i32)) -> usize {
    if OWN.get() == 0 {
        OWN.set(theme::add_menu_label(t!("Закрыть другие вкладки", "Close other tabs", ar: "إغلاق علامات التبويب الأخرى", ja: "他のタブを閉じる", pt: "Fechar outras guias", zh: "关闭其他标签页", cs: "Zavřít ostatní karty", ko: "다른 탭 닫기", tw: "關閉其他索引標籤", uk: "Закрити інші вкладки", es: "Cerrar otras pestañas", fr: "Fermer les autres onglets", de: "Andere Tabs schließen", tr: "Diğer sekmeleri kapat", pl: "Zamknij inne karty")));
        theme::add_menu_label(t!("Закрыть вкладки справа", "Close tabs to the right", ar: "إغلاق علامات التبويب على اليمين", ja: "右側のタブを閉じる", pt: "Fechar guias à direita", zh: "关闭右侧标签页", cs: "Zavřít karty vpravo", ko: "오른쪽 탭 닫기", tw: "關閉右側索引標籤", uk: "Закрити вкладки праворуч", es: "Cerrar pestañas a la derecha", fr: "Fermer les onglets à droite", de: "Tabs rechts schließen", tr: "Sağdaki sekmeleri kapat", pl: "Zamknij karty po prawej"));
    }
    unsafe {
        let m = CreatePopupMenu();
        for &(id, grey) in rows {
            let label = match id {
                0 => usize::MAX, // no such label: theme draws a line
                OTHERS | RIGHT => OWN.get() + id - OTHERS,
                _ => super::names::row(id).unwrap_or(usize::MAX),
            };
            AppendMenuW(m, MF_OWNERDRAW | if id == 0 { MF_SEPARATOR } else if grey { MF_GRAYED } else { 0 }, id, label as *const u16);
        }
        theme::menu_bg(m);
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, 0, main_h(), std::ptr::null());
        DestroyMenu(m);
        id as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notepad::{actions, tabs::new_tab};

    #[test]
    fn closing_several_tabs_keeps_the_clicked_one_and_stops_at_one_that_stays() {
        unsafe { windows_sys::Win32::System::LibraryLoader::LoadLibraryW(w("Msftedit.dll").as_ptr()) };
        let h = window("wr-tab-menu-test", "", 860, 600, actions::proc, MAIN, 0);
        let left = || DOCS.with_borrow(|d| d.iter().map(|d| d.tab as HWND).collect::<Vec<_>>());
        (0..5).for_each(|_| new_tab());
        let all = left();
        close_each(all[2], |i, at| i > at);
        assert_eq!((left(), CUR.get()), (all[..3].to_vec(), 2), "those to the right");
        crate::notepad::tabs::switch(2);
        send(edit(), EM_SETMODIFY, 1, 0);
        close_each(all[1], |_, _| true); // the question is answered with "Cancel"
        assert_eq!((left(), CUR.get()), (all[1..3].to_vec(), 1), "the unsaved one is still there, in front");
        send(edit(), EM_SETMODIFY, 0, 0);
        close_each(all[1], |_, _| true);
        assert_eq!((left(), CUR.get()), (vec![all[1]], 0));
        unsafe {
            DestroyWindow(h);
            DestroyMenu(BAR.get() as HMENU);
        }
    }
}
