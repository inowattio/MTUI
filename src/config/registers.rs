use crate::custom::CustomRule;
use crate::register::{RegisterCell, RegisterType};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
