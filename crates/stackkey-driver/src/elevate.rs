#![expect(
    clippy::cast_possible_truncation,
    reason = "Windows uses 32 bits for the sizes of small structures"
)]

use std::{env, ffi::OsStr, io, os::windows::ffi::OsStrExt as _, ptr};

use thiserror::Error;
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_CANCELLED, WAIT_OBJECT_0},
    System::{
        Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize},
        Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
    },
    UI::{
        Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
        WindowsAndMessaging::SW_HIDE,
    },
};

/// The reason why the program with administrator rights was not successful.
#[derive(Debug, Error)]
pub enum ElevateError {
    /// The user did not give permission.
    #[error("the user did not give permission")]
    Refused,
    /// Windows could not start the program.
    #[error("cannot start with administrator rights: {0}")]
    Start(io::Error),
    /// The program ran and reported an error.
    #[error("the program ended with code {0:#x}")]
    Failed(u32),
}

/// Starts this app again with administrator rights and with one argument, and waits
/// until it ends. Windows asks the user for permission.
///
/// `argument` must not contain spaces or quotation marks.
///
/// # Errors
///
/// Returns an error if the user does not give permission, or if the exit code is
/// not zero.
pub fn run_as_administrator(argument: &str) -> Result<(), ElevateError> {
    let program = wide(env::current_exe().map_err(ElevateError::Start)?.as_os_str());
    let (verb, argument) = (wide("runas".as_ref()), wide(argument.as_ref()));

    // SAFETY: the reserved pointer must be null. A failure has no effect here.
    let com = unsafe {
        CoInitializeEx(
            ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).cast_unsigned(),
        )
    };
    let result = run(&verb, &program, &argument);
    if com >= 0 {
        // SAFETY: the call above was successful on the same thread.
        unsafe { CoUninitialize() };
    }
    result
}

fn run(verb: &[u16], program: &[u16], argument: &[u16]) -> Result<(), ElevateError> {
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: verb.as_ptr(),
        lpFile: program.as_ptr(),
        lpParameters: argument.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    // SAFETY: the size is correct. The texts end with a zero and live longer than the call.
    if unsafe { ShellExecuteExW(&raw mut info) } == 0 {
        let error = io::Error::last_os_error();
        let refused = error.raw_os_error() == Some(ERROR_CANCELLED.cast_signed());
        return Err(if refused {
            ElevateError::Refused
        } else {
            ElevateError::Start(error)
        });
    }
    let mut code = u32::MAX;
    // SAFETY: `SEE_MASK_NOCLOSEPROCESS` gives a process handle that we own.
    let waited = unsafe { WaitForSingleObject(info.hProcess, INFINITE) };
    if waited == WAIT_OBJECT_0 {
        // SAFETY: the handle is open, and `code` is a valid place for the result.
        // If the call fails, `code` keeps its value, which is an error.
        unsafe { GetExitCodeProcess(info.hProcess, &raw mut code) };
    }
    // SAFETY: we own the handle and do not use it again.
    unsafe { CloseHandle(info.hProcess) };
    match code {
        0 => Ok(()),
        code => Err(ElevateError::Failed(code)),
    }
}

/// Returns the text in UTF-16 with a zero at the end.
pub(crate) fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}
