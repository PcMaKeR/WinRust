//! The tabs: where they stand and how one looks. They are BUTTONs of the main window; what reaches over a tab's edge is drawn by
//! every window it reaches into.
use super::{frame, look::{Look, font, icons, look}, tab_proc};
use super::super::state::*;
use crate::{draw, gui::*, player::gdip, theme};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style;

pub const LEFT: i32 = 40; // of the first tab; the icon stands before it
const TOP: i32 = 8;
const WIDEST: i32 = 240;
const DRAG: i32 = 48; // stays free to drag the window by
const FOOT: i32 = 4; // the radius of the curves at the selected tab's foot

/// The width each of `n` tabs gets in a window `cx` wide.
fn width(n: usize, cx: i32) -> i32 {
    ((cx - px(LEFT + 3 + 32 + DRAG + frame::BUTTONS)) / n.max(1) as i32).min(px(WIDEST))
}

/// Puts the tabs in their places and the "+" behind them.
pub fn place_tabs(docs: &[Doc], cx: i32) {
    let width = width(docs.len(), cx);
    for (i, d) in docs.iter().enumerate() {
        place(d.tab as HWND, px(LEFT) + i as i32 * width, px(TOP), width, px(STRIP) - px(TOP));
    }
    place(unsafe { GetDlgItem(main_h(), 90) }, px(LEFT + 3) + docs.len() as i32 * width, px(13), px(32), px(24));
}

/// Redraws the band behind the tabs, called by `titles()` too: the selected tab's curves beside the first and the last tab are drawn there.
pub fn follow() {
    let h = main_h();
    unsafe { InvalidateRect(h, &RECT { left: 0, top: 0, right: client(h).0, bottom: px(STRIP) }, 0) };
}

/// The box that closes a tab; a narrow tab has it only while it is the selected one.
pub fn close_box(tab: HWND) -> Option<RECT> {
    let (cx, _) = client(tab);
    let selected = DOCS.with_borrow(|d| d.get(CUR.get()).is_some_and(|d| d.tab == tab as isize));
    theme::tab_cross(cx, selected).then(|| RECT { left: cx - px(37), top: px(4), right: cx - px(5), bottom: px(28) })
}

pub fn hot(tab: HWND) -> bool {
    send(tab, BM_GETSTATE, 0, 0) as u32 & BST_HOT != 0
}

/// The curve that leads from the line under the tabs into the selected tab, whose left or right edge is at `x`.
fn foot(dc: HDC, x: i32, bottom: i32, left: bool, back: u32, k: &Look) {
    if style::style().square() {
        return;
    }
    let r = px(FOOT);
    let (zone, middle) = if left { ((x - r, x + 1), x - r) } else { ((x - 1, x + r), x + r) };
    let zone = RECT { left: zone.0, right: zone.1, top: bottom - 1 - r, bottom };
    unsafe {
        SaveDC(dc);
        IntersectClipRect(dc, zone.left, zone.top, zone.right, zone.bottom);
        draw::fill(dc, &zone, k.layer);
        gdip::circle(dc, middle as f32, zone.top as f32, (2 * r + 2) as f32, k.edge);
        gdip::circle(dc, middle as f32, zone.top as f32, (2 * r) as f32, back);
        RestoreDC(dc, -1);
    }
}

/// False when `c` is no tab.
pub fn paint_tab(c: &NMCUSTOMDRAW) -> bool {
    let tab = c.hdr.hwndFrom;
    let docs = DOCS.with_borrow(Clone::clone);
    let Some(i) = docs.iter().position(|d| d.tab == tab as isize) else { return false };
    let (k, selected, over) = (look(), i == CUR.get(), c.uItemState & CDIS_HOT != 0);
    let level = crate::anim::hover(tab, over);
    let lit = |j: usize| j == CUR.get() || docs.get(j).is_some_and(|d| hot(d.tab as HWND));
    draw::buffered(c.hdc, c.rc, |dc, r| {
        let round = px(16); // the corners' diameter
        let back = if selected { k.layer } else { crate::anim::mix(k.strip, k.tab_hover, level) };
        draw::fill(dc, &r, k.strip);
        gdip::round_fill(dc, RECT { bottom: r.bottom + round, ..r }, if selected { k.edge } else { back }, round);
        if selected {
            gdip::round_fill(dc, RECT { left: r.left + 1, top: r.top + 1, right: r.right - 1, bottom: r.bottom + round }, back, round - 2);
        } else {
            draw::fill(dc, &RECT { top: r.bottom - 1, ..r }, k.edge);
            if !lit(i) && !lit(i + 1) && i + 1 < docs.len() {
                draw::fill(dc, &RECT { left: r.right - 1, right: r.right, top: r.top + px(8), bottom: r.bottom - px(8) }, k.tab_line);
            }
        }
        for (x, left, beside) in [(r.left, true, i.wrapping_sub(1)), (r.right, false, i + 1)] {
            if selected || beside == CUR.get() {
                foot(dc, x, r.bottom, left == selected, back, &k); // a neighbour's right edge is the selected tab's left one
            }
        }
        let ink = if selected { k.text } else { k.hot_text.filter(|_| over).unwrap_or(k.strip_dim) };
        let (cross, dirty) = (close_box(tab), modified(docs[i].edit as HWND));
        let at = cross.unwrap_or(RECT { left: r.right - px(if dirty { 16 } else { 5 }), right: r.right - px(5), ..r }); // a narrow tab has no box, only the mark
        let title = RECT { left: r.left + px(9), right: at.left - if cross.is_some() { px(4) } else { 0 }, ..r };
        draw::text(dc, &name(&docs[i]), title, ink, &font(12, if selected { 600 } else { 400 }), DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        if dirty && !(over && cross.is_some()) {
            let dot = if selected { k.layer_dot } else { k.strip_dot };
            gdip::circle(dc, (at.left + at.right) as f32 / 2.0, (at.top + at.bottom) as f32 / 2.0, px(6) as f32, dot);
        } else if let Some(b) = cross && (selected || level > 0.0) {
            let ((hover, pressed), on_box) = (if selected { k.layer_button } else { k.tab_button }, tab_proc::over_box(tab));
            if on_box {
                gdip::round_fill(dc, b, if c.uItemState & CDIS_SELECTED != 0 { pressed } else { hover }, px(8));
            }
            let ink = k.hot_text.filter(|_| on_box || !selected).unwrap_or(k.text);
            let ink = if selected { ink } else { crate::anim::mix(back, ink, level) };
            draw::text(dc, "\u{E711}", b, ink, &icons(12), DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        }
    });
    true
}

/// The band behind the tabs; `r` is all of it.
pub fn paint(dc: HDC, r: RECT) {
    let (k, n) = (look(), DOCS.with_borrow(Vec::len));
    draw::fill(dc, &r, k.strip);
    frame::paint(dc, r);
    draw::fill(dc, &RECT { top: r.bottom - 1, ..r }, k.edge);
    if CUR.get() == 0 {
        foot(dc, px(LEFT), r.bottom, true, k.strip, &k);
    }
    if CUR.get() + 1 == n {
        foot(dc, px(LEFT) + n as i32 * width(n, r.right), r.bottom, false, k.strip, &k);
    }
}
