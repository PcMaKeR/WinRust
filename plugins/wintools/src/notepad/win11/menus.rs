//! What the menus hold. The words of upstream's commands are read from its hidden menu (`BAR`), so what it changes there shows here too.
use super::super::{session, state::*, wrap};
use super::{commands::*, menu_popup::Row, names, options, recent};
use crate::{gui::*, richedit::*};
use winrust_common::{Lang, lang, t};

// submenus
const RECENT: usize = 30610;
const ZOOM: usize = 30611;
const THEME: usize = 30612;
const FILES: usize = 30613;

const FILE: &[usize] = &[1, NEW_WINDOW, 2, RECENT, 3, 4, SAVE_ALL, 31, 0, PAGE, 9, 0, 10, CLOSE_WINDOW, 5];
const EDIT: &[usize] = &[11, 12, 0, 21, 22, 23, 24, 0, 6, 7, 25, 13, 26, 0, 8, 27, 0, 14];
const VIEW: &[usize] = &[ZOOM, STATUS_BAR, 28];
const SETTINGS: &[usize] = &[THEME, FILES, 0, 19, KEEP_RECENT];
pub const FIND_OPTIONS: &[usize] = &[30, WRAP_AROUND];
const BELOW: [(usize, &[usize]); 4] = [(RECENT, &[29]), (ZOOM, &[15, 16, 17]), (THEME, &[LOOK, LOOK + 1, LOOK + 2, LOOK + 3]), (FILES, &[IN_TABS, IN_WINDOWS])];

/// The menu of one of the row's buttons.
pub fn of(button: usize) -> Vec<Row> {
    let i = button.wrapping_sub(MENUS);
    let Some(ids) = [FILE, EDIT, VIEW].get(i) else { return rows(SETTINGS) };
    let mut ids = ids.to_vec();
    ids.extend(unplaced(i));
    rows(&ids)
}

/// The commands of upstream's menu `i` that stand in no table here: a new one goes to the end of its menu.
fn unplaced(i: usize) -> Vec<usize> {
    let sub = unsafe { GetSubMenu(BAR.get() as HMENU, i as i32) };
    let placed = |id| [FILE, EDIT, VIEW, SETTINGS, FIND_OPTIONS].into_iter().chain(BELOW.map(|b| b.1)).any(|ids| ids.contains(&id));
    (0..unsafe { GetMenuItemCount(sub) }).map(|n| unsafe { GetMenuItemID(sub, n) } as usize).filter(|&id| !placed(id)).collect()
}

/// 0 is a line.
pub fn rows(ids: &[usize]) -> Vec<Row> {
    let row = |&id: &usize| {
        let (name, key) = words(id);
        let mut below = BELOW.iter().find(|b| b.0 == id).map_or(Vec::new(), |b| rows(b.1));
        if id == RECENT && options::recent() {
            below.push(Row::default());
            below.extend(recent::rows());
        }
        Row { id, name, key, grey: grey(id), check: check(id), rows: below }
    };
    ids.iter().map(row).collect()
}

/// What has nothing to act on.
fn grey(id: usize) -> bool {
    let can = |msg| send(edit(), msg, 0, 0) != 0;
    match id {
        11 => !can(EM_CANUNDO),
        12 => !can(WM_USER + 85 /* EM_CANREDO */),
        21 | 22 | 24 => {
            let mut sel: CHARRANGE = unsafe { std::mem::zeroed() };
            send(edit(), EM_EXGETSEL, 0, &mut sel as *mut _ as isize);
            sel.cpMin == sel.cpMax
        }
        23 => !can(EM_CANPASTE),
        _ => false,
    }
}

fn check(id: usize) -> Option<bool> {
    Some(match id {
        19 => session::enabled(),
        28 => wrap::on(),
        30 => CASE.get(),
        WRAP_AROUND => options::wraps(),
        STATUS_BAR => options::status(),
        KEEP_RECENT => options::recent(),
        IN_TABS | IN_WINDOWS => (id == IN_TABS) == options::in_tabs(),
        _ if (LOOK..LOOK + 4).contains(&id) => id - LOOK == options::theme(),
        _ => return None,
    })
}

