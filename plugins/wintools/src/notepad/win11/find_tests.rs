//! The find card on a real window with a real text. The tests speak Russian.
use super::super::{actions, state::*};
use super::{find_card::*, find_view::lay, options, status, tab_proc::tests::with_tabs};
use crate::{gui::*, richedit::*};

fn focus() -> HWND {
    unsafe { GetFocus() }
}

fn selected() -> (i32, i32) {
    let mut sel: CHARRANGE = unsafe { std::mem::zeroed() };
    send(edit(), EM_EXGETSEL, 0, &mut sel as *mut _ as isize);
    (sel.cpMin, sel.cpMax)
}

/// What the status line says, if it says something.
fn told() -> String {
    let m = unsafe { GetDlgItem(main_h(), 30603) };
    if super::shown(m) { text(m) } else { String::new() }
}

/// A key as the message loop brings it. True: the card took it.
fn key(vk: u16) -> bool {
    let m = MSG { hwnd: focus(), message: WM_KEYDOWN, wParam: vk as usize, ..unsafe { std::mem::zeroed() } };
    inner(&m)
}

/// A window with one text and the card open: what is typed there, and what to replace it with.
fn with_card(words: &str, what: &str, with: &str, test: impl FnOnce()) {
    with_tabs(1, |_| {
        set_text(edit(), words);
        send(edit(), EM_SETSEL, 0, 0);
        send(main_h(), WM_COMMAND, 13, 0);
        set_text(on_card(WHAT), what);
        set_text(on_card(WITH), with);
        test();
    });
}

#[test]
fn a_search_goes_on_from_the_other_end_and_says_so_unless_that_is_off() {
    with_card("bir iki BIR", "bir", "", || {
        let go = |button: usize| {
            send(on_card(button), BM_CLICK, 0, 0);
            (selected(), told())
        };
        assert_eq!(go(DOWN), ((0, 3), "".into()));
        assert_eq!(go(DOWN), ((8, 11), "".into()));
        assert_eq!(go(DOWN), ((0, 3), "Продолжено с начала".into()));
        assert_eq!(go(UP), ((8, 11), "Продолжено с конца".into()));
        assert_eq!(go(UP), ((0, 3), "".into()), "the message goes with the next match");
        options::flip_wraps();
        assert_eq!(go(UP), ((0, 3), "«bir» не найдено".into()));
        options::flip_wraps();
        send(main_h(), WM_COMMAND, 30, 0); // match case
        assert_eq!(go(DOWN), ((0, 3), "Продолжено с начала".into()));
        send(main_h(), WM_TIMER, status::OVER, 0);
        assert_eq!(told(), "");
    });
}

#[test]
fn a_match_comes_into_sight_while_the_keyboard_stays_in_the_field() {
    let words = format!("{}burada\r\nson", "satır\r\n".repeat(400));
    with_card(&words, "burada", "", || {
        unsafe { SetFocus(on_card(WHAT)) };
        assert!(key(VK_RETURN));
        let mut at: POINT = unsafe { std::mem::zeroed() };
        send(edit(), 0xD6 /* EM_POSFROMCHAR */, &mut at as *mut _ as usize, selected().0 as isize);
        assert!(at.y > 0 && at.y < client(edit()).1, "{} of {}", at.y, client(edit()).1);
        assert_eq!((focus(), selected()), (on_card(WHAT), (2400, 2406)));
    });
}

#[test]
fn replace_changes_the_selected_match_and_nothing_else() {
    with_card("bir iki bir bir", "bir", "birbir", || {
        let replace = || {
            send(on_card(ONE), BM_CLICK, 0, 0);
            (text(edit()), selected())
        };
        assert_eq!(replace(), ("bir iki bir bir".into(), (0, 3)), "no match was selected yet");
        assert_eq!(replace(), ("birbir iki bir bir".into(), (11, 14)));
        send(edit(), EM_SETSEL, 7, 10);
        assert_eq!(replace(), ("birbir iki bir bir".into(), (11, 14)), "\"iki\" was selected");
        send(edit(), EM_SETSEL, 11, 13);
        assert_eq!(replace(), ("birbir iki bir bir".into(), (15, 18)), "half a match");
        unsafe { SetFocus(on_card(WITH)) };
        assert!(key(VK_RETURN));
        assert_eq!((text(edit()), focus()), ("birbir iki bir birbir".into(), on_card(WITH)));
    });
}

#[test]
fn replace_all_is_one_step_back_and_tells_the_number() {
    with_card("bir\r\niki BIR\r\nüç", "bir", "1", || {
        let old = text(edit());
        send(edit(), EM_SETSEL, 6, 6);
        send(on_card(ALL), BM_CLICK, 0, 0);
        assert_eq!((text(edit()).as_str(), told().as_str()), ("1\r\niki 1\r\nüç", "Заменено: 2"));
        assert_eq!(selected(), (4, 4), "the caret stays in its word");
        send(edit(), EM_UNDO, 0, 0);
        assert_eq!(text(edit()), old);
        set_text(on_card(WHAT), "yok");
        send(on_card(ALL), BM_CLICK, 0, 0);
        assert_eq!((text(edit()), told()), (old.clone(), "«yok» не найдено".into()));
        set_text(on_card(WHAT), "");
        send(on_card(ALL), BM_CLICK, 0, 0);
        send(on_card(ONE), BM_CLICK, 0, 0);
        assert_eq!((text(edit()), focus()), (old, on_card(WHAT)), "nothing to look for: the field waits");
    });
}

