//! What an unpacked file needs besides its data: room on the disk, and the mark of a downloaded file.
use crate::exact::exact;
use std::{fs, io::{self, Write}, path::{Path, PathBuf}, ptr};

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
