use std::str::FromStr;

use clap::{Args, Subcommand, ValueEnum};
use serde::Serialize;
use stackkey_core::{Hue, LightMode, ModelLight, SettingsChange};
use stackkey_device::{Brightness, Color, Device, Effect, LightChange, LightRequest};

#[derive(Debug, Subcommand)]
pub enum LightsCommand {
    /// Print the lights as JSON
    Show,
    /// Set the lights to off
    Off,
    /// Set the lights to on, and change the effect, the color or the brightness
    On {
        /// The effect. The default is the current one, or `solid` if you give a color
        #[arg(long)]
        effect: Option<Effect>,
        /// The color, such as ff8800. The brightness is a separate option
        #[arg(long, value_name = "RRGGBB")]
        color: Option<Color>,
        /// The brightness from 1 to 100
        #[arg(long, value_name = "PERCENT")]
        brightness: Option<Brightness>,
    },
}

impl From<LightsCommand> for LightRequest {
    fn from(command: LightsCommand) -> Self {
        match command {
            LightsCommand::Show => Self::Read,
            LightsCommand::Off => Self::Off,
            LightsCommand::On {
                effect,
                color,
                brightness,
            } => Self::On(LightChange {
                // Many effects do not show the color. A color without an effect must be visible.
                effect: effect.or(color.map(|_| Effect::Solid)),
                color,
                brightness,
            }),
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum SettingsCommand {
    /// Print the settings as JSON
    Show,
    /// Change one or more settings, and print all of them
    Set(SettingsOptions),
}

#[derive(Debug, Args)]
#[group(required = true, multiple = true)]
pub struct SettingsOptions {
    /// The language of the app, such as en or tr
    #[arg(long, value_name = "TAG")]
    language: Option<String>,
    /// Start the app together with the computer
    #[arg(long)]
    autostart: Option<Switch>,
    /// The sounds of the model on the screen
    #[arg(long)]
    sound: Option<Switch>,
    /// The lights of the model on the screen: cycle, white, or a hue from 0 to 359
    #[arg(long, value_name = "LIGHT")]
    model_light: Option<ModelLightOption>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Switch {
    On,
    Off,
}

#[derive(Debug, Clone, Copy)]
struct ModelLightOption(ModelLight);

impl FromStr for ModelLightOption {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text == "cycle" {
            return Ok(Self(ModelLight::default()));
        }
        let hue = if text == "white" {
            None
        } else {
            let degrees: u16 = text
                .parse()
                .map_err(|_| "use cycle, white, or a number from 0 to 359")?;
            Some(Hue::try_from(degrees).map_err(|_| "the hue must be from 0 to 359")?)
        };
        let mode = LightMode::Single;
        Ok(Self(ModelLight { mode, hue }))
    }
}

impl From<SettingsCommand> for SettingsChange {
    fn from(command: SettingsCommand) -> Self {
        match command {
            SettingsCommand::Show => Self::default(),
            SettingsCommand::Set(options) => Self {
                language: options.language,
                autostart: options.autostart.map(|switch| switch == Switch::On),
                sound: options.sound.map(|switch| switch == Switch::On),
                model_light: options.model_light.map(|light| light.0),
            },
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum KeyboardCommand {
    /// Print the status of the keyboard as JSON
    Show,
    /// Open the window where the user installs or updates the firmware
    Setup,
}

/// The status of the keyboard.
#[derive(Debug, Serialize)]
pub struct KeyboardReport {
    connected: bool,
    #[serde(flatten)]
    device: Option<Device>,
}

impl From<Option<Device>> for KeyboardReport {
    fn from(device: Option<Device>) -> Self {
        let connected = device.is_some();
        Self { connected, device }
    }
}
