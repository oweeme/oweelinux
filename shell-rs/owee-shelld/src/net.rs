//! Red: adaptador entre owee-pal (`Network`) y los eventos del demonio.
use crate::Shared;
use owee_ipc::Event;
use owee_pal::{LinkKind, Network};
use std::{sync::Arc, thread};

pub fn watch(sh: Arc<Shared>) {
    thread::spawn(move || {
        owee_pal::system().watch(&mut |s| {
            let kind = match s.kind {
                LinkKind::None => "none",
                LinkKind::Wifi => "wifi",
                LinkKind::Ethernet => "ethernet",
                LinkKind::Other => "other",
            };
            sh.publish(Event::Network { kind: kind.into(), name: s.name });
        })
    });
}
