use crate::register::RegisterType;
use crate::state::ReadPanel;
use serde::{Deserialize, Serialize};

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
