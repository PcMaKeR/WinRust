//! The find card: what to look for, what to put in its place, and their buttons. It has a strip of its own above the text, so it never
//! lies on a match.
use super::super::{moves, state::*};
use super::{colours, find_view::{LENS, boxed, face, field_colour, hint, paint, redraw, restyle}, look::look, menu_bar::{skip, text_proc}, menu_popup::track, menus, names, replace, shown};
use crate::{draw, gui::*, theme};
use std::{cell::Cell, ptr::null_mut};
use windows_sys::Win32::{Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::Shell::SetWindowSubclass};
use winrust_common::{edits, t};

const CARD: usize = 30605;
// what stands on it; two have the numbers of the commands they do, and Esc presses IDCANCEL
pub const WHAT: usize = 100;
pub const WITH: usize = 101;
pub const ONE: usize = 102;
pub const ALL: usize = 103;
pub const DOWN: usize = 7;
pub const UP: usize = 25;
pub const OPTIONS: usize = 104;
pub const CLOSE: usize = IDCANCEL as usize;
pub const EXPAND: usize = 105;
/// In the order Tab takes.
pub const ALL_OF_IT: [usize; 9] = [WHAT, WITH, ONE, ALL, DOWN, UP, OPTIONS, CLOSE, EXPAND];

thread_local!(static LEFT: Cell<(isize, isize)> = const { Cell::new((0, 0)) }); // what had the keyboard when the window lost it, and the text of then

pub fn card() -> HWND {
    unsafe { GetDlgItem(main_h(), CARD as i32) }
}

pub fn on_card(id: usize) -> HWND {
    unsafe { GetDlgItem(card(), id as i32) }
}

/// Whether the keyboard is on the card, and where.
fn focus() -> Option<HWND> {
    let f = unsafe { GetFocus() };
    (unsafe { IsChild(card(), f) } != 0).then_some(f)
}

/// Ctrl+F and Ctrl+H. The words selected in the text go into the field; it keeps what is typed there.
pub fn open(replace: bool) {
    let was = shown(card());
    if card().is_null() {
        make();
    }
    if focus().is_none() {
        let last = FIND.with_borrow(Clone::clone);
        set_text(on_card(WITH), &last.1);
        set_text(on_card(WHAT), &moves::selected_words(edit()).unwrap_or(last.0));
    }
    unsafe { ShowWindow(card(), SW_SHOWNA) };
    expand(replace || was && shown(on_card(WITH)));
    unsafe { SetFocus(on_card(WHAT)) };
    send(on_card(WHAT), EM_SETSEL, 0, -1);
}

fn close() {
    unsafe {
        ShowWindow(card(), SW_HIDE);
        SetFocus(edit());
    }
    layout();
}

