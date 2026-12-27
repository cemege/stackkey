use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use stackkey_device::{Command, Device, Layout, Model, Pad};
use stackkey_flash::{Bootloader, FlashError, Port, PortError, Progress, UsbBootloader};
use tauri::{AppHandle, Emitter as _};
use thiserror::Error;

use crate::firmware;

/// The window gets this event for each change of a flash.
const FLASH_EVENT: &str = "flash";

/// The time between two looks at the USB devices.
const PAUSE: Duration = Duration::from_millis(300);
/// How many times to look for the bootloader after the command to the firmware.
const AUTOMATIC_POLLS: u32 = 20;
/// How many times to look for the bootloader while the user does the manual steps.
const MANUAL_POLLS: u32 = 1000;
/// How many times to try to open the bootloader. A new driver needs some seconds.
const OPEN_POLLS: u32 = 50;
/// How many times to look for the pad after the flash.
const RETURN_POLLS: u32 = 50;

/// The firmware that the user selected.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Job {
    model: Model,
    layout: Layout,
    /// The user told us that the bootloader that is connected now is The Key.
    confirmed: bool,
}

/// The step that the flash does now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "stage", rename_all = "camelCase")]
enum Stage {
    /// The firmware starts the bootloader by itself.
    Preparing,
    /// The user must start the bootloader.
    Waiting,
    /// Windows asks the user for permission to use the driver.
    Permission,
    Erasing,
    Writing {
        percent: u8,
    },
    Checking {
        percent: u8,
    },
    Starting,
    Done,
    Failed {
        reason: Reason,
        /// A technical description for a problem report.
        detail: String,
    },
}

/// The reason why a flash was not successful. The window has a text for each one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Reason {
    Cancelled,
    /// A bootloader is connected, but the app did not see that it is The Key.
    Unconfirmed,
    /// A bootloader started, but The Key is still connected as a keyboard.
    OtherKeyboard,
    /// More than one bootloader is connected.
    Several,
    WrongModel,
    Timeout,
    /// The user did not permit the driver.
    #[cfg_attr(
        not(any(windows, test)),
        expect(dead_code, reason = "only Windows asks")
    )]
    Permission,
    Driver,
    /// The app cannot use the bootloader. The old firmware is still there.
    Unreachable,
    /// The old firmware is not there now, and the new one is not complete.
    Interrupted,
    /// The new firmware is complete, but it did not start.
    NoReturn,
}

#[derive(Debug, PartialEq, Eq)]
struct Failure {
    reason: Reason,
    detail: String,
}

impl Failure {
    fn new(reason: Reason, detail: &impl ToString) -> Self {
        let detail = detail.to_string();
        Self { reason, detail }
    }
}

impl From<Reason> for Failure {
    fn from(reason: Reason) -> Self {
        Self::new(reason, &"")
    }
}

/// The reason why a flash did not start.
#[derive(Debug, Error)]
pub enum StartError {
    /// The app does one flash at a time.
    #[error("a flash is already in progress")]
    Busy,
    /// The system did not start a thread.
    #[error(transparent)]
    Thread(#[from] io::Error),
}

#[derive(Debug, Default)]
struct Flags {
    busy: AtomicBool,
    cancel: AtomicBool,
    writing: AtomicBool,
}

/// Writes firmware to the pad on a different thread.
#[derive(Debug, Default)]
pub struct Flasher(Arc<Flags>);

impl Flasher {
    /// Starts a flash. The window gets the result as an event.
    ///
    /// # Errors
    ///
    /// Returns an error if a flash is already in progress.
    pub fn start(&self, app: &AppHandle, job: Job) -> Result<(), StartError> {
        let flags = Arc::clone(&self.0);
        if flags.busy.swap(true, Ordering::AcqRel) {
            return Err(StartError::Busy);
        }
        flags.cancel.store(false, Ordering::Release);
        let app = app.clone();
        let thread = thread::Builder::new().name("flash".into()).spawn(move || {
            let mut computer = Computer {
                app,
                flags: Arc::clone(&flags),
            };
            let last = match flash(&mut computer, job) {
                Ok(()) => Stage::Done,
                Err(Failure { reason, detail }) => {
                    log::warn!("the flash failed: {reason:?} {detail}");
                    Stage::Failed { reason, detail }
                }
            };
            flags.writing.store(false, Ordering::Release);
            // The window can start a new flash immediately after the last event.
            flags.busy.store(false, Ordering::Release);
            computer.report(last);
        });
        if let Err(error) = thread {
            self.0.busy.store(false, Ordering::Release);
            return Err(error.into());
        }
        Ok(())
    }

