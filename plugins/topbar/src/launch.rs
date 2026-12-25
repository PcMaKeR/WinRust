//! topbar: starting our other programs and media keys.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

/// `rel` in Program Files, as Windows reports the folder: the environment of the elevated bar is the user's to change.
pub(crate) fn program_file(rel: &str) -> PathBuf {
    PathBuf::from(i18n::launch::program_files_dir()).join(rel)
}

/// The junk remover (purge, installed on request): lists what it would delete and asks for YES in its own elevated console.
pub(crate) fn purge_installed() -> bool {
    program_file(r"purge\purge.exe").is_file()
}

pub(super) unsafe fn open_purge() {
    let exe = program_file(r"purge\purge.exe");
    ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&exe.to_string_lossy()).as_ptr(), wide("--ask").as_ptr(), null(), SW_SHOWNORMAL);
}

pub(super) unsafe fn open_cleaner() {
    let exe = program_file(r"rtaskmgr\rs-du.exe");
    if exe.is_file() {
        ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&exe.to_string_lossy()).as_ptr(), wide("C: --clean --ask").as_ptr(), null(), SW_SHOWNORMAL);
    }
}

pub(super) unsafe extern "system" fn find_launcher(h: HWND, lp: LPARAM) -> i32 {
    let mut cls = [0u16; 32];
    let n = GetClassNameW(h, cls.as_mut_ptr(), 32).max(0) as usize;
    if String::from_utf16_lossy(&cls[..n]) == "rs_launcher" {
        *(lp as *mut HWND) = h;
        return 0;
    }
    1
}

/// Asks the running rs-launcher to show itself by sending the message its Alt+Space hotkey produces.
/// Faking the key presses did not reliably reach it from this (elevated) process. false = it is not running.
pub(super) unsafe fn open_launcher() -> bool {
    let mut h: HWND = null_mut();
    EnumWindows(Some(find_launcher), &mut h as *mut _ as LPARAM);
    if h.is_null() {
        return false;
    }
    AllowSetForegroundWindow(u32::MAX); // else no focus, so no click-outside close (#292)
    PostMessageW(h, WM_HOTKEY, 1, (MOD_ALT | MOD_NOREPEAT) as isize | ((VK_SPACE as isize) << 16));
    true
}

/// Windows Terminal when its app execution alias exists, else PowerShell.
fn terminal_exe() -> String {
    let wt = std::env::var_os("LOCALAPPDATA")
        .map(|b| PathBuf::from(b).join(r"Microsoft\WindowsApps\wt.exe"))
        .filter(|p| std::fs::symlink_metadata(p).is_ok_and(|m| !m.is_dir())); // an app alias: is_file() cannot follow it
    match wt {
        Some(p) => p.to_string_lossy().into_owned(),
        None => i18n::launch::system_program("powershell"),
    }
}

pub(crate) unsafe fn open_terminal() {
    open(&wide(&terminal_exe()));
}

pub(super) fn winx_label(&(ru, en, ja, pt, zh, _): &WinX) -> &'static str {
    winrust_common::tables::extra(en, t!(ru, en, ja: ja, pt: pt, zh: zh))
}

fn winx_file() -> PathBuf {
    appdata_file(OPTS[Opt::WinxHidden as usize].1)
}

/// The Win+X items the user switched off: a target of `WINX_TOOLS` or `WINX_POWER` per line, "" without the file.
pub(super) fn winx_hidden() -> String {
    std::fs::read_to_string(winx_file()).unwrap_or_default()
}

pub(super) fn winx_hides(hidden: &str, to: &str) -> bool {
    hidden.lines().any(|l| l.trim() == to)
}

/// The list with the item `to` switched over; lines that name no item go.
pub(super) fn winx_flipped(hidden: &str, to: &str) -> String {
    let all = WINX_TOOLS.iter().chain(WINX_POWER.iter()).map(|row| row.5);
    all.filter(|t| winx_hides(hidden, t) != (*t == to)).map(|t| format!("{t}\n")).collect()
}

pub(super) fn winx_flip(to: &str) {
    let text = winx_flipped(&winx_hidden(), to);
    let _ = i18n::launch::as_user(|| std::fs::write(winx_file(), text));
}

/// The items the Win+X menu shows, each with its letter; true = a divider above: the first power item under the tools.
pub(super) fn winx_items(hidden: &str, hibernate: bool) -> Vec<(&'static WinX, &'static str, bool)> {
    let shows = |to: &str| !winx_hides(hidden, to) && (to != "!hibernate" || hibernate); // hibernation off in Windows: the item would do nothing (#458)
    let tools = WINX_TOOLS.iter().filter(|row| shows(row.5)).count();
    WINX_TOOLS.iter().chain(WINX_POWER.iter()).zip(WINX_KEYS).filter(|(row, _)| shows(row.5)).enumerate().map(|(i, (row, key))| (row, key, i > 0 && i == tools)).collect()
}

/// rs-launcher's card modes: the WM_HOTKEY ids of its own hotkeys.
pub(crate) const LAUNCHER_SEARCH: usize = 1;
pub(crate) const LAUNCHER_RUN: usize = 2;
pub(crate) const LAUNCHER_STORE: usize = 3;

/// Opens rs-launcher's card (`launcher_hwnd`) in a mode. The card must take the keyboard, or the typing goes to the window
/// below: its process may come to the front.
pub(crate) unsafe fn show_launcher(h: HWND, mode: usize) {
    crate::run::allow_fg(h);
    PostMessageW(h, WM_HOTKEY, mode, 0);
}

