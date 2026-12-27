use hidapi::HidApi;
use serde::Serialize;

/// USB vendor id of Drop Inc., as set in QMK's `keyboards/drop/thekey`.
const DROP: u16 = 0x359B;

/// What is known about the pad that is plugged in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Device {
    /// The 2021 edition with the aluminium case, running QMK's own firmware.
    V1,
    /// The 2022 edition with the acrylic case, running QMK's own firmware.
    V2,
    /// Still on the firmware it was sold with, which sends plain Ctrl, C and V.
    /// It reports only the generic id of the Keyboard Firmware Builder, so the
    /// edition cannot be read from it.
    Factory,
}

/// Looks for the pad among the connected USB devices. Only the list the system
/// already keeps is read; the device itself is never opened.
pub fn connected() -> Option<Device> {
    let api = HidApi::new()
        .inspect_err(|error| log::warn!("could not list USB devices: {error}"))
        .ok()?;
    api.device_list().find_map(|device| {
        identify(
            device.vendor_id(),
            device.product_id(),
            device.product_string().unwrap_or_default(),
        )
    })
}

fn identify(vendor: u16, product: u16, name: &str) -> Option<Device> {
    match (vendor, product, name.trim()) {
        (DROP, 0x0002, _) => Some(Device::V1),
        (DROP, 0x000E, _) => Some(Device::V2),
        (0xFEED, 0x6060, "keyboard") => Some(Device::Factory),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pad_is_told_apart_from_other_keyboards() {
        assert_eq!(identify(DROP, 0x0002, ""), Some(Device::V1));
        assert_eq!(identify(DROP, 0x000E, ""), Some(Device::V2));
        assert_eq!(identify(0xFEED, 0x6060, "keyboard"), Some(Device::Factory));
        assert_eq!(identify(DROP, 0x0003, "Another Drop keyboard"), None);
        assert_eq!(identify(0xFEED, 0x6060, "Some other board"), None);
        assert_eq!(identify(0x046D, 0xC53F, "USB Receiver"), None);
    }
}