/// A row's name and key.
pub fn words(id: usize) -> (String, String) {
    let name = match id {
        NEW_WINDOW => t!("Новое окно", "New window", ar: "نافذة جديدة", ja: "新しいウィンドウ", pt: "Nova janela", zh: "新建窗口", cs: "Nové okno", ko: "새 창", tw: "新視窗", uk: "Нове вікно", es: "Nueva ventana", fr: "Nouvelle fenêtre", de: "Neues Fenster", tr: "Yeni pencere", pl: "Nowe okno"),
        RECENT => t!("Последние файлы", "Recent", ar: "الأخيرة", ja: "最近使ったファイル", pt: "Recentes", zh: "最近使用", cs: "Poslední", ko: "최근", tw: "最近", uk: "Останні", es: "Recientes", fr: "Récent", de: "Zuletzt verwendet", tr: "En Son", pl: "Ostatnie"),
        CLEAR => t!("Очистить список", "Clear list", ar: "مسح القائمة", ja: "一覧をクリア", pt: "Limpar lista", zh: "清除列表", cs: "Vymazat seznam", ko: "목록 지우기", tw: "清除清單", uk: "Очистити список", es: "Borrar lista", fr: "Effacer la liste", de: "Liste löschen", tr: "Listeyi temizle", pl: "Wyczyść listę"),
        SAVE_ALL => t!("Сохранить все", "Save all", ar: "حفظ الكل", ja: "すべて保存", pt: "Salvar tudo", zh: "全部保存", cs: "Uložit vše", ko: "모두 저장", tw: "全部儲存", uk: "Зберегти все", es: "Guardar todo", fr: "Enregistrer tout", de: "Alle speichern", tr: "Tümünü kaydet", pl: "Zapisz wszystko"),
        PAGE => t!("Параметры страницы", "Page setup", ar: "إعداد الصفحة", ja: "ページ設定", pt: "Configurar página", zh: "页面设置", cs: "Vzhled stránky", ko: "페이지 설정", tw: "版面設定", uk: "Параметри сторінки", es: "Configurar página", fr: "Mise en page", de: "Seite einrichten", tr: "Sayfa yapısı", pl: "Ustawienia strony"),
        CLOSE_WINDOW => t!("Закрыть окно", "Close window", ar: "إغلاق النافذة", ja: "ウィンドウを閉じる", pt: "Fechar janela", zh: "关闭窗口", cs: "Zavřít okno", ko: "창 닫기", tw: "關閉視窗", uk: "Закрити вікно", es: "Cerrar ventana", fr: "Fermer la fenêtre", de: "Fenster schließen", tr: "Pencereyi kapat", pl: "Zamknij okno"),
        CLOSE_OTHERS => t!("Закрыть другие вкладки", "Close other tabs", ar: "إغلاق علامات التبويب الأخرى", ja: "他のタブを閉じる", pt: "Fechar outras guias", zh: "关闭其他标签页", cs: "Zavřít ostatní karty", ko: "다른 탭 닫기", tw: "關閉其他索引標籤", uk: "Закрити інші вкладки", es: "Cerrar otras pestañas", fr: "Fermer les autres onglets", de: "Andere Tabs schließen", tr: "Diğer sekmeleri kapat", pl: "Zamknij inne karty"),
        CLOSE_RIGHT => t!("Закрыть вкладки справа", "Close tabs to the right", ar: "إغلاق علامات التبويب على اليمين", ja: "右側のタブを閉じる", pt: "Fechar guias à direita", zh: "关闭右侧标签页", cs: "Zavřít karty vpravo", ko: "오른쪽 탭 닫기", tw: "關閉右側索引標籤", uk: "Закрити вкладки праворуч", es: "Cerrar pestañas a la derecha", fr: "Fermer les onglets à droite", de: "Tabs rechts schließen", tr: "Sağdaki sekmeleri kapat", pl: "Zamknij karty po prawej"),
        ZOOM => t!("Масштаб", "Zoom", ar: "تكبير/تصغير", ja: "ズーム", pt: "Zoom", zh: "缩放", cs: "Lupa", ko: "확대/축소", tw: "縮放", uk: "Масштаб", es: "Zoom", fr: "Zoom", de: "Zoom", tr: "Yakınlaştırma", pl: "Powiększenie"),
        STATUS_BAR => t!("Строка состояния", "Status bar", ar: "شريط المعلومات", ja: "ステータス バー", pt: "Barra de status", zh: "状态栏", cs: "Stavový řádek", ko: "상태 표시줄", tw: "狀態列", uk: "Рядок стану", es: "Barra de estado", fr: "Barre d'état", de: "Statusleiste", tr: "Durum çubuğu", pl: "Pasek stanu"),
        THEME => t!("Тема приложения", "App theme", ar: "سمة التطبيق", ja: "アプリのテーマ", pt: "Tema do aplicativo", zh: "应用主题", cs: "Motiv aplikace", ko: "앱 테마", tw: "應用程式佈景主題", uk: "Тема програми", es: "Tema de la aplicación", fr: "Thème de l'application", de: "App-Design", tr: "Uygulama teması", pl: "Motyw aplikacji"),
        LOOK => t!("Светлая", "Light", ar: "فاتح", ja: "ライト", pt: "Claro", zh: "浅色", cs: "Světlý", ko: "밝게", tw: "淺色", uk: "Світла", es: "Claro", fr: "Clair", de: "Hell", tr: "Açık", pl: "Jasny"),
        30651 => t!("Тёмная", "Dark", ar: "داكن", ja: "ダーク", pt: "Escuro", zh: "深色", cs: "Tmavý", ko: "어둡게", tw: "深色", uk: "Темна", es: "Oscuro", fr: "Sombre", de: "Dunkel", tr: "Koyu", pl: "Ciemny"),
        30652 => t!("Как в системе", "Use system setting", ar: "استخدام إعداد النظام", ja: "システム設定を使用する", pt: "Usar configuração do sistema", zh: "使用系统设置", cs: "Použít nastavení systému", ko: "시스템 설정 사용", tw: "使用系統設定", uk: "Як у системі", es: "Usar la configuración del sistema", fr: "Utiliser le paramètre système", de: "Systemeinstellung verwenden", tr: "Sistem ayarını kullan", pl: "Użyj ustawienia systemowego"),
        30653 => t!("Как у WinRust", "WinRust style", ar: "مظهر WinRust", ja: "WinRust のスタイル", pt: "Estilo do WinRust", zh: "WinRust 风格", cs: "Styl WinRust", ko: "WinRust 스타일", tw: "WinRust 樣式", uk: "Як у WinRust", es: "Estilo de WinRust", fr: "Style WinRust", de: "WinRust-Stil", tr: "WinRust görünümü", pl: "Styl WinRust"),
        FILES => t!("Открытие файлов", "Opening files", ar: "فتح الملفات", ja: "ファイルを開く", pt: "Abrir arquivos", zh: "打开文件", cs: "Otevírání souborů", ko: "파일 열기", tw: "開啟檔案", uk: "Відкриття файлів", es: "Apertura de archivos", fr: "Ouverture des fichiers", de: "Dateien öffnen", tr: "Dosyaları açma", pl: "Otwieranie plików"),
        IN_TABS => t!("В новой вкладке", "Open in a new tab", ar: "فتح في علامة تبويب جديدة", ja: "新しいタブで開く", pt: "Abrir em uma nova guia", zh: "在新标签页中打开", cs: "Otevřít na nové kartě", ko: "새 탭에서 열기", tw: "在新索引標籤中開啟", uk: "У новій вкладці", es: "Abrir en una pestaña nueva", fr: "Ouvrir dans un nouvel onglet", de: "In neuem Tab öffnen", tr: "Yeni sekmede aç", pl: "Otwórz w nowej karcie"),
        IN_WINDOWS => t!("В новом окне", "Open in a new window", ar: "فتح في نافذة جديدة", ja: "新しいウィンドウで開く", pt: "Abrir em uma nova janela", zh: "在新窗口中打开", cs: "Otevřít v novém okně", ko: "새 창에서 열기", tw: "在新視窗中開啟", uk: "У новому вікні", es: "Abrir en una ventana nueva", fr: "Ouvrir dans une nouvelle fenêtre", de: "In neuem Fenster öffnen", tr: "Yeni pencerede aç", pl: "Otwórz w nowym oknie"),
        KEEP_RECENT => t!("Последние файлы", "Recent files", ar: "الملفات الحديثة", ja: "最近使ったファイル", pt: "Arquivos recentes", zh: "最近使用的文件", cs: "Poslední soubory", ko: "최근 파일", tw: "最近的檔案", uk: "Останні файли", es: "Archivos recientes", fr: "Fichiers récents", de: "Zuletzt verwendete Dateien", tr: "Son Kullanılan Dosyalar", pl: "Ostatnie pliki"),
        WRAP_AROUND => t!("Искать по кругу", "Wrap around", ar: "التفاف", ja: "折り返しあり", pt: "Pesquisa circular", zh: "循环查找", cs: "Pokračovat od začátku", ko: "처음부터 계속", tw: "循環尋找", uk: "Шукати по колу", es: "Búsqueda circular", fr: "Rechercher en boucle", de: "Von vorn weitersuchen", tr: "Başa dön", pl: "Szukaj od początku"),
        _ => return reworded(lang!(), id, names::label(id).unwrap_or_default()),
    };
    let key = match (id, lang!()) {
        (NEW_WINDOW, Lang::De) => "Strg+Umschalt+N",
        (NEW_WINDOW, _) => "Ctrl+Shift+N",
        (CLOSE_WINDOW, Lang::De) => "Strg+Umschalt+W",
        (CLOSE_WINDOW, _) => "Ctrl+Shift+W",
        _ => "",
    };
    (name.into(), key.into())
}

