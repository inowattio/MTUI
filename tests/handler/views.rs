use crate::common::{DUMP, ScratchDir, app, draw_rows, paste, screen, settle_until};
use mtui::app::App;
use mtui::config::{AddressMode, Config};
use mtui::handler::handle_key_events;
use mtui::input::{KeyCode, KeyEvent};
use mtui::register::RegisterType;
use mtui::state::{
    MessageKind, PopupKind, ReadPanel, SettingsCategory, SettingsField, SettingsFocus,
    StatusMessage,
};
use std::time::Duration;

const HEIGHT: u16 = 12;
const BOTTOM: usize = HEIGHT as usize - 1;
const LAST: usize = BOTTOM - 1;
const WIDE: &str = "\u{9519}";
const DISMISS: KeyCode = KeyCode::Char('z');
const LIFETIME: Duration = Duration::from_secs(5);

fn rows(app: &mut App, width: u16) -> Vec<String> {
    let mut draw = || draw_rows(width, HEIGHT, |frame| mtui::tui::render(app, frame));
    draw();
    draw()
}

fn press(app: &mut App, code: KeyCode) {
    handle_key_events(KeyEvent::new(code), app);
}

fn backdate(app: &mut App) {
    app.read_mut().status_shown -= LIFETIME;
}

fn outlive(app: &mut App) {
    backdate(app);
    app.tick();
}

async fn read(app: &mut App) {
    app.refresh();
    settle_until(app, |app| !app.has_background_task(), "the read").await;
}

#[tokio::test]
async fn the_diff_screen_renders_with_nothing_read() {
    let mut app = app().await;
    paste(&mut app, DUMP);
    let screen = screen(&mut app);
    assert!(
        screen.contains("0 changed, 0 same, 2 unread | Diff"),
        "{screen}"
    );
    assert!(screen.contains("[Tab] Changed"), "{screen}");
}

#[tokio::test]
async fn the_panel_tabs_sit_right_under_the_info_row() {
    let mut app = app().await;
    let rows = rows(&mut app, 120);
    assert!(rows[1].contains("batch 10"), "{}", rows[1]);
    assert!(rows[2].starts_with("Main | Pinned"), "{}", rows[2]);
}

#[tokio::test]
async fn a_status_message_shows_in_a_strip_over_the_last_table_row() {
    let mut app = app().await;
    let idle = rows(&mut app, 120);
    assert!(!idle[LAST].contains("Dismiss"), "{}", idle[LAST]);

    app.set_read_status(StatusMessage::ok("Copied 7 to clipboard"));
    let shown = rows(&mut app, 120);
    assert!(
        shown[LAST].starts_with(" Copied 7 to clipboard  "),
        "{}",
        shown[LAST]
    );
    assert!(shown[LAST].ends_with("  [z] Dismiss"), "{}", shown[LAST]);
    assert_eq!(shown[LAST - 1], idle[LAST - 1]);
    assert!(shown[0].ends_with("─ Read - demo"), "{}", shown[0]);
    assert!(shown[BOTTOM].ends_with("[h] Help"), "{}", shown[BOTTOM]);
}

#[tokio::test]
async fn the_last_read_error_gets_its_own_line_under_the_status_message() {
    let mut app = app().await;
    app.read_mut().read_error = Some("Illegal data address".to_string());
    let alone = rows(&mut app, 120);
    assert!(
        alone[LAST].starts_with(" ! Illegal data address  "),
        "{}",
        alone[LAST]
    );
    assert!(alone[LAST].ends_with("[z] Dismiss"), "{}", alone[LAST]);
    assert!(!alone[0].contains("Illegal"), "{}", alone[0]);

    app.set_read_status(StatusMessage::ok("Copied 7 to clipboard"));
    let both = rows(&mut app, 120);
    assert_eq!(both[LAST - 1].trim_end(), " Copied 7 to clipboard");
    assert_eq!(both[LAST], alone[LAST]);
}

#[tokio::test]
async fn a_long_message_stops_short_of_the_dismiss_hint() {
    let mut app = app().await;
    app.set_read_status(StatusMessage::err("y".repeat(300)));
    let plain = rows(&mut app, 100);
    assert_eq!(plain[LAST], format!(" {}... [z] Dismiss", "y".repeat(84)));

    app.config.display.padding.horizontal = 4;
    let padded = rows(&mut app, 120);
    assert_eq!(
        padded[LAST],
        format!("     {}... [z] Dismiss    ", "y".repeat(96))
    );
}

#[tokio::test]
async fn wide_characters_are_cut_by_the_cells_they_take() {
    let mut app = app().await;
    app.set_read_status(StatusMessage::ok(WIDE.repeat(100)));
    let rows = rows(&mut app, 100);
    let strip = rows[LAST].replace(' ', "");
    assert!(strip.ends_with(&format!("{WIDE}...[z]Dismiss")), "{strip}");
    assert_eq!(strip.matches(WIDE).count(), 42, "{strip}");
}

