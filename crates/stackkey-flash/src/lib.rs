//! Writes firmware to the macropad through the bootloader of its `ATmega32U4`.
//!
//! The microcontroller comes with a USB DFU bootloader from Atmel. It is in a
//! different part of the memory, and it cannot write over itself. Thus an
//! interrupted flash does not damage it: the user can always start it again with
//! the reset button and repeat the flash.
//!
//! The protocol is in the Atmel document 7618, "USB DFU Bootloader Datasheet".

mod image;
mod protocol;
mod usb;

pub use image::{Image, ImageError};
pub use protocol::{Bootloader, FlashError, Port, PortError, Progress};
pub use usb::{UsbBootloader, find};
