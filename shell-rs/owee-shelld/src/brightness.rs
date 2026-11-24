//! Brillo: adaptador entre owee-pal (`Backlight`) y los eventos del demonio.
use owee_ipc::Event;
use owee_pal::{Backlight, Error};

pub fn read() -> Option<Event> {
    owee_pal::system().percent().ok().map(|percent| Event::Brightness { percent })
}

pub fn set(percent: u32) -> Result<(), String> {
    owee_pal::system().set_percent(percent).map_err(|e| match e {
        Error::Unsupported => "esta pantalla no tiene retroiluminación".to_string(),
        e => e.to_string(),
    })
}
