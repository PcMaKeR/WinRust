//! How a button is painted: flat with words or an icon, or with a line round it as on the find card.
use super::{GEAR, PLUS, look::{Pair, font, glyph, look}, strip::{self, NEXT, PREVIOUS}};
use super::super::state::MENUS;
use crate::{anim, draw, gui::*, player::gdip};
use windows_sys::Win32::Graphics::Gdi::*;

/// A button: what is behind it; its own colour at rest, under the pointer and held down; a line round it and one below; its words or icon.
pub struct Face {
    pub back: u32,
    pub rest: u32,
    pub hot: Pair,
    pub line: Option<(u32, u32)>,
    pub ink: u32,
    pub icon: Option<(&'static str, i32)>,
}

/// Paints the tabs, the "+" and the arrows beside them, the three menus' buttons and the gear; false for any other control.
pub fn paint(c: &NMCUSTOMDRAW) -> bool {
    let id = c.hdr.idFrom;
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
    let (back, hot) = if id == PLUS || arrow { (k.strip, k.strip_button) } else { (k.layer, k.layer_button) };
    Face { back, rest: back, hot, line: None, ink: if arrow { k.strip_dim } else { k.text }, icon }.paint(c);
    true
}

impl Face {
    pub fn paint(self, c: &NMCUSTOMDRAW) {
        let (h, k) = (c.hdr.hwndFrom, look());
        let on = |state| c.uItemState & state != 0;
        let (over, down) = (on(CDIS_HOT), on(CDIS_SELECTED));
        let level = anim::hover(h, over);
        let face = if down { self.hot.1 } else { anim::mix(self.rest, self.hot.0, level) };
        let keyboard = on(CDIS_FOCUS) && on(CDIS_SHOWKEYBOARDCUES);
        draw::buffered(c.hdc, c.rc, |dc, r| {
            draw::fill(dc, &r, self.back);
            match self.line {
                _ if keyboard => {
                    gdip::round_fill(dc, r, k.text, px(8));
                    gdip::round_fill(dc, RECT { left: r.left + 2, top: r.top + 2, right: r.right - 2, bottom: r.bottom - 2 }, face, px(8) - 4);
                }
                Some((line, below)) => outlined(dc, r, face, line, (below, 1)),
                None => gdip::round_fill(dc, r, face, px(8)),
            }
            let ink = k.hot_text.filter(|_| over || down).unwrap_or(self.ink);
            let ink = if on(CDIS_DISABLED) { anim::mix(self.back, ink, 0.55) } else { ink };
            match self.icon {
                Some((g, dip)) => glyph(dc, g, r, ink, dip),
                None => draw::text(dc, &text(h), r, ink, &font(14, 400), DT_CENTER | DT_SINGLELINE | DT_VCENTER),
            }
        });
    }
}

/// A box as WinUI draws a field or a button with words: a line round it, and one below in a colour and a width of its own.
pub fn outlined(dc: HDC, r: RECT, face: u32, line: u32, (below, wide): (u32, i32)) {
    let bottom = r.bottom - wide;
    gdip::round_fill(dc, r, below, px(8));
    gdip::round_fill(dc, RECT { bottom, ..r }, line, px(8));
    gdip::round_fill(dc, RECT { left: r.left + 1, top: r.top + 1, right: r.right - 1, bottom }, face, px(8) - 2);
}
