use mtui::api::ApiState;
use mtui::app::{App, CommStats, RegisterMap};
use mtui::config::Config;
use mtui::handler::handle_paste;
use mtui::modbus::{DeviceConfig, ModbusDevice};
use mtui::state::MessageKind;
use mtui::writes_log::WritesLogState;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::{Frame, Terminal};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const DUMP: &str = "type,address,time,u16\ninput,0,12:00:00.000,1\ninput,1,12:00:00.000,2\n";

pub struct ScratchDir(PathBuf);

impl ScratchDir {
    pub fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mtui-it-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        Self(dir)
    }

    pub fn path(&self, file: &str) -> PathBuf {
        self.0.join(file)
    }

    pub fn write(&self, file: &str, content: &str) -> String {
        let path = self.path(file);
        std::fs::write(&path, content).expect("scratch file");
        path.to_string_lossy().into_owned()
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn buffer_rows(buffer: &Buffer) -> Vec<String> {
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer.cell((x, y)).map_or(" ", |c| c.symbol()))
                .collect()
        })
        .collect()
}

pub fn draw_rows(width: u16, height: u16, draw: impl FnOnce(&mut Frame)) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(draw).unwrap();
    buffer_rows(terminal.backend().buffer())
}

pub async fn app() -> App {
    App::boot(Config::default(), String::new()).await
}

pub fn screen(app: &mut App) -> String {
    draw_rows(120, 40, |frame| mtui::tui::render(app, frame)).join("\n")
}

pub fn paste(app: &mut App, text: &str) {
    handle_paste(text.to_string(), app);
}

pub fn snapshot_len(app: &App) -> Option<usize> {
    app.diff_view().map(|d| d.snapshot.len())
}

pub fn warning(app: &App) -> String {
    let status = app.read().status.as_ref().expect("a status is shown");
    assert_eq!(status.kind, MessageKind::Warn, "{}", status.text);
    status.text.clone()
}

pub async fn settle_until(app: &mut App, done: impl Fn(&App) -> bool, what: &str) {
    for _ in 0..500 {
        app.complete_background_task();
        if done(app) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("{what} never finished");
}

pub async fn mock_state() -> ApiState {
    let device = ModbusDevice::new(&DeviceConfig::default()).await.unwrap();
    ApiState {
        device: Arc::new(Mutex::new(Some(device))),
        bound: Arc::new(AtomicU16::new(0)),
        writes_log: Arc::new(Mutex::new(WritesLogState::default())),
        read_only: Arc::new(AtomicBool::new(false)),
        allow_unit_id: Arc::new(AtomicBool::new(false)),
        allow_raw: Arc::new(AtomicBool::new(false)),
        allow_mcp: Arc::new(AtomicBool::new(false)),
        registers: Arc::new(Mutex::new(RegisterMap::default())),
        status: Arc::new(AtomicU8::new(0)),
        bind: Arc::new(AtomicU8::new(0)),
        stats: Arc::new(Mutex::new(CommStats::default())),
    }
}
