//! Paper, direction and margins, kept until Notepad ends. The print dialog shares the printer's settings with this one.
use super::super::state::main_h;
use crate::gui::*;
use std::cell::Cell;
use windows_sys::Win32::{Graphics::Gdi::*, UI::Controls::Dialogs::*};

thread_local! {
    static MARGINS: Cell<RECT> = const { Cell::new(RECT { left: 2000, top: 2000, right: 2000, bottom: 2000 }) }; // 1/100 mm
    /// DEVMODE and DEVNAMES. The dialogs make them and change them.
    pub static PRINTER: Cell<(HGLOBAL, HGLOBAL)> = const { Cell::new((std::ptr::null_mut(), std::ptr::null_mut())) };
}

pub fn choose() {
    let mut d: PAGESETUPDLGW = unsafe { std::mem::zeroed() };
    (d.lStructSize, d.hwndOwner) = (size_of::<PAGESETUPDLGW>() as u32, main_h());
    (d.Flags, d.rtMargin) = (PSD_INHUNDREDTHSOFMILLIMETERS | PSD_MARGINS, MARGINS.get());
    (d.hDevMode, d.hDevNames) = PRINTER.get();
    if unsafe { PageSetupDlgW(&mut d) } != 0 {
        MARGINS.set(d.rtMargin);
    }
    PRINTER.set((d.hDevMode, d.hDevNames));
}

/// Where the text goes on a page of `dc`: in twips (1/1440 inch), as rich edit measures it, from the first dot the printer reaches.
pub fn area(dc: HDC) -> RECT {
    let cap = |index: u32| unsafe { GetDeviceCaps(dc, index as i32) };
    let m = MARGINS.get();
    let (left, right) = side(cap(LOGPIXELSX), cap(PHYSICALWIDTH), cap(PHYSICALOFFSETX), cap(HORZRES), m.left, m.right);
    let (top, bottom) = side(cap(LOGPIXELSY), cap(PHYSICALHEIGHT), cap(PHYSICALOFFSETY), cap(VERTRES), m.top, m.bottom);
    RECT { left, top, right, bottom }
}

/// One direction: `paper` dots, of which the printer reaches `dots` from `offset` on. Margins that leave nothing are not kept.
fn side(dpi: i32, paper: i32, offset: i32, dots: i32, before: i32, after: i32) -> (i32, i32) {
    let dpi = dpi.max(1);
    let margin = |mm: i32| mm * dpi / 2540;
    let (from, to) = ((margin(before) - offset).max(0), (paper - margin(after) - offset).min(dots));
    let (from, to) = if from < to { (from, to) } else { (0, dots) };
    let twips = |dots: i32| (i64::from(dots) * 1440 / i64::from(dpi)) as i32;
    (twips(from), twips(to))
}

#[test]
fn margins_are_counted_from_the_edge_of_the_paper() {
    // A4 at 600 dpi, the printer leaves 100 dots at each edge
    assert_eq!(side(600, 4960, 100, 4760, 2000, 2000), (892, 10531));
    assert_eq!(side(600, 4960, 100, 4760, 0, 0), (0, 11424), "no further than the printer reaches");
    assert_eq!(side(600, 4960, 100, 4760, 15000, 15000), (0, 11424), "no room between them");
    assert_eq!(side(0, 0, 0, 0, 2000, 2000), (0, 0));
}
