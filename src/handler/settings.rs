use crate::app::App;
use crate::config::{KeybindAction, Keybinds};
use crate::input::{KeyCode, KeyEvent};
use crate::num_ops::wrap_index;
use crate::state::{SettingsCategory, SettingsField, SettingsFocus, StatusMessage};

pub(super) fn handle_settings_key(key_event: KeyEvent, app: &mut App) {
    dispatch_settings_key(key_event, app);
    if let Some(s) = app.settings_mut() {
        s.drop_api_drafts_if_left();
    }
}

fn dispatch_settings_key(key_event: KeyEvent, app: &mut App) {
    let kb = app.config.keybinds;
    let capturing = app.settings().is_some_and(|s| s.kb_capturing);
    if !capturing && key_event.code == kb.panel {
        let no_changes = app.config_changes().is_empty();
        if let Some(s) = app.settings_mut() {
            s.cycle_category();
            if no_changes && s.current_category().is_changes() {
                s.focus = SettingsFocus::Categories;
            }
        }
        return;
    }
    match app
        .settings()
        .map_or(SettingsFocus::Categories, |s| s.focus)
    {
        SettingsFocus::Categories => handle_settings_category_key(key_event, app),
        SettingsFocus::Fields
            if app
                .settings()
                .is_some_and(|s| s.current_category().is_keybinds()) =>
        {
            handle_keybinds_key(key_event, app);
        }
        SettingsFocus::Fields
            if app
                .settings()
                .is_some_and(|s| s.current_category().is_changes()) =>
        {
            handle_changes_key(key_event, app);
        }
        SettingsFocus::Fields => handle_settings_field_key(key_event, app),
    }
}

fn handle_settings_category_key(key_event: KeyEvent, app: &mut App) {
    let kb = app.config.keybinds;
    let count = SettingsCategory::ALL.len() as u16;
    let searching = app
        .settings()
        .is_some_and(|s| s.current_category().is_search());

    match key_event.code {
        KeyCode::Char(c) if searching => {
            if let Some(s) = app.settings_mut() {
                s.query_push(c);
            }
        }
        KeyCode::Backspace if searching => {
            if let Some(s) = app.settings_mut() {
                s.query_pop();
            }
        }
        c if c == KeyCode::Esc || c == kb.settings => app.close_settings(),
        KeyCode::Up => {
            if let Some(s) = app.settings_mut() {
                s.category = wrap_index(s.category, count, false);
                s.kb_selected = 0;
            }
        }
        KeyCode::Down => {
            if let Some(s) = app.settings_mut() {
                s.category = wrap_index(s.category, count, true);
                s.kb_selected = 0;
            }
        }
        KeyCode::Enter | KeyCode::Right => {
            let no_changes = app
                .settings()
                .is_some_and(|s| s.current_category().is_changes())
                && app.config_changes().is_empty();
            if !no_changes && let Some(s) = app.settings_mut() {
                s.enter_category();
            }
        }
        _ => {}
    }
}

