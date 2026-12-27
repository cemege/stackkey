use std::{
    fmt,
    str::FromStr,
    time::{Duration, Instant},
};

use hidapi::HidError;
use serde::{Serialize, Serializer};
use thiserror::Error;

use crate::{COMMAND_TEXT, Device, Layout, Pad, REPORT, connected, report};

/// The number of the command. `firmware/keymap.c` must have the same value.
const COMMAND: u8 = 4;

/// The bits that tell the firmware which values to change.
const CHANGE_POWER: u8 = 1;
const CHANGE_EFFECT: u8 = 2;
const CHANGE_COLOR: u8 = 4;
const CHANGE_BRIGHTNESS: u8 = 8;

/// The keyboard usually answers in some milliseconds.
const ANSWER_LIMIT: Duration = Duration::from_secs(1);

/// The values after the command text: changes, power, effect, hue, saturation, brightness.
type Data = [u8; 6];

/// A light effect of the firmware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// One color that does not move.
    Solid = 1,
    /// One color that slowly gets brighter and darker.
    Breathing,
    /// All lights have the same color, which goes through all colors.
    RainbowMood,
    /// Different colors that move around the keyboard.
    RainbowSwirl,
    /// A line of light that moves in one direction.
    Snake,
    /// A line of light that moves from one side to the other and back.
    Knight,
    /// Red and green.
    Christmas,
    /// Adjacent colors that do not move.
    Gradient,
    /// Red, green and blue, one after the other.
    RgbTest,
    /// The two halves of the lights go on and off.
    Alternating,
    /// Lights that go on and off at random.
    Twinkle,
}

impl Effect {
    /// All effects, in the sequence of the firmware.
    pub const ALL: [Self; 11] = [
        Self::Solid,
        Self::Breathing,
        Self::RainbowMood,
        Self::RainbowSwirl,
        Self::Snake,
        Self::Knight,
        Self::Christmas,
        Self::Gradient,
        Self::RgbTest,
        Self::Alternating,
        Self::Twinkle,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Breathing => "breathing",
            Self::RainbowMood => "rainbow-mood",
            Self::RainbowSwirl => "rainbow-swirl",
            Self::Snake => "snake",
            Self::Knight => "knight",
            Self::Christmas => "christmas",
            Self::Gradient => "gradient",
            Self::RgbTest => "rgb-test",
            Self::Alternating => "alternating",
            Self::Twinkle => "twinkle",
        }
    }

    /// The other effects have their own colors.
    const fn uses_color(self) -> bool {
        !matches!(
            self,
            Self::RainbowMood | Self::RainbowSwirl | Self::Christmas | Self::RgbTest
        )
    }

    /// The other effects have their own brightness.
    const fn uses_brightness(self) -> bool {
        !matches!(self, Self::Breathing | Self::Christmas)
    }
}

impl fmt::Display for Effect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

impl FromStr for Effect {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|effect| effect.name() == name)
            .ok_or_else(|| format!("use one of {}", Self::ALL.map(Self::name).join(", ")))
    }
}

impl Serialize for Effect {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

/// A color without its brightness. The text form is `RRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    /// 0 and 255 are red.
    hue: u8,
    /// 0 is white and 255 is a full color.
    saturation: u8,
}

/// Why a text is not a [`Color`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ColorError {
    /// The text does not have the format.
    #[error("use six hexadecimal digits, such as ff8800")]
    Format,
    /// Black is not a color of a light.
    #[error("a light cannot be black. Set the lights to off")]
    Black,
}

impl FromStr for Color {
    type Err = ColorError;

    fn from_str(text: &str) -> Result<Self, ColorError> {
        let digits = text.strip_prefix('#').unwrap_or(text);
        if digits.len() != 6 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return Err(ColorError::Format);
        }
        let value = u32::from_str_radix(digits, 16).map_err(|_| ColorError::Format)?;
        let [_, red, green, blue] = value.to_be_bytes();
        let highest = red.max(green).max(blue);
        if highest == 0 {
            return Err(ColorError::Black);
        }
        let range = highest - red.min(green).min(blue);
        let [r, g, b] = [red, green, blue].map(i32::from);
        // The position on the color circle. Each primary or secondary color is `range` apart.
        let position = if range == 0 {
            0
        } else if highest == red {
            g - b
        } else if highest == green {
            2 * i32::from(range) + b - r
        } else {
            4 * i32::from(range) + r - g
        };
        let circle = 6 * i32::from(range).max(1);
        Ok(Self {
            hue: divide(position.rem_euclid(circle) * 255, circle),
            saturation: divide(i32::from(range) * 255, i32::from(highest)),
        })
    }
}

