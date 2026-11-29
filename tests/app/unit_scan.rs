use crate::common::settle_until;
use mtui::app::App;
use mtui::config::Config;
use mtui::register::RegisterType;
use mtui::state::{ScanState, UnitField, UnitParams};

async fn drive_scan(app: &mut App) {
    settle_until(
        app,
        |app| app.popup_as::<UnitParams>().is_none_or(|p| !p.active()),
        "scan",
    )
    .await;
}

async fn unit_popup() -> App {
    let mut app = App::boot(Config::default(), String::new()).await;
    app.open_unit();
    app
}

#[tokio::test]
async fn scan_lists_responding_units() {
    let mut app = unit_popup().await;
    {
        let p = app.popup_as_mut::<UnitParams>().unwrap();
        p.from = 1;
        p.to = 3;
    }
    app.unit_scan_action();
    drive_scan(&mut app).await;

    let p = app.popup_as::<UnitParams>().unwrap();
    assert_eq!(p.scan, ScanState::Done);
    assert_eq!(p.status, None, "progress is not a status message");
    let ids: Vec<u8> = p.hits.iter().map(|h| h.unit_id).collect();
    assert_eq!(ids, vec![1, 2, 3]);
    assert!(p.hits.iter().all(|h| h.result.is_ok()));
}

#[tokio::test]
async fn scan_stops_at_first_hit() {
    let mut app = unit_popup().await;
    {
        let p = app.popup_as_mut::<UnitParams>().unwrap();
        p.from = 2;
        p.to = 247;
        p.stop_at_first = true;
    }
    app.unit_scan_action();
    drive_scan(&mut app).await;

    let p = app.popup_as::<UnitParams>().unwrap();
    assert_eq!(p.scan, ScanState::Done);
    let ids: Vec<u8> = p.hits.iter().map(|h| h.unit_id).collect();
    assert_eq!(ids, vec![2]);
}

#[tokio::test]
async fn selecting_a_hit_applies_that_unit_id() {
    let mut app = unit_popup().await;
    {
        let p = app.popup_as_mut::<UnitParams>().unwrap();
        p.from = 4;
        p.to = 5;
    }
    app.unit_scan_action();
    drive_scan(&mut app).await;

    let p = app.popup_as::<UnitParams>().unwrap();
    let hit_index = p
        .fields()
        .iter()
        .position(|f| *f == UnitField::Hit(1))
        .unwrap();
    for _ in 0..hit_index {
        app.unit_move(true);
    }
    assert_eq!(
        app.popup_as::<UnitParams>().unwrap().current_field(),
        UnitField::Hit(1)
    );

    app.commit_unit_hit(1);
    assert_eq!(app.config.device.unit_id, 5);
    let p = app.popup_as::<UnitParams>().expect("the popup stays open");
    assert_eq!(p.id, 5, "the Unit id field follows the pick");
    assert_eq!(p.status, None, "the list marker is the only confirmation");
}

#[tokio::test]
async fn the_last_scan_is_remembered_until_the_device_changes() {
    use mtui::modbus::{Interface, InterfaceTcpParams};
    let mut app = unit_popup().await;
    {
        let p = app.popup_as_mut::<UnitParams>().unwrap();
        p.from = 2;
        p.to = 4;
    }
    app.unit_scan_action();
    drive_scan(&mut app).await;
    app.close_popup();
    assert!(app.popup_as::<UnitParams>().is_none());

    app.config.device.unit_id = 3;
    app.open_unit();
    let p = app.popup_as::<UnitParams>().unwrap();
    assert_eq!(p.scan, ScanState::Done);
    assert_eq!((p.from, p.to), (2, 4));
    let ids: Vec<u8> = p.hits.iter().map(|h| h.unit_id).collect();
    assert_eq!(ids, vec![2, 3, 4]);
    assert_eq!(p.id, 3, "the id field follows the config");

    app.commit_unit();
    assert!(app.popup_as::<UnitParams>().is_none());
    app.open_unit();
    assert_eq!(
        app.popup_as::<UnitParams>().unwrap().hits.len(),
        3,
        "setting the id keeps the session"
    );

    app.close_popup();
    app.config.device.interface = Interface::Tcp(InterfaceTcpParams {
        ip: "10.0.0.1".into(),
        port: 502,
    });
    app.open_unit();
    let p = app.popup_as::<UnitParams>().unwrap();
    assert_eq!(p.scan, ScanState::Idle, "another device starts fresh");
    assert!(p.hits.is_empty());
    assert_eq!((p.from, p.to), (1, 247));
}

#[tokio::test]
async fn an_exception_entry_sets_the_unit_id_too() {
    let mut app = unit_popup().await;
    {
        let p = app.popup_as_mut::<UnitParams>().unwrap();
        p.register_type = RegisterType::Input;
        p.address = 38;
        p.amount = 1;
        p.from = 7;
        p.to = 7;
    }
    app.unit_scan_action();
    drive_scan(&mut app).await;

    let p = app.popup_as::<UnitParams>().unwrap();
    assert_eq!(p.hits.len(), 1);
    assert!(p.hits[0].result.is_err());

    app.commit_unit_hit(0);
    assert_eq!(app.config.device.unit_id, 7);
    assert_eq!(app.popup_as::<UnitParams>().unwrap().id, 7);
}
