//! Bandeja de aplicaciones: anfitrión del protocolo StatusNotifierItem (Qt/KDE, Electron, Telegram, Steam...).
//! El panel es dueño del nombre `org.kde.StatusNotifierWatcher` en el bus de sesión; cada app registra su icono y aquí se dibuja.
//! Clic izquierdo = Activate, central = SecondaryActivate, derecho = ContextMenu (el menú lo dibuja la propia app; no se dibuja dbusmenu).
//! Todo D-Bus va en hilos propios con la interfaz sin esperar: una app colgada nunca bloquea el panel.
//! (StatusNotifierItem es un protocolo de freedesktop, no algo exclusivo de Linux: por eso vive aquí y no en owee-pal.)
use gtk4::prelude::*;
use gtk4::{gdk, glib};
use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use zbus::{
    blocking::{Connection, Proxy},
    message::Header,
    object_server::SignalEmitter,
};

const SIZE: i32 = 18;

enum Icon {
    Name(String),
    Pixmap { w: i32, h: i32, rgba: Vec<u8> },
    None,
}

enum Msg {
    Update { key: String, bus: String, path: String, icon: Icon, title: String },
    Remove { key: String },
}

struct Watcher {
    items: Arc<Mutex<Vec<String>>>,
    tx: async_channel::Sender<Msg>,
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    async fn register_status_notifier_item(&self, service: &str, #[zbus(header)] hdr: Header<'_>, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) {
        let sender = hdr.sender().map(|s| s.to_string()).unwrap_or_default();
        // Algunas apps pasan solo la ruta (y el nombre es el remitente); otras el nombre del servicio.
        let (bus, path) = if service.starts_with('/') { (sender, service.to_string()) } else { (service.to_string(), "/StatusNotifierItem".to_string()) };
        if bus.is_empty() {
            return;
        }
        let key = format!("{bus}{path}");
        {
            let mut v = self.items.lock().unwrap();
            if v.contains(&key) {
                return;
            }
            v.push(key.clone());
        }
        let _ = Self::status_notifier_item_registered(&emitter, &key).await;
        spawn_item(key, bus, path, self.tx.clone());
    }
    fn register_status_notifier_host(&self, _service: &str) {}
    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.items.lock().unwrap().clone()
    }
    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
    #[zbus(signal)]
    async fn status_notifier_item_registered(emitter: &SignalEmitter<'_>, service: &str) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn status_notifier_item_unregistered(emitter: &SignalEmitter<'_>, service: &str) -> zbus::Result<()>;
}

fn read(conn: &Connection, bus: &str, path: &str) -> Option<(Icon, String)> {
    let p = Proxy::new(conn, bus.to_string(), path.to_string(), "org.kde.StatusNotifierItem").ok()?;
    let title: String = p.get_property("Title").unwrap_or_default();
    let name: String = p.get_property("IconName").unwrap_or_default();
    if !name.is_empty() {
        return Some((Icon::Name(name), title));
    }
    // Sin nombre de icono: se usa el mapa de píxeles más grande (ARGB32 en orden de red → RGBA).
    let pix: Vec<(i32, i32, Vec<u8>)> = p.get_property("IconPixmap").unwrap_or_default();
    let best = pix.into_iter().max_by_key(|(w, _, _)| *w);
    Some(match best {
        Some((w, h, d)) if w > 0 && h > 0 && d.len() >= (w * h * 4) as usize => {
            let mut rgba = Vec::with_capacity(d.len());
            for c in d.chunks_exact(4) {
                rgba.extend_from_slice(&[c[1], c[2], c[3], c[0]]);
            }
            (Icon::Pixmap { w, h, rgba }, title)
        }
        _ => (Icon::None, title),
    })
}

/// Un hilo por icono: lo lee al empezar y otra vez cuando la app avisa de que cambió (señales «New…»).
fn spawn_item(key: String, bus: String, path: String, tx: async_channel::Sender<Msg>) {
    thread::spawn(move || {
        let Ok(conn) = Connection::session() else { return };
        let send = |conn: &Connection| {
            if let Some((icon, title)) = read(conn, &bus, &path) {
                let _ = tx.send_blocking(Msg::Update { key: key.clone(), bus: bus.clone(), path: path.clone(), icon, title });
            }
        };
        send(&conn);
        let Ok(p) = Proxy::new(&conn, bus.clone(), path.clone(), "org.kde.StatusNotifierItem") else { return };
        let Ok(signals) = p.receive_all_signals() else { return };
        for s in signals {
            if s.header().member().map(|m| m.as_str().starts_with("New")).unwrap_or(false) {
                send(&conn);
            }
        }
    });
}