impl fmt::Display for Color {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let position = i32::from(self.hue) * 6;
        let saturation = i32::from(self.saturation);
        // The part of the way from one of the six main colors to the next one.
        let part = position % 255;
        let low = 255 - self.saturation;
        let falls = 255 - divide(saturation * part, 255);
        let rises = 255 - divide(saturation * (255 - part), 255);
        let [red, green, blue] = match position / 255 {
            1 => [falls, 255, low],
            2 => [low, 255, rises],
            3 => [low, falls, 255],
            4 => [rises, low, 255],
            5 => [255, low, falls],
            _ => [255, rises, low],
        };
        write!(formatter, "{red:02x}{green:02x}{blue:02x}")
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// Divides and rounds. The callers have only results from 0 to 255.
fn divide(value: i32, by: i32) -> u8 {
    u8::try_from((value + by / 2) / by).unwrap_or(u8::MAX)
}

/// The brightness in percent, from 1 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Brightness(u8);

impl Brightness {
    fn to_firmware(self) -> u8 {
        divide(i32::from(self.0) * 255, 100)
    }

    /// The keys cannot select a brightness of zero, thus the minimum is 1.
    fn from_firmware(value: u8) -> Self {
        Self(divide(i32::from(value) * 100, 255).max(1))
    }
}

impl FromStr for Brightness {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.parse() {
            Ok(percent @ 1..=100) => Ok(Self(percent)),
            _ => Err("use a number from 1 to 100"),
        }
    }
}

/// What to change when the lights go on. The other values stay as they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LightChange {
    /// The new effect.
    pub effect: Option<Effect>,
    /// The new color.
    pub color: Option<Color>,
    /// The new brightness.
    pub brightness: Option<Brightness>,
}

/// A request to the keyboard. Each request returns the [`Lights`] after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightRequest {
    /// Changes nothing.
    Read,
    /// Sets the lights to off.
    Off,
    /// Sets the lights to on.
    On(LightChange),
}

impl LightRequest {
    fn validate(self) -> Result<(), LightsError> {
        let Self::On(LightChange {
            effect: Some(effect),
            color,
            brightness,
        }) = self
        else {
            return Ok(());
        };
        if color.is_some() && !effect.uses_color() {
            return Err(LightsError::NoColor(effect));
        }
        if brightness.is_some() && !effect.uses_brightness() {
            return Err(LightsError::NoBrightness(effect));
        }
        Ok(())
    }

    fn data(self) -> Data {
        let change = match self {
            Self::Read => return [0; 6],
            Self::Off => return [CHANGE_POWER, 0, 0, 0, 0, 0],
            Self::On(change) => change,
        };
        let mut data = [CHANGE_POWER, 1, 0, 0, 0, 0];
        if let Some(effect) = change.effect {
            data[0] |= CHANGE_EFFECT;
            data[2] = effect as u8;
        }
        // The rainbow effects use the saturation. After a white light, they would be white.
        let own_colors = change.effect.is_some_and(|effect| !effect.uses_color());
        let full = own_colors.then_some(Color {
            hue: 0,
            saturation: 255,
        });
        if let Some(color) = change.color.or(full) {
            data[0] |= CHANGE_COLOR;
            data[3] = color.hue;
            data[4] = color.saturation;
        }
        if let Some(brightness) = change.brightness {
            data[0] |= CHANGE_BRIGHTNESS;
            data[5] = brightness.to_firmware();
        }
        data
    }
}

/// The lights of the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "power", rename_all = "camelCase")]
pub enum Lights {
    /// The lights are off.
    Off,
    /// The lights are on.
    On {
        /// Is `None` if a newer firmware has an effect that this program does not know.
        #[serde(skip_serializing_if = "Option::is_none")]
        effect: Option<Effect>,
        /// Is `None` if the effect has its own colors.
        #[serde(skip_serializing_if = "Option::is_none")]
        color: Option<Color>,
        /// Is `None` if the effect has its own brightness.
        #[serde(skip_serializing_if = "Option::is_none")]
        brightness: Option<Brightness>,
    },
}

impl Lights {
    fn from_data([_, power, effect, hue, saturation, brightness]: Data) -> Self {
        if power == 0 {
            return Self::Off;
        }
        let effect = Effect::ALL.into_iter().find(|known| *known as u8 == effect);
        Self::On {
            effect,
            color: effect
                .is_none_or(Effect::uses_color)
                .then_some(Color { hue, saturation }),
            brightness: effect
                .is_none_or(Effect::uses_brightness)
                .then(|| Brightness::from_firmware(brightness)),
        }
    }
}

