use super::{App, BackgroundTask, ConnectTaskResult, ReconnectState};
#[cfg(not(target_arch = "wasm32"))]
use super::{ModbusProbe, ScanProgress, ScanRange, scan_subnet};
use crate::compat;
#[cfg(not(target_arch = "wasm32"))]
use crate::compat::TaskPoll;
use crate::config::Config;
use crate::constants::{DEFAULT_SCAN_PREFIX, message};
use crate::modbus::{Interface, ModbusDevice};
#[cfg(not(target_arch = "wasm32"))]
use crate::state::FoundHost;
use crate::state::{ConnectionStatus, DiscoveryParams, InterfaceKind, Popup, StatusMessage};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
fn local_ipv4() -> Option<std::net::Ipv4Addr> {
    match local_ip_address::local_ip().ok()? {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() => Some(ip),
        _ => None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn local_prefix_len(ip: std::net::Ipv4Addr) -> Option<u8> {
    if_addrs::get_if_addrs()
        .ok()?
        .into_iter()
        .find_map(|interface| match interface.addr {
            if_addrs::IfAddr::V4(v4) if v4.ip == ip => Some(v4.prefixlen),
            _ => None,
        })
}

#[cfg(not(target_arch = "wasm32"))]
fn subnet_defaults(configured_ip: Option<&str>) -> (String, u8) {
    let local = local_ipv4();
    let ip = match configured_ip {
        Some(ip) => ip.to_string(),
        None => local.map_or_else(
            || "127.0.0.1".to_string(),
            |ip| {
                let [a, b, c, _] = ip.octets();
                format!("{a}.{b}.{c}.")
            },
        ),
    };
    let prefix = local
        .and_then(|local_ip| {
            let prefix = local_prefix_len(local_ip)?;
            let here = ScanRange::parse(&local_ip.to_string(), prefix)?;
            (ScanRange::parse(&ip, prefix) == Some(here)).then_some(prefix)
        })
        .unwrap_or(DEFAULT_SCAN_PREFIX);
    (ip, prefix)
}

#[cfg(target_arch = "wasm32")]
fn subnet_defaults(configured_ip: Option<&str>) -> (String, u8) {
    (
        configured_ip.unwrap_or("127.0.0.1").to_string(),
        DEFAULT_SCAN_PREFIX,
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn available_ports() -> Vec<String> {
    tokio_serial::available_ports()
        .map_or_default(|ports| ports.into_iter().map(|p| p.port_name).collect())
}

impl App {
    pub fn discovery(&self) -> Option<&DiscoveryParams> {
        self.popup_as()
    }

    pub fn discovery_mut(&mut self) -> Option<&mut DiscoveryParams> {
        self.popup_as_mut()
    }

    pub(super) fn discovery_params(config: &Config) -> DiscoveryParams {
        let device = &config.device;
        let configured_ip = match &device.interface {
            Interface::Tcp(n) | Interface::RtuOverTcp(n) => Some(n.ip.as_str()),
            _ => None,
        };
        let (ip, scan_prefix) = subnet_defaults(configured_ip);
        let mut d = DiscoveryParams {
            ip,
            scan_prefix,
            unit_id: device.unit_id,
            connect_timeout_ms: device.connect_timeout_ms,
            command_timeout_ms: device.request_timeout_ms,
            between_commands_ms: device.request_gap_ms,
            word_order: device.word_order,
            ..Default::default()
        };
        match &device.interface {
            Interface::Serial(w) => {
                d.interface = InterfaceKind::Serial;
                d.baud_rate = w.baud_rate;
                d.data_bits = w.data_bits;
                d.parity = w.parity;
                d.stop_bits = w.stop_bits;
                d.framing = w.framing;
                d.custom_path = w.path.clone();
            }
            Interface::Tcp(n) => {
                d.interface = InterfaceKind::Tcp;
                d.net_port = n.port;
            }
            Interface::RtuOverTcp(n) => {
                d.interface = InterfaceKind::RtuOverTcp;
                d.net_port = n.port;
            }
            Interface::Mock => d.interface = InterfaceKind::Mock,
        }

        if !config.display.mock_device && d.interface == InterfaceKind::Mock {
            d.interface = InterfaceKind::Serial;
        }
        d
    }

    pub fn open_discovery(&mut self) {
        let mut params = Self::discovery_params(&self.config);
        (params.address, params.amount) = self.read_window();
        params.register_type = self.read().register_type;
        self.read_mut().popup = Some(Popup::Discovery(params));
        self.request_ports();
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) const fn request_ports(&self) {}

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn request_ports(&mut self) {
        if let Some(d) = self.discovery_mut() {
            d.ports_pending = true;
        }
        self.ports_task = Some(compat::spawn(async {
            tokio::task::spawn_blocking(available_ports)
                .await
                .unwrap_or_default()
        }));
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn poll_ports_task(&mut self) {
        let Some(handle) = self.ports_task.as_mut() else {
            return;
        };
        let ports = match handle.poll_result() {
            TaskPoll::Pending => return,
            TaskPoll::Finished(ports) => ports,
            TaskPoll::Gone => Vec::new(),
        };
        self.ports_task = None;
        if let Some(d) = self.discovery_mut() {
            d.set_ports(ports);
        }
    }

    pub fn discovery_connect(&mut self) {
        if !self.free_background_slot() {
            self.set_discovery_status(StatusMessage::info(message::DEVICE_BUSY));
            return;
        }
        let Some(device_config) = self.discovery().map(DiscoveryParams::device_config) else {
            return;
        };

        self.set_discovery_status(StatusMessage::warn(message::CONNECTING));

        let previous = self.take_device();
        self.background_task = Some(BackgroundTask::Connect(compat::spawn(async move {
            let result = ModbusDevice::replace(previous, &device_config)
                .await
                .map_err(|e| e.to_string());
            ConnectTaskResult {
                config: device_config,
                result,
            }
        })));
    }

    pub(super) fn apply_connect_result(&mut self, result: Option<ConnectTaskResult>) {
        let Some(ConnectTaskResult { config, result }) = result else {
            log::error!("Connect task stopped unexpectedly");
            self.set_discovery_status(StatusMessage::err(message::CONNECT_TASK_STOPPED));
            return;
        };
        match result {
            Ok(device) => {
                self.device = Some(device);
                self.sync_api_device();
                self.interpreter.set_word_order(config.word_order);
                self.config.device = config;
                self.sync_api_registers();
                self.refresh_writes_log_state();
                self.refresh_dirty();
                self.clear_read_accumulation();
                self.connection = ConnectionStatus::Unknown;
                self.logged_connection = ConnectionStatus::Unknown;
                self.reconnect = ReconnectState::default();
                let device = self.config.display_device();
                log::info!("Switched device | {device}");
                if self.discovery().is_some() {
                    self.close_popup();
                }
            }
            Err(e) => {
                log::error!("Connect failed | {e}");
                self.set_discovery_status(StatusMessage::err(format!("Connection failed: {e}")));
                if self.device.is_none() {
                    self.connection = ConnectionStatus::Error(e);
                    self.logged_connection = self.connection.clone();
                }
            }
        }
    }

    pub fn scan_progress(&self) -> Option<(usize, usize)> {
        self.network_scan
            .as_ref()
            .map(|s| (s.done.load(Ordering::Relaxed), s.total))
    }

    pub fn choose_port(&mut self, index: usize) {
        if let Some(d) = self.discovery_mut()
            && index < d.ports.len()
        {
            d.port_index = index as u16;
            d.custom_path.clear();
            d.status = None;
            d.focus_connect();
        }
    }

    pub fn use_found_ip(&mut self, index: usize) {
        if let Some(d) = self.discovery_mut()
            && let Some(ip) = d.found.get(index).map(|host| host.ip.clone())
        {
            d.ip = ip;
            d.status = None;
            d.focus_connect();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn cancel_network_scan(&mut self) {
        self.network_scan_task = None;
        self.network_scan = None;
    }

    #[cfg(target_arch = "wasm32")]
    pub fn cancel_network_scan(&mut self) {
        self.network_scan = None;
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn start_network_scan(&mut self) {
        if self.network_scan.is_some() {
            self.cancel_network_scan();
            self.set_discovery_status(StatusMessage::warn(message::SCAN_STOPPED));
            return;
        }
        let Some(d) = self.discovery() else {
            return;
        };
        if !d.interface.uses_tcp() {
            return;
        }
        let Some(range) = ScanRange::parse(&d.ip, d.scan_prefix) else {
            self.set_discovery_status(StatusMessage::err(message::SCAN_NEEDS_IPV4));
            return;
        };
        let port = d.net_port;
        let method = d.scan_method;
        let probe = ModbusProbe {
            device: d.device_config(),
            register_type: d.register_type,
            address: d.address,
            amount: d.amount,
        };
        let per_host = Duration::from_millis(d.connect_timeout_ms.clamp(100, 2_000));
        let total = range.host_count();
        let done = Arc::new(AtomicUsize::new(0));
        self.network_scan = Some(ScanProgress {
            done: done.clone(),
            total,
        });
        if let Some(d) = self.discovery_mut() {
            d.set_found(Vec::new());
            d.status = Some(StatusMessage::warn(format!(
                "Scanning {range} by {}...",
                method.label()
            )));
        }
        self.network_scan_task = Some(compat::spawn(scan_subnet(
            range, port, method, per_host, probe, done,
        )));
    }

    #[cfg(target_arch = "wasm32")]
    pub fn start_network_scan(&mut self) {
        self.set_discovery_status(StatusMessage::warn(message::SCAN_UNAVAILABLE_WEB));
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn poll_network_scan(&mut self) {
        let Some(handle) = self.network_scan_task.as_mut() else {
            return;
        };
        match handle.poll_result() {
            TaskPoll::Pending => {}
            TaskPoll::Finished(result) => self.finish_network_scan(result),
            TaskPoll::Gone => {
                self.finish_network_scan(Err("scan task stopped unexpectedly".to_string()));
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn finish_network_scan(&mut self, result: Result<Vec<FoundHost>, String>) {
        self.network_scan_task = None;
        self.network_scan = None;
        let found = match result {
            Ok(found) => found,
            Err(error) => {
                log::error!("Network scan failed | {error}");
                self.set_discovery_status(StatusMessage::err(format!("Scan failed: {error}")));
                return;
            }
        };
        let count = found.len();
        if let Some(d) = self.discovery_mut() {
            d.set_found(found);
            d.status = Some(if count == 0 {
                StatusMessage::warn(message::SCAN_FOUND_NOTHING)
            } else {
                StatusMessage::ok(format!("Found {count} device(s)"))
            });
        }
    }

    fn set_discovery_status(&mut self, msg: StatusMessage) {
        if let Some(d) = self.discovery_mut() {
            d.status = Some(msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::App;
    use crate::config::Config;
    use crate::modbus::{
        DataBits, Interface, InterfaceSerialParams, InterfaceTcpParams, Parity, SerialFraming,
        StopBits,
    };
    use crate::state::{
        DiscoveryColumn, DiscoveryField, DiscoveryParams, FoundHost, InterfaceKind,
    };
    use std::assert_matches;

    fn wired_with_ports(ports: &[&str]) -> DiscoveryParams {
        let mut d = DiscoveryParams {
            ports: ports.iter().map(ToString::to_string).collect(),
            ..DiscoveryParams::default()
        };
        d.set_interface(InterfaceKind::Serial);
        d
    }

    #[test]
    fn side_column_follows_the_interface() {
        use DiscoveryField::*;
        let mut d = DiscoveryParams::default();
        assert!(
            d.side_fields().is_empty(),
            "the mock has nothing to configure"
        );

        d.ports = vec!["/dev/ttyUSB0".to_string(), "/dev/ttyS0".to_string()];
        d.set_interface(InterfaceKind::Serial);
        assert_eq!(
            d.side_fields(),
            vec![
                Port(0),
                Port(1),
                CustomPath,
                Baud,
                DataBits,
                Parity,
                StopBits,
                Framing
            ]
        );

        d.set_found(vec![FoundHost::alive("10.0.0.5")]);
        d.set_interface(InterfaceKind::Tcp);
        assert_eq!(
            d.side_fields(),
            vec![Ip, NetPort, ScanMethod, ScanPrefix, ScanNetwork, Found(0)]
        );
    }

    #[test]
    fn tab_switches_columns_only_when_there_is_a_side() {
        let mut d = DiscoveryParams::default();
        d.toggle_column();
        assert_eq!(
            d.column,
            DiscoveryColumn::Common,
            "nothing to switch to on the mock"
        );

        let mut d = wired_with_ports(&["/dev/ttyUSB0"]);
        d.toggle_column();
        assert_eq!(d.column, DiscoveryColumn::Side);
        assert_eq!(d.current_field(), DiscoveryField::Port(0));
        d.move_cursor(true);
        assert_eq!(d.current_field(), DiscoveryField::CustomPath);
        d.move_cursor(true);
        assert_eq!(d.current_field(), DiscoveryField::Baud);
        d.move_cursor(false);
        d.move_cursor(false);
        d.move_cursor(false);
        assert_eq!(
            d.current_field(),
            DiscoveryField::Framing,
            "wraps within the column"
        );

        d.toggle_column();
        assert_eq!(d.current_field(), DiscoveryField::Interface);
        d.move_cursor(false);
        assert_eq!(
            d.current_field(),
            DiscoveryField::Connect,
            "wraps within the column"
        );
    }

    #[test]
    fn a_typed_path_wins_over_the_list() {
        let mut d = wired_with_ports(&["/dev/ttyUSB0", "/dev/ttyUSB1"]);
        d.port_index = 1;
        assert_eq!(d.serial_path().as_deref(), Some("/dev/ttyUSB1"));

        d.custom_path = "  /dev/ttyAMA0 ".to_string();
        assert!(d.custom_path_active());
        assert_eq!(d.serial_path().as_deref(), Some("/dev/ttyAMA0"));
        assert_matches!(
            d.device_config().interface,
            Interface::Serial(ref w) if w.path == "/dev/ttyAMA0" && w.baud_rate == 9600
        );

        d.custom_path = "   ".to_string();
        assert!(!d.custom_path_active(), "whitespace is not a path");
        assert_eq!(d.serial_path().as_deref(), Some("/dev/ttyUSB1"));
    }

    #[test]
    fn baud_steps_to_the_nearest_preset_and_wraps() {
        let mut d = DiscoveryParams::default();
        assert_eq!(d.baud_rate, 9600);
        d.cycle_baud(true);
        assert_eq!(d.baud_rate, 19200);
        d.cycle_baud(false);
        d.cycle_baud(false);
        assert_eq!(d.baud_rate, 4800);

        d.baud_rate = 250_000;
        assert!(!d.is_preset_baud());
        d.cycle_baud(true);
        assert_eq!(d.baud_rate, 460_800);
        d.baud_rate = 250_000;
        d.cycle_baud(false);
        assert_eq!(d.baud_rate, 230_400);

        d.baud_rate = 921_600;
        d.cycle_baud(true);
        assert_eq!(d.baud_rate, 1200, "wraps past the top");
        d.cycle_baud(false);
        assert_eq!(d.baud_rate, 921_600, "wraps past the bottom");

        d.baud_rate = 0;
        d.cycle_baud(true);
        assert_eq!(d.baud_rate, 1200);
    }

    #[test]
    fn a_typed_path_needs_no_enumerated_ports() {
        let mut d = wired_with_ports(&[]);
        assert_eq!(d.serial_path(), None);
        d.custom_path = "/dev/ttyAMA0".to_string();
        assert_eq!(d.serial_path().as_deref(), Some("/dev/ttyAMA0"));
    }

    #[test]
    fn an_unlisted_configured_path_shows_up_as_the_custom_path() {
        let mut config = Config::default();
        config.device.interface = Interface::Serial(InterfaceSerialParams {
            path: "/dev/serial/by-id/usb-not-enumerated-here".to_string(),
            baud_rate: 19200,
            data_bits: DataBits::Eight,
            parity: Parity::None,
            stop_bits: StopBits::One,
            framing: SerialFraming::Ascii,
        });
        let d = App::discovery_params(&config);
        assert_eq!(d.interface, InterfaceKind::Serial);
        assert_eq!(d.custom_path, "/dev/serial/by-id/usb-not-enumerated-here");
        assert_eq!(
            d.serial_path().as_deref(),
            Some("/dev/serial/by-id/usb-not-enumerated-here"),
            "the popup must not silently swap in a different port"
        );
        assert_eq!(d.baud_rate, 19200);
        assert_eq!(d.framing, SerialFraming::Ascii);
        assert_matches!(
            d.device_config().interface,
            Interface::Serial(ref w) if w.framing == SerialFraming::Ascii
        );
    }

    #[test]
    fn rtu_over_tcp_shares_the_network_side_and_maps_to_its_own_interface() {
        let mut d = DiscoveryParams {
            ip: "10.0.0.9".to_string(),
            net_port: 8899,
            ..DiscoveryParams::default()
        };
        d.set_interface(InterfaceKind::RtuOverTcp);
        assert_eq!(
            d.side_fields(),
            vec![
                DiscoveryField::Ip,
                DiscoveryField::NetPort,
                DiscoveryField::ScanMethod,
                DiscoveryField::ScanPrefix,
                DiscoveryField::ScanNetwork
            ]
        );
        assert_matches!(
            d.device_config().interface,
            Interface::RtuOverTcp(ref n) if n.ip == "10.0.0.9" && n.port == 8899
        );

        let mut config = Config::default();
        config.device.interface = Interface::RtuOverTcp(InterfaceTcpParams {
            ip: "10.0.0.9".to_string(),
            port: 8899,
        });
        let d = App::discovery_params(&config);
        assert_eq!(d.interface, InterfaceKind::RtuOverTcp);
        assert_eq!(d.ip, "10.0.0.9");
        assert_eq!(d.net_port, 8899);
    }

    #[test]
    fn leaving_for_the_mock_drops_back_to_the_common_column() {
        let mut d = wired_with_ports(&["/dev/ttyUSB0"]);
        d.toggle_column();
        d.set_interface(InterfaceKind::Mock);
        assert_eq!(d.column, DiscoveryColumn::Common);
        assert_eq!(d.current_field(), DiscoveryField::Interface);
    }

    #[test]
    fn a_modbus_scan_adds_the_representation_toggle() {
        use DiscoveryField::*;
        let mut d = DiscoveryParams::default();
        d.set_interface(InterfaceKind::Tcp);
        d.set_found(vec![FoundHost::alive("10.0.0.1")]);
        d.scan_method = crate::state::ScanMethod::Port;
        d.cycle_scan_method(true);
        assert_eq!(d.scan_method, crate::state::ScanMethod::Modbus);
        assert_eq!(
            d.side_fields(),
            vec![
                Ip,
                NetPort,
                ScanMethod,
                ScanPrefix,
                ScanRepr,
                ScanNetwork,
                Found(0)
            ]
        );

        d.toggle_column();
        d.side_selected = 6;
        assert_eq!(d.current_field(), Found(0));
        d.cycle_scan_method(true);
        assert_eq!(d.scan_method, crate::state::ScanMethod::Ping);
        assert_eq!(d.current_field(), Found(0), "the cursor stays in range");
    }

    #[test]
    fn a_shrinking_list_keeps_the_cursor_in_range() {
        let mut d = DiscoveryParams::default();
        d.set_interface(InterfaceKind::Tcp);
        d.set_found(vec![
            FoundHost::alive("10.0.0.1"),
            FoundHost::alive("10.0.0.2"),
        ]);
        d.toggle_column();
        d.side_selected = 6; // Found(1)
        assert_eq!(d.current_field(), DiscoveryField::Found(1));
        d.set_found(Vec::new());
        assert_eq!(d.current_field(), DiscoveryField::ScanNetwork);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn closing_the_popup_or_pressing_scan_again_stops_a_running_scan() {
        use crate::app::ScanProgress;
        use crate::constants::message;
        use std::sync::Arc;
        use std::sync::atomic::AtomicUsize;

        let running = || ScanProgress {
            done: Arc::new(AtomicUsize::new(0)),
            total: 254,
        };

        let mut app = App::boot(Config::default(), String::new()).await;
        app.open_discovery();
        app.discovery_mut()
            .unwrap()
            .set_interface(InterfaceKind::Tcp);
        app.network_scan = Some(running());
        app.start_network_scan();
        assert!(app.scan_progress().is_none());
        assert_eq!(
            app.discovery()
                .unwrap()
                .status
                .as_ref()
                .map(|s| s.text.as_str()),
            Some(message::SCAN_STOPPED)
        );

        app.network_scan = Some(running());
        app.close_popup();
        assert!(app.scan_progress().is_none());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn using_a_port_row_picks_it_and_lands_on_connect() {
        let mut app = App::boot(Config::default(), String::new()).await;
        app.open_discovery();
        *app.discovery_mut().unwrap() = wired_with_ports(&["/dev/ttyUSB0", "/dev/ttyUSB1"]);

        app.discovery_mut().unwrap().custom_path = "/dev/ttyAMA0".to_string();
        app.choose_port(1);

        let d = app.discovery().unwrap();
        assert_eq!(d.port_index, 1);
        assert!(
            d.custom_path.is_empty(),
            "picking a port supersedes the typed path"
        );
        assert_eq!(d.serial_path().as_deref(), Some("/dev/ttyUSB1"));
        assert_eq!(d.current_field(), DiscoveryField::Connect);

        app.choose_port(7);
        assert_eq!(
            app.discovery().unwrap().port_index,
            1,
            "out of range is ignored"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn using_a_found_address_fills_the_ip_and_lands_on_connect() {
        let mut app = App::boot(Config::default(), String::new()).await;
        app.open_discovery();
        {
            let d = app.discovery_mut().unwrap();
            d.set_interface(InterfaceKind::Tcp);
            d.set_found(vec![FoundHost::alive("10.0.0.5")]);
        }

        app.use_found_ip(0);

        let d = app.discovery().unwrap();
        assert_eq!(d.ip, "10.0.0.5");
        assert_eq!(d.current_field(), DiscoveryField::Connect);
    }

    #[test]
    fn configured_network_address_is_shown_as_is() {
        let mut config = Config::default();
        config.device.interface = Interface::Tcp(InterfaceTcpParams {
            ip: "10.1.2.3".to_string(),
            port: 1502,
        });
        let d = App::discovery_params(&config);
        assert_eq!(d.interface, InterfaceKind::Tcp);
        assert_eq!(d.ip, "10.1.2.3");
        assert_eq!(d.net_port, 1502);
    }

    #[test]
    fn arriving_ports_select_the_configured_path_and_keep_the_cursor() {
        let mut d = DiscoveryParams {
            custom_path: "/dev/ttyUSB1".to_string(),
            ports_pending: true,
            ..DiscoveryParams::default()
        };
        d.set_interface(InterfaceKind::Serial);
        d.toggle_column();
        d.move_cursor(true);
        assert_eq!(d.current_field(), DiscoveryField::Baud);

        d.set_ports(vec!["/dev/ttyUSB0".to_string(), "/dev/ttyUSB1".to_string()]);
        assert!(!d.ports_pending);
        assert_eq!(d.port_index, 1);
        assert!(!d.custom_path_active());
        assert_eq!(d.serial_path().as_deref(), Some("/dev/ttyUSB1"));
        assert_eq!(d.current_field(), DiscoveryField::Baud);
    }

    #[test]
    fn arriving_ports_leave_an_unlisted_custom_path_alone() {
        let mut d = DiscoveryParams {
            custom_path: "/dev/serial/by-id/x".to_string(),
            ..DiscoveryParams::default()
        };
        d.set_interface(InterfaceKind::Serial);
        d.set_ports(vec!["/dev/ttyUSB0".to_string()]);
        assert_eq!(d.ports.len(), 1);
        assert_eq!(d.serial_path().as_deref(), Some("/dev/serial/by-id/x"));
    }

    #[test]
    fn other_interfaces_prefill_a_subnet_or_loopback() {
        let d = App::discovery_params(&Config::default());
        assert!(
            d.ip == "127.0.0.1" || d.ip.ends_with('.'),
            "unexpected prefill: {}",
            d.ip
        );
        assert!(
            crate::constants::SCAN_PREFIX_RANGE.contains(&d.scan_prefix),
            "unexpected prefix: {}",
            d.scan_prefix
        );
    }

    #[test]
    fn the_scan_prefix_steps_within_its_range() {
        let mut d = DiscoveryParams::default();
        d.step_scan_prefix(true);
        assert_eq!(d.scan_prefix, 25);
        d.scan_prefix = 30;
        d.step_scan_prefix(true);
        assert_eq!(d.scan_prefix, 30);
        d.scan_prefix = 16;
        d.step_scan_prefix(false);
        assert_eq!(d.scan_prefix, 16);
    }
}
