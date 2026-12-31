// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Creates the program inside its job and its `AppContainer` at once, so that none of its code runs outside them.

use super::container::{self, Sid};
use super::{desktop, done, job, text};
use std::ffi::OsString;
use std::io::{self, PipeReader, PipeWriter};
use std::marker::PhantomData;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr;
use windows_sys::Win32::Foundation::{HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation};
use windows_sys::Win32::Security::SECURITY_CAPABILITIES;
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DETACHED_PROCESS, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList,
    LPPROC_THREAD_ATTRIBUTE_LIST, PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_JOB_LIST,
    PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, PROCESS_INFORMATION, STARTF_USESTDHANDLES,
    STARTUPINFOEXW, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};

/// `PROCESS_CREATION_CHILD_PROCESS_RESTRICTED`: the program may start no program, not even through a broker.
const CHILD_PROCESS_RESTRICTED: u32 = 1;

/// A program in its cage. Dropping it stops the program; closing the job would too.
pub struct Caged {
    process: OwnedHandle,
    job: OwnedHandle,
    input: Option<PipeWriter>,
    output: Option<PipeReader>,
}

impl Caged {
    /// What the program reads, and what it answers. Only once.
    pub fn pipes(&mut self) -> Option<(PipeWriter, PipeReader)> {
        Some((self.input.take()?, self.output.take()?))
    }

    /// Waits until the program ends, and says how: its exit code, or the status that stopped it.
    ///
    /// # Errors
    /// If the system does not tell.
    pub fn wait(&mut self) -> io::Result<u32> {
        let process = self.process.as_raw_handle();
        #[allow(unsafe_code, reason = "a system call")]
        // SAFETY: `process` is a valid handle to the program for the whole call.
        let _ = unsafe { WaitForSingleObject(process, INFINITE) };
        let mut code = 0;
        let place = &raw mut code;
        #[allow(unsafe_code, reason = "a system call")]
        // SAFETY: `process` is valid, and `place` is a place for the result.
        done(unsafe { GetExitCodeProcess(process, place) })?;
        Ok(code)
    }

    /// The most memory that the program has committed so far, as its job counts it.
    ///
    /// # Errors
    /// If the system does not tell.
    pub fn peak_memory(&self) -> io::Result<u64> {
        let limits = job::query(Some(&self.job))?;
        u64::try_from(limits.PeakProcessMemoryUsed).map_err(io::Error::other)
    }
}

impl Drop for Caged {
    fn drop(&mut self) {
        let process = self.process.as_raw_handle();
        #[allow(unsafe_code, reason = "a system call")]
        // SAFETY: `process` is a valid handle to the program, which may already have ended.
        let _ = unsafe { TerminateProcess(process, 1) };
        #[allow(unsafe_code, reason = "a system call")]
        // SAFETY: the same handle, which stays valid until the fields are dropped after this.
        let _ = unsafe { WaitForSingleObject(process, INFINITE) };
    }
}

/// Starts `program` with `arguments` and only the settings of `text::environment`, in a new job that lets it commit at most `memory`
/// bytes, in the `AppContainer` with no capabilities. It gets no handle for errors, so what it writes there is lost.
///
/// # Errors
/// If any step fails. Then no program runs.
pub fn start(program: &Path, arguments: &[OsString], memory: u64) -> io::Result<Caged> {
    let program = text::absolute(program)?;
    let sid = Sid::new()?;
    // If the entry cannot be added, the program may still be readable, as under Program Files. If it is not, the
    // system refuses to create the process below, and nothing is decoded.
    let _ = container::grant_once(&program, &sid);
    let job = job::new(usize::try_from(memory).map_err(io::Error::other)?)?;
    let (child_input, input) = io::pipe()?;
    let (output, child_output) = io::pipe()?;
    inheritable(&child_input)?;
    inheritable(&child_output)?;
    let inherited = [child_input.as_raw_handle(), child_output.as_raw_handle()];
    let process = create(&program, arguments, &sid, &job, inherited)?;
    drop((child_input, child_output));
    Ok(Caged {
        process,
        job,
        input: Some(input),
        output: Some(output),
    })
}

/// Only these handles reach the program, through `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`.
fn inheritable(handle: &impl AsRawHandle) -> io::Result<()> {
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: the handle is valid, because the caller owns it for the whole call.
    let result = unsafe {
        SetHandleInformation(
            handle.as_raw_handle(),
            HANDLE_FLAG_INHERIT,
            HANDLE_FLAG_INHERIT,
        )
    };
    done(result)
}

