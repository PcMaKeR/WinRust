//! The status line: where the caret is, how long the text is, "Plain text", then zoom, line ends and encoding at the right. A message
//! takes the place of the left cells for a while.
use super::{look::{font, look}, options, shown};
use super::super::{format, state::*};
use crate::{draw, gui::*, richedit::*};
use std::cell::Cell;
use windows_sys::Win32::{Graphics::Gdi::*, System::SystemServices::{SS_CENTERIMAGE, SS_ENDELLIPSIS, SS_NOPREFIX}};
use winrust_common::{Lang, lang, t, tf};

/// The widest a cell gets, in DIP; a cell but the first begins with a line and 8 of room.
const WIDEST: [i32; 6] = [80, 200, 200, 60, 160, 128];
const LINED: i32 = 9;
const MESSAGE: usize = 30603;
pub const OVER: usize = 60; // the timer that ends a message

thread_local!(static PLACE: Cell<i32> = const { Cell::new(0) }); // the right edge of the first cell

/// Whether a click there is on the line and column, which leads to "Go to line".
pub fn on_place(h: HWND, (x, y): (i32, i32)) -> bool {
    x < PLACE.get() && y >= client(h).1 - height() && !shown(message())
}

fn message() -> HWND {
    unsafe { GetDlgItem(main_h(), MESSAGE as i32) }
}

/// How high the status line is; 0 when it is switched off and has no message to show.
pub fn height() -> i32 {
    if options::status() || shown(message()) { px(STATUS) } else { 0 }
}

/// Shows a message for five seconds; a screen reader says it.
pub fn say(words: &str) {
    let (h, before) = (main_h(), height());
    if message().is_null() {
        live(ctl(h, "STATIC", "", SS_CENTERIMAGE | SS_ENDELLIPSIS | SS_NOPREFIX, 0, MESSAGE));
    }
    set_text(message(), words);
    unsafe { ShowWindow(message(), SW_SHOWNA) };
    if height() == before { place_message() } else { layout() }
    unsafe {
        SetTimer(h, OVER, 5000, None);
        windows::Win32::UI::Accessibility::NotifyWinEvent(EVENT_OBJECT_LIVEREGIONCHANGED, windows::Win32::Foundation::HWND(message()), OBJID_CLIENT, CHILDID_SELF as i32);
    }
}

/// Ends it.
pub fn hush() {
    if !shown(message()) {
        return;
    }
    unsafe {
        KillTimer(main_h(), OVER);
        ShowWindow(message(), SW_HIDE);
    }
    if !options::status() {
        layout();
    }
}

/// A screen reader is to say what changes in `h`, wherever the keyboard is. Where this fails it stays silent, nothing more.
fn live(h: HWND) {
    use windows::Win32::{Foundation::HWND, System::Com::*, UI::Accessibility::*};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let notes: Result<IAccPropServices, _> = CoCreateInstance(&CAccPropServices, None, CLSCTX_INPROC_SERVER);
        let _ = notes.and_then(|n| n.SetHwndProp(HWND(h), OBJID_CLIENT as u32, CHILDID_SELF, LiveSetting_Property_GUID, &2.into()));
    }
}

/// A message covers the cells left of the zoom.
pub fn place_message() {
    if !shown(message()) {
        return;
    }
    let h = main_h();
    let (cx, cy) = client(h);
    let dc = unsafe { GetDC(h) };
    let right = now(dc, cx).and_then(|(_, cells)| cells[3..].iter().flatten().map(|c| c.0).next());
    unsafe { ReleaseDC(h, dc) };
    let left = px(16);
    place(message(), left, cy - px(STATUS) + 1, right.unwrap_or(cx) - px(8) - left, px(STATUS) - 1);
}

/// Microsoft's Turkish where upstream says it otherwise.
fn turkish([place, count, zoom, eol, enc]: [String; 5]) -> [String; 5] {
    [place.replace("Stn", "Süt"), count, format!("%{}", zoom.trim_end_matches('%')), eol, enc]
}

fn texts() -> Option<[String; 6]> {
    let parts = status_parts()?;
    let [place, mut count, zoom, eol, enc] = if lang!() == Lang::Tr { turkish(parts) } else { parts };
    let e = DOCS.with_borrow(|d| d.get(CUR.get()).map(|d| d.edit))? as HWND;
    let mut at: CHARRANGE = unsafe { std::mem::zeroed() };
    send(e, EM_EXGETSEL, 0, &mut at as *mut _ as isize);
    if at.cpMax != at.cpMin {
        let n = length(e);
        let sel = (at.cpMax - at.cpMin).unsigned_abs().min(n as u32); // "select all" counts the text's last, unseen line end too
        count = tf!("Выделено {sel} из {n}", "{sel} of {n} characters", ar: "{sel} من {n} حرفًا", ja: "{n} 文字中 {sel} 文字", pt: "{sel} de {n} caracteres", zh: "已选 {sel}/{n} 个字符", cs: "{sel} z {n} znaků", ko: "{n}자 중 {sel}자", tw: "已選取 {sel}/{n} 個字元", uk: "Виділено {sel} з {n}", es: "{sel} de {n} caracteres", fr: "{sel} sur {n} caractères", de: "{sel} von {n} Zeichen", tr: "{n} karakterden {sel}", pl: "{sel} z {n} znaków");
    }
    let plain = t!("Обычный текст", "Plain text", ar: "نص عادي", ja: "プレーン テキスト", pt: "Texto sem formatação", zh: "纯文本", cs: "Prostý text", ko: "일반 텍스트", tw: "純文字", uk: "Звичайний текст", es: "Texto sin formato", fr: "Texte brut", de: "Nur-Text", tr: "Düz metin", pl: "Zwykły tekst");
    Some([place, count, plain.into(), zoom, eol, enc])
}