/// Microsoft's Turkish words where upstream has others.
fn reworded(l: Lang, id: usize, (name, key): (String, String)) -> (String, String) {
    if l != Lang::Tr {
        return (name, key);
    }
    let ours = match id {
        14 => "Yazı Tipi",
        17 => "Varsayılan yakınlaştırmayı geri yükle",
        19 => "Önceki oturumdan devam et",
        26 => "Git",
        27 => "Saat/Tarih",
        30 => "Büyük küçük harf eşleştirme",
        _ => &name,
    };
    let its_key = match id {
        15 => "Ctrl+Artı",
        16 => "Ctrl+Eksi",
        _ => &key,
    };
    (ours.into(), its_key.into())
}

#[cfg(test)]
mod tests {
    use super::{super::{menu_bar::BUTTONS, tab_proc::tests::with_tabs}, *};

    #[test]
    fn every_command_stands_somewhere_once_and_has_a_name() {
        fn ids(rows: &[Row]) -> Vec<usize> {
            rows.iter().inspect(|r| assert_eq!(r.name.is_empty(), r.id == 0, "{}", r.id)).filter(|r| r.id != 0).flat_map(|r| [vec![r.id], ids(&r.rows)].concat()).collect()
        }
        with_tabs(1, |_| {
            let new: Vec<usize> = (0..3).flat_map(unplaced).collect();
            assert!(new.is_empty(), "upstream has commands that need a place in the tables: {new:?}");
            let mut all: Vec<usize> = BUTTONS.iter().map(|&b| of(b)).chain([rows(FIND_OPTIONS)]).flat_map(|rows| ids(&rows)).collect();
            let n = all.len();
            all.sort();
            all.dedup();
            assert_eq!(all.len(), n);
        });
    }

    #[test]
    fn a_row_is_grey_while_it_has_nothing_to_act_on() {
        with_tabs(1, |_| {
            let grey = |ids: &[usize]| rows(ids).iter().map(|r| r.grey).collect::<Vec<_>>();
            assert_eq!(grey(&[11, 12, 21, 22, 24, 8]), [true, true, true, true, true, false]);
            send(edit(), EM_REPLACESEL, 1, w("metin").as_ptr() as isize);
            send(edit(), EM_SETSEL, 0, -1);
            assert_eq!(grey(&[11, 12, 21, 22, 24]), [false, true, false, false, false]);
            send(edit(), EM_UNDO, 0, 0);
            assert_eq!(grey(&[11, 12]), [true, false]);
        });
    }

    #[test]
    fn turkish_has_microsofts_words() {
        let words = |l, id| reworded(l, id, ("Satıra git".into(), "Ctrl++".into()));
        assert_eq!(words(Lang::Tr, 26), ("Git".into(), "Ctrl++".into()));
        assert_eq!(words(Lang::Tr, 15), ("Satıra git".into(), "Ctrl+Artı".into()));
        assert_eq!(words(Lang::En, 26), ("Satıra git".into(), "Ctrl++".into()));
    }
}
