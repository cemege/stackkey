use std::time::Duration;

use nusb::{
    DeviceInfo, Interface, MaybeFuture as _,
    transfer::{ControlIn, ControlOut, ControlType, Recipient, TransferError},
};

use crate::protocol::{Port, PortError};

/// The USB identifiers of the Atmel bootloader in each `ATmega32U4`. Many other
/// keyboards have the same ones. Thus they do not show that this is The Key.
const ATMEL: u16 = 0x03EB;
const ATMEGA32U4: u16 = 0x2FF4;

/// Some bootloaders answer only when an erase is complete.
const TIMEOUT: Duration = Duration::from_secs(20);

/// Returns all connected `ATmega32U4` bootloaders.
///
/// # Errors
///
/// Returns an error if the operating system does not give the list of devices.
pub fn find() -> Result<Vec<UsbBootloader>, PortError> {
    let devices = nusb::list_devices().wait().map_err(other)?;
    Ok(devices
        .filter(|device| (device.vendor_id(), device.product_id()) == (ATMEL, ATMEGA32U4))
        .map(UsbBootloader)
        .collect())
}

/// A connected bootloader.
#[derive(Debug, Clone)]
pub struct UsbBootloader(DeviceInfo);

impl UsbBootloader {
    /// Windows has no driver for the bootloader. Returns `true` if the user must
    /// first permit its installation.
    #[must_use]
    pub fn needs_driver(&self) -> bool {
        #[cfg(windows)]
        let driver = self.0.driver();
        #[cfg(not(windows))]
        let driver = Some("WinUSB");
        !driver.is_some_and(|name| name.eq_ignore_ascii_case("WinUSB"))
    }

    /// Opens the bootloader for a flash.
    ///
    /// # Errors
    ///
    /// Returns an error if a different program uses the device, or if Windows
    /// does not have the driver.
    pub fn open(&self) -> Result<impl Port + use<>, PortError> {
        let device = self.0.open().wait().map_err(other)?;
        let interface = device.claim_interface(0).wait().map_err(other)?;
        Ok(UsbPort(interface))
    }
}

struct UsbPort(Interface);

impl Port for UsbPort {
    fn send(&mut self, request: u8, value: u16, data: &[u8]) -> Result<(), PortError> {
        let transfer = ControlOut {
            control_type: ControlType::Class,
            recipient: Recipient::Interface,
            request,
            value,
            index: 0,
            data,
        };
        self.0
            .control_out(transfer, TIMEOUT)
            .wait()
            .map_err(transfer_error)
    }

    fn receive(&mut self, request: u8, value: u16, length: u16) -> Result<Vec<u8>, PortError> {
        let transfer = ControlIn {
            control_type: ControlType::Class,
            recipient: Recipient::Interface,
            request,
            value,
            index: 0,
            length,
        };
        self.0
            .control_in(transfer, TIMEOUT)
            .wait()
            .map_err(transfer_error)
    }
}

fn transfer_error(error: TransferError) -> PortError {
    match error {
        TransferError::Stall => PortError::Refused,
        TransferError::Disconnected => PortError::Disconnected,
        error => other(error),
    }
}

fn other(error: impl std::error::Error) -> PortError {
    PortError::Other(error.to_string())
}
