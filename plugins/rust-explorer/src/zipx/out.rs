//! What an unpacked file needs besides its data: room on the disk (the mark of a downloaded file is in `mark.rs`).
use std::{io, path::Path, ptr};

/// Refuses `size` bytes that do not fit on the disk `out` will be on; a disk that does not tell its free space is not judged.
pub(super) fn room(out: &Path, size: u64) -> io::Result<()> {
    use windows_sys::Win32::{Foundation::ERROR_DISK_FULL, Storage::FileSystem::GetDiskFreeSpaceExW};
    let full = out.ancestors().find(|d| d.is_dir()).is_some_and(|d| {
        let (d, mut free) = (crate::w(&d.to_string_lossy()), 0u64);
        unsafe { GetDiskFreeSpaceExW(d.as_ptr(), &mut free, ptr::null_mut(), ptr::null_mut()) != 0 && free < size }
    });
    if full { Err(io::Error::from_raw_os_error(ERROR_DISK_FULL as i32)) } else { Ok(()) }
}
