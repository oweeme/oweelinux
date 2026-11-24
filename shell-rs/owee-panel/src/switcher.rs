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

/// Vista de escritorios: una columna por escritorio con sus ventanas. Alterna abrir/cerrar.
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
    let outer = gtk4::Box::new(Orientation::Vertical, 14);
    for (set, v) in [(0, 80), (1, 40)] {
        if set == 0 { outer.set_margin_top(v) } else { outer.set_margin_bottom(v) }
    }
    outer.set_margin_start(40);
    outer.set_margin_end(40);
    let head = Label::new(Some(&crate::i18n::tr("Escritorios · clic en una ventana para ir a ella · arrástrala a otro escritorio para moverla · Esc para cerrar")));
    head.add_css_class("ov-head");
    outer.append(&head);
    let cols = gtk4::Box::new(Orientation::Horizontal, 16);
    cols.set_homogeneous(true);
    cols.set_vexpand(true);
    let cards: Rc<RefCell<std::collections::HashMap<u32, gtk4::Box>>> = Default::default();
    let colw: Rc<RefCell<std::collections::HashMap<u32, gtk4::Box>>> = Default::default();
    let homes: Rc<RefCell<std::collections::HashMap<u32, u32>>> = Default::default();
    for n in 1..=count {
        let col = gtk4::Box::new(Orientation::Vertical, 8);
        col.add_css_class("ov-col");
        colw.borrow_mut().insert(n, col.clone());
        if n == cur {
            col.add_css_class("here");
        }
        let t = Label::new(Some(&crate::i18n::tr_args("Escritorio {0}", &[&n.to_string()])));
        t.add_css_class("ov-head");
        t.set_halign(Align::Start);
        col.append(&t);
        // ventanas con escritorio desconocido (0) se muestran en el actual
        let mine: Vec<&Window> = wins.iter().filter(|w| (if w.desktop == 0 { cur } else { w.desktop }) == n).collect();
        if mine.is_empty() {
            let e = Label::new(Some(&crate::i18n::tr("vacío")));
            e.add_css_class("dim");
            col.append(&e);
        }
        for w in mine {
            let c = card(w, 0);
            cards.borrow_mut().insert(w.id, c.clone());
            homes.borrow_mut().insert(w.id, n);
            let g = gtk4::GestureClick::new();
            g.set_button(1);
            let (w2, app) = (w.clone(), app.clone());
            g.connect_released(move |_, _, _, _| {
                if let Some(v) = ST.with(|s| s.borrow_mut().overview.take()) {
                    v.close();
                }
                let _ = &app;
                bring(&Window { desktop: if w2.desktop == 0 { cur } else { w2.desktop }, ..w2.clone() }, cur);
            });
            c.add_controller(g);
            // arrastrar la tarjeta a otra columna = mover esa ventana a ese escritorio
            let ds = gtk4::DragSource::new();
            ds.set_actions(gdk::DragAction::MOVE);
            let wid = w.id;
            ds.connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&wid.to_value())));
            let c2 = c.clone();
            ds.connect_drag_begin(move |src, drag| {
                let p = gtk4::WidgetPaintable::new(Some(&c2));
                gtk4::DragIcon::set_from_paintable(drag, &p, (c2.width() / 2).max(0), 20);
                let _ = src;
                c2.add_css_class("dragging");
            });
            let c3 = c.clone();
            ds.connect_drag_end(move |_, _, _| c3.remove_css_class("dragging"));
            c.add_controller(ds);
            col.append(&c);
        }
        let dt = gtk4::DropTarget::new(u32::static_type(), gdk::DragAction::MOVE);
        {
            let col = col.clone();
            let col2 = col.clone();
            dt.connect_enter(move |_, _, _| {
                col.add_css_class("drop");
                gdk::DragAction::MOVE
            });
            dt.connect_leave(move |_| col2.remove_css_class("drop"));
        }
        {
            let (win, cards, colw, homes, tgt) = (win.clone(), cards.clone(), colw.clone(), homes.clone(), col.clone());
            dt.connect_drop(move |_, v, _, _| {
                let Ok(id) = v.get::<u32>() else { return false };
                let Some(card) = cards.borrow().get(&id).cloned() else { return false };
                let from = homes.borrow().get(&id).copied().unwrap_or(cur);
                tgt.remove_css_class("drop");
                if from == n {
                    return false;
                }
                // La tarjeta se pasa a la columna al instante (sin cerrar ni reabrir nada); el cambio real se hace por detrás.
                if let Some(old) = card.parent().and_then(|p| p.downcast::<gtk4::Box>().ok()) {
                    old.remove(&card);
                    if old.first_child().and_then(|c| c.next_sibling()).is_none() {
                        let e = Label::new(Some(&crate::i18n::tr("vacío")));
                        e.add_css_class("dim");
                        old.append(&e);
                    }
                }
                let mut ch = tgt.first_child();
                while let Some(c) = ch {
                    ch = c.next_sibling();
                    if c.has_css_class("dim") {
                        tgt.remove(&c);
                    }
                }
                tgt.append(&card);
                homes.borrow_mut().insert(id, n);
                let _ = &colw;
                move_window(&win, id, from, n, cur);
                true
            });
        }
        col.add_controller(dt);
        // clic en el título del escritorio = ir a él
        let g = gtk4::GestureClick::new();
        g.set_button(1);
        g.connect_released(move |_, _, _, _| {
            if let Some(v) = ST.with(|s| s.borrow_mut().overview.take()) {
                v.close();
            }
            crate::goto_desktop(n);
        });
        t.add_controller(g);
        cols.append(&col);
    }
    outer.append(&cols);
    win.set_child(Some(&outer));
    let k = gtk4::EventControllerKey::new();
    k.connect_key_pressed(|_, key, _, _| {
        if key == gdk::Key::Escape {
            if let Some(v) = ST.with(|s| s.borrow_mut().overview.take()) {
                v.close();
            }
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    win.add_controller(k);
    ST.with(|s| s.borrow_mut().overview = Some(win.clone()));
    win.present();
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
