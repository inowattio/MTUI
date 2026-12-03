use super::{Config, DisplayConfig, Registers};
use crate::custom::{
    BitEntry, CustomOp, CustomRepr, CustomRule, CustomScale, EnumEntry, OpKind, ScaleMode,
    ScaleRepr,
};
use crate::register::{RegisterCell, RegisterType};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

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
