use super::{App, ReadEntry};
use crate::constants::message;
use crate::register::RegisterCell;
use crate::snapshot::{TYPE_COLUMN, csv_line};
use crate::state::{DumpParams, Popup, StatusMessage};
use chrono::{DateTime, Local, Utc};
use std::collections::BTreeMap;
use std::fs;

impl App {
    pub const fn read_log(&self) -> &BTreeMap<RegisterCell, ReadEntry> {
        &self.read_log
    }

    pub fn open_dump(&mut self) {
        self.read_mut().popup = Some(Popup::Dump(DumpParams::default()));
    }

    pub fn dump_csv(&self, now: DateTime<Utc>) -> String {
        let segments = self.interpreter.row_segments();
        let mut out = csv_line(
            std::iter::once(TYPE_COLUMN).chain(segments.iter().map(|segment| segment.name)),
        );
        for &cell in self.read_log.keys() {
            let Some((row, _)) = self.cell_row(cell, now) else {
                continue;
            };
            let fields: Vec<String> = segments.iter().map(|segment| segment.text(&row)).collect();
            out.push_str(&csv_line(
                std::iter::once(cell.0.name().to_lowercase().as_str())
                    .chain(fields.iter().map(String::as_str)),
            ));
        }
        out
    }

    fn dump_read_log(&self) -> StatusMessage {
        if self.read_log.is_empty() {
            return StatusMessage::info(message::NOTHING_TO_DUMP);
        }

        let now = Local::now();
        let read_now = Utc::now();
        let filename = super::file_name(
            &[
                "dump",
                &self.config.name,
                &now.format("%Y%m%d_%H%M%S").to_string(),
            ],
            "csv",
        );

        match fs::write(&filename, self.dump_csv(read_now)) {
            Ok(()) => StatusMessage::ok(format!("Saved to {filename}")),
            Err(e) => StatusMessage::err(format!("Dump failed: {e}")),
        }
    }

    pub fn commit_dump(&mut self) {
        let result = self.dump_read_log();
        if let Some(d) = self.popup_as_mut::<DumpParams>() {
            d.result = Some(result);
        }
    }
}
