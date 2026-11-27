//! Centro de notificaciones (historial de mako + «No molestar») y centro de control (Wi-Fi, Bluetooth, silencio, accesibilidad y accesos rápidos).
//! Todo lo externo (makoctl, nmcli, bluetoothctl) se llama en otro hilo: el panel nunca espera.
use crate::i18n::tr;
use gtk4::prelude::*;
use gtk4::{glib, Align, Label, ListBox, MenuButton, Orientation, Popover, ScrolledWindow};
use std::cell::Cell;
use std::process::Command;
use std::rc::Rc;

fn icon_button(candidates: &[&str], fallback: &str, tip: &str) -> MenuButton {
    let b = MenuButton::new();
    b.add_css_class("chip");
    b.set_tooltip_text(Some(tip));
    let theme = gtk4::IconTheme::for_display(&gtk4::gdk::Display::default().unwrap());
    match candidates.iter().find(|n| theme.has_icon(n)) {
        Some(n) => b.set_icon_name(n),
        None => b.set_label(fallback),
    }
    b
}

/// Ejecuta una orden en segundo plano y entrega su salida al hilo de la interfaz.
fn run_async(argv: Vec<String>, done: impl Fn(String) + 'static) {
    let (tx, rx) = async_channel::bounded::<String>(1);
    std::thread::spawn(move || {
        let out = Command::new(&argv[0]).args(&argv[1..]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
        let _ = tx.send_blocking(out);
    });
    glib::spawn_future_local(async move {
        if let Ok(s) = rx.recv().await { done(s); }
    });
}

fn fire(argv: &[&str]) {
    let v: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
    std::thread::spawn(move || { let _ = Command::new(&v[0]).args(&v[1..]).status(); });
}

struct Note { id: u32, summary: String, app: String, body: String }

/// `makoctl history` imprime «Notification N: resumen» y debajo «  App name: …», «  Body: …».
fn parse_history(txt: &str) -> Vec<Note> {
    let mut v: Vec<Note> = Vec::new();
    for l in txt.lines() {
        if let Some(r) = l.strip_prefix("Notification ") {
            if let Some((id, sum)) = r.split_once(':') {
                v.push(Note { id: id.trim().parse().unwrap_or(0), summary: sum.trim().to_string(), app: String::new(), body: String::new() });
            }
        } else if let Some(n) = v.last_mut() {
            let t = l.trim();
            if let Some(a) = t.strip_prefix("App name:") { n.app = a.trim().to_string(); }
            else if let Some(b) = t.strip_prefix("Body:") { n.body = b.trim().to_string(); }
        }
    }
    v.sort_by(|a, b| b.id.cmp(&a.id));
    v
}

pub fn notifications() -> MenuButton {
    let btn = icon_button(&["notification-symbolic", "preferences-system-notifications-symbolic", "bell-symbolic", "mail-unread-symbolic"], "🔔", &tr("Notificaciones"));
    let pop = Popover::new();
    let col = gtk4::Box::new(Orientation::Vertical, 8);
    col.set_margin_top(10); col.set_margin_bottom(10); col.set_margin_start(12); col.set_margin_end(12);
    col.set_size_request(340, -1);
    let head = gtk4::Box::new(Orientation::Horizontal, 8);
    let title = Label::new(Some(&tr("Notificaciones")));
    title.add_css_class("heading");
    title.set_hexpand(true);
    title.set_xalign(0.0);
    head.append(&title);
    let dnd_l = Label::new(Some(&tr("No molestar")));
    let dnd = gtk4::Switch::new();
    dnd.set_valign(Align::Center);
    head.append(&dnd_l);
    head.append(&dnd);
    col.append(&head);
    let list = ListBox::new();
    list.set_selection_mode(gtk4::SelectionMode::None);
    let empty = Label::new(Some(&tr("No hay notificaciones")));
    empty.add_css_class("dim");
    list.set_placeholder(Some(&empty));
    let sc = ScrolledWindow::builder().child(&list).min_content_height(120).max_content_height(380).propagate_natural_height(true).build();
    col.append(&sc);
    let clear = gtk4::Button::with_label(&tr("Borrar todo"));
    clear.set_halign(Align::End);
    col.append(&clear);
    pop.set_child(Some(&col));
    btn.set_popover(Some(&pop));

    let cleared = Rc::new(Cell::new(0u32));
    let seen = Rc::new(Cell::new(0u32));   // el número de notificación más alto visto en la última lectura
    let syncing = Rc::new(Cell::new(false));
    let refresh = {
        let (list, cleared, dnd, syncing, seen) = (list.clone(), cleared.clone(), dnd.clone(), syncing.clone(), seen.clone());
        move || {
            let (list, cleared, seen) = (list.clone(), cleared.clone(), seen.clone());
            run_async(vec!["makoctl".into(), "history".into()], move |txt| {
                while let Some(r) = list.row_at_index(0) { list.remove(&r); }
                let all = parse_history(&txt);
                if let Some(m) = all.first() { seen.set(m.id); }
                for n in all.into_iter().filter(|n| n.id > cleared.get()).take(30) {
                    let b = gtk4::Box::new(Orientation::Vertical, 2);
                    b.set_margin_top(6); b.set_margin_bottom(6);
                    let s = Label::new(Some(&n.summary));
                    s.set_xalign(0.0); s.set_wrap(true); s.add_css_class("heading");
                    b.append(&s);
                    if !n.body.is_empty() { let bl = Label::new(Some(&n.body)); bl.set_xalign(0.0); bl.set_wrap(true); b.append(&bl); }
                    if !n.app.is_empty() { let al = Label::new(Some(&n.app)); al.set_xalign(0.0); al.add_css_class("dim"); b.append(&al); }
                    list.append(&b);
                }
            });
            let (dnd, syncing) = (dnd.clone(), syncing.clone());
            run_async(vec!["makoctl".into(), "mode".into()], move |m| {
                syncing.set(true);
                dnd.set_active(m.lines().any(|l| l.trim() == "silencio"));
                syncing.set(false);
            });
        }
    };
    {
        let r = refresh.clone();
        pop.connect_show(move |_| r());
    }
    {
        let syncing = syncing.clone();
        dnd.connect_state_set(move |_, on| {
            if !syncing.get() { fire(&["makoctl", "mode", if on { "-a" } else { "-r" }, "silencio"]); }
            glib::Propagation::Proceed
        });
    }
    {
        let (cleared, list, seen) = (cleared.clone(), list.clone(), seen.clone());
        // los números de notificación solo crecen: «Borrar todo» oculta hasta el último visto
        clear.connect_clicked(move |_| {
            cleared.set(seen.get());
            fire(&["makoctl", "dismiss", "-a"]);
            while let Some(r) = list.row_at_index(0) { list.remove(&r); }
        });
    }
    btn
}

fn toggle(label: &str, active: bool, on_toggle: impl Fn(bool) + 'static) -> gtk4::ToggleButton {
    let t = gtk4::ToggleButton::with_label(&tr(label));
    t.set_active(active);
    t.set_hexpand(true);
    t.connect_toggled(move |t| on_toggle(t.is_active()));
    t
}

pub fn control_center() -> MenuButton {
    let btn = icon_button(&["emblem-system-symbolic", "preferences-system-symbolic", "view-more-symbolic", "open-menu-symbolic"], "⚙", &tr("Centro de control"));
    let pop = Popover::new();
    let col = gtk4::Box::new(Orientation::Vertical, 10);
    col.set_margin_top(12); col.set_margin_bottom(12); col.set_margin_start(14); col.set_margin_end(14);
    col.set_size_request(320, -1);
    let h = Label::new(Some(&tr("Centro de control")));
    h.add_css_class("heading"); h.set_xalign(0.0);
    col.append(&h);
    let sect = |t: &str| { let l = Label::new(Some(&tr(t))); l.add_css_class("dim"); l.set_xalign(0.0); l };

    // interruptores: el estado real se lee al abrir (nmcli, bluetoothctl, mako)
    let syncing = Rc::new(Cell::new(false));
    let row1 = gtk4::Box::new(Orientation::Horizontal, 8);
    let wifi = { let s = syncing.clone(); toggle("Wi-Fi", false, move |on| if !s.get() { fire(&["nmcli", "radio", "wifi", if on { "on" } else { "off" }]) }) };
    let bt = { let s = syncing.clone(); toggle("Bluetooth", false, move |on| if !s.get() { fire(&["bluetoothctl", "power", if on { "on" } else { "off" }]) }) };
    let dnd = { let s = syncing.clone(); toggle("No molestar", false, move |on| if !s.get() { fire(&["makoctl", "mode", if on { "-a" } else { "-r" }, "silencio"]) }) };
    for t in [&wifi, &bt, &dnd] { row1.append(t); }
    col.append(&row1);

    col.append(&sect("Accesibilidad"));
    let row2 = gtk4::Box::new(Orientation::Horizontal, 8);
    let kb = toggle("Teclado en pantalla", false, |on| {
        if on { fire(&["sh", "-c", "pgrep -x wvkbd-mobintl >/dev/null || exec wvkbd-mobintl -L 280"]); } else { fire(&["pkill", "-x", "wvkbd-mobintl"]); }
    });
    let orca = toggle("Lector de pantalla", false, |on| {
        if on { fire(&["sh", "-c", "pgrep -x orca >/dev/null || exec orca"]); } else { fire(&["pkill", "-x", "orca"]); }
    });
    row2.append(&kb); row2.append(&orca);
    col.append(&row2);

    col.append(&sect("Accesos rápidos"));
    let row3 = gtk4::Box::new(Orientation::Horizontal, 8);
    for (label, cmd) in [("Captura", vec!["/usr/libexec/owee/owee-shot"]), ("Grabar", vec!["/usr/libexec/owee/owee-shot", "--record"]), ("Bloquear", vec!["/usr/libexec/owee/owee-lock"]), ("Ajustes", vec!["/usr/libexec/owee/owee_settings.py"])] {
        let b = gtk4::Button::with_label(&tr(label));
        b.set_hexpand(true);
        let pop = pop.clone();
        b.connect_clicked(move |_| { pop.popdown(); fire(&cmd); });
        row3.append(&b);
    }
    col.append(&row3);
    pop.set_child(Some(&col));
    btn.set_popover(Some(&pop));

    {
        let (wifi, bt, dnd, kb, orca, syncing) = (wifi.clone(), bt.clone(), dnd.clone(), kb.clone(), orca.clone(), syncing.clone());
        pop.connect_show(move |_| {
            let (w, s) = (wifi.clone(), syncing.clone());
            run_async(vec!["nmcli".into(), "radio".into(), "wifi".into()], move |o| { s.set(true); w.set_active(o.trim() == "enabled"); s.set(false); });
            let (b, s) = (bt.clone(), syncing.clone());
            run_async(vec!["bluetoothctl".into(), "show".into()], move |o| { s.set(true); b.set_active(o.contains("Powered: yes")); s.set(false); });
            let (d, s) = (dnd.clone(), syncing.clone());
            run_async(vec!["makoctl".into(), "mode".into()], move |o| { s.set(true); d.set_active(o.lines().any(|l| l.trim() == "silencio")); s.set(false); });
            let (k, s) = (kb.clone(), syncing.clone());
            run_async(vec!["pgrep".into(), "-x".into(), "wvkbd-mobintl".into()], move |o| { s.set(true); k.set_active(!o.trim().is_empty()); s.set(false); });
            let (o2, s) = (orca.clone(), syncing.clone());
            run_async(vec!["pgrep".into(), "-x".into(), "orca".into()], move |o| { s.set(true); o2.set_active(!o.trim().is_empty()); s.set(false); });
        });
    }
    btn
}
