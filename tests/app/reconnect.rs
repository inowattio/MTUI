use crate::common::settle_until;
use mtui::app::App;
use mtui::config::Config;
use mtui::modbus::{
    DataBits, DeviceConfig, Interface, InterfaceSerialParams, InterfaceTcpParams, ModbusDevice,
    Parity, SerialFraming, StopBits,
};
use mtui::register::RegisterType;
use mtui::state::ConnectionStatus;
use std::assert_matches;

fn missing_serial_port() -> Interface {
    Interface::Serial(InterfaceSerialParams {
        path: "/nonexistent/mtui-test-port".to_string(),
        baud_rate: 9600,
        data_bits: DataBits::Eight,
        parity: Parity::None,
        stop_bits: StopBits::One,
        framing: SerialFraming::Rtu,
    })
}

async fn settle(app: &mut App) {
    settle_until(app, |app| !app.has_background_task(), "background task").await;
}

async fn app_with_silent_device() -> App {
    let mut app = App::boot(Config::default(), String::new()).await;
    let silent = ModbusDevice::new(&DeviceConfig {
        unit_id: 200,
        request_timeout_ms: 50,
        ..DeviceConfig::default()
    })
    .await
    .unwrap();
    app.device = Some(silent);
    app.config.device.interface = missing_serial_port();
    app
}

#[tokio::test]
async fn a_silent_device_counts_as_a_lost_link_by_default() {
    let mut app = app_with_silent_device().await;
    assert!(app.config.reconnect_on_timeout);

    app.refresh();
    settle(&mut app).await;

    assert_matches!(app.connection, ConnectionStatus::Error(_));
    assert!(app.link_lost());
}

#[tokio::test]
async fn timeouts_are_left_alone_when_the_setting_is_off() {
    let mut app = app_with_silent_device().await;
    app.config.reconnect_on_timeout = false;

    app.refresh();
    settle(&mut app).await;
    assert_matches!(app.connection, ConnectionStatus::Error(_));
    assert!(!app.link_lost());

    app.tick();
    assert!(
        !app.has_background_task(),
        "a timeout must not reconnect with the setting off"
    );
}

#[tokio::test]
async fn a_dropped_connection_is_a_lost_link_even_with_the_setting_off() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            drop(stream);
        }
    });
    let config = DeviceConfig {
        interface: Interface::Tcp(InterfaceTcpParams {
            ip: "127.0.0.1".to_string(),
            port,
        }),
        connect_timeout_ms: 500,
        request_timeout_ms: 500,
        ..DeviceConfig::default()
    };
    let mut app = App::boot(Config::default(), String::new()).await;
    app.device = Some(ModbusDevice::new(&config).await.expect("connect"));
    app.config.device = config;
    app.config.reconnect_on_timeout = false;

    app.refresh();
    settle(&mut app).await;

    assert_matches!(app.connection, ConnectionStatus::Error(_));
    assert!(app.link_lost());
}

#[tokio::test]
async fn a_device_answering_with_an_exception_is_not_reconnected() {
    let mut app = App::boot(Config::default(), String::new()).await;
    app.config.device.interface = missing_serial_port();
    app.read_mut().register_type = RegisterType::Holding;
    app.read_mut().position = 600;

    app.refresh();
    settle(&mut app).await;
    assert_matches!(app.connection, ConnectionStatus::Error(_));
    assert!(!app.link_lost());

    app.tick();
    assert!(
        !app.has_background_task(),
        "an exception must not trigger a reconnect"
    );
}
