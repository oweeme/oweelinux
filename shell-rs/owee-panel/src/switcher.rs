//! Selector de ventanas (Alt + Tab) y vista de escritorios (Super + Tab / Super + A).
//! Alt + Tab: tarjetas con icono y título en orden de uso reciente; mantén Alt y pulsa Tab (Mayús + Tab hacia atrás); al soltar Alt entras en la ventana.
//! También flechas + Intro, ratón, y Esc cancela. Vista de escritorios: una columna por escritorio con sus ventanas; clic = ir a esa ventana.
use gtk4::prelude::*;
use gtk4::{gdk, glib, Align, Application, ApplicationWindow, Label, Orientation};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use owee_ipc::Window;
use std::{cell::RefCell, rc::Rc, time::Duration};

#[derive(Default)]
struct State {
    mru: Vec<u32>,
    wins: Vec<Window>,
    cur: u32,
    count: u32,
    switcher: Option<Switcher>,
    overview: Option<ApplicationWindow>,
}

thread_local! { static ST: RefCell<State> = RefCell::new(State { cur: 1, count: 1, ..Default::default() }); }

struct Switcher {
    win: ApplicationWindow,
    items: Vec<Window>,
    idx: usize,
    cards: Vec<gtk4::Box>,
    done: bool,
}

/// El panel avisa cada vez que cambian las ventanas: se mantiene el orden de uso reciente.
pub fn update_windows(wins: &[Window], cur: u32) {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let live: Vec<u32> = wins.iter().map(|w| w.id).collect();
        s.mru.retain(|h| live.contains(h));
        for h in &live {
            if !s.mru.contains(h) {
                s.mru.push(*h);
            }
        }
        if let Some(a) = wins.iter().find(|w| w.active && !w.minimized) {
            s.mru.retain(|h| *h != a.id);
            s.mru.insert(0, a.id);
        }
        s.wins = wins.to_vec();
        s.cur = cur;
    });
}

pub fn update_desktops(cur: u32, count: u32) {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.cur = cur;
        s.count = count;
    });
}

fn layer(w: &ApplicationWindow, name: &str, full: bool) {
    w.init_layer_shell();
    w.set_layer(Layer::Overlay);
    w.set_namespace(name);
    w.set_keyboard_mode(KeyboardMode::Exclusive);
    w.set_exclusive_zone(-1);
    if full {
        for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            w.set_anchor(e, true);
        }
    }
}

/// Lleva una ventana al frente; si está en otro escritorio, va primero a ese escritorio.
fn bring(w: &Window, cur: u32) {
    let (id, desk) = (w.id, w.desktop);
    std::thread::spawn(move || {
        if desk != 0 && desk != cur {
            let _ = owee_ipc::call(&owee_ipc::Request::Goto { n: desk });
            std::thread::sleep(Duration::from_millis(300));
        }
        let _ = owee_ipc::call(&owee_ipc::Request::Activate { id });
    });
}

fn card(w: &Window, width: i32) -> gtk4::Box {
    let c = gtk4::Box::new(Orientation::Vertical, 8);
    c.add_css_class("ov-card");
    c.set_width_request(width);
    let img = crate::app_icon(&w.app_id);
    img.set_pixel_size(64);
    let name = if w.title.is_empty() { &w.app_id } else { &w.title };
    let l = Label::new(Some(name));
    l.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    l.set_max_width_chars(16);
    l.add_css_class("ov-name");
    c.append(&img);
    c.append(&l);
    if w.minimized {
        c.add_css_class("min");
    }
    c
}

/// d = +1 / -1. Primera llamada: abre el selector; las siguientes (Tab repetido con Alt pulsado) avanzan.
pub fn step(app: &Application, d: i32) {
    let open = ST.with(|s| s.borrow().switcher.is_some());
    if open {
        mark_move(d);
    } else {
        open_switcher(app, d);
    }
}

fn mark_move(d: i32) {
    ST.with(|s| {
        if let Some(sw) = s.borrow_mut().switcher.as_mut() {
            if sw.items.is_empty() {
                return;
            }
            let n = sw.items.len() as i32;
            sw.idx = ((sw.idx as i32 + d).rem_euclid(n)) as usize;
            mark(sw);
        }
    });
}

