//! The question about unsaved text, on the dialog the shell has for its own questions.
use super::super::state::*;
use super::look::font;
use crate::{draw::{self, Font}, gui::*};
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
use winrust_common::{Lang, dialog::{BTN_CANCEL, BTN_PRIMARY, BTN_SECONDARY, ButtonLayout, DialogButton, DialogSpec, Tone}, lang, t};

/// `question`: upstream's own about the file `name`. IDYES, IDNO, or IDCANCEL for whatever else ends it.
pub fn ask_save(question: &str, name: &str) -> i32 {
    let path = doc().path.map_or(String::new(), |p| p.display().to_string());
    match show(&spec(lang!(), question, name, &path)) {
        BTN_PRIMARY => IDYES,
        BTN_SECONDARY => IDNO,
        _ => IDCANCEL,
    }
}

/// The heading is only painted; the title says it to a screen reader.
fn spec(l: Lang, question: &str, name: &str, path: &str) -> DialogSpec {
    // the dialog has 360 and 420 there, and draws a little wider than is measured here
    let short = fitting(name, 310, &font(18, 600));
    let question = if l == Lang::Tr { format!("{short} üzerinde yapılan değişiklikleri kaydetmek istiyor musunuz?") } else { question.replace(name, &short) };
    DialogSpec {
        title: question.clone(),
        brand: app_title_for(l).into(),
        heading: question,
        body: fitting(path, 390, &font(13, 400)),
        bullets: Vec::new(),
        icon: "\u{E74E}",
        icon_tone: Tone::Accent,
        layout: ButtonLayout::Row,
        default_id: BTN_PRIMARY,
        buttons: vec![
            DialogButton::new(BTN_PRIMARY, t!("Сохранить", "Save", ar: "حفظ", ja: "保存", pt: "Salvar", zh: "保存", cs: "Uložit", ko: "저장", tw: "儲存", uk: "Зберегти", es: "Guardar", fr: "Enregistrer", de: "Speichern", tr: "Kaydet", pl: "Zapisz"), Some(Tone::Accent)),
            DialogButton::new(BTN_SECONDARY, t!("Не сохранять", "Don't save", ar: "عدم الحفظ", ja: "保存しない", pt: "Não salvar", zh: "不保存", cs: "Neukládat", ko: "저장 안 함", tw: "不要儲存", uk: "Не зберігати", es: "No guardar", fr: "Ne pas enregistrer", de: "Nicht speichern", tr: "Kaydetme", pl: "Nie zapisuj"), None),
            DialogButton::new(BTN_CANCEL, t!("Отмена", "Cancel", ar: "إلغاء", ja: "キャンセル", pt: "Cancelar", zh: "取消", cs: "Zrušit", ko: "취소", tw: "取消", uk: "Скасувати", es: "Cancelar", fr: "Annuler", de: "Abbrechen", tr: "İptal", pl: "Anuluj"), None),
        ],
    }
}

/// `s` without its middle, if a line of `dip` is too short for it all: the dialog breaks lines only at spaces.
fn fitting(s: &str, dip: i32, f: &Font) -> String {
    let (all, mut short): (Vec<char>, String) = (s.chars().collect(), s.into());
    let (mut keep, dc) = (all.len(), unsafe { GetDC(null_mut()) });
    while keep > 1 && draw::width(dc, &short, f) > px(dip) {
        keep -= 1;
        short = [&all[..keep / 2], &['…'], &all[all.len() - (keep - keep / 2)..]].concat().into_iter().collect();
    }
    unsafe { ReleaseDC(null_mut(), dc) };
    short
}

#[cfg(not(test))]
fn show(spec: &DialogSpec) -> i32 {
    use winrust_common::{dialog::{DialogTheme, ask_with_theme}, style::style};
    let k = super::look::look();
    let theme = DialogTheme {
        bg: k.menu.back, card: k.control, sep: k.menu.line, hover: k.control_button.0, accent: k.accent, fg: k.text, dim: k.layer_dim,
        light: style().light(), square: style().square(), glass: false, glows: None, accent_primary_buttons: true, use_style_backdrop: false,
    };
    ask_with_theme(main_h(), spec, Some(theme))
}

/// The scripted answers.
#[cfg(test)]
fn show(spec: &DialogSpec) -> i32 {
    match super::super::close_tests::msg_box(main_h(), &spec.title, 0) {
        IDYES => BTN_PRIMARY,
        IDNO => BTN_SECONDARY,
        _ => BTN_CANCEL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_names_the_file_and_leaves_the_middle_of_a_long_one_out() {
        let s = spec(Lang::Tr, "?", "notlar.txt", r"C:\Belgeler\notlar.txt");
        assert_eq!((s.heading.as_str(), s.body.as_str()), ("notlar.txt üzerinde yapılan değişiklikleri kaydetmek istiyor musunuz?", r"C:\Belgeler\notlar.txt"));
        assert_eq!(s.title, s.heading);
        let long = format!("başı{}sonu.txt", "-uzun".repeat(40));
        let s = spec(Lang::En, &format!("Save changes to '{long}'?"), &long, &format!(r"C:\Belgeler\{long}"));
        assert!(s.heading.starts_with("Save changes to 'başı-") && s.heading.contains('…') && s.heading.ends_with("sonu.txt'?"), "{}", s.heading);
        assert!(s.body.starts_with(r"C:\Belg") && s.body.ends_with("sonu.txt") && s.body.len() < 100, "{}", s.body);
        assert_eq!(fitting("", 330, &font(13, 400)), "");
    }
}
