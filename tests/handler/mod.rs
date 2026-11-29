mod discovery;
mod paste;
mod popups;
mod settings;
mod views;

use crate::common::{DUMP, ScratchDir, app, paste, screen, warning};
use mtui::app::App;
use mtui::config::{AddressMode, Config};
use mtui::handler::{handle_key_events, handle_paste};
use mtui::input::{KeyCode, KeyEvent};
use mtui::state::{MessageKind, Popup, PopupKind, ReadPanel, State};
use std::assert_matches;

#[tokio::test]
async fn address_typing_and_pasting_leave_the_position_alone_in_list_panels() {
    let mut app = app().await;
    app.read_mut().position = 5;

    for panel in [ReadPanel::Pinned, ReadPanel::Labeled, ReadPanel::Custom] {
        app.read_mut().panel = panel;
        handle_key_events(KeyEvent::new(KeyCode::Char('3')), &mut app);
        handle_key_events(KeyEvent::new(KeyCode::Backspace), &mut app);
        handle_paste("42".to_string(), &mut app);
        handle_paste("99999999".to_string(), &mut app);
        assert_eq!(app.read().position, 5, "{panel:?}");
    }

    app.read_mut().panel = ReadPanel::Main;
    handle_key_events(KeyEvent::new(KeyCode::Char('3')), &mut app);
    assert_eq!(app.read().position, 53);
}

#[tokio::test]
async fn copy_column_walks_the_row_and_escape_only_leaves_the_mode() {
    let mut app = app().await;
    let kb = app.config.keybinds;

    handle_key_events(KeyEvent::new(kb.copy_column), &mut app);
    assert_eq!(
        app.copy_column_name(),
        Some("address"),
        "arms on the address"
    );

    handle_key_events(KeyEvent::new(KeyCode::Left), &mut app);
    assert_eq!(
        app.copy_column_name(),
        Some("address"),
        "the anchor is the left edge"
    );

    handle_key_events(KeyEvent::new(KeyCode::Right), &mut app);
    assert_eq!(app.copy_column_name(), Some("time"));

    handle_key_events(KeyEvent::new(KeyCode::Left), &mut app);
    assert_eq!(app.copy_column_name(), Some("address"));

    handle_key_events(KeyEvent::new(KeyCode::Esc), &mut app);
    assert_eq!(app.copy_column_name(), None);
    assert!(app.running, "escape leaves the mode without quitting");
}

#[tokio::test]
async fn copy_column_commits_on_enter_and_reports() {
    let mut app = app().await;
    let kb = app.config.keybinds;

    handle_key_events(KeyEvent::new(kb.copy_column), &mut app);
    handle_key_events(KeyEvent::new(KeyCode::Enter), &mut app);

    assert_eq!(app.copy_column_name(), None, "committing disarms");
    assert!(app.read().status.is_some(), "the copy reports an outcome");
}

const fn ctrl(c: char) -> KeyEvent {
    KeyEvent::with_ctrl(KeyCode::Char(c), true)
}

#[tokio::test]
async fn ctrl_c_quits_a_clean_session_at_once() {
    let mut app = app().await;
    handle_key_events(ctrl('c'), &mut app);
    assert!(!app.running);
}

#[tokio::test]
async fn ctrl_c_asks_before_discarding_unsaved_changes() {
    let mut app = app().await;
    app.dirty = true;
    handle_key_events(ctrl('c'), &mut app);
    assert!(app.running, "unsaved changes must be confirmed first");
    assert_eq!(app.popup_kind(), Some(PopupKind::Quit));

    handle_key_events(ctrl('c'), &mut app);
    assert!(!app.running, "a second Ctrl+C confirms");
}

#[tokio::test]
async fn ctrl_c_in_settings_returns_to_the_read_view_to_ask() {
    let mut app = app().await;
    app.open_settings();
    app.dirty = true;
    handle_key_events(ctrl('c'), &mut app);
    assert!(app.running);
    assert_matches!(&app.state, State::Read(p) if p.popup == Some(Popup::Quit));
}

#[tokio::test]
async fn s_in_the_quit_prompt_saves_and_quits() {
    let scratch = ScratchDir::new("quit");
    let path = scratch.path("config.json");
    let mut app = App::boot(Config::default(), path.clone()).await;
    app.pin();
    assert!(app.dirty);
    let startup = app.config.startup;
    handle_key_events(KeyEvent::new(KeyCode::Down), &mut app);
    assert_ne!(app.read().position, startup.address);

    handle_key_events(KeyEvent::new(KeyCode::Esc), &mut app);
    assert_eq!(app.popup_kind(), Some(PopupKind::Quit));

    handle_key_events(KeyEvent::new(KeyCode::Char('s')), &mut app);
    assert!(!app.running);
    assert!(!app.dirty);
    let saved: Config = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        saved
            .registers
            .inputs
            .iter()
            .filter(|e| e.pinned)
            .map(|e| e.address)
            .collect::<Vec<_>>(),
        app.pinned_registers.iter().map(|c| c.1).collect::<Vec<_>>()
    );
    assert_eq!(
        saved.startup.address, startup.address,
        "saving does not overwrite the configured startup position"
    );
}

