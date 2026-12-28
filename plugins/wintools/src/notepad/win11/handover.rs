//! A file opened in a file manager goes into a tab of the Notepad that is open already, unless the gear's menu says otherwise.
use super::super::{state::*, tabs::{WM_SHOW_ME, open}};
use super::{keep::WAITED, options, tab_proc};
use crate::gui::*;
use std::{cell::{Cell, RefCell}, ffi::OsString, os::windows::ffi::{OsStrExt, OsStringExt}, path::{Path, PathBuf}};
use windows_sys::Win32::{Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute}, System::{DataExchange::COPYDATASTRUCT, SystemInformation::GetTickCount, Threading::GetCurrentThreadId}};
use winrust_common::proc;

const MAGIC: usize = 0x5752_4E51; // WM_COPYDATA's dwData; the number before it is upstream's "is this file open in you?"
const MOST: usize = 64 << 10; // bytes
pub const LATEST: u32 = 1900; // ms: whoever asks waits for 2000 and then does it alone, so a later answer would do it twice
pub const OPEN: u32 = WM_APP + 60; // posted to ourselves

thread_local! {
    static WAITING: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    pub static CLOSING: Cell<bool> = const { Cell::new(false) }; // the window closes, and what it took now would go with it
}

/// The Notepad windows of this desktop, the front one first. All at once: a walk with FindWindowExW ends early where one closes.
pub fn notepads() -> Vec<HWND> {
    unsafe extern "system" fn notepad(h: HWND, all: LPARAM) -> i32 {
        let mut class = [0u16; 32];
        unsafe { GetClassNameW(h, class.as_mut_ptr(), 32) };
        if from_w(&class) == "wintools-notepad" {
            unsafe { &mut *(all as *mut Vec<HWND>) }.push(h);
        }
        1
    }
    let mut all = Vec::new();
    unsafe { EnumWindows(Some(notepad), &raw mut all as LPARAM) };
    all
}

/// Those that start a program and go on. Another one may wait until the file is closed, as git does: it needs a process of its own.
fn file_manager(exe: &str) -> bool {
    ["explorer.exe", "rust-explorer.exe", "arke.exe"].iter().any(|m| exe.eq_ignore_ascii_case(m))
}

/// Notepad was started with the file `p`: whether one that runs already takes it.
pub fn to_running(p: &Path) -> bool {
    let ids = proc::parent_ids();
    let parent = ids.get(&std::process::id()).filter(|id| ids.contains_key(id)); // one that has ended waits for nothing
    let goes_on = parent.and_then(|&id| proc::exe_name(id)).is_some_and(|exe| file_manager(&exe));
    if parent.is_some() && !goes_on {
        WAITED.set(Some(p.into()));
    }
    if !goes_on || !options::in_tabs() || !p.is_file() || proc::elevated() {
        return false;
    }
    let here = |&h: &HWND| {
        let mut cloaked = 0u32; // on another virtual desktop
        unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4) };
        cloaked == 0
    };
    let Some(h) = notepads().into_iter().find(here) else { return false };
    let (packed, mut pid, mut taken) = (pack(unsafe { GetTickCount() }, p), 0, 0);
    let c = COPYDATASTRUCT { dwData: MAGIC, cbData: packed.len() as u32, lpData: packed.as_ptr().cast_mut().cast() };
    unsafe {
        GetWindowThreadProcessId(h, &mut pid);
        AllowSetForegroundWindow(pid);
        SendMessageTimeoutW(h, WM_COPYDATA, 0, &raw const c as isize, SMTO_ABORTIFHUNG, 2000, &mut taken) != 0 && taken == 1
    }
}

/// When it is sent, then the path.
fn pack(now: u32, p: &Path) -> Vec<u8> {
    now.to_le_bytes().into_iter().chain(p.as_os_str().encode_wide().flat_map(u16::to_le_bytes)).collect()
}

fn unpack(bytes: &[u8]) -> Option<(u32, PathBuf)> {
    let (sent, path) = bytes.split_first_chunk().filter(|_| bytes.len() <= MOST && bytes.len().is_multiple_of(2))?;
    let path: Vec<u16> = path.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    let path = PathBuf::from(OsString::from_wide(&path));
    path.is_absolute().then_some((u32::from_le_bytes(*sent), path))
}

/// Nothing that comes from outside may open a tab under a question, in a menu, while something is dragged or when the window closes.
pub fn free() -> bool {
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..unsafe { std::mem::zeroed() } };
    let busy = GUI_INMENUMODE | GUI_POPUPMENUMODE | GUI_SYSTEMMENUMODE | GUI_INMOVESIZE;
    unsafe { !CLOSING.get() && IsWindowEnabled(main_h()) != 0 && GetGUIThreadInfo(GetCurrentThreadId(), &mut g) != 0 && g.flags & busy == 0 && !tab_proc::held() }
}

