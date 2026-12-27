use serde::{Deserialize, Serialize};

/// A key that you hold while you press the main key of a [`Chord`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Modifier {
    /// Ctrl on Windows and Linux, Command on macOS. Thus the same task works
    /// on the two systems.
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
/// F13 and higher are not available. The Key sends F16 to F18, and a task that
/// presses one of these keys starts itself again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum KeyName {
    /// An upper-case letter `A` to `Z` or a digit `0` to `9`.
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

/// The names of the keys. The two conversions below use the same list.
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
            .ok_or_else(|| format!("unknown key: {name}"))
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
    /// The modifiers, in the sequence in which StackKey presses them.
    #[serde(default)]
    pub modifiers: Vec<Modifier>,
    /// The key that StackKey presses while it holds the modifiers.
    pub key: KeyName,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(name: &str) -> Result<KeyName, String> {
        KeyName::try_from(name.to_owned())
    }

    #[test]
    fn conversions_keep_each_key() {
        let named = NAMED.iter().map(|(_, key)| *key);
        let functions = (1..=12).map(KeyName::Function);
        let characters = ('A'..='Z').chain('0'..='9').map(KeyName::Character);
        for key in named.chain(functions).chain(characters) {
            assert_eq!(parse(&String::from(key)), Ok(key));
        }
    }

    #[test]
    fn letters_become_upper_case() {
        assert_eq!(parse("c"), Ok(KeyName::Character('C')));
    }

    #[test]
    fn keys_of_the_pad_are_not_permitted() {
        for name in ["F0", "F13", "F16", "F17", "F18", "", "é", "CC"] {
            assert!(parse(name).is_err(), "{name} must not be permitted");
        }
    }
}