#[tokio::test]
async fn the_dismiss_key_clears_both_messages_and_escape_still_quits() {
    let mut app = app().await;
    app.set_read_status(StatusMessage::ok("Copied 7 to clipboard"));
    app.read_mut().read_error = Some("Illegal data address".to_string());

    press(&mut app, DISMISS);
    assert!(app.read().status.is_none());
    assert!(app.read().read_error.is_none());
    assert!(app.running);
    let rows = rows(&mut app, 120);
    assert!(!rows[LAST].contains("Dismiss"), "{}", rows[LAST]);

    app.set_read_status(StatusMessage::ok("Copied 7 to clipboard"));
    press(&mut app, KeyCode::Esc);
    assert!(!app.running);
}

#[tokio::test]
async fn a_warning_fades_once_its_time_is_up_and_an_error_stays_until_dismissed() {
    let mut app = app().await;
    app.set_read_status(StatusMessage::warn(
        "Input registers are read-only, cannot write",
    ));
    app.tick();
    assert!(app.read().status.is_some());
    outlive(&mut app);
    assert!(app.read().status.is_none());

    for fading in [StatusMessage::ok("ok"), StatusMessage::info("info")] {
        app.set_read_status(fading);
        outlive(&mut app);
        assert!(app.read().status.is_none());
    }

    app.set_read_status(StatusMessage::err("Clipboard unavailable"));
    outlive(&mut app);
    assert!(app.read().status.is_some());
    press(&mut app, DISMISS);
    assert!(app.read().status.is_none());
}

#[tokio::test]
async fn a_new_message_starts_its_own_countdown() {
    let mut app = app().await;
    app.set_read_status(StatusMessage::ok("Copied 7 to clipboard"));
    backdate(&mut app);
    app.set_read_status(StatusMessage::ok("Copied 8 to clipboard"));
    app.tick();
    assert!(app.read().status.is_some());
}

#[tokio::test]
async fn the_loading_message_stays_for_as_long_as_the_load_runs() {
    let scratch = ScratchDir::new("loading-status");
    let mut app = app().await;
    let config = serde_json::to_string(&Config::default()).unwrap();
    app.config.next_config = scratch.write("next.json", &config);
    app.cycle_config();
    assert!(app.has_background_task());

    outlive(&mut app);
    assert_eq!(
        app.read().status.as_ref().map(|s| s.kind),
        Some(MessageKind::Info)
    );

    settle_until(&mut app, |app| !app.has_background_task(), "the load").await;
    let loaded = app.read().status.as_ref().map(|s| s.text.clone());
    assert!(
        loaded.as_ref().is_some_and(|s| s.starts_with("Loaded ")),
        "{loaded:?}"
    );
    outlive(&mut app);
    assert!(app.read().status.is_none());
}

#[tokio::test]
async fn each_lifetime_follows_its_setting_and_zero_waits_for_a_dismissal() {
    let mut app = app().await;
    assert_eq!(app.config.display.warning_lifetime_ms, 5000);
    assert_eq!(app.config.display.error_lifetime_ms, 0);

    app.config.display.error_lifetime_ms = 5000;
    app.set_read_status(StatusMessage::err("Clipboard unavailable"));
    app.tick();
    assert!(app.read().status.is_some());
    outlive(&mut app);
    assert!(app.read().status.is_none());

    app.config.display.warning_lifetime_ms = 60_000;
    app.set_read_status(StatusMessage::warn("Nothing read here yet"));
    outlive(&mut app);
    assert!(app.read().status.is_some());

    app.config.display.warning_lifetime_ms = 0;
    outlive(&mut app);
    assert!(app.read().status.is_some());
    press(&mut app, DISMISS);
    assert!(app.read().status.is_none());
}

#[tokio::test]
async fn the_lifetimes_are_edited_in_the_display_settings() {
    let mut app = app().await;
    app.open_settings();
    let category = SettingsCategory::ALL
        .iter()
        .position(|&c| c == SettingsCategory::Display)
        .unwrap() as u16;
    let fields = SettingsCategory::Display.fields();
    let index = |field| fields.iter().position(|&f| f == field).unwrap() as u16;
    {
        let s = app.settings_mut().unwrap();
        s.category = category;
        s.focus = SettingsFocus::Fields;
        s.field = index(SettingsField::WarningLifetime);
    }
    let row = |app: &mut App, label: &str| {
        let shown = screen(app);
        let row = shown.lines().find(|line| line.contains(label));
        row.unwrap_or_else(|| panic!("{shown}")).to_string()
    };
    assert!(row(&mut app, "Warning lifetime (ms)").contains("5000"));
    assert!(row(&mut app, "Error lifetime (ms)").contains("until dismissed"));

    press(&mut app, KeyCode::Right);
    assert_eq!(app.config.display.warning_lifetime_ms, 5100);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(app.config.display.warning_lifetime_ms, 510);
    assert!(app.dirty);

    app.settings_mut().unwrap().field = index(SettingsField::ErrorLifetime);
    press(&mut app, KeyCode::Left);
    assert_eq!(app.config.display.error_lifetime_ms, 0);
    press(&mut app, KeyCode::Char('3'));
    assert_eq!(app.config.display.error_lifetime_ms, 3);
    assert!(!row(&mut app, "Error lifetime (ms)").contains("until dismissed"));
}