/// WM_COPYDATA. 1: the file will open here, but not before the answer is out, for a box about it would keep the other one waiting.
/// None: the message is upstream's.
pub fn asked(lp: LPARAM) -> Option<LRESULT> {
    let c = unsafe { &*(lp as *const COPYDATASTRUCT) };
    if c.dwData != MAGIC {
        return None;
    }
    let bytes = if c.lpData.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(c.lpData.cast(), c.cbData as usize) } };
    let in_time = |sent| unsafe { GetTickCount() }.wrapping_sub(sent) <= LATEST;
    let Some((_, p)) = unpack(bytes).filter(|(sent, p)| p.is_file() && free() && in_time(*sent)) else { return Some(0) };
    WAITING.with_borrow_mut(|all| all.push(p));
    again();
    Some(1)
}

/// What was in the way of the files has ended.
pub fn again() {
    if !WAITING.with_borrow(Vec::is_empty) {
        unsafe { PostMessageW(main_h(), OPEN, 0, 0) };
    }
}

/// `OPEN`.
pub fn open_waiting() {
    if !free() {
        return; // `again` comes
    }
    let files = WAITING.take();
    if !files.is_empty() {
        send(main_h(), WM_SHOW_ME, 0, 0); // first: a box about a file is to be seen
    }
    files.into_iter().for_each(open);
}

#[cfg(test)]
mod tests {
    use super::{super::{drop_menu, tab_proc::tests::with_tabs}, *};

    #[test]
    fn a_path_comes_whole_or_not_at_all() {
        let p = Path::new(r"C:\Belgeler\ışık 🙂.txt");
        assert_eq!(unpack(&pack(7, p)), Some((7, p.into())));
        for bad in [r"Belgeler\a.txt", r"\a.txt", "C:a.txt", ""] {
            assert_eq!(unpack(&pack(7, Path::new(bad))), None, "{bad}");
        }
        let (odd, long) = ([pack(7, p), vec![0]].concat(), Path::new(r"C:\").join("a".repeat(MOST / 2)));
        assert_eq!([unpack(&odd), unpack(&pack(7, &long)), unpack(&[1, 2])], [None, None, None]);
    }

    #[test]
    fn only_the_three_file_managers_do_not_wait() {
        assert!(["explorer.exe", "Explorer.EXE", "rust-explorer.exe", "arke.exe"].into_iter().all(file_manager));
        assert!(!["git.exe", "cmd.exe", "xexplorer.exe", ""].into_iter().any(file_manager));
    }

    fn pump() {
        let mut m: MSG = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe { DispatchMessageW(&m) };
        }
    }

    #[test]
    fn a_file_opens_in_a_tab_once_nothing_is_in_the_way() {
        let dir = std::env::temp_dir().join(format!("wr-handover-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let file = |name: &str| {
            let p = dir.join(name);
            std::fs::write(&p, name).unwrap();
            p
        };
        let ask = |p: &Path, age: u32| {
            let packed = pack(unsafe { GetTickCount() }.wrapping_sub(age), p);
            let c = COPYDATASTRUCT { dwData: MAGIC, cbData: packed.len() as u32, lpData: packed.as_ptr().cast_mut().cast() };
            send(main_h(), WM_COPYDATA, 0, &raw const c as isize)
        };
        let open = || {
            pump();
            DOCS.with_borrow(|d| d.iter().filter_map(|d| Some(d.path.as_ref()?.file_name()?.to_str()?.to_owned())).collect::<Vec<_>>())
        };
        with_tabs(1, |tabs| {
            let (h, tab) = (main_h(), tabs[0] as HWND);
            let a = file("a");
            assert_eq!((ask(&a, 0), doc().path), (1, None), "not inside the message");
            assert_eq!(open(), ["a"]);
            let b = file("b");
            assert_eq!([ask(&b, 2000), ask(&dir.join("c"), 0), ask(&dir, 0)], [0; 3], "too late, not there, a folder");
            unsafe { EnableWindow(h, 0) };
            assert_eq!(ask(&b, 0), 0, "under a question");
            unsafe { EnableWindow(h, 1) };
            CLOSING.set(true);
            assert_eq!(ask(&b, 0), 0, "it closes");
            CLOSING.set(false);
            send(tab, WM_LBUTTONDOWN, 0, 0x10_0010);
            assert_eq!(ask(&b, 0), 0, "a tab is dragged");
            send(tab, WM_LBUTTONUP, 0, 0x10_0010);
            assert_eq!(open(), ["a"]);

            assert_eq!(ask(&b, 0), 1);
            unsafe { EnableWindow(h, 0) };
            assert_eq!(open(), ["a"], "a question came first");
            unsafe { EnableWindow(h, 1) };
            assert_eq!(open(), ["a", "b"]);

            assert_eq!(ask(&file("c"), 0), 1);
            (0..3).for_each(|_| unsafe { PostMessageW(h, WM_KEYDOWN, VK_ESCAPE as usize, 0); });
            drop_menu(0); // it meets the file first, then ends
            assert_eq!(DOCS.with_borrow(Vec::len), 2);
            assert_eq!(open(), ["a", "b", "c"]);
            assert_eq!((ask(&a, 0), open().len(), CUR.get()), (1, 3, 0), "it is open: its tab comes to the front");
        });
        std::fs::remove_dir_all(dir).unwrap();
    }
}