/// Why it is not possible to read or set the lights.
#[derive(Debug, Error)]
pub enum LightsError {
    /// There is no pad.
    #[error("the keyboard is not connected")]
    NotConnected,
    /// The pad has a different firmware.
    #[error(
        "the keyboard does not have the StackKey firmware. Ask the user to open StackKey, click the keyboard status and click \"Install on the keyboard\""
    )]
    NoFirmware,
    /// The firmware does not know this command.
    #[error(
        "the firmware of the keyboard is too old for this. Ask the user to open StackKey, click the keyboard status and click \"Update the keyboard\""
    )]
    OldFirmware,
    /// The effect has its own colors.
    #[error("the effect {0} has its own colors. Remove the color or use a different effect")]
    NoColor(Effect),
    /// The effect has its own brightness.
    #[error(
        "the effect {0} has its own brightness. Remove the brightness or use a different effect"
    )]
    NoBrightness(Effect),
    /// The pad did not answer in time.
    #[error("the keyboard did not answer")]
    NoAnswer,
    /// The operating system refused the connection, or it ended.
    #[error("cannot connect to the keyboard: {0}")]
    Usb(#[from] HidError),
}

/// Sends a request to the connected pad and returns its lights.
///
/// # Errors
///
/// Returns an error if the options do not agree, or if there is no pad with a
/// sufficiently new `StackKey` firmware, or if the pad does not answer.
pub fn request_lights(request: LightRequest) -> Result<Lights, LightsError> {
    request.validate()?;
    check(connected())?;
    let Pad(device) = Pad::open()?.ok_or(LightsError::NotConnected)?;
    device.write(&report(COMMAND, &request.data()))?;
    let start = Instant::now();
    let mut buffer = [0; REPORT];
    loop {
        let rest = ANSWER_LIMIT.saturating_sub(start.elapsed());
        if rest.is_zero() {
            return Err(LightsError::NoAnswer);
        }
        // Zero bytes tell that the time is over.
        let size =
            device.read_timeout(&mut buffer, i32::try_from(rest.as_millis()).unwrap_or(0))?;
        if let Some(data) = parse(&buffer[..size]) {
            return Ok(Lights::from_data(data));
        }
    }
}

/// Finds out if the firmware of the pad knows the command.
fn check(device: Option<Device>) -> Result<(), LightsError> {
    match device {
        None => Err(LightsError::NotConnected),
        Some(device) if device.layout != Layout::StackKey => Err(LightsError::NoFirmware),
        Some(device) if device.outdated => Err(LightsError::OldFirmware),
        Some(_) => Ok(()),
    }
}

