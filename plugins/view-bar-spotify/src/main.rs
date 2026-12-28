//! View Bar Spotify, por jefimdev: o que esta tocando, dentro da barra do WinRust.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app; mod backdrop; mod bars; mod clip; mod cover; mod customize; mod design; mod gfx; mod gpu; mod hotkeys; mod media; mod mirror; mod scene; mod settings; mod theme; mod title; mod tr; mod volume; mod widget;

use std::{io::Write, sync::OnceLock};
use windows::{Win32::{Globalization::GetUserDefaultUILanguage, System::Threading::*, UI::HiDpi::*}, core::*};

/// Portugues, turco (tr.rs) ou, no resto, ingles.
pub fn t<'a>(en: &'a str, pt: &'a str) -> &'a str {
    static LANG: OnceLock<String> = OnceLock::new();
    match LANG.get_or_init(|| lang(&theme::read("lang.txt"), unsafe { GetUserDefaultUILanguage() })).as_str() {
        "pt" => pt,
        "tr" => tr::TR.iter().find(|p| p.0 == en).map_or(en, |p| p.1),
        _ => en,
    }
}
/// The same rule as WinRust: its lang.txt, else the language of Windows.
fn lang(file: &str, windows: u16) -> String { file.get(..2).map_or_else(|| match windows & 0x3FF { 0x16 => "pt", 0x1F => "tr", _ => "en" }.into(), str::to_lowercase) }

/// "50%" and "-50%"; in Turkish "%50" and "-%50".
pub fn percent(v: f64) -> String { signed(t("{}%", "{}%"), v) }
fn signed(text: &str, v: f64) -> String { format!("{}{}", if v < 0.0 { "-" } else { "" }, text.replace("{}", &format!("{:.0}", v.abs()))) }

/// errors.log ao lado do programa, no maximo uns 64 KB. So o lugar do erro, nunca nome de musica ou de pasta.
pub fn log(text: &str) {
    let path = settings::dir().join("errors.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 58_000) { let _ = std::fs::remove_file(&path); }
    let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) { let _ = writeln!(f, "{when} v{} {text}", env!("CARGO_PKG_VERSION")); }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let back = args.iter().position(|a| a == "--fundo").map(|i| args.get(i + 1).and_then(|p| p.parse().ok()).unwrap_or(0));
    unsafe {
        if args.iter().any(|a| a == "--close") {
            if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, w!("ViewBarSpotify.rust.close")) { let _ = SetEvent(e); }
            return;
        }
        if let Some(i) = args.iter().position(|a| a == "--style") { settings::set_glass(args.get(i + 1).is_some_and(|s| s == "glass")) }
        if back.is_none() && !bars::single(w!("ViewBarSpotify.rust")) { return }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }
    let born = std::time::Instant::now();
    std::panic::set_hook(Box::new(move |p| {
        if let Some(l) = p.location() { log(&format!("panic {}:{}", l.file().rsplit(['\\', '/']).next().unwrap_or(""), l.line())) }
        // fecha e abre de novo, so se ja durou 1 min, para nao virar um ciclo
        if back.is_none() && born.elapsed().as_secs() > 60 && let Ok(exe) = std::env::current_exe() { let _ = std::process::Command::new(exe).spawn(); }
        std::process::exit(1);
    }));
    if let Err(e) = back.map_or_else(app::run, backdrop::run) { log(&format!("start {:?}", e.code())) }
}
