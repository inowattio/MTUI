use serde::de::{self, Deserialize, Deserializer};
use serde::{Serialize, Serializer};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCode {
    Char(char),
    Esc,
    Enter,
    Backspace,
    Delete,
    Tab,
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    F(u8),
}

const F_KEY_MAX: u8 = 24;

macro_rules! named_keys {
    ( $( $variant:ident $( ( $ch:literal ) )? => $canonical:literal $( | $alias:literal )* ),+ $(,)? ) => {
        const NAMED_KEYS: &[(KeyCode, &str, &[&str])] = &[
            $( (KeyCode::$variant $( ( $ch ) )?, $canonical, &[$( $alias ),*]) ),+
        ];

        impl fmt::Display for KeyCode {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    $( KeyCode::$variant $( ( $ch ) )? => f.write_str($canonical), )+
                    KeyCode::Char(c) => write!(f, "{c}"),
                    KeyCode::F(n) => write!(f, "F{n}"),
                }
            }
        }
    };
}

named_keys! {
    Char(' ') => "Space",
    Esc => "Esc" | "escape",
    Enter => "Enter" | "return",
    Backspace => "Backspace",
    Delete => "Delete" | "del",
    Tab => "Tab",
    Up => "Up",
    Down => "Down",
    Left => "Left",
    Right => "Right",
    PageUp => "PageUp",
    PageDown => "PageDown",
    Home => "Home",
    End => "End",
}

impl KeyCode {
    pub const fn is_reserved(self) -> bool {
        match self {
            Self::Esc
            | Self::Enter
            | Self::Backspace
            | Self::Delete
            | Self::Up
            | Self::Down
            | Self::Left
            | Self::Right => true,
            Self::Char(c) => c.is_ascii_digit(),
            _ => false,
        }
    }

    pub const fn function(n: u8) -> Option<Self> {
        if n >= 1 && n <= F_KEY_MAX {
            Some(Self::F(n))
        } else {
            None
        }
    }

    fn function_from_name(s: &str) -> Option<Self> {
        let digits = s.strip_prefix(['F', 'f'])?;
        if digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Self::function(digits.parse().ok()?)
    }

    fn from_name(s: &str) -> Option<Self> {
        let named = NAMED_KEYS.iter().find(|(_, canonical, aliases)| {
            canonical.eq_ignore_ascii_case(s) || aliases.iter().any(|a| a.eq_ignore_ascii_case(s))
        });
        if let Some(&(key, _, _)) = named {
            return Some(key);
        }
        if let Some(key) = Self::function_from_name(s) {
            return Some(key);
        }
        let mut chars = s.chars();
        let c = chars.next()?;
        chars.next().is_none().then_some(Self::Char(c))
    }
}

impl Serialize for KeyCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for KeyCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Self::from_name(&s).ok_or_else(|| de::Error::custom(format!("invalid key: {s:?}")))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub code: KeyCode,
    pub ctrl: bool,
}

impl KeyEvent {
    pub const fn new(code: KeyCode) -> Self {
        Self { code, ctrl: false }
    }

    pub const fn with_ctrl(code: KeyCode, ctrl: bool) -> Self {
        Self { code, ctrl }
    }

    pub const fn is_ctrl_c(self) -> bool {
        self.ctrl && matches!(self.code, KeyCode::Char('c' | 'C'))
    }
}

#[cfg(test)]
mod tests {
    use super::{KeyCode, KeyEvent};

    #[test]
    fn ctrl_c_needs_the_modifier() {
        assert!(KeyEvent::with_ctrl(KeyCode::Char('c'), true).is_ctrl_c());
        assert!(KeyEvent::with_ctrl(KeyCode::Char('C'), true).is_ctrl_c());
        assert!(!KeyEvent::new(KeyCode::Char('c')).is_ctrl_c());
        assert!(!KeyEvent::with_ctrl(KeyCode::Char('x'), true).is_ctrl_c());
    }

    #[test]
    fn function_keys_parse_and_display() {
        assert_eq!(KeyCode::from_name("F1"), Some(KeyCode::F(1)));
        assert_eq!(KeyCode::from_name("f11"), Some(KeyCode::F(11)));
        assert_eq!(KeyCode::from_name("F24"), Some(KeyCode::F(24)));
        assert_eq!(KeyCode::F(11).to_string(), "F11");
        assert!(!KeyCode::F(11).is_reserved());
    }

    #[test]
    fn function_key_names_are_strict() {
        assert_eq!(KeyCode::from_name("f"), Some(KeyCode::Char('f')));
        assert_eq!(KeyCode::from_name("F"), Some(KeyCode::Char('F')));
        for name in ["F0", "F25", "F01", "F+1", "F1x", "F300"] {
            assert_eq!(KeyCode::from_name(name), None, "{name}");
        }
        assert_eq!(KeyCode::function(0), None);
        assert_eq!(KeyCode::function(25), None);
    }

    #[test]
    fn function_keys_round_trip_through_serde() {
        let json = serde_json::to_string(&KeyCode::F(5)).unwrap();
        assert_eq!(json, "\"F5\"");
        assert_eq!(
            serde_json::from_str::<KeyCode>(&json).unwrap(),
            KeyCode::F(5)
        );
    }
}
