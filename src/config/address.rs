use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AddressMode {
    #[default]
    Dec,
    Hex,
}

impl AddressMode {
    pub const ALL: [Self; 2] = [Self::Dec, Self::Hex];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Dec => "decimal",
            Self::Hex => "hex",
        }
    }

    pub const fn display(self, address: u16) -> AddressDisplay {
        AddressDisplay {
            mode: self,
            address,
        }
    }

    const fn radix(self) -> u16 {
        match self {
            Self::Dec => 10,
            Self::Hex => 16,
        }
    }

    pub fn push_digit(self, address: u16, ch: char) -> Option<u16> {
        let digit = ch.to_digit(u32::from(self.radix()))? as u16;
        address.checked_mul(self.radix())?.checked_add(digit)
    }

    pub const fn pop_digit(self, address: u16) -> u16 {
        address / self.radix()
    }

    fn split_radix(self, text: &str) -> (&str, u32) {
        if let Some(hex) = text
            .strip_prefix("0x")
            .or_else(|| text.strip_prefix("0X"))
            .or_else(|| text.strip_prefix(['x', 'X']))
        {
            (hex, 16)
        } else if let Some(dec) = text.strip_prefix(['n', 'N']) {
            (dec, 10)
        } else {
            (text, u32::from(self.radix()))
        }
    }

    fn parse_wide(self, text: &str) -> Option<u32> {
        let (digits, radix) = self.split_radix(text.trim());
        u32::from_str_radix(digits, radix).ok()
    }

    pub fn parse(self, text: &str) -> Option<u16> {
        u16::try_from(self.parse_wide(text)?).ok()
    }

    pub fn parse_saturating(self, text: &str) -> Option<u16> {
        self.parse_wide(text)
            .map(|value| value.min(u32::from(u16::MAX)) as u16)
    }

    pub fn accepts(self, typed: &str, ch: char) -> bool {
        let prefix = match typed {
            "" => matches!(ch, 'x' | 'X' | 'n' | 'N'),
            "0" => matches!(ch, 'x' | 'X'),
            _ => false,
        };
        prefix || ch.is_digit(self.split_radix(typed).1)
    }
}

#[derive(Clone, Copy)]
pub struct AddressDisplay {
    mode: AddressMode,
    address: u16,
}

impl fmt::Display for AddressDisplay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.mode {
            AddressMode::Dec => fmt::Display::fmt(&self.address, f),
            AddressMode::Hex => fmt::UpperHex::fmt(&self.address, f),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AddressMode;

    #[test]
    fn address_mode_displays_decimal_or_uppercase_hex() {
        assert_eq!(AddressMode::Dec.display(255).to_string(), "255");
        assert_eq!(AddressMode::Hex.display(255).to_string(), "FF");
        assert_eq!(AddressMode::Hex.display(0).to_string(), "0");
        assert_eq!(
            format!("{:>5}|", AddressMode::Hex.display(u16::MAX)),
            " FFFF|"
        );
    }

    #[test]
    fn address_mode_types_digits_in_its_own_radix() {
        assert_eq!(AddressMode::Dec.push_digit(25, '6'), Some(256));
        assert_eq!(AddressMode::Hex.push_digit(0x10, '0'), Some(0x100));
        assert_eq!(AddressMode::Hex.push_digit(0xF, 'f'), Some(0xFF));
        assert_eq!(AddressMode::Dec.push_digit(1, 'f'), None);
        assert_eq!(AddressMode::Dec.push_digit(6553, '6'), None);
        assert_eq!(AddressMode::Hex.push_digit(0xFFFF, '0'), None);
        assert_eq!(AddressMode::Dec.pop_digit(256), 25);
        assert_eq!(AddressMode::Hex.pop_digit(0x100), 0x10);
    }

    #[test]
    fn address_mode_parses_in_its_own_radix_or_with_a_prefix() {
        assert_eq!(AddressMode::Dec.parse("200"), Some(200));
        assert_eq!(AddressMode::Dec.parse(" 42 "), Some(42));
        assert_eq!(AddressMode::Hex.parse("200"), Some(0x200));
        assert_eq!(AddressMode::Hex.parse("ffff"), Some(u16::MAX));
        assert_eq!(AddressMode::Dec.parse("C8"), None);
        assert_eq!(AddressMode::Dec.parse("65536"), None);
        for hex in ["0x6F", "0X6f", "x6F", "X6f"] {
            assert_eq!(AddressMode::Dec.parse(hex), Some(0x6F), "{hex}");
        }
        assert_eq!(AddressMode::Hex.parse("n111"), Some(111));
        assert_eq!(AddressMode::Hex.parse("N42"), Some(42));
        assert_eq!(AddressMode::Hex.parse("n6F"), None);
        assert_eq!(AddressMode::Dec.parse("x"), None);
        assert_eq!(AddressMode::Dec.parse("n"), None);
    }

    #[test]
    fn saturating_parse_clamps_to_the_address_range() {
        assert_eq!(AddressMode::Dec.parse_saturating("70000"), Some(u16::MAX));
        assert_eq!(AddressMode::Hex.parse_saturating("10000"), Some(u16::MAX));
        assert_eq!(AddressMode::Dec.parse_saturating("x10000"), Some(u16::MAX));
        assert_eq!(AddressMode::Dec.parse_saturating("xFFFF"), Some(u16::MAX));
        assert_eq!(AddressMode::Dec.parse_saturating("C8"), None);
    }

    #[test]
    fn address_mode_accepts_only_digits_it_can_parse() {
        assert!(AddressMode::Dec.accepts("", '7'));
        assert!(!AddressMode::Dec.accepts("", 'c'));
        assert!(AddressMode::Hex.accepts("", 'c'));
        assert!(AddressMode::Dec.accepts("0", 'x'));
        assert!(AddressMode::Dec.accepts("0x", 'c'));
        assert!(!AddressMode::Hex.accepts("1", 'x'));
        assert!(AddressMode::Dec.accepts("", 'x'));
        assert!(AddressMode::Dec.accepts("x", 'f'));
        assert!(AddressMode::Hex.accepts("", 'n'));
        assert!(AddressMode::Hex.accepts("n", '9'));
        assert!(!AddressMode::Hex.accepts("n", 'f'));
        assert!(!AddressMode::Dec.accepts("x", 'n'));
    }
}
