use super::App;
use crate::state::{Popup, UnitParams};

impl App {
    pub fn open_unit(&mut self) {
        let (address, amount) = self.read_window();
        let register_type = self.read().register_type;
        let id = self.config.device.unit_id;
        let endpoint = self.config.device.interface.endpoint();
        let remembered = match self.unit_scan.take() {
            Some((previous, params)) if previous == endpoint => Some(params),
            _ => None,
        };
        let params = remembered
            .unwrap_or_default()
            .resumed(id, register_type, address, amount);
        self.read_mut().popup = Some(Popup::Unit(params));
    }

    pub fn commit_unit(&mut self) {
        let id = self.popup_as::<UnitParams>().map(|p| p.id);
        if let Some(id) = id {
            self.apply_unit(id);
        }
    }

    pub fn commit_unit_hit(&mut self, index: usize) {
        let id = self
            .popup_as::<UnitParams>()
            .and_then(|p| p.hits.get(index))
            .map(|hit| hit.unit_id);
        let Some(id) = id else {
            return;
        };
        self.set_unit(id);
        if let Some(p) = self.popup_as_mut::<UnitParams>() {
            p.id = id;
        }
    }

    fn apply_unit(&mut self, id: u8) {
        self.set_unit(id);
        self.close_popup();
        self.refresh();
    }

    fn set_unit(&mut self, id: u8) {
        if let Some(device) = &self.device {
            device.set_unit(id);
        }
        if self.config.clear_on_unit_change && id != self.config.device.unit_id {
            self.clear_read_accumulation();
        }
        self.config.device.unit_id = id;
        self.refresh_writes_log_state();
        self.refresh_dirty();
        log::info!("Unit id set to {id}");
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use crate::app::{App, BackgroundTask, RefreshTaskResult, RequestTrace};
    use crate::config::Config;
    use crate::state::UnitParams;
    use std::assert_matches;
    use std::time::Duration;

    #[tokio::test]
    async fn changing_the_unit_id_marks_the_config_dirty() {
        let mut app = App::boot(Config::default(), String::new()).await;
        assert!(!app.dirty);
        let original = app.config.device.unit_id;

        app.open_unit();
        app.popup_as_mut::<UnitParams>().unwrap().id = original.wrapping_add(1);
        app.commit_unit();
        assert_eq!(app.config.device.unit_id, original.wrapping_add(1));
        assert!(app.dirty, "a new unit id is an unsaved change");

        app.open_unit();
        app.popup_as_mut::<UnitParams>().unwrap().id = original;
        app.commit_unit();
        assert!(!app.dirty, "restoring the saved id is clean again");
    }

    #[tokio::test]
    async fn changing_the_unit_id_clears_the_session_data() {
        let mut app = App::boot(Config::default(), String::new()).await;
        let cell = (app.read().register_type, 0);
        app.store_values(&[(cell, 1)]);
        app.store_values(&[(cell, 2)]);
        let original = app.config.device.unit_id;

        app.open_unit();
        app.commit_unit();
        assert!(app.read_log.contains_key(&cell), "the same id keeps it");
        assert!(app.value_history.contains_key(&cell));

        app.open_unit();
        app.popup_as_mut::<UnitParams>().unwrap().id = original.wrapping_add(1);
        app.commit_unit();
        assert!(app.read_log.is_empty(), "another unit is another device");
        assert!(app.value_history.is_empty());
        assert!(app.changed.is_empty());
    }

    #[tokio::test]
    async fn the_session_data_survives_a_unit_change_with_the_setting_off() {
        let mut app = App::boot(Config::default(), String::new()).await;
        assert!(app.config.clear_on_unit_change);
        app.config.clear_on_unit_change = false;
        let cell = (app.read().register_type, 0);
        app.store_values(&[(cell, 1)]);
        let original = app.config.device.unit_id;

        app.open_unit();
        app.popup_as_mut::<UnitParams>().unwrap().id = original.wrapping_add(1);
        app.commit_unit();
        assert_eq!(app.config.device.unit_id, original.wrapping_add(1));
        assert_eq!(app.read_log[&cell].value, 1);
        assert!(app.value_history.contains_key(&cell));
    }

    #[tokio::test]
    async fn a_read_answered_by_the_previous_unit_is_discarded() {
        let mut app = App::boot(Config::default(), String::new()).await;
        let register_type = app.read().register_type;
        let cell = (register_type, 0);
        let result = |unit_id| RefreshTaskResult {
            unit_id,
            register_type,
            main_window: true,
            values: vec![(cell, 7)],
            trace: RequestTrace {
                latencies: vec![Duration::from_millis(1)],
                attempt: None,
            },
            error: None,
            read_duration: Duration::ZERO,
        };
        let unit_id = app.config.device.unit_id;
        app.background_task = None;

        app.apply_refresh_result(result(unit_id.wrapping_add(1)));
        assert!(
            app.read_log.is_empty(),
            "values of the other unit are dropped"
        );
        assert_eq!(app.stats().reads.ok, 0, "and so are its stats");
        assert_matches!(
            app.background_task,
            Some(BackgroundTask::Refresh(_)),
            "the current unit is read right away"
        );

        app.apply_refresh_result(result(unit_id));
        assert_eq!(app.read_log[&cell].value, 7);
        assert_eq!(app.stats().reads.ok, 1);
    }
}
