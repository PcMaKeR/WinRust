//! Displays without a taskbar: the Display page of rust-settings picks them, topbar puts no bar there and keeps Explorer's own
//! taskbar hidden there too. The primary display and the one with topbar's main bar always keep their bar: the Display page
//! offers no switch there.
//! %APPDATA%\topbar-hidden-monitors.txt has one monitor per line: its device path ("\\?\DISPLAY#DEL4321#5&1a2b&0&UID4353#{e6f0..}"),
//! which stays the same when the displays are rearranged, renumbered or made the main one. A listed display that becomes
//! the main one keeps its bar and is without one again once another display is the main one.
//! %APPDATA%\topbar-bar-monitor.txt names the display with topbar's main bar by its monitor's device path as well.
use std::{io, path::{Path, PathBuf}};
use windows_sys::Win32::Graphics::Gdi::{DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICEW, EnumDisplayDevicesW};

fn file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("topbar-hidden-monitors.txt"))
}

/// The device path of the monitor that GDI display `gdi` (`\\.\DISPLAY2`, NUL-terminated) shows: the first active one, as a
/// duplicated display drives several. None when Windows names none.
pub fn monitor_key(gdi: &[u16]) -> Option<String> {
    const EDD_GET_DEVICE_INTERFACE_NAME: u32 = 1;
    const DISPLAY_DEVICE_ACTIVE: u32 = 1;
    if !gdi.contains(&0) {
        return None;
    }
    for i in 0.. {
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(gdi.as_ptr(), i, &mut dd, EDD_GET_DEVICE_INTERFACE_NAME) } == 0 {
            break;
        }
        let n = dd.DeviceID.iter().position(|&c| c == 0).unwrap_or(dd.DeviceID.len());
        if dd.StateFlags & DISPLAY_DEVICE_ACTIVE != 0 && n > 0 {
            return Some(String::from_utf16_lossy(&dd.DeviceID[..n]));
        }
    }
    None
}

/// The file as it is now ("" when there is none). topbar compares it with what it applied last.
pub fn list() -> String {
    file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default()
}

/// `key` is one of the lines of `list` (device paths are ASCII; Windows does not keep their case the same everywhere).
pub fn listed(list: &str, key: &str) -> bool {
    list.lines().any(|l| l.trim().eq_ignore_ascii_case(key))
}

/// `list` with `key` added (`hidden`) or taken out; empty lines and other spellings of the same key go.
fn with(list: &str, key: &str, hidden: bool) -> String {
    let mut v: Vec<&str> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.eq_ignore_ascii_case(key)).collect();
    if hidden {
        v.push(key);
    }
    v.iter().map(|l| format!("{l}\n")).collect()
}

pub fn set_hidden(key: &str, hidden: bool) -> io::Result<()> {
    set_hidden_at(&file().ok_or(io::ErrorKind::NotFound)?, key, hidden)
}

fn set_hidden_at(f: &Path, key: &str, hidden: bool) -> io::Result<()> {
    match with(&crate::style::read_or_missing(f)?, key, hidden) {
        s if s.is_empty() => std::fs::remove_file(f).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
        // topbar reads the file once a second: it must see the old list or the new one, never a half-written one
        s => crate::style::write_atomic_bytes(f, s.as_bytes()),
    }
}

/// What %APPDATA%\topbar-bar-monitor.txt (topbar's barmon.rs) says: the display with topbar's main bar, as the GDI name it
/// has now. The file holds its monitor's device path (`main_bar_entry`), or a GDI name an older build wrote, which comes back
/// as it is. None when the file is missing or empty: the main bar is on the primary display.
pub fn main_bar_choice() -> Option<String> {
    let s = std::fs::read_to_string(PathBuf::from(std::env::var_os("APPDATA")?).join("topbar-bar-monitor.txt")).ok()?;
    let s = s.trim();
    (!s.is_empty()).then(|| if s.starts_with(r"\\?\") { gdi_for(s, &attached()) } else { s.to_string() })
}

/// What topbar-bar-monitor.txt gets for GDI display `gdi`: its monitor's device path, which stays when Windows numbers the
/// displays anew (after a restart, back from a remote session), else `gdi` itself.
pub fn main_bar_entry(gdi: &str) -> String {
    monitor_key(&gdi.encode_utf16().chain([0]).collect::<Vec<u16>>()).unwrap_or_else(|| gdi.to_string())
}

/// The GDI name of the display among `displays` (GDI name, its monitor's device path) that shows monitor `key`; `key` itself
/// when none does (unplugged, a remote session): no display has that name, so the main bar is on the primary one.
fn gdi_for(key: &str, displays: &[(String, Option<String>)]) -> String {
    displays.iter().find(|d| d.1.as_deref().is_some_and(|k| k.eq_ignore_ascii_case(key))).map_or(key, |d| d.0.as_str()).to_string()
}

/// Every display attached to the desktop: its GDI name and its monitor's device path.
fn attached() -> Vec<(String, Option<String>)> {
    let mut out = vec![];
    for i in 0.. {
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut dd, 0) } == 0 {
            break;
        }
        if dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != 0 {
            let n = dd.DeviceName.iter().position(|&c| c == 0).unwrap_or(dd.DeviceName.len());
            out.push((String::from_utf16_lossy(&dd.DeviceName[..n]), monitor_key(&dd.DeviceName)));
        }
    }
    out
}

