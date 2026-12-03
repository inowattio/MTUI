use crate::common::app;
use mtui::config::{AddressMode, Config, KeybindAction};
use mtui::handler::handle_key_events;
use mtui::input::{KeyCode, KeyEvent};
use mtui::register::RegisterType;
use mtui::state::{MessageKind, SettingsCategory, SettingsField, SettingsFocus};

#[tokio::test]
async fn rebinding_rejects_reserved_keys_but_accepts_others() {
    let mut app = app().await;
    app.open_settings();
    let keybinds = SettingsCategory::ALL
        .iter()
        .position(|&c| c == SettingsCategory::Keybinds)
        .unwrap() as u16;
    let action = KeybindAction::ALL[0];
    let before = app.config.keybinds.get(action);
    {
        let s = app.settings_mut().unwrap();
        s.category = keybinds;
        s.focus = SettingsFocus::Fields;
        s.kb_selected = 0;
        s.kb_capturing = true;
    }

    handle_key_events(KeyEvent::new(KeyCode::Up), &mut app);
    let s = app.settings().unwrap();
    assert!(!s.kb_capturing, "capture ends on a reserved key");
    assert_eq!(
        app.config.keybinds.get(action),
        before,
        "binding is untouched"
    );
    assert_eq!(
        s.status.as_ref().map(|m| m.kind),
        Some(MessageKind::Warn),
        "the user is told why"
    );

    app.settings_mut().unwrap().kb_capturing = true;
    handle_key_events(KeyEvent::new(KeyCode::Char('z')), &mut app);
    assert_eq!(app.config.keybinds.get(action), KeyCode::Char('z'));
    assert!(app.dirty);
}

#[tokio::test]
async fn the_search_category_filters_settings_as_you_type() {
    let mut app = app().await;
    app.open_settings();
    app.settings_mut().unwrap().category = SettingsCategory::ALL.len() as u16 - 1;

    for c in "clock".chars() {
        handle_key_events(KeyEvent::new(KeyCode::Char(c)), &mut app);
    }
    let s = app.settings().unwrap();
    assert_eq!(s.query, "clock");
    assert_eq!(
        s.current_fields(),
        vec![SettingsField::ShowClock, SettingsField::ClockMillis]
    );
    assert_eq!(s.focus, SettingsFocus::Categories);

    let before = app.config.display.clock;
    handle_key_events(KeyEvent::new(KeyCode::Enter), &mut app);
    assert_eq!(app.settings().unwrap().focus, SettingsFocus::Fields);
    handle_key_events(KeyEvent::new(KeyCode::Enter), &mut app);
    assert_ne!(app.config.display.clock, before);

    handle_key_events(KeyEvent::new(KeyCode::Esc), &mut app);
    handle_key_events(KeyEvent::new(KeyCode::Backspace), &mut app);
    assert_eq!(app.settings().unwrap().query, "cloc");
}

#[tokio::test]
async fn startup_fields_are_locked_while_the_position_is_saved_on_exit() {
    let mut app = app().await;
    app.open_settings();
    let category = SettingsCategory::ALL
        .iter()
        .position(|&c| c == SettingsCategory::Data)
        .unwrap() as u16;
    let index = SettingsCategory::Data
        .fields()
        .iter()
        .position(|&f| f == SettingsField::StartupAddress)
        .unwrap() as u16;
    {
        let s = app.settings_mut().unwrap();
        s.category = category;
        s.focus = SettingsFocus::Fields;
        s.field = index;
    }
    let address = app.config.startup.address;

    app.config.save_position_on_exit = true;
    handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
    handle_key_events(KeyEvent::new(KeyCode::Char('7')), &mut app);
    handle_key_events(KeyEvent::new(KeyCode::Backspace), &mut app);
    assert_eq!(
        app.config.startup.address, address,
        "locked fields ignore edits"
    );

    app.config.save_position_on_exit = false;
    handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
    assert_eq!(app.config.startup.address, address + 1);
}

