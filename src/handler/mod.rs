mod discovery;
mod paste;
mod popups;
mod settings;
mod views;

use crate::app::App;
use crate::config::KeybindAction;
use crate::input::{KeyCode, KeyEvent};
use crate::state::{ReadPanel, StatusMessage};
pub use paste::handle_paste;
use popups::handle_popup_key;
use settings::handle_settings_key;
use views::{handle_diff_view_key, handle_library_view_key, handle_logs_view_key};

pub fn handle_key_events(key_event: KeyEvent, app: &mut App) {
    if key_event.is_ctrl_c() {
        app.interrupt();
        return;
    }

    if key_event.ctrl && matches!(key_event.code, KeyCode::Char(_)) {
        return;
    }

    let kb = app.config.keybinds;

    if app.settings().is_some() {
        handle_settings_key(key_event, app);
        return;
    }

    if app.log_view().is_some() {
        handle_logs_view_key(key_event, app);
        return;
    }

    if app.diff_view().is_some() {
        handle_diff_view_key(key_event, app);
        return;
    }

    if app.library_view().is_some() {
        handle_library_view_key(key_event, app);
        return;
    }

    if let Some(kind) = app.popup_kind() {
        handle_popup_key(kind, key_event, app);
        return;
    }

    if app.hex_letters() {
        match key_event.code {
            KeyCode::Char(c @ ('a'..='f' | 'A'..='F')) => return type_address_digit(app, c),
            KeyCode::Esc => return app.toggle_hex_letters(),
            _ => {}
        }
    }

    if app.read().graph && key_event.code == kb.dump {
        app.cycle_graph_interpretation();
        return;
    }

    if app.read().graph && key_event.code == kb.pin {
        app.graph_hold_series();
        return;
    }

    if app.read().copy_column.is_some() {
        match key_event.code {
            KeyCode::Left => return app.copy_column_move(false),
            KeyCode::Right => return app.copy_column_move(true),
            KeyCode::Enter => return app.copy_column_commit(),
            KeyCode::Esc => return app.copy_column_cancel(),
            c if c == kb.copy_column => return app.copy_column_commit(),
            KeyCode::Up | KeyCode::Down => {}
            _ => app.copy_column_cancel(),
        }
    }

    if let Some(action) = kb.action_for(key_event.code) {
        run_action(app, action);
        return;
    }

    match key_event.code {
        KeyCode::Esc => app.request_quit(),
        KeyCode::Up | KeyCode::Down => move_read_cursor(app, key_event.code),
        KeyCode::Left | KeyCode::Right if app.read().panel == ReadPanel::Matrix => {
            let p = app.read_mut();
            p.position = step_pos(p.position, key_event.code == KeyCode::Left, 1);
            app.scroll_to_cursor();
        }
        KeyCode::Left => app.scroll_columns(false),
        KeyCode::Right => app.scroll_columns(true),
        KeyCode::Char(c) if c.is_ascii_digit() && app.read().panel.follows_position() => {
            type_address_digit(app, c);
        }
        KeyCode::Backspace if app.read().panel.follows_position() => {
            let mode = app.typing_mode();
            let p = app.read_mut();
            p.position = mode.pop_digit(p.position);
            app.scroll_to_cursor();
        }
        _ => {}
    }
}

fn type_address_digit(app: &mut App, c: char) {
    let Some(position) = app.typing_mode().push_digit(app.read().position, c) else {
        app.set_read_status(StatusMessage::warn(format!(
            "Can't append {c} - address would go past {}",
            app.interpreter.address_mode().display(u16::MAX)
        )));
        return;
    };
    app.read_mut().position = position;
    app.scroll_to_cursor();
}

const fn step_pos(value: u16, up: bool, step: u16) -> u16 {
    if up {
        value.saturating_sub(step)
    } else {
        value.saturating_add(step)
    }
}

fn move_read_cursor(app: &mut App, code: KeyCode) {
    let rows = app.layout.visible_rows;
    let panel_len = app.panel_len();
    let cols = app.matrix_cols();
    let kb = app.config.keybinds;
    let step = if code == kb.page_up || code == kb.page_down {
        rows
    } else {
        1
    };
    let up = code == KeyCode::Up || code == kb.page_up;
    let scroll_rows = app.panel_scroll_rows();
    let p = app.read_mut();
    match p.panel {
        ReadPanel::Main => p.position = step_pos(p.position, up, step),
        ReadPanel::Matrix => {
            let step = step.saturating_mul(cols.max(1));
            p.position = step_pos(p.position, up, step);
        }
        _ => {
            p.pinned_index = step_pos(p.pinned_index, up, step);
            p.scroll_pinned(scroll_rows, panel_len);
            return;
        }
    }
    app.scroll_to_cursor();
}

fn run_action(app: &mut App, action: KeybindAction) {
    use KeybindAction::*;
    match action {
        Pin => app.pin(),
        Dump => app.open_dump(),
        Help => app.open_help(),
        About => app.open_about(),
        Refresh => app.refresh(),
        SwitchType => app.toggle_type(),
        Write => app.open_write(),
        GoTo => app.open_search(),
        Label => app.open_label(),
        CustomRule => app.open_custom(),
        Columns => app.open_columns(),
        Pause => app.toggle_pause(),
        WordOrder => app.toggle_word_order(),
        UnitId => app.open_unit(),
        Inspect => app.open_inspect(),
        OtherFunctions => app.open_functions(),
        DeviceId => app.open_device_id(),
        Library => app.open_library(),
        RawRequest => app.open_raw(),
        Graph => app.toggle_graph(),
        Device => app.open_discovery(),
        Settings => app.open_settings(),
        CopyColumn => app.copy_column_arm(),
        AppLogs => app.open_log_view(),
        Stats => app.open_stats(),
        Sweep => app.open_sweep(),
        ClearSession => {
            if app.read().graph {
                app.clear_graph_history();
            } else {
                app.clear_session_data();
            }
        }
        Dismiss => app.read_mut().dismiss_messages(),
        CycleConfig => app.cycle_config(),
        Panel => {
            app.toggle_panel();
            let len = app.panel_len();
            let scroll_rows = app.panel_scroll_rows();
            app.read_mut().scroll_pinned(scroll_rows, len);
            app.scroll_to_cursor();
        }
        BatchDecrease | BatchIncrease => app.adjust_batch(action == BatchIncrease),
        HexLetters => app.toggle_hex_letters(),
        PageUp | PageDown => {
            move_read_cursor(app, app.config.keybinds.get(action));
        }
    }
}
