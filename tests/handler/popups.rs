use crate::common::{app, screen, settle_until};
use mtui::app::{App, StatTarget};
use mtui::handler::handle_key_events;
use mtui::input::{KeyCode, KeyEvent};
use mtui::register::RegisterType;
use mtui::state::{PopupKind, SettingsCategory, SettingsFocus, StatsTab, UnitField, UnitParams};

#[tokio::test]
async fn an_empty_search_cannot_trap_the_cursor_in_the_fields_pane() {
    let mut app = app().await;
    app.open_settings();
    app.settings_mut().unwrap().category = SettingsCategory::ALL.len() as u16 - 1;

    handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
    assert_eq!(app.settings().unwrap().focus, SettingsFocus::Categories);
    handle_key_events(KeyEvent::new(KeyCode::Enter), &mut app);
    assert_eq!(app.settings().unwrap().focus, SettingsFocus::Categories);

    {
        let s = app.settings_mut().unwrap();
        s.focus = SettingsFocus::Fields;
    }
    handle_key_events(KeyEvent::new(KeyCode::Esc), &mut app);
    assert_eq!(app.settings().unwrap().focus, SettingsFocus::Categories);
}

#[tokio::test]
async fn order_keys_reorder_columns_instead_of_typing() {
    let mut app = app().await;
    app.open_columns();
    let first = app.interpreter.ordered_columns()[0];

    handle_key_events(KeyEvent::new(KeyCode::Char('.')), &mut app);

    assert_eq!(app.interpreter.ordered_columns()[1], first, "moved right");
    assert!(app.dirty, "the order is part of the config");
    assert_eq!(
        app.popup_as::<mtui::state::ColumnsParams>()
            .map(|p| p.query.as_str()),
        Some(""),
        "the order key is not typed into the search"
    );

    handle_key_events(KeyEvent::new(KeyCode::Char(',')), &mut app);
    assert_eq!(app.interpreter.ordered_columns()[0], first, "and back");
}

#[tokio::test]
async fn the_stats_popup_clears_the_counters_in_place() {
    let mut app = app().await;
    app.stats()
        .reads
        .record_ok(std::time::Duration::from_millis(5));
    app.open_stats();
    assert_eq!(app.popup_kind(), Some(PopupKind::Stats));

    handle_key_events(KeyEvent::new(app.config.keybinds.clear_session), &mut app);
    assert_eq!(app.stats().reads.ok, 0);
    assert_eq!(app.stats().reads.latency(), None);
    assert_eq!(
        app.popup_kind(),
        Some(PopupKind::Stats),
        "the popup stays open to show the reset"
    );
}

#[tokio::test]
async fn the_stats_popup_cycles_its_tabs_with_the_panel_key() {
    let mut app = app().await;
    let panel = app.config.keybinds.panel;
    app.open_stats();
    assert_eq!(app.popup_as::<StatsTab>(), Some(&StatsTab::All));

    handle_key_events(KeyEvent::new(panel), &mut app);
    assert_eq!(app.popup_as::<StatsTab>(), Some(&StatsTab::Reads));

    handle_key_events(KeyEvent::new(panel), &mut app);
    handle_key_events(KeyEvent::new(panel), &mut app);
    assert_eq!(app.popup_as::<StatsTab>(), Some(&StatsTab::Others));

    handle_key_events(KeyEvent::new(panel), &mut app);
    assert_eq!(
        app.popup_as::<StatsTab>(),
        Some(&StatsTab::All),
        "wraps around"
    );

    handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
    assert_eq!(
        app.popup_as::<StatsTab>(),
        Some(&StatsTab::All),
        "arrows no longer switch tabs"
    );
}

#[tokio::test]
async fn the_stats_popup_names_where_the_last_error_happened() {
    let mut app = app().await;
    app.stats().writes.record_error(
        "Illegal data address",
        Some(StatTarget::Write(RegisterType::Holding, 16, 2)),
    );
    app.open_stats();

    app.stats()
        .reads
        .record_ok(std::time::Duration::from_micros(850));
    app.stats()
        .reads
        .record_ok(std::time::Duration::from_micros(1150));

    let all = screen(&mut app);
    assert!(all.contains("Latency  0.85 / 1.00 / 1.15 ms"), "{all}");
    assert!(all.contains("Illegal data address"), "{all}");
    assert!(all.contains("Holding 16-17 (write)"), "{all}");

    let panel = app.config.keybinds.panel;
    for _ in 0..3 {
        handle_key_events(KeyEvent::new(panel), &mut app);
    }
    let others = screen(&mut app);
    assert!(!others.contains("Illegal data address"), "{others}");
}

#[tokio::test]
async fn the_unit_popup_toggles_ascii_hit_data() {
    let mut app = app().await;
    app.open_unit();
    let kb = app.config.keybinds;
    let index = UnitParams::default()
        .fields()
        .iter()
        .position(|&f| f == UnitField::Repr)
        .unwrap();
    for _ in 0..index {
        handle_key_events(KeyEvent::new(KeyCode::Down), &mut app);
    }
    fn unit(app: &App) -> &UnitParams {
        app.popup_as().unwrap()
    }
    assert_eq!(unit(&app).current_field(), UnitField::Repr);

    handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
    assert!(unit(&app).ascii, "arrows switch to ASCII");
    handle_key_events(KeyEvent::new(KeyCode::Enter), &mut app);
    assert!(!unit(&app).ascii, "enter switches back");
    assert!(
        !unit(&app).active(),
        "enter on this field never starts a scan"
    );

    handle_key_events(KeyEvent::new(KeyCode::Down), &mut app);
    assert_eq!(unit(&app).current_field(), UnitField::Exceptions);
    assert!(unit(&app).show_exceptions, "listed by default");
    handle_key_events(KeyEvent::new(kb.pause), &mut app);
    assert!(!unit(&app).show_exceptions, "space hides them");
    handle_key_events(KeyEvent::new(KeyCode::Left), &mut app);
    assert!(unit(&app).show_exceptions);
    assert!(!unit(&app).active());
}

#[tokio::test]
async fn hiding_exceptions_applies_to_the_list_at_once() {
    use mtui::register::RegisterType;
    let mut app = app().await;
    app.open_unit();
    {
        let p = app.popup_as_mut::<UnitParams>().unwrap();
        p.register_type = RegisterType::Input;
        p.address = 38;
        p.amount = 1;
        p.from = 1;
        p.to = 3;
    }
    app.unit_scan_action();
    settle_until(
        &mut app,
        |app| !app.popup_as::<UnitParams>().unwrap().active(),
        "scan",
    )
    .await;
    assert_eq!(app.popup_as::<UnitParams>().unwrap().hits.len(), 3);

    let before = screen(&mut app);
    assert!(before.contains("Found 3"), "{before}");
    assert_eq!(before.matches("Illegal").count(), 3);

    let index = UnitParams::default()
        .fields()
        .iter()
        .position(|&f| f == UnitField::Exceptions)
        .unwrap();
    for _ in 0..index {
        handle_key_events(KeyEvent::new(KeyCode::Down), &mut app);
    }
    handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
    let hidden = screen(&mut app);
    assert!(hidden.contains("Found 0"), "{hidden}");
    assert!(!hidden.contains("Illegal"), "exceptions vanish at once");
    assert!(hidden.contains("(no hits)"));

    handle_key_events(KeyEvent::new(KeyCode::Left), &mut app);
    let shown = screen(&mut app);
    assert!(shown.contains("Found 3"), "{shown}");
    assert_eq!(shown.matches("Illegal").count(), 3);
}
