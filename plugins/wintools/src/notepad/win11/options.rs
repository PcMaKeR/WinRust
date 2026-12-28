//! What Notepad keeps for itself: %LOCALAPPDATA%\WinRust\notepad-settings.txt, one `name=value` a line.
//! `theme=light|dark|system|winrust`, `status=1|0`. Anything else in a value means the default.
use super::super::codec::write_atomic;
use std::{cell::Cell, io::ErrorKind, path::PathBuf};
use winrust_common::style::{self, OwnStyle, Style};

thread_local! {
    static STATUS: Cell<bool> = const { Cell::new(true) };
}

/// None in tests: they neither see nor change what the user picked.
fn file() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\notepad-settings.txt"))
}

fn read() -> String {
    file().and_then(|p| std::fs::read(p).ok()).map_or(String::new(), |b| String::from_utf8_lossy(&b).into_owned())
}

fn value<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().rev().filter_map(|l| l.split_once('=')).find(|(n, _)| n.trim() == name).map(|(_, v)| v.trim())
}

fn flag(text: &str, name: &str, default: bool) -> bool {
    match value(text, name) {
        Some("1") => true,
        Some("0") => false,
        _ => default,
    }
}

/// `text` with one setting changed; the lines this version does not know stay.
fn changed(text: &str, name: &str, value: &str) -> String {
    let others = text.lines().filter(|l| l.split_once('=').is_none_or(|(n, _)| n.trim() != name));
    others.chain([format!("{name}={value}").as_str()]).map(|l| format!("{l}\r\n")).collect()
}

/// Reads the file again first: another Notepad may have changed a setting since.
#[expect(dead_code)] // the first setting to change comes with the menus
pub fn set(name: &str, value: &str) {
    let Some(p) = file() else { return };
    let old = match std::fs::read(&p) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        Err(_) => return, // in use just now: writing would drop the other settings
    };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = write_atomic(&p, changed(&old, name, value).as_bytes()); // not kept, it still holds for this window
}

/// What is asked at every paint is kept; the rest is read when it is needed.
pub fn load() {
    STATUS.set(flag(&read(), "status", true));
}

pub fn status() -> bool {
    STATUS.get()
}

/// Notepad's look: its own choice, else the one picked for all tools, else Windows 11 in the light or dark of Windows.
pub fn own_style() -> OwnStyle {
    let picked = std::env::var_os("APPDATA").is_some_and(|d| PathBuf::from(d).join(r"WinRust\tools-style.txt").exists());
    style_for(value(&read(), "theme"), picked, style::tools_style())
}

fn style_for(theme: Option<&str>, picked: bool, tools: OwnStyle) -> OwnStyle {
    match theme {
        Some("light") => OwnStyle::Fixed(Style::Win11Light),
        Some("dark") => OwnStyle::Fixed(Style::Win11Dark),
        Some("system") => OwnStyle::Windows,
        Some("winrust") => tools,
        _ if picked => tools,
        _ => OwnStyle::Windows,
    }
}

#[test]
fn a_setting_changes_alone_and_junk_is_the_default() {
    let old = "theme=dark\nsomething new\n later = 7 \nstatus=0\ntheme = light\n";
    assert_eq!((value(old, "theme"), flag(old, "status", true)), (Some("light"), false));
    let new = changed(old, "theme", "system");
    assert_eq!(new, "something new\r\n later = 7 \r\nstatus=0\r\ntheme=system\r\n");
    assert_eq!((value(&new, "theme"), value(&new, "later")), (Some("system"), Some("7")));
    assert_eq!(changed("", "status", "1"), "status=1\r\n");
    for junk in ["", "status", "status=", "status=yes", "=1", "status=1=0", "\0\u{FFFD}"] {
        assert!(flag(junk, "status", true) && !flag(junk, "status", false), "{junk:?}");
    }
}

#[test]
fn windows_11_until_a_look_is_picked() {
    let tools = OwnStyle::Fixed(Style::Terminal);
    let at = |theme, picked| style_for(theme, picked, tools);
    assert_eq!([at(None, false), at(Some("blue"), false), at(Some("system"), true)], [OwnStyle::Windows; 3]);
    assert_eq!([at(None, true), at(Some("blue"), true), at(Some("winrust"), false)], [tools; 3]);
    assert_eq!([at(Some("light"), true), at(Some("dark"), true)], [Style::Win11Light, Style::Win11Dark].map(OwnStyle::Fixed));
}