/// Left edge and width of each cell for texts this wide: the last three stand at the right. With less room all shrink alike down
/// to their texts, then cells go from the middle.
fn cells(cx: i32, text: [i32; 6]) -> [Option<(i32, i32)>; 6] {
    let (side, gap) = (px(16), px(8));
    let least = |i: usize| text[i] + if i == 0 { 0 } else { px(LINED) };
    let room = |keep: &[usize]| cx - 2 * side - gap * (keep.len() as i32 - 1);
    let mut keep = vec![0, 1, 2, 3, 4, 5];
    for middle in [2, 1, 3] {
        if keep.iter().map(|&i| least(i)).sum::<i32>() > room(&keep) {
            keep.retain(|&i| i != middle);
        }
    }
    let low: i32 = keep.iter().map(|&i| least(i)).sum();
    let high: i32 = keep.iter().map(|&i| least(i).max(px(WIDEST[i]))).sum();
    let share = ((room(&keep) - low) as f32 / (high - low).max(1) as f32).clamp(0.0, 1.0);
    let width = |i: usize| least(i) + ((least(i).max(px(WIDEST[i])) - least(i)) as f32 * share) as i32;
    let mut all = [None; 6];
    let mut x = side;
    for &i in keep.iter().filter(|&&i| i < 3) {
        all[i] = Some((x, width(i)));
        x += width(i) + gap;
    }
    let mut x = cx - side;
    for &i in keep.iter().rev().filter(|&&i| i >= 3) {
        x -= width(i);
        all[i] = Some((x, width(i)));
        x -= gap;
    }
    all
}

/// The texts and cells of a line `cx` wide.
fn now(dc: HDC, cx: i32) -> Option<([String; 6], [Option<(i32, i32)>; 6])> {
    let (texts, f) = (texts()?, font(12, 400));
    let cells = cells(cx, std::array::from_fn(|i| draw::width(dc, &texts[i], &f)));
    Some((texts, cells))
}

/// The band at the window's bottom; `r` is all of it.
pub fn paint(dc: HDC, r: RECT) {
    let k = look();
    draw::fill(dc, &r, k.layer);
    draw::fill(dc, &RECT { bottom: r.top + 1, ..r }, k.hairline);
    let Some((texts, cells)) = now(dc, r.right) else { return };
    let f = font(12, 400);
    for (i, (text, cell)) in texts.iter().zip(cells).enumerate() {
        let Some((mut x, w)) = cell else { continue };
        let right = x + w;
        if i > 0 {
            draw::fill(dc, &RECT { left: x, right: x + 1, top: r.top + px(8), bottom: r.bottom - px(8) }, k.cell_line);
            x += px(LINED);
        }
        draw::text(dc, text, RECT { left: x, right: right + px(2), ..r }, k.layer_dim, &f, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    }
    PLACE.set(cells[0].map_or(0, |c| c.0 + c.1));
    format::SPOT.set(cells[4].map_or(i32::MAX, |c| c.0));
}

#[test]
fn the_texts_are_microsofts_turkish() {
    let texts = turkish(["St 3, Stn 14", "98 karakter", "110%", "Windows (CRLF)", "UTF-8"].map(String::from));
    assert_eq!(texts, ["St 3, Süt 14", "98 karakter", "%110", "Windows (CRLF)", "UTF-8"]);
}

#[test]
fn cells_keep_apart_at_every_width_and_go_from_the_middle() {
    let texts = [70, 90, 60, 30, 95, 40].map(px);
    for cx in (400..2000).step_by(7).map(px) {
        let all: Vec<_> = cells(cx, texts).into_iter().flatten().collect();
        assert!(all.windows(2).all(|c| c[0].0 + c[0].1 + px(8) <= c[1].0 + 1), "{cx}: {all:?}");
        let last = all[all.len() - 1];
        assert_eq!((all[0].0, last.0 + last.1), (px(16), cx - px(16)));
    }
    let there = |cx| cells(px(cx), texts).map(|c| c.is_some());
    assert_eq!(there(1000), [true; 6]);
    assert_eq!(there(480), [true, true, false, true, true, true]);
    assert_eq!(there(330), [true, false, false, true, true, true]);
    assert_eq!(cells(px(1000), texts)[4], Some((px(1000 - 16 - 128 - 8 - 160), px(160))));
}
