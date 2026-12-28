use super::super::{session::*, state::*, tabs::*};
use super::{handover::free, keep::TAKE, whole::{Dir, Notepad}};
use crate::gui::*;
use std::{fs, os::windows::fs::OpenOptionsExt};
use windows_sys::Win32::{Foundation::CloseHandle, System::{SystemInformation::GetTickCount, Threading::CreateEventW}};
use winrust_common::proc;

#[test]
fn a_closed_window_comes_back_as_it_was() {
    let dir = Dir::new("one");
    let (b, bytes) = (dir.0.join("b"), "\u{FEFF}b\nb\n".as_bytes());
    fs::write(&b, bytes).unwrap();
    let one = dir.start();
    one.write("not");
    one.open(&dir.file("a"));
    one.open(&b);
    one.write("x");
    one.open(&dir.file("c"));
    one.on(|| switch(2));
    let tabs = ["*:not", "a:a", "[*b:xb\nb\n]", "c:c"];
    assert_eq!(one.tabs(), tabs);
    assert_eq!(one.close(), 0);
    let one = dir.start();
    assert_eq!(one.tabs(), tabs);
    assert_eq!(one.on(|| doc().disk.map(|b| b.to_vec())).unwrap(), bytes, "or saving would ask who changed the file");
    assert!(one.on(|| save(false)));
    assert_eq!(fs::read(&b).unwrap(), "\u{FEFF}xb\nb\n".as_bytes());
    one.close();
}

#[test]
fn a_second_window_gives_its_tabs_to_the_first() {
    let dir = Dir::new("two");
    let (a, b) = (dir.file("a"), dir.file("b"));
    let (one, two) = (dir.start(), dir.start());
    for (n, s) in [(&one, "1"), (&two, "2")] {
        n.open(&a);
        n.open(&b);
        n.write(s);
    }
    one.on(|| switch(0));
    two.open(&dir.file("c"));
    two.on(new_tab);
    two.write("not");
    two.on(new_tab);
    assert_eq!(two.close(), 0);
    let tabs = ["[a:a]", "*b:1b", "*b:2b", "c:c", "*:not"];
    assert_eq!(one.tabs(), tabs);
    assert!(!dir.has("window-1"));
    assert_eq!(one.close(), 0);
    let one = dir.start();
    assert_eq!(one.tabs(), tabs);
    one.close();
}

#[test]
fn a_second_window_that_closes_last_comes_back_too() {
    let dir = Dir::new("last");
    let (one, two) = dir.two();
    two.save_timer();
    assert_eq!(one.close(), 0);
    let one = dir.start();
    assert_eq!(one.tabs(), ["[*:bir]"], "the other one is still open");
    assert_eq!((one.close(), two.close()), (0, 0));
    for _ in 0..2 {
        let one = dir.start();
        assert_eq!(one.tabs(), ["*:bir", "[*:iki]"]);
        assert!(!dir.has("window-1"));
        one.close();
    }
}

#[test]
fn windows_that_close_at_once_lose_nothing() {
    for round in 0..10 {
        let dir = Dir::new(&format!("both{round}"));
        let (one, two) = dir.two();
        for h in if round % 2 == 0 { [one.h, two.h] } else { [two.h, one.h] } {
            unsafe { PostMessageW(h as HWND, WM_CLOSE, 0, 0) };
        }
        assert_eq!((one.ended(), two.ended()), (0, 0));
        let one = dir.start();
        let mut tabs: Vec<_> = one.tabs().iter().map(|t| t.trim_matches(['[', ']']).to_string()).collect();
        tabs.sort();
        assert_eq!(tabs, ["*:bir", "*:iki"]);
        one.close();
    }
}

#[test]
fn text_the_first_window_cannot_keep_is_asked_about() {
    let dir = Dir::new("no");
    let (one, two) = dir.two();
    let same = |what: &str| assert_eq!((two.stays(), two.tabs(), one.tabs()), (1, vec!["[*:iki]".into()], vec!["[*:bir]".to_string()]), "{what}");
    one.on(|| unsafe { EnableWindow(main_h(), 0) });
    same("it asks something itself");
    let three = dir.start();
    three.write("üç");
    three.answer(IDNO);
    assert_eq!((three.close(), dir.has("window-1"), dir.has("window-2")), (1, true, false), "thrown away");
    one.on(|| unsafe { EnableWindow(main_h(), 1) });
    one.on(|| RESTORING.set(true));
    same("it has not all its own yet");
    one.on(|| RESTORING.set(false));
    one.save_timer();
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(dir.0.join("session").join("session.tsv")).unwrap();
    same("it cannot save");
    drop(held);
    assert!(two.on(free), "it stays, so a file may open in it again");
    let take = |n: &Notepad, age: u32, other: bool| {
        n.on(move || {
            let sent = unsafe { GetTickCount() }.wrapping_sub(age) as usize;
            send(main_h(), TAKE, 1 | usize::from(proc::elevated() != other) << 16 | sent << 32, dir_hash(&session_dir().unwrap()) as isize)
        })
    };
    assert_eq!([take(&one, 2000, false), take(&one, 0, true), take(&two, 0, false)], [2, 2, 0], "late, with other rights, not the owner");
    assert_eq!(two.close(), 0);
    assert_eq!(one.tabs(), ["[*:bir]", "*:iki"]);
    one.close();
}

#[test]
fn a_shutdown_and_a_crash_lose_nothing_that_was_saved() {
    let dir = Dir::new("crash");
    let (one, two) = dir.two();
    for n in [&one, &two] {
        assert_eq!(send(n.h as HWND, WM_QUERYENDSESSION, 0, 0), 1);
    }
    one.kill();
    two.kill();
    let one = dir.start();
    assert_eq!(one.tabs(), ["*:bir", "[*:iki]"]);
    let two = dir.start();
    two.write("üç");
    two.save_timer();
    two.kill();
    one.kill();
    let one = dir.start();
    assert_eq!(one.tabs(), ["*:bir", "*:iki", "[*:üç]"]);
    one.close();
}

