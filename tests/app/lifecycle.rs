use crate::common::ScratchDir;
use mtui::app::App;
use mtui::config::Config;
use mtui::register::RegisterType;
use mtui::state::ReadPanel;
use std::time::Duration;

fn saved(scratch: &ScratchDir) -> Config {
    let content =
        std::fs::read_to_string(scratch.path("config.json")).expect("config written on exit");
    serde_json::from_str(&content).expect("valid config")
}

#[tokio::test]
async fn quitting_saves_the_position_as_startup_when_enabled() {
    let scratch = ScratchDir::new("save-position");
    let mut app = App::boot(Config::default(), scratch.path("config.json")).await;
    app.config.save_position_on_exit = true;
    app.config.name = "unsaved".to_string();
    {
        let read = app.read_mut();
        read.position = 42;
        read.register_type = RegisterType::Holding;
        read.panel = ReadPanel::Pinned;
    }

    app.quit();
    assert!(!app.running);

    let saved = saved(&scratch);
    assert_eq!(saved.startup.address, 42);
    assert_eq!(saved.startup.register_type, RegisterType::Holding);
    assert_eq!(saved.startup.panel, ReadPanel::Pinned);
    assert_eq!(
        saved.name, "demo",
        "only the position is written, unsaved changes stay unsaved"
    );
}

#[tokio::test]
async fn quitting_leaves_the_config_alone_when_disabled() {
    let scratch = ScratchDir::new("keep-position");
    let mut app = App::boot(Config::default(), scratch.path("config.json")).await;
    assert!(!app.config.save_position_on_exit, "off by default");
    app.read_mut().position = 42;

    app.quit();
    assert!(!app.running);
    assert!(!scratch.path("config.json").exists());
}

#[tokio::test]
async fn auto_refresh_runs_on_startup_by_default() {
    let app = App::boot(Config::default(), String::new()).await;
    assert!(app.config.auto_refresh_on_startup, "on by default");
    assert!(!app.paused);
}

#[tokio::test]
async fn startup_is_paused_when_auto_refresh_on_startup_is_off() {
    let config = Config {
        auto_refresh_on_startup: false,
        refresh_interval_ms: 1,
        ..Config::default()
    };
    let mut app = App::boot(config, String::new()).await;
    assert!(app.paused);

    tokio::time::sleep(Duration::from_millis(5)).await;
    app.tick();
    assert!(
        !app.read().loading,
        "nothing is read until auto-refresh is resumed"
    );

    app.toggle_pause();
    app.tick();
    assert!(app.read().loading, "resuming picks the reads back up");
}

#[tokio::test]
async fn a_clean_quit_request_also_saves_the_position() {
    let scratch = ScratchDir::new("request-quit-position");
    let mut app = App::boot(Config::default(), scratch.path("config.json")).await;
    app.config.save_position_on_exit = true;
    app.mark_config_saved();
    app.read_mut().position = 7;

    app.request_quit();
    assert!(!app.running);
    assert_eq!(saved(&scratch).startup.address, 7);
    assert!(
        saved(&scratch).save_position_on_exit,
        "a saved toggle is kept in the file"
    );
}
