//! owee-dock: el Dock de OweeLinux. Flota ENCIMA de las ventanas (no reserva espacio) y se oculta solo: al llevar el puntero al borde de abajo sube con una pequeña animación.
//! Aplicaciones fijadas y abiertas con su puntito, zoom al pasar el ratón, arrastrar para reordenar y menú del clic derecho. Configuración: ~/.config/owee/dock.json.
#[path = "../../owee-panel/src/i18n.rs"]
mod i18n;
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib, Align, Orientation};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use i18n::tr;
use owee_ipc::{Event, Window};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

const DEFAULT_PINNED: [&str; 8] = ["owee-files.desktop", "owee-store.desktop", "owee-settings.desktop", "org.kde.falkon.desktop", "org.gnome.TextEditor.desktop", "libreoffice-writer.desktop", "owee-calc.desktop", "org.oweelinux.Terminal.desktop"];

#[derive(Clone)]
struct Cfg {
    enabled: bool,
    pinned: Vec<String>,
    size: i32,
    autohide: bool,
    magnify: bool,
    position: String, // bottom | left | right
}

fn cfg_path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| glib::home_dir().join(".config"));
    base.join("owee").join("dock.json")
}

fn load_cfg() -> Cfg {
    let j = std::fs::read_to_string(cfg_path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or(serde_json::Value::Null);
    let pinned = j.get("pinned").and_then(|p| p.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_else(|| DEFAULT_PINNED.iter().map(|s| s.to_string()).collect());
    Cfg {
        enabled: j.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true),
        pinned,
        size: j.get("size").and_then(|v| v.as_i64()).map(|v| (v as i32).clamp(32, 96)).unwrap_or(52),
        autohide: j.get("autohide").and_then(|v| v.as_bool()).unwrap_or(true),
        magnify: j.get("magnify").and_then(|v| v.as_bool()).unwrap_or(true),
        position: j.get("position").and_then(|v| v.as_str()).filter(|p| matches!(*p, "bottom" | "left" | "right")).unwrap_or("bottom").to_string(),
    }
}

fn save_cfg(c: &Cfg) {
    let _ = std::fs::create_dir_all(cfg_path().parent().unwrap_or(std::path::Path::new(".")));
    let _ = std::fs::write(cfg_path(), serde_json::json!({ "enabled": c.enabled, "pinned": c.pinned, "size": c.size, "autohide": c.autohide, "magnify": c.magnify, "position": c.position }).to_string());
}

fn gtk_css_path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| glib::home_dir().join(".config"));
    base.join("gtk-4.0").join("gtk.css")
}

fn theme_css() -> String {
    let text = std::fs::read_to_string(gtk_css_path()).unwrap_or_default();
    let mut m: HashMap<String, String> = HashMap::new();
    for l in text.lines() {
        if let Some(rest) = l.trim().strip_prefix("@define-color ") {
            let mut it = rest.trim_end_matches(';').split_whitespace();
            if let (Some(k), Some(v)) = (it.next(), it.next()) {
                m.insert(k.to_string(), v.to_string());
            }
        }
    }
    let g = |k: &str, d: &str| m.get(k).cloned().unwrap_or_else(|| d.to_string());
    let (win, fg, line, acc, pop) = (g("window_bg_color", "#102019"), g("window_fg_color", "#EFF0F1"), g("borders", "#2b4a3d"), g("accent_bg_color", "#2A9D8F"), g("popover_bg_color", "#16251f"));
    format!(
        "window.owee-dock {{ background: transparent; }}
window.dock-trigger {{ background: rgba(0,0,0,0.01); }}
.dock-frame {{ background: alpha({win}, 0.62); border: 1px solid alpha({line}, 0.9); border-radius: 20px; padding: 6px 10px; box-shadow: 0 6px 24px rgba(0,0,0,0.35); }}
.dock-frame button.dock-item {{ background: transparent; border: none; box-shadow: none; padding: 4px 3px; border-radius: 12px; min-width: 0; min-height: 0; }}
.dock-frame button.dock-item:hover {{ background: alpha({fg}, 0.10); }}
.dock-dot {{ min-width: 5px; min-height: 5px; border-radius: 3px; background: transparent; }}
.dock-dot.on {{ background: alpha({fg}, 0.85); }}
.dock-dot.active {{ background: {acc}; }}
.dock-sep {{ background: alpha({fg}, 0.25); min-width: 1px; margin: 8px 4px; }}
.dock-sep-h {{ background: alpha({fg}, 0.25); min-height: 1px; margin: 4px 8px; }}
popover.dock-menu contents {{ background: {pop}; color: {fg}; border-radius: 12px; padding: 4px; }}
popover.dock-menu button {{ color: {fg}; }}
.dock-title {{ font-weight: bold; padding: 4px 10px; color: {fg}; }}"
    )
}

