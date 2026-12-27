use std::{fs, io, path::Path};

/// The StackKey firmware, which comes from `firmware/keymap.c`, and the factory
/// layout.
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
        "thekey_v1_factory.hex",
        include_bytes!("../../firmware/prebuilt/thekey_v1_factory.hex"),
    ),
    (
        "thekey_v2_factory.hex",
        include_bytes!("../../firmware/prebuilt/thekey_v2_factory.hex"),
    ),
    // QMK has the GPL license. Thus the user must get the license and the source
    // code together with the firmware.
    ("LICENSE.txt", include_bytes!("../../firmware/LICENSE")),
    ("keymap.c", include_bytes!("../../firmware/keymap.c")),
    ("README.txt", include_bytes!("../../firmware/README.md")),
];

/// Writes the firmware files into `directory`. Then QMK Toolbox can open them.
pub fn export(directory: &Path) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    for (name, content) in FILES {
        fs::write(directory.join(name), content)?;
    }
    Ok(())
}
