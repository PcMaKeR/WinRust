//! Notepad in the look of the Windows 11 Notepad: where everything stands, who paints it, and a subclass of the main window that is
//! asked before Notepad's own procedure. `git grep win11` finds the lines outside this folder that lead here.
mod button;
mod commands;
mod find_card;
#[cfg(test)]
mod find_tests;
mod find_view;
mod frame;
mod handover;
mod keep;
#[cfg(test)]
mod keep_tests;
mod look;
mod menu_bar;
mod menu_draw;
mod menu_popup;
mod menus;
mod names;
mod options;
mod page_setup;
mod prompts;
mod recent;
mod replace;
mod status;
mod strip;
mod tab_menu;
mod tab_proc;
#[cfg(test)]
mod whole;

pub use options::own_style;
pub(super) use commands::{command, keys};
pub(super) use find_card::{focus_text, open as find_card};
pub(super) use handover::{CLOSING, notepads, to_running};
pub(super) use keep::{clear, clear_all, close_waited, given_away, saves_in, take_left};
#[cfg(test)]
pub(super) use whole::messages;
pub(super) use names::spoken;
pub(super) use options::wraps;
pub(super) use page_setup::{PRINTER, area};
pub(super) use prompts::ask_save;
pub(super) use recent::opened;
pub(super) use replace::found;
pub(super) use strip::follow;
pub(super) use tab_proc::close_pressed;

use super::{format, state::*};
use crate::{draw, gui::*, player::gdip, theme};
use look::{font, look};
use strip::{NEXT, PREVIOUS};
use windows_sys::Win32::{Graphics::Gdi::*, System::Threading::GetCurrentThreadId, UI::Shell::{DefSubclassProc, SetWindowSubclass}};
use winrust_common::{Lang, lang, style, t};

const GEAR: usize = 30600;
const PLUS: usize = 90;

