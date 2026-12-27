//! Connects the bootloader of the macropad to `WinUSB`.
//!
//! Windows does not select a driver for the bootloader by itself. But Windows
//! contains `WinUSB`, a driver for devices such as this one. This crate selects it.
//! It does the same as the user can do in the Device Manager, with the procedure in
//! [the documentation of `WinUSB`][1]. Thus `StackKey` does not install a driver file
//! or a certificate.
//!
//! This is the only crate with `unsafe` code, because Windows gives these functions
//! only as a C interface. It is empty on other systems.
//!
//! [1]: https://learn.microsoft.com/windows-hardware/drivers/usbcon/winusb-installation

#[cfg(windows)]
mod elevate;
#[cfg(windows)]
mod setup;

#[cfg(windows)]
pub use elevate::{ElevateError, run_as_administrator};
#[cfg(windows)]
pub use setup::{InstallError, install};
