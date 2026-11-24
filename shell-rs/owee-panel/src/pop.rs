//! Ventanitas (popovers) del panel: calendario, deslizadores de volumen y brillo, y redes WiFi.
//! Regla de siempre: nada bloquea la interfaz; lo lento (red, Bluetooth) corre en otro hilo y vuelve por un canal.
use gtk4::prelude::*;
use gtk4::{glib, Align, Button, Calendar, Label, ListBox, Orientation, PasswordEntry, Popover, Scale};
use std::{cell::{Cell, RefCell}, rc::Rc, time::Duration};

/// Popover con un deslizador de 0 a 100 (y, si se pide, un botón extra como «Silenciar»).
pub struct Slider {
    pub pop: Popover,
    scale: Scale,
    guard: Rc<Cell<bool>>,
    pub extra: Option<Button>,
}

impl Slider {
    pub fn new(min: f64, send: fn(u32), extra: Option<&str>) -> Slider {
        let pop = Popover::new();
        let col = gtk4::Box::new(Orientation::Vertical, 8);
        col.set_margin_top(4);
        col.set_margin_bottom(4);
        let scale = Scale::with_range(Orientation::Horizontal, min, 100.0, 1.0);
        scale.set_width_request(220);
        scale.set_draw_value(true);
        scale.set_value_pos(gtk4::PositionType::Right);
        col.append(&scale);
        let extra = extra.map(|t| {
            let b = Button::with_label(t);
            col.append(&b);
            b
        });
        pop.set_child(Some(&col));
        let guard = Rc::new(Cell::new(false));
        let pending = Rc::new(Cell::new(false));
        {
            let guard = guard.clone();
            scale.connect_value_changed(move |s| {
                // Los cambios que vienen del sistema no se reenvían; los del usuario se agrupan cada 80 ms.
                if guard.get() || pending.replace(true) {
                    return;
                }
                let (s, pending) = (s.clone(), pending.clone());
                glib::timeout_add_local_once(Duration::from_millis(80), move || {
                    pending.set(false);
                    send(s.value().round() as u32);
                });
            });
        }
        Slider { pop, scale, guard, extra }
    }

    /// Pone el valor que informa el sistema sin que se vuelva a enviar.
    pub fn set(&self, v: u32) {
        self.guard.set(true);
        self.scale.set_value(v as f64);
        self.guard.set(false);
    }
}

/// Calendario del mes (se abre en el día de hoy).
pub fn calendar() -> Popover {
    let pop = Popover::new();
    let cal = Calendar::new();
    pop.set_child(Some(&cal));
    pop.connect_show(move |_| {
        if let Ok(now) = glib::DateTime::now_local() {
            cal.select_day(&now);
        }
    });
    pop
}

// ---- Red ----

use owee_pal::{Bluetooth, Network, WifiNetwork as Wifi};

enum Msg {
    List(Vec<Wifi>),
    Status(String),
}

fn scan() -> Result<Vec<Wifi>, String> {
    owee_pal::system().wifi_scan().map_err(|e| e.to_string())
}

