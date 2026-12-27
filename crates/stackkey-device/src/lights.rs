use std::{
    fmt,
    str::FromStr,
    time::{Duration, Instant},
};

use hidapi::{HidDevice, HidError};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    COMMAND_TEXT, Device, Layout, Pad, REPORT, connected,
    effect::{Brightness, Effect, Style, StyleError},
    report,
};

/// The number of the command. `firmware/keymap.c` must have the same value.
const COMMAND: u8 = 4;

/// The bits that tell the firmware which values to change.
const CHANGE_POWER: u8 = 1;
const CHANGE_EFFECT: u8 = 2;
const CHANGE_COLOR: u8 = 4;
const CHANGE_BRIGHTNESS: u8 = 8;

/// The keyboard usually answers in some milliseconds.
const ANSWER_LIMIT: Duration = Duration::from_secs(1);

/// The values after the command text: changes, power, effect, hue, saturation, brightness,
/// variant of the effect.
type Data = [u8; 7];

/// A color without its brightness. The text form is `RRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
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

impl TryFrom<String> for Color {
    type Error = ColorError;

    fn try_from(text: String) -> Result<Self, ColorError> {
        text.parse()
    }
}

impl From<Color> for String {
    fn from(color: Color) -> Self {
        color.to_string()
    }
}

/// Divides and rounds. The callers have only results from 0 to 255.
fn divide(value: i32, by: i32) -> u8 {
    u8::try_from((value + by / 2) / by).unwrap_or(u8::MAX)
}

fn brightness_to_firmware(brightness: Brightness) -> u8 {
    divide(i32::from(u8::from(brightness)) * 255, 100)
}

/// Returns `None` for 0. The keys cannot select a brightness of zero.
fn brightness_from_firmware(value: u8) -> Option<Brightness> {
    divide(i32::from(value) * 100, 255).try_into().ok()
}

/// What to change when the lights go on. The other values stay as they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct LightChange {
    /// The new effect.
    pub effect: Option<Effect>,
    /// The options of the effect. With a new effect, an option without a value gets its
    /// first value.
    #[serde(flatten)]
    pub style: Style,
    /// The new color.
    pub color: Option<Color>,
    /// The new brightness.
    pub brightness: Option<Brightness>,
}

impl LightChange {
    /// The firmware needs the effect together with its options.
    fn needs_current_effect(self) -> bool {
        self.effect.is_none() && self.style != Style::default()
    }

    /// Applies the options to the current effect.
    fn with_current_effect(self, lights: Lights) -> Result<Self, LightsError> {
        let Lights::On {
            effect: Some(effect),
            style,
            ..
        } = lights
        else {
            return Err(LightsError::UnknownEffect);
        };
        Ok(Self {
            effect: Some(effect),
            style: self.style.or(style),
            ..self
        })
    }
}

/// A request to the keyboard. Each request returns the [`Lights`] after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LightRequest {
    /// Changes nothing.
    Read,
    /// Sets the lights to off.
    Off,
    /// Sets the lights to on.
    On(LightChange),
}

impl LightRequest {
    /// Makes the data for the firmware. Refuses options that do not agree.
    fn data(self) -> Result<Data, LightsError> {
        let change = match self {
            Self::Read => return Ok([0; 7]),
            Self::Off => return Ok([CHANGE_POWER, 0, 0, 0, 0, 0, 0]),
            Self::On(change) => change,
        };
        let mut data = [CHANGE_POWER, 1, 0, 0, 0, 0, 0];
        let mut color = change.color;
        if let Some(effect) = change.effect {
            data[0] |= CHANGE_EFFECT;
            data[2] = effect as u8;
            data[6] = effect.variant(change.style)?;
            if change.brightness.is_some() && !effect.features().brightness {
                return Err(LightsError::NoBrightness(effect));
            }
            if !uses_color(effect, change.style) {
                if color.is_some() {
                    return Err(LightsError::NoColor(effect));
                }
                // These effects use the saturation. After a white light, they would be white.
                color = Some(Color {
                    hue: 0,
                    saturation: 255,
                });
            }
        }
        if let Some(color) = color {
            data[0] |= CHANGE_COLOR;
            data[3] = color.hue;
            data[4] = color.saturation;
        }
        if let Some(brightness) = change.brightness {
            data[0] |= CHANGE_BRIGHTNESS;
            data[5] = brightness_to_firmware(brightness);
        }
        Ok(data)
    }
}

