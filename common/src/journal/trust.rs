//! Who can have written a file that an elevated program acts on. Everyone may create files and folders under %ProgramData%, so
//! one found there says nothing by itself: its owner and its access list do.
use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::{
        ACCESS_ALLOWED_ACE, ACL,
        Authorization::{GetSecurityInfo, SE_FILE_OBJECT},
        DACL_SECURITY_INFORMATION, GetAce, IsWellKnownSid, OWNER_SECURITY_INFORMATION, PSID, WinBuiltinAdministratorsSid, WinLocalSystemSid,
    },
    Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE},
};

/// Opens the file or folder at `path` when `trusted` accepts its owner and access list, else "access denied". The check is made
/// on the handle that is returned, so nothing can be swapped in between; a link is refused, not followed. `share`: FILE_SHARE_*.
fn open_if(path: &Path, share: u32, trusted: fn(PSID, *const ACL) -> bool) -> io::Result<File> {
    let file = OpenOptions::new().read(true).share_mode(share).custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
    if file.metadata()?.file_type().is_symlink() {
        return Err(io::Error::from_raw_os_error(5));
    }
    let (mut owner, mut dacl, mut sd) = (null_mut(), null_mut(), null_mut());
    let error = unsafe { GetSecurityInfo(file.as_raw_handle(), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION, &mut owner, null_mut(), &mut dacl, null_mut(), &mut sd) };
    if error != 0 {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    let ok = trusted(owner, dacl);
    unsafe { LocalFree(sd) };
    if ok { Ok(file) } else { Err(io::Error::from_raw_os_error(5)) }
}

fn is_admin(sid: PSID) -> bool {
    unsafe { IsWellKnownSid(sid, WinBuiltinAdministratorsSid) != 0 || IsWellKnownSid(sid, WinLocalSystemSid) != 0 }
}

/// Owned by an administrator, and nobody else is given more than reading: not even in what is created inside a folder.
fn only_admins_write(owner: PSID, dacl: *const ACL) -> bool {
    const READ: u32 = 0x1200A9 | 0xA000_0000; // read and execute, spelled out and as the generic rights
    // no list at all lets everyone do everything
    is_admin(owner) && !dacl.is_null() && (0..unsafe { (*dacl).AceCount } as u32).all(|i| {
        let mut ace = null_mut();
        if unsafe { GetAce(dacl, i, &mut ace) } == 0 {
            return false;
        }
        let ace = ace as *mut ACCESS_ALLOWED_ACE;
        match unsafe { (*ace).Header.AceType } {
            0 => unsafe { (*ace).Mask & !READ == 0 || is_admin((&raw mut (*ace).SidStart).cast()) }, // ACCESS_ALLOWED_ACE_TYPE
            1 => true, // ACCESS_DENIED_ACE_TYPE
            _ => false,
        }
    })
}

/// `path` belongs to Administrators or SYSTEM: an elevated program made it. Others may still be allowed to write to it.
pub fn admin_owned(path: &Path) -> bool {
    open_if(path, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, |owner, _| is_admin(owner)).is_ok()
}

/// Opens a file or folder that only administrators can have written, for reading; "access denied" when others could have.
pub fn open_admin_only(path: &Path) -> io::Result<File> {
    open_admin_only_shared(path, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
}

/// `open_admin_only`, while others may do with the file only what `share` (FILE_SHARE_*) allows.
pub fn open_admin_only_shared(path: &Path, share: u32) -> io::Result<File> {
    open_if(path, share, only_admins_write)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Security::{Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1}, GetSecurityDescriptorDacl, GetSecurityDescriptorOwner};

    fn trusted(sddl: &str) -> bool {
        let text: Vec<u16> = sddl.encode_utf16().chain([0]).collect();
        let (mut sd, mut owner, mut dacl, mut present, mut default) = (null_mut(), null_mut(), null_mut(), 0, 0);
        unsafe {
            assert_ne!(ConvertStringSecurityDescriptorToSecurityDescriptorW(text.as_ptr(), SDDL_REVISION_1, &mut sd, null_mut()), 0, "{sddl}");
            assert_ne!(GetSecurityDescriptorOwner(sd, &mut owner, &mut default), 0);
            assert_ne!(GetSecurityDescriptorDacl(sd, &mut present, &mut dacl, &mut default), 0);
            let ok = only_admins_write(owner, dacl);
            LocalFree(sd);
            ok
        }
    }

    #[test]
    fn trusts_only_what_administrators_alone_can_write() {
        for sddl in [
            "O:BAD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;0x1200a9;;;BU)", // what debloat puts on its folder
            "O:SYD:(A;ID;FA;;;SY)(A;ID;FA;;;BA)(A;ID;0x1200a9;;;BU)",        // a file an elevated program made in ProgramData
            "O:BAD:P(D;;FA;;;BU)(A;;FA;;;BA)(A;;GRGX;;;WD)",
        ] {
            assert!(trusted(sddl), "{sddl}");
        }
        for sddl in [
            "O:S-1-5-21-1-2-3-1001D:P(A;;FA;;;BA)", // a user's own file: they can always change its list
            "O:BAD:P(A;;FA;;;BA)(A;;FA;;;S-1-5-21-1-2-3-1001)",
            "O:BAD:(A;OICIID;FA;;;BA)(A;OICIID;0x1200a9;;;BU)(A;CIID;0x116;;;BU)", // a plain folder in ProgramData: users add files
            "O:BAD:P(A;;FA;;;BA)(A;OICIIO;FA;;;BU)", // users may write in what is made inside
            "O:BAD:P(A;;FA;;;BA)(A;;GA;;;WD)",
            "O:BAD:NO_ACCESS_CONTROL",
        ] {
            assert!(!trusted(sddl), "{sddl}");
        }
    }

    #[test]
    fn a_users_own_file_is_refused_and_a_missing_one_is_missing() {
        let file = std::env::temp_dir().join(format!("winrust-trust-{}", std::process::id()));
        std::fs::write(&file, "svc|DiagTrack|auto\n").unwrap();
        assert_eq!(open_admin_only(&file).unwrap_err().raw_os_error(), Some(5));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(open_admin_only(&file).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert!(!admin_owned(&file));
        // SYSTEM made ProgramData itself, and everyone may add to it
        let shared = crate::launch::program_data_dir();
        assert!(admin_owned(Path::new(&shared)));
        assert_eq!(open_admin_only(Path::new(&shared)).unwrap_err().raw_os_error(), Some(5));
    }
}
