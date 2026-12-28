//! What a process that may be elevated does with the user's normal rights: file work in folders any program of the user can
//! write to (`%APPDATA%`), and programs whose output it reads.
//!
//! Looking at a path first does not make the write safe there: the file, or a folder above it, can become a link to any
//! other place between the look and the write. So the write itself runs with the user's rights: then a link leads only to
//! where that program could write anyway.

use super::{elevated, paths::args_cmdline};
use std::{
    fs::File,
    io::{self, Read},
    mem::zeroed,
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::{CommandExt, ExitStatusExt},
    },
    path::Path,
    process::{Command, ExitStatus, Output},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{GENERIC_ALL, HANDLE_FLAG_INHERIT, SetHandleInformation},
    Security::{
        ACL_REVISION, AddAccessAllowedAce, CreateRestrictedToken, CreateWellKnownSid, DISABLE_MAX_PRIVILEGE, GetTokenInformation, ImpersonateLoggedOnUser, InitializeAcl, IsWellKnownSid, RevertToSelf,
        SECURITY_MAX_SID_SIZE, SID_AND_ATTRIBUTES, SetTokenInformation, TOKEN_ADJUST_DEFAULT, TOKEN_ASSIGN_PRIMARY, TOKEN_DEFAULT_DACL, TOKEN_DUPLICATE, TOKEN_MANDATORY_LABEL, TOKEN_OWNER, TOKEN_QUERY,
        TOKEN_USER, TokenDefaultDacl, TokenIntegrityLevel, TokenOwner, TokenUser, WELL_KNOWN_SID_TYPE, WinBuiltinAdministratorsSid, WinLocalSystemSid, WinMediumLabelSid,
    },
    System::Threading::{
        BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW, CreateProcessAsUserW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess, GetExitCodeProcess, INFINITE,
        InitializeProcThreadAttributeList, OpenProcessToken, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOEXW, UpdateProcThreadAttribute, WaitForSingleObject,
    },
};

/// Runs `f` on this thread with the user's normal rights. None, and `f` not run, when the admin ones cannot be put aside.
///
/// For plain file calls only: a program started inside still gets the process's own token, and a COM object made inside
/// can be one the user registered, loaded into the elevated process.
///
/// The installer uses [`super::as_user`] instead: it can run as SYSTEM, or as another admin than the user at the desktop.
pub fn as_plain_user<T>(f: impl FnOnce() -> T) -> Option<T> {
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

/// Runs the console program `exe` in the background, without a window, and gives what it wrote, as `Command::output` does, but
/// with the user's normal rights. An error, and nothing run, when the admin ones cannot be put aside.
pub fn output_as_user(exe: &str, args: &[&str]) -> io::Result<Output> {
    if elevated() {
        let token = plain_token().ok_or_else(io::Error::last_os_error)?;
        return output_with(&token, &args_cmdline(Path::new(exe), args));
    }
    Command::new(exe).args(args).creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS).output()
}

/// `Command::output` for a whole command line and another token, which std cannot do.
fn output_with(token: &OwnedHandle, line: &str) -> io::Result<Output> {
    let ((mut out, out_end), (mut err, err_end), nul) = (io::pipe()?, io::pipe()?, File::open("NUL")?);
    let ends = [nul.as_raw_handle(), out_end.as_raw_handle(), err_end.as_raw_handle()]; // all it inherits from this process
    let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
    let process = unsafe {
        let mut size = 0;
        InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size);
        let mut list = vec![0usize; size.div_ceil(size_of::<usize>())]; // usize: the list wants pointer alignment
        let mut si: STARTUPINFOEXW = zeroed();
        si.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        [si.StartupInfo.hStdInput, si.StartupInfo.hStdOutput, si.StartupInfo.hStdError] = ends;
        si.lpAttributeList = list.as_mut_ptr().cast();
        if InitializeProcThreadAttributeList(si.lpAttributeList, 1, 0, &mut size) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut pi: PROCESS_INFORMATION = zeroed();
        let flags = EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS;
        // shortcut: a program that another thread starts at this very moment can inherit the pipe ends too, and the reading
        // then goes on until that one ends; read from a file instead of pipes should that ever happen
        let ok = UpdateProcThreadAttribute(si.lpAttributeList, 0, PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize, ends.as_ptr().cast(), size_of_val(&ends), null_mut(), null()) != 0
            && ends.iter().all(|&h| SetHandleInformation(h, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) != 0)
            && CreateProcessAsUserW(token.as_raw_handle(), null(), line.as_mut_ptr(), null(), null(), 1, flags, null(), null(), &si.StartupInfo, &mut pi) != 0;
        let why = io::Error::last_os_error();
        DeleteProcThreadAttributeList(si.lpAttributeList);
        if !ok {
            return Err(why);
        }
        drop(OwnedHandle::from_raw_handle(pi.hThread));
        OwnedHandle::from_raw_handle(pi.hProcess)
    };
    drop((out_end, err_end)); // the program's own copies are the last ones: the reading ends with it
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    std::thread::scope(|s| {
        // both at once: a program that waits for room in one pipe never closes the other
        std::thread::Builder::new().spawn_scoped(s, || err.read_to_end(&mut stderr))?;
        out.read_to_end(&mut stdout)
    })?;
    let mut code = 0;
    unsafe {
        WaitForSingleObject(process.as_raw_handle(), INFINITE);
        GetExitCodeProcess(process.as_raw_handle(), &mut code);
    }
    Ok(Output { status: ExitStatus::from_raw(code), stdout, stderr })
}

