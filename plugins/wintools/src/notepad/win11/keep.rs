//! Whichever window closes, its tabs are kept. Upstream's session belongs to one window, the owner. Any other one saves its tabs in a
//! folder of its own inside the session's, in the same files, and when it closes it gives them to the owner. If there is none the
//! folder stays and the next start takes it in; so it does after a shutdown or when a process was ended.
use super::super::{session::*, session_store::*, state::*, tabs::*};
use super::{handover::{LATEST, free, notepads}, plain};
use crate::gui::*;
use std::{cell::RefCell, fs, path::{Path, PathBuf}};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use winrust_common::proc;

pub const TAKE: u32 = WM_APP + 61; // sent to every Notepad window; what it answers stands at `take`

thread_local! {
    static OWN: RefCell<Option<(usize, SessionLock)>> = const { RefCell::new(None) }; // the number of this window's folder
    pub static WAITED: RefCell<Option<PathBuf>> = const { RefCell::new(None) }; // the file it was started with, if who did that may wait for it
}

fn folder(session: &Path, n: usize) -> PathBuf {
    session.join(format!("window-{n}"))
}

/// The folders of all windows, those that live too. The one saved last comes last.
fn folders(session: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(session).into_iter().flatten().flatten();
    let mut all: Vec<_> = all.filter(|e| e.file_name().to_string_lossy().starts_with("window-")).map(|e| e.path()).collect();
    all.sort_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok());
    all
}

/// The list of its tabs goes first: a file that cannot be deleted after it brings nothing back.
fn remove(dir: &Path) {
    clear_session_in(dir);
    let _ = fs::remove_dir_all(dir);
}

/// Where this window saves its tabs.
pub fn saves_in(session: PathBuf) -> Option<PathBuf> {
    if OWNS_SESSION.get() {
        return Some(session);
    }
    OWN.with_borrow_mut(|own| {
        if own.is_none() {
            // a folder that is there already waits for the next start
            *own = (1..1000).find_map(|n| claim(&folder(&session, n)).filter(|_| !folder(&session, n).exists()).map(|lock| (n, lock)));
        }
        own.as_ref().map(|(n, _)| folder(&session, *n))
    })
}

fn own() -> Option<usize> {
    OWN.with_borrow(|own| own.as_ref().map(|o| o.0))
}

/// Nothing of this window is to come back.
pub fn clear(session: &Path) {
    if OWNS_SESSION.get() {
        clear_session_in(session);
    } else if let Some(n) = own() {
        remove(&folder(session, n));
    }
}

/// Tabs will not be kept any more. The windows have theirs; what nobody has seen since its window went comes into this one. False:
/// the session itself has no owner and cannot be read now, so nothing is deleted.
pub fn clear_all(session: &Path) -> bool {
    if !OWNS_SESSION.get() && claim(session).is_some() && !add(session, &mut None) && session.join(MANIFEST_FILE).exists() {
        return false;
    }
    take_left();
    folders(session).iter().filter(|dir| claim(dir).is_none()).for_each(|dir| remove(dir));
    true
}

/// WM_DESTROY: tabs that another window gives away now would go down with this one, and its own folder is free for the next start.
pub fn over() {
    OWNS_SESSION.set(false);
    OWN.set(None);
}

/// The tab here that has all there is in `t`.
fn here(t: &LoadedTab) -> Option<usize> {
    if let (Some(p), false) = (&t.path, t.modified) {
        return tab_of(p);
    }
    let key = |p: &Option<PathBuf>| p.as_deref().map(same_key);
    let same = |d: &Doc| {
        let e = d.edit as HWND;
        (d.enc, d.lf, modified(e)) == (t.enc, t.lf, t.modified) && key(&d.path) == key(&t.path) && t.text == Some(plain(e))
    };
    DOCS.with_borrow(Clone::clone).iter().position(same)
}

/// The tabs saved in `dir` are added after those of this window; `front` becomes the one that was in front there. False: something
/// could not be read, and none is added.
fn add(dir: &Path, front: &mut Option<usize>) -> bool {
    let Some(saved) = load_session_in(dir).filter(|s| !s.incomplete) else { return false };
    RESTORING.set(true);
    for (i, t) in saved.tabs.into_iter().enumerate() {
        if t.path.is_none() && t.text.as_deref() == Some("") {
            continue;
        }
        // the numbers are those of files in `dir`
        let at = here(&t).or_else(|| restore_tab(LoadedTab { text_id: 0, base_id: 0, ..t }).then(|| DOCS.with_borrow(Vec::len) - 1));
        if i == saved.active {
            *front = at.or(*front);
        }
    }
    RESTORING.set(false);
    true
}