/// Popover de red: conexión actual, lista de WiFi visibles y, para una red con clave nueva, un campo de contraseña.
pub fn network() -> (Popover, Label) {
    let pop = Popover::new();
    let col = gtk4::Box::new(Orientation::Vertical, 6);
    col.set_width_request(280);
    let current = Label::new(Some(&crate::i18n::tr("Sin conexión")));
    current.set_halign(Align::Start);
    current.add_css_class("heading");
    let status = Label::new(None);
    status.set_halign(Align::Start);
    status.add_css_class("dim");
    let list = ListBox::new();
    let pass_row = gtk4::Box::new(Orientation::Horizontal, 6);
    let pass = PasswordEntry::new();
    pass.set_hexpand(true);
    pass.set_show_peek_icon(true);
    let go = Button::with_label(&crate::i18n::tr("Conectar"));
    pass_row.append(&pass);
    pass_row.append(&go);
    pass_row.set_visible(false);
    let pass_w = pass.clone();
    col.append(&current);
    col.append(&list);
    col.append(&pass_row);
    col.append(&status);
    pop.set_child(Some(&col));

    let (tx, rx) = async_channel::unbounded::<Msg>();
    let nets: Rc<RefCell<Vec<Wifi>>> = Rc::new(RefCell::new(vec![]));
    let chosen: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

    // Conectar: otro hilo; el resultado vuelve como Msg::Status.
    let connect = {
        let tx = tx.clone();
        move |ssid: String, password: Option<String>, saved: bool| {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let msg = match owee_pal::system().wifi_connect(&ssid, password.as_deref(), saved) {
                    Ok(()) => "Conectado".to_string(),
                    Err(e) => e.to_string(),
                };
                let _ = tx.send_blocking(Msg::Status(msg));
            });
        }
    };

    {
        let (nets, chosen, pass_row, status, connect) = (nets.clone(), chosen.clone(), pass_row.clone(), status.clone(), connect.clone());
        list.connect_row_activated(move |_, row| {
            let Some(w) = nets.borrow().get(row.index() as usize).cloned() else { return };
            if w.in_use {
                return;
            }
            if w.saved || !w.secure {
                pass_row.set_visible(false);
                status.set_text(&crate::i18n::tr_args("Conectando a {0}…", &[&w.ssid]));
                connect(w.ssid, None, w.saved);
            } else {
                *chosen.borrow_mut() = Some(w.ssid.clone());
                status.set_text(&crate::i18n::tr_args("Contraseña de {0}", &[&w.ssid]));
                pass_row.set_visible(true);
                pass.grab_focus();
            }
        });
    }
    {
        let (chosen, status, pass_e) = (chosen.clone(), status.clone(), pass_w.clone());
        let send = move || {
            if let Some(ssid) = chosen.borrow().clone() {
                status.set_text(&crate::i18n::tr_args("Conectando a {0}…", &[&ssid]));
                // La clave viaja como argumento de nmcli (visible un instante en `ps` para otros usuarios de este equipo).
                connect(ssid, Some(pass_e.text().to_string()), false);
                pass_e.set_text("");
            }
        };
        let send2 = send.clone();
        go.connect_clicked(move |_| send());
        pass_w.connect_activate(move |_| send2());
    }

    // Al abrir: buscar redes en otro hilo.
    {
        let (tx, status) = (tx.clone(), status.clone());
        pop.connect_show(move |_| {
            status.set_text(&crate::i18n::tr("Buscando redes…"));
            let tx = tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send_blocking(match scan() {
                    Ok(l) => Msg::List(l),
                    Err(e) => Msg::Status(e),
                });
            });
        });
    }
    glib::spawn_future_local(async move {
        while let Ok(m) = rx.recv().await {
            match m {
                Msg::Status(s) => status.set_text(&s),
                Msg::List(l) => {
                    while let Some(c) = list.first_child() {
                        list.remove(&c);
                    }
                    status.set_text(&if l.is_empty() { crate::i18n::tr("No se ven redes WiFi") } else { String::new() });
                    for w in &l {
                        let row = gtk4::Box::new(Orientation::Horizontal, 8);
                        row.append(&gtk4::Image::from_icon_name(if w.secure { "network-wireless-encrypted-symbolic" } else { "network-wireless-symbolic" }));
                        let name = Label::new(Some(&w.ssid));
                        name.set_hexpand(true);
                        name.set_halign(Align::Start);
                        row.append(&name);
                        let info = Label::new(Some(&if w.in_use { "conectada".to_string() } else { format!("{}%", w.signal) }));
                        info.add_css_class("dim");
                        row.append(&info);
                        list.append(&row);
                    }
                    *nets.borrow_mut() = l;
                }
            }
        }
    });
    (pop, current)
}


// ---- Bluetooth ----

enum BtMsg {
    Devices(Result<(bool, Vec<owee_pal::BtDevice>), String>),
}