/// ¿Esta ventana es de esta aplicación? (mismo criterio que el panel: clase de ventana, id del .desktop o su última parte)
fn window_is_app(app_id: &str, app: &gio::AppInfo) -> bool {
    let lower = app_id.to_lowercase();
    let tail = lower.rsplit('.').next().unwrap_or(&lower).to_string();
    let stem = app.id().map(|i| i.trim_end_matches(".desktop").to_lowercase()).unwrap_or_default();
    let wm = app.downcast_ref::<gio::DesktopAppInfo>().and_then(|d| d.startup_wm_class()).map(|c| c.to_lowercase()).unwrap_or_default();
    let own = matches!((stem.as_str(), lower.as_str()), ("owee-settings", "org.oweelinux.settings") | ("owee-store", "org.kde.discover" | "org.gnome.software") | ("owee-files", "org.oweelinux.files") | ("owee-calc", "org.oweelinux.calculator"));
    own || (!lower.is_empty() && (wm == lower || stem == lower || stem == tail || stem.ends_with(&format!(".{tail}"))))
}

#[derive(Clone)]
struct Entry {
    key: String,
    id: Option<String>,
    name: String,
    icon: gio::Icon,
    app: Option<gio::AppInfo>,
    wins: Vec<Window>,
    elsewhere: Vec<Window>,
    pinned: bool,
}

struct Dock {
    win: gtk4::ApplicationWindow,
    row: gtk4::Box,
    revealer: gtk4::Revealer,
    trigger: gtk4::ApplicationWindow,
    cfg: RefCell<Cfg>,
    apps: Vec<gio::AppInfo>,
    wins: RefCell<Vec<Window>>,
    parts: RefCell<Vec<(gtk4::Button, gtk4::Image)>>,
    hover: Cell<bool>,
    menus: Cell<u32>,
    timer: RefCell<Option<glib::SourceId>>,
    keys: RefCell<Vec<String>>,
    bounce: RefCell<std::collections::HashMap<String, std::time::Instant>>,
    bouncer: RefCell<Option<glib::SourceId>>,
    remap: Cell<bool>,
    desk: Cell<u32>,
    sep_at: Cell<Option<usize>>,
    cur: RefCell<Vec<f64>>,
    target: RefCell<Vec<f64>>,
    anim: RefCell<Option<glib::SourceId>>,
}
type D = Rc<Dock>;

fn icon_for_app_id(app_id: &str) -> gio::Icon {
    let lower = app_id.to_lowercase();
    if let Some(d) = gdk::Display::default() {
        let theme = gtk4::IconTheme::for_display(&d);
        for n in [lower.clone(), lower.rsplit('.').next().unwrap_or("").to_string()] {
            if !n.is_empty() && theme.has_icon(&n) {
                return gio::ThemedIcon::new(&n).upcast();
            }
        }
    }
    gio::ThemedIcon::new("application-x-executable").upcast()
}