/// Gets the data from an answer. Returns `None` if the report is not such an answer.
fn parse(answer: &[u8]) -> Option<Data> {
    let rest = answer.strip_prefix(&[COMMAND])?;
    rest.strip_prefix(COMMAND_TEXT)?.first_chunk().copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn color(text: &str) -> Color {
        text.parse().unwrap()
    }

    fn on(change: LightChange) -> LightRequest {
        LightRequest::On(change)
    }

    #[test]
    fn colors_become_the_hue_and_saturation_of_the_firmware() {
        for (text, hue, saturation) in [
            ("ff0000", 0, 255),
            ("#FFFF00", 43, 255),
            ("00ff00", 85, 255),
            ("0000ff", 170, 255),
            ("ff0080", 234, 255),
            ("ffffff", 0, 0),
            // The brightness is a separate value.
            ("800000", 0, 255),
            ("ff8080", 0, 127),
        ] {
            assert_eq!(color(text), Color { hue, saturation }, "{text}");
        }
    }

    #[test]
    fn a_color_stays_almost_the_same_in_the_output() {
        for text in ["ff0000", "00ff00", "0000ff", "ffffff"] {
            assert_eq!(color(text).to_string(), text);
        }
        for hue in 0..=u8::MAX {
            for saturation in [128, 255] {
                let first = Color { hue, saturation };
                let second = color(&first.to_string());
                let distance = first.hue.abs_diff(second.hue);
                // The first and the last hue are both red.
                assert!(distance.min(255 - distance) <= 1, "{first:?} {second:?}");
                assert_eq!(second.saturation, saturation);
            }
        }
    }

    #[test]
    fn incorrect_colors_are_refused() {
        for text in ["", "#", "fff", "ff00000", "gg0000", "+f0000", "şşş"] {
            assert_eq!(text.parse::<Color>(), Err(ColorError::Format), "{text}");
        }
        assert_eq!("000000".parse::<Color>(), Err(ColorError::Black));
    }

    #[test]
    fn a_brightness_stays_the_same_in_the_firmware() {
        for percent in 1..=100 {
            let brightness: Brightness = percent.to_string().parse().unwrap();
            assert_eq!(
                Brightness::from_firmware(brightness.to_firmware()),
                brightness
            );
        }
        assert_eq!(Brightness(100).to_firmware(), 255);
        for text in ["0", "101", "-1", "x"] {
            assert!(text.parse::<Brightness>().is_err());
        }
    }

    #[test]
    fn a_request_contains_only_the_changes() {
        assert_eq!(LightRequest::Read.data(), [0; 6]);
        assert_eq!(LightRequest::Off.data(), [1, 0, 0, 0, 0, 0]);
        assert_eq!(on(LightChange::default()).data(), [1, 1, 0, 0, 0, 0]);
        let all = LightChange {
            effect: Some(Effect::Snake),
            color: Some(color("0000ff")),
            brightness: Some(Brightness(20)),
        };
        assert_eq!(on(all).data(), [15, 1, 5, 170, 255, 51]);
        let rainbow = LightChange {
            effect: Some(Effect::RainbowMood),
            ..LightChange::default()
        };
        assert_eq!(on(rainbow).data(), [7, 1, 3, 0, 255, 0]);
    }

    #[test]
    fn options_without_an_effect_on_the_lights_are_refused() {
        let color = Some(color("ff0000"));
        let brightness = Some(Brightness(50));
        for (effect, color, brightness, is_correct) in [
            (Some(Effect::Solid), color, brightness, true),
            (Some(Effect::Breathing), color, None, true),
            (Some(Effect::Breathing), None, brightness, false),
            (Some(Effect::RainbowMood), None, brightness, true),
            (Some(Effect::RainbowMood), color, None, false),
            (None, color, brightness, true),
        ] {
            let request = on(LightChange {
                effect,
                color,
                brightness,
            });
            assert_eq!(request.validate().is_ok(), is_correct, "{request:?}");
        }
    }

    #[test]
    fn an_answer_tells_the_lights() {
        let mut answer = report(COMMAND, &[0, 1, 1, 85, 255, 255])[1..].to_vec();
        let lights = parse(&answer).map(Lights::from_data);
        let expected = Lights::On {
            effect: Some(Effect::Solid),
            color: Some(color("00ff00")),
            brightness: Some(Brightness(100)),
        };
        assert_eq!(lights, Some(expected));
        assert_eq!(Lights::from_data([0, 0, 0, 85, 255, 255]), Lights::Off);
        let breathing = Lights::from_data([0, 1, 2, 85, 255, 255]);
        assert!(matches!(
            breathing,
            Lights::On {
                color: Some(_),
                brightness: None,
                ..
            }
        ));
        let rainbow = Lights::from_data([0, 1, 3, 85, 255, 255]);
        assert!(matches!(
            rainbow,
            Lights::On {
                color: None,
                brightness: Some(_),
                ..
            }
        ));

        answer[0] = 3;
        assert_eq!(parse(&answer), None);
        assert_eq!(parse(&[]), None);
        assert_eq!(parse(b"\x04StackKey\0\0"), None);
    }

    #[test]
    fn only_the_current_firmware_can_set_the_lights() {
        let device = |layout, outdated| {
            Some(Device {
                model: Some(Model::V2),
                layout,
                outdated,
            })
        };
        assert!(matches!(check(None), Err(LightsError::NotConnected)));
        assert!(matches!(
            check(device(Layout::Factory, false)),
            Err(LightsError::NoFirmware)
        ));
        assert!(matches!(
            check(device(Layout::StackKey, true)),
            Err(LightsError::OldFirmware)
        ));
        assert!(check(device(Layout::StackKey, false)).is_ok());
    }

    #[test]
    fn the_firmware_has_the_same_numbers() {
        let keymap = include_str!("../../../firmware/keymap.c").replace("\r\n", "\n");
        assert_eq!(COMMAND, crate::Command::AppStops as u8 + 1);
        assert!(keymap.contains("COMMAND_APP_STOPS, COMMAND_LIGHTS }"));
        assert!(
            keymap.contains(
                "{ CHANGES, POWER, EFFECT, HUE, SATURATION, BRIGHTNESS, LIGHT_DATA_SIZE }"
            )
        );
        assert!(keymap.contains(&format!(
            "{{ CHANGE_POWER = {CHANGE_POWER}, CHANGE_EFFECT = {CHANGE_EFFECT}, CHANGE_COLOR = {CHANGE_COLOR}, CHANGE_BRIGHTNESS = {CHANGE_BRIGHTNESS} }}"
        )));

        let (_, list) = keymap.split_once("EFFECTS[] PROGMEM = {\n").unwrap();
        let (list, _) = list.split_once("};").unwrap();
        let modes: Vec<&str> = list
            .lines()
            .map(|line| line.trim().trim_start_matches("RGBLIGHT_MODE_"))
            .collect();
        let names = Effect::ALL.map(|effect| match effect {
            Effect::Solid => "STATIC_LIGHT,".to_owned(),
            Effect::Gradient => "STATIC_GRADIENT,".to_owned(),
            other => format!("{},", other.name().replace('-', "_").to_uppercase()),
        });
        assert_eq!(modes, names);
        for (index, effect) in Effect::ALL.into_iter().enumerate() {
            assert_eq!(effect as usize, index + 1);
            assert_eq!(effect.name().parse(), Ok(effect));
        }
    }
}
