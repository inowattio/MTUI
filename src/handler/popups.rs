use super::discovery::handle_discovery_key;
use super::{move_read_cursor, run_action};
use crate::app::App;
use crate::input::{KeyCode, KeyEvent};
use crate::num_ops::{digit_add, digit_remove};
use crate::state::{
    CustomParams, FunctionsParams, PopupKind, SweepConfigParams, SweepField, UnitField, UnitParams,
};

pub(super) fn handle_popup_key(kind: PopupKind, key_event: KeyEvent, app: &mut App) {
    let kb = app.config.keybinds;
    match kind {
        PopupKind::Discovery => handle_discovery_key(key_event, app),

        PopupKind::Help => match key_event.code {
            KeyCode::Esc => app.close_popup(),
            KeyCode::Enter => {
                if let Some(action) = app.help_commit() {
                    run_action(app, action);
                }
            }
            KeyCode::Up => app.help_move(false),
            KeyCode::Down => app.help_move(true),
            KeyCode::Backspace => app.help_backspace(),
            KeyCode::Char(c) => app.help_input(c),
            _ => {}
        },

        PopupKind::About => match key_event.code {
            c if c == KeyCode::Esc || c == kb.about => app.close_popup(),
            _ => {}
        },

        PopupKind::Stats => match key_event.code {
            c if c == KeyCode::Esc || c == kb.stats => app.close_popup(),
            c if c == kb.clear_session => app.clear_session_data(),
            c if c == kb.panel => app.stats_cycle(),
            _ => {}
        },

        PopupKind::Inspect => match key_event.code {
            c if c == KeyCode::Esc || c == kb.inspect => app.close_popup(),
            c if c == kb.refresh => app.refresh(),
            c if c == kb.word_order => app.toggle_word_order(),
            KeyCode::Left => app.inspect_cycle(false),
            KeyCode::Right => app.inspect_cycle(true),
            KeyCode::Up | KeyCode::Down => move_read_cursor(app, key_event.code),
            c if c == kb.page_up || c == kb.page_down => {
                move_read_cursor(app, key_event.code);
            }
            _ => {}
        },

        PopupKind::Functions => {
            let detail = app
                .popup_as::<FunctionsParams>()
                .is_some_and(|params| params.detail);
            if detail {
                match key_event.code {
                    KeyCode::Esc | KeyCode::Tab => app.functions_focus(false),
                    KeyCode::Char(c) if app.function_accepts(c) => app.function_input(c),
                    KeyCode::Enter => app.function_send(),
                    KeyCode::Up => app.function_move(false),
                    KeyCode::Down => app.function_move(true),
                    KeyCode::Left => app.function_cycle(false),
                    KeyCode::Right => app.function_cycle(true),
                    c if c == kb.page_up => app.function_scroll(false),
                    c if c == kb.page_down => app.function_scroll(true),
                    KeyCode::Backspace => app.function_backspace(),
                    KeyCode::Char(c) => app.function_input(c),
                    _ => {}
                }
            } else {
                match key_event.code {
                    KeyCode::Right | KeyCode::Tab => app.functions_focus(true),
                    c if c == KeyCode::Esc || c == kb.other_functions => app.close_popup(),
                    KeyCode::Up => app.functions_select(false),
                    KeyCode::Down => app.functions_select(true),
                    KeyCode::Enter => app.functions_enter(),
                    c if c == kb.refresh => app.function_send(),
                    c if c == kb.page_up => app.function_scroll(false),
                    c if c == kb.page_down => app.function_scroll(true),
                    _ => {}
                }
            }
        }

        PopupKind::Raw => match key_event.code {
            KeyCode::Esc => app.close_popup(),
            KeyCode::Enter => app.raw_send(),
            KeyCode::Up | KeyCode::Down => app.raw_move(),
            KeyCode::Backspace => app.raw_backspace(),
            KeyCode::Char(c) => app.raw_input(c),
            _ => {}
        },

        PopupKind::Dump => match key_event.code {
            KeyCode::Enter => app.commit_dump(),
            c if c == KeyCode::Esc || c == kb.dump => app.close_popup(),
            _ => {}
        },

        PopupKind::Columns => match key_event.code {
            KeyCode::Esc => app.close_popup(),
            KeyCode::Enter => app.columns_toggle_selected(),
            KeyCode::Up => app.columns_move(false),
            KeyCode::Down => app.columns_move(true),
            KeyCode::Left => app.columns_switch(false),
            KeyCode::Right => app.columns_switch(true),
            KeyCode::Backspace => app.columns_backspace(),
            KeyCode::Char(',') => app.columns_move_selected(false),
            KeyCode::Char('.') => app.columns_move_selected(true),
            KeyCode::Char(c) => app.columns_input(c),
            _ => {}
        },

        PopupKind::Write => match key_event.code {
            KeyCode::Esc => app.close_popup(),
            KeyCode::Enter => app.commit_write(),
            c if c == kb.write => app.write_toggle_type(),
            KeyCode::Tab => app.write_toggle_raw(),
            KeyCode::Up => {
                if let Some(w) = app.write_mut() {
                    w.value = w.value.and_then(|v| v.checked_add(1));
                }
                app.clamp_write_value();
            }
            KeyCode::Down => {
                if let Some(w) = app.write_mut() {
                    w.value = w.value.and_then(|v| v.checked_sub(1));
                }
                app.clamp_write_value();
            }
            KeyCode::Left => app.write_move_bit(true),
            KeyCode::Right => app.write_move_bit(false),
            c if c == kb.pause => app.write_toggle_bit(),
            KeyCode::Char('-') => {
                if let Some(w) = app.write_mut() {
                    w.value = w.value.and_then(i64::checked_neg);
                }
                app.clamp_write_value();
            }
            KeyCode::Backspace => {
                if let Some(w) = app.write_mut() {
                    w.value = w.value.map(|mut n| {
                        digit_remove(&mut n);
                        n
                    });
                }
            }
            KeyCode::Char(c) if c.is_ascii_digit() => {
                let digit = c as u8 - b'0';
                if let Some(w) = app.write_mut() {
                    let mut n = w.value.unwrap_or_default();
                    digit_add(&mut n, digit);
                    w.value = Some(n);
                }
                app.clamp_write_value();
            }
            _ => {}
        },

        PopupKind::Search => match key_event.code {
            KeyCode::Esc => app.close_popup(),
            KeyCode::Enter => app.search_commit(),
            KeyCode::Up => app.search_move(false),
            KeyCode::Down => app.search_move(true),
            KeyCode::Backspace => app.search_backspace(),
            KeyCode::Char(c) => app.search_input(c),
            _ => {}
        },

        PopupKind::Label => match key_event.code {
            KeyCode::Esc => app.close_popup(),
            KeyCode::Enter => app.commit_label(),
            KeyCode::Delete => app.remove_label(),
            KeyCode::Backspace => app.label_backspace(),
            KeyCode::Char(c) => app.label_input(c),
            _ => {}
        },

        PopupKind::Custom => {
            let Some((field, in_list)) = app
                .popup_as::<CustomParams>()
                .map(|c| (c.current_field(), c.list_index.is_some()))
            else {
                return;
            };
            match key_event.code {
                KeyCode::Tab => app.custom_toggle_list(),
                KeyCode::Esc if in_list => app.custom_toggle_list(),
                KeyCode::Esc => app.close_popup(),
                KeyCode::Up => app.custom_move(false),
                KeyCode::Down => app.custom_move(true),
                KeyCode::Left => app.custom_cycle(field, false),
                KeyCode::Right => app.custom_cycle(field, true),
                KeyCode::Delete => app.remove_custom(),
                KeyCode::Enter => app.custom_enter(field),
                KeyCode::Backspace if in_list => app.custom_list_remove(),
                KeyCode::Backspace => app.custom_backspace(field),
                KeyCode::Char(c) => app.custom_char(field, c),
                _ => {}
            }
        }

        PopupKind::Unit => {
            let Some(field) = app.popup_as::<UnitParams>().map(UnitParams::current_field) else {
                return;
            };
            match key_event.code {
                c if c == KeyCode::Esc || c == kb.unit_id => app.close_popup(),
                KeyCode::Enter => match field {
                    UnitField::Id => app.commit_unit(),
                    UnitField::Hit(index) => app.commit_unit_hit(index),
                    UnitField::Repr | UnitField::Exceptions => app.unit_toggle(field),
                    UnitField::From | UnitField::To | UnitField::Mode | UnitField::Scan => {
                        app.unit_scan_action();
                    }
                },
                KeyCode::Up => app.unit_move(false),
                KeyCode::Down => app.unit_move(true),
                KeyCode::Tab => app.unit_switch_column(),
                c if c == kb.pause && field.is_toggle() => app.unit_toggle(field),
                KeyCode::Left | KeyCode::Right if field.is_toggle() => app.unit_toggle(field),
                KeyCode::Backspace => app.unit_backspace(field),
                KeyCode::Char(c) if c.is_ascii_digit() => app.unit_digit(field, c),
                _ => {}
            }
        }

        PopupKind::SweepConfig => {
            let Some(field) = app
                .popup_as::<SweepConfigParams>()
                .map(SweepConfigParams::current_field)
            else {
                return;
            };
            match key_event.code {
                c if c == KeyCode::Esc || c == kb.sweep => app.close_popup(),
                KeyCode::Enter => app.sweep_action(),
                KeyCode::Up => app.sweep_config_move(false),
                KeyCode::Down => app.sweep_config_move(true),
                c if c == kb.pause && field == SweepField::Mode => app.sweep_config_toggle(),
                KeyCode::Left | KeyCode::Right if field == SweepField::Mode => {
                    app.sweep_config_toggle();
                }
                KeyCode::Backspace => app.sweep_config_backspace(field),
                KeyCode::Char(c) if c.is_ascii_hexdigit() => app.sweep_config_digit(field, c),
                _ => {}
            }
        }

        PopupKind::LibraryDisclaimer => match key_event.code {
            KeyCode::Enter => app.accept_library_disclaimer(),
            KeyCode::Esc | KeyCode::Backspace => app.close_popup(),
            _ => {}
        },

        PopupKind::NoLibraries => match key_event.code {
            KeyCode::Enter | KeyCode::Esc => app.close_popup(),
            c if c == kb.settings => app.open_library_settings(),
            _ => {}
        },

        PopupKind::Import | PopupKind::LoadConfig | PopupKind::Quit => {
            type Action = fn(&mut App);
            let (confirm, cancel): (Action, Action) = match kind {
                PopupKind::Import => (App::apply_import, App::cancel_import),
                PopupKind::LoadConfig => (App::confirm_load_config, App::close_popup),
                _ => (App::quit, App::close_popup),
            };
            match key_event.code {
                KeyCode::Enter => confirm(app),
                KeyCode::Up if kind == PopupKind::Import => app.import_move(false),
                KeyCode::Down if kind == PopupKind::Import => app.import_move(true),
                KeyCode::Char(c) if kind == PopupKind::Import => app.import_input(c),
                KeyCode::Backspace if kind == PopupKind::Import && app.editing_import_text() => {
                    app.import_backspace();
                }
                KeyCode::Char('s') if kind == PopupKind::Quit => app.save_and_quit(),
                KeyCode::Char('s') if kind == PopupKind::LoadConfig => {
                    app.save_and_load_config();
                }
                c if c == KeyCode::Esc || c == KeyCode::Backspace => cancel(app),
                _ => {}
            }
        }
    }
}