    /// Stops a flash that did not start to write.
    pub fn cancel(&self) {
        self.0.cancel.store(true, Ordering::Release);
    }

    /// Returns `true` while the pad has no complete firmware.
    pub fn is_writing(&self) -> bool {
        self.0.writing.load(Ordering::Acquire)
    }
}

/// All that a flash needs from the computer. The tests simulate it.
trait World {
    /// The keyboard function of the pad, if it is connected.
    fn pad(&mut self) -> Option<Device>;
    /// The quantity of connected bootloaders.
    fn bootloaders(&mut self) -> Result<usize, PortError>;
    /// Tells the `StackKey` firmware to start the bootloader.
    fn start_bootloader(&mut self);
    /// Returns `true` if Windows has no driver for the bootloader.
    fn needs_driver(&mut self) -> bool;
    fn install_driver(&mut self) -> Result<(), Failure>;
    fn open(&mut self) -> Result<impl Port + use<Self>, PortError>;
    fn report(&mut self, stage: Stage);
    fn cancelled(&self) -> bool;
    fn pause(&mut self);
}

/// Writes the firmware for `job` to the pad and waits until the pad comes back.
fn flash<W: World>(world: &mut W, job: Job) -> Result<(), Failure> {
    let image = firmware::image(job.model, job.layout)
        .map_err(|error| Failure::new(Reason::Unreachable, &error))?;
    find_bootloader(world, job)?;
    if world.needs_driver() {
        world.report(Stage::Permission);
        world.install_driver()?;
    }
    let port = open(world)?;
    let mut bootloader = Bootloader::new(port).map_err(unreachable)?;
    if world.cancelled() {
        return Err(Reason::Cancelled.into());
    }
    bootloader
        .flash(&image, |progress| {
            world.report(match progress {
                Progress::Erasing => Stage::Erasing,
                Progress::Writing(percent) => Stage::Writing { percent },
                Progress::Checking(percent) => Stage::Checking { percent },
            });
        })
        .map_err(|error| Failure::new(Reason::Interrupted, &error))?;

    world.report(Stage::Starting);
    bootloader
        .start_firmware()
        .map_err(|error| Failure::new(Reason::NoReturn, &error))?;
    let expected = Device {
        model: Some(job.model),
        layout: job.layout,
        outdated: false,
    };
    for _ in 0..RETURN_POLLS {
        if world.pad() == Some(expected) {
            return Ok(());
        }
        world.pause();
    }
    Err(Reason::NoReturn.into())
}

/// Waits until the bootloader of The Key is connected. Many keyboards have the same
/// bootloader, and it does not tell the name of the keyboard. Thus the app must see
/// that the pad disconnects and a bootloader connects, or the user must confirm it.
fn find_bootloader<W: World>(world: &mut W, job: Job) -> Result<(), Failure> {
    let mut seen = job.confirmed;
    let mut automatic = 0;
    for poll in 0..MANUAL_POLLS {
        if world.cancelled() {
            return Err(Reason::Cancelled.into());
        }
        // Look for the bootloader first. Then a pad that changes into a bootloader
        // between the two looks is not a second keyboard.
        let bootloaders = world.bootloaders().map_err(unreachable)?;
        let pad = world.pad();
        match (bootloaders, pad) {
            (0, Some(pad)) => {
                if pad.model.is_some_and(|model| model != job.model) {
                    return Err(Reason::WrongModel.into());
                }
                seen = true;
                if poll == 0 && pad.layout == Layout::StackKey {
                    automatic = AUTOMATIC_POLLS;
                    world.report(Stage::Preparing);
                    world.start_bootloader();
                }
            }
            (0, None) => {}
            (1, None) if seen => return Ok(()),
            (1, None) => return Err(Reason::Unconfirmed.into()),
            (1, Some(_)) => return Err(Reason::OtherKeyboard.into()),
            _ => return Err(Reason::Several.into()),
        }
        if poll == automatic {
            world.report(Stage::Waiting);
        }
        world.pause();
    }
    Err(Reason::Timeout.into())
}

/// Opens the bootloader. It is possibly not ready immediately.
fn open<W: World>(world: &mut W) -> Result<impl Port + use<W>, Failure> {
    let mut last = PortError::Disconnected;
    for _ in 0..OPEN_POLLS {
        // The user can connect a different keyboard while Windows asks for permission.
        if world.bootloaders().map_err(unreachable)? > 1 {
            return Err(Reason::Several.into());
        }
        match world.open() {
            Ok(port) => return Ok(port),
            Err(error) => last = error,
        }
        world.pause();
    }
    Err(unreachable(last))
}

fn unreachable(error: impl Into<FlashError>) -> Failure {
    Failure::new(Reason::Unreachable, &error.into())
}

/// The real computer.
struct Computer {
    app: AppHandle,
    flags: Arc<Flags>,
}

impl Computer {
    fn bootloader() -> Result<UsbBootloader, PortError> {
        let first = stackkey_flash::find()?.into_iter().next();
        first.ok_or(PortError::Disconnected)
    }
}

impl World for Computer {
    fn pad(&mut self) -> Option<Device> {
        stackkey_device::connected()
    }

