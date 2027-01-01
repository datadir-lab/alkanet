// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The `AppContainer` of the program: its profile and SID, and read access to the program file for it.

use super::{text, win32};
use std::ffi::{OsStr, c_void};
use std::io;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Authorization::{
    EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW, SE_FILE_OBJECT, SetEntriesInAclW,
    SetNamedSecurityInfoW, TRUSTEE_IS_NAME, TRUSTEE_IS_SID, TRUSTEE_IS_USER,
    TRUSTEE_IS_WELL_KNOWN_GROUP, TRUSTEE_W,
};
use windows_sys::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeriveAppContainerSidFromAppContainerName,
};
use windows_sys::Win32::Security::{ACL, DACL_SECURITY_INFORMATION, FreeSid, NO_INHERITANCE, PSID};
use windows_sys::Win32::Storage::FileSystem::{FILE_GENERIC_EXECUTE, FILE_GENERIC_READ};

/// The name of the `AppContainer`. It names the app, never a person or a picture.
const NAME: &str = "alkanet.picture-decoder";

/// `HRESULT_FROM_WIN32(ERROR_ALREADY_EXISTS)`: the profile was made by an earlier picture.
#[allow(
    clippy::cast_possible_wrap,
    reason = "an HRESULT is the same 32 bits as a signed number"
)]
const ALREADY_EXISTS: i32 = 0x8007_00B7_u32 as i32;

/// The SID of the `AppContainer`. Windows starts a program in an `AppContainer` only if its profile exists (the
/// derived SID alone gave `ERROR_FILE_NOT_FOUND` in 2026), so the profile is made once and then reused.
pub struct Sid(PSID);

impl Sid {
    /// The SID, from the profile. Only the first call of an app run makes the profile; later ones only derive the SID,
    /// which needs no lock and no registry.
    pub fn new() -> io::Result<Self> {
        // Decoders start side by side. A second caller must wait until the first has finished the profile, or its
        // SID names a profile that does not work yet (`ERROR_FILE_NOT_FOUND`, `ERROR_BAD_ENVIRONMENT` on CI in 2026).
        static MAKING: Mutex<()> = Mutex::new(());
        static MADE: AtomicBool = AtomicBool::new(false);
        let name = text::wide(OsStr::new(NAME))?;
        if MADE.load(Ordering::Acquire) {
            return Self::derive(&name);
        }
        let _one_at_a_time = MAKING.lock().unwrap_or_else(PoisonError::into_inner);
        if MADE.load(Ordering::Acquire) {
            return Self::derive(&name);
        }
        let sid = Self::make(&name)?;
        MADE.store(true, Ordering::Release);
        Ok(sid)
    }

    fn make(name: &[u16]) -> io::Result<Self> {
        let mut sid = ptr::null_mut();
        let place = &raw mut sid;
        let n = name.as_ptr();
        #[allow(unsafe_code, reason = "a system call")]
        // SAFETY: the three strings end with a zero, no capabilities are passed, and `place` is a place for the result.
        let result = unsafe { CreateAppContainerProfile(n, n, n, ptr::null(), 0, place) };
        if result == ALREADY_EXISTS {
            return Self::derive(name);
        }
        Self::checked(result, sid)
    }

    fn derive(name: &[u16]) -> io::Result<Self> {
        let mut sid = ptr::null_mut();
        let place = &raw mut sid;
        #[allow(unsafe_code, reason = "a system call")]
        // SAFETY: `name` ends with a zero, and `place` is a place for the result.
        let result = unsafe { DeriveAppContainerSidFromAppContainerName(name.as_ptr(), place) };
        Self::checked(result, sid)
    }

    fn checked(result: i32, sid: PSID) -> io::Result<Self> {
        if result < 0 || sid.is_null() {
            return Err(io::Error::other(format!(
                "no `AppContainer` SID: {result:#x}"
            )));
        }
        Ok(Self(sid))
    }

    pub const fn raw(&self) -> PSID {
        self.0
    }
}

impl Drop for Sid {
    fn drop(&mut self) {
        #[allow(unsafe_code, reason = "a system call")]
        // SAFETY: the SID came from `CreateAppContainerProfile` or `DeriveAppContainerSidFromAppContainerName`, which
        // both say to free it with `FreeSid`, and it is freed only here.
        unsafe {
            FreeSid(self.0);
        }
    }
}

/// Memory that the system allocated for us, freed with `LocalFree`.
pub struct Local(pub *mut c_void);