fn call(bus: String, path: String, method: &'static str) {
    thread::spawn(move || {
        if let Ok(conn) = Connection::session() {
            if let Ok(p) = Proxy::new(&conn, bus, path, "org.kde.StatusNotifierItem") {
                let _ = p.call_method(method, &(0i32, 0i32));
            }
        }
    });
}

fn texture(w: i32, h: i32, rgba: &[u8]) -> gdk::Texture {
    gdk::MemoryTexture::new(w, h, gdk::MemoryFormat::R8g8b8a8, &glib::Bytes::from(rgba), (w * 4) as usize).upcast()
}

/// Empieza a servir la bandeja y dibuja los iconos dentro de `holder`.
pub fn start(holder: &gtk4::Box) {
    let (tx, rx) = async_channel::unbounded::<Msg>();
    let items: Arc<Mutex<Vec<String>>> = Default::default();
    {
        let (items, tx) = (items.clone(), tx.clone());
        thread::spawn(move || loop {
            let built = zbus::blocking::connection::Builder::session()
                .and_then(|b| b.name("org.kde.StatusNotifierWatcher"))
                .and_then(|b| b.serve_at("/StatusNotifierWatcher", Watcher { items: items.clone(), tx: tx.clone() }))
                .and_then(|b| b.build());
            match built {
                Ok(conn) => {
                    // Cuando una app cierra su conexión, su icono se retira.
                    if let Ok(dbus) = zbus::blocking::fdo::DBusProxy::new(&conn) {
                        if let Ok(changes) = dbus.receive_name_owner_changed() {
                            for c in changes {
                                let Ok(a) = c.args() else { continue };
                                if a.new_owner().is_none() {
                                    let gone: Vec<String> = {
                                        let mut v = items.lock().unwrap();
                                        let (g, k): (Vec<String>, Vec<String>) = v.drain(..).partition(|k| k.starts_with(&format!("{}/", a.name())));
                                        *v = k;
                                        g
                                    };
                                    for key in gone {
                                        let _ = tx.send_blocking(Msg::Remove { key });
                                    }
                                }
                            }
                        }
                    }
                }
                // Otro programa ya es el vigilante (p. ej. el panel de Python): no se pelea por el nombre; se reintenta más tarde.
                Err(_) => thread::sleep(Duration::from_secs(30)),
            }
        });
    }
    let holder = holder.clone();
    glib::spawn_future_local(async move {
        let mut buttons: Vec<(String, gtk4::Button)> = vec![];
        while let Ok(m) = rx.recv().await {
            match m {
                Msg::Remove { key } => {
                    buttons.retain(|(k, b)| {
                        if *k == key {
                            holder.remove(b);
                            false
                        } else {
                            true
                        }
                    });
                }
                Msg::Update { key, bus, path, icon, title } => {
                    let img = gtk4::Image::new();
                    img.set_pixel_size(SIZE);
                    match &icon {
                        Icon::Name(n) if n.starts_with('/') => img.set_from_file(Some(n)),
                        Icon::Name(n) => img.set_icon_name(Some(n)),
                        Icon::Pixmap { w, h, rgba } => img.set_paintable(Some(&texture(*w, *h, rgba))),
                        Icon::None => img.set_icon_name(Some("application-x-executable-symbolic")),
                    }
                    let existing = buttons.iter().find(|(k, _)| *k == key).map(|(_, b)| b.clone());
                    let b = existing.unwrap_or_else(|| {
                        let b = gtk4::Button::new();
                        b.add_css_class("tray");
                        let (bus2, path2) = (bus.clone(), path.clone());
                        b.connect_clicked(move |_| call(bus2.clone(), path2.clone(), "Activate"));
                        for (button, method) in [(2u32, "SecondaryActivate"), (3u32, "ContextMenu")] {
                            let g = gtk4::GestureClick::new();
                            g.set_button(button);
                            let (bus2, path2) = (bus.clone(), path.clone());
                            g.connect_released(move |_, _, _, _| call(bus2.clone(), path2.clone(), method));
                            b.add_controller(g);
                        }
                        holder.append(&b);
                        buttons.push((key.clone(), b.clone()));
                        b
                    });
                    b.set_child(Some(&img));
                    b.set_tooltip_text(if title.is_empty() { None } else { Some(&title) });
                }
            }
        }
    });
}
