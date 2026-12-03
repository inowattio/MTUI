use crate::common::{DUMP, app, draw_rows, paste, screen, settle_until};
use mtui::app::App;
use mtui::config::AddressMode;
use mtui::handler::handle_key_events;
use mtui::input::{KeyCode, KeyEvent};
use mtui::register::RegisterType;
use mtui::state::{PopupKind, ReadPanel, StatusMessage};

const HEIGHT: u16 = 12;
const BOTTOM: usize = HEIGHT as usize - 1;
const LAST: usize = BOTTOM - 1;
const WIDE: &str = "\u{9519}";
const DISMISS: KeyCode = KeyCode::Char('z');

fn rows(app: &mut App, width: u16) -> Vec<String> {
    let mut draw = || draw_rows(width, HEIGHT, |frame| mtui::tui::render(app, frame));
    draw();
    draw()
}

fn press(app: &mut App, code: KeyCode) {
    handle_key_events(KeyEvent::new(code), app);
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