fn mark(sw: &Switcher) {
    for (i, c) in sw.cards.iter().enumerate() {
        if i == sw.idx {
            c.add_css_class("sel")
        } else {
            c.remove_css_class("sel")
        }
    }
}

fn open_switcher(app: &Application, d: i32) {
    let (items, cur) = ST.with(|s| {
        let s = s.borrow();
        (s.mru.iter().filter_map(|h| s.wins.iter().find(|w| w.id == *h).cloned()).collect::<Vec<_>>(), s.cur)
    });
    if items.is_empty() {
        return;
    }
    let idx = if items.len() > 1 { if d > 0 { 1 } else { items.len() - 1 } } else { 0 };
    let win = ApplicationWindow::new(app);
    win.set_decorated(false);
    win.add_css_class("owee-overview");
    win.add_css_class("owee-switcher");
    layer(&win, "owee-switcher", false);
    let row = gtk4::Box::new(Orientation::Horizontal, 8);
    for m in [row.clone()] {
        m.set_margin_top(18);
        m.set_margin_bottom(18);
        m.set_margin_start(18);
        m.set_margin_end(18);
    }
    let mut cards = vec![];
    for (i, w) in items.iter().enumerate() {
        let c = card(w, 150);
        let g = gtk4::GestureClick::new();
        g.set_button(1);
        g.connect_released(move |_, _, _, _| {
            ST.with(|s| {
                if let Some(sw) = s.borrow_mut().switcher.as_mut() {
                    sw.idx = i;
                }
            });
            confirm();
        });
        c.add_controller(g);
        row.append(&c);
        cards.push(c);
    }
    let sc = gtk4::ScrolledWindow::new();
    sc.set_child(Some(&row));
    sc.set_policy(gtk4::PolicyType::Automatic, gtk4::PolicyType::Never);
    sc.set_propagate_natural_width(true);
    sc.set_max_content_width(1100);
    win.set_child(Some(&sc));
    let k = gtk4::EventControllerKey::new();
    k.connect_key_pressed(|_, key, _, _| match key {
        gdk::Key::Escape => { close_switcher(); glib::Propagation::Stop }
        gdk::Key::Tab | gdk::Key::Right | gdk::Key::Down => { mark_move(1); glib::Propagation::Stop }
        gdk::Key::ISO_Left_Tab | gdk::Key::Left | gdk::Key::Up => { mark_move(-1); glib::Propagation::Stop }
        gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::space => { confirm(); glib::Propagation::Stop }
        _ => glib::Propagation::Proceed,
    });
    k.connect_key_released(|_, key, _, _| {
        if matches!(key, gdk::Key::Alt_L | gdk::Key::Alt_R | gdk::Key::Meta_L | gdk::Key::Meta_R) {
            confirm();
        }
    });
    win.add_controller(k);
    let sw = Switcher { win: win.clone(), items, idx, cards, done: false };
    mark(&sw);
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.cur = cur;
        s.switcher = Some(sw);
    });
    win.present();
    // Alt soltado = confirmar (también con un toque rápido). Se sondea el estado real del teclado; los primeros 240 ms se ignoran
    // para dar tiempo a que el selector reciba el foco.
    let polls = Rc::new(std::cell::Cell::new(0u32));
    glib::timeout_add_local(Duration::from_millis(80), move || {
        if ST.with(|s| s.borrow().switcher.is_none()) {
            return glib::ControlFlow::Break;
        }
        polls.set(polls.get() + 1);
        if polls.get() > 3 {
            if let Some(kb) = gdk::Display::default().and_then(|d| d.default_seat()).and_then(|s| s.keyboard()) {
                if !kb.modifier_state().contains(gdk::ModifierType::ALT_MASK) {
                    confirm();
                    return glib::ControlFlow::Break;
                }
            }
        }
        glib::ControlFlow::Continue
    });
}