/// Made once and then only hidden.
fn make() {
    let class = w("wr-notepad-find");
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(std::ptr::null()), lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    }
    let command = |id| names::label(id).unwrap_or_default().0;
    let h = ctl(main_h(), "wr-notepad-find", &command(6), WS_CLIPCHILDREN, 0, CARD);
    for id in ALL_OF_IT {
        if let Some(name) = [(WHAT, 6), (WITH, 13)].iter().find(|f| f.0 == id).map(|f| command(f.1)) {
            ctl(h, "STATIC", &name, 0, 0, 0); // of no size: a screen reader takes the field's name from it
            let field = ctl(h, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, id);
            theme::child(field);
            unsafe { SetWindowSubclass(field, Some(field_proc), 62, 0) };
            continue;
        }
        let name = match id {
            ONE => command(13),
            ALL => t!("Заменить все", "Replace all", ar: "استبدال الكل", ja: "すべて置換", pt: "Substituir tudo", zh: "全部替换", cs: "Nahradit vše", ko: "모두 바꾸기", tw: "全部取代", uk: "Замінити все", es: "Reemplazar todo", fr: "Remplacer tout", de: "Alle ersetzen", tr: "Tümünü değiştir", pl: "Zamień wszystko").into(),
            OPTIONS => t!("Параметры поиска", "Find options", ar: "خيارات البحث", ja: "検索オプション", pt: "Opções de localização", zh: "查找选项", cs: "Možnosti hledání", ko: "찾기 옵션", tw: "尋找選項", uk: "Параметри пошуку", es: "Opciones de búsqueda", fr: "Options de recherche", de: "Suchoptionen", tr: "Bulma seçenekleri", pl: "Opcje wyszukiwania").into(),
            CLOSE => t!("Закрыть поиск и замену", "Exit Find and Replace", ar: "إنهاء البحث والاستبدال", ja: "検索と置換を終了", pt: "Sair de Localizar e Substituir", zh: "退出查找和替换", cs: "Ukončit hledání a nahrazování", ko: "찾기 및 바꾸기 종료", tw: "結束尋找和取代", uk: "Закрити пошук і заміну", es: "Salir de Buscar y reemplazar", fr: "Quitter Rechercher et remplacer", de: "Suchen und Ersetzen beenden", tr: "Bul ve Değiştir'den çık", pl: "Zamknij Znajdź i zamień").into(),
            EXPAND => String::new(), // `expand` names it
            _ => command(id),
        };
        let button = ctl(h, "BUTTON", &name, WS_TABSTOP | BS_PUSHBUTTON as u32, 0, id);
        if face(id).icon.is_some() {
            names::tip(button, true);
        }
    }
    set_inner(h);
    restyle();
}

