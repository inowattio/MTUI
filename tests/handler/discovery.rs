use crate::common::{app, screen};
use mtui::app::App;
use mtui::handler::{handle_key_events, handle_paste};
use mtui::input::{KeyCode, KeyEvent};
use mtui::modbus::{Interface, SerialFraming};
use mtui::state::{DiscoveryField, DiscoveryParams, InterfaceKind, PopupKind};

#[tokio::test]
async fn the_custom_serial_path_is_typed_and_pasted() {
    let mut app = app().await;
    app.open_discovery();
    {
        let d = app.discovery_mut().unwrap();
        *d = DiscoveryParams {
            ports: vec!["/dev/ttyUSB0".to_string()],
            ..DiscoveryParams::default()
        };
        d.set_interface(InterfaceKind::Serial);
        d.toggle_column();
        d.move_cursor(true);
    }
    assert_eq!(
        app.discovery().unwrap().current_field(),
        DiscoveryField::CustomPath
    );

    for c in "/dev/ttyAMA0".chars() {
        handle_key_events(KeyEvent::new(KeyCode::Char(c)), &mut app);
    }
    handle_key_events(KeyEvent::new(KeyCode::Backspace), &mut app);
    handle_paste("1\n".to_string(), &mut app);

    let d = app.discovery().unwrap();
    assert_eq!(d.custom_path, "/dev/ttyAMA1");
    assert_eq!(d.serial_path().as_deref(), Some("/dev/ttyAMA1"));
    assert_eq!(app.popup_kind(), Some(PopupKind::Discovery), "still open");
}

#[tokio::test]
async fn the_baud_rate_is_typed_or_stepped() {
    let mut app = app().await;
    app.open_discovery();
    {
        let d = app.discovery_mut().unwrap();

        *d = DiscoveryParams::default();
        d.set_interface(InterfaceKind::Serial);
        d.toggle_column();
        d.move_cursor(true);
    }
    assert_eq!(
        app.discovery().unwrap().current_field(),
        DiscoveryField::Baud
    );

    for _ in 0..4 {
        handle_key_events(KeyEvent::new(KeyCode::Backspace), &mut app);
    }
    assert_eq!(app.discovery().unwrap().baud_rate, 0, "9600 erased");
    for c in "250000".chars() {
        handle_key_events(KeyEvent::new(KeyCode::Char(c)), &mut app);
    }
    assert_eq!(app.discovery().unwrap().baud_rate, 250_000);

    handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
    assert_eq!(
        app.discovery().unwrap().baud_rate,
        460_800,
        "next preset above"
    );
    handle_key_events(KeyEvent::new(KeyCode::Left), &mut app);
    handle_key_events(KeyEvent::new(KeyCode::Left), &mut app);
    assert_eq!(app.discovery().unwrap().baud_rate, 115_200);
}

#[tokio::test]
async fn the_serial_framing_is_stepped_between_rtu_and_ascii() {
    let mut app = app().await;
    app.open_discovery();
    {
        let d = app.discovery_mut().unwrap();

        *d = DiscoveryParams::default();
        d.set_interface(InterfaceKind::Serial);
        d.toggle_column();
        d.move_cursor(false);
    }
    let framing = |app: &App| app.discovery().unwrap().framing;
    assert_eq!(
        app.discovery().unwrap().current_field(),
        DiscoveryField::Framing,
        "the last serial row"
    );
    assert_eq!(framing(&app), SerialFraming::Rtu);
    assert!(screen(&mut app).contains("Framing    < RTU >"));

    handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
    assert_eq!(framing(&app), SerialFraming::Ascii);
    assert!(screen(&mut app).contains("Framing    < ASCII >"));
    handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
    assert_eq!(framing(&app), SerialFraming::Rtu, "wraps around");
    handle_key_events(KeyEvent::new(KeyCode::Left), &mut app);
    assert_eq!(framing(&app), SerialFraming::Ascii);

    handle_key_events(KeyEvent::new(KeyCode::Char('x')), &mut app);
    handle_key_events(KeyEvent::new(KeyCode::Backspace), &mut app);
    assert_eq!(
        framing(&app),
        SerialFraming::Ascii,
        "typing leaves it alone"
    );
    assert_eq!(app.popup_kind(), Some(PopupKind::Discovery), "still open");

    let d = app.discovery_mut().unwrap();
    d.data_bits = mtui::modbus::DataBits::Seven;
    assert!(matches!(
        d.device_config().interface,
        Interface::Serial(ref w)
            if w.framing == SerialFraming::Ascii && w.data_bits == mtui::modbus::DataBits::Seven
    ));
    d.set_interface(InterfaceKind::Tcp);
    assert!(matches!(d.device_config().interface, Interface::Tcp(_)));
}

#[tokio::test]
async fn the_interface_cycle_includes_rtu_over_tcp() {
    let mut app = app().await;
    app.open_discovery();
    let kind = |app: &App| app.discovery().unwrap().interface;
    assert_eq!(kind(&app), InterfaceKind::Mock);
    for expected in [
        InterfaceKind::Serial,
        InterfaceKind::Tcp,
        InterfaceKind::RtuOverTcp,
        InterfaceKind::Mock,
    ] {
        handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
        assert_eq!(kind(&app), expected);
    }

    app.config.display.mock_device = false;
    app.discovery_mut()
        .unwrap()
        .set_interface(InterfaceKind::Serial);
    for expected in [
        InterfaceKind::Tcp,
        InterfaceKind::RtuOverTcp,
        InterfaceKind::Serial,
    ] {
        handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
        assert_eq!(kind(&app), expected);
    }
}
