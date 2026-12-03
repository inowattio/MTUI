use crate::common::{DUMP, app, draw_rows, paste, screen};
use mtui::app::App;
use mtui::state::StatusMessage;

const HEIGHT: u16 = 12;
const BOTTOM: usize = HEIGHT as usize - 1;
const WIDE: &str = "\u{9519}";

fn rows(app: &mut App, width: u16) -> Vec<String> {
    let mut draw = || draw_rows(width, HEIGHT, |frame| mtui::tui::render(app, frame));
    draw();
    draw()
}

fn squeezed(row: &str) -> String {
    row.replace(' ', "")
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
async fn a_status_message_replaces_the_key_hints_on_the_bottom_border() {
    let mut app = app().await;
    let idle = rows(&mut app, 120);
    assert!(idle[BOTTOM].ends_with("[h] Help"), "{}", idle[BOTTOM]);

    app.set_read_status(StatusMessage::ok("Copied 7 to clipboard"));
    let shown = rows(&mut app, 120);
    assert!(
        shown[BOTTOM].ends_with("─ Copied 7 to clipboard"),
        "{}",
        shown[BOTTOM]
    );
    assert!(!shown[BOTTOM].contains("Help"), "{}", shown[BOTTOM]);
    assert!(shown[2].starts_with("Main | Pinned"), "{}", shown[2]);
}

#[tokio::test]
async fn a_long_status_message_stops_short_of_the_clock() {
    let mut app = app().await;
    app.set_read_status(StatusMessage::err("y".repeat(300)));
    let rows = rows(&mut app, 100);
    let (clock, text) = rows[BOTTOM].split_once("  ").expect("clock then status");
    assert_eq!(clock.len(), "00:00:00.000".len(), "{}", rows[BOTTOM]);
    assert_eq!(text, format!("{}...", "y".repeat(83)));
}

#[tokio::test]
async fn the_copy_column_picker_keeps_the_bottom_border_over_a_status_message() {
    let mut app = app().await;
    app.set_read_status(StatusMessage::ok("Copied 7 to clipboard"));
    app.copy_column_arm();
    let rows = rows(&mut app, 120);
    assert!(rows[BOTTOM].ends_with("[Esc] Cancel"), "{}", rows[BOTTOM]);
    assert!(!rows[BOTTOM].contains("Copied"), "{}", rows[BOTTOM]);
}

#[tokio::test]
async fn the_last_read_error_follows_the_connection_status_on_the_top_border() {
    let mut app = app().await;
    app.read_mut().read_error = Some("Illegal data address".to_string());
    let rows = rows(&mut app, 120);
    assert!(rows[0].contains(" | Illegal data address ─"), "{}", rows[0]);
    assert!(rows[0].ends_with("─ Read - demo"), "{}", rows[0]);
    assert!(rows[2].starts_with("Main | Pinned"), "{}", rows[2]);
}

#[tokio::test]
async fn a_long_read_error_stops_short_of_the_mode_title_and_hides_the_scroll_hint() {
    let mut app = app().await;
    let clean = rows(&mut app, 60);
    assert!(clean[0].contains("cols >"), "{}", clean[0]);

    app.read_mut().read_error = Some("x".repeat(300));
    let wide = rows(&mut app, 100);
    assert!(wide[0].ends_with("x...  Read - demo"), "{}", wide[0]);
    let narrow = rows(&mut app, 60);
    assert!(narrow[0].ends_with("x...  Read - demo"), "{}", narrow[0]);
    assert!(!narrow[0].contains("cols"), "{}", narrow[0]);
}

#[tokio::test]
async fn a_short_read_error_shares_the_top_border_with_the_scroll_hint() {
    let mut app = app().await;
    app.read_mut().read_error = Some("Busy".to_string());
    let rows = rows(&mut app, 60);
    assert!(rows[0].contains(" | Busy ─"), "{}", rows[0]);
    assert!(rows[0].contains("cols >"), "{}", rows[0]);
}

#[tokio::test]
async fn the_read_error_sits_between_the_connection_status_and_the_sweep_progress() {
    let mut app = app().await;
    app.sweep.active = true;
    app.read_mut().read_error = Some("Illegal data address".to_string());
    let short = rows(&mut app, 120);
    let error = short[0].find(" | Illegal data address | ").expect("error");
    let sweep = short[0].find("loop 0->100").expect("sweep progress");
    assert!(error < sweep, "{}", short[0]);

    app.read_mut().read_error = Some("x".repeat(300));
    let long = rows(&mut app, 120);
    assert!(long[0].contains("x... | "), "{}", long[0]);
    assert!(long[0].ends_with("%)  Read - demo"), "{}", long[0]);
}

#[tokio::test]
async fn the_read_error_outranks_the_sweep_progress_when_both_cannot_fit() {
    let mut app = app().await;
    app.sweep.active = true;
    app.read_mut().read_error = Some("Illegal data address".to_string());
    let rows = rows(&mut app, 50);
    assert!(rows[0].contains(" | Illegal data address ─"), "{}", rows[0]);
    assert!(!rows[0].contains("->"), "{}", rows[0]);
    assert!(rows[0].ends_with("─ Read - demo"), "{}", rows[0]);
}

#[tokio::test]
async fn long_border_text_stays_inside_the_horizontal_padding() {
    let mut app = app().await;
    app.config.display.padding.horizontal = 4;
    app.read_mut().read_error = Some("x".repeat(300));
    app.set_read_status(StatusMessage::err("y".repeat(300)));
    let rows = rows(&mut app, 120);

    assert!(rows[0].starts_with("    o "), "{}", rows[0]);
    assert!(rows[0].ends_with("x...  Read - demo    "), "{}", rows[0]);

    let bottom = rows[BOTTOM].strip_prefix("    ").expect("left padding");
    let bottom = bottom.strip_suffix("    ").expect("right padding");
    let (clock, text) = bottom.split_once("  ").expect("clock then status");
    assert_eq!(clock.len(), "00:00:00.000".len(), "{}", rows[BOTTOM]);
    assert_eq!(text, format!("{}...", "y".repeat(95)));
}

#[tokio::test]
async fn wide_characters_are_cut_by_the_cells_they_take() {
    let mut app = app().await;
    app.read_mut().read_error = Some(WIDE.repeat(100));
    app.set_read_status(StatusMessage::ok(WIDE.repeat(100)));
    let rows = rows(&mut app, 100);

    let top = squeezed(&rows[0]);
    assert!(top.ends_with(&format!("{WIDE}...─Read-demo")), "{top}");
    assert_eq!(top.matches(WIDE).count(), 33, "{top}");

    let bottom = squeezed(&rows[BOTTOM]);
    assert!(bottom.starts_with(|c: char| c.is_ascii_digit()), "{bottom}");
    assert!(bottom.ends_with(&format!("{WIDE}...")), "{bottom}");
    assert_eq!(bottom.matches(WIDE).count(), 41, "{bottom}");
}
