use std::{fs, io, path::Path};

use stackkey_device::{Layout, Model};
use stackkey_flash::{Image, ImageError};

const V1_STACKKEY: &str = include_str!("../../firmware/prebuilt/thekey_v1_stackkey.hex");
const V2_STACKKEY: &str = include_str!("../../firmware/prebuilt/thekey_v2_stackkey.hex");
const V1_FACTORY: &str = include_str!("../../firmware/prebuilt/thekey_v1_factory.hex");
const V2_FACTORY: &str = include_str!("../../firmware/prebuilt/thekey_v2_factory.hex");

/// The StackKey firmware, which comes from `firmware/keymap.c`, and the factory
/// layout.
const FILES: [(&str, &str); 9] = [
    ("thekey_v1_stackkey.hex", V1_STACKKEY),
    ("thekey_v2_stackkey.hex", V2_STACKKEY),
    ("thekey_v1_factory.hex", V1_FACTORY),
    ("thekey_v2_factory.hex", V2_FACTORY),
    // QMK has the GPL license. Thus the user must get the license and the source
    // code together with the firmware.
    ("LICENSE.txt", include_str!("../../firmware/LICENSE")),
    ("keymap.c", include_str!("../../firmware/keymap.c")),
    ("config.h", include_str!("../../firmware/config.h")),
    ("rules.mk", include_str!("../../firmware/rules.mk")),
    ("README.txt", include_str!("../../firmware/README.md")),
];

/// Returns the firmware for a model and a layout.
pub fn image(model: Model, layout: Layout) -> Result<Image, ImageError> {
    Image::from_hex(match (model, layout) {
        (Model::V1, Layout::StackKey) => V1_STACKKEY,
        (Model::V2, Layout::StackKey) => V2_STACKKEY,
        (Model::V1, Layout::Factory) => V1_FACTORY,
        (Model::V2, Layout::Factory) => V2_FACTORY,
    })
}

/// Writes the firmware files into `directory`. Then QMK Toolbox can open them.
pub fn export(directory: &Path) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    for (name, content) in FILES {
        fs::write(directory.join(name), content)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use stackkey_device::FIRMWARE_VERSION;

    use super::*;

    #[test]
    fn each_image_has_the_version_that_the_app_expects() {
        for (model, product, release) in [(Model::V1, 0x02, 0x01), (Model::V2, 0x0E, 0x02)] {
            let image = image(model, Layout::StackKey).unwrap();
            // Vendor, product and version, as in the USB device descriptor.
            let ids = [0x9B, 0x35, product, 0x00, FIRMWARE_VERSION, release];
            assert!(image.bytes().windows(ids.len()).any(|part| part == ids));
        }
    }

    #[test]
    fn each_image_is_for_the_correct_model_and_layout() {
        // USB codes of the keys, two bytes for each key.
        let stackkey = [0x6B, 0, 0x6C, 0, 0x6D, 0]; // F16, F17, F18
        let factory = [0xE0, 0, 0x06, 0, 0x19, 0]; // Ctrl, C, V
        // The start of the HID report descriptor of the "raw HID" interface.
        let raw_hid = [0x06, 0x60, 0xFF, 0x09, 0x61];
        for (model, product) in [(Model::V1, 0x02), (Model::V2, 0x0E)] {
            for layout in [Layout::StackKey, Layout::Factory] {
                let image = image(model, layout).unwrap();
                let has = |part: &[u8]| image.bytes().windows(part.len()).any(|w| w == part);
                let ours = layout == Layout::StackKey;
                assert!(has(&[0x9B, 0x35, product, 0x00]), "{model:?} {layout:?}");
                assert_eq!(has(&stackkey), ours, "{model:?} {layout:?}");
                assert_eq!(has(&factory), !ours, "{model:?} {layout:?}");
                assert_eq!(has(&raw_hid), ours, "{model:?} {layout:?}");
                assert_eq!(has(b"StackKey\0"), ours, "{model:?} {layout:?}");
            }
        }
    }

    #[test]
    fn an_export_writes_all_files_and_replaces_old_ones() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path().join("firmware");
        export(&folder).unwrap();
        fs::write(folder.join(FILES[0].0), "old").unwrap();
        export(&folder).unwrap();
        for (name, content) in FILES {
            assert_eq!(
                fs::read_to_string(folder.join(name)).unwrap(),
                content,
                "{name}"
            );
        }
    }
}
