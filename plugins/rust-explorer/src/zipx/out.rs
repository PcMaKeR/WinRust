//! What an unpacked file needs besides its data: its place, room on the disk, and the mark of a downloaded file.
use super::plain_name;
use crate::exact::exact;
use std::{fs, io::{self, Write}, path::{Component, Path, PathBuf}, ptr};

/// The path of an entry under `out`, or None for one that would land outside it (zip-slip) or has no name.
pub fn safe_path(out: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let mut p = out.to_path_buf();
    let mut any = false;
    for c in name.replace('\\', "/").split('/') {
        match c {
            "" | "." => continue,
            ".." => return Err(format!("{name}: {}", winrust_common::t!("Имя ведёт за пределы папки", "the name leads out of the folder", zh: "路径超出目标文件夹", tw: "路徑超出目的資料夾", ja: "パスが展開先の外を指しています", pt: "Caminho fora da pasta de destino", cs: "Cesta vede mimo cílovou složku", es: "La ruta sale de la carpeta de destino", de: "Pfad außerhalb des Zielordners", fr: "Chemin hors du dossier cible", tr: "Yol hedef klasörün dışında", ko: "대상 폴더를 벗어난 경로", uk: "Шлях виходить за межі теки"))),
            _ if Path::new(c).components().any(|k| !matches!(k, Component::Normal(_))) || c.contains(':') => return Err(format!("{name}: {}", winrust_common::t!("Неверное имя", "bad name", zh: "文件名无效", tw: "檔名無效", ja: "ファイル名が無効です", pt: "Nome inválido", cs: "Neplatný název", es: "Nombre no válido", de: "Ungültiger Name", fr: "Nom invalide", tr: "Geçersiz ad", ko: "잘못된 이름", uk: "Хибне ім’я"))),
            _ => {
                p.push(plain_name(c));
                any = true;
            }
        }
    }
    Ok(any.then_some(p))
}

/// Refuses `size` bytes that do not fit on the disk `out` will be on; a disk that does not tell its free space is not judged.
pub(super) fn room(out: &Path, size: u64) -> io::Result<()> {
    use windows_sys::Win32::{Foundation::ERROR_DISK_FULL, Storage::FileSystem::GetDiskFreeSpaceExW};
    let full = out.ancestors().find(|d| d.is_dir()).is_some_and(|d| {
        let (d, mut free) = (crate::w(&d.to_string_lossy()), 0u64);
        unsafe { GetDiskFreeSpaceExW(d.as_ptr(), &mut free, ptr::null_mut(), ptr::null_mut()) != 0 && free < size }
    });
    if full { Err(io::Error::from_raw_os_error(ERROR_DISK_FULL as i32)) } else { Ok(()) }
}

/// The mark Windows keeps on a downloaded file (empty = none). What comes out of a marked archive gets the same one, as from
/// Explorer: without it SmartScreen and Office's Protected View let the file through.
pub(crate) struct Zone(Vec<u8>);

impl Zone {
    pub(crate) fn of(archive: &Path) -> Self {
        Self(fs::read(stream(&exact(archive))).unwrap_or_default())
    }

    /// `file` keeps its time. On a disk without streams (FAT) it stays unmarked.
    pub(crate) fn mark(&self, file: &Path) {
        if self.0.is_empty() { return; }
        let file = exact(file);
        let Ok(time) = fs::metadata(&file).and_then(|m| m.modified()) else { return }; // not there: its stream would create it
        let Ok(mut f) = fs::File::create(stream(&file)) else { return };
        let _ = f.write_all(&self.0);
        let _ = f.set_modified(time);
    }
}

fn stream(file: &Path) -> PathBuf {
    let mut s = file.as_os_str().to_owned();
    s.push(":Zone.Identifier");
    s.into()
}