/// Shows the row that replaces, or takes it away.
fn expand(on: bool) {
    for id in [WITH, ONE, ALL] {
        unsafe { ShowWindow(on_card(id), if on { SW_SHOWNA } else { SW_HIDE }) };
    }
    let name = if on { t!("Скрыть замену", "Close replace options", ar: "إغلاق خيارات الاستبدال", ja: "置換オプションを閉じる", pt: "Fechar opções de substituição", zh: "关闭替换选项", cs: "Skrýt možnosti nahrazení", ko: "바꾸기 옵션 닫기", tw: "關閉取代選項", uk: "Сховати заміну", es: "Cerrar opciones de reemplazo", fr: "Fermer les options de remplacement", de: "Ersetzungsoptionen schließen", tr: "Değiştirme seçeneklerini kapat", pl: "Zamknij opcje zamiany") } else { t!("Показать замену", "Open replace options", ar: "فتح خيارات الاستبدال", ja: "置換オプションを開く", pt: "Abrir opções de substituição", zh: "打开替换选项", cs: "Zobrazit možnosti nahrazení", ko: "바꾸기 옵션 열기", tw: "開啟取代選項", uk: "Показати заміну", es: "Abrir opciones de reemplazo", fr: "Ouvrir les options de remplacement", de: "Ersetzungsoptionen öffnen", tr: "Değiştirme seçeneklerini aç", pl: "Otwórz opcje zamiany") };
    set_text(on_card(EXPAND), name);
    layout();
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // a field reaches as far as its box
    let at = |p: (i32, i32)| [WHAT, WITH].into_iter().find(|&id| shown(on_card(id)) && draw::inside(&boxed(id), p));
    match msg {
        WM_PAINT => paint(h),
        WM_ERASEBKGND => return 1,
        WM_NOTIFY if unsafe { (*(lp as *const NMHDR)).code } == NM_CUSTOMDRAW => {
            let c = unsafe { &*(lp as *const NMCUSTOMDRAW) };
            if c.dwDrawStage == CDDS_PREPAINT {
                face(c.hdr.idFrom).paint(c);
                return CDRF_SKIPDEFAULT as LRESULT;
            }
        }
        WM_CTLCOLOREDIT => return colours(wp as HDC, look().text, field_colour(lp as HWND)),
        WM_COMMAND => command(wp & 0xFFFF, (wp >> 16) as u32),
        WM_SETCURSOR if wp == h as usize => unsafe {
            let mut p: POINT = std::mem::zeroed();
            GetCursorPos(&mut p);
            ScreenToClient(h, &mut p);
            SetCursor(LoadCursorW(null_mut(), if at((p.x, p.y)).is_some() { IDC_IBEAM } else { IDC_ARROW }));
            return 1;
        },
        WM_LBUTTONDOWN => {
            let (x, y) = draw::point(lp);
            match at((x, y)) {
                Some(WHAT) if x >= boxed(WHAT).right - px(LENS) => press(DOWN),
                Some(id) => {
                    let mut p = POINT { x, y };
                    unsafe { MapWindowPoints(h, on_card(id), &mut p, 1) };
                    let y = p.y.clamp(0, client(on_card(id)).1 - 1);
                    send(on_card(id), msg, wp, (y << 16 | p.x & 0xFFFF) as isize);
                }
                None => {}
            }
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

fn command(id: usize, code: u32) {
    match code {
        EN_CHANGE => {
            let words = text(on_card(id));
            if words.is_empty() {
                unsafe { InvalidateRect(on_card(id), std::ptr::null(), 1) }; // its hint comes
            }
            FIND.with_borrow_mut(|f| if id == WHAT { f.0 = words } else { f.1 = words });
        }
        EN_SETFOCUS | EN_KILLFOCUS => redraw(),
        BN_CLICKED if id == IDOK as usize => match focus().map(|f| unsafe { GetDlgCtrlID(f) } as usize) {
            Some(WHAT) => press(if unsafe { GetKeyState(VK_SHIFT as i32) } < 0 { UP } else { DOWN }),
            Some(WITH) => press(ONE),
            Some(button) => press(button),
            None => {}
        },
        BN_CLICKED => press(id),
        _ => {}
    }
}

fn press(button: usize) {
    match button {
        DOWN | UP => moves::search(button == UP),
        ONE => replace::one(),
        ALL => replace::all(),
        OPTIONS => options(),
        CLOSE => close(),
        EXPAND => expand(!shown(on_card(WITH))),
        _ => {}
    }
}

fn options() {
    let (button, mut r) = (on_card(OPTIONS), unsafe { std::mem::zeroed::<RECT>() });
    unsafe { GetWindowRect(button, &mut r) };
    send(button, BM_SETSTATE, 1, 0);
    let picked = track(&menus::rows(menus::FIND_OPTIONS), (r.right, r.bottom), TPM_RIGHTALIGN | TPM_VERTICAL, px(196), r);
    send(button, BM_SETSTATE, 0, 0);
    skip(button, WM_LBUTTONDOWN); // the press on it that closed the menu must not open it again
    if picked != 0 {
        send(main_h(), WM_COMMAND, picked, 0);
    }
}

/// Subclass 62 of both fields.
unsafe extern "system" fn field_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, data: usize) -> LRESULT {
    if msg == WM_CHAR && wp == edits::CTRL_BACKSPACE {
        unsafe { edits::delete_word(h) };
        return 0;
    }
    let done = unsafe { text_proc(h, msg, wp, lp, id, data) };
    if msg == WM_PAINT && unsafe { GetWindowTextLengthW(h) } == 0 {
        hint(h);
    }
    done
}

/// The text gets the keyboard, unless it is on the card.
pub fn focus_text(e: HWND) {
    if focus().is_none() {
        unsafe { SetFocus(e) };
    }
}

/// Keys that would act on the text behind a field: "select all" is the field's then, redo and the date do nothing.
pub fn keeps(id: usize) -> bool {
    let field = focus();
    if let (Some(field), 8) = (field, id) {
        send(field, EM_SETSEL, 0, -1);
    }
    field.is_some()
}

/// The window loses the keyboard; `come_back` gives it to the same field again, unless another tab came to the front meanwhile.
pub fn leave() {
    LEFT.set(focus().map_or((0, 0), |f| (f as isize, edit() as isize)));
}

pub fn come_back() -> bool {
    let (field, was) = LEFT.take();
    let back = field != 0 && shown(card()) && was == edit() as isize;
    if back {
        unsafe { SetFocus(field as HWND) };
    }
    back
}