fn close_switcher() {
    if let Some(sw) = ST.with(|s| s.borrow_mut().switcher.take()) {
        sw.win.close();
    }
}

/// Cierra la vista de escritorios y el selector Alt+Tab (los usa el bloqueo de pantalla: esas ventanas se quedan con todo el teclado y la pantalla de bloqueo no recibía ni una tecla).
pub fn close_all() {
    close_switcher();
    if let Some(v) = ST.with(|s| s.borrow_mut().overview.take()) {
        v.close();
    }
}

fn confirm() {
    let pick = ST.with(|s| {
        let mut s = s.borrow_mut();
        let cur = s.cur;
        match s.switcher.as_mut() {
            Some(sw) if !sw.done => {
                sw.done = true;
                sw.items.get(sw.idx).cloned().map(|w| (w, cur))
            }
            _ => None,
        }
    });
    close_switcher();
    if let Some((w, cur)) = pick {
        bring(&w, cur);
    }
}

/// Fondo de pantalla del usuario (ruta de ~/.config/owee/settings.json) para las miniaturas de los escritorios.
fn wallpaper_path() -> String {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| glib::home_dir().join(".config"));
    std::fs::read_to_string(base.join("owee").join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|j| j.get("wallpaper").and_then(|v| v.as_str().map(String::from)))
        .filter(|p| std::path::Path::new(p).exists())
        .unwrap_or_else(|| "/usr/share/wallpapers/OweeLinux/contents/images/1920x1080.jpg".into())
}

/// Estado de la vista de escritorios (como Mission Control o la vista multitarea de elementary): arriba los escritorios en miniatura, debajo las ventanas del elegido.
struct Ov {
    win: ApplicationWindow,
    strip: gtk4::Box,
    flow: gtk4::FlowBox,
    sel: std::cell::Cell<u32>,
    query: RefCell<String>,
    wins: RefCell<Vec<Window>>,
    cur: u32,
    count: u32,
}

fn close_overview() {
    if let Some(v) = ST.with(|s| s.borrow_mut().overview.take()) {
        v.close();
    }
}

fn desk_of(w: &Window, cur: u32) -> u32 {
    if w.desktop == 0 { cur } else { w.desktop }
}

fn fill_strip(ov: &Rc<Ov>) {
    while let Some(c) = ov.strip.first_child() {
        ov.strip.remove(&c);
    }
    let wall = wallpaper_path();
    for n in 1..=ov.count {
        let t = gtk4::Box::new(Orientation::Vertical, 6);
        t.add_css_class("mc-thumb");
        if n == ov.sel.get() {
            t.add_css_class("sel");
        }
        let pic = gtk4::Picture::for_filename(&wall);
        pic.set_content_fit(gtk4::ContentFit::Cover);
        pic.set_can_shrink(true);
        pic.set_size_request(176, 100);
        let frame = gtk4::Box::new(Orientation::Vertical, 0);
        frame.add_css_class("mc-pic");
        frame.append(&pic);
        let overlay = gtk4::Overlay::new();
        overlay.set_child(Some(&frame));
        // iconos de las ventanas de ese escritorio, en pequeño, sobre el fondo
        let mini = gtk4::Box::new(Orientation::Horizontal, 3);
        mini.add_css_class("mc-mini");
        mini.set_halign(Align::Start);
        mini.set_valign(Align::End);
        let mut shown = 0;
        for w in ov.wins.borrow().iter().filter(|w| desk_of(w, ov.cur) == n) {
            if shown < 5 {
                let ic = crate::app_icon(&w.app_id);
                ic.set_pixel_size(18);
                mini.append(&ic);
            }
            shown += 1;
        }
        mini.set_visible(shown > 0);
        overlay.add_overlay(&mini);
        t.append(&overlay);
        let label = Label::new(Some(&format!("{}{}", crate::i18n::tr_args("Escritorio {0}", &[&n.to_string()]), if n == ov.cur { " ●" } else { "" })));
        label.add_css_class("mc-name");
        t.append(&label);
        let g = gtk4::GestureClick::new();
        g.set_button(1);
        g.connect_released(move |g, _, _, _| {
            close_overview();
            crate::goto_desktop(n);
            g.set_state(gtk4::EventSequenceState::Claimed);
        });
        t.add_controller(g);
        // soltar una ventana sobre un escritorio = moverla allí
        let dt = gtk4::DropTarget::new(u32::static_type(), gdk::DragAction::MOVE);
        {
            let t2 = t.clone();
            dt.connect_enter(move |_, _, _| {
                t2.add_css_class("drop");
                gdk::DragAction::MOVE
            });
            let t3 = t.clone();
            dt.connect_leave(move |_| t3.remove_css_class("drop"));
        }
        {
            let ov2 = ov.clone();
            dt.connect_drop(move |_, v, _, _| {
                let Ok(id) = v.get::<u32>() else { return false };
                let from = ov2.wins.borrow().iter().find(|w| w.id == id).map(|w| desk_of(w, ov2.cur));
                let Some(from) = from else { return false };
                if from == n {
                    return false;
                }
                // la tarjeta pasa al instante al escritorio nuevo; el cambio real se hace por detrás
                for w in ov2.wins.borrow_mut().iter_mut() {
                    if w.id == id {
                        w.desktop = n;
                    }
                }
                fill_strip(&ov2);
                fill_cards(&ov2);
                move_window(&ov2.win, id, from, n, ov2.cur);
                true
            });
        }
        t.add_controller(dt);
        ov.strip.append(&t);
    }
    if ov.count < 9 {
        let add = gtk4::Button::with_label("+");
        add.add_css_class("mc-add");
        add.set_valign(Align::Start);
        add.set_tooltip_text(Some(&crate::i18n::tr("Nuevo escritorio")));
        add.connect_clicked(|_| {
            let _ = std::process::Command::new("/usr/libexec/owee/owee-add-desktop").spawn();
            close_overview();
        });
        ov.strip.append(&add);
    }
}

