use super::App;
#[cfg(not(target_arch = "wasm32"))]
use super::dropped::dropped_dump;
use crate::config::Column;
use crate::constants::{NO_VALUE, message};
use crate::custom::CustomCell;
use crate::interpretator::{RowSegment, following};
use crate::num_ops::step_hscroll;
use crate::register::RegisterCell;
use crate::snapshot::{
    self, Diff, DiffLine, DiffMark, DiffRow, Snapshot, SnapshotEntry, SnapshotError,
};
use crate::state::{DiffViewParams, State, StatusMessage};
use chrono::{DateTime, Utc};

pub(super) enum PastedDump {
    Snapshot(Snapshot),
    Invalid(String),
    Other,
}

impl App {
    pub const fn diff_view(&self) -> Option<&DiffViewParams> {
        match &self.state {
            State::Diff(d) => Some(d),
            _ => None,
        }
    }

    pub const fn diff_view_mut(&mut self) -> Option<&mut DiffViewParams> {
        match &mut self.state {
            State::Diff(d) => Some(d),
            _ => None,
        }
    }

    pub fn paste_text(&mut self, text: &str) {
        if self.import_text(text) {
            return;
        }
        match self.pasted_dump(text) {
            PastedDump::Snapshot(snapshot) => self.open_diff_view(snapshot),
            PastedDump::Invalid(reason) => self.set_read_status(StatusMessage::warn(reason)),
            PastedDump::Other => {
                self.set_read_status(StatusMessage::warn(message::PASTE_NOT_REGISTERS));
            }
        }
    }

    pub fn paste_into_diff_view(&mut self, text: &str) {
        match self.pasted_dump(text) {
            PastedDump::Snapshot(snapshot) => {
                log::info!(
                    "Replaced the diff snapshot | {} register(s)",
                    snapshot.len()
                );
                if let Some(d) = self.diff_view_mut() {
                    d.snapshot = snapshot;
                    d.top = 0;
                    d.h_offset = 0;
                }
                self.rediff();
            }
            PastedDump::Invalid(reason) => log::warn!("Paste ignored | {reason}"),
            PastedDump::Other => {}
        }
    }

    fn pasted_dump(&self, text: &str) -> PastedDump {
        let mode = self.interpreter.address_mode();
        let order = self.config.device.word_order;
        match snapshot::parse_dump(text, mode, order) {
            Ok(snapshot) => PastedDump::Snapshot(snapshot),
            Err(SnapshotError::NotADump) => dropped_dump(text, mode, order),
            Err(error) => PastedDump::Invalid(error.to_string()),
        }
    }

    pub fn open_diff_view(&mut self, snapshot: Snapshot) {
        log::info!(
            "Opened a diff | {} register(s) in the snapshot",
            snapshot.len()
        );
        let diff = self.diff_of(&snapshot);
        let previous = std::mem::take(self.read_mut());
        self.state = State::Diff(DiffViewParams {
            snapshot,
            diff,
            top: 0,
            h_offset: 0,
            changed_only: false,
            previous,
        });
    }

    pub fn close_diff_view(&mut self) {
        let previous = match &mut self.state {
            State::Diff(d) => std::mem::take(&mut d.previous),
            _ => return,
        };
        self.state = State::Read(previous);
    }

    pub const fn diff_toggle_changed(&mut self) {
        if let Some(d) = self.diff_view_mut() {
            d.changed_only.toggle();
            d.top = 0;
        }
    }

    pub fn rediff(&mut self) {
        let Some(diff) = self.diff_view().map(|d| self.diff_of(&d.snapshot)) else {
            return;
        };
        if let Some(d) = self.diff_view_mut() {
            d.diff = diff;
        }
    }

    pub fn diff_scroll(&mut self, delta: isize) {
        let visible = self.layout.visible_rows.max(1) as usize;
        if let Some(d) = self.diff_view_mut() {
            let max_top = d.diff.rows(d.changed_only).len().saturating_sub(visible);
            d.top = d.top.min(max_top).saturating_add_signed(delta).min(max_top);
        }
    }

    pub fn diff_hscroll(&mut self, right: bool) {
        let max = self.layout.h_max_offset;
        if let Some(d) = self.diff_view_mut() {
            d.h_offset = step_hscroll(d.h_offset, max, right);
        }
    }

    fn diff_of(&self, snapshot: &Snapshot) -> Diff {
        Diff::new(snapshot, |cell| self.cell_value(cell))
    }

