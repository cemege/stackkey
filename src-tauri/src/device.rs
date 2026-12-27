use hidapi::HidApi;
use serde::Serialize;

/// USB vendor id of Drop Inc., as set in QMK's `keyboards/drop/thekey`.
const DROP: u16 = 0x359B;

/// The type of the connected pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Device {
    /// The 2021 model with the aluminum case. It has QMK firmware.
    V1,
    /// The 2022 model with the acrylic case. It has QMK firmware.
    V2,
    /// A pad with the factory firmware, which sends Ctrl, C and V. It reports
    /// the general id of the Keyboard Firmware Builder. Thus the app cannot
    /// know the model.
    Factory,
}

/// Finds the pad in the list of USB devices from the operating system. Does not
/// open the device.
pub fn connected() -> Option<Device> {
    let api = HidApi::new()
        .inspect_err(|error| log::warn!("cannot get the list of USB devices: {error}"))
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
    fn other_keyboards_are_not_the_pad() {
        assert_eq!(identify(DROP, 0x0002, ""), Some(Device::V1));
        assert_eq!(identify(DROP, 0x000E, ""), Some(Device::V2));
        assert_eq!(identify(0xFEED, 0x6060, "keyboard"), Some(Device::Factory));
        assert_eq!(identify(DROP, 0x0003, "Another Drop keyboard"), None);
        assert_eq!(identify(0xFEED, 0x6060, "Some other board"), None);
        assert_eq!(identify(0x046D, 0xC53F, "USB Receiver"), None);
    }
}
