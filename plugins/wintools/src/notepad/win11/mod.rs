//! Notepad in the look of the Windows 11 Notepad: where everything stands, who paints it, and a subclass of the main window that is
//! asked before Notepad's own procedure. `git grep win11` finds the lines outside this folder that lead here.
mod commands;
mod frame;
mod look;
mod menu_bar;
mod menu_draw;
mod menu_popup;
mod menus;
mod names;
mod options;
mod page_setup;
mod recent;
mod status;
mod strip;
mod tab_menu;
mod tab_proc;

pub use options::own_style;
pub(super) use commands::{command, keys};
pub(super) use names::spoken;
pub(super) use page_setup::{PRINTER, area};
pub(super) use recent::opened;
pub(super) use strip::follow;
pub(super) use tab_proc::close_pressed;

use super::{format, state::*};
use crate::{anim, draw, gui::*, player::gdip, theme};
use look::{font, glyph, look};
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
        WM_COMMAND if lp != 0 && matches!(wp, PREVIOUS | NEXT) => {
            strip::turn(wp == PREVIOUS);
            return 0;
        }
        WM_SYSCOMMAND if wp & 0xFFF0 == SC_KEYMENU as usize && menu_bar::key(lp) => return 0,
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
            if c.dwDrawStage == CDDS_PREPAINT && paint_button(c) {
                return CDRF_SKIPDEFAULT as LRESULT;
            }
        }
        _ => {}
    }
    let done = unsafe { DefSubclassProc(h, msg, wp, lp) };
    if msg == style::msg() {
        style::menus();
        names::restyle();
    } else if matches!(msg, WM_SYSCOLORCHANGE | WM_THEMECHANGED) {
        // a contrast theme came or went
        for d in DOCS.with_borrow(Clone::clone) {
            theme::colour(d.edit as HWND);
        }
        unsafe { RedrawWindow(h, std::ptr::null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN) };
    }
    done
}

/// Where the text begins: under the menu row, its line and 6 of the page.
fn text_top() -> i32 {
    px(STRIP) + px(ROW) + 1 + px(6)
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
    for d in &docs {
        place(d.edit as HWND, 0, text_top(), cx, cy - text_top() - status::height());
    }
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
    let line = r.top + px(ROW);
    draw::fill(dc, &RECT { bottom: line, ..r }, k.layer);
    draw::fill(dc, &RECT { top: line, bottom: line + 1, ..r }, k.hairline);
    draw::fill(dc, &RECT { top: line + 1, ..r }, k.page);
}

/// Paints the tabs, the "+" and the arrows beside them, the three menus' buttons and the gear; false for any other control.
fn paint_button(c: &NMCUSTOMDRAW) -> bool {
    let (h, id) = (c.hdr.hwndFrom, c.hdr.idFrom);
    let icon = match id {
        PLUS => Some(("\u{E710}", 12)),
        PREVIOUS => Some(("\u{EDD9}", 8)),
        NEXT => Some(("\u{EDDA}", 8)),
        GEAR => Some(("\u{E713}", 16)),
        _ if (MENUS..MENUS + 3).contains(&id) => None,
        _ => return strip::paint_tab(c),
    };
    let k = look();
    let arrow = matches!(id, PREVIOUS | NEXT);
    let (back, (hover, pressed)) = if id == PLUS || arrow { (k.strip, k.strip_button) } else { (k.layer, k.layer_button) };
    let (over, down) = (c.uItemState & CDIS_HOT != 0, c.uItemState & CDIS_SELECTED != 0);
    let level = anim::hover(h, over);
    let face = if down { pressed } else { anim::mix(back, hover, level) };
    let keyboard = CDIS_FOCUS | CDIS_SHOWKEYBOARDCUES;
    draw::buffered(c.hdc, c.rc, |dc, r| {
        draw::fill(dc, &r, back);
        if c.uItemState & keyboard == keyboard {
            gdip::round_fill(dc, r, k.text, px(8));
            gdip::round_fill(dc, RECT { left: r.left + 2, top: r.top + 2, right: r.right - 2, bottom: r.bottom - 2 }, face, px(8) - 4);
        } else {
            gdip::round_fill(dc, r, face, px(8));
        }
        let ink = k.hot_text.filter(|_| over || down).unwrap_or(if arrow { k.strip_dim } else { k.text });
        let ink = if c.uItemState & CDIS_DISABLED != 0 { anim::mix(back, ink, 0.55) } else { ink };
        match icon {
            Some((g, dip)) => glyph(dc, g, r, ink, dip),
            None => draw::text(dc, &text(h), r, ink, &font(14, 400), DT_CENTER | DT_SINGLELINE | DT_VCENTER),
        }
    });
    true
}