fn fill_cards(ov: &Rc<Ov>) {
    while let Some(c) = ov.flow.first_child() {
        ov.flow.remove(&c);
    }
    let q = ov.query.borrow().to_lowercase();
    let mine: Vec<Window> = ov.wins.borrow().iter().filter(|w| desk_of(w, ov.cur) == ov.sel.get()).filter(|w| q.is_empty() || w.title.to_lowercase().contains(&q) || w.app_id.to_lowercase().contains(&q)).cloned().collect();
    if mine.is_empty() {
        let l = Label::new(Some(&crate::i18n::tr("Sin ventanas en este escritorio")));
        l.add_css_class("mc-empty");
        ov.flow.insert(&l, -1);
        return;
    }
    for w in mine {
        let card = gtk4::Box::new(Orientation::Vertical, 10);
        card.add_css_class("mc-card");
        if w.minimized {
            card.add_css_class("min");
        }
        let img = crate::app_icon(&w.app_id);
        img.set_pixel_size(72);
        img.set_margin_top(8);
        card.append(&img);
        let name = if w.title.is_empty() { w.app_id.clone() } else { w.title.clone() };
        let l = Label::new(Some(&name));
        l.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        l.set_max_width_chars(24);
        l.set_lines(2);
        l.set_wrap(true);
        l.set_justify(gtk4::Justification::Center);
        l.add_css_class("mc-name");
        card.append(&l);
        // botón de cerrar (aparece al pasar el puntero)
        let x = gtk4::Button::with_label("×");
        x.add_css_class("mc-x");
        x.set_halign(Align::End);
        x.set_valign(Align::Start);
        x.set_opacity(0.0);
        let wid = w.id;
        let ovl_ref: std::rc::Rc<std::cell::RefCell<Option<gtk4::Overlay>>> = Default::default();
        let ovl_ref2 = ovl_ref.clone();
        x.connect_clicked(move |_| {
            if let Some(o) = ovl_ref2.borrow().as_ref() {
                o.set_visible(false); // la tarjeta desaparece al instante; la ventana tarda un momento en cerrarse
            }
            std::thread::spawn(move || {
                let _ = owee_ipc::call(&owee_ipc::Request::Close { id: wid });
            });
        });
        let ovl = gtk4::Overlay::new();
        ovl.set_child(Some(&card));
        ovl.add_overlay(&x);
        *ovl_ref.borrow_mut() = Some(ovl.clone());
        let mc = gtk4::EventControllerMotion::new();
        let (x1, x2) = (x.clone(), x.clone());
        mc.connect_enter(move |_, _, _| x1.set_opacity(1.0));
        mc.connect_leave(move |_| x2.set_opacity(0.0));
        ovl.add_controller(mc);
        let g = gtk4::GestureClick::new();
        g.set_button(1);
        let (w2, cur) = (w.clone(), ov.cur);
        g.connect_released(move |_, _, _, _| {
            close_overview();
            bring(&Window { desktop: if w2.desktop == 0 { cur } else { w2.desktop }, ..w2.clone() }, cur);
        });
        card.add_controller(g);
        let ds = gtk4::DragSource::new();
        ds.set_actions(gdk::DragAction::MOVE);
        ds.connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&wid.to_value())));
        let c2 = card.clone();
        ds.connect_drag_begin(move |_, drag| {
            let p = gtk4::WidgetPaintable::new(Some(&c2));
            gtk4::DragIcon::set_from_paintable(drag, &p, (c2.width() / 2).max(0), 24);
            c2.add_css_class("dragging");
        });
        let c3 = card.clone();
        ds.connect_drag_end(move |_, _, _| c3.remove_css_class("dragging"));
        card.add_controller(ds);
        ov.flow.insert(&ovl, -1);
    }
}

