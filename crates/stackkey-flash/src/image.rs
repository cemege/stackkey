use thiserror::Error;

/// The space for a program in the `ATmega32U4`. The bootloader uses the other
/// 4 KiB of the 32 KiB.
const CAPACITY: usize = 28 * 1024;

/// The microcontroller writes its memory in pages of this size.
const PAGE: usize = 128;

/// The value of a byte that is erased.
pub const BLANK: u8 = 0xFF;

/// The bytes of a program, from address 0. The length is always a multiple of
/// the page size, and never more than the space for a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image(Vec<u8>);

/// The reason why a firmware file is not correct.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ImageError {
    /// A line does not have the Intel HEX format.
    #[error("line {0} of the firmware file is not correct")]
    BadLine(usize),
    /// The checksum of a line does not agree with its data.
    #[error("the checksum in line {0} of the firmware file is not correct")]
    BadChecksum(usize),
    /// The last line is not an end record. Thus a part of the file is missing.
    #[error("the end of the firmware file is missing")]
    Incomplete,
    /// The program does not fit, or it would write over the bootloader.
    #[error("the firmware is too large")]
    TooLarge,
    /// The file has no data.
    #[error("the firmware file is empty")]
    Empty,
}

impl Image {
    /// Reads a file in the Intel HEX format.
    ///
    /// # Errors
    ///
    /// Returns an error if the file is damaged, or does not fit in the memory.
    pub fn from_hex(text: &str) -> Result<Self, ImageError> {
        let mut bytes = Vec::new();
        let mut complete = false;
        for (index, line) in text.lines().enumerate() {
            let number = index + 1;
            if complete {
                return Err(ImageError::BadLine(number));
            }
            let record = decode(line).ok_or(ImageError::BadLine(number))?;
            if record.iter().fold(0_u8, |sum, b| sum.wrapping_add(*b)) != 0 {
                return Err(ImageError::BadChecksum(number));
            }
            let [length, high, low, kind, data @ .., _] = record.as_slice() else {
                return Err(ImageError::BadLine(number));
            };
            if usize::from(*length) != data.len() {
                return Err(ImageError::BadLine(number));
            }
            match kind {
                0 => {
                    let start = usize::from(u16::from_be_bytes([*high, *low]));
                    let end = start + data.len();
                    if end > CAPACITY {
                        return Err(ImageError::TooLarge);
                    }
                    bytes.resize(bytes.len().max(end), BLANK);
                    bytes[start..end].copy_from_slice(data);
                }
                1 => complete = true,
                // The other types are for addresses above 64 KiB.
                _ => return Err(ImageError::BadLine(number)),
            }
        }
        if !complete {
            return Err(ImageError::Incomplete);
        }
        if bytes.is_empty() {
            return Err(ImageError::Empty);
        }
        bytes.resize(bytes.len().next_multiple_of(PAGE), BLANK);
        Ok(Self(bytes))
    }

    /// The bytes of the program, with blank bytes up to the end of the last page.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

fn decode(line: &str) -> Option<Vec<u8>> {
    let digits = line.strip_prefix(':')?.as_bytes();
    let (pairs, rest) = digits.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    pairs
        .iter()
        .map(|[high, low]| Some(digit(*high)? << 4 | digit(*low)?))
        .collect()
}

fn digit(character: u8) -> Option<u8> {
    u8::try_from(char::from(character).to_digit(16)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const END: &str = ":00000001FF";

    #[test]
    fn a_file_becomes_full_pages() {
        let image = Image::from_hex(&format!(":0200000001 02FB\n{END}").replace(' ', "")).unwrap();
        assert_eq!(image.bytes().len(), PAGE);
        assert_eq!(image.bytes()[..3], [1, 2, BLANK]);
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        let read = Image::from_hex;
        assert_eq!(read(""), Err(ImageError::Incomplete));
        assert_eq!(read(END), Err(ImageError::Empty));
        assert_eq!(read(":020000000102FB"), Err(ImageError::Incomplete));
        assert_eq!(read(":020000000102FA"), Err(ImageError::BadChecksum(1)));
        for line in [
            "\n",
            "020000000102FB",
            ":0",
            ":+1",
            ":00",
            ":030000000102FA",
            ":02000002100 0EC",
            ":ü",
        ] {
            assert_eq!(read(line), Err(ImageError::BadLine(1)), "{line}");
        }
        assert_eq!(
            read(&format!("{END}\n:020000000102FB")),
            Err(ImageError::BadLine(2))
        );
    }

    #[test]
    fn a_program_cannot_reach_the_bootloader() {
        // The last byte before the bootloader at 0x7000, and the first byte of it.
        let last = format!(":016FFF00FF92\n{END}");
        assert_eq!(Image::from_hex(&last).unwrap().bytes().len(), CAPACITY);
        let first = format!(":01700000FF90\n{END}");
        assert_eq!(Image::from_hex(&first), Err(ImageError::TooLarge));
    }
}
