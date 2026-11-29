use mtui::app::App;
use mtui::config::Config;
use mtui::state::MessageKind;

fn settings_status(app: &App) -> MessageKind {
    app.settings()
        .and_then(|s| s.status.as_ref())
        .map(|s| s.kind)
        .expect("a status is shown")
}

async fn dirty_app_loading_from_settings(skip_warning: bool) -> App {
    let mut app = App::boot(Config::default(), String::new()).await;
    app.config.skip_unsaved_warning = skip_warning;
    app.config.name = "edited".to_string();
    app.refresh_dirty();
    app.open_settings();
    if let Some(s) = app.settings_mut() {
        s.load_path = "missing-config.json".to_string();
    }
    app.settings_load();
    app
}

#[tokio::test]
async fn settings_load_with_unsaved_changes_asks_first() {
    let app = dirty_app_loading_from_settings(false).await;

    assert!(app.settings().is_none());
    assert_eq!(
        app.popup_as::<std::path::PathBuf>(),
        Some(&std::path::PathBuf::from("missing-config.json"))
    );
}

#[tokio::test]
async fn settings_load_with_an_empty_path_errors_without_asking() {
    let mut app = App::boot(Config::default(), String::new()).await;
    app.config.name = "edited".to_string();
    app.refresh_dirty();
    app.open_settings();
    app.settings_load();

    assert_eq!(settings_status(&app), MessageKind::Err);
}

#[tokio::test]
async fn settings_load_skips_the_prompt_when_the_warning_is_off() {
    let app = dirty_app_loading_from_settings(true).await;

    assert_eq!(settings_status(&app), MessageKind::Err);
}