#[tokio::test]
async fn a_message_keeps_its_time_while_another_view_hides_it() {
    let mut app = app().await;
    app.set_read_status(StatusMessage::ok("Copied 7 to clipboard"));
    backdate(&mut app);
    app.open_settings();
    app.tick();
    app.close_settings();
    app.tick();
    assert!(app.read().status.is_some());

    outlive(&mut app);
    assert!(app.read().status.is_none());
}

#[tokio::test]
async fn the_strip_names_the_key_the_dismiss_action_is_bound_to() {
    let mut app = app().await;
    app.config.keybinds.dismiss = KeyCode::Char('e');
    app.set_read_status(StatusMessage::ok("Copied 7 to clipboard"));
    let rows = rows(&mut app, 120);
    assert!(rows[LAST].ends_with("[e] Dismiss"), "{}", rows[LAST]);

    press(&mut app, DISMISS);
    assert!(app.read().status.is_some());
    press(&mut app, KeyCode::Char('e'));
    assert!(app.read().status.is_none());
}

#[tokio::test]
async fn the_strip_drops_its_hint_while_a_popup_has_the_keys() {
    let mut app = app().await;
    app.set_read_status(StatusMessage::ok("Copied 7 to clipboard"));
    let about = app.config.keybinds.about;
    press(&mut app, about);
    assert_eq!(app.popup_kind(), Some(PopupKind::About));
    let covered = screen(&mut app);
    assert!(covered.contains("Copied 7 to clipboard"), "{covered}");
    assert!(!covered.contains("Dismiss"), "{covered}");

    press(&mut app, KeyCode::Esc);
    assert_eq!(app.popup_kind(), None);
    assert!(app.read().status.is_some());
    assert!(screen(&mut app).contains("[z] Dismiss"));
}

#[tokio::test]
async fn escape_keeps_its_own_job_while_messages_are_showing() {
    let mut app = app().await;
    app.read_mut().graph = true;
    app.set_read_status(StatusMessage::ok("Copied 7 to clipboard"));
    press(&mut app, KeyCode::Esc);
    assert!(!app.read().graph);
    assert!(app.read().status.is_some());

    app.interpreter.set_address_mode(AddressMode::Hex);
    app.toggle_hex_letters();
    press(&mut app, KeyCode::Esc);
    assert!(!app.hex_letters());
    assert!(app.read().status.is_some());
    assert!(app.running);

    app.read_mut().graph = true;
    press(&mut app, DISMISS);
    assert!(app.read().status.is_none());
    assert!(app.read().graph);
}

#[tokio::test]
async fn a_dismissed_read_error_returns_on_the_next_failed_read() {
    let mut app = app().await;
    {
        let read = app.read_mut();
        read.register_type = RegisterType::Input;
        read.position = 64;
        read.window_start = 64;
    }
    read(&mut app).await;
    assert!(app.read().read_error.is_some());

    press(&mut app, DISMISS);
    assert!(app.read().read_error.is_none());

    read(&mut app).await;
    assert!(app.read().read_error.is_some());
}

#[tokio::test]
async fn the_graph_shrinks_to_keep_its_readout_above_the_strip() {
    let mut app = app().await;
    app.read_mut().register_type = RegisterType::Input;
    app.read_mut().graph = true;
    for _ in 0..3 {
        read(&mut app).await;
    }
    let clean = rows(&mut app, 100);
    assert!(clean[LAST].starts_with("cur "), "{}", clean[LAST]);

    app.set_read_status(StatusMessage::ok("Copied 7 to clipboard"));
    let shown = rows(&mut app, 100);
    assert_eq!(shown[LAST - 1], clean[LAST]);
    assert!(
        shown[LAST].starts_with(" Copied 7 to clipboard  "),
        "{}",
        shown[LAST]
    );
    assert!(shown[LAST].ends_with("[z] Dismiss"), "{}", shown[LAST]);
}

#[tokio::test]
async fn the_strip_sits_above_the_matrix_context_line() {
    let mut app = app().await;
    app.open_label();
    app.label_input('x');
    app.commit_label();
    app.read_mut().dismiss_messages();
    app.read_mut().panel = ReadPanel::Matrix;
    let clean = rows(&mut app, 120);
    assert!(clean[LAST].contains("Label: x"), "{}", clean[LAST]);

    app.set_read_status(StatusMessage::ok("Copied 7 to clipboard"));
    let shown = rows(&mut app, 120);
    assert_eq!(shown[LAST], clean[LAST]);
    assert!(
        shown[LAST - 1].starts_with(" Copied 7 to clipboard  "),
        "{}",
        shown[LAST - 1]
    );
    assert!(
        shown[LAST - 1].ends_with("[z] Dismiss"),
        "{}",
        shown[LAST - 1]
    );
}
