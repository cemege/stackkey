use std::{thread, time::Duration};

use thiserror::Error;

use crate::image::{BLANK, Image};

/// The largest quantity of data in one command.
const BLOCK: usize = 1024;

/// How long to wait for the erase, in steps of [`ERASE_PAUSE`].
const ERASE_POLLS: u32 = 200;
const ERASE_PAUSE: Duration = Duration::from_millis(if cfg!(test) { 1 } else { 100 });

/// Requests from the USB DFU standard.
mod request {
    pub const DOWNLOAD: u8 = 1;
    pub const UPLOAD: u8 = 2;
    pub const GET_STATUS: u8 = 3;
    pub const CLEAR_STATUS: u8 = 4;
    pub const ABORT: u8 = 6;
}

const STATUS_OK: u8 = 0x00;
const STATUS_NOT_DONE: u8 = 0x09;
const STATE_IDLE: u8 = 2;
const STATE_BUSY: u8 = 4;

/// A failed USB transfer.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PortError {
    /// The bootloader refused the request.
    #[error("the bootloader refused the request")]
    Refused,
    /// The keyboard is not connected now.
    #[error("the keyboard is disconnected")]
    Disconnected,
    /// The operating system reported a different problem.
    #[error("{0}")]
    Other(String),
}

/// Sends DFU requests to the bootloader. The tests use a simulated bootloader.
pub trait Port {
    /// Sends `data` with a request.
    ///
    /// # Errors
    ///
    /// Returns an error if the bootloader did not accept all of the data.
    fn send(&mut self, request: u8, value: u16, data: &[u8]) -> Result<(), PortError>;

    /// Sends a request and returns the answer, with a maximum of `length` bytes.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no answer.
    fn receive(&mut self, request: u8, value: u16, length: u16) -> Result<Vec<u8>, PortError>;
}

/// The reason why a flash failed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FlashError {
    /// A USB transfer failed.
    #[error(transparent)]
    Port(#[from] PortError),
    /// The bootloader reported a problem.
    #[error("the bootloader reported status {status:#04x} in state {state}")]
    Status {
        /// `bStatus` from the DFU standard.
        status: u8,
        /// `bState` from the DFU standard.
        state: u8,
    },
    /// The bootloader did not complete the erase in time.
    #[error("the erase did not end")]
    EraseTimeout,
    /// The memory of the keyboard is different from the file.
    #[error("the data at address {0:#06x} is not correct")]
    Different(usize),
}

/// The work that the bootloader does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// Removes the old firmware.
    Erasing,
    /// Writes the new firmware. The number is the completed part in percent.
    Writing(u8),
    /// Reads the memory and compares it. The number is the completed part in percent.
    Checking(u8),
}

/// A bootloader that is ready for commands.
#[derive(Debug)]
pub struct Bootloader<P> {
    port: P,
    /// The number of the subsequent data transfer.
    transfer: u16,
}

impl<P: Port> Bootloader<P> {
    /// Prepares the bootloader. An old, incomplete command has no effect after this.
    ///
    /// # Errors
    ///
    /// Returns an error if the bootloader does not answer correctly.
    pub fn new(port: P) -> Result<Self, FlashError> {
        let mut bootloader = Self { port, transfer: 0 };
        let mut last = (STATUS_OK, STATE_IDLE);
        for _ in 0..4 {
            last = bootloader.status()?;
            if last == (STATUS_OK, STATE_IDLE) {
                return Ok(bootloader);
            }
            // One of the two applies, which depends on the state. The bootloader
            // refuses the other one.
            for request in [request::CLEAR_STATUS, request::ABORT] {
                match bootloader.port.send(request, 0, &[]) {
                    Ok(()) | Err(PortError::Refused) => {}
                    Err(error) => return Err(error.into()),
                }
            }
        }
        let (status, state) = last;
        Err(FlashError::Status { status, state })
    }