fn entries(d: &D) -> Vec<Entry> {
    let all = d.wins.borrow().clone();
    let cur = d.desk.get();
    // los escritorios son independientes: el Dock marca como abiertas solo las ventanas de ESTE escritorio (desktop 0 = aún desconocido: se cuenta aquí)
    let (wins, other): (Vec<Window>, Vec<Window>) = all.into_iter().partition(|w| w.desktop == 0 || cur == 0 || w.desktop == cur);
    let cfg = d.cfg.borrow().clone();
    let mut used = vec![false; wins.len()];
    let mut used_o = vec![false; other.len()];
    let mut out: Vec<Entry> = Vec::new();
    for id in &cfg.pinned {
        let Some(app) = d.apps.iter().find(|a| a.id().map(|i| i.as_str() == id).unwrap_or(false)).cloned().or_else(|| gio::DesktopAppInfo::new(id).map(|a| a.upcast())) else { continue };
        let mut mine = Vec::new();
        for (i, w) in wins.iter().enumerate() {
            if !used[i] && window_is_app(&w.app_id, &app) {
                used[i] = true;
                mine.push(w.clone());
            }
        }
        let mut away = Vec::new();
        for (i, w) in other.iter().enumerate() {
            if !used_o[i] && window_is_app(&w.app_id, &app) {
                used_o[i] = true;
                away.push(w.clone());
            }
        }
        out.push(Entry { key: id.clone(), id: Some(id.clone()), name: app.name().to_string(), icon: app.icon().unwrap_or_else(|| gio::ThemedIcon::new("application-x-executable").upcast()), app: Some(app), wins: mine, elsewhere: away, pinned: true });
    }
    // aplicaciones abiertas en este escritorio que no están fijadas: una por app_id, a continuación
    let mut order: Vec<String> = Vec::new();
    for (i, w) in wins.iter().enumerate() {
        if used[i] || w.app_id.is_empty() {
            continue;
        }
        if !order.contains(&w.app_id) {
            order.push(w.app_id.clone());
        }
    }
    for aid in order {
        let mine: Vec<Window> = wins.iter().enumerate().filter(|(i, w)| !used[*i] && w.app_id == aid).map(|(_, w)| w.clone()).collect();
        let app = d.apps.iter().find(|a| window_is_app(&aid, a)).cloned();
        let (id, name, icon) = match &app {
            Some(a) => (a.id().map(|s| s.to_string()), a.name().to_string(), a.icon().unwrap_or_else(|| icon_for_app_id(&aid))),
            None => (None, mine.first().map(|w| w.title.clone()).unwrap_or_else(|| aid.clone()), icon_for_app_id(&aid)),
        };
        out.push(Entry { key: format!("run:{aid}"), id, name, icon, app, wins: mine, elsewhere: Vec::new(), pinned: false });
    }
    out
}

/// Aplicaciones con una sola ventana principal (Ajustes, la tienda): si ya están abiertas en otro escritorio, el Dock te lleva a ellas en vez de abrir otra.
fn is_single_window(e: &Entry) -> bool {
    let stem = e.id.as_deref().map(|i| i.trim_end_matches(".desktop").to_lowercase()).unwrap_or_default();
    matches!(stem.as_str(), "owee-settings" | "owee-store" | "org.gnome.software" | "org.kde.discover") || e.app.as_ref().and_then(|a| a.downcast_ref::<gio::DesktopAppInfo>().map(|d| d.boolean("SingleMainWindow"))).unwrap_or(false)
}

fn launch(e: &Entry) {
    // Archivos es una sola aplicación con varias ventanas: en un escritorio nuevo se abre una ventana propia, no la de otro escritorio
    if e.id.as_deref() == Some("owee-files.desktop") && std::path::Path::new("/usr/libexec/owee/owee-files").exists() {
        let _ = std::process::Command::new("/usr/libexec/owee/owee-files").arg("--new-window").spawn();
        return;
    }
    if let Some(a) = &e.app {
        let _ = a.launch(&[], None::<&gio::AppLaunchContext>);
    }
}

fn activate(id: u32) {
    std::thread::spawn(move || {
        let _ = owee_ipc::call(&owee_ipc::Request::Activate { id });
    });
}

fn close_win(id: u32) {
    std::thread::spawn(move || {
        let _ = owee_ipc::call(&owee_ipc::Request::Close { id });
    });
}

fn click(d: &D, e: &Entry) {
    if e.wins.is_empty() && !e.elsewhere.is_empty() && is_single_window(e) {
        activate(e.elsewhere[0].id); // te lleva a donde ya está abierta
    } else if e.wins.is_empty() {
        launch(e);
        start_bounce(d, &e.key);
    } else if let Some(w) = e.wins.iter().find(|w| !w.active).or_else(|| e.wins.first()) {
        // con varias ventanas, cada clic pasa a la siguiente que no esté al frente
        activate(w.id);
    }
}

