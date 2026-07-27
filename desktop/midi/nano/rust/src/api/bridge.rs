use crate::frb_generated::StreamSink;
use nano_backend;
use std::sync::Arc;

#[flutter_rust_bridge::frb(sync)]
pub fn list_midi_ports() -> Vec<String> {
    nano_backend::midi::list_midi_ports()
}

pub fn connect_midi(port_index: u32) -> Result<String, String> {
    nano_backend::midi::connect_midi(port_index)
}

pub fn start_midi_event_stream(sink: StreamSink<String>) {
    let sender: nano_backend::midi::EventSender = Arc::new(move |msg| drop(sink.add(msg)));
    nano_backend::midi::start_midi_event_stream(sender);
}

pub fn disconnect_midi() {
    nano_backend::midi::disconnect_midi();
}
