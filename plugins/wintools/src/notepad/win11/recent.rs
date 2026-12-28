//! Files opened or saved under a new name lately: %LOCALAPPDATA%\WinRust\notepad-recent.txt, one path a line, the newest first.
use super::super::{codec::write_atomic, state::doc, tabs::{norm_key, open as open_file}};
use super::{commands::{CLEAR, RECENT_FILE}, menu_popup::Row, menus, options};
use std::path::{Path, PathBuf};
use winrust_common::t;

pub const MOST: usize = 10;

/// None in tests: they neither see nor change the user's list.
fn file() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\notepad-recent.txt"))
}

fn list() -> Vec<PathBuf> {
    let text = file().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    text.lines().filter(|l| !l.is_empty()).take(MOST).map(PathBuf::from).collect()
}

fn keep(list: &[PathBuf]) {
    let Some(p) = file() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let text: String = list.iter().filter_map(|p| p.to_str()).map(|p| format!("{p}\r\n")).collect();
    let _ = write_atomic(&p, text.as_bytes()); // a list that is not kept is no reason to disturb
}

/// Compared by their names alone: asking the disk about each would wait for every network drive that is away.
fn without(list: Vec<PathBuf>, p: &Path) -> Vec<PathBuf> {
    let key = |p: &Path| norm_key(&p.to_string_lossy());
    let gone = key(p);
    list.into_iter().filter(|q| key(q) != gone).collect()
}

fn with(list: Vec<PathBuf>, p: &Path) -> Vec<PathBuf> {
    [p.to_path_buf()].into_iter().chain(without(list, p)).take(MOST).collect()
}

/// The current tab has a file it did not have before.
pub fn opened() {
    if let Some(p) = doc().path && options::recent() {
        keep(&with(list(), &p));
    }
}

/// A click on row `i`; a file that is gone leaves the list, and `open` tells why it did not open.
pub fn open(i: usize) {
    let all = list();
    let Some(p) = all.get(i).cloned() else { return };
    if !p.exists() {
        keep(&without(all, &p));
    }
    open_file(p);
}

pub fn clear() {
    if let Some(p) = file() {
        let _ = std::fs::remove_file(p);
    }
}

/// The files and "Clear list", or one grey row that says there are none.
pub fn rows() -> Vec<Row> {
    let mut rows: Vec<Row> = names(&list()).into_iter().enumerate().map(|(i, (name, key))| Row { id: RECENT_FILE + i, name, key, ..Row::default() }).collect();
    if rows.is_empty() {
        let none = t!("Нет последних файлов", "No recent files", ar: "لا توجد ملفات حديثة", ja: "最近使ったファイルはありません", pt: "Nenhum arquivo recente", zh: "没有最近使用的文件", cs: "Žádné poslední soubory", ko: "최근 파일 없음", tw: "沒有最近的檔案", uk: "Немає останніх файлів", es: "No hay archivos recientes", fr: "Aucun fichier récent", de: "Keine zuletzt verwendeten Dateien", tr: "Son kullanılan dosya yok", pl: "Brak ostatnich plików");
        return vec![Row { id: RECENT_FILE, name: none.into(), grey: true, ..Row::default() }];
    }
    rows.push(Row::default());
    rows.extend(menus::rows(&[CLEAR]));
    rows
}

/// The names in the menu; where two are the same each has its folder with it, of a long one the last part.
fn names(list: &[PathBuf]) -> Vec<(String, String)> {
    let name = |p: &PathBuf| p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned();
    let folder = |p: &PathBuf| {
        let dir = p.parent().map_or(String::new(), |d| d.display().to_string());
        let more = dir.chars().count().saturating_sub(32);
        if more == 0 {
            return dir;
        }
        let end: String = dir.chars().skip(more).collect();
        format!("…{}", end.find('\\').map_or(&end[..], |i| &end[i..]))
    };
    let twice = |p: &PathBuf| list.iter().filter(|q| name(q).to_lowercase() == name(p).to_lowercase()).count() > 1;
    list.iter().map(|p| (name(p), if twice(p) { folder(p) } else { String::new() })).collect()
}

#[test]
fn the_newest_file_comes_first_once_and_ten_are_kept() {
    let mut all = Vec::new();
    for i in 0..12 {
        all = with(all, Path::new(&format!(r"C:\a\{i}.txt")));
    }
    assert_eq!((all.len(), &all[0], &all[9]), (MOST, &PathBuf::from(r"C:\a\11.txt"), &PathBuf::from(r"C:\a\2.txt")));
    let again = with(all.clone(), Path::new("c:/A/5.TXT"));
    assert_eq!((again.len(), &again[0], &again[1]), (MOST, &PathBuf::from("c:/A/5.TXT"), &all[0]));
    assert_eq!(again.iter().filter(|p| p.to_string_lossy().to_lowercase().ends_with("5.txt")).count(), 1);
    assert_eq!(without(all, Path::new(r"C:\a\7.txt")).len(), MOST - 1);
}

#[test]
fn files_of_the_same_name_show_their_folders() {
    let list = [r"C:\iş\Notlar.txt", r"D:\ev\notlar.TXT", r"C:\iş\bütçe.txt", r"C:\a very long way down\through many folders\to\Notlar.txt"].map(PathBuf::from);
    let names = names(&list);
    let shown: Vec<_> = names.iter().map(|(n, f)| (n.as_str(), f.as_str())).collect();
    assert_eq!(shown[..3], [("Notlar.txt", r"C:\iş"), ("notlar.TXT", r"D:\ev"), ("bütçe.txt", "")]);
    assert_eq!(shown[3].1, r"…\through many folders\to");
}