fn vertical(d: &D) -> bool {
    d.cfg.borrow().position != "bottom"
}

/// Pone el tamaño objetivo de cada icono según la distancia del puntero y los acerca con suavidad.
/// `p` es la posición del puntero respecto al CENTRO de la ventana, a lo largo del Dock. Los centros de los iconos se calculan con la disposición sin ampliar (también relativos al centro):
/// si se leyeran de la disposición ya ampliada, el Dock crecería, los centros se moverían y los iconos temblarían.
fn magnify(d: &D, p: f64) {
    let base = d.cfg.borrow().size as f64;
    let n = d.parts.borrow().len();
    let slot = base + 6.0 + 2.0; // icono + relleno del botón + separación de la fila
    let sep = 11.0;
    let sep_at = d.sep_at.get();
    let total = n as f64 * slot + if sep_at.is_some() { sep } else { 0.0 };
    let mut t = vec![base; n];
    for (i, tt) in t.iter_mut().enumerate() {
        let extra = if sep_at.map(|s| i >= s).unwrap_or(false) { sep } else { 0.0 };
        let c = -total / 2.0 + i as f64 * slot + slot / 2.0 + extra;
        let dist = (p - c).abs();
        *tt = base * (1.0 + 0.75 * (-(dist / 95.0).powi(2)).exp());
    }
    *d.target.borrow_mut() = t;
    animate(d);
}

fn unmagnify(d: &D) {
    let base = d.cfg.borrow().size as f64;
    let n = d.parts.borrow().len();
    *d.target.borrow_mut() = vec![base; n];
    animate(d);
}

/// Acerca el tamaño de cada icono a su objetivo (cada 16 ms) hasta llegar: la lupa se mueve fluida en vez de dar saltos.
fn animate(d: &D) {
    if d.anim.borrow().is_some() {
        return;
    }
    let d2 = d.clone();
    *d.anim.borrow_mut() = Some(glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
        let parts = d2.parts.borrow();
        let tg = d2.target.borrow();
        let mut cur = d2.cur.borrow_mut();
        if cur.len() != parts.len() {
            *cur = vec![d2.cfg.borrow().size as f64; parts.len()];
        }
        let mut moving = false;
        for (i, (_, img)) in parts.iter().enumerate() {
            let goal = tg.get(i).copied().unwrap_or(d2.cfg.borrow().size as f64);
            let diff = goal - cur[i];
            if diff.abs() > 0.4 {
                cur[i] += diff * 0.28;
                moving = true;
            } else {
                cur[i] = goal;
            }
            img.set_pixel_size(cur[i].round() as i32);
        }
        if moving {
            glib::ControlFlow::Continue
        } else {
            drop((parts, tg, cur));
            d2.anim.borrow_mut().take();
            glib::ControlFlow::Break
        }
    }));
}

fn reveal(d: &D, on: bool) {
    if let Some(id) = d.timer.borrow_mut().take() {
        id.remove();
    }
    if on && !d.win.is_visible() {
        d.win.present();
    }
    d.revealer.set_reveal_child(on);
}

fn schedule_hide(d: &D) {
    if !d.cfg.borrow().autohide {
        return;
    }
    if let Some(id) = d.timer.borrow_mut().take() {
        id.remove();
    }
    let d2 = d.clone();
    *d.timer.borrow_mut() = Some(glib::timeout_add_local_once(std::time::Duration::from_millis(650), move || {
        d2.timer.borrow_mut().take();
        if !d2.hover.get() && d2.menus.get() == 0 {
            d2.revealer.set_reveal_child(false);
        }
    }));
}

