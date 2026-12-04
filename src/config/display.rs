use serde::{Deserialize, Serialize};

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
    pub warning_lifetime_ms: u64,
    pub error_lifetime_ms: u64,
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
            warning_lifetime_ms: 5000,
            error_lifetime_ms: 0,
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
