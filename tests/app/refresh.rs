use crate::common::settle_until;
use mtui::app::{App, StatTarget};
use mtui::config::Config;
use mtui::register::RegisterType;
use std::assert_matches;

async fn settle(app: &mut App) {
    settle_until(app, |app| !app.has_background_task(), "background task").await;
}

#[tokio::test]
async fn every_modbus_request_of_a_refresh_counts_as_a_read() {
    let mut app = App::boot(Config::default(), String::new()).await;
    {
        let p = app.read_mut();
        p.register_type = RegisterType::Input;
        p.position = 0;
        p.graph = true;
        p.graph_series = vec![(RegisterType::Input, 200), (RegisterType::Input, 400)];
    }

    app.refresh();
    settle(&mut app).await;

    assert_eq!(app.stats().reads.ok, 3, "main window plus two graph runs");
    assert_eq!(app.stats().reads.errors, 0);
    assert!(app.stats().reads.latency().is_some());
}

#[tokio::test]
async fn a_failing_request_counts_once_after_the_ones_before_it() {
    let mut app = App::boot(Config::default(), String::new()).await;
    {
        let p = app.read_mut();
        p.register_type = RegisterType::Input;
        p.position = 0;
        p.graph = true;
        p.graph_series = vec![(RegisterType::Input, 64), (RegisterType::Input, 400)];
    }

    app.refresh();
    settle(&mut app).await;

    assert_eq!(app.stats().reads.ok, 1, "only the main window answered");
    assert_eq!(
        app.stats().reads.errors,
        1,
        "the run after the failure is never sent"
    );
    let target = app.stats().reads.last_error().and_then(|e| e.target);
    assert_matches!(
        target,
        Some(StatTarget::Read(RegisterType::Input, 64, _)),
        "the error points at the failing request, got {target:?}"
    );
}
