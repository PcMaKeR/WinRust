//! What the find card does to the text, and what is told about it.
use super::super::{actions::apply_replacement, moves, replace::Plan, state::*};
use super::{find_card, plain, status};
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
    let old = plain(e);
    let too_large = || status::say(t!("Результат замены слишком велик. Текст не изменён.", "The replacement result is too large. The text is unchanged.", ar: "نتيجة الاستبدال كبيرة جدًا. لم يتغير النص.", ja: "置換結果が大きすぎます。テキストは変更されていません。", pt: "O resultado da substituição é muito grande. O texto não foi alterado.", zh: "替换结果过大。文本未更改。", cs: "Výsledek nahrazení je příliš velký. Text nebyl změněn.", ko: "바꾸기 결과가 너무 큽니다. 텍스트가 변경되지 않았습니다.", tw: "取代結果過大。文字未變更。", uk: "Результат заміни завеликий. Текст не змінено.", es: "El resultado del reemplazo es demasiado grande. El texto no se ha modificado.", fr: "Le résultat du remplacement est trop volumineux. Le texte reste inchangé.", de: "Das Ergebnis der Ersetzung ist zu groß. Der Text wurde nicht geändert.", tr: "Değiştirme sonucu çok büyük. Metin değişmedi.", pl: "Wynik zamiany jest zbyt duży. Tekst nie został zmieniony."));
    // counted and sized before anything changes: one replacement of everything, so one Ctrl+Z takes it all back
    let Some(plan) = Plan::new(&old, &what, &with, CASE.get()) else { return too_large() };
    let n = plan.count;
    if n == 0 {
        return found(None, false);
    }
    if apply_replacement(e, &plan).is_none() {
        return too_large();
    }
    status::say(&tf!("Заменено: {n}", "{n} replaced", ar: "تم استبدال {n}", ja: "{n} 件を置換しました", pt: "{n} substituídos", zh: "已替换 {n} 处", cs: "Nahrazeno: {n}", ko: "{n}개 바꿈", tw: "已取代 {n} 處", uk: "Замінено: {n}", es: "{n} reemplazos", fr: "{n} remplacement(s)", de: "{n} ersetzt", tr: "{n} öğe değiştirildi", pl: "Zamieniono: {n}"));
}