/// Random colors replace the color of the user.
fn uses_color(effect: Effect, style: Style) -> bool {
    effect.features().color && style.random_colors != Some(true)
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
        /// The options of the effect.
        #[serde(flatten)]
        style: Style,
        /// Is `None` if the effect has its own colors.
        #[serde(skip_serializing_if = "Option::is_none")]
        color: Option<Color>,
        /// Is `None` if the effect has its own brightness.
        #[serde(skip_serializing_if = "Option::is_none")]
        brightness: Option<Brightness>,
    },
}

impl Lights {
    fn from_data([_, power, effect, hue, saturation, brightness, variant]: Data) -> Self {
        if power == 0 {
            return Self::Off;
        }
        let effect = Effect::ALL.into_iter().find(|known| *known as u8 == effect);
        let style = effect.map_or_else(Style::default, |effect| effect.style(variant));
        Self::On {
            effect,
            style,
            color: effect
                .is_none_or(|effect| uses_color(effect, style))
                .then_some(Color { hue, saturation }),
            brightness: effect
                .is_none_or(|effect| effect.features().brightness)
                .then(|| brightness_from_firmware(brightness))
                .flatten(),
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
    /// The options are not applicable to the effect.
    #[error(transparent)]
    Style(#[from] StyleError),
    /// A newer firmware has an effect that this program does not know.
    #[error("the current effect is not known. Give an effect")]
    UnknownEffect,
    /// The effect has its own colors.
    #[error(
        "the effect {0} has its own colors with these options. Remove the color or use a different effect"
    )]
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
    // Refuses incorrect options before the keyboard changes.
    request.data()?;
    let device = open()?;
    let request = match request {
        LightRequest::On(change) if change.needs_current_effect() => {
            // The firmware tells the effect only while the lights are on.
            let lights = exchange(&device, LightRequest::On(LightChange::default()).data()?)?;
            LightRequest::On(change.with_current_effect(lights)?)
        }
        request => request,
    };
    exchange(&device, request.data()?)
}

/// Connects to a pad with a sufficiently new firmware.
pub(crate) fn open() -> Result<HidDevice, LightsError> {
    check(connected())?;
    let Pad(device) = Pad::open()?.ok_or(LightsError::NotConnected)?;
    Ok(device)
}

fn exchange(device: &HidDevice, data: Data) -> Result<Lights, LightsError> {
    ask(device, COMMAND, &data, |answer| {
        answer.first_chunk().copied().map(Lights::from_data)
    })
}

/// Sends a command to the keyboard and waits for its answer. `read` gets the data of the
/// answer and returns `None` if it is not correct.
pub(crate) fn ask<T>(
    device: &HidDevice,
    command: u8,
    data: &[u8],
    read: impl Fn(&[u8]) -> Option<T>,
) -> Result<T, LightsError> {
    device.write(&report(command, data))?;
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
        if let Some(answer) = parse(command, &buffer[..size]).and_then(&read) {
            return Ok(answer);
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

/// Gets the data from an answer. Returns `None` if the report is the answer to a different
/// command.
fn parse(command: u8, answer: &[u8]) -> Option<&[u8]> {
    answer.strip_prefix(&[command])?.strip_prefix(COMMAND_TEXT)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Model;

    fn color(text: &str) -> Color {
        text.parse().unwrap()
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
            let brightness = Brightness::try_from(percent).unwrap();
            let value = brightness_to_firmware(brightness);
            assert_eq!(brightness_from_firmware(value), Some(brightness));
        }
        assert_eq!(brightness_to_firmware(brightness(100)), 255);
        assert_eq!(brightness_from_firmware(0), None);
    }

    fn brightness(percent: u8) -> Brightness {
        percent.try_into().unwrap()
    }

    /// Makes a request from the JSON of the window.
    fn request(json: serde_json::Value) -> LightRequest {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn a_request_contains_only_the_changes() {
        for (json, data) in [
            (json!("read"), [0; 7]),
            (json!("off"), [1, 0, 0, 0, 0, 0, 0]),
            (json!({ "on": {} }), [1, 1, 0, 0, 0, 0, 0]),
            (
                json!({ "on": { "effect": "snake", "color": "0000ff", "brightness": 20 } }),
                [15, 1, 5, 170, 255, 51, 0],
            ),
            (
                json!({ "on": { "effect": "snake", "speed": 2, "direction": "reverse" } }),
                [3, 1, 5, 0, 0, 0, 3],
            ),
            // The effects with their own colors get the full saturation.
            (
                json!({ "on": { "effect": "rainbow-mood" } }),
                [7, 1, 3, 0, 255, 0, 0],
            ),
            (
                json!({ "on": { "effect": "twinkle", "randomColors": true } }),
                [7, 1, 11, 0, 255, 0, 3],
            ),
        ] {
            assert_eq!(request(json).data().unwrap(), data);
        }
    }

    #[test]
    fn options_that_do_not_agree_are_refused() {
        for (json, is_correct) in [
            (json!({ "color": "ff0000", "brightness": 50 }), true),
            (json!({ "effect": "solid", "color": "ff0000" }), true),
            (json!({ "effect": "breathing", "color": "ff0000" }), true),
            (json!({ "effect": "breathing", "brightness": 50 }), false),
            (json!({ "effect": "rainbow-mood", "brightness": 50 }), true),
            (
                json!({ "effect": "rainbow-mood", "color": "ff0000" }),
                false,
            ),
            (json!({ "effect": "solid", "speed": 1 }), false),
            (json!({ "effect": "twinkle", "color": "ff0000" }), true),
            (
                json!({ "effect": "twinkle", "color": "ff0000", "randomColors": true }),
                false,
            ),
        ] {
            let data = request(json!({ "on": json })).data();
            assert_eq!(data.is_ok(), is_correct, "{json}");
        }
        for incorrect in [
            json!({ "on": { "effect": "disco" } }),
            json!({ "on": { "color": "red" } }),
            json!({ "on": { "brightness": 0 } }),
            json!({ "on": { "speed": 5 } }),
        ] {
            assert!(serde_json::from_value::<LightRequest>(incorrect).is_err());
        }
    }

    #[test]
    fn options_without_an_effect_change_the_current_effect() {
        let change = |json| match request(json!({ "on": json })) {
            LightRequest::On(change) => change,
            other => panic!("{other:?}"),
        };
        assert!(!change(json!({})).needs_current_effect());
        assert!(!change(json!({ "brightness": 5 })).needs_current_effect());
        assert!(!change(json!({ "effect": "snake", "speed": 2 })).needs_current_effect());

        // The snake moves in the opposite direction with the second speed.
        let snake = Lights::from_data([0, 1, 5, 0, 255, 255, 3]);
        let faster = change(json!({ "speed": 3 }));
        assert!(faster.needs_current_effect());
        let complete = faster.with_current_effect(snake).unwrap();
        let expected = json!({ "effect": "snake", "speed": 3, "direction": "reverse" });
        assert_eq!(complete, change(expected));

        let solid = Lights::from_data([0, 1, 1, 0, 255, 255, 0]);
        let refused = LightRequest::On(faster.with_current_effect(solid).unwrap()).data();
        assert!(matches!(refused, Err(LightsError::Style(_))));
        let unknown = Lights::from_data([0, 1, 99, 0, 255, 255, 0]);
        assert!(faster.with_current_effect(unknown).is_err());
    }

    #[test]
    fn an_answer_tells_the_lights() {
        for (data, expected) in [
            ([0, 0, 0, 85, 255, 255, 0], json!({ "power": "off" })),
            (
                [0, 1, 1, 85, 255, 255, 0],
                json!({ "power": "on", "effect": "solid", "color": "00ff00", "brightness": 100 }),
            ),
            (
                [0, 1, 2, 85, 255, 255, 3],
                json!({ "power": "on", "effect": "breathing", "speed": 4, "color": "00ff00" }),
            ),
            (
                [0, 1, 4, 85, 255, 51, 1],
                json!({
                    "power": "on", "effect": "rainbow-swirl", "speed": 1, "direction": "reverse",
                    "brightness": 20
                }),
            ),
            (
                [0, 1, 11, 85, 255, 255, 5],
                json!({
                    "power": "on", "effect": "twinkle", "speed": 3, "randomColors": true,
                    "brightness": 100
                }),
            ),
            (
                [0, 1, 99, 85, 255, 255, 5],
                json!({ "power": "on", "color": "00ff00", "brightness": 100 }),
            ),
        ] {
            let answer = report(COMMAND, &data);
            let data = parse(COMMAND, &answer[1..]).unwrap();
            let lights = Lights::from_data(*data.first_chunk().unwrap());
            assert_eq!(serde_json::to_value(lights).unwrap(), expected);
        }
        assert_eq!(parse(COMMAND, &report(COMMAND - 1, &[0; 7])[1..]), None);
        assert_eq!(parse(COMMAND, &[]), None);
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
        assert!(keymap.contains("COMMAND_APP_STOPS, COMMAND_LIGHTS, "));
        assert!(keymap.contains(
            "{ CHANGES, POWER, EFFECT, HUE, SATURATION, BRIGHTNESS, VARIANT, LIGHT_DATA_SIZE }"
        ));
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
        }
    }
}
