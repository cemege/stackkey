use hidapi::{DeviceInfo, HidApi, HidError};
use serde::{Deserialize, Serialize};

/// USB vendor id of Drop Inc., as set in QMK's `keyboards/drop/thekey`.
const DROP: u16 = 0x359B;

/// The HID usage page of QMK's "raw HID" interface. From the firmware for this
/// pad, only the `StackKey` layout has this interface.
const RAW_HID: u16 = 0xFF60;

/// The command that starts the bootloader. `firmware/keymap.c` must have the same
/// values.
const COMMAND_BOOTLOADER: u8 = 0x01;
const BOOTLOADER_TEXT: &[u8] = b"StackKey\0";

/// The size of a "raw HID" report.
const REPORT: usize = 32;

/// The version of The Key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Model {
    /// The 2021 model with the metal case.
    V1,
    /// The 2022 model with the acrylic case.
    V2,
}

/// The key layout in the pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// The keys send F16, F17 and F18. The tasks need this layout.
    StackKey,
    /// The keys send Ctrl, C and V.
    Factory,
}

/// The connected pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Device {
    /// The initial firmware reports the general id of the Keyboard Firmware
    /// Builder. Then the app cannot know the model.
    pub model: Option<Model>,
    pub layout: Layout,
}

/// Finds the pad in the list of USB devices from the operating system. Does not
/// open the device.
pub fn connected() -> Option<Device> {
    let api = HidApi::new()
        .inspect_err(|error| log::warn!("cannot get the list of USB devices: {error}"))
        .ok()?;
    combine(api.device_list().filter_map(identify_device))
}

/// Tells the `StackKey` firmware to start the bootloader. Does nothing if there is
/// no pad with this firmware.
pub fn start_bootloader() -> Result<(), HidError> {
    let api = HidApi::new()?;
    let is_link = |device: &&DeviceInfo| {
        identify_device(device).is_some_and(|device| device.layout == Layout::StackKey)
    };
    if let Some(device) = api.device_list().find(is_link) {
        device.open_device(&api)?.write(&bootloader_report())?;
    }
    Ok(())
}

fn bootloader_report() -> [u8; REPORT + 1] {
    // The first byte is the report number. It is zero, because there is only one.
    let mut report = [0; REPORT + 1];
    report[1] = COMMAND_BOOTLOADER;
    report[2..2 + BOOTLOADER_TEXT.len()].copy_from_slice(BOOTLOADER_TEXT);
    report
}

fn identify_device(device: &DeviceInfo) -> Option<Device> {
    identify(
        device.vendor_id(),
        device.product_id(),
        device.product_string().unwrap_or_default(),
        device.usage_page(),
    )
}

/// Identifies one interface of a USB device.
fn identify(vendor: u16, product: u16, name: &str, usage_page: u16) -> Option<Device> {
    let model = match (vendor, product, name.trim()) {
        (DROP, 0x0002, _) => Some(Model::V1),
        (DROP, 0x000E, _) => Some(Model::V2),
        (0xFEED, 0x6060, "keyboard") => None,
        _ => return None,
    };
    let layout = if model.is_some() && usage_page == RAW_HID {
        Layout::StackKey
    } else {
        Layout::Factory
    };
    Some(Device { model, layout })
}

/// The pad has more than one interface. Only one of them shows the `StackKey` layout.
fn combine(interfaces: impl Iterator<Item = Device>) -> Option<Device> {
    interfaces.max_by_key(|device| device.layout == Layout::StackKey)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYBOARD: u16 = 0x0001;

    #[test]
    fn the_app_knows_the_model_and_the_layout() {
        let device = |model, layout| Some(Device { model, layout });
        let (v1, v2) = (Some(Model::V1), Some(Model::V2));
        assert_eq!(
            identify(DROP, 0x0002, "", KEYBOARD),
            device(v1, Layout::Factory)
        );
        assert_eq!(
            identify(DROP, 0x000E, "", KEYBOARD),
            device(v2, Layout::Factory)
        );
        assert_eq!(
            identify(DROP, 0x000E, "", RAW_HID),
            device(v2, Layout::StackKey)
        );
        assert_eq!(
            identify(0xFEED, 0x6060, "keyboard", KEYBOARD),
            device(None, Layout::Factory)
        );
    }

    #[test]
    fn other_keyboards_are_not_the_pad() {
        assert_eq!(
            identify(DROP, 0x0003, "Another Drop keyboard", RAW_HID),
            None
        );
        assert_eq!(identify(0xFEED, 0x6060, "Some other board", KEYBOARD), None);
        assert_eq!(identify(0x046D, 0xC53F, "USB Receiver", KEYBOARD), None);
    }

    #[test]
    fn one_interface_is_sufficient_to_find_the_stackkey_layout() {
        let interfaces =
            [KEYBOARD, RAW_HID, KEYBOARD].map(|page| identify(DROP, 0x000E, "", page).unwrap());
        let pad = combine(interfaces.into_iter()).unwrap();
        assert_eq!(pad.layout, Layout::StackKey);
        assert_eq!(combine([].into_iter()), None);
    }

    #[test]
    fn the_firmware_knows_the_bootloader_command() {
        let keymap = include_str!("../../firmware/keymap.c");
        let text = str::from_utf8(BOOTLOADER_TEXT)
            .unwrap()
            .trim_end_matches('\0');
        assert!(keymap.contains(&format!("COMMAND_BOOTLOADER {COMMAND_BOOTLOADER:#04x}")));
        assert!(keymap.contains(&format!("BOOTLOADER_TEXT[] PROGMEM = \"{text}\"")));
        assert_eq!(bootloader_report()[..11], *b"\0\x01StackKey\0");
    }
}
