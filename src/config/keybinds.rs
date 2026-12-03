use crate::input::KeyCode;
use serde::{Deserialize, Serialize};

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
    Dismiss => dismiss : "Dismiss messages" = DISMISS,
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
