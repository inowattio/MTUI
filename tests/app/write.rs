use mtui::app::App;
use mtui::config::Config;
use mtui::constants::message;
use mtui::register::RegisterType;
use mtui::state::WriteParams;

async fn write_popup() -> App {
    let mut app = App::boot(Config::default(), String::new()).await;
    app.read_mut().register_type = RegisterType::Holding;
    app.open_write();
    app.write_mut().expect("write popup").value = Some(1);
    app
}

#[tokio::test]
async fn committing_during_another_task_says_the_device_is_busy() {
    let mut app = write_popup().await;
    app.commit_write();

    app.commit_write();

    let result = app
        .popup_as::<WriteParams>()
        .and_then(|w| w.result.clone())
        .expect("a status is shown");
    assert_eq!(result.text, message::DEVICE_BUSY);
}