#[test]
fn keys_for_the_text_leave_it_alone_while_the_card_has_the_keyboard() {
    with_card("bir iki", "iki", "", || {
        send(edit(), EM_REPLACESEL, 1, w("0 ").as_ptr() as isize);
        send(edit(), EM_UNDO, 0, 0); // there is something to redo
        unsafe { SetFocus(on_card(WHAT)) };
        send(on_card(WHAT), EM_SETSEL, 0, 0);
        for id in [8, 12, 27] {
            send(main_h(), WM_COMMAND, id, 0);
        }
        assert_eq!((text(edit()).as_str(), selected()), ("bir iki", (0, 0)));
        assert_eq!(send(on_card(WHAT), EM_GETSEL, 0, 0), 3 << 16, "\"select all\" is the field's");
        unsafe { SetFocus(edit()) };
        send(main_h(), WM_COMMAND, 12, 0);
        assert_eq!(text(edit()), "0 bir iki");
    });
}

#[test]
fn tab_enter_and_esc_work_the_card() {
    with_card("bir iki", "iki", "", || {
        let tour = || {
            unsafe { SetFocus(on_card(WHAT)) };
            (0..9).map(|_| { key(VK_TAB); unsafe { GetDlgCtrlID(focus()) as usize } }).collect::<Vec<_>>()
        };
        assert_eq!(tour(), [WITH, ONE, ALL, DOWN, UP, OPTIONS, CLOSE, EXPAND, WHAT]);
        unsafe { SetFocus(on_card(EXPAND)) };
        let (high, words) = (client(card()).1, text(on_card(EXPAND)));
        assert!(key(VK_RETURN) && client(card()).1 < high && text(on_card(EXPAND)) != words);
        assert_eq!(tour()[..4], [DOWN, UP, OPTIONS, CLOSE]);
        unsafe { SetFocus(on_card(WHAT)) };
        key(VK_RETURN);
        assert_eq!((selected(), told().as_str()), ((4, 7), ""));
        let mut held = [0; 256];
        held[VK_SHIFT as usize] = 0x80;
        unsafe { SetKeyboardState(held.as_ptr()) };
        key(VK_RETURN);
        unsafe { SetKeyboardState([0; 256].as_ptr()) };
        assert_eq!((selected(), told().as_str()), ((4, 7), "Продолжено с конца"), "Shift+Enter goes back");
        assert!(key(VK_ESCAPE));
        assert_eq!((focus(), super::shown(card()), selected()), (edit(), false, (4, 7)));
        assert!(!key(VK_ESCAPE), "the text's own");
        send(main_h(), WM_COMMAND, 7, 0); // F3 without the card
        assert_eq!((focus(), told().as_str()), (edit(), "Продолжено с начала"));
    });
}

#[test]
fn the_card_opens_with_the_selected_words_and_keeps_what_is_typed() {
    with_tabs(1, |_| {
        let field = || text(on_card(WHAT));
        set_text(edit(), "bir iki\r\nüç");
        send(edit(), EM_SETSEL, 4, 7);
        send(main_h(), WM_COMMAND, 6, 0);
        assert_eq!((field().as_str(), FIND.with_borrow(|f| f.0.clone()).as_str(), super::shown(on_card(WITH))), ("iki", "iki", false));
        set_text(on_card(WHAT), "başka");
        send(main_h(), WM_COMMAND, 6, 0);
        assert_eq!(field(), "başka");
        send(main_h(), WM_COMMAND, 13, 0);
        send(main_h(), WM_COMMAND, 6, 0);
        assert!(super::shown(on_card(WITH)), "the second row stays");
        key(VK_ESCAPE);
        send(edit(), EM_SETSEL, 4, -1); // more than a line
        send(main_h(), WM_COMMAND, 6, 0);
        assert_eq!((field().as_str(), super::shown(on_card(WITH))), ("başka", false), "what was looked for last");
    });
}

#[test]
fn the_keyboard_comes_back_to_the_field_it_left() {
    with_card("bir", "bir", "", || {
        let away_and_back = |meanwhile: &dyn Fn()| {
            unsafe { SetFocus(on_card(WITH)) };
            send(main_h(), WM_ACTIVATE, WA_INACTIVE as usize, 0);
            unsafe { SetFocus(std::ptr::null_mut()) };
            meanwhile();
            send(main_h(), WM_SETFOCUS, 0, 0);
            focus()
        };
        assert_eq!(away_and_back(&|| ()), on_card(WITH));
        assert_eq!(away_and_back(&|| actions::command(1)), edit(), "another tab is in front now");
    });
}

#[test]
fn nothing_on_the_card_overlaps_or_leaves_it() {
    for (cx, one, all) in (392..=480).flat_map(|cx| [(cx, 40, 60), (cx, 76, 107)]) {
        let r = lay(px(cx), [px(one), px(all)]);
        let row = |ids: &[usize]| {
            let mut x = px(8);
            for &i in ids {
                assert!(r[i].left >= x && r[i].right - r[i].left >= px(30), "{cx}: {i}");
                x = r[i].right + px(8);
            }
            assert_eq!(x, px(cx));
        };
        row(&[8, 0, 4, 5, 6, 7]);
        row(&[1, 2, 3]);
        assert!(r[1].right - r[1].left >= px(80) && r[1].left == r[0].left && r[1].top >= r[0].bottom);
    }
}