/// This process's own token without what makes it an admin's: the Administrators group only denies, no privileges, Medium
/// integrity. Not the one of sihost.exe that programs are started with: the bar writes at sign-in, when it may not run yet.
///
/// What an admin's process makes belongs to Administrators and is open to them, not to the user by name. With that group out
/// a program could not open its own process and would end while it starts, so the user takes the group's place there.
fn plain_token() -> Option<OwnedHandle> {
    const SE_GROUP_INTEGRITY: u32 = 0x20;
    let (mut admins, mut medium, mut system) = (well_known(WinBuiltinAdministratorsSid)?, well_known(WinMediumLabelSid)?, well_known(WinLocalSystemSid)?);
    let off = SID_AND_ATTRIBUTES { Sid: admins.as_mut_ptr().cast(), Attributes: 0 };
    let label = TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: medium.as_mut_ptr().cast(), Attributes: SE_GROUP_INTEGRITY } };
    let (mut own, mut plain) = (null_mut(), null_mut());
    let (mut user, mut acl, mut size) = ([0u64; 16], [0u32; 40], 0); // a TOKEN_USER with its SID; a list of two SIDs
    let list = acl.as_mut_ptr().cast();
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ADJUST_DEFAULT | TOKEN_ASSIGN_PRIMARY, &mut own) == 0 {
            return None;
        }
        let own = OwnedHandle::from_raw_handle(own);
        if CreateRestrictedToken(own.as_raw_handle(), DISABLE_MAX_PRIVILEGE, 1, &off, 0, null(), 0, null(), &mut plain) == 0 {
            return None;
        }
        let plain = OwnedHandle::from_raw_handle(plain);
        if GetTokenInformation(own.as_raw_handle(), TokenUser, user.as_mut_ptr().cast(), size_of_val(&user) as u32, &mut size) == 0 {
            return None;
        }
        let owner = TOKEN_OWNER { Owner: (*user.as_ptr().cast::<TOKEN_USER>()).User.Sid };
        if IsWellKnownSid(owner.Owner, WinLocalSystemSid) != 0 {
            return None; // SYSTEM is all-powerful by its own name, not by the group
        }
        let open_to = TOKEN_DEFAULT_DACL { DefaultDacl: list };
        (InitializeAcl(list, size_of_val(&acl) as u32, ACL_REVISION) != 0
            && AddAccessAllowedAce(list, ACL_REVISION, GENERIC_ALL, owner.Owner) != 0
            && AddAccessAllowedAce(list, ACL_REVISION, GENERIC_ALL, system.as_mut_ptr().cast()) != 0
            && SetTokenInformation(plain.as_raw_handle(), TokenOwner, (&raw const owner).cast(), size_of_val(&owner) as u32) != 0
            && SetTokenInformation(plain.as_raw_handle(), TokenDefaultDacl, (&raw const open_to).cast(), size_of_val(&open_to) as u32) != 0
            && SetTokenInformation(plain.as_raw_handle(), TokenIntegrityLevel, (&raw const label).cast(), size_of_val(&label) as u32) != 0)
            .then_some(plain)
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

    #[test]
    fn a_program_run_with_plain_rights_gives_all_it_wrote_and_its_exit_code() {
        let token = plain_token().unwrap();
        // far more than a pipe holds, on both, and the exit code
        let cmd = format!(r#""{}" /d /c "(for /l %i in (1,1,3000) do @(echo out %i& echo err %i 1>&2))& exit 3""#, super::super::system_program("cmd.exe"));
        let ran = output_with(&token, &cmd).unwrap();
        let lines = |b: &[u8], end: &str| (String::from_utf8_lossy(b).lines().count(), String::from_utf8_lossy(b).trim_end().ends_with(end));
        assert_eq!((ran.status.code(), lines(&ran.stdout, "out 3000"), lines(&ran.stderr, "err 3000")), (Some(3), (3000, true), (3000, true)));
        // Medium integrity, whatever this process has
        let groups = output_with(&token, &format!(r#""{}" /groups"#, super::super::system_program("whoami.exe"))).unwrap();
        assert!(groups.status.success() && String::from_utf8_lossy(&groups.stdout).contains("S-1-16-8192"));
        assert!(output_with(&token, r#""C:\no such folder\x.exe""#).is_err());
        assert!(output_as_user(&super::super::system_program("whoami.exe"), &["/user"]).is_ok_and(|o| o.status.success() && !o.stdout.is_empty()));
    }
}