/// Right-click menu of the Start button (Win+X): opens at screen x `cx`.
pub(super) unsafe fn start_menu(cx: i32) {
    let (mut items, mut targets, mut letters) = (Vec::new(), Vec::new(), Vec::new());
    let update = crate::mac() && crate::mac::update_waits(); // a Windows update waits for the restart (the macOS style)
    for (row, k, line) in winx_items(&winx_hidden(), winrust_common::power::can_hibernate()) {
        let to = row.5;
        let it = match to {
            "!restart" if update => fly::MItem::new(t!("Обновить и перезагрузить", "Update and restart", tw: "更新並重新啟動", zh: "更新并重启", es: "Actualizar y reiniciar", uk: "Оновити та перезавантажити", fr: "Mettre à jour et redémarrer", de: "Aktualisieren und neu starten", tr: "Güncelle ve yeniden başlat")),
            "!shutdown" if update => fly::MItem::new(t!("Обновить и выключить", "Update and shut down", tw: "更新並關機", zh: "更新并关机", es: "Actualizar y apagar", uk: "Оновити та завершити роботу", fr: "Mettre à jour et arrêter", de: "Aktualisieren und herunterfahren", tr: "Güncelle ve kapat")),
            _ => fly::MItem::new(winx_label(row)),
        };
        items.push(if line { it.sep() } else { it });
        targets.push(to);
        letters.push(k);
    }
    if items.is_empty() {
        return; // every item is switched off
    }
    let head = (null_mut(), "\u{E700}", t!("Пуск", "Start", ja: "開始", pt: "Iniciar", zh: "启动", es: "Iniciar", fr: "Démarrer", tr: "Başlat", tw: "開始", uk: "Пуск").to_string(), String::new());
    fly::menu(cx, Some(head), items, move |i| {
        let Some(&to) = targets.get(i) else { return };
        let quiet = |c: &mut Command| { let _ = c.creation_flags(NO_WINDOW).spawn(); };
        match to {
            "!term" => open_terminal(),
            "!termadmin" => fly::Launcher::File(wide(&terminal_exe())).launch(), // Windows asks first
            "!run" => run_box(),
            "!desktop" => winrust_common::desktop::toggle(),
            "!taskview" => keys(&[VK_LWIN, VK_TAB]), // virtual desktops (#83)
            "!lock" => if ask_power(0) { quiet(Command::new("rundll32.exe").args(["user32.dll,LockWorkStation"])) },
            "!sleep" => if ask_power(1) { fly::sleep_now() },
            "!hibernate" => if ask_power(4) { quiet(Command::new("shutdown").arg("/h")) },
            "!restart" => if ask_power(2) && !(update && crate::mac::power_with_update(true)) { quiet(Command::new("shutdown").args(winrust_common::power::Action::Restart.shutdown_args().unwrap_or(&["/r", "/t", "0"]))) },
            "!shutdown" => if ask_power(3) && !(update && crate::mac::power_with_update(false)) { quiet(Command::new("shutdown").args(winrust_common::power::Action::ShutDown.shutdown_args().unwrap_or(&["/s", "/t", "0"]))) },
            _ => open(&wide(to)),
        }
    });
    fly::menu_keys(letters);
}

pub(super) unsafe fn open_file_manager(exe: &std::path::Path, new_window: bool) {
    AllowSetForegroundWindow(u32::MAX);
    i18n::files::Target::Default.launch(exe, new_window);
}

/// Extracts the `APPCOMMAND_*` code from a `WM_APPCOMMAND` / `HSHELL_APPCOMMAND` `lParam`.
pub(super) fn appcommand_of(lp: LPARAM) -> u32 {
    (((lp as usize >> 16) & 0xFFFF) & !(FAPPCOMMAND_MASK as usize)) as u32
}

/// Dispatches shell-level media and launch `APPCOMMAND_*` keys when Explorer is not running (#572).
pub(super) unsafe fn handle_appcommand(hwnd: HWND, cmd: u32) -> bool {
    match cmd {
        APPCOMMAND_VOLUME_UP => { crate::popups::request_vol_osd(); PostMessageW(hwnd, VOLKEY, 0, 0); true }
        APPCOMMAND_VOLUME_DOWN => { crate::popups::request_vol_osd(); PostMessageW(hwnd, VOLKEY, 1, 0); true }
        APPCOMMAND_VOLUME_MUTE => { crate::popups::request_vol_osd(); PostMessageW(hwnd, VOLKEY, 2, 0); true }
        APPCOMMAND_MEDIA_PREVIOUSTRACK => { quick::media(0); true }
        APPCOMMAND_MEDIA_PLAY_PAUSE => { quick::media(1); true }
        APPCOMMAND_MEDIA_NEXTTRACK => { quick::media(2); true }
        APPCOMMAND_MEDIA_STOP => { quick::media(3); true }
        APPCOMMAND_MEDIA_PLAY => { quick::media(4); true }
        APPCOMMAND_MEDIA_PAUSE => { quick::media(5); true }
        APPCOMMAND_LAUNCH_APP2 => { open(&wide("calc.exe")); true }
        APPCOMMAND_LAUNCH_APP1 => { open(&wide(winrust_common::THIS_PC)); true }
        APPCOMMAND_LAUNCH_MAIL => { open(&wide("mailto:")); true }
        APPCOMMAND_BROWSER_SEARCH => open_launcher(),
        _ => false,
    }
}
