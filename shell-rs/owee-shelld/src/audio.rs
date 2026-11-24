//! Volumen: adaptador entre owee-pal (`Audio`) y los eventos del demonio.
use crate::Shared;
use owee_ipc::Event;
use owee_pal::{Audio, AudioState};
use std::{sync::Arc, thread};

fn ev(s: AudioState) -> Event {
    Event::Audio { volume: s.volume, muted: s.muted }
}

pub fn read() -> Option<Event> {
    owee_pal::system().state().ok().map(ev)
}

pub fn set_volume(percent: u32) {
    let _ = owee_pal::system().set_volume(percent);
}

pub fn toggle_mute() {
    let _ = owee_pal::system().toggle_mute();
}

/// Hilo propio: publica el volumen al empezar y en cada cambio.
pub fn watch(sh: Arc<Shared>) {
    thread::spawn(move || owee_pal::system().watch(&mut |s| sh.publish(ev(s))));
}