/// The values that the attributes point to live in this function until `CreateProcessW` has returned.
fn create(
    program: &Path,
    arguments: &[OsString],
    sid: &Sid,
    job: &OwnedHandle,
    inherited: [HANDLE; 2],
) -> io::Result<OwnedHandle> {
    let jobs = [job.as_raw_handle()];
    let capabilities = SECURITY_CAPABILITIES {
        AppContainerSid: sid.raw(),
        ..SECURITY_CAPABILITIES::default()
    };
    let policy = CHILD_PROCESS_RESTRICTED;
    let mut attributes = Attributes::new(4)?;
    attributes.set(PROC_THREAD_ATTRIBUTE_JOB_LIST, &jobs)?;
    attributes.set(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, &capabilities)?;
    attributes.set(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &inherited)?;
    attributes.set(PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, &policy)?;
    let mut desktop = desktop::path(sid)?;
    let mut startup = startup(&mut attributes, inherited)?;
    startup.StartupInfo.lpDesktop = desktop.as_mut_ptr();
    let application = text::wide(program.as_os_str())?;
    let mut line = text::command_line(program, arguments)?;
    let environment = text::environment()?;
    let folder = text::system_folder()?;
    let folder = folder.as_ref().map_or(ptr::null(), Vec::as_ptr);
    // No console at all (not `CREATE_NO_WINDOW`): a console program starts `conhost.exe`, which the child-process
    // policy forbids, and the program then stops at start-up with `STATUS_DLL_INIT_FAILED` (found on CI in 2026).
    let flags = EXTENDED_STARTUPINFO_PRESENT | DETACHED_PROCESS | CREATE_UNICODE_ENVIRONMENT;
    let mut created = PROCESS_INFORMATION::default();
    #[allow(unsafe_code, reason = "a system call")]
    // SAFETY: `application` ends with a zero; `line` ends with a zero and is writable, as the call may change it;
    // `environment` is a block of settings that ends with two zeros; `folder` is null or ends with a zero, and `desktop` ends with a zero; `startup` and its attribute list are valid, and what the list points to
    // (`jobs`, `capabilities`, `inherited`, `policy`) lives until after the call; `created` is a place for the result.
    let result = unsafe {
        CreateProcessW(
            application.as_ptr(),
            line.as_mut_ptr(),
            ptr::null(),
            ptr::null(),
            1,
            flags,
            environment.as_ptr().cast(),
            folder,
            ptr::from_ref(&startup).cast(),
            &raw mut created,
        )
    };
    done(result)?;
    #[allow(unsafe_code, reason = "taking ownership of two handles")]
    // SAFETY: the call succeeded, so both handles are new and valid, and nothing else owns them.
    let (process, thread) = unsafe {
        (
            OwnedHandle::from_raw_handle(created.hProcess),
            OwnedHandle::from_raw_handle(created.hThread),
        )
    };
    drop(thread);
    Ok(process)
}

/// Where the program reads and writes, and its attributes.
fn startup(attributes: &mut Attributes, inherited: [HANDLE; 2]) -> io::Result<STARTUPINFOEXW> {
    let mut startup = STARTUPINFOEXW::default();
    startup.StartupInfo.cb =
        u32::try_from(size_of::<STARTUPINFOEXW>()).map_err(io::Error::other)?;
    startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    // No handle for errors: the standard library then drops what is written there.
    [
        startup.StartupInfo.hStdInput,
        startup.StartupInfo.hStdOutput,
    ] = inherited;
    startup.lpAttributeList = attributes.raw();
    Ok(startup)
}

/// A list of process attributes. Each value must outlive the list, which the lifetime `'a` makes sure of.
struct Attributes<'a> {
    /// Pointer-aligned, and never resized, so the list does not move.
    buffer: Vec<usize>,
    values: PhantomData<&'a ()>,
}

impl<'a> Attributes<'a> {
    fn new(count: u32) -> io::Result<Self> {
        let mut size = 0;
        let place = &raw mut size;
        #[allow(unsafe_code, reason = "a system call")]
        // SAFETY: a null list only asks for the size, which is written to `place`. This call always fails.
        let _ = unsafe { InitializeProcThreadAttributeList(ptr::null_mut(), count, 0, place) };
        let mut buffer = vec![0_usize; size.div_ceil(size_of::<usize>())];
        #[allow(unsafe_code, reason = "a system call")]
        // SAFETY: `buffer` has at least `size` bytes, aligned for pointers, and lives as long as the list.
        let result = unsafe {
            InitializeProcThreadAttributeList(buffer.as_mut_ptr().cast(), count, 0, &raw mut size)
        };
        done(result)?;
        Ok(Self {
            buffer,
            values: PhantomData,
        })
    }

    fn raw(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.buffer.as_mut_ptr().cast()
    }

    fn set<T>(&mut self, attribute: u32, value: &'a T) -> io::Result<()> {
        let attribute = usize::try_from(attribute).map_err(io::Error::other)?;
        let list = self.raw();
        #[allow(unsafe_code, reason = "a system call")]
        // SAFETY: the list was initialized in `new`; `value` is a valid `T` of its size, and outlives the list.
        let result = unsafe {
            UpdateProcThreadAttribute(
                list,
                0,
                attribute,
                ptr::from_ref(value).cast(),
                size_of::<T>(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        done(result)
    }
}

impl Drop for Attributes<'_> {
    fn drop(&mut self) {
        let list = self.raw();
        #[allow(unsafe_code, reason = "a system call")]
        // SAFETY: the list was initialized in `new`, and is deleted only here.
        unsafe {
            DeleteProcThreadAttributeList(list);
        }
    }
}
