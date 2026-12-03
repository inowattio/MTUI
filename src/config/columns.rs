use super::AddressMode;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TimeMode {
    #[default]
    ReadAt,
    Ago,
}

impl TimeMode {
    pub const ALL: [Self; 2] = [Self::ReadAt, Self::Ago];

    pub const fn label(self) -> &'static str {
        match self {
            Self::ReadAt => "read at",
            Self::Ago => "ago",
        }
    }
}

fn column_keys<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<Column>, D::Error> {
    let keys = Vec::<String>::deserialize(deserializer)?;
    let mut columns: Vec<Column> = Vec::new();
    for column in keys.iter().filter_map(|key| Column::from_key(key)) {
        if !columns.contains(&column) {
            columns.push(column);
        }
    }
    Ok(columns)
}

impl Serialize for Column {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.key())
    }
}

macro_rules! interpretation_columns {
    ($($variant:ident => $field:ident : $name:literal = $default:literal),+ $(,)?) => {
        #[derive(Clone, Debug, Deserialize, Serialize)]
        #[serde(default)]
        pub struct InterpretorConfig {
            #[serde(deserialize_with = "column_keys")]
            pub visible: Vec<Column>,
            pub time_mode: TimeMode,
            pub address_mode: AddressMode,
            pub label_width: u16,
            pub custom_width: u16,
        }

        impl Default for InterpretorConfig {
            fn default() -> Self {
                Self {
                    visible: Column::ALL
                        .iter()
                        .copied()
                        .filter(|column| column.shown_by_default())
                        .collect(),
                    time_mode: TimeMode::ReadAt,
                    address_mode: AddressMode::Dec,
                    label_width: 20,
                    custom_width: 10,
                }
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Column {
            $($variant,)+
        }

        impl Column {
            pub const ALL: &'static [Column] = &[$(Column::$variant),+];

            pub const fn key(self) -> &'static str {
                match self {
                    $(Column::$variant => stringify!($field),)+
                }
            }

            pub fn from_key(key: &str) -> Option<Column> {
                Column::ALL.iter().copied().find(|c| c.key() == key)
            }

            pub const fn name(self) -> &'static str {
                match self {
                    $(Column::$variant => $name,)+
                }
            }

            const fn shown_by_default(self) -> bool {
                match self {
                    $(Column::$variant => $default,)+
                }
            }
        }
    };
}

impl InterpretorConfig {
    pub fn is_visible(&self, column: Column) -> bool {
        self.visible.contains(&column)
    }

    pub fn toggle(&mut self, column: Column) {
        if let Some(index) = self.visible.iter().position(|&c| c == column) {
            self.visible.remove(index);
            return;
        }
        let rank = |c: Column| Column::ALL.iter().position(|&k| k == c).unwrap_or(0);
        let at = self
            .visible
            .iter()
            .position(|&c| rank(c) > rank(column))
            .unwrap_or(self.visible.len());
        self.visible.insert(at, column);
    }
}

interpretation_columns! {
    Address => address : "address" = true,
    Time => time : "time" = true,
    U16 => u16 : "u16" = true,
    I16 => i16 : "i16" = true,
    U8 => u8 : "u8" = false,
    I8 => i8 : "i8" = false,
    Hex => hex : "hex" = true,
    Hex32 => hex32 : "hex32" = false,
    F16 => f16 : "f16" = false,
    Bcd => bcd : "bcd" = false,
    Bcd32 => bcd32 : "bcd32" = false,
    U32 => u32 : "u32" = false,
    I32 => i32 : "i32" = false,
    U32M10K => u32_m10k : "u32 m10k" = false,
    I32M10K => i32_m10k : "i32 m10k" = false,
    U64 => u64 : "u64" = false,
    I64 => i64 : "i64" = false,
    U128 => u128 : "u128" = false,
    I128 => i128 : "i128" = false,
    F32 => f32 : "f32" = false,
    F64 => f64 : "f64" = false,
    F128 => f128 : "f128" = false,
    Ascii => ascii : "ascii" = true,
    Bits => bits : "bits" = true,
    Custom => custom : "custom" = true,
    Label => label : "label" = true,
}
