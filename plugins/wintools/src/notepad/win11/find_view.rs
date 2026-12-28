//! What the find card looks like and where everything on it stands. The sizes are those of the Windows 11 Notepad.
use super::{button::{Face, outlined}, find_card::*, look::{font, glyph, look}, page_top, shown};
use crate::{draw::{self, Font}, gui::*, player::gdip};
use std::{cell::RefCell, ptr::null_mut};
use windows_sys::Win32::Graphics::Gdi::*;

const PAD: i32 = 8;
const GAP: i32 = 10;
const ICON: i32 = 30;
const HIGH: i32 = 32; // a row
// between a field and the box painted round it
const SIDE: i32 = 11;
const OVER: i32 = 6;
pub const LENS: i32 = 32; // the magnifier's room in the first box

thread_local!(static FONT: RefCell<Option<Font>> = const { RefCell::new(None) }); // of both fields

/// The fields' font is that of the style of now.
pub fn restyle() {
    let new = font(14, 400);
    for id in [WHAT, WITH] {
        send(on_card(id), WM_SETFONT, new.0 as usize, 1);
        send(on_card(id), EM_SETMARGINS, (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize, 0);
    }
    FONT.set(Some(new)); // no field has the old one any more
}

fn high() -> i32 {
    px(if shown(on_card(WITH)) { PAD + 2 * (HIGH + PAD) } else { PAD + HIGH + PAD })
}

/// How much of the page is between the menu row and the text.
pub fn room() -> i32 {
    if shown(card()) { high() + 2 * px(PAD) } else { px(6) }
}

/// Where `ALL_OF_IT` stands on a card `cx` wide, a field with its box; `words`: how wide those of the two buttons in the second row are.
pub fn lay(cx: i32, words: [i32; 2]) -> [RECT; 9] {
    let (pad, gap) = (px(PAD), px(GAP));
    let row = |n: i32, left, right| RECT { left, top: pad + n * px(HIGH + PAD), right, bottom: pad + n * px(HIGH + PAD) + px(HIGH) };
    let icon = |left| {
        let r = row(0, left, left + px(ICON));
        RECT { top: r.top + px(1), bottom: r.top + px(1 + ICON), ..r }
    };
    let from_right = |n: i32| icon(cx - pad - n * (px(ICON) + gap) - px(ICON));
    let fields = pad + px(ICON) + gap;
    let [one, all] = words.map(|w| (w + 2 * px(12)).max(px(90)));
    let (all, all_end) = (cx - pad - all, cx - pad);
    let (one, one_end) = (all - gap - one, all - gap);
    [row(0, fields, from_right(3).left - gap), row(1, fields, one - gap), row(1, one, one_end), row(1, all, all_end), from_right(3), from_right(2), from_right(1), from_right(0), icon(pad)]
}

/// Puts the card in the middle of a window `cx` wide.
pub fn place_card(cx: i32) {
    if !shown(card()) {
        return;
    }
    let width = px(480).min(cx - px(32));
    place(card(), (cx - width) / 2, page_top() + px(PAD), width, high());
    let (f, dc) = (font(14, 400), unsafe { GetDC(card()) });
    let words = [ONE, ALL].map(|id| draw::width(dc, &text(on_card(id)), &f));
    unsafe { ReleaseDC(card(), dc) };
    for (id, r) in ALL_OF_IT.into_iter().zip(lay(width, words)) {
        let r = match id {
            WHAT | WITH => RECT { left: r.left + px(SIDE), top: r.top + px(OVER), right: r.right - px(right_of(id)), bottom: r.bottom - px(OVER) },
            _ => r,
        };
        place(on_card(id), r.left, r.top, r.right - r.left, r.bottom - r.top);
    }
    redraw();
}

fn right_of(field: usize) -> i32 {
    if field == WHAT { LENS } else { SIDE }
}

/// The box round a field.
pub fn boxed(id: usize) -> RECT {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe {
        GetWindowRect(on_card(id), &mut r);
        MapWindowPoints(null_mut(), card(), (&raw mut r).cast(), 2);
    }
    RECT { left: r.left - px(SIDE), top: r.top - px(OVER), right: r.right + px(right_of(id)), bottom: r.bottom + px(OVER) }
}

pub fn redraw() {
    unsafe { RedrawWindow(card(), std::ptr::null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN) };
}

pub fn field_colour(field: HWND) -> u32 {
    if unsafe { GetFocus() } == field { look().field } else { look().control }
}

pub fn paint(h: HWND) {
    let k = look();
    draw::paint(h, |dc, r| {
        draw::fill(dc, &r, k.page);
        gdip::panel(dc, r, k.menu.back, Some(k.menu.edge), px(16));
        for id in [WHAT, WITH].into_iter().filter(|&id| shown(on_card(id))) {
            let below = if unsafe { GetFocus() } == on_card(id) { (k.accent, px(2)) } else { (k.layer_dot, 1) };
            outlined(dc, boxed(id), field_colour(on_card(id)), k.menu.line, below);
        }
        let b = boxed(WHAT);
        glyph(dc, "\u{E721}", RECT { left: b.right - px(LENS), ..b }, k.layer_dim, 12);
    });
}

/// What an empty field says; the EDIT's own would be hard to read in the dark. A label stands before each field.
pub fn hint(field: HWND) {
    let (right, bottom) = client(field);
    unsafe {
        HideCaret(field);
        let dc = GetDC(field);
        draw::text(dc, &text(GetWindow(field, GW_HWNDPREV)), RECT { left: 0, top: 0, right, bottom }, look().layer_dim, &font(14, 400), DT_SINGLELINE);
        ReleaseDC(field, dc);
        ShowCaret(field);
    }
}

pub fn face(id: usize) -> Face {
    let k = look();
    let icon = match id {
        DOWN => Some(("\u{E74B}", 16)),
        UP => Some(("\u{E74A}", 16)),
        OPTIONS => Some(("\u{E9E9}", 16)),
        CLOSE => Some(("\u{E711}", 16)),
        EXPAND => Some((if shown(on_card(WITH)) { "\u{E70E}" } else { "\u{E70D}" }, 14)),
        _ => None,
    };
    let (rest, hot, line) = if icon.is_some() { (k.menu.back, k.card_button, None) } else { (k.control, k.control_button, Some((k.menu.line, k.control_edge))) };
    Face { back: k.menu.back, rest, hot, line, ink: k.text, icon }
}