/// Notepad starts: the tabs of windows that ended with no owner to give them to come into this one. True: there were some.
pub fn take_left() -> bool {
    let Some(session) = session_dir().filter(|d| enabled_in(d)) else { return false };
    let Some(_io) = lock_session_io(&session) else { return false };
    let (before, mut front) = (DOCS.with_borrow(Vec::len), None);
    // who holds the claim to a folder lives
    let left: Vec<_> = folders(&session).into_iter().filter_map(|dir| Some((claim(&dir)?, dir))).filter(|(_, dir)| add(dir, &mut front)).collect();
    if let Some(i) = front {
        switch(i);
    }
    // where saving fails they stay too; the next start sees that it has them already
    if !left.is_empty() && (DOCS.with_borrow(Vec::is_empty) || persist_session()) {
        left.iter().for_each(|(_, dir)| remove(dir));
    }
    DOCS.with_borrow(Vec::len) > before
}

/// `TAKE`: another window closes. 0 = this one is not the owner, 1 = its tabs are here and saved, 2 = not now.
pub fn take(wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(session) = session_dir().filter(|d| OWNS_SESSION.get() && dir_hash(d) as isize == lp) else { return 0 };
    // while it starts, its own saved tabs are not all here, and saving would lose them
    let starts = RESTORING.get() || DOCS.with_borrow(Vec::is_empty);
    if starts || !free() || (wp >> 16 & 1 != 0) != proc::elevated() {
        return 2;
    }
    let Some(_io) = lock_session_io(&session) else { return 2 };
    if unsafe { GetTickCount() }.wrapping_sub((wp >> 32) as u32) > LATEST {
        return 2;
    }
    let (dir, front, before) = (folder(&session, wp & 0xFFFF), CUR.get(), DOCS.with_borrow(Vec::len));
    let done = add(&dir, &mut None) && persist_session();
    if done {
        remove(&dir);
    } else {
        let new = DOCS.with_borrow_mut(|d| d.split_off(before));
        CUR.set(front); // before the windows go: they send messages that look the current tab up
        for d in new {
            unsafe {
                DestroyWindow(d.edit as HWND);
                DestroyWindow(d.tab as HWND);
            }
        }
        layout();
    }
    switch(front);
    if done { 1 } else { 2 }
}

/// This window closes and has saved its tabs. True: they will be seen again, in the owner's window now or at the next start.
pub fn given_away() -> bool {
    if OWNS_SESSION.get() {
        return true;
    }
    let (Some(session), Some(n)) = (session_dir(), own()) else { return false };
    let mut unsure = false;
    for h in notepads() {
        let wp = n | usize::from(proc::elevated()) << 16 | (unsafe { GetTickCount() } as usize) << 32;
        let mut said = 0;
        let told = h == main_h() || unsafe { SendMessageTimeoutW(h, TAKE, wp, dir_hash(&session) as isize, SMTO_ABORTIFHUNG, 2000, &mut said) } != 0;
        if said == 1 {
            return true;
        }
        unsure |= said != 0 || !told && unsafe { IsWindow(h) } != 0;
    }
    // with an owner that did not take them they would stay unseen. One that was slow has them after all, and one that says nothing may be none
    !unsure || lock_session_io(&session).is_some_and(|_io| !folder(&session, n).exists()) || claim(&session).is_some()
}

/// The window closes, and the file it was started with goes as when its tab is closed, if who started it may wait for it: unsaved
/// text is asked about. A saved one is not given to the owner either: the next start with this file would find it open there and
/// end at once, which git takes for "done". False: the user wants to go on, or the window went with its last tab.
pub fn close_waited() -> bool {
    let at = || {
        let key = WAITED.with_borrow(|p| p.as_deref().map(same_key))?;
        let goes = |d: &Doc| modified(d.edit as HWND) || !OWNS_SESSION.get() && enabled();
        DOCS.with_borrow(Clone::clone).iter().position(|d| d.path.as_deref().is_some_and(|p| same_key(p) == key) && goes(d))
    };
    while let Some(i) = at() {
        let tabs = DOCS.with_borrow(Vec::len);
        close_tab(i);
        if [0, tabs].contains(&DOCS.with_borrow(Vec::len)) {
            return false;
        }
    }
    true
}