/// El icono salta mientras la aplicación arranca (hasta que aparece su ventana o pasan 4 s), como en un Mac.
fn start_bounce(d: &D, key: &str) {
    d.bounce.borrow_mut().insert(key.to_string(), std::time::Instant::now());
    if d.bouncer.borrow().is_some() {
        return;
    }
    let d2 = d.clone();
    *d.bouncer.borrow_mut() = Some(glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
        let now = std::time::Instant::now();
        let vert = vertical(&d2);
        let size = d2.cfg.borrow().size as f64;
        d2.bounce.borrow_mut().retain(|_, t| now.duration_since(*t).as_millis() < 4000);
        let keys = d2.keys.borrow().clone();
        for (i, (btn, _)) in d2.parts.borrow().iter().enumerate() {
            let off = keys.get(i).and_then(|k| d2.bounce.borrow().get(k).map(|t| now.duration_since(*t).as_secs_f64())).map(|t| {
                let ph = (t * 1.6).fract(); // un salto cada 0,6 s
                (4.0 * ph * (1.0 - ph) * size * 0.45) as i32
            });
            match (off, vert) {
                (Some(o), false) => btn.set_margin_bottom(o),
                (Some(o), true) => btn.set_margin_start(o),
                (None, false) => btn.set_margin_bottom(0),
                (None, true) => btn.set_margin_start(0),
            }
        }
        if d2.bounce.borrow().is_empty() {
            d2.bouncer.borrow_mut().take();
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    }));
}

/// El Dock no se encoge solo cuando sus iconos son más pequeños o hay menos aplicaciones (GTK no achica una superficie ya mostrada): se vuelve a mostrar para que tome su tamaño.
fn fit(d: &D) {
    if d.remap.get() {
        return;
    }
    let (w, h) = (d.win.width(), d.win.height());
    let (_, nw, _, _) = d.row.measure(Orientation::Horizontal, -1);
    let (_, nh, _, _) = d.row.measure(Orientation::Vertical, -1);
    let vert = vertical(d);
    let too_big = if vert { h > nh + 40 } else { w > nw + 40 };
    if too_big && d.win.is_visible() && d.revealer.is_child_revealed() && d.menus.get() == 0 {
        d.remap.set(true);
        d.win.set_visible(false);
        let d2 = d.clone();
        glib::idle_add_local_once(move || {
            d2.win.present();
            d2.remap.set(false);
        });
    }
}

fn pin(d: &D, id: &str, on: bool, before: Option<&str>) {
    {
        let mut c = d.cfg.borrow_mut();
        c.pinned.retain(|p| p != id);
        if on {
            match before.and_then(|b| c.pinned.iter().position(|p| p == b)) {
                Some(i) => c.pinned.insert(i, id.to_string()),
                None => c.pinned.push(id.to_string()),
            }
        }
        save_cfg(&c);
    }
    rebuild(d);
}

fn menu(d: &D, anchor: &gtk4::Button, e: &Entry) {
    let pop = gtk4::Popover::new();
    pop.add_css_class("dock-menu");
    pop.set_parent(anchor);
    pop.set_position(gtk4::PositionType::Top);
    let col = gtk4::Box::new(Orientation::Vertical, 2);
    let t = gtk4::Label::new(Some(&e.name));
    t.add_css_class("dock-title");
    t.set_xalign(0.0);
    col.append(&t);
    let item = |label: String, f: Box<dyn Fn()>, pop: &gtk4::Popover| {
        let b = gtk4::Button::with_label(&label);
        b.add_css_class("flat");
        if let Some(l) = b.child().and_then(|c| c.downcast::<gtk4::Label>().ok()) {
            l.set_xalign(0.0);
        }
        let pop = pop.clone();
        b.connect_clicked(move |_| {
            pop.popdown();
            f();
        });
        b
    };
    for w in &e.wins {
        let id = w.id;
        col.append(&item(if w.title.is_empty() { e.name.clone() } else { w.title.clone() }, Box::new(move || activate(id)), &pop));
    }
    if e.app.is_some() {
        let e2: Entry = e.clone();
        col.append(&item(if e.wins.is_empty() { tr("Abrir") } else { tr("Nueva ventana") }, Box::new(move || launch(&e2)), &pop));
    }
    if let Some(id) = e.id.clone() {
        let (d2, pinned) = (d.clone(), e.pinned);
        col.append(&item(if pinned { tr("Quitar del Dock") } else { tr("Mantener en el Dock") }, Box::new(move || pin(&d2, &id, !pinned, None)), &pop));
    }
    if !e.wins.is_empty() {
        let ids: Vec<u32> = e.wins.iter().map(|w| w.id).collect();
        col.append(&item(tr("Cerrar todas las ventanas"), Box::new(move || ids.iter().for_each(|i| close_win(*i))), &pop));
    }
    pop.set_child(Some(&col));
    d.menus.set(d.menus.get() + 1);
    let d2 = d.clone();
    pop.connect_closed(move |p| {
        d2.menus.set(d2.menus.get().saturating_sub(1));
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
        schedule_hide(&d2);
    });
    pop.popup();
}

