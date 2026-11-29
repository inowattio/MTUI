use super::{ApiBindState, App, RegisterMap};
#[cfg(not(target_arch = "wasm32"))]
use crate::api::ApiState;
use crate::modbus::ModbusDevice;
use crate::state::StatusMessage;
use std::net::IpAddr;
#[cfg(not(target_arch = "wasm32"))]
use std::net::SocketAddr;
use std::sync::atomic::Ordering;

impl App {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn api_handles(&self) -> ApiState {
        ApiState {
            device: self.api_device.clone(),
            bound: self.api_bound_port.clone(),
            writes_log: self.writes_log_handle(),
            read_only: self.api_read_only.clone(),
            allow_unit_id: self.api_allow_unit_id.clone(),
            allow_raw: self.api_allow_raw.clone(),
            allow_mcp: self.api_allow_mcp.clone(),
            registers: self.api_registers.clone(),
            status: self.api_status.clone(),
            bind: self.api_bind.clone(),
            stats: self.stats.clone(),
        }
    }

    pub fn api_bind_state(&self) -> ApiBindState {
        ApiBindState::from_code(self.api_bind.load(Ordering::Relaxed))
    }

    pub(super) fn sync_api_read_only(&self) {
        self.api_read_only
            .store(self.config.read_only, Ordering::Relaxed);
    }

    pub(super) fn sync_api_allow_unit_id(&self) {
        self.api_allow_unit_id
            .store(self.config.api.unit_id_override, Ordering::Relaxed);
    }

    pub(super) fn sync_api_allow_raw(&self) {
        self.api_allow_raw
            .store(self.config.api.raw_function, Ordering::Relaxed);
    }

    pub(super) fn sync_api_allow_mcp(&self) {
        self.api_allow_mcp
            .store(self.config.api.mcp, Ordering::Relaxed);
    }

    pub(super) fn sync_api_registers(&self) {
        if let Ok(mut map) = self.api_registers.lock() {
            *map = RegisterMap {
                labels: self.labels.clone(),
                rules: self.custom_rules.clone(),
                word_order: self.config.device.word_order,
            };
        }
    }

    pub(super) fn sync_api_status(&self) {
        if self.headless {
            return;
        }
        self.api_status
            .store(self.connection.code(), Ordering::Relaxed);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub const fn api_server_addr(&self) -> Option<SocketAddr> {
        self.api_server_addr
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn reconcile_api_server(&mut self) {
        let desired = self.config.api.desired_addr();
        if desired == self.api_server_addr {
            return;
        }

        if let Some(handle) = self.api_server.take() {
            handle.abort();
            log::info!("API server stopped");
        }
        self.api_bound_port.store(0, Ordering::Relaxed);
        self.api_bind
            .store(ApiBindState::Pending.code(), Ordering::Relaxed);
        self.api_server_addr = desired;

        if let Some(addr) = desired {
            self.api_server = Some(tokio::spawn(crate::api::serve(addr, self.api_handles())));
        }
    }

    pub fn apply_api_port(&mut self) {
        let Some(port) = self.settings_mut().and_then(|s| s.api_port_draft.take()) else {
            return;
        };
        self.config.api.port = port;
        self.refresh_dirty();
        #[cfg(not(target_arch = "wasm32"))]
        self.reconcile_api_server();
    }

    pub(super) fn edit_api_host_draft(&mut self, edit: impl FnOnce(&mut String)) {
        let host = self.config.api.host.to_string();
        if let Some(s) = self.settings_mut() {
            edit(s.api_host_draft.get_or_insert(host));
        }
    }

    pub fn apply_api_host(&mut self) {
        let Some(draft) = self.settings_mut().and_then(|s| s.api_host_draft.take()) else {
            return;
        };
        let Ok(host) = draft.parse::<IpAddr>() else {
            self.set_settings_status(StatusMessage::warn(format!("{draft} is not an IP address")));
            if let Some(s) = self.settings_mut() {
                s.api_host_draft = Some(draft);
            }
            return;
        };
        self.config.api.host = host;
        self.refresh_dirty();
        #[cfg(not(target_arch = "wasm32"))]
        self.reconcile_api_server();
    }

    pub fn api_bound_port(&self) -> Option<u16> {
        match self.api_bound_port.load(Ordering::Relaxed) {
            0 => None,
            port => Some(port),
        }
    }

    pub(super) fn sync_api_device(&self) {
        if let Ok(mut slot) = self.api_device.lock() {
            *slot = self.device.clone();
        }
    }

    pub(super) fn take_device(&mut self) -> Option<ModbusDevice> {
        let previous = self.device.take();
        self.sync_api_device();
        previous
    }
}