    /// Replaces the firmware with `image`, reads it back and compares it.
    ///
    /// # Errors
    ///
    /// Returns an error if a step failed. If the erase started, the keyboard has
    /// no firmware that operates until a flash is successful.
    pub fn flash(
        &mut self,
        image: &Image,
        mut progress: impl FnMut(Progress),
    ) -> Result<(), FlashError> {
        progress(Progress::Erasing);
        // The bootloader refuses each read and write before a full erase.
        self.erase()?;
        let bytes = image.bytes();
        progress(Progress::Writing(0));
        for (start, block) in blocks(bytes) {
            // The erase made these bytes blank.
            if block.iter().any(|byte| *byte != BLANK) {
                self.write(start, block)?;
            }
            progress(Progress::Writing(percent(start + block.len(), bytes.len())));
        }
        progress(Progress::Checking(0));
        for (start, block) in blocks(bytes) {
            let read = self.read(start, block.len())?;
            if read != block {
                let same = read.iter().zip(block).take_while(|(a, b)| a == b).count();
                return Err(FlashError::Different(start + same));
            }
            progress(Progress::Checking(percent(
                start + block.len(),
                bytes.len(),
            )));
        }
        Ok(())
    }

    /// Stops the bootloader and starts the firmware.
    ///
    /// # Errors
    ///
    /// Returns an error if the bootloader did not accept the command.
    pub fn start_firmware(mut self) -> Result<(), FlashError> {
        self.download(&[0x04, 0x03, 0x00])?;
        // The empty transfer starts the reset. The keyboard can disconnect before
        // it answers.
        if let Err(PortError::Refused) = self.port.send(request::DOWNLOAD, self.transfer, &[]) {
            return Err(PortError::Refused.into());
        }
        Ok(())
    }

    fn erase(&mut self) -> Result<(), FlashError> {
        self.download(&[0x04, 0x00, 0xFF])?;
        for _ in 0..ERASE_POLLS {
            match self.status()? {
                (STATUS_NOT_DONE, STATE_BUSY) => thread::sleep(ERASE_PAUSE),
                (STATUS_OK, _) => return Ok(()),
                (status, state) => return Err(FlashError::Status { status, state }),
            }
        }
        Err(FlashError::EraseTimeout)
    }

    fn write(&mut self, start: usize, data: &[u8]) -> Result<(), FlashError> {
        // The command fills one USB packet of 32 bytes. The data starts after it.
        let mut message = vec![0; 32];
        message[..6].copy_from_slice(&range_command(0x01, start, data.len()));
        message.extend_from_slice(data);
        // The suffix from the DFU standard. The bootloader ignores its values:
        // checksum, length, signature, version, and the USB identifiers.
        message.extend_from_slice(&[0, 0, 0, 0, 16, b'D', b'F', b'U', 0x01, 0x10]);
        message.extend_from_slice(&[0xFF; 6]);
        self.download(&message)?;
        match self.status()? {
            (STATUS_OK, _) => Ok(()),
            (status, state) => Err(FlashError::Status { status, state }),
        }
    }

    fn read(&mut self, start: usize, length: usize) -> Result<Vec<u8>, FlashError> {
        self.download(&range_command(0x03, start, length))?;
        let number = self.next_transfer();
        // A block has a maximum of 1024 bytes.
        let length = u16::try_from(length).unwrap_or(u16::MAX);
        Ok(self.port.receive(request::UPLOAD, number, length)?)
    }

    fn download(&mut self, data: &[u8]) -> Result<(), PortError> {
        let number = self.next_transfer();
        self.port.send(request::DOWNLOAD, number, data)
    }

    fn next_transfer(&mut self) -> u16 {
        let number = self.transfer;
        self.transfer = number.wrapping_add(1);
        number
    }

    /// Returns `bStatus` and `bState`.
    fn status(&mut self) -> Result<(u8, u8), PortError> {
        match *self.port.receive(request::GET_STATUS, 0, 6)?.as_slice() {
            [status, _, _, _, state, _] => Ok((status, state)),
            _ => Err(PortError::Other("the status is too short".into())),
        }
    }
}