    pub fn diff_lines(
        &self,
        snapshot: &Snapshot,
        rows: &[DiffRow],
        now: DateTime<Utc>,
    ) -> Vec<DiffLine> {
        rows.iter()
            .map(|&row| self.diff_line(snapshot, row, now))
            .collect()
    }

    fn diff_line(&self, snapshot: &Snapshot, row: DiffRow, now: DateTime<Utc>) -> DiffLine {
        let DiffRow { cell, mark } = row;
        let current = || self.cell_row(cell, now).map(|(text, _)| text);
        let recorded = || {
            snapshot
                .get(&cell)
                .map(|entry| self.snapshot_row(snapshot, cell, entry))
        };
        let placeholder = || self.interpreter.placeholder(cell.1, self.label(cell));
        let (text, other) = match mark {
            DiffMark::Same => (current(), None),
            DiffMark::Unread => (None, None),
            DiffMark::Before => (recorded(), current()),
            DiffMark::After => (current(), recorded()),
        };
        let text = text.unwrap_or_else(placeholder);
        let emphasis = other.map_or_default(|other| self.differing_segments(&text, &other));
        DiffLine {
            mark,
            cell,
            text,
            emphasis,
        }
    }

    fn snapshot_row(
        &self,
        snapshot: &Snapshot,
        cell: RegisterCell,
        entry: &SnapshotEntry,
    ) -> String {
        let (kind, addr) = cell;
        let at = |address: u16| snapshot.get(&(kind, address)).map(|e| e.value);
        let custom = self
            .custom_value(cell, entry.value, &at)
            .and_then(CustomCell::value);
        self.interpreter.format_row(
            cell,
            entry.value,
            following(addr, self.interpreter.lookahead(), at),
            entry.time.as_deref().unwrap_or(NO_VALUE),
            None,
            custom.as_deref(),
            self.label(cell),
        )
    }

    fn differing_segments(&self, text: &str, other: &str) -> Vec<RowSegment> {
        self.interpreter
            .row_segments()
            .into_iter()
            .filter(|segment| {
                segment.name != Column::Time.name() && segment.text(text) != segment.text(other)
            })
            .collect()
    }
}

#[cfg(target_arch = "wasm32")]
const fn dropped_dump(
    _: &str,
    _: crate::config::AddressMode,
    _: crate::modbus::WordOrder,
) -> PastedDump {
    PastedDump::Other
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use crate::app::{App, settle_until};
    use crate::config::Config;
    use crate::register::{RegisterCell, RegisterType};
    use crate::snapshot::{Snapshot, SnapshotEntry, parse_dump};
    use chrono::Utc;

    const VOLTAGE: RegisterCell = (RegisterType::Input, 0);
    const UNREAD: RegisterCell = (RegisterType::Input, 300);

    async fn read_app() -> App {
        let mut app = App::boot(Config::demo(), String::new()).await;
        app.read_mut().register_type = RegisterType::Input;
        app.refresh();
        settle_until(&mut app, |app| app.background_task.is_none(), "read").await;
        app
    }

    fn dumped(app: &App) -> Snapshot {
        parse_dump(
            &app.dump_csv(Utc::now()),
            app.interpreter.address_mode(),
            app.config.device.word_order,
        )
        .unwrap()
    }

    fn snapshot_with_changes(app: &App) -> Snapshot {
        let mut snapshot = dumped(app);
        snapshot.get_mut(&VOLTAGE).unwrap().value = 1234;
        snapshot.insert(
            UNREAD,
            SnapshotEntry {
                value: 7,
                time: None,
            },
        );
        snapshot
    }

    #[tokio::test]
    async fn scrolling_stops_once_the_last_line_reaches_the_bottom() {
        let mut app = read_app().await;
        let snapshot = snapshot_with_changes(&app);
        let len = app.diff_of(&snapshot).rows(false).len();
        app.open_diff_view(snapshot);
        app.layout.visible_rows = 4;

        app.diff_scroll(-3);
        assert_eq!(app.diff_view().unwrap().top, 0);
        app.diff_scroll(isize::MAX);
        assert_eq!(app.diff_view().unwrap().top, len - 4);
        app.diff_scroll(-1);
        assert_eq!(app.diff_view().unwrap().top, len - 5);

        app.diff_toggle_changed();
        let d = app.diff_view().unwrap();
        assert!(d.changed_only);
        assert_eq!(d.top, 0, "switching tabs starts from the top");
    }
}
