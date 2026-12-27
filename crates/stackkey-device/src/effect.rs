use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A number from 1 to `MAX`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Level<const MAX: u8>(u8);

/// The brightness in percent.
pub type Brightness = Level<100>;
/// The speed of an effect. 1 is the slowest. Most effects have fewer than 4 speeds.
pub type Speed = Level<4>;
/// How many of all colors an effect shows. 5 is all colors.
pub type Range = Level<5>;

impl<const MAX: u8> TryFrom<u8> for Level<MAX> {
    type Error = String;

    fn try_from(value: u8) -> Result<Self, String> {
        if (1..=MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(format!("use a number from 1 to {MAX}"))
        }
    }
}

impl<const MAX: u8> From<Level<MAX>> for u8 {
    fn from(level: Level<MAX>) -> Self {
        level.0
    }
}

impl<const MAX: u8> FromStr for Level<MAX> {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        // Zero is also not a correct value.
        text.parse().unwrap_or(0).try_into()
    }
}

/// The direction in which an effect moves, or in which its colors change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    /// The usual direction.
    Forward,
    /// The opposite direction.
    Reverse,
}

/// A light effect of the firmware.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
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

/// What the user can select for an effect. An option with one value is not available.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Features {
    /// The name of the effect.
    pub name: Effect,
    /// `false` if the effect has its own colors.
    pub color: bool,
    /// `false` if the effect has its own brightness.
    pub brightness: bool,
    /// The number of speeds.
    pub speeds: u8,
    /// The number of directions.
    pub directions: u8,
    /// The number of color ranges.
    pub ranges: u8,
    /// The effect can also use random colors.
    pub random_colors: bool,
}

/// The options that select one of the variants of an effect. `None` is an option that is
/// not available or not given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Style {
    /// The speed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<Speed>,
    /// The direction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    /// The range of the colors.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<Range>,
    /// Each light gets its own random color.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub random_colors: Option<bool>,
}

