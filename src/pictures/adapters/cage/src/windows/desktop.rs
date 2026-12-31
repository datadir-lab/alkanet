// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! A hidden window station and desktop of their own for the decoders, which only the `AppContainer` and the app may
//! use. Windows
//! stops a program at start-up if it may not use its desktop, and the person's desktop stays closed to the decoders.

use super::container::{self, Sid};
use super::{done, text};
use std::ffi::OsStr;
use std::io;
use std::ptr;
use std::sync::OnceLock;
use windows_sys::Win32::Foundation::GENERIC_ALL;
use windows_sys::Win32::Security::{
    InitializeSecurityDescriptor, SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR,
    SetSecurityDescriptorDacl,
};
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseWindowStation, CreateDesktopW, CreateWindowStationW, GetProcessWindowStation, HWINSTA,
    SetProcessWindowStation,
};

/// `WINSTA_ALL_ACCESS`, for the app, which creates the window station.
const STATION_ACCESS: u32 = 0x37f;
/// `SECURITY_DESCRIPTOR_REVISION`.
const REVISION: u32 = 1;
const DESKTOP: &str = "decoder";

/// `window station\desktop`, ending with a zero, for `STARTUPINFOW::lpDesktop`. Both are made once for each run of
/// the app, and stay open until it ends, so that every decoder can open them.
pub fn path(sid: &Sid) -> io::Result<Vec<u16>> {
    static PATH: OnceLock<Result<Vec<u16>, String>> = OnceLock::new();
    let made = PATH.get_or_init(|| create(sid).map_err(|error| error.to_string()));
    made.clone()
        .map_err(|error| io::Error::other(format!("no desktop for the decoders: {error}")))
}

fn create(sid: &Sid) -> io::Result<Vec<u16>> {
    let acl = container::container_and_person(sid, GENERIC_ALL)?;
    let mut descriptor = SECURITY_DESCRIPTOR::default();
    let place = ptr::from_mut(&mut descriptor).cast();
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: `place` points to a whole `SECURITY_DESCRIPTOR`, which lives until the end.
    done(unsafe { InitializeSecurityDescriptor(place, REVISION) })?;
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: `place` was initialized above, and `acl.0` is a valid list that lives as long as the descriptor.
    done(unsafe { SetSecurityDescriptorDacl(place, 1, acl.0.cast(), 0) })?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).map_err(io::Error::other)?,
        lpSecurityDescriptor: place,
        bInheritHandle: 0,
    };
    let station = format!("alkanet-decoder-{}", std::process::id());
    let name = text::wide(OsStr::new(&station))?;
    let rules = &raw const attributes;
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: `name` ends with a zero, and `rules` and the descriptor it points to are valid during the call.
    let created = unsafe { CreateWindowStationW(name.as_ptr(), 0, STATION_ACCESS, rules) };
    if created.is_null() {
        return Err(io::Error::last_os_error());
    }
    let made = inside(created, &attributes);
    if made.is_err() {
        #[allow(unsafe_code, reason = "a system call")]
        // SAFETY: `created` is a valid window station handle that only this function holds.
        let _ = unsafe { CloseWindowStation(created) };
    }
    made?;
    text::wide(OsStr::new(&format!("{station}\\{DESKTOP}")))
}

/// Creates the desktop inside `station`, which Windows allows only for the window station of this process, and then
/// returns the app to its own window station at once.
fn inside(station: HWINSTA, attributes: &SECURITY_ATTRIBUTES) -> io::Result<()> {
    let name = text::wide(OsStr::new(DESKTOP))?;
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: no arguments; the handle that it returns is not closed.
    let own = unsafe { GetProcessWindowStation() };
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: `station` is a valid window station handle.
    done(unsafe { SetProcessWindowStation(station) })?;
    let (n, none, rules) = (name.as_ptr(), ptr::null(), ptr::from_ref(attributes));
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: `n` ends with a zero, no device or mode is given, and `rules` is valid during the call.
    let desktop = unsafe { CreateDesktopW(n, none, none.cast(), 0, GENERIC_ALL, rules) };
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: `own` is the window station that this process had before.
    done(unsafe { SetProcessWindowStation(own) })?;
    if desktop.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