/// Vista de escritorios: arriba los escritorios en miniatura (con el fondo y los iconos de sus ventanas), debajo las tarjetas de las ventanas del escritorio elegido.
/// Un clic en una miniatura muestra sus ventanas, doble clic va a ese escritorio; arrastrar una tarjeta a una miniatura mueve la ventana; «+» crea un escritorio. Alterna abrir/cerrar.
pub fn toggle_desktops(app: &Application) {
    if let Some(w) = ST.with(|s| s.borrow_mut().overview.take()) {
        w.close();
        return;
    }
    let (wins, cur, count) = ST.with(|s| {
        let s = s.borrow();
        (s.wins.clone(), s.cur, s.count.max(1))
    });
    let win = ApplicationWindow::new(app);
    win.set_decorated(false);
    win.add_css_class("owee-overview");
    layer(&win, "owee-desktops", true);
    let root = gtk4::Box::new(Orientation::Vertical, 22);
    root.set_margin_top(44);
    root.set_margin_bottom(36);
    root.set_margin_start(48);
    root.set_margin_end(48);
    let strip = gtk4::Box::new(Orientation::Horizontal, 16);
    strip.set_halign(Align::Center);
    root.append(&strip);
    let search = gtk4::SearchEntry::new();
    search.add_css_class("mc-search");
    search.set_halign(Align::Center);
    search.set_width_chars(34);
    search.set_placeholder_text(Some(&crate::i18n::tr("Buscar ventanas")));
    root.append(&search);
    let flow = gtk4::FlowBox::new();
    flow.set_selection_mode(gtk4::SelectionMode::None);
    flow.set_homogeneous(false);
    flow.set_valign(Align::Start);
    flow.set_halign(Align::Center);
    flow.set_column_spacing(18);
    flow.set_row_spacing(18);
    flow.set_max_children_per_line(8);
    let scroll = gtk4::ScrolledWindow::builder().child(&flow).vexpand(true).hscrollbar_policy(gtk4::PolicyType::Never).build();
    root.append(&scroll);
    win.set_child(Some(&root));
    let ov = Rc::new(Ov { win: win.clone(), strip, flow, sel: std::cell::Cell::new(cur), query: RefCell::new(String::new()), wins: RefCell::new(wins), cur, count });
    fill_strip(&ov);
    fill_cards(&ov);
    {
        let ov2 = ov.clone();
        search.connect_search_changed(move |e| {
            *ov2.query.borrow_mut() = e.text().to_string();
            fill_cards(&ov2);
        });
    }
    let k = gtk4::EventControllerKey::new();
    k.connect_key_pressed(|_, key, _, _| {
        if key == gdk::Key::Escape {
            close_overview();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    win.add_controller(k);
    ST.with(|s| s.borrow_mut().overview = Some(win.clone()));
    win.present();
    search.grab_focus();
    std::mem::forget(ov);
}

/// App de ventana única ya abierta en otro escritorio: se va a ese escritorio y se trae la ventana al frente.
pub fn go_to(w: &Window) {
    let cur = ST.with(|s| s.borrow().cur);
    bring(w, cur);
}

/// Ventanas conocidas (para el lanzador).
pub fn windows() -> Vec<Window> {
    ST.with(|s| s.borrow().wins.clone())
}

pub fn current() -> u32 {
    ST.with(|s| s.borrow().cur)
}

pub fn count() -> u32 {
    ST.with(|s| s.borrow().count.max(1))
}

/// Mueve la ventana `id` (que está en `from`) al escritorio `to` y deja al usuario donde estaba (`back`).
/// labwc no tiene orden externa para esto: se activa la ventana (labwc va a su escritorio), se pulsa Super+Mayús+N (SendToDesktop) y se vuelve.
/// La vista general sigue abierta tapando todo, así que los saltos de escritorio no se ven; solo suelta el teclado mientras tanto.
/// Escritorio actual según el demonio.
fn current_desktop() -> Option<u32> {
    match owee_ipc::call(&owee_ipc::Request::Desktops) {
        Ok(owee_ipc::Response::Ok { data }) => data.get("current").and_then(|v| v.as_u64()).map(|v| v as u32),
        _ => None,
    }
}

/// Espera (hasta `ms`) a que se cumpla la condición; las órdenes a labwc son teclas simuladas y no avisan de cuándo terminan, así que se comprueba el resultado en vez de esperar un tiempo fijo.
fn wait_until(ms: u64, f: impl Fn() -> bool) -> bool {
    let end = std::time::Instant::now() + Duration::from_millis(ms);
    while std::time::Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    f()
}

fn window_state(id: u32) -> Option<owee_ipc::Window> {
    owee_ipc::windows().ok().and_then(|v| v.into_iter().find(|w| w.id == id))
}

fn move_window(win: &ApplicationWindow, id: u32, from: u32, to: u32, back: u32) {
    win.set_keyboard_mode(KeyboardMode::None);
    let win = win.clone();
    let (tx, rx) = async_channel::bounded::<()>(1);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        // hasta dos intentos: se va a su escritorio, se la activa, se la manda al destino y se confirma que llegó
        for _ in 0..2 {
            if window_state(id).map(|w| w.desktop == to).unwrap_or(false) {
                break;
            }
            if current_desktop() != Some(from) {
                let _ = owee_ipc::call(&owee_ipc::Request::Goto { n: from });
                wait_until(2000, || current_desktop() == Some(from));
            }
            let _ = owee_ipc::call(&owee_ipc::Request::Activate { id });
            wait_until(1500, || window_state(id).map(|w| w.active).unwrap_or(false));
            std::thread::sleep(Duration::from_millis(150));
            let _ = owee_ipc::call(&owee_ipc::Request::SendActive { n: to });
            let ok = wait_until(2500, || window_state(id).map(|w| w.desktop == to).unwrap_or(false));
            eprintln!("owee-panel: mover ventana {id} de {from} a {to}: {} (activa: {:?}, escritorio ahora: {:?})", if ok { "hecho" } else { "NO se movió" }, window_state(id).map(|w| w.active), current_desktop());
        }
        // y se vuelve al escritorio donde estaba el usuario
        for _ in 0..2 {
            if current_desktop() == Some(back) {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
            let _ = owee_ipc::call(&owee_ipc::Request::Goto { n: back });
            wait_until(2000, || current_desktop() == Some(back));
        }
        let _ = tx.send_blocking(());
    });
    glib::spawn_future_local(async move {
        if rx.recv().await.is_ok() {
            win.set_keyboard_mode(KeyboardMode::Exclusive);
        }
    });
}
