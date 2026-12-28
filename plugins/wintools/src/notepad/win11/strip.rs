//! The tabs: where they stand and how one looks. They are BUTTONs of the main window; what reaches over a tab's edge is drawn by
//! every window it reaches into.
use super::{PLUS, frame, look::{Look, font, glyph, look}, names, tab_proc};
use super::super::state::*;
use crate::{anim, draw, gui::*, player::gdip};
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style;

/// The arrows beside the tabs when not all of them find room.
pub const PREVIOUS: usize = 30601;
pub const NEXT: usize = 30602;

pub const LEFT: i32 = 40; // of the first tab; the icon stands before it
const TOP: i32 = 8;
const NARROWEST: i32 = 80;
const WIDEST: i32 = 240;
const DRAG: i32 = 48; // stays free to drag the window by
const FOOT: i32 = 4; // the radius of the curves at the selected tab's foot
const ARROWS: (i32, i32) = (35, 43); // what an arrow takes before the first and behind the last tab shown

/// The first tab shown, how many are, and the width of each.
type Lay = (usize, usize, i32);

thread_local!(static LAY: Cell<Lay> = const { Cell::new((0, 0, 0)) });

/// How `n` tabs stand in a window `cx` wide: all of them, or as many as find room from `first` on, `keep` among them.
fn lay(n: usize, keep: Option<usize>, first: usize, cx: i32) -> Lay {
    let room = cx - px(LEFT + 3 + 32 + DRAG + frame::BUTTONS);
    let width = room / n.max(1) as i32;
    if width >= px(NARROWEST) {
        return (0, n, width.min(px(WIDEST)));
    }
    let room = room - px(ARROWS.0 + ARROWS.1);
    let shown = ((room / px(NARROWEST)).max(1) as usize).min(n);
    let first = keep.map_or(first, |k| first.clamp((k + 1).saturating_sub(shown), k));
    (first.min(n - shown), shown, (room / shown as i32).min(px(WIDEST)))
}

/// The left edge of tab `i` of `n`, or where it would be if those that are not shown stood there too.
fn edge(i: usize, (first, shown, width): Lay, n: usize) -> i32 {
    px(LEFT + if shown < n { ARROWS.0 } else { 0 }) + (i as i32 - first as i32) * width
}

/// The place tab `i` takes while the pointer holds it at `x`: past the middle of a neighbour that one's, and so on, but only one
/// beyond those shown, so that the strip moves on by one tab at a time.
fn place_at(mut i: usize, x: i32, lay: Lay, n: usize) -> usize {
    let middle = |i| edge(i, lay, n) + lay.2 / 2;
    while i < (lay.0 + lay.1).min(n - 1) && x > middle(i + 1) {
        i += 1;
    }
    while i > lay.0.saturating_sub(1) && x < middle(i - 1) {
        i -= 1;
    }
    i
}

pub fn dragged(i: usize, x: i32) -> usize {
    place_at(i, x, LAY.get(), DOCS.with_borrow(Vec::len))
}

/// The selected tab, unless the arrows have moved it out of sight.
fn selected() -> Option<usize> {
    let (first, shown, _) = LAY.get();
    Some(CUR.get()).filter(|i| (first..first + shown).contains(i))
}

/// Puts the tabs in their places, `keep` among those shown, and the "+" behind them.
pub fn place_tabs(docs: &[Doc], keep: Option<usize>, cx: i32) {
    let (h, n) = (main_h(), docs.len());
    let lay = lay(n, keep, LAY.get().0, cx);
    LAY.set(lay);
    let (first, end) = (lay.0, lay.0 + lay.1);
    let show = |h, on| unsafe { ShowWindow(h, if on { SW_SHOWNA } else { SW_HIDE }) };
    for (i, d) in docs.iter().enumerate() {
        let on = (first..end).contains(&i);
        if on {
            place(d.tab as HWND, edge(i, lay, n), px(TOP), lay.2, px(STRIP) - px(TOP));
        }
        show(d.tab as HWND, on);
    }
    let after = edge(end, lay, n);
    let some = lay.1 < n;
    let button = |id: usize, x| {
        let button = unsafe { GetDlgItem(h, id as i32) };
        place(button, x, px(13), px(32), px(24));
        button
    };
    for (arrow, further) in [(button(PREVIOUS, px(LEFT)), first > 0), (button(NEXT, after + px(3)), end < n)] {
        show(arrow, some);
        unsafe { EnableWindow(arrow, further as i32) };
    }
    button(PLUS, after + px(3 + if some { ARROWS.1 } else { 0 }));
}

