use std::sync::{Mutex, PoisonError};

use hidapi::{DeviceInfo, HidApi, HidDevice, HidError};
use serde::{Deserialize, Serialize};

/// USB vendor id of Drop Inc., as set in QMK's `keyboards/drop/thekey`.
const DROP: u16 = 0x359B;

/// The HID usage page of QMK's "raw HID" interface. From the firmware for this
/// pad, only the `StackKey` layout has this interface.
const RAW_HID: u16 = 0xFF60;

/// A command to the `StackKey` firmware. `firmware/keymap.c` must have the same values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    StartBootloader = 1,
    /// The app does the tasks. The keyboard needs this command again and again.
    AppRuns = 2,
    /// The keys must operate without the app.
    AppStops = 3,
}

/// The firmware obeys a command only if this text follows it.
const COMMAND_TEXT: &[u8] = b"StackKey\0";

/// The USB library cannot make two lists of devices at the same time on macOS.
static USB: Mutex<()> = Mutex::new(());

/// The version of the `StackKey` firmware in `firmware/prebuilt`. The keyboard reports
/// it in the low byte of its USB version. `firmware/config.h` must have the same number.
const FIRMWARE_VERSION: u8 = 1;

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
    /// While the app runs, the keys send F16, F17 and F18. The tasks need this layout.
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
    /// The app has a newer version of the `StackKey` firmware.
    pub outdated: bool,
}

/// Finds the pad in the list of USB devices from the operating system. Does not
/// open the device.
pub fn connected() -> Option<Device> {
    let _usb = USB.lock().unwrap_or_else(PoisonError::into_inner);
    let api = HidApi::new()
        .inspect_err(|error| log::warn!("cannot get the list of USB devices: {error}"))
        .ok()?;
    combine(api.device_list().filter_map(identify_device))
}

/// The connection to a pad with the `StackKey` firmware.
pub struct Pad(HidDevice);

impl Pad {
    /// Connects to the pad. Returns `None` if there is no pad with this firmware.
    pub fn open() -> Result<Option<Self>, HidError> {
        let _usb = USB.lock().unwrap_or_else(PoisonError::into_inner);
        let api = HidApi::new()?;
        let is_link = |device: &&DeviceInfo| {
            identify_device(device).is_some_and(|device| device.layout == Layout::StackKey)
        };
        let device = api.device_list().find(is_link);
        device
            .map(|device| device.open_device(&api).map(Self))
            .transpose()
    }

    pub fn send(&self, command: Command) -> Result<(), HidError> {
        self.0.write(&report(command)).map(drop)
    }
}

fn report(command: Command) -> [u8; REPORT + 1] {
    // The first byte is the report number. It is zero, because there is only one.
    let mut report = [0; REPORT + 1];
    report[1] = command as u8;
    report[2..2 + COMMAND_TEXT.len()].copy_from_slice(COMMAND_TEXT);
    report
}

fn identify_device(device: &DeviceInfo) -> Option<Device> {
    identify(
        device.vendor_id(),
        device.product_id(),
        device.product_string().unwrap_or_default(),
        device.usage_page(),
        device.release_number(),
    )
}

/// Identifies one interface of a USB device.
fn identify(
    vendor: u16,
    product: u16,
    name: &str,
    usage_page: u16,
    release: u16,
) -> Option<Device> {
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
    let [_, version] = release.to_be_bytes();
    Some(Device {
        model,
        layout,
        outdated: layout == Layout::StackKey && version < FIRMWARE_VERSION,
    })
}

/// The pad has more than one interface. Only one of them shows the `StackKey` layout.
fn combine(interfaces: impl Iterator<Item = Device>) -> Option<Device> {
    interfaces.max_by_key(|device| device.layout == Layout::StackKey)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYBOARD: u16 = 0x0001;

    /// The USB version of a V2 with the current firmware.
    const CURRENT: u16 = 0x0200 + FIRMWARE_VERSION as u16;

    #[test]
    fn the_app_knows_the_model_and_the_layout() {
        for (vendor, product, name, page, model, layout) in [
            (DROP, 0x0002, "", KEYBOARD, Some(Model::V1), Layout::Factory),
            (DROP, 0x000E, "", KEYBOARD, Some(Model::V2), Layout::Factory),
            (DROP, 0x000E, "", RAW_HID, Some(Model::V2), Layout::StackKey),
            (0xFEED, 0x6060, "keyboard", KEYBOARD, None, Layout::Factory),
        ] {
            let device = identify(vendor, product, name, page, CURRENT).unwrap();
            let expected = Device {
                model,
                layout,
                outdated: false,
            };
            assert_eq!(device, expected);
        }
    }

    #[test]
    fn other_keyboards_are_not_the_pad() {
        for (vendor, product, name, page) in [
            (DROP, 0x0003, "Another Drop keyboard", RAW_HID),
            (0xFEED, 0x6060, "Some other board", KEYBOARD),
            (0x046D, 0xC53F, "USB Receiver", KEYBOARD),
        ] {
            assert_eq!(identify(vendor, product, name, page, CURRENT), None);
        }
    }

    #[test]
    fn only_an_old_stackkey_firmware_needs_an_update() {
        let outdated = |page, release| identify(DROP, 0x000E, "", page, release).unwrap().outdated;
        // The first firmware did not have a version of its own.
        assert!(outdated(RAW_HID, 0x0200));
        assert!(!outdated(RAW_HID, CURRENT));
        assert!(!outdated(RAW_HID, CURRENT + 1));
        assert!(!outdated(KEYBOARD, 0x0200));
    }

    #[test]
    fn one_interface_is_sufficient_to_find_the_stackkey_layout() {
        let interfaces = [KEYBOARD, RAW_HID, KEYBOARD]
            .map(|page| identify(DROP, 0x000E, "", page, CURRENT).unwrap());
        let pad = combine(interfaces.into_iter()).unwrap();
        assert_eq!(pad.layout, Layout::StackKey);
        assert_eq!(combine([].into_iter()), None);
    }

    #[test]
    fn the_app_knows_the_version_of_its_firmware() {
        let config = include_str!("../../firmware/config.h");
        let line = format!("#define STACKKEY_FIRMWARE {FIRMWARE_VERSION}\n");
        assert!(config.replace("\r\n", "\n").contains(&line));
        for (model, product, release) in [(Model::V1, 0x02, 0x01), (Model::V2, 0x0E, 0x02)] {
            let image = crate::firmware::image(model, Layout::StackKey).unwrap();
            // Vendor, product and version, as in the USB device descriptor.
            let ids = [0x9B, 0x35, product, 0x00, FIRMWARE_VERSION, release];
            assert!(image.bytes().windows(ids.len()).any(|part| part == ids));
        }
    }

    #[test]
    fn the_firmware_knows_the_commands() {
        let keymap = include_str!("../../firmware/keymap.c");
        let commands = "{ COMMAND_BOOTLOADER = 1, COMMAND_APP_RUNS, COMMAND_APP_STOPS }";
        assert!(keymap.contains(commands));
        assert!(keymap.contains("COMMAND_TEXT[] PROGMEM = \"StackKey\""));
        for (command, start) in [
            (Command::StartBootloader, b"\0\x01StackKey\0"),
            (Command::AppRuns, b"\0\x02StackKey\0"),
            (Command::AppStops, b"\0\x03StackKey\0"),
        ] {
            assert_eq!(report(command)[..11], *start);
        }
    }
}