    fn bootloaders(&mut self) -> Result<usize, PortError> {
        Ok(stackkey_flash::find()?.len())
    }

    fn start_bootloader(&mut self) {
        // The pad can disconnect before it answers. If the command has no effect,
        // the user does the manual steps.
        let sent = Pad::open()
            .and_then(|pad| pad.map_or(Ok(()), |pad| pad.send(Command::StartBootloader)));
        if let Err(error) = sent {
            log::info!("the firmware did not answer: {error}");
        }
    }

    fn needs_driver(&mut self) -> bool {
        Self::bootloader().is_ok_and(|bootloader| bootloader.needs_driver())
    }

    #[cfg(windows)]
    fn install_driver(&mut self) -> Result<(), Failure> {
        use stackkey_driver::ElevateError;
        stackkey_driver::run_as_administrator(crate::DRIVER_FLAG).map_err(|error| {
            let reason = match error {
                ElevateError::Refused => Reason::Permission,
                _ => Reason::Driver,
            };
            Failure::new(reason, &error)
        })
    }

    #[cfg(not(windows))]
    fn install_driver(&mut self) -> Result<(), Failure> {
        Err(Reason::Driver.into())
    }

    fn open(&mut self) -> Result<impl Port + use<>, PortError> {
        Self::bootloader()?.open()
    }

    fn report(&mut self, stage: Stage) {
        if stage == Stage::Erasing {
            self.flags.writing.store(true, Ordering::Release);
        }
        if let Err(error) = self.app.emit(FLASH_EVENT, stage) {
            log::warn!("cannot send the progress to the window: {error}");
        }
    }

    fn cancelled(&self) -> bool {
        self.flags.cancel.load(Ordering::Acquire)
    }

    fn pause(&mut self) {
        thread::sleep(PAUSE);
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::VecDeque, rc::Rc};

    use super::*;

    const V2_FACTORY: Device = Device {
        model: Some(Model::V2),
        layout: Layout::Factory,
        outdated: false,
    };
    const V2_STACKKEY: Device = Device {
        model: Some(Model::V2),
        layout: Layout::StackKey,
        outdated: false,
    };
    /// The pad with its initial firmware.
    const NEW: Device = Device {
        model: None,
        layout: Layout::Factory,
        outdated: false,
    };

    /// The memory of the pad. It has only the parts of the protocol that a
    /// successful flash uses. `stackkey-flash` tests the other parts.
    #[derive(Default)]
    struct Memory {
        bytes: Vec<u8>,
        range: (usize, usize),
        started: bool,
        fails: bool,
    }

    struct FakePort(Rc<RefCell<Memory>>);