fn handle_settings_field_key(key_event: KeyEvent, app: &mut App) {
    let kb = app.config.keybinds;
    let count = app
        .settings()
        .map_or(0, |s| s.current_fields().len() as u16);
    let Some(field) = app
        .settings()
        .and_then(crate::state::SettingsParams::current_field)
    else {
        if key_event.code == KeyCode::Esc
            && let Some(s) = app.settings_mut()
        {
            s.focus = SettingsFocus::Categories;
        }
        return;
    };

    match key_event.code {
        KeyCode::Esc => {
            if let Some(s) = app.settings_mut() {
                s.focus = SettingsFocus::Categories;
            }
        }
        c if c == kb.settings && !field.is_text_input() => app.close_settings(),
        KeyCode::Up => {
            if let Some(s) = app.settings_mut() {
                s.field = wrap_index(s.field, count, false);
            }
        }
        KeyCode::Down => {
            if let Some(s) = app.settings_mut() {
                s.field = wrap_index(s.field, count, true);
            }
        }
        KeyCode::Left => app.settings_adjust(field, -1),
        KeyCode::Right => app.settings_adjust(field, 1),
        c if c == kb.pause && field.is_toggle() => app.settings_adjust(field, 1),
        KeyCode::Enter => match field {
            SettingsField::ClearPins => app.clear_pins(),
            SettingsField::ClearLabels => app.clear_labels(),
            SettingsField::ClearCustom => app.clear_custom(),
            SettingsField::Export => app.export(),
            SettingsField::ClearLibraryCache => app.clear_library_cache(),
            SettingsField::CheckForUpdates => app.check_for_updates(),
            f if f.is_toggle() || f.is_theme_color() => app.settings_adjust(f, 1),
            SettingsField::Save => app.settings_save(),
            SettingsField::LoadConfig => app.settings_load(),
            SettingsField::ResetDefaults => app.reset_to_defaults(),
            SettingsField::ApiPort => app.apply_api_port(),
            SettingsField::ApiHost => app.apply_api_host(),
            _ => {}
        },
        KeyCode::Backspace => app.settings_backspace(field),
        KeyCode::Char(c) if field.is_text_input() => app.settings_text_input(field, c),
        KeyCode::Char(c) if field == SettingsField::StartupAddress => app.settings_address_digit(c),
        KeyCode::Char(c) if c.is_ascii_digit() => app.settings_digit(field, c as u8 - b'0'),
        _ => {}
    }
}

fn handle_changes_key(key_event: KeyEvent, app: &mut App) {
    let kb = app.config.keybinds;
    if key_event.code == kb.settings {
        app.close_settings();
        return;
    }
    let count = u16::try_from(app.config_changes().len()).unwrap_or(u16::MAX);
    let Some(s) = app.settings_mut() else {
        return;
    };
    match key_event.code {
        KeyCode::Esc => s.focus = SettingsFocus::Categories,
        KeyCode::Up => s.kb_move(true, count),
        KeyCode::Down => s.kb_move(false, count),
        c if c == kb.page_up => s.kb_page(true, count),
        c if c == kb.page_down => s.kb_page(false, count),
        _ => {}
    }
}

fn handle_keybinds_key(key_event: KeyEvent, app: &mut App) {
    let kb = app.config.keybinds;
    let count = KeybindAction::ALL.len() as u16;
    let selected = app.settings().map_or(0, |s| s.kb_selected) as usize;

    if app.settings().is_some_and(|s| s.kb_capturing) {
        if let Some(s) = app.settings_mut() {
            s.kb_capturing = false;
        }
        if key_event.code == KeyCode::Esc {
            return;
        }
        if key_event.code.is_reserved() {
            app.set_settings_status(StatusMessage::warn(format!(
                "{} is reserved and cannot be bound",
                key_event.code
            )));
            return;
        }
        if let Some(&action) = KeybindAction::ALL.get(selected) {
            app.config.keybinds.set(action, key_event.code);
            app.refresh_dirty();
        }
        return;
    }

    match key_event.code {
        KeyCode::Esc => {
            if let Some(s) = app.settings_mut() {
                s.focus = SettingsFocus::Categories;
            }
        }
        KeyCode::Up => {
            if let Some(s) = app.settings_mut() {
                s.kb_move(true, count);
            }
        }
        KeyCode::Down => {
            if let Some(s) = app.settings_mut() {
                s.kb_move(false, count);
            }
        }
        c if c == kb.page_up => {
            if let Some(s) = app.settings_mut() {
                s.kb_page(true, count);
            }
        }
        c if c == kb.page_down => {
            if let Some(s) = app.settings_mut() {
                s.kb_page(false, count);
            }
        }
        KeyCode::Enter => {
            if let Some(s) = app.settings_mut() {
                s.kb_capturing = true;
            }
        }
        KeyCode::Backspace => {
            if let Some(&action) = KeybindAction::ALL.get(selected) {
                let default = Keybinds::default().get(action);
                app.config.keybinds.set(action, default);
                app.refresh_dirty();
            }
        }
        _ => {}
    }
}
