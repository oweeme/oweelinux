//! Esquinas activas: cuatro ventanitas de 6×6 px en capa overlay. Con el puntero dentro 150 ms se ejecuta la acción
//! elegida en Ajustes → Escritorios (settings.json → "corners"); para repetirla hay que salir y volver a entrar.
use gtk4::prelude::*;
use gtk4::{gio, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

const NAMES: [(&str, [Edge; 2]); 4] = [("tl", [Edge::Top, Edge::Left]), ("tr", [Edge::Top, Edge::Right]), ("bl", [Edge::Bottom, Edge::Left]), ("br", [Edge::Bottom, Edge::Right])];

fn settings_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"));
    base.join("owee").join("settings.json")
}

/// Acciones por esquina; por defecto, solo arriba a la izquierda abre la vista general (igual que Ajustes).
fn read_actions() -> HashMap<String, String> {
    let mut m: HashMap<String, String> = [("tl", "overview"), ("tr", "none"), ("bl", "none"), ("br", "none")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    if let Some(c) = std::fs::read_to_string(settings_path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|j| j.get("corners").cloned()) {
        if let Some(o) = c.as_object() {
            for (k, v) in o {
                if m.contains_key(k) {
                    m.insert(k.clone(), v.as_str().unwrap_or("none").to_string());
                }
            }
        }
    }
    m
}

struct State {
    wins: HashMap<&'static str, ApplicationWindow>,
    actions: HashMap<String, String>,
}

fn run(app: &Application, action: &str) {
    let panel = |n: &str| app.activate_action(n, None);
    match action {
        "overview" | "launcher" | "calendar" => panel(action),
        "next" | "prev" => {
            let (cur, count) = (crate::switcher::current(), crate::switcher::count());
            let n = if action == "next" { cur % count + 1 } else { (cur + count - 2) % count + 1 };
            crate::goto_desktop(n);
        }
        "lock" => {
            let _ = std::process::Command::new("/usr/libexec/owee/owee-lock").spawn();
        }
        _ => {}
    }
}

fn make(app: &Application, st: &Rc<RefCell<State>>, k: &'static str, edges: &[Edge; 2]) {
    let w = ApplicationWindow::new(app);
    w.add_css_class("owee-corner");
    w.set_default_size(6, 6);
    w.set_decorated(false);
    w.init_layer_shell();
    w.set_layer(Layer::Overlay);
    w.set_namespace("owee-corner");
    w.set_keyboard_mode(KeyboardMode::None);
    w.set_exclusive_zone(-1);
    for e in edges {
        w.set_anchor(*e, true);
    }
    w.set_child(Some(&gtk4::Box::builder().width_request(6).height_request(6).build()));
    let armed = Rc::new(std::cell::Cell::new(true));
    let timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    let mc = gtk4::EventControllerMotion::new();
    {
        let (app, st, armed, timer) = (app.clone(), st.clone(), armed.clone(), timer.clone());
        mc.connect_enter(move |_, _, _| {
            if !armed.get() {
                return;
            }
            let (app, st, armed, t2) = (app.clone(), st.clone(), armed.clone(), timer.clone());
            let id = glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || {
                t2.borrow_mut().take();
                armed.set(false);
                let a = st.borrow().actions.get(k).cloned().unwrap_or_default();
                run(&app, &a);
            });
            *timer.borrow_mut() = Some(id);
        });
    }
    {
        mc.connect_leave(move |_| {
            if let Some(id) = timer.borrow_mut().take() {
                id.remove();
            }
            armed.set(true);
        });
    }
    w.add_controller(mc);
    w.present();
    st.borrow_mut().wins.insert(k, w);
}

fn apply(app: &Application, st: &Rc<RefCell<State>>) {
    st.borrow_mut().actions = read_actions();
    for (k, edges) in NAMES.iter() {
        let on = st.borrow().actions.get(*k).map(|a| a != "none").unwrap_or(false);
        let exists = st.borrow().wins.contains_key(k);
        if on && !exists {
            make(app, st, k, edges);
        }
        if let Some(w) = st.borrow().wins.get(k) {
            w.set_visible(on);
        }
    }
}

/// Crea las esquinas y las reconfigura al cambiar settings.json (Ajustes lo reescribe).
pub fn start(app: &Application) -> Option<gio::FileMonitor> {
    let st = Rc::new(RefCell::new(State { wins: HashMap::new(), actions: HashMap::new() }));
    apply(app, &st);
    let mon = gio::File::for_path(settings_path()).monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE).ok()?;
    let app = app.clone();
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    mon.connect_changed(move |_, _, _, _| {
        if let Some(id) = pending.borrow_mut().take() {
            id.remove();
        }
        let (app, st, p2) = (app.clone(), st.clone(), pending.clone());
        *pending.borrow_mut() = Some(glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || {
            p2.borrow_mut().take();
            if crate::i18n::changed() {
                // Cambió el idioma en Ajustes: el panel se reinicia a sí mismo para mostrarse en el idioma nuevo.
                use std::os::unix::process::CommandExt;
                // las apps residentes (la tienda) conservan el idioma con que arrancaron: se cierran para que el próximo arranque use el nuevo
                let _ = std::process::Command::new("gnome-software").arg("--quit").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).args(std::env::args().skip(1)).exec();
                }
            }
            apply(&app, &st);
        }));
    });
    Some(mon)
}
