use hidapi::HidDevice;

use crate::{LightsError, lights};

/// The number of the command. `firmware/keymap.c` must have the same value.
const COMMAND: u8 = 5;

/// Red, green and blue of one LED.
pub type Rgb = [u8; 3];

/// Reads the colors that the LEDs of the keyboard have at this moment.
///
/// It keeps the connection, because the model on the screen reads the colors many times in
/// a second.
#[derive(Default)]
pub struct ColorReader(Option<HidDevice>);

impl std::fmt::Debug for ColorReader {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ColorReader")
            .finish_non_exhaustive()
    }
}

impl ColorReader {
    /// Returns the color of each LED, in the sequence of the light effects.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no pad with a sufficiently new `StackKey` firmware, or
    /// if the pad does not answer.
    pub fn read(&mut self) -> Result<Vec<Rgb>, LightsError> {
        // The connection is lost if the user disconnected the cable after the last call.
        if let Some(device) = self.0.take()
            && let Ok(colors) = ask(&device)
        {
            self.0 = Some(device);
            return Ok(colors);
        }
        let device = lights::open()?;
        let colors = ask(&device)?;
        self.0 = Some(device);
        Ok(colors)
    }
}

fn ask(device: &HidDevice) -> Result<Vec<Rgb>, LightsError> {
    lights::ask(device, COMMAND, &[], parse)
}

/// The data has the number of LEDs and then their colors.
fn parse(data: &[u8]) -> Option<Vec<Rgb>> {
    let (&count, rest) = data.split_first()?;
    let (colors, _) = rest.as_chunks();
    colors.get(..usize::from(count)).map(<[Rgb]>::to_vec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_has_the_color_of_each_led() {
        let answer = [2, 255, 0, 0, 1, 2, 3, 0, 0, 0, 0];
        assert_eq!(parse(&answer), Some(vec![[255, 0, 0], [1, 2, 3]]));
        assert_eq!(parse(&[0; 22]), Some(vec![]));
        // There is no space for so many LEDs in a report.
        assert_eq!(parse(&[8; 22]), None);
        assert_eq!(parse(&[]), None);
    }

    #[test]
    fn the_firmware_has_the_same_number() {
        let keymap = include_str!("../../../firmware/keymap.c");
        assert_eq!(COMMAND, crate::Command::AppStops as u8 + 2);
        assert!(keymap.contains("COMMAND_APP_STOPS, COMMAND_LIGHTS, COMMAND_COLORS }"));
    }
}