#[test]
fn a_file_somebody_waits_for_is_asked_about_and_not_given_away() {
    let dir = Dir::new("git");
    let file = dir.file("COMMIT_EDITMSG");
    let one = dir.start();
    let two = dir.start_with(Some(file.clone()));
    two.write("x");
    two.on(new_tab);
    two.write("not");
    assert_eq!(two.stays(), 1);
    two.answer(IDNO);
    assert_eq!(two.close(), 1);
    assert_eq!((fs::read(&file).unwrap(), one.tabs()), (b"COMMIT_EDITMSG".to_vec(), vec!["[:]".into(), "*:not".to_string()]));
    for _ in 0..2 {
        let two = dir.start_with(Some(file.clone())); // a window: the file is open nowhere
        two.write("x");
        assert!(two.on(|| save(false)));
        assert_eq!(two.close(), 0);
    }
    one.close();
    let one = dir.start_with(Some(file.clone()));
    one.write("y");
    one.answer(IDYES);
    assert_eq!(one.close(), 1);
    assert_eq!(fs::read(&file).unwrap(), b"yxxCOMMIT_EDITMSG");
}

#[test]
fn with_the_option_off_every_window_asks_and_no_file_stays() {
    let dir = Dir::new("off");
    let (one, two) = dir.two();
    two.save_timer();
    two.kill();
    let two = dir.start_with(Some(dir.file("a")));
    two.write("x");
    two.save_timer();
    assert!(dir.has("window-1") && dir.has("window-2"));
    one.on(toggle_restore_session);
    assert_eq!(one.tabs(), ["*:bir", "[*:iki]"], "nobody had seen it since the crash");
    assert_eq!(fs::read_dir(dir.0.join("session")).unwrap().count(), 1, "that it is off");
    assert_eq!((two.stays(), one.stays()), (1, 1));
    two.on(toggle_restore_session);
    one.on(|| ()); // has heard of it
    two.kill();
    one.kill();
    let one = dir.start();
    assert_eq!(one.tabs(), ["*:bir", "*:iki", "[*a:xa]"], "all windows keep their tabs again");
    one.close();
}

#[test]
fn a_tab_closed_by_hand_does_not_come_back() {
    let dir = Dir::new("tab");
    let (one, two) = dir.two();
    two.save_timer();
    two.answer(IDNO);
    two.on(|| close_tab(0));
    assert_eq!((two.ended(), one.close()), (1, 0));
    let one = dir.start();
    assert_eq!(one.tabs(), ["[*:bir]"]);
    one.close();
}

#[test]
fn saved_files_the_first_window_cannot_take_wait_for_the_next_start() {
    let dir = Dir::new("saved");
    let (one, two) = (dir.start(), dir.start());
    two.open(&dir.file("a"));
    one.on(|| unsafe { EnableWindow(main_h(), 0) });
    assert_eq!(two.close(), 0);
    let two = dir.start();
    assert_eq!(two.tabs(), ["[a:a]"]);
    two.kill();
    one.kill();
}

#[test]
fn the_option_goes_off_only_once_a_window_has_the_text_of_a_closed_one() {
    let dir = Dir::new("unseen");
    let (one, two) = dir.two();
    assert_eq!(one.close(), 0);
    let held = fs::OpenOptions::new().read(true).share_mode(0).open(dir.0.join("session").join("session.tsv")).unwrap();
    let three = dir.start(); // it would be the owner, but cannot read that text either
    for n in [&two, &three] {
        n.on(toggle_restore_session);
        assert!(n.on(enabled) && dir.has("tab-1.txt"));
    }
    drop(held);
    two.on(toggle_restore_session);
    assert_eq!(two.tabs(), ["*:iki", "[*:bir]"]);
    assert_eq!(fs::read_dir(dir.0.join("session")).unwrap().count(), 1, "that it is off");
    two.kill();
    three.kill();
}

#[test]
fn a_start_that_cannot_get_at_the_session_does_not_write_over_it() {
    let dir = Dir::new("locked");
    let one = dir.start();
    one.write("bir");
    assert_eq!(one.close(), 0);
    // while an event has the name of the lock, nobody gets that, and at once instead of after 5 s
    let name = w(&format!("Local\\WinRustNotepadSessionIo-{:016x}", dir_hash(&dir.0.join("session"))));
    let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
    let one = dir.start();
    assert_eq!(one.tabs(), ["[:]"]);
    unsafe { CloseHandle(event) };
    one.write("iki");
    one.save_timer();
    one.kill();
    let one = dir.start();
    assert_eq!(one.tabs(), ["*:bir", "[*:iki]"]);
    one.close();
}

#[test]
fn a_save_that_fails_is_tried_again_while_tabs_are_kept() {
    let dir = Dir::new("again");
    let session = dir.0.join("session");
    let one = dir.start();
    one.write("bir");
    // whether the timer runs again, and how many files there are
    let save = || {
        one.save_timer();
        (one.on(|| unsafe { KillTimer(main_h(), SAVE_TIMER) } != 0), fs::read_dir(&session).unwrap().count())
    };
    assert_eq!(save(), (false, 2), "the list and the text");
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(session.join("session.tsv")).unwrap();
    one.write("iki");
    assert_eq!([save(), save(), save()], [(true, 3); 3], "not one more with each try");
    drop(held);
    assert_eq!(save(), (false, 2));
    one.on(toggle_restore_session);
    assert_eq!(save(), (false, 1), "that it is off");
    one.kill();
}
