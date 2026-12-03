use crate::custom::{
    BitEntry, CustomOp, CustomRepr, CustomRule, CustomScale, EnumEntry, OpKind, ScaleMode,
    ScaleRepr,
};
use crate::input::KeyCode;
use crate::modbus::{DeviceConfig, Interface};
use crate::register::{RegisterCell, RegisterType};
use crate::state::{LibrarySource, ReadPanel};
use crate::tui::theme::Theme;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::ops::RangeInclusive;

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
    pub display: DisplayConfig,
    pub cycle_register_types: CycleTypes,
    pub cycle_panels: CyclePanels,
    pub libraries: LibrariesConfig,
    pub api: ApiConfig,
    pub registers: Registers,
    pub keybinds: Keybinds,
    pub theme: Theme,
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

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct DisplayConfig {
    pub clock: bool,
    pub clock_millis: bool,
    pub frame_time: bool,
    pub ram: bool,
    pub connection_label: bool,
    pub ascii_strip: bool,
    pub inactive_tabs: bool,
    pub read_window: bool,
    pub selected_address_only: bool,
    pub rule_continuation: bool,
    pub changed_fade: bool,
    pub changed_bits: bool,
    pub changed_trend: bool,
    pub changed_trend_custom: bool,
    pub changed_trend_color: bool,
    pub mock_device: bool,
    pub padding: Padding,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            clock: true,
            clock_millis: true,
            frame_time: false,
            ram: false,
            connection_label: true,
            ascii_strip: true,
            inactive_tabs: true,
            read_window: true,
            selected_address_only: false,
            rule_continuation: false,
            changed_fade: false,
            changed_bits: false,
            changed_trend: false,
            changed_trend_custom: true,
            changed_trend_color: true,
            mock_device: true,
            padding: Padding::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Padding {
    pub horizontal: u16,
    pub vertical: u16,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct WriteLogConfig {
    pub enabled: bool,
    pub directory: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct ApiConfig {
    pub enabled: bool,
    pub host: IpAddr,
    pub port: u16,
    pub unit_id_override: bool,
    pub raw_function: bool,
    pub mcp: bool,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            host: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            port: 0,
            unit_id_override: false,
            raw_function: false,
            mcp: false,
        }
    }
}

impl ApiConfig {
    pub fn desired_addr(&self) -> Option<SocketAddr> {
        self.enabled.then(|| SocketAddr::new(self.host, self.port))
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

macro_rules! keybinds {
    ($($action:ident => $field:ident : $label:literal = $default:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Deserialize, Serialize)]
        #[serde(default)]
        pub struct Keybinds {
            $(pub $field: KeyCode,)+
        }

        impl Default for Keybinds {
            fn default() -> Self {
                use crate::constants::keybind;
                Self { $($field: keybind::$default,)+ }
            }
        }

        impl Keybinds {
            pub const fn get(&self, action: KeybindAction) -> KeyCode {
                match action {
                    $(KeybindAction::$action => self.$field,)+
                }
            }

            pub const fn set(&mut self, action: KeybindAction, key: KeyCode) {
                match action {
                    $(KeybindAction::$action => self.$field = key,)+
                }
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum KeybindAction {
            $($action,)+
        }

        impl KeybindAction {
            pub const ALL: &'static [KeybindAction] = &[$(KeybindAction::$action),+];

            pub const fn label(self) -> &'static str {
                match self {
                    $(KeybindAction::$action => $label,)+
                }
            }
        }
    };
}

keybinds! {
    About => about : "About" = ABOUT,
    Pin => pin : "Toggle pin" = PIN,
    Dump => dump : "Dump read data" = DUMP,
    Help => help : "Help" = HELP,
    Refresh => refresh : "Refresh" = REFRESH,
    SwitchType => register_type : "Switch register type" = REGISTER_TYPE,
    Write => write : "Write register" = WRITE,
    GoTo => go_to : "Go to address/label" = GO_TO,
    Label => label : "Label register" = LABEL,
    CustomRule => custom_rule : "Custom rule" = CUSTOM_RULE,
    Columns => columns : "Toggle columns" = COLUMNS,
    Pause => pause : "Toggle pause" = PAUSE,
    WordOrder => word_order : "Cycle word order" = WORD_ORDER,
    UnitId => unit_id : "Set unit id" = UNIT_ID,
    Inspect => inspect : "Inspect register" = INSPECT,
    OtherFunctions => other_functions : "Other functions" = OTHER_FUNCTIONS,
    DeviceId => device_id : "Device identification" = DEVICE_ID,
    Library => library : "Library" = LIBRARY,
    RawRequest => raw_request : "Raw request" = RAW_REQUEST,
    Graph => graph : "Value graph" = GRAPH,
    Device => device : "Switch device" = DEVICE,
    Settings => settings : "Settings" = SETTINGS,
    CopyColumn => copy_column : "Copy column" = COPY_COLUMN,
    AppLogs => app_logs : "Logs, frames, writes" = APP_LOGS,
    Stats => stats : "Statistics" = STATS,
    Sweep => sweep : "Sweep" = SWEEP,
    ClearSession => clear_session : "Clear session data" = CLEAR_SESSION,
    CycleConfig => cycle_config : "Cycle config" = CYCLE_CONFIG,
    Panel => panel : "Cycle panel" = PANEL,
    PageUp => page_up : "Page up" = PAGE_UP,
    PageDown => page_down : "Page down" = PAGE_DOWN,
    BatchDecrease => batch_decrease : "Decrease batch" = BATCH_DECREASE,
    BatchIncrease => batch_increase : "Increase batch" = BATCH_INCREASE,
    HexLetters => hex_letters : "Type hex letters" = HEX_LETTERS,
}

impl Keybinds {
    pub fn action_for(&self, code: KeyCode) -> Option<KeybindAction> {
        KeybindAction::ALL
            .iter()
            .copied()
            .find(|&action| self.get(action) == code)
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

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Registers {
    pub holdings: Vec<RegisterEntry>,
    pub inputs: Vec<RegisterEntry>,
    pub coils: Vec<RegisterEntry>,
    pub discretes: Vec<RegisterEntry>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct RegisterEntry {
    pub address: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<CustomRule>,
}

pub type RegisterViews = (
    Vec<RegisterCell>,
    BTreeMap<RegisterCell, String>,
    BTreeMap<RegisterCell, CustomRule>,
);

impl Registers {
    fn section(&self, kind: RegisterType) -> &[RegisterEntry] {
        match kind {
            RegisterType::Holding => &self.holdings,
            RegisterType::Input => &self.inputs,
            RegisterType::Coil => &self.coils,
            RegisterType::Discrete => &self.discretes,
        }
    }

    const fn section_mut(&mut self, kind: RegisterType) -> &mut Vec<RegisterEntry> {
        match kind {
            RegisterType::Holding => &mut self.holdings,
            RegisterType::Input => &mut self.inputs,
            RegisterType::Coil => &mut self.coils,
            RegisterType::Discrete => &mut self.discretes,
        }
    }

    pub fn entries(&self) -> impl Iterator<Item = (RegisterCell, &RegisterEntry)> {
        RegisterType::ALL.into_iter().flat_map(move |kind| {
            self.section(kind)
                .iter()
                .map(move |entry| ((kind, entry.address), entry))
        })
    }

    pub fn pins(&self) -> usize {
        self.entries().filter(|(_, e)| e.pinned).count()
    }

    pub fn labels(&self) -> usize {
        self.entries().filter(|(_, e)| e.label.is_some()).count()
    }

    pub fn rules(&self) -> usize {
        self.entries().filter(|(_, e)| e.custom.is_some()).count()
    }

    pub fn total(&self) -> usize {
        self.pins() + self.labels() + self.rules()
    }

    pub fn into_views(mut self) -> RegisterViews {
        let mut pinned = Vec::new();
        let mut labels = BTreeMap::new();
        let mut rules = BTreeMap::new();
        for kind in RegisterType::ALL {
            for entry in std::mem::take(self.section_mut(kind)) {
                let cell = (kind, entry.address);
                if entry.pinned {
                    pinned.push(cell);
                }
                if let Some(text) = entry.label {
                    labels.insert(cell, text);
                }
                if let Some(mut rule) = entry.custom {
                    rule.address = entry.address;
                    rules.insert(cell, rule);
                }
            }
        }
        (pinned, labels, rules)
    }

    pub fn from_views(
        pinned: &[RegisterCell],
        labels: &BTreeMap<RegisterCell, String>,
        rules: &BTreeMap<RegisterCell, CustomRule>,
    ) -> Self {
        fn entry(
            merged: &mut BTreeMap<RegisterCell, RegisterEntry>,
            cell: RegisterCell,
        ) -> &mut RegisterEntry {
            merged.entry(cell).or_insert_with(|| RegisterEntry {
                address: cell.1,
                ..Default::default()
            })
        }
        let mut merged = BTreeMap::new();
        for &cell in pinned {
            entry(&mut merged, cell).pinned = true;
        }
        for (&cell, text) in labels {
            entry(&mut merged, cell).label = Some(text.clone());
        }
        for (&cell, rule) in rules {
            entry(&mut merged, cell).custom = Some(rule.clone());
        }
        let mut registers = Self::default();
        for ((kind, _), entry) in merged {
            registers.section_mut(kind).push(entry);
        }
        registers
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct LibrariesConfig {
    pub mbmap: bool,
    pub sunspec: bool,
    pub solarman: bool,
    pub disclaimer_accepted: bool,
}

impl Default for LibrariesConfig {
    fn default() -> Self {
        Self {
            mbmap: true,
            sunspec: true,
            solarman: true,
            disclaimer_accepted: false,
        }
    }
}

impl LibrariesConfig {
    pub const fn enabled(&self, source: LibrarySource) -> bool {
        match source {
            LibrarySource::Mbmap => self.mbmap,
            LibrarySource::SunSpec => self.sunspec,
            LibrarySource::Solarman => self.solarman,
        }
    }

    pub const fn toggle(&mut self, source: LibrarySource) {
        match source {
            LibrarySource::Mbmap => self.mbmap = !self.mbmap,
            LibrarySource::SunSpec => self.sunspec = !self.sunspec,
            LibrarySource::Solarman => self.solarman = !self.solarman,
        }
    }

    pub fn sources(&self) -> Vec<LibrarySource> {
        LibrarySource::ALL
            .into_iter()
            .filter(|&source| self.enabled(source))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct CycleTypes {
    pub holdings: bool,
    pub inputs: bool,
    pub coils: bool,
    pub discretes: bool,
}

impl Default for CycleTypes {
    fn default() -> Self {
        Self {
            holdings: true,
            inputs: true,
            coils: true,
            discretes: true,
        }
    }
}

impl CycleTypes {
    pub const fn enabled(&self, register_type: RegisterType) -> bool {
        match register_type {
            RegisterType::Holding => self.holdings,
            RegisterType::Input => self.inputs,
            RegisterType::Coil => self.coils,
            RegisterType::Discrete => self.discretes,
        }
    }

    pub const fn toggle(&mut self, register_type: RegisterType) {
        match register_type {
            RegisterType::Holding => self.holdings.toggle(),
            RegisterType::Input => self.inputs.toggle(),
            RegisterType::Coil => self.coils.toggle(),
            RegisterType::Discrete => self.discretes.toggle(),
        }
    }

    pub fn enabled_count(&self) -> usize {
        RegisterType::ALL
            .iter()
            .filter(|&&t| self.enabled(t))
            .count()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct CyclePanels {
    pub pinned: bool,
    pub labeled: bool,
    pub custom: bool,
    pub matrix: bool,
}

impl Default for CyclePanels {
    fn default() -> Self {
        Self {
            pinned: true,
            labeled: true,
            custom: true,
            matrix: true,
        }
    }
}

impl CyclePanels {
    pub const fn enabled(&self, panel: ReadPanel) -> bool {
        match panel {
            ReadPanel::Main => true,
            ReadPanel::Pinned => self.pinned,
            ReadPanel::Labeled => self.labeled,
            ReadPanel::Custom => self.custom,
            ReadPanel::Matrix => self.matrix,
        }
    }

    pub const fn toggle(&mut self, panel: ReadPanel) {
        match panel {
            ReadPanel::Main => {}
            ReadPanel::Pinned => self.pinned.toggle(),
            ReadPanel::Labeled => self.labeled.toggle(),
            ReadPanel::Custom => self.custom.toggle(),
            ReadPanel::Matrix => self.matrix.toggle(),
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

fn scaled(address: u16, repr: CustomRepr, div: f64, decimals: u8, suffix: &str) -> CustomRule {
    CustomRule {
        address,
        repr,
        ops: vec![CustomOp {
            op: OpKind::Div,
            v: div,
        }],
        decimals: Some(decimals),
        suffix: suffix.to_string(),
        ..Default::default()
    }
}

fn plain(address: u16, repr: CustomRepr, decimals: Option<u8>, suffix: &str) -> CustomRule {
    CustomRule {
        address,
        repr,
        decimals,
        suffix: suffix.to_string(),
        ..Default::default()
    }
}

fn scaled_by(
    address: u16,
    repr: CustomRepr,
    scale: CustomScale,
    decimals: Option<u8>,
    suffix: &str,
) -> CustomRule {
    CustomRule {
        scale: Some(scale),
        ..plain(address, repr, decimals, suffix)
    }
}

const fn sunspec_sf(register: u16) -> CustomScale {
    CustomScale {
        register,
        mode: ScaleMode::Pow10,
        repr: ScaleRepr::Sunspec,
        word_order: None,
    }
}

fn ascii(address: u16, registers: u8) -> CustomRule {
    CustomRule {
        address,
        repr: CustomRepr::Ascii,
        registers: Some(registers),
        ..Default::default()
    }
}

fn flags(address: u16, entries: &[(u8, &str)]) -> CustomRule {
    CustomRule {
        address,
        repr: CustomRepr::U16,
        bits: entries
            .iter()
            .map(|&(bit, name)| BitEntry {
                bit,
                name: name.to_string(),
            })
            .collect(),
        ..Default::default()
    }
}

fn switch(address: u16, entries: &[(i64, &str)]) -> CustomRule {
    CustomRule {
        address,
        repr: CustomRepr::U16,
        enum_map: entries
            .iter()
            .map(|&(value, text)| EnumEntry {
                value,
                text: text.to_string(),
            })
            .collect(),
        ..Default::default()
    }
}

fn demo_labels() -> BTreeMap<RegisterCell, String> {
    let sections: [(RegisterType, &[(u16, &str)]); 4] = [
        (
            RegisterType::Holding,
            &[
                (0, "model (ascii)"),
                (8, "fw version (bcd)"),
                (9, "serial (u32)"),
                (11, "unit id"),
                (12, "uptime (u32 s)"),
                (50, "set: voltage"),
                (51, "set: current"),
                (52, "set: ripple"),
                (53, "set: noise"),
                (54, "set: time scale"),
                (200, "vendor (ascii)"),
                (1000, "energy (u32 Wh)"),
                (1002, "on-time (u32 s)"),
                (1004, "write count"),
                (1005, "energy (m10k)"),
                (1010, "net energy (i64 Wh)"),
                (1020, "device id (u128)"),
                (1100, "status bits"),
                (1101, "alarm count"),
            ],
        ),
        (
            RegisterType::Input,
            &[
                (0, "voltage L1"),
                (1, "voltage L2"),
                (2, "voltage L3"),
                (3, "current L1"),
                (4, "current L2"),
                (5, "current L3"),
                (6, "frequency"),
                (7, "temperature"),
                (8, "active power (f32)"),
                (10, "power factor (f32)"),
                (12, "apparent (u32 VA)"),
                (14, "reactive (i32 var)"),
                (16, "energy (m10k)"),
                (20, "energy (f64 kWh)"),
                (24, "power (sunspec)"),
                (25, "voltage L1 (sunspec)"),
                (26, "power sf"),
                (27, "voltage sf"),
                (28, "CT secondary mA"),
                (29, "CT ratio"),
                (30, "seconds"),
                (31, "sawtooth"),
                (32, "square"),
                (33, "noise"),
                (34, "random walk"),
            ],
        ),
        (
            RegisterType::Coil,
            &[
                (0, "main breaker"),
                (1, "phase L1 enable"),
                (2, "phase L2 enable"),
                (3, "phase L3 enable"),
                (4, "maintenance bypass"),
                (5, "auto mode"),
            ],
        ),
        (
            RegisterType::Discrete,
            &[
                (0, "device ready"),
                (1, "grid present"),
                (2, "warning"),
                (3, "heartbeat"),
                (7, "noise enabled"),
                (8, "fault bit"),
            ],
        ),
    ];
    let failing: [(RegisterType, RangeInclusive<u16>, &str); 10] = [
        (RegisterType::Holding, 16..=19, "reserved (exc 02)"),
        (RegisterType::Holding, 1102..=1103, "diagnostics (exc 04)"),
        (RegisterType::Holding, 1104..=1105, "watchdog (timeout)"),
        (RegisterType::Holding, 1108..=1109, "vendor lock (exc 20)"),
        (RegisterType::Input, 38..=39, "reserved (exc 02)"),
        (RegisterType::Input, 64..=67, "faulted (exc 04)"),
        (RegisterType::Input, 68..=69, "stalled (timeout)"),
        (RegisterType::Input, 76..=77, "vendor lock (exc A5)"),
        (RegisterType::Coil, 6..=7, "reserved (exc 02)"),
        (RegisterType::Discrete, 4..=6, "reserved (exc 02)"),
    ];
    sections
        .into_iter()
        .flat_map(|(kind, entries)| {
            entries
                .iter()
                .map(move |&(address, text)| ((kind, address), text.to_string()))
        })
        .chain(failing.into_iter().flat_map(|(kind, range, text)| {
            range.map(move |address| ((kind, address), text.to_string()))
        }))
        .collect()
}

fn demo_rules() -> BTreeMap<RegisterCell, CustomRule> {
    let sections = [
        (
            RegisterType::Holding,
            vec![
                ascii(0, 8),
                scaled(50, CustomRepr::U16, 10.0, 1, " V"),
                scaled(51, CustomRepr::U16, 100.0, 2, " A"),
                switch(53, &[(0, "off"), (1, "on")]),
                plain(54, CustomRepr::U16, None, " %"),
                ascii(200, 16),
                scaled(1000, CustomRepr::U32, 1000.0, 2, " kWh"),
                plain(1010, CustomRepr::I64, None, " Wh"),
                plain(1020, CustomRepr::U128, None, ""),
                flags(1100, &[(0, "run"), (1, "grid"), (2, "warn"), (15, "beat")]),
            ],
        ),
        (
            RegisterType::Input,
            vec![
                scaled(0, CustomRepr::U16, 10.0, 1, " V"),
                scaled(1, CustomRepr::U16, 10.0, 1, " V"),
                scaled(2, CustomRepr::U16, 10.0, 1, " V"),
                scaled(3, CustomRepr::U16, 100.0, 2, " A"),
                scaled(4, CustomRepr::U16, 100.0, 2, " A"),
                scaled(5, CustomRepr::U16, 100.0, 2, " A"),
                scaled(6, CustomRepr::U16, 100.0, 2, " Hz"),
                scaled(7, CustomRepr::I16, 10.0, 1, " C"),
                plain(8, CustomRepr::F32, Some(2), " kW"),
                plain(10, CustomRepr::F32, Some(2), " pf"),
                plain(12, CustomRepr::U32, None, " VA"),
                plain(14, CustomRepr::I32, None, " var"),
                scaled_by(24, CustomRepr::I16, sunspec_sf(26), None, " W"),
                scaled_by(25, CustomRepr::U16, sunspec_sf(27), Some(1), " V"),
                CustomRule {
                    ops: vec![CustomOp {
                        op: OpKind::Div,
                        v: 1000.0,
                    }],
                    ..scaled_by(
                        28,
                        CustomRepr::U16,
                        CustomScale {
                            register: 29,
                            mode: ScaleMode::Mul,
                            ..Default::default()
                        },
                        Some(2),
                        " A",
                    )
                },
                switch(32, &[(0, "low"), (1, "high")]),
            ],
        ),
        (
            RegisterType::Coil,
            vec![
                switch(0, &[(0, "open"), (1, "closed")]),
                switch(4, &[(0, "normal"), (1, "bypass")]),
            ],
        ),
        (
            RegisterType::Discrete,
            vec![
                switch(0, &[(0, "no"), (1, "yes")]),
                switch(8, &[(0, "ok"), (1, "FAULT")]),
            ],
        ),
    ];
    sections
        .into_iter()
        .flat_map(|(kind, rules)| {
            rules
                .into_iter()
                .map(move |rule| ((kind, rule.address), rule))
        })
        .collect()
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
    pub fn demo() -> Self {
        Self {
            registers: Registers::from_views(&[], &demo_labels(), &demo_rules()),
            display: DisplayConfig {
                rule_continuation: true,
                ..DisplayConfig::default()
            },
            ..Self::default()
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

#[cfg(test)]
mod tests {
    use super::{AddressMode, ApiConfig, CONFIG_VERSION, Config, LibrariesConfig};
    use crate::state::LibrarySource;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn every_library_source_is_on_by_default_and_in_older_configs() {
        assert_eq!(LibrariesConfig::default().sources(), LibrarySource::ALL);
        let config: Config = serde_json::from_str(r#"{"name": "old"}"#).expect("config");
        assert_eq!(config.libraries, LibrariesConfig::default());
        let partial: Config =
            serde_json::from_str(r#"{"libraries": {"sunspec": false}}"#).expect("config");
        assert_eq!(
            partial.libraries.sources(),
            [LibrarySource::Mbmap, LibrarySource::Solarman]
        );
    }

    #[test]
    fn library_sources_toggle_one_at_a_time() {
        let mut libraries = LibrariesConfig::default();
        libraries.toggle(LibrarySource::Mbmap);
        assert!(!libraries.enabled(LibrarySource::Mbmap));
        assert!(libraries.enabled(LibrarySource::SunSpec));
        libraries.toggle(LibrarySource::Mbmap);
        assert_eq!(libraries, LibrariesConfig::default());
    }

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

    #[test]
    fn the_api_host_defaults_to_every_interface_and_accepts_any_ip() {
        let missing: ApiConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(missing.host, IpAddr::V4(Ipv4Addr::UNSPECIFIED));

        let local: ApiConfig = serde_json::from_str(r#"{"host":"127.0.0.1"}"#).unwrap();
        assert_eq!(local.host, IpAddr::V4(Ipv4Addr::LOCALHOST));

        let v6: ApiConfig = serde_json::from_str(r#"{"host":"::1"}"#).unwrap();
        assert!(v6.host.is_ipv6());

        assert!(serde_json::from_str::<ApiConfig>(r#"{"host":"localhost"}"#).is_err());
    }

    #[test]
    fn the_version_is_written_first_and_assumed_when_missing() {
        let json = serde_json::to_string(&Config::default()).unwrap();
        assert!(json.starts_with(&format!("{{\"version\":{CONFIG_VERSION},")));
        let loaded: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(loaded.version, CONFIG_VERSION);
    }
}
