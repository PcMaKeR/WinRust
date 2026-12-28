//! For tests: whole Notepads, each on a thread of its own, for all that one remembers belongs to its thread. They start as the
//! program does, close or are ended, and start again. Only the answers to questions are scripted.
use super::super::{close_tests::{ANSWER, PROMPTS, SESSION}, run, state::*, tabs::open};
use super::plain;
use crate::gui::*;
use std::{cell::RefCell, fs, path::{Path, PathBuf}, sync::mpsc::{Sender, channel}, thread::{JoinHandle, sleep, spawn}, time::Duration};
use windows_sys::Win32::{System::Threading::GetCurrentThreadId, UI::Input::Ime::ImmDisableIME};

const JOB: u32 = WM_APP + 99;
type Job = Box<dyn FnOnce() + Send>;

thread_local!(static READY: RefCell<Option<Sender<isize>>> = const { RefCell::new(None) });

/// In place of `gui::run`, which shows the window and remembers its place in the registry.
pub fn messages(h: HWND, _: &[(bool, u16, usize)]) {
    READY.take().unwrap().send(h as isize).unwrap();
    let mut m: MSG = unsafe { std::mem::zeroed() };
    while unsafe { GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) } > 0 {
        if m.message == JOB {
            unsafe { Box::from_raw(m.lParam as *mut Job)() };
        } else {
            unsafe { DispatchMessageW(&m) };
        }
    }
}

/// The files and the session of one test.
pub struct Dir(pub PathBuf);

impl Dir {
    pub fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("wr-keep-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir); // of a run that failed
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    /// A file whose text is its name.
    pub fn file(&self, name: &str) -> PathBuf {
        let p = self.0.join(name);
        fs::write(&p, name).unwrap();
        p
    }

    pub fn start_with(&self, file: Option<PathBuf>) -> Notepad {
        let (session, (tell, told)) = (self.0.join("session"), channel());
        let thread = spawn(move || {
            unsafe { ImmDisableIME(GetCurrentThreadId()) }; // or each focus waits 2 s once the first of these threads has ended
            SESSION.set(Some(session));
            READY.set(Some(tell));
            run(file);
            PROMPTS.get()
        });
        Notepad { h: told.recv().unwrap(), thread }
    }

    pub fn start(&self) -> Notepad {
        self.start_with(None)
    }

    /// Two windows, the first is the owner. Each has an unsaved text.
    pub fn two(&self) -> (Notepad, Notepad) {
        let (one, two) = (self.start(), self.start());
        one.write("bir");
        two.write("iki");
        (one, two)
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.join("session").join(name).exists()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct Notepad {
    pub h: isize,
    thread: JoinHandle<usize>,
}

impl Notepad {
    pub fn on<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static) -> T {
        let (tell, told) = channel();
        let job: Job = Box::new(move || tell.send(f()).unwrap());
        assert_ne!(unsafe { PostMessageW(self.h as HWND, JOB, 0, Box::into_raw(Box::new(job)) as isize) }, 0, "it is closed");
        told.recv().unwrap()
    }

    pub fn write(&self, s: &'static str) {
        self.on(move || send(edit(), EM_REPLACESEL, 1, w(s).as_ptr() as isize));
    }

    pub fn open(&self, p: &Path) {
        let p = p.to_path_buf();
        self.on(move || open(p));
    }

    pub fn answer(&self, id: i32) {
        self.on(move || ANSWER.set(id));
    }

    /// Each tab as `name:text`, an unsaved one with a star, the one in front in brackets.
    pub fn tabs(&self) -> Vec<String> {
        self.on(|| {
            let one = |(i, d): (usize, &Doc)| {
                let (e, name) = (d.edit as HWND, d.path.as_ref().map_or("".into(), |p| p.file_name().unwrap().to_string_lossy()));
                let s = format!("{}{name}:{}", if modified(e) { "*" } else { "" }, plain(e));
                if i == CUR.get() { format!("[{s}]") } else { s }
            };
            DOCS.with_borrow(Clone::clone).iter().enumerate().map(one).collect()
        })
    }

    pub fn save_timer(&self) {
        send(self.h as HWND, WM_TIMER, SAVE_TIMER, 0);
    }

    /// Its close button, and the user cancels: how often it asked.
    pub fn stays(&self) -> usize {
        send(self.h as HWND, WM_CLOSE, 0, 0);
        self.on(|| PROMPTS.take())
    }

    /// Its close button: how often it asked.
    pub fn close(self) -> usize {
        send(self.h as HWND, WM_CLOSE, 0, 0);
        self.ended()
    }

    pub fn ended(self) -> usize {
        for _ in 0..2000 {
            if self.thread.is_finished() {
                return self.thread.join().unwrap();
            }
            sleep(Duration::from_millis(10));
        }
        panic!("the window stays open");
    }

    /// The process is ended: nothing is asked and nothing is saved.
    pub fn kill(self) {
        self.on(|| unsafe { DestroyWindow(main_h()) });
        self.ended();
    }
}
