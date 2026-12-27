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

#[cfg(test)]
mod tests {
    use super::*;

    /// Space for the firmware in the `ATmega32U4`, without the bootloader.
    const FLASH: usize = 28 * 1024;

    /// Reads an Intel HEX file and checks each line of it.
    fn memory(content: &[u8]) -> Vec<u8> {
        let mut memory = Vec::new();
        let mut lines = str::from_utf8(content).unwrap().lines().peekable();
        while let Some(line) = lines.next() {
            let digits = line.strip_prefix(':').unwrap();
            let bytes: Vec<u8> = (0..digits.len())
                .step_by(2)
                .map(|start| u8::from_str_radix(&digits[start..start + 2], 16).unwrap())
                .collect();
            let sum = bytes.iter().fold(0_u8, |sum, byte| sum.wrapping_add(*byte));
            assert_eq!(sum, 0, "bad checksum in {line}");
            let [length, high, low, kind, data @ .., _] = bytes.as_slice() else {
                panic!("short line {line}");
            };
            assert_eq!(usize::from(*length), data.len());
            if lines.peek().is_none() {
                assert_eq!(*kind, 1, "the end of the file is missing");
            } else {
                assert_eq!(*kind, 0, "unknown record in {line}");
                let start = usize::from(u16::from_be_bytes([*high, *low]));
                memory.resize(memory.len().max(start + data.len()), 0xFF);
                memory[start..start + data.len()].copy_from_slice(data);
            }
        }
        memory
    }

    #[test]
    fn each_firmware_file_is_complete_and_has_the_correct_keys() {
        // USB codes of the keys, two bytes for each key.
        let stackkey = [0x6B, 0, 0x6C, 0, 0x6D, 0]; // F16, F17, F18
        let factory = [0xE0, 0, 0x06, 0, 0x19, 0]; // Ctrl, C, V
        let firmware = FILES.iter().filter(|(name, _)| name.starts_with("thekey"));
        for (name, content) in firmware.clone() {
            let memory = memory(content);
            assert!(memory.len() <= FLASH, "{name} is too large");
            let has = |keys: &[u8]| memory.windows(keys.len()).any(|part| part == keys);
            assert_eq!(has(&stackkey), name.contains("stackkey"), "{name}");
            assert_eq!(has(&factory), name.contains("factory"), "{name}");
        }
        assert_eq!(firmware.count(), 4);
    }

    #[test]
    fn an_export_writes_all_files_and_replaces_old_ones() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path().join("firmware");
        export(&folder).unwrap();
        fs::write(folder.join(FILES[0].0), "old").unwrap();
        export(&folder).unwrap();
        for (name, content) in FILES {
            assert_eq!(fs::read(folder.join(name)).unwrap(), content, "{name}");
        }
    }
}