/// GDI display `gdi` (`\\.\DISPLAY2`) keeps its bar: it is the primary one, or the main bar is on it (`chosen`, from
/// `main_bar_choice`). A chosen display that is not attached leaves the main bar on the primary one, as barmon.rs does.
pub fn keeps_bar(gdi: &str, primary: bool, chosen: Option<&str>) -> bool {
    primary || chosen == Some(gdi)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = r"\\?\DISPLAY#SAM0F9E#5&2a7c&0&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
    const B: &str = r"\\?\DISPLAY#DEL4321#5&1b2c&0&UID4354#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";

    #[test]
    fn a_display_is_listed_whatever_the_case() {
        let l = with("", A, true);
        assert!(listed(&l, A) && listed(&l, &A.to_lowercase()) && !listed(&l, B));
        assert!(!listed("", A));
    }

    #[test]
    fn a_display_with_the_main_bar_gets_no_switch() {
        let (d1, d2) = (r"\\.\DISPLAY1", r"\\.\DISPLAY2");
        assert!(keeps_bar(d1, false, Some(d1))); // the main bar on a display that is not the primary one
        assert!(keeps_bar(d2, true, Some(d1))); // the primary one keeps its bar too
        assert!(!keeps_bar(d2, false, Some(d1)) && !keeps_bar(d2, false, None) && !keeps_bar(d2, false, Some(r"\\.\DISPLAY9")));
    }

    #[test]
    fn the_main_bar_monitor_is_found_after_windows_renumbers_the_displays() {
        let (d1, d2) = (r"\\.\DISPLAY1".to_string(), r"\\.\DISPLAY2".to_string());
        assert_eq!(gdi_for(A, &[(d1.clone(), Some(B.into())), (d2.clone(), Some(A.into()))]), d2); // after a restart
        assert_eq!(gdi_for(A, &[(d1.clone(), Some(A.into())), (d2.clone(), Some(B.into()))]), d1); // back from a remote session
        assert_eq!(gdi_for(&A.to_lowercase(), &[(d1.clone(), None), (d2.clone(), Some(A.into()))]), d2);
        assert_eq!(gdi_for(A, &[(d1, Some(B.into())), (d2, None)]), A); // not attached: barmon falls back to the primary one
    }

    #[test]
    fn a_display_without_a_monitor_path_is_stored_by_its_gdi_name() {
        assert_eq!(main_bar_entry(r"\\.\DISPLAY99"), r"\\.\DISPLAY99");
        assert_eq!(main_bar_entry(A), A); // a device path names no display: style/screens.rs then finds no main one either
    }

    #[test]
    fn hiding_and_showing_keep_the_other_displays() {
        let l = with(&with("", A, true), B, true);
        assert_eq!(l, format!("{A}\n{B}\n"));
        assert_eq!(with(&l, A, true), format!("{B}\n{A}\n")); // listed once
        assert_eq!(with(&l, &A.to_lowercase(), false), format!("{B}\n"));
        assert_eq!(with(&format!("{A}\r\n\r\n"), A, false), "");
    }

    #[test]
    fn an_unreadable_list_is_neither_replaced_nor_deleted() {
        let f = std::env::temp_dir().join(format!("winrust-bar-displays-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&f);
        set_hidden_at(&f, A, true).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), format!("{A}\n"), "a missing file is created");

        let other = b"\xff\xfeA\0"; // UTF-16
        for hidden in [true, false] {
            std::fs::write(&f, other).unwrap();
            let res = set_hidden_at(&f, B, hidden);
            assert_eq!(std::fs::read(&f).ok().as_deref(), Some(&other[..]), "hidden: {hidden}");
            assert!(res.is_err());
        }
        let _ = std::fs::remove_file(&f);
    }
}