/// The end of WM_CREATE: the theme's subclass is there already, so ours is asked first.
pub(super) fn attach(h: HWND) {
    gdip::start();
    options::load();
    theme::PAGE.set(Some(look::page));
    style::menus();
    names::make_tip(h);
    let buttons = [
        (GEAR, t!("Параметры", "Settings", ar: "الإعدادات", ja: "設定", pt: "Configurações", zh: "设置", cs: "Nastavení", ko: "설정", tw: "設定", uk: "Параметри", es: "Configuración", fr: "Paramètres", de: "Einstellungen", tr: "Ayarlar", pl: "Ustawienia")),
        (PREVIOUS, t!("Предыдущие вкладки", "Previous tabs", ar: "علامات التبويب السابقة", ja: "前のタブ", pt: "Guias anteriores", zh: "前面的标签页", cs: "Předchozí karty", ko: "이전 탭", tw: "前面的索引標籤", uk: "Попередні вкладки", es: "Pestañas anteriores", fr: "Onglets précédents", de: "Vorherige Tabs", tr: "Önceki sekmeler", pl: "Poprzednie karty")),
        (NEXT, t!("Следующие вкладки", "Next tabs", ar: "علامات التبويب التالية", ja: "次のタブ", pt: "Próximas guias", zh: "后面的标签页", cs: "Další karty", ko: "다음 탭", tw: "後面的索引標籤", uk: "Наступні вкладки", es: "Pestañas siguientes", fr: "Onglets suivants", de: "Nächste Tabs", tr: "Sonraki sekmeler", pl: "Następne karty")),
    ];
    for (id, name) in buttons {
        names::tip(ctl(h, "BUTTON", name, BS_PUSHBUTTON as u32, 0, id), true);
    }
    let plus = unsafe { GetDlgItem(h, PLUS as i32) };
    names::tip(plus, true);
    if let Some((name, _)) = names::label(1) {
        set_text(plus, &name); // a screen reader would say "plus"
    }
    if lang!() == Lang::Tr {
        set_text(unsafe { GetDlgItem(h, MENUS as i32 + 1) }, "Düzenle"); // upstream has "Düzen"
    }
    theme::MENU.with_borrow_mut(|m| m.iter_mut().for_each(|m| m.1 = false)); // no column for marks in the menu of the text
    unsafe {
        for id in menu_bar::BUTTONS {
            SetWindowSubclass(GetDlgItem(h, id as i32), Some(menu_bar::button_proc), 63, id);
        }
        for id in [PLUS, PREVIOUS, NEXT] {
            SetWindowSubclass(GetDlgItem(h, id as i32), Some(tab_proc::let_go), 66, 0);
        }
        // these two end with the thread
        SetWindowsHookExW(WH_CBT, Some(menu_popup::born), std::ptr::null_mut(), GetCurrentThreadId());
        SetWindowsHookExW(WH_MSGFILTER, Some(menu_bar::filter), std::ptr::null_mut(), GetCurrentThreadId());
        SetWindowSubclass(h, Some(proc), 60, 0);
        // the title bar goes now: Windows asks for the client area again
        SetWindowPos(h, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

pub(super) fn tab_made(tab: HWND, edit: HWND) {
    unsafe {
        SetWindowSubclass(tab, Some(tab_proc::tab_proc), 61, 0);
        SetWindowSubclass(tab, Some(tab_proc::let_go), 66, 0);
        SetWindowSubclass(edit, Some(menu_bar::text_proc), 64, 0);
    }
    names::tip(tab, true);
    theme::child(edit);
}

/// Opens the menu of one of the row's three buttons.
pub(super) fn drop_menu(i: usize) {
    menu_bar::open(MENUS + i, false);
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if let Some(done) = unsafe { frame::message(h, msg, wp, lp) } {
        return done;
    }
    match msg {
        WM_ERASEBKGND => return 1, // WM_PAINT covers it all
        WM_LBUTTONDOWN if status::on_place(h, draw::point(lp)) => return send(h, WM_COMMAND, 26, 0),
        // under a modal box nothing may switch tabs or start a command
        WM_COMMAND | WM_SYSCOMMAND if unsafe { IsWindowEnabled(h) } == 0 => {}
        WM_COMMAND if lp == 0 && matches!(wp, 8 | 12 | 27) && find_card::keeps(wp) => return 0,
        WM_COMMAND if lp != 0 && matches!(wp, PREVIOUS | NEXT) => {
            strip::turn(wp == PREVIOUS);
            return 0;
        }
        WM_SYSCOMMAND if wp & 0xFFF0 == SC_KEYMENU as usize && menu_bar::key(lp) => return 0,
        WM_ACTIVATE if wp & 0xFFFF == 0 => find_card::leave(),
        WM_SETFOCUS if find_card::come_back() => return 0,
        WM_COPYDATA => {
            if let Some(answer) = handover::asked(lp) {
                return answer;
            }
        }
        handover::OPEN => {
            handover::open_waiting();
            return 0;
        }
        keep::TAKE => return keep::take(wp, lp),
        WM_DESTROY => keep::over(),
        WM_ENABLE if wp != 0 => handover::again(),
        WM_EXITMENULOOP | WM_EXITSIZEMOVE => handover::again(),
        WM_TIMER if wp == status::OVER => {
            status::hush();
            return 0;
        }
        WM_CTLCOLORSTATIC => {
            let k = look();
            return colours(wp as HDC, k.text, k.layer);
        }
        WM_MENUSELECT => menu_bar::selected(wp, lp),
        WM_MENUCHAR if (wp >> 16) as u32 & MF_SYSMENU == 0 => return menu_popup::by_letter(lp as HMENU, char::from_u32(wp as u32 & 0xFFFF).unwrap_or('\0')),
        WM_MEASUREITEM if unsafe { (*(lp as *const MEASUREITEMSTRUCT)).CtlType } == ODT_MENU => {
            menu_draw::measure(unsafe { &mut *(lp as *mut MEASUREITEMSTRUCT) });
            return 1;
        }
        WM_DRAWITEM if unsafe { (*(lp as *const DRAWITEMSTRUCT)).CtlType } == ODT_MENU => {
            menu_draw::draw(unsafe { &*(lp as *const DRAWITEMSTRUCT) });
            return 1;
        }
        WM_NOTIFY if unsafe { (*(lp as *const NMHDR)).code } == TTN_GETDISPINFOW => {
            names::tell(lp);
            return 0;
        }
        WM_NOTIFY if unsafe { (*(lp as *const NMHDR)).code } == NM_CUSTOMDRAW => {
            let c = unsafe { &*(lp as *const NMCUSTOMDRAW) };
            if c.dwDrawStage == CDDS_PREPAINT && button::paint(c) {
                return CDRF_SKIPDEFAULT as LRESULT;
            }
        }
        _ => {}
    }
    let done = unsafe { DefSubclassProc(h, msg, wp, lp) };
    if msg == style::msg() {
        style::menus();
        names::restyle();
        find_view::restyle();
        layout(); // words may be wider in the font of this style
    } else if matches!(msg, WM_SYSCOLORCHANGE | WM_THEMECHANGED) {
        // a contrast theme came or went
        for d in DOCS.with_borrow(Clone::clone) {
            theme::colour(d.edit as HWND);
        }
        unsafe { RedrawWindow(h, std::ptr::null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN) };
    }
    done
}

/// Whether a control of ours is there and switched on, be the window itself in sight or not.
fn shown(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_STYLE) as u32 & WS_VISIBLE != 0 }
}

/// The text with one letter for each line end.
fn plain(edit: HWND) -> String {
    text(edit).replace("\r\n", "\n").replace('\r', "\n")
}

/// The answer to a WM_CTLCOLOR*: the ink and what is behind it.
fn colours(dc: HDC, ink: u32, back: u32) -> LRESULT {
    unsafe {
        SetTextColor(dc, ink);
        SetBkColor(dc, back);
        SetDCBrushColor(dc, back);
        GetStockObject(DC_BRUSH) as LRESULT
    }
}

/// Under the menu row and its line.
fn page_top() -> i32 {
    px(STRIP) + px(ROW) + 1
}

/// Where the text begins: some of the page is above it, with the find card if that is open.
fn text_top() -> i32 {
    page_top() + find_view::room()
}

pub(super) fn layout() {
    let h = main_h();
    let (cx, cy) = client(h);
    if cx == 0 || cy == 0 {
        return; // minimized: the text would wrap at nothing and lose its place
    }
    let docs = DOCS.with_borrow(Clone::clone);
    strip::place_tabs(&docs, Some(CUR.get()), cx);
    let y = px(STRIP) + px(4);
    let mut x = px(4);
    let f = font(14, 400);
    let dc = unsafe { GetDC(h) };
    for i in 0..3 {
        let button = unsafe { GetDlgItem(h, (MENUS + i) as i32) };
        let width = draw::width(dc, &text(button), &f) + 2 * px(10);
        place(button, x, y, width, px(32));
        x += width + px(8);
    }
    unsafe { ReleaseDC(h, dc) };
    place(unsafe { GetDlgItem(h, GEAR as i32) }, cx - px(38), y, px(30), px(32));
    find_view::place_card(cx);
    for d in &docs {
        place(d.edit as HWND, 0, text_top(), cx, cy - text_top() - status::height());
    }
    status::place_message();
    if status::height() == 0 {
        format::SPOT.set(i32::MAX);
    }
    unsafe { InvalidateRect(h, std::ptr::null(), 0) };
}

/// The bands no control covers, each through a buffer of its own and only when it is asked for.
pub(super) fn paint(h: HWND) {
    let (cx, cy) = client(h);
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(h, &mut ps);
        let band = |top: i32, bottom: i32, f: fn(HDC, RECT)| {
            let r = RECT { left: 0, top, right: cx, bottom };
            if RectVisible(dc, &r) != 0 {
                draw::buffered(dc, r, f);
            }
        };
        band(0, px(STRIP), strip::paint);
        band(px(STRIP), text_top(), menu_row);
        band(cy - status::height(), cy, status::paint);
        EndPaint(h, &ps);
    }
}

fn menu_row(dc: HDC, r: RECT) {
    let k = look();
    let line = page_top() - 1;
    draw::fill(dc, &RECT { bottom: line, ..r }, k.layer);
    draw::fill(dc, &RECT { top: line, bottom: line + 1, ..r }, k.hairline);
    draw::fill(dc, &RECT { top: line + 1, ..r }, k.page);
}
