use crate::common::settle_until;
use chrono::Utc;
use mtui::app::App;
use mtui::config::{AddressMode, Column, Config};
use mtui::modbus::WordOrder;
use mtui::register::RegisterType;
use mtui::snapshot::{Snapshot, parse_dump};

const RAW: [Column; 4] = [Column::U16, Column::Hex, Column::I16, Column::Bits];

async fn read_app() -> App {
    let mut app = App::boot(Config::demo(), String::new()).await;
    app.read_mut().register_type = RegisterType::Input;
    app.refresh();
    settle_until(&mut app, |app| !app.has_background_task(), "read").await;
    assert!(!app.read_log().is_empty(), "the mock answers the read");
    app
}

fn assert_matches_the_read_log(app: &App, snapshot: &Snapshot) {
    let read: Vec<_> = app
        .read_log()
        .iter()
        .map(|(&cell, entry)| (cell, entry.value, Some(entry.time_text.to_string())))
        .collect();
    let parsed: Vec<_> = snapshot
        .iter()
        .map(|(&cell, entry)| (cell, entry.value, entry.time.clone()))
        .collect();
    assert_eq!(parsed, read);
}

#[tokio::test]
async fn a_dump_parses_back_to_the_read_values() {
    let app = read_app().await;
    let dump = app.dump_csv(Utc::now());
    assert!(dump.starts_with("type,address,time,u16,"), "{dump}");

    let snapshot = parse_dump(
        &dump,
        app.interpreter.address_mode(),
        app.config.device.word_order,
    )
    .expect("a valid dump");
    assert_matches_the_read_log(&app, &snapshot);
}

#[tokio::test]
async fn each_raw_column_alone_is_enough_to_recover_the_values() {
    let mut app = read_app().await;
    for order in WordOrder::ALL {
        app.config.device.word_order = order;
        app.interpreter.set_word_order(order);
        for kept in RAW {
            for column in RAW {
                if app.interpreter.is_enabled(column) != (column == kept) {
                    app.interpreter.toggle(column);
                }
            }
            let dump = app.dump_csv(Utc::now());
            let snapshot = parse_dump(&dump, app.interpreter.address_mode(), order)
                .unwrap_or_else(|e| panic!("{order:?} {}: {e}", kept.name()));
            assert_matches_the_read_log(&app, &snapshot);
        }
    }
}

#[tokio::test]
async fn a_hex_address_dump_parses_back_in_hex_mode() {
    let mut app = read_app().await;
    app.read_mut().position = 200;
    app.refresh();
    settle_until(&mut app, |app| !app.has_background_task(), "read").await;
    app.interpreter.set_address_mode(AddressMode::Hex);

    let dump = app.dump_csv(Utc::now());
    assert!(dump.contains("\ninput,C8,"), "{dump}");
    let snapshot = parse_dump(&dump, AddressMode::Hex, WordOrder::ABCD).expect("a valid dump");
    assert_matches_the_read_log(&app, &snapshot);
}
