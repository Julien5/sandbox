fn setup_log() {
    use std::io::Write;
    let mut builder =
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("trace"));
    let rust_log = std::env::var("RUST_LOG").unwrap_or_default();
    for target in ["pulseaudio", "mio"] {
        if !rust_log.contains(target) {
            builder.filter_module(target, log::LevelFilter::Off);
        }
    }
    let _ = builder
        .format(|buf, record| {
            writeln!(
                buf,
                "{} [{}] - {}",
                chrono::Local::now().format("%H:%M:%S:%3f"),
                record.level(),
                record.args()
            )
        })
        .try_init();
}

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use backend::{
    backend::Backend,
    event::{FrontendEvent, MidiEvent},
};
use clap::Parser;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    terminal,
};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    wavefile: Option<String>,
}

struct RawMode(bool);

impl RawMode {
    fn new() -> Self {
        Self(terminal::enable_raw_mode().is_ok())
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        if self.0 {
            let _ = terminal::disable_raw_mode();
        }
    }
}

fn key_pressed(raw: &RawMode) -> Option<KeyCode> {
    if !raw.0 {
        std::thread::sleep(Duration::from_millis(100));
        return None;
    }
    match event::poll(Duration::from_millis(100)) {
        Ok(true) => {
            if let Ok(Event::Key(key)) = event::read() {
                if key.kind == KeyEventKind::Press {
                    return Some(key.code);
                }
            }
        }
        _ => {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    None
}

fn char_to_freq(c: &char) -> f32 {
    let mut table = BTreeMap::new();
    for a in ['a', 's', 'd', 'f', 'g'] {
        table.insert(a, 300.0 + 100.0 * (table.len() as f32));
    }
    *table.get(&c).unwrap_or(&200.0)
}

fn frontend_event_from_key(code: &KeyCode) -> Option<FrontendEvent> {
    match code {
        KeyCode::Char(c) => {
            return Some(FrontendEvent {
                event: backend::event::FrontendEvents::ChangeFrequency(char_to_freq(c)),
            });
        }
        _ => {}
    }
    None
}

fn main() {
    setup_log();
    let cli = Cli::parse();
    let mut backend = backend::backend::Backend::new();

    let event_sender =
        Arc::new(|_event: MidiEvent| { /*log::trace!("midi event: {}", event.note_name)*/ });
    let error_sender = Arc::new(|msg: String| log::error!("midi error: {msg}"));

    let list = Backend::list_midi_ports();
    if list.is_empty() {
        panic!("no port found");
    }
    for port in &list {
        log::info!("port {}:{}", port.name, port.id);
    }
    backend.select_midi_port(&list[1]);
    match &cli.wavefile {
        Some(path) => {
            backend.select_audio_file(&path);
        }
        None => {
            backend.select_audio_device();
        }
    }

    backend.open(event_sender, error_sender);
    log::trace!("audio stream running (press q to quit)");
    let raw = RawMode::new();
    loop {
        if backend.done() {
            break;
        }
        if let Some(code) = key_pressed(&raw) {
            if code == KeyCode::Char('q') {
                break;
            } else {
                if let Some(e) = frontend_event_from_key(&code) {
                    log::trace!("send event {:?}", e);
                    backend.send_event(e);
                } else {
                    log::trace!("no event");
                }
            }
        }
    }
    drop(raw);
    backend.disconnect();
    log::trace!("stream is done");
}
