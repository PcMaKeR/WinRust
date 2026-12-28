//! What Notepad keeps for itself: %LOCALAPPDATA%\WinRust\notepad-settings.txt, one `name=value` a line.
//! `theme=light|dark|system|winrust`, `status=1|0`, `recent=1|0` (the list of recent files), `files=tab|window` (where a file from a
//! file manager opens), `wrap_around=1|0` (a search goes on from the other end). Anything else in a value means the default.
use super::super::codec::write_atomic;
use std::{cell::Cell, io::ErrorKind, path::PathBuf};
use winrust_common::style::{self, OwnStyle, Style};

thread_local! {
    static STATUS: Cell<bool> = const { Cell::new(true) };
    static WRAPS: Cell<bool> = const { Cell::new(true) };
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

/// What is asked at every paint or search is kept; the rest is read when it is needed.
pub fn load() {
    let text = read();
    STATUS.set(flag(&text, "status", true));
    WRAPS.set(flag(&text, "wrap_around", true));
}

pub fn status() -> bool {
    STATUS.get()
}

pub fn flip_status() {
    STATUS.set(!status());
    set("status", if status() { "1" } else { "0" });
}

pub fn wraps() -> bool {
    WRAPS.get()
}

pub fn flip_wraps() {
    WRAPS.set(!wraps());
    set("wrap_around", if wraps() { "1" } else { "0" });
}

pub fn recent() -> bool {
    flag(&read(), "recent", true)
}

pub fn in_tabs() -> bool {
    value(&read(), "files") != Some("window")
}

pub const THEMES: [&str; 4] = ["light", "dark", "system", "winrust"];

/// Which of `THEMES` holds: Notepad's own choice, else the look picked for all tools, else Windows 11 in the light or dark of Windows.
pub fn theme() -> usize {
    let picked = std::env::var_os("APPDATA").is_some_and(|d| PathBuf::from(d).join(r"WinRust\tools-style.txt").exists());
    theme_in(&read(), picked)
}

fn theme_in(text: &str, picked: bool) -> usize {
    value(text, "theme").and_then(|v| THEMES.iter().position(|t| *t == v)).unwrap_or(if picked { 3 } else { 2 })
}

pub fn own_style() -> OwnStyle {
    style_of(theme(), style::tools_style())
}

fn style_of(theme: usize, tools: OwnStyle) -> OwnStyle {
    [OwnStyle::Fixed(Style::Win11Light), OwnStyle::Fixed(Style::Win11Dark), OwnStyle::Windows, tools][theme]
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
    let at = |text, picked| style_of(theme_in(text, picked), tools);
    assert_eq!([at("", false), at("theme=blue", false), at("theme=system", true)], [OwnStyle::Windows; 3]);
    assert_eq!([at("", true), at("theme=blue", true), at("theme=winrust", false)], [tools; 3]);
    assert_eq!([at("theme=light", true), at("theme=dark", true)], [Style::Win11Light, Style::Win11Dark].map(OwnStyle::Fixed));
}
