use std::{fs, io, path::Path};

/// Firmware built from `firmware/keymap.c`, plus the factory layout to go back.
const FILES: [(&str, &[u8]); 7] = [
    (
        "thekey_v1_stackkey.hex",
        include_bytes!("../../firmware/prebuilt/thekey_v1_stackkey.hex"),
    ),
    (
        "thekey_v2_stackkey.hex",
        include_bytes!("../../firmware/prebuilt/thekey_v2_stackkey.hex"),
    ),
    (
        "thekey_v1_fabrika.hex",
        include_bytes!("../../firmware/prebuilt/thekey_v1_fabrika.hex"),
    ),
    (
        "thekey_v2_fabrika.hex",
        include_bytes!("../../firmware/prebuilt/thekey_v2_fabrika.hex"),
    ),
    // QMK is GPL: whoever gets the binaries gets the licence and the source too.
    ("LICENSE.txt", include_bytes!("../../firmware/LICENSE")),
    ("keymap.c", include_bytes!("../../firmware/keymap.c")),
    ("README.txt", include_bytes!("../../firmware/README.md")),
];

/// Writes the firmware files into `directory` so a flashing tool can open them.
pub fn export(directory: &Path) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    for (name, content) in FILES {
        fs::write(directory.join(name), content)?;
    }
    Ok(())
}
