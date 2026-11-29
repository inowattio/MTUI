use crate::app::App;
use crate::state::{DiscoveryField, PopupKind, StatusMessage};

pub fn handle_paste(data: String, app: &mut App) {
    if app.settings().is_some() || app.log_view().is_some() {
        return;
    }

    let trimmed = data.trim();
    if trimmed.is_empty() {
        return;
    }

    if app.diff_view().is_some() {
        app.paste_into_diff_view(trimmed);
        return;
    }

    if app.library_view().is_some() {
        app.library_paste(trimmed);
        return;
    }

    if let Some(d) = app.discovery_mut() {
        if d.current_field() == DiscoveryField::CustomPath {
            let first_line = trimmed.lines().next().unwrap_or_default();
            d.custom_path.push_str(first_line);
            d.status = None;
        }
        return;
    }

    if app.popup_kind().is_none()
        && let Some(address) = app.interpreter.address_mode().parse(trimmed)
    {
        if app.read().panel.follows_position() {
            app.read_mut().position = address;
            app.scroll_to_cursor();
        }
        return;
    }

    if trimmed.bytes().all(|b| b.is_ascii_digit()) {
        paste_digits(trimmed, app);
        return;
    }

    if matches!(app.popup_kind(), None | Some(PopupKind::Dump)) {
        app.close_popup();
        app.paste_text(trimmed);
    }
}

fn paste_digits(digits: &str, app: &mut App) {
    match app.popup_kind() {
        Some(PopupKind::Write) => {
            if let Some(w) = app.write_mut() {
                w.value = Some(digits.parse().unwrap_or(i64::MAX));
            }
            app.clamp_write_value();
        }
        Some(PopupKind::Search) => {
            for c in digits.chars() {
                app.search_input(c);
            }
        }
        None if app.read().panel.follows_position() => {
            let mode = app.interpreter.address_mode();
            app.read_mut().position = mode.parse_saturating(digits).unwrap_or(u16::MAX);
            app.scroll_to_cursor();
            if mode.parse(digits).is_none() {
                app.set_read_status(StatusMessage::warn(format!(
                    "Pasted address is past {} - moved to the last one",
                    mode.display(u16::MAX)
                )));
            }
        }
        _ => {}
    }
}
