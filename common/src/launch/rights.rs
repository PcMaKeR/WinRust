//! File work, from a process that may be elevated, in folders any program of the user can write to (`%APPDATA%`).
//!
//! Looking at a path first does not make the write safe there: the file, or a folder above it, can become a link to any
//! other place between the look and the write. So the write itself runs with the user's rights: then a link leads only to
//! where that program could write anyway.

use super::elevated;
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Security::{
        CreateRestrictedToken, CreateWellKnownSid, DISABLE_MAX_PRIVILEGE, ImpersonateLoggedOnUser, RevertToSelf, SECURITY_MAX_SID_SIZE, SID_AND_ATTRIBUTES, SetTokenInformation, TOKEN_ADJUST_DEFAULT,
        TOKEN_DUPLICATE, TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenIntegrityLevel, WELL_KNOWN_SID_TYPE, WinBuiltinAdministratorsSid, WinMediumLabelSid,
    },
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

/// Runs `f` on this thread with the user's normal rights. None, and `f` not run, when the admin ones cannot be put aside.
///
/// For plain file calls only: a program started inside still gets the process's own token, and a COM object made inside
/// can be one the user registered, loaded into the elevated process.
pub fn as_user<T>(f: impl FnOnce() -> T) -> Option<T> {
    if elevated() { without_admin(f) } else { Some(f()) }
}

fn without_admin<T>(f: impl FnOnce() -> T) -> Option<T> {
    struct Back;
    impl Drop for Back {
        fn drop(&mut self) {
            unsafe { RevertToSelf() };
        }
    }
    let token = plain_token()?;
    if unsafe { ImpersonateLoggedOnUser(token.as_raw_handle()) } == 0 {
        return None;
    }
    let _back = Back; // also when `f` panics
    Some(f())
}

/// This process's own token without what makes it an admin's: the Administrators group only denies, no privileges, Medium
/// integrity. Not the one of sihost.exe that programs are started with: the bar writes at sign-in, when it may not run yet.
fn plain_token() -> Option<OwnedHandle> {
    const SE_GROUP_INTEGRITY: u32 = 0x20;
    let (mut admins, mut medium) = (well_known(WinBuiltinAdministratorsSid)?, well_known(WinMediumLabelSid)?);
    let off = SID_AND_ATTRIBUTES { Sid: admins.as_mut_ptr().cast(), Attributes: 0 };
    let label = TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: medium.as_mut_ptr().cast(), Attributes: SE_GROUP_INTEGRITY } };
    let (mut own, mut plain) = (null_mut(), null_mut());
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ADJUST_DEFAULT, &mut own) == 0 {
            return None;
        }
        let own = OwnedHandle::from_raw_handle(own);
        if CreateRestrictedToken(own.as_raw_handle(), DISABLE_MAX_PRIVILEGE, 1, &off, 0, null(), 0, null(), &mut plain) == 0 {
            return None;
        }
        let plain = OwnedHandle::from_raw_handle(plain);
        (SetTokenInformation(plain.as_raw_handle(), TokenIntegrityLevel, (&raw const label).cast(), size_of_val(&label) as u32) != 0).then_some(plain)
    }
}

fn well_known(kind: WELL_KNOWN_SID_TYPE) -> Option<[u32; SECURITY_MAX_SID_SIZE as usize / 4]> {
    let mut sid = [0; SECURITY_MAX_SID_SIZE as usize / 4];
    let mut size = SECURITY_MAX_SID_SIZE;
    (unsafe { CreateWellKnownSid(kind, null_mut(), sid.as_mut_ptr().cast(), &mut size) } != 0).then_some(sid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, OpenThreadToken};

    /// Another token than the process's own is on this thread.
    fn borrowed() -> bool {
        let mut token = null_mut();
        let on = unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut token) } != 0;
        if on {
            drop(unsafe { OwnedHandle::from_raw_handle(token) });
        }
        on
    }

    #[test]
    fn the_admin_rights_are_off_inside_and_back_afterwards() {
        let before = elevated(); // the CI runner is, a developer's shell is not
        let file = std::env::temp_dir().join(format!("winrust-as-user-{}.txt", std::process::id()));
        assert_eq!(without_admin(|| (borrowed(), elevated(), std::fs::write(&file, "x").is_ok())), Some((true, false, true)));
        assert_eq!((borrowed(), elevated()), (false, before));
        let _ = std::fs::remove_file(file);
    }
}
