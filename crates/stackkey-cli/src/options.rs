use std::str::FromStr;

use clap::{
    Args, Subcommand, ValueEnum,
    builder::{PossibleValuesParser, TypedValueParser},
};
use serde::Serialize;
use stackkey_core::{Hue, LightMode, ModelLight, SettingsChange};
use stackkey_device::{
    Brightness, Color, Device, Direction, Effect, LightChange, Range, Speed, Style,
};

#[derive(Debug, Subcommand)]
pub enum LightsCommand {
    /// Print the lights as JSON
    Show,
    /// Print all effects and their options as JSON
    Effects,
    /// Set the lights to off
    Off,
    /// Set the lights to on, and change the effect, its options, the color or the brightness
    On(LightOptions),
}

#[derive(Debug, Args)]
pub struct LightOptions {
    /// The effect. The default is the current one. A color without other options selects `solid`
    #[arg(long, value_parser = effect_parser())]
    effect: Option<Effect>,
    /// The speed of the effect. 1 is the slowest. The maximum is 3 or 4
    #[arg(long, value_name = "NUMBER")]
    speed: Option<Speed>,
    /// The direction of the effect
    #[arg(long)]
    direction: Option<DirectionOption>,
    /// How many of all colors the effect `gradient` shows, from 1 to 5. 5 is all colors
    #[arg(long, value_name = "NUMBER")]
    range: Option<Range>,
    /// Random colors for the effect `twinkle`
    #[arg(long)]
    random_colors: Option<Switch>,
    /// The color, such as ff8800. The brightness is a separate option
    #[arg(long, value_name = "RRGGBB")]
    color: Option<Color>,
    /// The brightness from 1 to 100
    #[arg(long, value_name = "PERCENT")]
    brightness: Option<Brightness>,
}

/// Shows the names of the effects in the help.
fn effect_parser() -> impl TypedValueParser<Value = Effect> {
    PossibleValuesParser::new(Effect::ALL.map(Effect::name)).try_map(|name| name.parse::<Effect>())
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum DirectionOption {
    Forward,
    Reverse,
}

impl From<DirectionOption> for Direction {
    fn from(option: DirectionOption) -> Self {
        match option {
            DirectionOption::Forward => Self::Forward,
            DirectionOption::Reverse => Self::Reverse,
        }
    }
}

impl From<LightOptions> for LightChange {
    fn from(options: LightOptions) -> Self {
        let style = Style {
            speed: options.speed,
            direction: options.direction.map(Direction::from),
            range: options.range,
            random_colors: options.random_colors.map(Switch::is_on),
        };
        // Many effects do not show the color. A color without an effect must be visible.
        let default = options.color.map(|_| Effect::Solid);
        let default = default.filter(|_| style == Style::default());
        Self {
            effect: options.effect.or(default),
            style,
            color: options.color,
            brightness: options.brightness,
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
    /// The sounds of the model on the screen. The keys of the real keyboard make no sound in the app
    #[arg(long)]
    sound: Option<Switch>,
    /// The lights of the model on the screen without a keyboard: cycle, white, or a hue from 0 to 359
    #[arg(long, value_name = "LIGHT")]
    model_light: Option<ModelLightOption>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Switch {
    On,
    Off,
}

impl Switch {
    fn is_on(self) -> bool {
        self == Self::On
    }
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
                autostart: options.autostart.map(Switch::is_on),
                sound: options.sound.map(Switch::is_on),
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