/// Popover de Bluetooth: interruptor y dispositivos emparejados (clic = conectar/desconectar). Emparejar uno nuevo: Ajustes → Bluetooth.
pub fn bluetooth() -> Popover {
    let pop = Popover::new();
    let col = gtk4::Box::new(Orientation::Vertical, 6);
    col.set_width_request(260);
    let head = gtk4::Box::new(Orientation::Horizontal, 8);
    let title = Label::new(Some(&crate::i18n::tr("Bluetooth")));
    title.add_css_class("heading");
    title.set_hexpand(true);
    title.set_halign(Align::Start);
    let sw = gtk4::Switch::new();
    head.append(&title);
    head.append(&sw);
    let list = ListBox::new();
    let status = Label::new(None);
    status.set_halign(Align::Start);
    status.add_css_class("dim");
    col.append(&head);
    col.append(&list);
    col.append(&status);
    pop.set_child(Some(&col));

    let (tx, rx) = async_channel::unbounded::<BtMsg>();
    let devs: Rc<RefCell<Vec<owee_pal::BtDevice>>> = Rc::new(RefCell::new(vec![]));
    let refresh = {
        let tx = tx.clone();
        move || {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let bt = owee_pal::system();
                let r = bt.powered().and_then(|p| bt.devices().map(|d| (p, d))).map_err(|e| match e {
                    owee_pal::Error::Unsupported => "Este equipo no tiene Bluetooth".to_string(),
                    e => e.to_string(),
                });
                let _ = tx.send_blocking(BtMsg::Devices(r));
            });
        }
    };
    let updating = Rc::new(std::cell::Cell::new(false));
    {
        let (refresh, updating) = (refresh.clone(), updating.clone());
        sw.connect_state_set(move |_, on| {
            if !updating.get() {
                let refresh = refresh.clone();
                std::thread::spawn(move || {
                    let _ = owee_pal::system().set_powered(on);
                    std::thread::sleep(std::time::Duration::from_millis(400));
                });
                glib::timeout_add_local_once(std::time::Duration::from_millis(700), move || refresh());
            }
            glib::Propagation::Proceed
        });
    }
    {
        let (devs, status, refresh) = (devs.clone(), status.clone(), refresh.clone());
        list.connect_row_activated(move |_, row| {
            let Some(d) = devs.borrow().get(row.index() as usize).cloned() else { return };
            status.set_text(&format!("{} {}…", if d.connected { "Desconectando" } else { "Conectando a" }, d.name));
            let refresh = refresh.clone();
            std::thread::spawn(move || {
                let bt = owee_pal::system();
                let _ = if d.connected { bt.disconnect(&d.address) } else { bt.connect(&d.address) };
            });
            glib::timeout_add_local_once(std::time::Duration::from_millis(2500), move || refresh());
        });
    }
    {
        let (status, refresh) = (status.clone(), refresh.clone());
        pop.connect_show(move |_| {
            status.set_text(&crate::i18n::tr("Buscando…"));
            refresh();
        });
    }
    glib::spawn_future_local(async move {
        while let Ok(BtMsg::Devices(r)) = rx.recv().await {
            while let Some(c) = list.first_child() {
                list.remove(&c);
            }
            match r {
                Err(e) => {
                    sw.set_sensitive(false);
                    status.set_text(&e);
                }
                Ok((on, d)) => {
                    sw.set_sensitive(true);
                    updating.set(true);
                    sw.set_active(on);
                    sw.set_state(on);
                    updating.set(false);
                    status.set_text(&if !on { crate::i18n::tr("Apagado") } else if d.is_empty() { crate::i18n::tr("Sin dispositivos emparejados (Ajustes → Bluetooth)") } else { String::new() });
                    if on {
                        for x in &d {
                            let row = gtk4::Box::new(Orientation::Horizontal, 8);
                            row.append(&gtk4::Image::from_icon_name("bluetooth-active-symbolic"));
                            let n = Label::new(Some(&x.name));
                            n.set_hexpand(true);
                            n.set_halign(Align::Start);
                            row.append(&n);
                            let i = Label::new(Some(if x.connected { "conectado" } else { "" }));
                            i.add_css_class("dim");
                            row.append(&i);
                            list.append(&row);
                        }
                        *devs.borrow_mut() = d;
                    }
                }
            }
        }
    });
    pop
}