    impl Port for FakePort {
        fn send(&mut self, _: u8, _: u16, data: &[u8]) -> Result<(), PortError> {
            let mut memory = self.0.borrow_mut();
            let address = |i: usize| usize::from(u16::from_be_bytes([data[i], data[i + 1]]));
            match data {
                [0x04, 0x00, ..] => memory.bytes = vec![0xFF; 0x7000],
                [0x01, ..] if memory.fails => return Err(PortError::Disconnected),
                [0x01, ..] => {
                    let content = &data[32..data.len() - 16];
                    memory.bytes[address(2)..=address(4)].copy_from_slice(content);
                }
                [0x03, ..] => memory.range = (address(2), address(4) + 1),
                [0x04, 0x03, ..] => memory.started = true,
                _ => {}
            }
            Ok(())
        }

        fn receive(&mut self, request: u8, _: u16, _: u16) -> Result<Vec<u8>, PortError> {
            let memory = self.0.borrow();
            let (start, end) = memory.range;
            Ok(match request {
                2 => memory.bytes[start..end].to_vec(),
                _ => vec![0, 0, 0, 0, 2, 0],
            })
        }
    }

    /// Each element is what the computer sees at one look: the pad and the quantity
    /// of bootloaders. The last element stays.
    struct FakeWorld {
        looks: VecDeque<(Option<Device>, usize)>,
        driver: Option<Result<(), Failure>>,
        memory: Rc<RefCell<Memory>>,
        /// The pad after the firmware starts.
        after: Option<Device>,
        /// The command to the firmware has an effect.
        obeys: bool,
        cancel_at: Option<Stage>,
        cancelled: bool,
        stages: Vec<Stage>,
    }

    impl FakeWorld {
        fn new(looks: impl Into<VecDeque<(Option<Device>, usize)>>) -> Self {
            Self {
                looks: looks.into(),
                driver: None,
                memory: Rc::default(),
                after: Some(V2_STACKKEY),
                obeys: true,
                cancel_at: None,
                cancelled: false,
                stages: Vec::new(),
            }
        }

        fn run(&mut self, job: Job) -> Result<(), Reason> {
            flash(self, job).map_err(|failure| failure.reason)
        }

        fn untouched(&self) -> bool {
            self.memory.borrow().bytes.is_empty()
        }
    }

    impl World for FakeWorld {
        fn pad(&mut self) -> Option<Device> {
            if self.memory.borrow().started {
                self.after
            } else {
                self.looks[0].0
            }
        }
        fn bootloaders(&mut self) -> Result<usize, PortError> {
            Ok(self.looks[0].1)
        }
        fn start_bootloader(&mut self) {
            if self.obeys {
                self.looks.push_back((None, 1));
            }
        }
        fn needs_driver(&mut self) -> bool {
            self.driver.is_some()
        }
        fn install_driver(&mut self) -> Result<(), Failure> {
            self.driver.take().unwrap()
        }
        fn open(&mut self) -> Result<impl Port + use<>, PortError> {
            Ok(FakePort(Rc::clone(&self.memory)))
        }
        fn report(&mut self, stage: Stage) {
            self.cancelled |= self.cancel_at.as_ref() == Some(&stage);
            self.stages.push(stage);
        }
        fn cancelled(&self) -> bool {
            self.cancelled
        }
        fn pause(&mut self) {
            if self.looks.len() > 1 {
                self.looks.pop_front();
            }
        }
    }

    const JOB: Job = Job {
        model: Model::V2,
        layout: Layout::StackKey,
        confirmed: false,
    };

    #[test]
    fn a_new_pad_gets_the_firmware_after_the_user_connects_it_again() {
        let mut world = FakeWorld::new([(Some(NEW), 0), (None, 0), (None, 1)]);
        world.driver = Some(Ok(()));
        assert_eq!(world.run(JOB), Ok(()));
        let image = firmware::image(Model::V2, Layout::StackKey).unwrap();
        let memory = world.memory.borrow();
        assert_eq!(&memory.bytes[..image.bytes().len()], image.bytes());
        assert!(memory.started);
        assert_eq!(
            world.stages[..3],
            [Stage::Waiting, Stage::Permission, Stage::Erasing]
        );
        assert_eq!(world.stages.last(), Some(&Stage::Starting));
    }