/// A click on an arrow: the tabs before or behind those shown. The current one comes back into sight with the next change.
pub fn turn(back: bool) {
    let (h, (first, shown, width)) = (main_h(), LAY.get());
    LAY.set((if back { first.saturating_sub(shown) } else { first + shown }, shown, width));
    unsafe { SetFocus(edit()) }; // the click left it on the arrow
    place_tabs(&DOCS.with_borrow(Clone::clone), None, client(h).0);
    unsafe { RedrawWindow(h, &band(h), std::ptr::null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN) };
}

fn band(h: HWND) -> RECT {
    RECT { left: 0, top: 0, right: client(h).0, bottom: px(STRIP) }
}

/// The band behind the tabs; the tabs themselves know when they change.
pub fn redraw() {
    unsafe { InvalidateRect(main_h(), &band(main_h()), 0) };
}

/// Called by `titles()`: a current tab out of sight comes back, and its curves beside the first or the last tab are drawn anew.
pub fn follow() {
    if selected().is_none() {
        place_tabs(&DOCS.with_borrow(Clone::clone), Some(CUR.get()), client(main_h()).0);
    }
    redraw();
}

/// The box that closes a tab.
pub fn close_box(tab: HWND) -> RECT {
    let (cx, _) = client(tab);
    RECT { left: cx - px(37), top: px(4), right: cx - px(5), bottom: px(28) }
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
    let (k, current, over) = (look(), selected(), c.uItemState & CDIS_HOT != 0);
    let selected = current == Some(i);
    let level = anim::hover(tab, over);
    let lit = |j: usize| current == Some(j) || docs.get(j).is_some_and(|d| hot(d.tab as HWND));
    draw::buffered(c.hdc, c.rc, |dc, r| {
        let round = px(16); // the corners' diameter
        let back = if selected { k.layer } else { anim::mix(k.strip, k.tab_hover, level) };
        draw::fill(dc, &r, k.strip);
        gdip::round_fill(dc, RECT { bottom: r.bottom + round, ..r }, if selected { k.edge } else { back }, round);
        if selected {
            gdip::round_fill(dc, RECT { left: r.left + 1, top: r.top + 1, right: r.right - 1, bottom: r.bottom + round }, back, round - 2);
        } else {
            draw::fill(dc, &RECT { top: r.bottom - 1, ..r }, k.edge);
            if !lit(i) && !lit(i + 1) {
                draw::fill(dc, &RECT { left: r.right - 1, right: r.right, top: r.top + px(8), bottom: r.bottom - px(8) }, k.tab_line);
            }
        }
        for (x, left, beside) in [(r.left, true, i.wrapping_sub(1)), (r.right, false, i + 1)] {
            if selected || current == Some(beside) {
                foot(dc, x, r.bottom, left == selected, back, &k); // a neighbour's right edge is the selected tab's left one
            }
        }
        let ink = if selected { k.text } else { k.hot_text.filter(|_| over).unwrap_or(k.strip_dim) };
        let (b, dirty) = (close_box(tab), modified(docs[i].edit as HWND));
        // the title has the box's room too while nothing stands there
        let title = RECT { left: r.left + px(9), right: if selected || dirty || level > 0.0 { b.left - px(4) } else { r.right - px(5) }, ..r };
        draw::text(dc, &names::title(&docs[i]), title, ink, &font(12, if selected { 600 } else { 400 }), DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        if dirty && !over {
            let dot = if selected { k.layer_dot } else { k.strip_dot };
            gdip::circle(dc, (b.left + b.right) as f32 / 2.0, (b.top + b.bottom) as f32 / 2.0, px(6) as f32, dot);
        } else if selected || level > 0.0 {
            let ((hover, pressed), on_box) = (if selected { k.layer_button } else { k.tab_button }, tab_proc::over_box(tab));
            if on_box {
                gdip::round_fill(dc, b, if c.uItemState & CDIS_SELECTED != 0 { pressed } else { hover }, px(8));
            }
            let ink = k.hot_text.filter(|_| on_box || !selected).unwrap_or(k.text);
            let ink = if selected { ink } else { anim::mix(back, ink, level) };
            glyph(dc, "\u{E711}", b, ink, 12);
        }
    });
    true
}

/// The band behind the tabs; `r` is all of it.
pub fn paint(dc: HDC, r: RECT) {
    let k = look();
    draw::fill(dc, &r, k.strip);
    frame::paint(dc, r);
    draw::fill(dc, &RECT { top: r.bottom - 1, ..r }, k.edge);
    if let Some(i) = selected() {
        // a tab beside it covers what is drawn here
        let (lay, n) = (LAY.get(), DOCS.with_borrow(Vec::len));
        foot(dc, edge(i, lay, n), r.bottom, true, k.strip, &k);
        foot(dc, edge(i + 1, lay, n), r.bottom, false, k.strip, &k);
    }
}

#[test]
fn tabs_shrink_and_then_only_some_are_shown_the_current_one_always() {
    for cx in [426, 900, 1920].map(px) {
        for n in 1..=30 {
            for (keep, was) in (0..n).flat_map(|keep| (0..n).map(move |was| (keep, was))) {
                let all = lay(n, Some(keep), was, cx);
                let (first, shown, width) = all;
                assert!(shown >= 1 && first + shown <= n && (first..first + shown).contains(&keep), "{n} {keep} {was} {cx}: {all:?}");
                assert!((px(NARROWEST)..=px(WIDEST)).contains(&width));
                let behind = 3 + 32 + if shown < n { ARROWS.1 } else { 0 };
                assert!(edge(first + shown, all, n) + px(behind + DRAG) <= cx - px(frame::BUTTONS), "room to drag the window by");
            }
        }
    }
    let at = |n, keep, first| lay(n, keep, first, px(900)).0;
    assert_eq!([lay(3, Some(0), 0, px(900)), lay(7, Some(0), 5, px(900))].map(|l| (l.0, l.1)), [(0, 3), (0, 7)]);
    assert_eq!([at(20, Some(9), 0), at(20, Some(9), 5), at(20, Some(2), 9), at(20, Some(19), 0)], [3, 5, 2, 13]); // it moves no further than it must
    assert_eq!([at(20, None, 7), at(20, None, 99)], [7, 13]); // an arrow leaves the current tab behind
}

#[test]
fn a_dragged_tab_takes_the_place_whose_middle_it_passes() {
    let all = (0, 4, 100);
    let x = |i, more| edge(i, all, 4) + more;
    let at = |i, x| place_at(i, x, all, 4);
    assert_eq!([at(1, x(1, 5)), at(1, x(2, 50)), at(1, x(2, 51)), at(1, x(3, 51)), at(1, 9999)], [1, 1, 2, 3, 3]);
    assert_eq!([at(1, x(0, 50)), at(1, x(0, 49)), at(3, x(1, 49)), at(3, -9999)], [1, 0, 1, 0]);
    let some = (3, 4, 100); // of 12: one beyond the edge at a time
    assert_eq!([place_at(5, 9999, some, 12), place_at(5, -9999, some, 12)], [7, 2]);
}