fn blocks(bytes: &[u8]) -> impl Iterator<Item = (usize, &[u8])> {
    bytes
        .chunks(BLOCK)
        .enumerate()
        .map(|(index, block)| (index * BLOCK, block))
}

/// A command for the bytes from `start`. The end address is a part of the range.
fn range_command(command: u8, start: usize, length: usize) -> [u8; 6] {
    // An image ends below 0x7000. Thus each address has two bytes.
    let [.., a, b] = start.to_be_bytes();
    let [.., c, d] = (start + length - 1).to_be_bytes();
    [command, 0x00, a, b, c, d]
}

fn percent(done: usize, total: usize) -> u8 {
    u8::try_from(done * 100 / total).unwrap_or(100)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATE_DOWNLOAD_IDLE: u8 = 5;
    const STATE_ERROR: u8 = 10;

    /// Behaves as document 7618 tells. It refuses all commands before an erase.
    struct Simulator {
        memory: Vec<u8>,
        locked: bool,
        status: (u8, u8),
        busy_polls: u32,
        range: (usize, usize),
        started: Option<bool>,
        /// The cable is disconnected after this number of requests.
        requests_left: usize,
        /// An address where the memory does not keep the data.
        defect: Option<usize>,
    }

    impl Simulator {
        fn new() -> Self {
            Self {
                memory: vec![0xAA; 0x8000],
                locked: true,
                status: (STATUS_OK, STATE_IDLE),
                busy_polls: 0,
                range: (0, 0),
                started: None,
                requests_left: usize::MAX,
                defect: None,
            }
        }

        fn count(&mut self) -> Result<(), PortError> {
            self.requests_left = self
                .requests_left
                .checked_sub(1)
                .ok_or(PortError::Disconnected)?;
            Ok(())
        }
    }

    impl Port for &mut Simulator {
        fn send(&mut self, request: u8, _: u16, data: &[u8]) -> Result<(), PortError> {
            self.count()?;
            if request == request::CLEAR_STATUS || request == request::ABORT {
                self.status = (STATUS_OK, STATE_IDLE);
                return Ok(());
            }
            assert_eq!(request, request::DOWNLOAD);
            if self.status.1 == STATE_ERROR {
                return Err(PortError::Refused);
            }
            let range = |data: &[u8]| {
                let address = |i: usize| usize::from(u16::from_be_bytes([data[i], data[i + 1]]));
                (address(2), address(4) + 1)
            };
            match data {
                [0x04, 0x00, 0xFF] => {
                    self.memory[..0x7000].fill(BLANK);
                    self.locked = false;
                    self.busy_polls = 2;
                }
                _ if self.locked => {
                    self.status = (0x03, STATE_ERROR);
                    return Err(PortError::Refused);
                }
                [0x01, 0x00, ..] => {
                    let (start, end) = range(data);
                    assert_eq!(start % 128, 0);
                    assert!(end <= 0x7000);
                    let content = &data[32..data.len() - 16];
                    assert_eq!(content.len(), end - start);
                    assert_eq!(&data[data.len() - 11..data.len() - 8], b"DFU");
                    self.memory[start..end].copy_from_slice(content);
                    if let Some(defect) = self.defect {
                        self.memory[defect] = 0;
                    }
                    self.status = (STATUS_OK, STATE_DOWNLOAD_IDLE);
                }
                [0x03, 0x00, ..] => self.range = range(data),
                [0x04, 0x03, 0x00] => self.started = Some(false),
                [] => {
                    self.started = self.started.map(|_| true);
                    return Err(PortError::Disconnected);
                }
                _ => panic!("unknown command {data:?}"),
            }
            Ok(())
        }

        fn receive(&mut self, request: u8, _: u16, length: u16) -> Result<Vec<u8>, PortError> {
            self.count()?;
            if request == request::UPLOAD {
                let (start, end) = self.range;
                assert_eq!(end - start, usize::from(length));
                return Ok(self.memory[start..end].to_vec());
            }
            assert_eq!((request, length), (request::GET_STATUS, 6));
            let (status, state) = if self.busy_polls > 0 {
                self.busy_polls -= 1;
                (STATUS_NOT_DONE, STATE_BUSY)
            } else {
                self.status
            };
            Ok(vec![status, 0, 0, 0, state, 0])
        }
    }

    fn image() -> Image {
        // 3000 bytes: more than two blocks, and not a multiple of the page size.
        let mut hex = String::new();
        for start in (0..3000_u16).step_by(8) {
            let [high, low] = start.to_be_bytes();
            let mut record = vec![8, high, low, 0];
            record.extend((0..8).map(|i| low.wrapping_mul(31).wrapping_add(i)));
            let sum = record.iter().fold(0_u8, |sum, b| sum.wrapping_add(*b));
            record.push(sum.wrapping_neg());
            hex.push(':');
            hex.extend(record.iter().map(|byte| format!("{byte:02X}")));
            hex.push('\n');
        }
        Image::from_hex(&(hex + ":00000001FF\n")).unwrap()
    }

    #[test]
    fn a_flash_writes_the_image_and_starts_it() {
        let (mut simulator, image) = (Simulator::new(), image());
        // The state after an interrupted flash.
        simulator.status = (0x03, STATE_ERROR);
        let mut steps = Vec::new();
        let mut bootloader = Bootloader::new(&mut simulator).unwrap();
        bootloader.flash(&image, |step| steps.push(step)).unwrap();
        bootloader.start_firmware().unwrap();

        let length = image.bytes().len();
        assert_eq!(&simulator.memory[..length], image.bytes());
        assert!(simulator.memory[length..0x7000].iter().all(|b| *b == BLANK));
        assert!(simulator.memory[0x7000..].iter().all(|b| *b == 0xAA));
        assert_eq!(simulator.started, Some(true));
        assert_eq!(steps[0], Progress::Erasing);
        assert!(steps.contains(&Progress::Writing(100)));
        assert_eq!(steps.last(), Some(&Progress::Checking(100)));
    }

    #[test]
    fn a_wrong_byte_in_the_memory_is_an_error() {
        let mut simulator = Simulator::new();
        simulator.defect = Some(2001);
        let result = Bootloader::new(&mut simulator)
            .unwrap()
            .flash(&image(), |_| {});
        assert_eq!(result, Err(FlashError::Different(2001)));
    }

    #[test]
    fn a_new_flash_is_possible_after_a_disconnection_at_each_moment() {
        let image = image();
        let mut complete = false;
        for requests in 0..40 {
            let mut simulator = Simulator::new();
            simulator.requests_left = requests;
            let result = Bootloader::new(&mut simulator)
                .and_then(|mut bootloader| bootloader.flash(&image, |_| {}));
            if result.is_ok() {
                complete = true;
                break;
            }
            assert_eq!(result, Err(PortError::Disconnected.into()));

            // The user connects the keyboard again.
            simulator.requests_left = usize::MAX;
            simulator.locked = true;
            Bootloader::new(&mut simulator)
                .unwrap()
                .flash(&image, |_| {})
                .unwrap();
        }
        assert!(complete, "the test must include each request");
    }

    #[test]
    fn a_bootloader_that_stays_in_an_error_is_an_error() {
        struct Broken;
        impl Port for Broken {
            fn send(&mut self, _: u8, _: u16, _: &[u8]) -> Result<(), PortError> {
                Err(PortError::Refused)
            }
            fn receive(&mut self, _: u8, _: u16, _: u16) -> Result<Vec<u8>, PortError> {
                Ok(vec![0x0E, 0, 0, 0, STATE_ERROR, 0])
            }
        }
        let error = Bootloader::new(Broken).err();
        assert_eq!(
            error,
            Some(FlashError::Status {
                status: 0x0E,
                state: STATE_ERROR
            })
        );
    }
}
