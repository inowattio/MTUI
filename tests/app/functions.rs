use crate::common::settle_until;
use mtui::app::App;
use mtui::config::Config;
use mtui::functions::device_id_rows;
use mtui::modbus::DeviceIdAccess;
use mtui::state::{FunctionParams, FunctionsParams, OtherFunction};

fn form(app: &App, function: OtherFunction) -> &FunctionParams {
    app.popup_as::<FunctionsParams>()
        .and_then(|params| params.forms.iter().find(|f| f.function == function))
        .expect("functions popup")
}

async fn settle(app: &mut App) {
    settle_until(
        app,
        |app| {
            !app.has_background_task()
                && app
                    .popup_as::<FunctionsParams>()
                    .is_some_and(|p| p.forms.iter().all(|f| !f.loading && !f.pending))
        },
        "function request",
    )
    .await;
}

fn select(app: &mut App, function: OtherFunction) {
    while app
        .popup_as::<FunctionsParams>()
        .is_some_and(|p| p.current().function != function)
    {
        app.functions_select(true);
    }
}

#[tokio::test]
async fn the_device_id_keybind_opens_and_reads_device_identification() {
    let mut app = App::boot(Config::default(), String::new()).await;
    app.open_device_id();
    assert_eq!(
        app.popup_as::<FunctionsParams>()
            .map(|p| p.current().function),
        Some(OtherFunction::DeviceIdentification)
    );
    settle(&mut app).await;

    let device = app.device.clone().expect("mock device");
    let basic = device
        .device_identity(DeviceIdAccess::Basic)
        .await
        .expect("mock answers");
    assert_eq!(
        form(&app, OtherFunction::DeviceIdentification).rows,
        device_id_rows(&basic)
    );
}

#[tokio::test]
async fn device_identification_reads_the_selected_access_level() {
    let mut app = App::boot(Config::default(), String::new()).await;
    app.open_functions();
    select(&mut app, OtherFunction::DeviceIdentification);
    app.functions_enter();
    app.function_cycle(true);
    app.function_send();
    settle(&mut app).await;

    let device = app.device.clone().expect("mock device");
    let regular = device
        .device_identity(DeviceIdAccess::Regular)
        .await
        .expect("mock answers");
    let form = form(&app, OtherFunction::DeviceIdentification);
    assert_eq!(form.access, DeviceIdAccess::Regular);
    assert_eq!(form.rows, device_id_rows(&regular));
}

#[tokio::test]
async fn a_send_blocked_by_a_busy_device_runs_once_it_is_free() {
    let mut app = App::boot(Config::default(), String::new()).await;
    app.open_functions();
    select(&mut app, OtherFunction::ReportServerId);
    app.functions_enter();
    select(&mut app, OtherFunction::CommEventCounter);
    app.functions_enter();
    assert!(form(&app, OtherFunction::CommEventCounter).pending);

    settle(&mut app).await;

    assert!(!form(&app, OtherFunction::ReportServerId).rows.is_empty());
    assert!(!form(&app, OtherFunction::CommEventCounter).rows.is_empty());
}