#[tokio::test]
async fn clock_millis_is_locked_while_the_clock_is_hidden() {
    let mut app = app().await;
    app.open_settings();
    let category = SettingsCategory::ALL
        .iter()
        .position(|&c| c == SettingsCategory::Display)
        .unwrap() as u16;
    let index = SettingsCategory::Display
        .fields()
        .iter()
        .position(|&f| f == SettingsField::ClockMillis)
        .unwrap() as u16;
    {
        let s = app.settings_mut().unwrap();
        s.category = category;
        s.focus = SettingsFocus::Fields;
        s.field = index;
    }
    let millis = app.config.display.clock_millis;

    app.config.display.clock = false;
    handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
    assert_eq!(
        app.config.display.clock_millis, millis,
        "locked fields ignore edits"
    );

    app.config.display.clock = true;
    handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
    assert_ne!(app.config.display.clock_millis, millis);
}

#[tokio::test]
async fn reset_to_defaults_restores_settings_but_keeps_the_device_and_registers() {
    let mut app = app().await;
    app.mark_config_saved();
    app.open_settings();
    let category = SettingsCategory::ALL
        .iter()
        .position(|&c| c == SettingsCategory::Config)
        .unwrap() as u16;
    let fields = SettingsCategory::Config.fields();
    assert_eq!(
        fields.last(),
        Some(&SettingsField::ResetDefaults),
        "the reset sits below everything else"
    );
    {
        let s = app.settings_mut().unwrap();
        s.category = category;
        s.focus = SettingsFocus::Fields;
        s.field = fields.len() as u16 - 1;
    }

    let defaults = Config::default();
    let action = KeybindAction::ALL[0];
    app.config.name = "site".to_string();
    app.config.device.unit_id = defaults.device.unit_id.wrapping_add(4);
    app.config.refresh_interval_ms = 250;
    app.config.auto_refresh_on_startup = false;
    app.config.display.clock.toggle();
    app.config.keybinds.set(action, KeyCode::Char('z'));
    app.interpreter.set_address_mode(AddressMode::Hex);
    app.pinned_registers.push((RegisterType::Holding, 7));
    let unit_id = app.config.device.unit_id;

    handle_key_events(KeyEvent::new(KeyCode::Enter), &mut app);

    assert_eq!(app.config.refresh_interval_ms, defaults.refresh_interval_ms);
    assert!(app.config.auto_refresh_on_startup);
    assert_eq!(app.config.display.clock, defaults.display.clock);
    assert_eq!(
        app.config.keybinds.get(action),
        defaults.keybinds.get(action)
    );
    assert_eq!(app.interpreter.address_mode(), AddressMode::Dec);

    assert_eq!(app.config.name, "site", "the config name is kept");
    assert_eq!(app.config.device.unit_id, unit_id, "the device is kept");
    assert_eq!(
        app.pinned_registers,
        vec![(RegisterType::Holding, 7)],
        "pins, labels and rules are kept"
    );
    assert!(app.dirty, "nothing is written until the config is saved");
    assert_eq!(
        app.settings().unwrap().status.as_ref().map(|m| m.kind),
        Some(MessageKind::Ok)
    );
}

#[tokio::test]
async fn the_startup_address_is_typed_in_the_address_mode() {
    let mut app = app().await;
    app.open_settings();
    let category = SettingsCategory::ALL
        .iter()
        .position(|&c| c == SettingsCategory::Data)
        .unwrap() as u16;
    let index = SettingsCategory::Data
        .fields()
        .iter()
        .position(|&f| f == SettingsField::StartupAddress)
        .unwrap() as u16;
    {
        let s = app.settings_mut().unwrap();
        s.category = category;
        s.focus = SettingsFocus::Fields;
        s.field = index;
    }
    app.config.save_position_on_exit = false;

    app.config.startup.address = 0;
    for c in "200".chars() {
        handle_key_events(KeyEvent::new(KeyCode::Char(c)), &mut app);
    }
    assert_eq!(app.config.startup.address, 200);
    for c in "f".chars() {
        handle_key_events(KeyEvent::new(KeyCode::Char(c)), &mut app);
    }
    assert_eq!(
        app.config.startup.address, 200,
        "decimal ignores hex digits"
    );

    app.interpreter.set_address_mode(AddressMode::Hex);
    app.config.startup.address = 0;
    for c in "C8".chars() {
        handle_key_events(KeyEvent::new(KeyCode::Char(c)), &mut app);
    }
    assert_eq!(app.config.startup.address, 0xC8);
    handle_key_events(KeyEvent::new(KeyCode::Backspace), &mut app);
    assert_eq!(app.config.startup.address, 0xC);
}