    #[test]
    fn the_stackkey_firmware_needs_no_manual_step() {
        let mut world = FakeWorld::new([(Some(V2_STACKKEY), 0)]);
        world.after = Some(V2_FACTORY);
        let layout = Layout::Factory;
        assert_eq!(world.run(Job { layout, ..JOB }), Ok(()));
        assert_eq!(world.stages[..2], [Stage::Preparing, Stage::Erasing]);
    }

    #[test]
    fn an_update_replaces_the_old_firmware() {
        let outdated = true;
        let mut world = FakeWorld::new([(
            Some(Device {
                outdated,
                ..V2_STACKKEY
            }),
            0,
        )]);
        assert_eq!(world.run(JOB), Ok(()));
        assert_eq!(world.stages[..2], [Stage::Preparing, Stage::Erasing]);
    }

    #[test]
    fn the_user_gets_the_manual_steps_if_the_firmware_does_not_obey() {
        let mut looks = vec![(Some(V2_STACKKEY), 0); 30];
        looks.push((None, 1));
        let mut world = FakeWorld::new(looks);
        world.obeys = false;
        assert_eq!(world.run(JOB), Ok(()));
        assert_eq!(world.stages[..2], [Stage::Preparing, Stage::Waiting]);
    }

    #[test]
    fn the_app_does_not_write_to_a_keyboard_that_can_be_a_different_one() {
        let v1 = Device {
            model: Some(Model::V1),
            ..NEW
        };
        for (looks, reason) in [
            (vec![(None, 1)], Reason::Unconfirmed),
            (vec![(None, 0), (None, 1)], Reason::Unconfirmed),
            (vec![(Some(NEW), 0), (Some(NEW), 1)], Reason::OtherKeyboard),
            (vec![(Some(NEW), 0), (None, 2)], Reason::Several),
            (vec![(Some(v1), 0), (None, 1)], Reason::WrongModel),
            (vec![(Some(NEW), 0)], Reason::Timeout),
        ] {
            let mut world = FakeWorld::new(looks);
            assert_eq!(world.run(JOB), Err(reason));
            assert!(world.untouched(), "{reason:?}");
        }
    }

    #[test]
    fn the_user_can_confirm_a_bootloader_that_is_already_connected() {
        let mut world = FakeWorld::new([(None, 1)]);
        let confirmed = true;
        assert_eq!(world.run(Job { confirmed, ..JOB }), Ok(()));
    }

    #[test]
    fn a_stop_or_a_refused_permission_changes_nothing() {
        let looks = [(Some(NEW), 0), (None, 0), (None, 1)];
        let mut world = FakeWorld::new(looks);
        world.cancel_at = Some(Stage::Waiting);
        assert_eq!(world.run(JOB), Err(Reason::Cancelled));
        assert!(world.untouched());

        let mut world = FakeWorld::new(looks);
        world.driver = Some(Ok(()));
        world.cancel_at = Some(Stage::Permission);
        assert_eq!(world.run(JOB), Err(Reason::Cancelled));
        assert!(world.untouched());

        let mut world = FakeWorld::new(looks);
        world.driver = Some(Err(Reason::Permission.into()));
        assert_eq!(world.run(JOB), Err(Reason::Permission));
        assert!(world.untouched());
    }

    #[test]
    fn the_result_tells_if_the_pad_has_its_firmware() {
        let looks = [(Some(NEW), 0), (None, 1)];
        let mut world = FakeWorld::new(looks);
        world.memory.borrow_mut().fails = true;
        assert_eq!(world.run(JOB), Err(Reason::Interrupted));

        let mut world = FakeWorld::new(looks);
        world.after = None;
        assert_eq!(world.run(JOB), Err(Reason::NoReturn));
    }

    #[test]
    fn the_window_knows_the_names_of_the_stages() {
        let json = |stage: &Stage| serde_json::to_value(stage).unwrap();
        assert_eq!(
            json(&Stage::Writing { percent: 5 }),
            serde_json::json!({ "stage": "writing", "percent": 5 })
        );
        assert_eq!(
            json(&Stage::Failed {
                reason: Reason::NoReturn,
                detail: "x".into()
            }),
            serde_json::json!({ "stage": "failed", "reason": "noReturn", "detail": "x" })
        );
    }
}