fn rebuild(d: &D) {
    while let Some(c) = d.row.first_child() {
        d.row.remove(&c);
    }
    d.parts.borrow_mut().clear();
    d.keys.borrow_mut().clear();
    d.cur.borrow_mut().clear();
    d.target.borrow_mut().clear();
    let size = d.cfg.borrow().size;
    let list = entries(d);
    d.sep_at.set(None);
    let mut sep_done = false;
    for e in list {
        if !e.pinned && !sep_done {
            d.sep_at.set(Some(d.parts.borrow().len()));
            let s = gtk4::Separator::new(if d.cfg.borrow().position == "bottom" { Orientation::Vertical } else { Orientation::Horizontal });
            s.add_css_class(if d.cfg.borrow().position == "bottom" { "dock-sep" } else { "dock-sep-h" });
            d.row.append(&s);
            sep_done = true;
        }
        let btn = gtk4::Button::new();
        btn.add_css_class("dock-item");
        btn.set_tooltip_text(Some(&e.name));
        let side = d.cfg.borrow().position.clone();
        let col = gtk4::Box::new(if side == "bottom" { Orientation::Vertical } else { Orientation::Horizontal }, 2);
        let img = gtk4::Image::from_gicon(&e.icon);
        img.set_pixel_size(size);
        if side != "left" {
            col.append(&img);
        }
        let dot = gtk4::Box::new(Orientation::Horizontal, 0);
        dot.add_css_class("dock-dot");
        dot.set_halign(Align::Center);
        if !e.wins.is_empty() {
            dot.add_css_class("on");
        }
        if e.wins.iter().any(|w| w.active) {
            dot.add_css_class("active");
        }
        dot.set_valign(Align::Center);
        col.append(&dot);
        if side == "left" {
            col.append(&img);
        }
        btn.set_child(Some(&col));
        let e = Rc::new(e);
        {
            let e = e.clone();
            let d2 = d.clone();
            btn.connect_clicked(move |_| click(&d2, &e));
        }
        {
            let (d2, e, b2) = (d.clone(), e.clone(), btn.clone());
            let g = gtk4::GestureClick::new();
            g.set_button(3);
            g.connect_pressed(move |g, _, _, _| {
                menu(&d2, &b2, &e);
                g.set_state(gtk4::EventSequenceState::Claimed);
            });
            btn.add_controller(g);
        }
        {
            let e: Entry = (*e).clone();
            let g = gtk4::GestureClick::new();
            g.set_button(2);
            g.connect_pressed(move |g, _, _, _| {
                launch(&e);
                g.set_state(gtk4::EventSequenceState::Claimed);
            });
            btn.add_controller(g);
        }
        // arrastrar para reordenar (o para fijar una app abierta que no lo estaba)
        if let Some(id) = e.id.clone() {
            let ds = gtk4::DragSource::new();
            ds.set_actions(gdk::DragAction::MOVE);
            let id2 = id.clone();
            ds.connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&id2.to_value())));
            let img2 = img.clone();
            ds.connect_drag_begin(move |src, _| {
                src.set_icon(Some(&gtk4::WidgetPaintable::new(Some(&img2))), 24, 24);
            });
            btn.add_controller(ds);
            let dt = gtk4::DropTarget::new(String::static_type(), gdk::DragAction::MOVE);
            let (d2, target) = (d.clone(), id.clone());
            dt.connect_drop(move |_, v, _, _| {
                if let Ok(dragged) = v.get::<String>() {
                    if dragged != target {
                        pin(&d2, &dragged, true, Some(&target));
                    }
                    true
                } else {
                    false
                }
            });
            btn.add_controller(dt);
        }
        d.row.append(&btn);
        d.keys.borrow_mut().push(e.key.clone());
        if !e.wins.is_empty() {
            d.bounce.borrow_mut().remove(&e.key);
        }
        d.parts.borrow_mut().push((btn, img));
    }
    let d2 = d.clone();
    glib::timeout_add_local_once(std::time::Duration::from_millis(120), move || fit(&d2));
}

