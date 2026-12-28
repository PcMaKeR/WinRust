//! What the find card does to the text, and what is told about it.
use super::super::{codec::{place_after, replace_all}, moves, state::*};
use super::{find_card, status};
use crate::{gui::*, richedit::*};
use windows_sys::Win32::UI::Controls::Dialogs::{FR_DOWN, FR_MATCHCASE};
use winrust_common::{t, tf};

/// Tells how a search ended: with no match, or with one it found only from the other end (`true`).
pub fn found(outcome: Option<bool>, back: bool) {
    match outcome {
        None => {
            let s = FIND.with_borrow(|f| f.0.clone());
            status::say(&tf!("«{s}» не найдено", "Cannot find \"{s}\"", ar: "تعذّر العثور على \"{s}\"", ja: "\"{s}\" が見つかりません", pt: "Não foi possível localizar \"{s}\"", zh: "找不到“{s}”", cs: "„{s}“ nenalezeno", ko: "\"{s}\"을(를) 찾을 수 없음", tw: "找不到「{s}」", uk: "«{s}» не знайдено", es: "No se encuentra \"{s}\"", fr: "« {s} » introuvable", de: "„{s}“ nicht gefunden", tr: "\"{s}\" bulunamıyor", pl: "Nie znaleziono „{s}”"));
        }
        Some(true) => {
            status::say(if back { t!("Продолжено с конца", "Found next from the bottom", ar: "تم العثور على التالي من الأسفل", ja: "末尾から次を検索しました", pt: "Próxima encontrada a partir do fim", zh: "已从底部找到下一个", cs: "Další nalezeno od konce", ko: "맨 아래에서 다음 항목을 찾음", tw: "已從底端找到下一個", uk: "Продовжено з кінця", es: "Siguiente encontrado desde el final", fr: "Suivant trouvé depuis la fin", de: "Von unten weitergesucht", tr: "Alttan sonraki bulundu", pl: "Znaleziono następny od końca") } else { t!("Продолжено с начала", "Found next from the top", ar: "تم العثور على التالي من الأعلى", ja: "先頭から次を検索しました", pt: "Próxima encontrada a partir do início", zh: "已从顶部找到下一个", cs: "Další nalezeno od začátku", ko: "맨 위에서 다음 항목을 찾음", tw: "已從頂端找到下一個", uk: "Продовжено з початку", es: "Siguiente encontrado desde el principio", fr: "Suivant trouvé depuis le début", de: "Von oben weitergesucht", tr: "Üstten sonraki bulundu", pl: "Znaleziono następny od początku") });
            send(edit(), EM_SCROLLCARET, 0, 0); // a status line that came for this may cover the match
        }
        Some(false) => status::hush(),
    }
}

/// Whether the selection is a match and nothing more.
fn on_match(e: HWND, what: &str) -> bool {
    let (what, mut f) = (w(what), unsafe { std::mem::zeroed::<FINDTEXTEXW>() });
    send(e, EM_EXGETSEL, 0, &mut f.chrg as *mut _ as isize);
    f.lpstrText = what.as_ptr();
    let flags = FR_DOWN | if CASE.get() { FR_MATCHCASE } else { 0 };
    send(e, EM_FINDTEXTEXW, flags as usize, &mut f as *mut _ as isize) >= 0 && (f.chrgText.cpMin, f.chrgText.cpMax) == (f.chrg.cpMin, f.chrg.cpMax)
}

/// Replaces the match that is selected, if one is, and goes on to the next.
pub fn one() {
    let (what, with) = FIND.with_borrow(Clone::clone);
    if !what.is_empty() && on_match(edit(), &what) {
        send(edit(), EM_REPLACESEL, 1, w(&with).as_ptr() as isize);
    }
    moves::search(false);
}

pub fn all() {
    let (what, with) = FIND.with_borrow(Clone::clone);
    if what.is_empty() {
        return find_card::open(false);
    }
    let e = edit();
    let old = text(e).replace("\r\n", "\n").replace('\r', "\n");
    let (new, n) = replace_all(&old, &what, &with, CASE.get());
    if n == 0 {
        return found(None, false);
    }
    let (mut sel, mut view): (CHARRANGE, POINT) = unsafe { std::mem::zeroed() };
    send(e, EM_EXGETSEL, 0, &mut sel as *mut _ as isize);
    send(e, EM_GETSCROLLPOS, 0, &mut view as *mut _ as isize);
    // one replacement of everything, so one Ctrl+Z takes it all back
    send(e, EM_SETSEL, 0, -1);
    send(e, EM_REPLACESEL, 1, w(&new).as_ptr() as isize);
    invalidate_place();
    // it leaves the caret after the last letter of the file: back to the place the user was at
    let at = place_after(&old, sel.cpMin as usize, &what, &with, CASE.get());
    send(e, EM_SETSEL, at, at as isize);
    send(e, EM_SETSCROLLPOS, 0, &view as *const _ as isize);
    send(e, EM_SCROLLCARET, 0, 0);
    titles();
    status::say(&tf!("Заменено: {n}", "{n} replaced", ar: "تم استبدال {n}", ja: "{n} 件を置換しました", pt: "{n} substituídos", zh: "已替换 {n} 处", cs: "Nahrazeno: {n}", ko: "{n}개 바꿈", tw: "已取代 {n} 處", uk: "Замінено: {n}", es: "{n} reemplazos", fr: "{n} remplacement(s)", de: "{n} ersetzt", tr: "{n} öğe değiştirildi", pl: "Zamieniono: {n}"));
}