#[tokio::test]
async fn a_failed_save_keeps_the_session_and_reports_it() {
    let blocker = std::env::temp_dir().join(format!("mtui-blocker-{}", std::process::id()));
    std::fs::write(&blocker, b"").unwrap();
    let path = blocker.join("config.json");
    let mut app = App::boot(Config::default(), path).await;
    app.pin();
    handle_key_events(KeyEvent::new(KeyCode::Esc), &mut app);
    handle_key_events(KeyEvent::new(KeyCode::Char('s')), &mut app);
    assert!(app.running);
    assert!(app.dirty);
    assert_eq!(app.popup_kind(), None);
    assert_eq!(
        app.read().status.as_ref().map(|s| s.kind),
        Some(MessageKind::Err)
    );
    let _ = std::fs::remove_file(blocker);
}

#[tokio::test]
async fn ignore_dirty_skips_the_prompt() {
    let mut app = app().await;
    app.dirty = true;
    app.config.skip_unsaved_warning = true;
    handle_key_events(ctrl('c'), &mut app);
    assert!(!app.running);
}

#[tokio::test]
async fn ctrl_letters_do_not_fire_the_bare_letter_binding() {
    let mut app = app().await;
    handle_key_events(ctrl('w'), &mut app);
    assert_eq!(
        app.popup_kind(),
        None,
        "Ctrl+W must not open the write popup"
    );

    handle_key_events(KeyEvent::new(KeyCode::Char('c')), &mut app);
    assert_eq!(
        app.popup_kind(),
        Some(PopupKind::Columns),
        "plain c still opens Columns"
    );
}

#[tokio::test]
async fn ctrl_c_in_the_diff_screen_returns_to_the_read_view_to_ask() {
    let mut app = app().await;
    paste(&mut app, DUMP);
    app.dirty = true;
    handle_key_events(ctrl('c'), &mut app);
    assert!(app.running);
    assert_matches!(&app.state, State::Read(p) if p.popup == Some(Popup::Quit));
}

#[tokio::test]
async fn a_typed_digit_past_the_last_address_warns_and_keeps_the_position() {
    let mut app = app().await;
    app.read_mut().position = 9999;
    handle_key_events(KeyEvent::new(KeyCode::Char('9')), &mut app);
    assert_eq!(app.read().position, 9999);
    assert!(warning(&app).contains("Can't append 9"));

    app.read_mut().status = None;
    app.read_mut().position = 6553;
    handle_key_events(KeyEvent::new(KeyCode::Char('5')), &mut app);
    assert_eq!(app.read().position, 65535);
    assert!(app.read().status.is_none());
}

#[tokio::test]
async fn typed_digits_follow_the_hex_address_mode() {
    let mut app = app().await;
    app.interpreter.set_address_mode(AddressMode::Hex);
    app.read_mut().position = 0;
    for c in ['1', '0'] {
        handle_key_events(KeyEvent::new(KeyCode::Char(c)), &mut app);
    }
    assert_eq!(app.read().position, 0x10);

    handle_key_events(KeyEvent::new(KeyCode::Backspace), &mut app);
    assert_eq!(app.read().position, 0x1);

    app.read_mut().position = 0x1000;
    handle_key_events(KeyEvent::new(KeyCode::Char('0')), &mut app);
    assert_eq!(app.read().position, 0x1000);
    assert!(warning(&app).contains("past FFFF"));
}

#[tokio::test]
async fn backtick_toggles_hex_letters_as_address_digits() {
    let mut app = app().await;
    app.interpreter.set_address_mode(AddressMode::Hex);
    app.read_mut().position = 0;
    let kb = app.config.keybinds;

    handle_key_events(KeyEvent::new(kb.hex_letters), &mut app);
    assert!(app.hex_letters());
    let screen = screen(&mut app);
    let bottom = screen.lines().last().unwrap();
    assert!(bottom.contains("HEX "), "{bottom}");
    assert!(bottom.find("HEX") < bottom.find("Help"), "{bottom}");
    for c in ['1', 'a', 'B'] {
        handle_key_events(KeyEvent::new(KeyCode::Char(c)), &mut app);
    }
    assert_eq!(app.read().position, 0x1AB);
    assert_eq!(app.popup_kind(), None, "a no longer opens About");

    handle_key_events(KeyEvent::new(kb.hex_letters), &mut app);
    assert!(!app.hex_letters());
    handle_key_events(KeyEvent::new(KeyCode::Char('a')), &mut app);
    assert_eq!(app.popup_kind(), Some(PopupKind::About));
}

#[tokio::test]
async fn escape_leaves_hex_letters_before_quitting() {
    let mut app = app().await;
    app.interpreter.set_address_mode(AddressMode::Hex);
    app.toggle_hex_letters();
    handle_key_events(KeyEvent::new(KeyCode::Esc), &mut app);
    assert!(!app.hex_letters());
    assert!(app.running);
    assert_eq!(app.popup_kind(), None);
}

#[tokio::test]
async fn hex_letters_type_hex_digits_in_decimal_mode_too() {
    let mut app = app().await;
    app.read_mut().position = 0;
    app.toggle_hex_letters();
    for c in ['1', '0', 'f'] {
        handle_key_events(KeyEvent::new(KeyCode::Char(c)), &mut app);
    }
    assert_eq!(app.read().position, 0x10F);

    handle_key_events(KeyEvent::new(KeyCode::Backspace), &mut app);
    assert_eq!(app.read().position, 0x10);

    app.read_mut().position = 0x1000;
    handle_key_events(KeyEvent::new(KeyCode::Char('a')), &mut app);
    assert_eq!(app.read().position, 0x1000);
    assert!(warning(&app).contains("past 65535"));
}
