mod address;
mod api;
mod columns;
mod cycle;
mod demo;
mod display;
mod keybinds;
mod libraries;
mod registers;

pub use address::*;
pub use api::*;
pub use columns::*;
pub use cycle::*;
pub use display::*;
pub use keybinds::*;
pub use libraries::*;
pub use registers::*;

use crate::modbus::{DeviceConfig, Interface};
use crate::register::RegisterType;
use crate::state::ReadPanel;
use crate::tui::theme::Theme;
use serde::{Deserialize, Serialize};

pub const CONFIG_VERSION: u32 = 1;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    #[serde(skip)]
    pub legacy: bool,
    pub name: String,
    pub next_config: String,
    pub device: DeviceConfig,
    pub startup: Startup,
    pub save_position_on_exit: bool,
    pub columns: InterpretorConfig,
    pub batch: BatchConfig,
    pub filter_panels_by_type: bool,
    pub refresh_interval_ms: u64,
    pub auto_refresh_on_startup: bool,
    pub reconnect_on_timeout: bool,
    pub clear_on_unit_change: bool,
    pub raw_exceptions: bool,
    pub changed_expiry_ms: u64,
    pub graph: GraphConfig,
    pub matrix: MatrixConfig,
    pub read_only: bool,
    pub write_waits_for_read: bool,
    pub write_log: WriteLogConfig,
    pub skip_unsaved_warning: bool,
    pub check_updates_on_startup: bool,
    pub display: DisplayConfig,
    pub cycle_register_types: CycleTypes,
    pub cycle_panels: CyclePanels,
    pub libraries: LibrariesConfig,
    pub api: ApiConfig,
    pub registers: Registers,
    pub keybinds: Keybinds,
    pub theme: Theme,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            legacy: false,
            name: "demo".to_string(),
            next_config: String::new(),
            device: DeviceConfig::default(),
            startup: Startup {
                address: 0,
                register_type: RegisterType::Input,
                panel: ReadPanel::Main,
            },
            save_position_on_exit: false,
            columns: InterpretorConfig::default(),
            batch: BatchConfig::default(),
            filter_panels_by_type: false,
            refresh_interval_ms: 1000,
            auto_refresh_on_startup: true,
            reconnect_on_timeout: true,
            clear_on_unit_change: true,
            raw_exceptions: false,
            changed_expiry_ms: 1100,
            graph: GraphConfig::default(),
            matrix: MatrixConfig::default(),
            read_only: false,
            write_waits_for_read: true,
            write_log: WriteLogConfig::default(),
            skip_unsaved_warning: false,
            check_updates_on_startup: true,
            display: DisplayConfig::default(),
            cycle_register_types: CycleTypes::default(),
            cycle_panels: CyclePanels::default(),
            libraries: LibrariesConfig::default(),
            api: ApiConfig::default(),
            registers: Registers::default(),
            keybinds: Keybinds::default(),
            theme: Theme::default(),
        }
    }
}

impl Config {
    pub fn display_device(&self) -> String {
        match &self.device.interface {
            Interface::Mock => "Mock".to_string(),
            Interface::Serial(p) => format!("{} ({})", p.path, p.baud_rate),
            Interface::Tcp(p) => format!("{}:{}", p.ip, p.port),
            Interface::RtuOverTcp(p) => format!("{}:{}", p.ip, p.port),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Startup {
    pub address: u16,
    #[serde(rename = "type")]
    pub register_type: RegisterType,
    pub panel: ReadPanel,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct BatchConfig {
    pub size: u16,
    pub anchor: BatchAnchor,
    pub read_full_customs: bool,
    pub custom_by_registers: bool,
}

impl Default for BatchConfig {
    fn default() -> Self {
        Self {
            size: 10,
            anchor: BatchAnchor::default(),
            read_full_customs: false,
            custom_by_registers: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BatchAnchor {
    #[default]
    Start,
    Middle,
    End,
}

impl BatchAnchor {
    pub const ALL: [Self; 3] = [Self::Start, Self::Middle, Self::End];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Middle => "middle",
            Self::End => "end",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct GraphConfig {
    pub history: u16,
    pub time_axis: bool,
}

impl Default for GraphConfig {
    fn default() -> Self {
        Self {
            history: 127,
            time_axis: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct MatrixConfig {
    pub columns: u16,
    pub show_context: bool,
}

impl Default for MatrixConfig {
    fn default() -> Self {
        Self {
            columns: 0,
            show_context: true,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct WriteLogConfig {
    pub enabled: bool,
    pub directory: String,
}

#[cfg(test)]
mod tests {
    use super::{CONFIG_VERSION, Config};

    #[test]
    fn the_version_is_written_first_and_assumed_when_missing() {
        let json = serde_json::to_string(&Config::default()).unwrap();
        assert!(json.starts_with(&format!("{{\"version\":{CONFIG_VERSION},")));
        let loaded: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(loaded.version, CONFIG_VERSION);
    }
}
