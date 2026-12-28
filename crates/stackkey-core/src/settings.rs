use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A color of the model, from 0 to 359 degrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Hue(u16);

/// A number is not a [`Hue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a hue must be from 0 to 359")]
pub struct HueError;

impl TryFrom<u16> for Hue {
    type Error = HueError;

    fn try_from(degrees: u16) -> Result<Self, HueError> {
        (degrees < 360).then_some(Self(degrees)).ok_or(HueError)
    }
}

impl From<Hue> for u16 {
    fn from(hue: Hue) -> Self {
        hue.0
    }
}

/// How the lights of the model on the screen change with time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LightMode {
    /// The lights go slowly through all colors.
    Cycle,
    /// The lights show one color.
    Single,
}

/// The lights of the model on the screen. The lights of the pad are independent of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelLight {
    /// How the lights change.
    pub mode: LightMode,
    /// The color for [`LightMode::Single`]. `None` is white.
    pub hue: Option<Hue>,
}

impl Default for ModelLight {
    fn default() -> Self {
        Self {
            mode: LightMode::Cycle,
            hue: Some(Hue(200)),
        }
    }
}

/// The settings of the app, without the tasks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// The language tag, for example `tr`.
    pub language: String,
    /// The app starts together with the computer.
    pub autostart: bool,
    /// The model makes sounds when the user clicks it. The real keys make no sound in the app.
    pub sound: bool,
    /// The lights of the model.
    pub model_light: ModelLight,
}

/// The settings to change. The settings that are `None` stay as they are.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsChange {
    /// Refer to [`Settings::language`].
    pub language: Option<String>,
    /// Refer to [`Settings::autostart`].
    pub autostart: Option<bool>,
    /// Refer to [`Settings::sound`].
    pub sound: Option<bool>,
    /// Refer to [`Settings::model_light`].
    pub model_light: Option<ModelLight>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_hue_is_a_place_on_the_color_circle() {
        assert_eq!(Hue::try_from(359).map(u16::from), Ok(359));
        assert_eq!(Hue::try_from(360), Err(HueError));
        assert!(serde_json::from_value::<Hue>(json!(360)).is_err());
    }

    /// The types `Light` and `SettingsChange` in the window have the same fields.
    #[test]
    fn the_window_can_send_only_the_settings_that_change() {
        let change: SettingsChange =
            serde_json::from_value(json!({ "modelLight": { "mode": "single", "hue": null } }))
                .unwrap();
        let expected = SettingsChange {
            model_light: Some(ModelLight {
                mode: LightMode::Single,
                hue: None,
            }),
            ..SettingsChange::default()
        };
        assert_eq!(change, expected);
        assert!(serde_json::from_value::<SettingsChange>(json!({ "tasks": 1 })).is_err());
    }
}