/// Why an effect cannot have a [`Style`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum StyleError {
    /// The effect does not have the option.
    #[error("the effect {0} does not have the option {1}")]
    NotAvailable(Effect, &'static str),
    /// The value is too high for the effect.
    #[error("the maximum {1} of the effect {0} is {2}")]
    TooHigh(Effect, &'static str, u8),
}

impl Style {
    /// Uses the values of `other` where this style has no value.
    #[must_use]
    pub(crate) fn or(self, other: Self) -> Self {
        Self {
            speed: self.speed.or(other.speed),
            direction: self.direction.or(other.direction),
            range: self.range.or(other.range),
            random_colors: self.random_colors.or(other.random_colors),
        }
    }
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

    /// The name in the command line and in JSON.
    #[must_use]
    pub const fn name(self) -> &'static str {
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

    /// Tells which options the effect has.
    #[must_use]
    pub const fn features(self) -> Features {
        let (speeds, directions, ranges) = match self {
            Self::Breathing => (4, 1, 1),
            Self::RainbowMood | Self::Knight | Self::Twinkle => (3, 1, 1),
            Self::RainbowSwirl | Self::Snake => (3, 2, 1),
            Self::Gradient => (1, 2, 5),
            Self::Solid | Self::Christmas | Self::RgbTest | Self::Alternating => (1, 1, 1),
        };
        Features {
            name: self,
            color: !matches!(
                self,
                Self::RainbowMood | Self::RainbowSwirl | Self::Christmas | Self::RgbTest
            ),
            brightness: !matches!(self, Self::Breathing | Self::Christmas),
            speeds,
            directions,
            ranges,
            random_colors: matches!(self, Self::Twinkle),
        }
    }

    /// Finds the variant of the effect in the firmware. An option without a value selects
    /// the first variant. This is the slowest speed or the largest range.
    pub(crate) fn variant(self, style: Style) -> Result<u8, StyleError> {
        let features = self.features();
        let check = |option, value: Option<u8>, count| match value {
            Some(_) if count < 2 => Err(StyleError::NotAvailable(self, option)),
            Some(value) if value > count => Err(StyleError::TooHigh(self, option, count)),
            value => Ok(value),
        };
        let speed = check("speed", style.speed.map(u8::from), features.speeds)?;
        let direction = style.direction.map(|direction| direction as u8 + 1);
        let direction = check("direction", direction, features.directions)?;
        let range = check("range", style.range.map(u8::from), features.ranges)?;
        let random = check(
            "random-colors",
            style.random_colors.map(|on| u8::from(on) + 1),
            if features.random_colors { 2 } else { 1 },
        )?;
        // The first range of the firmware is the largest one.
        let range = features.ranges - range.unwrap_or(features.ranges);
        let [speed, direction, random] =
            [speed, direction, random].map(|value| value.unwrap_or(1) - 1);
        // In the firmware, the direction changes first, then the speed or the range.
        let rest = speed + features.speeds * (range + features.ranges * random);
        Ok(direction + features.directions * rest)
    }

    /// Gets the options from a variant of the firmware. This is the opposite of
    /// [`Effect::variant`].
    pub(crate) fn style(self, variant: u8) -> Style {
        let features = self.features();
        let rest = variant / features.directions;
        let speed = rest % features.speeds + 1;
        let rest = rest / features.speeds;
        let range = features.ranges - rest % features.ranges;
        Style {
            speed: (features.speeds > 1).then_some(Level(speed)),
            direction: (features.directions > 1).then_some(if variant.is_multiple_of(2) {
                Direction::Forward
            } else {
                Direction::Reverse
            }),
            range: (features.ranges > 1).then_some(Level(range)),
            random_colors: features.random_colors.then_some(rest / features.ranges > 0),
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn style(json: serde_json::Value) -> Style {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn a_level_has_limits() {
        assert_eq!("4".parse::<Speed>(), Ok(Level(4)));
        for text in ["0", "5", "-1", "x", "", "300"] {
            assert!(text.parse::<Speed>().is_err(), "{text}");
        }
        assert!(serde_json::from_str::<Range>("5").is_ok());
        assert!(serde_json::from_str::<Range>("6").is_err());
    }

    #[test]
    fn the_options_select_the_modes_of_the_firmware() {
        use serde_json::json;
        // The numbers of the modes are in `rgblight_modes.h` of QMK.
        for (effect, options, variant) in [
            (Effect::Solid, json!({}), 0),
            (Effect::Breathing, json!({ "speed": 4 }), 3),
            (Effect::RainbowSwirl, json!({ "direction": "reverse" }), 1),
            (Effect::Snake, json!({ "speed": 3 }), 4),
            (Effect::Gradient, json!({ "range": 5 }), 0),
            (
                Effect::Gradient,
                json!({ "range": 1, "direction": "reverse" }),
                9,
            ),
            (Effect::Twinkle, json!({ "speed": 3 }), 2),
            (Effect::Twinkle, json!({ "randomColors": true }), 3),
        ] {
            assert_eq!(effect.variant(style(options)), Ok(variant), "{effect}");
        }
    }

    #[test]
    fn the_options_of_all_effects_give_all_42_modes() {
        let mut modes = 0;
        for effect in Effect::ALL {
            let features = effect.features();
            let random = if features.random_colors { 2 } else { 1 };
            let count = features.speeds * features.directions * features.ranges * random;
            for variant in 0..count {
                assert_eq!(effect.variant(effect.style(variant)), Ok(variant));
            }
            modes += count;
        }
        assert_eq!(modes, 42);
    }

    #[test]
    fn an_effect_refuses_the_options_that_it_does_not_have() {
        use serde_json::json;
        for (effect, options, error) in [
            (
                Effect::Solid,
                json!({ "speed": 1 }),
                "the effect solid does not have the option speed",
            ),
            (
                Effect::Knight,
                json!({ "speed": 4 }),
                "the maximum speed of the effect knight is 3",
            ),
            (
                Effect::Twinkle,
                json!({ "direction": "forward" }),
                "the effect twinkle does not have the option direction",
            ),
            (
                Effect::Snake,
                json!({ "randomColors": false }),
                "the effect snake does not have the option random-colors",
            ),
        ] {
            let result = effect.variant(style(options)).unwrap_err();
            assert_eq!(result.to_string(), error);
        }
    }

    #[test]
    fn the_names_are_the_same_in_json() {
        for effect in Effect::ALL {
            assert_eq!(effect.name().parse(), Ok(effect));
            let json = serde_json::to_value(effect).unwrap();
            assert_eq!(json, effect.name());
        }
    }

    #[test]
    fn the_window_has_the_same_list_of_effects() {
        let file = include_str!("../../../ui/src/effects.json");
        let file: serde_json::Value = serde_json::from_str(file).unwrap();
        let list = serde_json::to_value(Effect::ALL.map(Effect::features)).unwrap();
        assert_eq!(file, list, "write this to ui/src/effects.json: {list}");
    }
}
