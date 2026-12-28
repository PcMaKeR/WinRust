//! The colours and fonts of the Windows 11 Notepad. WinUI's half-transparent colours are laid over what is behind them here.
use crate::{anim::mix, draw::{self, Font}, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style::{self, Style, pal, rgb};

/// A flat button's background: under the pointer, held down.
pub type Pair = (u32, u32);

#[derive(Clone, Copy)]
pub struct Look {
    /// Behind the tabs; the menu row, the selected tab and the status line; behind the text.
    pub strip: u32,
    pub layer: u32,
    pub page: u32,
    pub text: u32,
    /// The text of what is under the pointer, where it changes: in contrast themes.
    pub hot_text: Option<u32>,
    pub strip_dim: u32,
    pub layer_dim: u32,
    /// The caption buttons of a window that is not the active one.
    pub inactive: u32,
    pub tab_hover: u32,
    /// The "+"; the close box of a tab under the pointer; the menu row's buttons and the selected tab's close box.
    pub strip_button: Pair,
    pub tab_button: Pair,
    pub layer_button: Pair,
    /// The line under the tabs and round the selected one; under the menu row and over the status line.
    pub edge: u32,
    pub hairline: u32,
    /// Between two tabs, between two cells of the status line.
    pub tab_line: u32,
    pub cell_line: u32,
    /// The mark of a tab that is not saved.
    pub strip_dot: u32,
    pub layer_dot: u32,
    pub menu: Menu,
    /// On the find card, which has a menu's colour: an icon's button; a button with words or a field at rest, such a button in use and
    /// the line below it; the field that has the keyboard and the line below that.
    pub card_button: Pair,
    pub control: u32,
    pub control_button: Pair,
    pub control_edge: u32,
    pub field: u32,
    pub accent: u32,
}

/// A popup menu: behind its rows, behind the one picked, round it, between two groups; the keys and marks; a row that does nothing now.
#[derive(Clone, Copy)]
pub struct Menu {
    pub back: u32,
    pub hot: u32,
    pub edge: u32,
    pub line: u32,
    pub dim: u32,
    pub off: u32,
}

const fn hex(c: u32) -> u32 {
    rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

const LIGHT: Look = Look {
    strip: hex(0xDADADA), layer: hex(0xF4F4F4), page: hex(0xF9F9F9), text: hex(0x1A1A1A), hot_text: None, strip_dim: hex(0x535353), layer_dim: hex(0x5D5D5D), inactive: hex(0x797979),
    tab_hover: hex(0xD1D1D1), strip_button: (hex(0xD2D2D2), hex(0xD5D5D5)), tab_button: (hex(0xCACACA), hex(0xCCCCCC)), layer_button: (hex(0xEBEBEB), hex(0xEEEEEE)),
    edge: hex(0xCDCDCD), hairline: hex(0xE6E6E6), tab_line: hex(0xCDCDCD), cell_line: hex(0xE6E6E6), strip_dot: hex(0x797979), layer_dot: hex(0x878787),
    menu: Menu { back: hex(0xF9F9F9), hot: hex(0xF0F0F0), edge: hex(0xE0E0E0), line: hex(0xEAEAEA), dim: hex(0x5F5F5F), off: hex(0x9F9F9F) },
    card_button: (hex(0xF0F0F0), hex(0xF3F3F3)), control: hex(0xFDFDFD), control_button: (hex(0xF9F9F9), hex(0xF9F9F9)), control_edge: hex(0xD1D1D1), field: hex(0xFFFFFF), accent: hex(0x0067C0),
};

const DARK: Look = Look {
    strip: hex(0x0A0A0A), layer: hex(0x202020), page: hex(0x272727), text: hex(0xFFFFFF), hot_text: None, strip_dim: hex(0xC7C7C7), layer_dim: hex(0xCCCCCC), inactive: hex(0x8C8C8C),
    tab_hover: hex(0x181818), strip_button: (hex(0x181818), hex(0x141414)), tab_button: (hex(0x262626), hex(0x212121)), layer_button: (hex(0x2D2D2D), hex(0x292929)),
    edge: hex(0x090909), hairline: hex(0x1D1D1D), tab_line: hex(0x1E1E1E), cell_line: hex(0x323232), strip_dot: hex(0x909090), layer_dot: hex(0x9A9A9A),
    menu: Menu { back: hex(0x2C2C2C), hot: hex(0x383838), edge: hex(0x1C1C1C), line: hex(0x3D3D3D), dim: hex(0xCFCFCF), off: hex(0x797979) },
    card_button: (hex(0x383838), hex(0x353535)), control: hex(0x383838), control_button: (hex(0x3D3D3D), hex(0x333333)), control_edge: hex(0x3D3D3D), field: hex(0x222222), accent: hex(0x60CDFF),
};

/// Asked at every paint: the style, the user's colours and Windows' contrast theme can change at any time.
pub fn look() -> Look {
    if style::high_contrast() {
        let [back, text, hot, hot_text, inactive] = [COLOR_WINDOW, COLOR_WINDOWTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_GRAYTEXT].map(|c| unsafe { GetSysColor(c) });
        return Look {
            strip: back, layer: back, page: back, text, hot_text: Some(hot_text), strip_dim: text, layer_dim: text, inactive, tab_hover: hot, strip_button: (hot, hot), tab_button: (hot, hot),
            layer_button: (hot, hot), edge: text, hairline: text, tab_line: text, cell_line: text, strip_dot: text, layer_dot: text,
            menu: Menu { back, hot, edge: text, line: text, dim: text, off: inactive },
            card_button: (hot, hot), control: back, control_button: (hot, hot), control_edge: text, field: back, accent: hot,
        };
    }
    match style::style() {
        Style::Win11Light if style::custom_colors().is_none() => return LIGHT,
        Style::Win11Dark if style::custom_colors().is_none() => return DARK,
        _ => {}
    }
    let (p, strip) = (pal(), theme::strip());
    Look {
        strip, layer: p.bg, page: p.bg, text: p.text, hot_text: None, strip_dim: p.dim, layer_dim: p.dim, inactive: mix(strip, p.text, 0.5), tab_hover: mix(strip, p.bg, 0.5),
        strip_button: (p.hover, p.active), tab_button: (p.hover, p.active), layer_button: (p.hover, p.active), edge: p.line, hairline: p.line, tab_line: p.line, cell_line: p.line,
        strip_dot: p.dim, layer_dot: p.dim, menu: Menu { back: p.bg, hot: p.hover, edge: p.line, line: p.line, dim: p.dim, off: mix(p.bg, p.text, 0.35) },
        card_button: (p.hover, p.active), control: draw::card(), control_button: (p.hover, p.active), control_edge: p.line, field: draw::card(), accent: p.accent,
    }
}

/// `theme::PAGE`: behind the text, and the text.
pub fn page() -> (u32, u32) {
    let k = look();
    (k.page, k.text)
}

/// The interface font by its height in DIP (`draw::Font::new` takes whole points).
pub fn font(dip: i32, weight: i32) -> Font {
    face(style::ui_face(), dip, weight)
}

/// An icon in the middle of `r`, its edges smoothed in grey: ClearType's coloured ones tint a thin cross.
pub fn glyph(dc: HDC, g: &str, r: RECT, ink: u32, dip: i32) {
    let _grey = winrust_common::dwrite::premultiplied_scope(true);
    draw::text(dc, g, r, ink, &face(style::icon_face(), dip, 400), DT_CENTER | DT_SINGLELINE | DT_VCENTER);
}

fn face(name: &str, dip: i32, weight: i32) -> Font {
    Font(unsafe { CreateFontW(-px(dip), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, w(name).as_ptr()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: u32, b: u32) -> f64 {
        let light = |c: u32| {
            let part = |i: u32| {
                let v = f64::from(c >> (8 * i) & 255) / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * part(0) + 0.7152 * part(1) + 0.0722 * part(2) + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn text_reads_on_every_surface_of_both_looks() {
        assert!((contrast(0, 0xFF_FFFF) - 21.0).abs() < 0.01);
        for k in [LIGHT, DARK] {
            let everywhere = [k.strip, k.strip_button.0, k.strip_button.1, k.tab_button.0, k.tab_button.1, k.layer, k.layer_button.0, k.layer_button.1, k.page];
            let menu = [k.menu.back, k.menu.hot];
            let card = [k.card_button.0, k.card_button.1, k.control, k.control_button.0, k.control_button.1, k.field];
            for (ink, back) in [(k.text, &everywhere[..]), (k.strip_dim, &[k.strip, k.tab_hover][..]), (k.layer_dim, &[k.layer][..]), (k.text, &menu[..]), (k.menu.dim, &menu[..]), (k.text, &card[..])] {
                assert!(back.iter().all(|&b| contrast(ink, b) >= 4.5), "{ink:06x} on {back:06x?}");
            }
        }
    }
}
