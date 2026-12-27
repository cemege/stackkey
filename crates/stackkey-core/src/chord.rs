use serde::{Deserialize, Serialize};

/// A modifier held down while the main key of a [`Chord`] is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Modifier {
    /// Ctrl on Windows and Linux, Command on macOS. Tasks that use it work
    /// unchanged on both systems.
    Primary,
    /// The physical Control key.
    Control,
    /// Alt, or Option on macOS.
    Alt,
    /// Shift.
    Shift,
    /// The Windows key, or Command on macOS.
    Meta,
}

/// The main key of a [`Chord`].
///
/// F13 and above are left out on purpose: F16 to F18 are what The Key itself
/// sends, so a task that pressed them would trigger itself again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum KeyName {
    /// A letter `A` to `Z` or digit `0` to `9`, always upper case.
    Character(char),
    /// `F1` to `F12`.
    Function(u8),
    /// Enter / Return.
    Enter,
    /// Tab.
    Tab,
    /// Space bar.
    Space,
    /// Escape.
    Escape,
    /// Backspace.
    Backspace,
    /// Forward delete.
    Delete,
    /// Up arrow.
    ArrowUp,
    /// Down arrow.
    ArrowDown,
    /// Left arrow.
    ArrowLeft,
    /// Right arrow.
    ArrowRight,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
}

/// Fixed names, shared by parsing and formatting so the two cannot drift apart.
const NAMED: [(&str, KeyName); 14] = [
    ("Enter", KeyName::Enter),
    ("Tab", KeyName::Tab),
    ("Space", KeyName::Space),
    ("Escape", KeyName::Escape),
    ("Backspace", KeyName::Backspace),
    ("Delete", KeyName::Delete),
    ("ArrowUp", KeyName::ArrowUp),
    ("ArrowDown", KeyName::ArrowDown),
    ("ArrowLeft", KeyName::ArrowLeft),
    ("ArrowRight", KeyName::ArrowRight),
    ("Home", KeyName::Home),
    ("End", KeyName::End),
    ("PageUp", KeyName::PageUp),
    ("PageDown", KeyName::PageDown),
];

impl TryFrom<String> for KeyName {
    type Error = String;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        if let Some((_, key)) = NAMED.iter().find(|(known, _)| *known == name) {
            return Ok(*key);
        }
        let mut chars = name.chars();
        if let (Some(c), None) = (chars.next(), chars.next())
            && c.is_ascii_alphanumeric()
        {
            return Ok(Self::Character(c.to_ascii_uppercase()));
        }
        name.strip_prefix('F')
            .and_then(|number| number.parse().ok())
            .filter(|number| (1..=12).contains(number))
            .map(Self::Function)
            .ok_or_else(|| format!("desteklenmeyen tuş: {name}"))
    }
}

impl From<KeyName> for String {
    fn from(key: KeyName) -> Self {
        match key {
            KeyName::Character(c) => c.to_string(),
            KeyName::Function(number) => format!("F{number}"),
            named => NAMED
                .iter()
                .find(|(_, key)| *key == named)
                .map(|(name, _)| (*name).to_owned())
                .unwrap_or_default(),
        }
    }
}

/// A keyboard shortcut such as Ctrl+Shift+T.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chord {
    /// Modifiers, in the order they are pressed.
    #[serde(default)]
    pub modifiers: Vec<Modifier>,
    /// The key pressed while the modifiers are held.
    pub key: KeyName,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(name: &str) -> Result<KeyName, String> {
        KeyName::try_from(name.to_owned())
    }

    #[test]
    fn every_key_survives_a_round_trip() {
        let named = NAMED.iter().map(|(_, key)| *key);
        let functions = (1..=12).map(KeyName::Function);
        let characters = ('A'..='Z').chain('0'..='9').map(KeyName::Character);
        for key in named.chain(functions).chain(characters) {
            assert_eq!(parse(&String::from(key)), Ok(key));
        }
    }

    #[test]
    fn letters_are_normalised_to_upper_case() {
        assert_eq!(parse("c"), Ok(KeyName::Character('C')));
    }

    #[test]
    fn keys_that_would_retrigger_the_pad_are_rejected() {
        for name in ["F0", "F13", "F16", "F17", "F18", "", "ş", "CC"] {
            assert!(parse(name).is_err(), "{name} should be rejected");
        }
    }
}