fn build(app: &gtk4::Application) {
    let css = gtk4::CssProvider::new();
    css.load_from_data(&theme_css());
    if let Some(dsp) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(&dsp, &css, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
    if let Ok(mon) = gio::File::for_path(gtk_css_path()).monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE) {
        let css2 = css.clone();
        mon.connect_changed(move |_, _, _, _| {
            let css = css2.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(250), move || css.load_from_data(&theme_css()));
        });
        std::mem::forget(mon);
    }
    let cfg = load_cfg();
    if !cfg.enabled {
        std::process::exit(0);
    }
    let win = gtk4::ApplicationWindow::new(app);
    win.add_css_class("owee-dock");
    win.set_decorated(false);
    win.init_layer_shell();
    win.set_layer(Layer::Top);
    win.set_namespace("owee-dock");
    let edge = match cfg.position.as_str() {
        "left" => Edge::Left,
        "right" => Edge::Right,
        _ => Edge::Bottom,
    };
    let vert = cfg.position != "bottom";
    win.set_anchor(edge, true);
    win.set_exclusive_zone(0);
    win.set_keyboard_mode(KeyboardMode::None);
    let row = gtk4::Box::new(if vert { Orientation::Vertical } else { Orientation::Horizontal }, 2);
    row.add_css_class("dock-frame");
    match cfg.position.as_str() {
        "left" => row.set_margin_start(6),
        "right" => row.set_margin_end(6),
        _ => row.set_margin_bottom(6),
    }
    let revealer = gtk4::Revealer::new();
    revealer.set_transition_type(match cfg.position.as_str() {
        "left" => gtk4::RevealerTransitionType::SlideRight,
        "right" => gtk4::RevealerTransitionType::SlideLeft,
        _ => gtk4::RevealerTransitionType::SlideUp,
    });
    revealer.set_transition_duration(190);
    revealer.set_child(Some(&row));
    revealer.set_reveal_child(true);
    revealer.set_halign(match cfg.position.as_str() {
        "left" => Align::Start,
        "right" => Align::End,
        _ => Align::Center,
    });
    revealer.set_valign(if vert { Align::Center } else { Align::End });
    win.set_child(Some(&revealer));
    // franja casi invisible en el borde de abajo (otra ventana pequeña): al tocarla con el puntero el Dock sube. Así, cuando el Dock está oculto, no queda ninguna superficie grande tapando clics
    let trigger = gtk4::ApplicationWindow::new(app);
    trigger.add_css_class("owee-dock");
    trigger.add_css_class("dock-trigger");
    trigger.set_decorated(false);
    trigger.init_layer_shell();
    trigger.set_layer(Layer::Top);
    trigger.set_namespace("owee-dock-trigger");
    trigger.set_anchor(edge, true);
    trigger.set_exclusive_zone(0);
    trigger.set_keyboard_mode(KeyboardMode::None);
    if vert {
        trigger.set_default_size(4, 380);
    } else {
        trigger.set_default_size(380, 4);
    }
    trigger.set_child(Some(&gtk4::Box::new(Orientation::Horizontal, 0)));
    let apps: Vec<gio::AppInfo> = gio::AppInfo::all();
    let d: D = Rc::new(Dock { win: win.clone(), row, revealer, trigger: trigger.clone(), cfg: RefCell::new(cfg.clone()), apps, wins: RefCell::new(vec![]), parts: RefCell::new(vec![]), hover: Cell::new(false), menus: Cell::new(0), timer: RefCell::new(None), keys: RefCell::new(vec![]), bounce: RefCell::new(Default::default()), bouncer: RefCell::new(None), remap: Cell::new(false), desk: Cell::new(0), sep_at: Cell::new(None), cur: RefCell::new(vec![]), target: RefCell::new(vec![]), anim: RefCell::new(None) });
    rebuild(&d);
    // puntero: subir al entrar, bajar al salir, zoom según la posición
    let mc = gtk4::EventControllerMotion::new();
    {
        let d2 = d.clone();
        mc.connect_enter(move |_, _, _| {
            d2.hover.set(true);
            reveal(&d2, true);
        });
        let d2 = d.clone();
        mc.connect_leave(move |_| {
            d2.hover.set(false);
            if d2.cfg.borrow().magnify {
                unmagnify(&d2);
            }
            schedule_hide(&d2);
        });
        let d2 = d.clone();
        mc.connect_motion(move |_, x, y| {
            if d2.cfg.borrow().magnify && d2.revealer.is_child_revealed() {
                // (x, y) son de la ventana; la fila está dentro de ella
                // posición respecto al centro de la ventana: no cambia aunque el Dock crezca o se encoja al ampliar
                let (ww, wh) = (d2.win.width() as f64, d2.win.height() as f64);
                magnify(&d2, if vertical(&d2) { y - wh / 2.0 } else { x - ww / 2.0 });
            }
        });
    }
    d.win.child().unwrap().add_controller(mc);
    {
        let tc = gtk4::EventControllerMotion::new();
        let d2 = d.clone();
        tc.connect_enter(move |_, _, _| reveal(&d2, true));
        trigger.child().unwrap().add_controller(tc);
    }
    // ventanas: el demonio las avisa; se reintenta cada 3 s si no está
    let (tx, rx) = async_channel::unbounded::<Event>();
    std::thread::spawn(move || loop {
        let tx2 = tx.clone();
        let _ = owee_ipc::watch(move |e| {
            let _ = tx2.send_blocking(e);
        });
        std::thread::sleep(std::time::Duration::from_secs(3));
    });
    {
        let d = d.clone();
        glib::spawn_future_local(async move {
            while let Ok(ev) = rx.recv().await {
                match ev {
                    Event::Windows { windows } => {
                        *d.wins.borrow_mut() = windows;
                        rebuild(&d);
                    }
                    Event::Desktops { current, .. } => {
                        if d.desk.get() != current {
                            d.desk.set(current);
                            rebuild(&d);
                        }
                    }
                    _ => {}
                }
            }
        });
    }
    // cambios de dock.json hechos desde Ajustes: se aplican al vuelo
    if let Ok(mon) = gio::File::for_path(cfg_path()).monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE) {
        let d2 = d.clone();
        mon.connect_changed(move |_, _, _, _| {
            let d = d2.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(250), move || {
                let c = load_cfg();
                if c.position != d.cfg.borrow().position {
                    std::process::exit(3); // owee-keep lo relanza con la posición nueva
                }
                d.trigger.set_visible(c.autohide);
                if !c.autohide {
                    reveal(&d, true);
                }
                *d.cfg.borrow_mut() = c;
                rebuild(&d);
            });
        });
        std::mem::forget(mon);
    }
    // al terminar de bajar, la superficie se encoge a la franja del borde: si no, un rectángulo invisible del tamaño del Dock seguiría tapando los clics de lo que hay debajo
    {
        let win2 = win.clone();
        d.revealer.connect_child_revealed_notify(move |r| {
            if !r.is_child_revealed() {
                win2.set_visible(false);
            }
        });
    }
    win.present();
    if cfg.autohide {
        trigger.present();
    }
    // al arrancar se ve un momento y luego se oculta
    if cfg.autohide {
        let d2 = d.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(2500), move || {
            if !d2.hover.get() {
                schedule_hide(&d2);
            }
        });
    }
    std::mem::forget(d);
}

fn main() -> glib::ExitCode {
    i18n::apply_locale();
    let app = gtk4::Application::builder().application_id("org.oweelinux.Dock").build();
    app.connect_activate(|app| {
        if app.windows().is_empty() {
            build(app);
        }
    });
    app.run()
}
