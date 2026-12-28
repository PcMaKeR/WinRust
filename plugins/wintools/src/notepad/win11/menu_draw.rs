//! The rows of a popup menu, drawn as the Windows 11 Notepad has them. `menu_popup.rs` makes the menus and draws their edge.
use super::look::{font, glyph, look};
use super::menu_popup::{Row, kept};
use crate::{draw, gui::*, player::gdip};
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::*;

const PAD: i32 = 16; // from the popup's edge to the words
const GUTTER: i32 = 28; // the check mark's column
const APART: i32 = 24; // the least between a name and its key
const MARK: i32 = 12;

thread_local!(pub static BY_KEY: Cell<bool> = const { Cell::new(false) }); // a key moved the highlight last, not the pointer

/// Windows' own frame round the rows.
fn frame() -> i32 {
    unsafe { GetSystemMetrics(SM_CXFIXEDFRAME) }
}

/// How wide a popup with these rows is. The keys have a column of their own.
pub fn width(rows: &[Row]) -> i32 {
    let (names, keys) = (font(14, 400), font(12, 400));
    let dc = unsafe { GetDC(std::ptr::null_mut()) };
    let name = rows.iter().map(|r| draw::width(dc, &r.name, &names)).max().unwrap_or(0);
    let key = rows.iter().map(|r| if r.rows.is_empty() { draw::width(dc, &r.key, &keys) } else { px(MARK) }).max().unwrap_or(0);
    unsafe { ReleaseDC(std::ptr::null_mut(), dc) };
    let gutter = if rows.iter().any(|r| r.check.is_some()) { px(GUTTER) } else { 0 };
    (2 * px(PAD) + gutter + name + if key > 0 { px(APART) + key } else { 0 }).clamp(px(96), px(456))
}

/// WM_MEASUREITEM. Windows adds the room for a check mark of its own.
pub fn measure(m: &mut MEASUREITEMSTRUCT) {
    let row = kept(m.itemData);
    let check = unsafe { GetSystemMetrics(SM_CXMENUCHECK) } - 1;
    m.itemWidth = row.as_ref().map_or(0, |r| r.width - 2 * frame() - check).max(0) as u32;
    m.itemHeight = px(if row.is_some() { 32 } else { 3 }) as u32;
}

/// WM_DRAWITEM.
pub fn draw(d: &DRAWITEMSTRUCT) {
    let (k, area) = (look(), d.rcItem);
    let Some(row) = kept(d.itemData) else {
        let line = area.top + px(1);
        draw::fill(d.hDC, &area, k.menu.back);
        return draw::fill(d.hDC, &RECT { top: line, bottom: line + 1, ..area }, k.menu.line);
    };
    let on = |state| d.itemState & state != 0;
    let grey = on(ODS_GRAYED | ODS_DISABLED);
    let hot = on(ODS_SELECTED) && (!grey || BY_KEY.get()); // the arrow keys stop at grey rows too: they show it, the pointer does not
    let ink = if grey { k.menu.off } else { k.hot_text.filter(|_| hot).unwrap_or(k.text) };
    let dim = if grey || hot && k.hot_text.is_some() { ink } else { k.menu.dim };
    let mut old = POINT { x: 0, y: 0 };
    unsafe { OffsetViewportOrgEx(d.hDC, area.left, area.top, &mut old) }; // GDI+ wants to begin at 0
    draw::buffered(d.hDC, RECT { left: 0, top: 0, right: area.right - area.left, bottom: area.bottom - area.top }, |dc, r| {
        draw::fill(dc, &r, k.menu.back);
        if hot {
            let beside = px(5) - frame();
            gdip::round_fill(dc, RECT { left: beside, top: px(2), right: r.right - beside, bottom: r.bottom - px(2) }, k.menu.hot, px(8));
        }
        let (left, mut right) = (px(PAD) - frame(), r.right - (px(PAD) - frame()));
        if on(ODS_CHECKED) {
            glyph(dc, "\u{E73E}", RECT { left, right: left + px(MARK), ..r }, if hot { ink } else { dim }, MARK);
        }
        if row.sub {
            glyph(dc, "\u{E974}", RECT { left: right - px(MARK), right, ..r }, dim, MARK);
            right -= px(MARK + APART);
        } else if !row.key.is_empty() {
            let f = font(12, 400);
            let wide = draw::width(dc, &row.key, &f);
            // a little lower than the middle: on one line with the bigger letters of the name
            draw::text(dc, &row.key, RECT { left: right - wide, top: px(4), right, bottom: r.bottom }, dim, &f, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
            right -= wide + px(APART);
        }
        let name = RECT { left: left + if row.gutter { px(GUTTER) } else { 0 }, right, ..r };
        draw::text(dc, &row.name, name, ink, &font(14, 400), DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    });
    unsafe {
        SetViewportOrgEx(d.hDC, old.x, old.y, std::ptr::null_mut());
        if row.sub {
            ExcludeClipRect(d.hDC, area.left, area.top, area.right, area.bottom); // or Windows draws its own arrow over ours
        }
    }
}