impl Drop for Local {
    fn drop(&mut self) {
        if !self.0.is_null() {
            #[allow(unsafe_code, reason = "a system call")]
            // SAFETY: the memory came from a system call that says to free it with `LocalFree`, and only here.
            unsafe {
                LocalFree(self.0);
            }
        }
    }
}

/// Like `grant`, but each program file only once per app run: a file that got its entry keeps it.
pub fn grant_once(program: &Path, sid: &Sid) -> io::Result<()> {
    static READABLE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    let mut readable = READABLE.lock().unwrap_or_else(PoisonError::into_inner);
    if readable.iter().any(|known| known == program) {
        return Ok(());
    }
    grant(program, sid)?;
    readable.push(program.to_path_buf());
    Ok(())
}

/// Lets the `AppContainer` read and run this one file, and nothing else. A file that already has the entry is left as
/// it is. Never the folder, and never all `AppContainers`.
fn grant(program: &Path, sid: &Sid) -> io::Result<()> {
    let path = text::wide(program.as_os_str())?;
    let mut old: *mut ACL = ptr::null_mut();
    let mut descriptor = ptr::null_mut();
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: `path` ends with a zero, `old` and `descriptor` are places for the results, and the owner, the group
    // and the SACL are not asked for.
    let error = unsafe {
        GetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            &raw mut old,
            ptr::null_mut(),
            &raw mut descriptor,
        )
    };
    // `old` points into `descriptor`, which lives until the end.
    let descriptor = Local(descriptor);
    win32(error)?;
    if old.is_null() {
        // No list at all lets everyone in.
        return Ok(());
    }
    let access = entry(sid, FILE_GENERIC_READ | FILE_GENERIC_EXECUTE);
    let mut new: *mut ACL = ptr::null_mut();
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: one valid entry whose SID lives in `sid`, `old` is a valid list inside `descriptor`, and `new` is a
    // place for the result.
    let error = unsafe { SetEntriesInAclW(1, &raw const access, old, &raw mut new) };
    let new = Local(new.cast());
    win32(error)?;
    if same(old, new.0.cast()) {
        return Ok(());
    }
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: `path` ends with a zero, `new.0` is a valid list, and only the DACL is set, so the others are null.
    let error = unsafe {
        SetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            new.0.cast(),
            ptr::null(),
        )
    };
    drop(descriptor);
    win32(error)
}

/// An access list that lets this `AppContainer` and the person who runs the app in, with `rights`. Windows checks
/// the creator of a window station or desktop against its new list, so the person must be on it.
pub fn container_and_person(sid: &Sid, rights: u32) -> io::Result<Local> {
    let person = text::wide(OsStr::new("CURRENT_USER"))?;
    let mut entries = [entry(sid, rights), entry(sid, rights)];
    entries[1].Trustee = TRUSTEE_W {
        TrusteeForm: TRUSTEE_IS_NAME,
        TrusteeType: TRUSTEE_IS_USER,
        ptstrName: person.as_ptr().cast_mut(),
        ..TRUSTEE_W::default()
    };
    let mut new: *mut ACL = ptr::null_mut();
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: two valid entries, whose SID lives in `sid` and whose name lives in `person`, no old list, and `new` is
    // a place for the result.
    let error = unsafe { SetEntriesInAclW(2, entries.as_ptr(), ptr::null(), &raw mut new) };
    let new = Local(new.cast());
    win32(error)?;
    Ok(new)
}

/// `rights` for this one SID.
fn entry(sid: &Sid, rights: u32) -> EXPLICIT_ACCESS_W {
    EXPLICIT_ACCESS_W {
        grfAccessPermissions: rights,
        grfAccessMode: GRANT_ACCESS,
        grfInheritance: NO_INHERITANCE,
        Trustee: TRUSTEE_W {
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: TRUSTEE_IS_WELL_KNOWN_GROUP,
            ptstrName: sid.raw().cast(),
            ..TRUSTEE_W::default()
        },
    }
}

/// Whether two access lists are the same, byte for byte.
fn same(old: *const ACL, new: *const ACL) -> bool {
    if new.is_null() {
        return false;
    }
    #[allow(unsafe_code, reason = "reading two lists that the system wrote")]
    // SAFETY: both point to valid lists, whose first `AclSize` bytes are readable while they live.
    unsafe {
        let bytes = |acl: *const ACL| {
            std::slice::from_raw_parts(acl.cast::<u8>(), usize::from((*acl).AclSize))
        };
        bytes(old) == bytes(new)
    }
}
