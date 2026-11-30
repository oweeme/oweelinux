//! owee-panel: panel superior de OweeLinux. GTK4 + layer-shell, un solo hilo, sin sondeos por segundo.
//! Izquierda: lanzador, escritorios y ventanas · Centro: hora y fecha · Derecha: red, brillo, volumen, batería y sesión.
//! Las ventanas llegan de owee-shelld por suscripción (un hilo bloqueado en el socket; cero sondeos).
mod corners;
mod i18n;
use i18n::{tr, tr_args};
mod notif;
mod pop;
mod switcher;
mod tray;
mod theme;
use gtk4::prelude::*;
use gtk4::{gio, glib, Align, Application, ApplicationWindow, CenterBox, Label, ListBox, MenuButton, Orientation, Popover, ScrolledWindow, SearchEntry};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use owee_ipc::{Event, Window};


/// ¿Está instalado y activado el Dock? (~/.config/owee/dock.json, «enabled», por defecto sí)
fn dock_enabled() -> bool {
    if !std::path::Path::new("/usr/libexec/owee/owee-dock").exists() {
        return false;
    }
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| glib::home_dir().join(".config"));
    std::fs::read_to_string(base.join("owee").join("dock.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|j| j.get("enabled").and_then(|v| v.as_bool())).unwrap_or(true)
}

fn battery_text() -> Option<(String, bool)> {
    use owee_pal::Power;
    let b = owee_pal::system().battery().ok()?;
    Some((format!("{}{}%", if b.charging { "⚡ " } else { "" }, b.percent), b.percent <= 15 && !b.charging))
}

/// ¿La ventana con este app_id es de esta aplicación? (mismo criterio que para buscar iconos)
fn window_is_app(app_id: &str, app: &gio::AppInfo) -> bool {
    let lower = app_id.to_lowercase();
    let tail = lower.rsplit('.').next().unwrap_or(&lower).to_string();
    let stem = app.id().map(|i| i.trim_end_matches(".desktop").to_lowercase()).unwrap_or_default();
    let wm = app.downcast_ref::<gio::DesktopAppInfo>().and_then(|d| d.startup_wm_class()).map(|c| c.to_lowercase()).unwrap_or_default();
    // Nuestros .desktop propios no siempre llevan StartupWMClass: se enlazan a mano con el app_id de su ventana.
    let own = matches!((stem.as_str(), lower.as_str()), ("owee-settings" | "org.oweelinux.settings", "org.oweelinux.settings") | ("owee-store", "org.kde.discover" | "org.gnome.software"));
    own || wm == lower || stem == lower || stem == tail || stem.ends_with(&format!(".{tail}"))
}

/// Aplicaciones que solo tienen una ventana principal: lo dice su .desktop (`SingleMainWindow=true`) o están en esta lista.
fn is_single_window(app: &gio::AppInfo) -> bool {
    const KNOWN: [&str; 5] = ["org.oweelinux.settings", "owee-settings", "org.kde.discover", "org.gnome.software", "owee-store"];
    let stem = app.id().map(|i| i.trim_end_matches(".desktop").to_lowercase()).unwrap_or_default();
    KNOWN.contains(&stem.as_str()) || app.downcast_ref::<gio::DesktopAppInfo>().map(|d| d.boolean("SingleMainWindow")).unwrap_or(false)
}

/// Si la app es de ventana única y está abierta en otro escritorio: esa ventana.
fn single_window_elsewhere(app: &gio::AppInfo) -> Option<Window> {
    if !is_single_window(app) {
        return None;
    }
    let cur = switcher::current();
    switcher::windows().into_iter().find(|w| window_is_app(&w.app_id, app) && w.desktop != 0 && w.desktop != cur)
}

/// Mientras un menú del panel está abierto, el panel pide el teclado en exclusiva: si no, al abrir el lanzador con Súper (sin hacer clic) lo que se escribe iba a la ventana
/// que tenía el foco (el editor, las notas…) y Esc no cerraba el menú. Al cerrarse vuelve a «a demanda» para no robar el teclado.
fn grab_keys(win: &ApplicationWindow, btn: &MenuButton) {
    if let Some(p) = btn.popover() {
        let w = win.clone();
        p.connect_show(move |_| { w.set_layer(Layer::Overlay); w.set_keyboard_mode(KeyboardMode::Exclusive); w.queue_resize(); });
        let w = win.clone();
        p.connect_hide(move |_| { w.set_keyboard_mode(KeyboardMode::OnDemand); w.set_layer(Layer::Top); w.queue_resize(); });
    }
}

/// Ventana de menú propia (capa Overlay, teclado exclusivo desde que se muestra): Esc y perder el foco la cierran. Ver build_launcher.
fn menu_window(namespace: &str, top: bool, left: bool, right: bool) -> gtk4::Window {
    let w = gtk4::Window::builder().decorated(false).resizable(false).build();
    w.init_layer_shell();
    w.set_layer(Layer::Overlay);
    w.set_namespace(namespace);
    for (e, on) in [(Edge::Top, top), (Edge::Left, left), (Edge::Right, right)] { w.set_anchor(e, on); }
    w.set_margin(Edge::Top, 6);
    w.set_margin(Edge::Left, 6);
    w.set_margin(Edge::Right, 6);
    w.set_keyboard_mode(KeyboardMode::Exclusive);
    w.add_css_class("launcher-win");
    let esc = gtk4::EventControllerKey::new();
    esc.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let p = w.clone();
    esc.connect_key_pressed(move |_, k, _, _| if k == gtk4::gdk::Key::Escape { p.set_visible(false); glib::Propagation::Stop } else { glib::Propagation::Proceed });
    w.add_controller(esc);
    let seen = std::rc::Rc::new(std::cell::Cell::new(false));
    w.connect_is_active_notify(move |w| {
        if w.is_active() { seen.set(true); } else if seen.get() { seen.set(false); w.set_visible(false); }
    });
    w
}

fn home_str() -> String { glib::home_dir().to_string_lossy().to_string() }

fn build_launcher() -> (gtk4::Button, gtk4::Window) {
    let apps: std::rc::Rc<std::cell::RefCell<Vec<gio::AppInfo>>> = Default::default();
    let list = ListBox::new();
    list.set_selection_mode(gtk4::SelectionMode::Single);
    // Se vuelve a leer la lista cada vez que se abre el menú: un programa recién instalado (.deb, Flatpak) aparece sin reiniciar la sesión.
    let refill = {
        let apps = apps.clone();
        let list = list.clone();
        move || {
            while let Some(r) = list.row_at_index(0) { list.remove(&r); }
            let mut v: Vec<_> = gio::AppInfo::all().into_iter().filter(|a| a.should_show()).collect();
            v.sort_by_key(|a| a.name().to_lowercase());
            for app in &v {
                let row = gtk4::ListBoxRow::new();
                let b = gtk4::Box::new(Orientation::Horizontal, 8);
                if let Some(icon) = app.icon() {
                    let img = gtk4::Image::from_gicon(&icon);
                    img.set_pixel_size(24);
                    b.append(&img);
                }
                let name = Label::new(Some(&app.name()));
                name.set_halign(Align::Start);
                b.append(&name);
                row.set_child(Some(&b));
                row.set_widget_name(&app.name().to_lowercase());
                list.append(&row);
            }
            *apps.borrow_mut() = v;
        }
    };
    refill();
    let entry = SearchEntry::new();
    // El lanzador es su PROPIA ventana en la capa «Overlay» con teclado exclusivo desde que se muestra (como wofi o fuzzel): con un menú del panel, labwc no le daba el teclado
    // si se abría con la tecla Súper sin hacer clic, y lo que se escribía iba a la ventana de debajo (y Esc no cerraba).
    let pop = gtk4::Window::builder().decorated(false).resizable(false).build();
    pop.init_layer_shell();
    pop.set_layer(Layer::Overlay);
    pop.set_namespace("owee-launcher");
    pop.set_anchor(Edge::Top, true);
    pop.set_anchor(Edge::Left, true);
    pop.set_margin(Edge::Top, 6);
    pop.set_margin(Edge::Left, 6);
    pop.set_keyboard_mode(KeyboardMode::Exclusive);
    pop.add_css_class("launcher-win");
    {
        let entry = entry.clone();
        // las filas de archivos (nombre que empieza por \u{1}) siempre se ven: ya vienen filtradas por la búsqueda
        list.set_filter_func(move |row| { let n = row.widget_name(); n.starts_with('\u{1}') || n.contains(entry.text().to_lowercase().as_str()) });
    }
    // Búsqueda universal: además de las aplicaciones, se buscan archivos y carpetas del usuario cuyo nombre contenga lo escrito (se espera un instante a que termine de teclear)
    let gen: std::rc::Rc<std::cell::Cell<u32>> = Default::default();
    let clear_files = {
        let list = list.clone();
        move || { for r in (0..).map_while(|i| list.row_at_index(i)).collect::<Vec<_>>() { if r.widget_name().starts_with('\u{1}') { list.remove(&r); } } }
    };
    {
        let (list, gen, clear_files) = (list.clone(), gen.clone(), clear_files.clone());
        entry.connect_search_changed(move |e| {
            clear_files();
            let g = gen.get().wrapping_add(1);
            gen.set(g);
            let q: String = e.text().chars().filter(|c| !"*?[]\\".contains(*c)).collect();
            if q.trim().chars().count() >= 2 {
                let (list, gen, clear_files) = (list.clone(), gen.clone(), clear_files.clone());
                glib::spawn_future_local(async move {
                    glib::timeout_future(std::time::Duration::from_millis(300)).await;
                    if gen.get() != g { return; }
                    let q2 = q.trim().to_string();
                    let found = gio::spawn_blocking(move || {
                        let home = glib::home_dir();
                        let out = std::process::Command::new("timeout").args(["2", "find"]).arg(&home)
                            .args(["-maxdepth", "7", "-not", "-path", "*/.*", "-iname"]).arg(format!("*{}*", q2)).output();
                        let text = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
                        let mut v: Vec<String> = text.lines().take(60).map(|l| l.to_string()).collect();
                        v.sort_by_key(|p| (!std::path::Path::new(p).is_dir(), p.len()));
                        v.truncate(8);
                        v
                    }).await.unwrap_or_default();
                    if gen.get() != g { return; }
                    clear_files();
                    for path in found {
                        let f = std::path::Path::new(&path);
                        let row = gtk4::ListBoxRow::new();
                        let b = gtk4::Box::new(Orientation::Horizontal, 8);
                        let img = gtk4::Image::from_icon_name(if f.is_dir() { "folder" } else { "text-x-generic" });
                        img.set_pixel_size(24);
                        b.append(&img);
                        let col = gtk4::Box::new(Orientation::Vertical, 0);
                        let name = Label::new(f.file_name().and_then(|n| n.to_str()));
                        name.set_halign(Align::Start);
                        let dir = Label::new(f.parent().and_then(|d| d.to_str()).map(|d| d.replacen(&home_str(), "~", 1)).as_deref());
                        dir.set_halign(Align::Start);
                        dir.add_css_class("dim-label");
                        col.append(&name); col.append(&dir);
                        b.append(&col);
                        row.set_child(Some(&b));
                        row.set_widget_name(&format!("\u{1}{}", path));
                        list.append(&row);
                    }
                });
            }
            list.invalidate_filter();
            if let Some(r) = (0..).map_while(|i| list.row_at_index(i)).find(|r| r.is_child_visible()) {
                list.select_row(Some(&r));
            }
        });
    }
    let launch = {
        let apps = apps.clone();
        let pop = pop.clone();
        move |list: &ListBox, row: &gtk4::ListBoxRow| {
            let wn = row.widget_name();
            if let Some(path) = wn.strip_prefix('\u{1}') {
                let _ = gio::AppInfo::launch_default_for_uri(&gio::File::for_path(path).uri(), None::<&gio::AppLaunchContext>);
            } else if let Some(app) = apps.borrow().get(row.index() as usize) {
                // Apps de ventana única (Ajustes, Discover…): si ya están abiertas en otro escritorio, se va a donde están en vez de no hacer nada.
                match single_window_elsewhere(app) {
                    Some(w) => switcher::go_to(&w),
                    None => { let _ = app.launch(&[], None::<&gio::AppLaunchContext>); }
                }
            }
            pop.set_visible(false);
            let _ = list;
        }
    };
    list.connect_row_activated(launch.clone());
    // Intro en el buscador: abre la aplicación seleccionada (la primera que coincide).
    {
        let list = list.clone();
        entry.connect_activate(move |_| {
            if let Some(row) = list.selected_row().or_else(|| (0..).map_while(|i| list.row_at_index(i)).find(|r| r.is_child_visible())) {
                launch(&list, &row);
            }
        });
    }
    // flechas arriba/abajo (y Re Pág / Av Pág) mueven la selección sin salir del buscador; Intro abre
    {
        let (list, e2) = (list.clone(), entry.clone());
        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        keys.connect_key_pressed(move |_, k, _, _| {
            let step: i32 = match k {
                gtk4::gdk::Key::Down => 1, gtk4::gdk::Key::Up => -1,
                gtk4::gdk::Key::Page_Down => 8, gtk4::gdk::Key::Page_Up => -8,
                _ => return glib::Propagation::Proceed,
            };
            let rows: Vec<gtk4::ListBoxRow> = (0..).map_while(|i| list.row_at_index(i)).filter(|r| r.is_child_visible()).collect();
            if rows.is_empty() { return glib::Propagation::Stop; }
            let cur = list.selected_row().and_then(|s| rows.iter().position(|r| *r == s)).map(|p| p as i32).unwrap_or(if step > 0 { -1 } else { rows.len() as i32 });
            let to = (cur + step).clamp(0, rows.len() as i32 - 1) as usize;
            list.select_row(Some(&rows[to]));
            rows[to].grab_focus();
            e2.grab_focus();
            e2.set_position(-1);
            glib::Propagation::Stop
        });
        entry.add_controller(keys);
    }
    let scroll = ScrolledWindow::builder().child(&list).min_content_height(380).min_content_width(320).build();
    let col = gtk4::Box::new(Orientation::Vertical, 6);
    col.append(&entry);
    col.append(&scroll);
    col.add_css_class("launcher-card");
    pop.set_child(Some(&col));
    {
        let esc = gtk4::EventControllerKey::new();
        esc.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let p = pop.clone();
        esc.connect_key_pressed(move |_, k, _, _| {
            if k == gtk4::gdk::Key::Escape { p.set_visible(false); glib::Propagation::Stop } else { glib::Propagation::Proceed }
        });
        pop.add_controller(esc);
        // al hacer clic fuera (la ventana pierde el foco) se cierra, como un menú
        let seen = std::rc::Rc::new(std::cell::Cell::new(false));
        let s2 = seen.clone();
        pop.connect_is_active_notify(move |w| {
            if w.is_active() { s2.set(true); } else if s2.get() { s2.set(false); w.set_visible(false); }
        });
        let entry = entry.clone();
        pop.connect_show(move |_| {
            refill();
            entry.set_text("");
            entry.grab_focus();
        });
    }
    let label = Label::new(Some("Owee"));
    let arrow = gtk4::Image::from_icon_name("pan-down-symbolic");
    let inner = gtk4::Box::new(Orientation::Horizontal, 6);
    inner.append(&label);
    inner.append(&arrow);
    let btn = gtk4::Button::new();
    btn.set_child(Some(&inner));
    btn.add_css_class("launcher");
    let p = pop.clone();
    btn.connect_clicked(move |_| { if p.is_visible() { p.set_visible(false) } else { p.present() } });
    (btn, pop)
}

/// Ir al escritorio N: la llamada va en otro hilo para que la interfaz nunca espere al demonio.
fn goto_desktop(n: u32) {
    std::thread::spawn(move || {
        let _ = owee_ipc::call(&owee_ipc::Request::Goto { n });
    });
}

/// Pequeño botón de estado: icono + texto opcional; abre su ventanita. Oculto hasta que el demonio mande su primer dato.
fn chip(pop: &Popover) -> (MenuButton, gtk4::Image, Label) {
    let b = MenuButton::new();
    b.add_css_class("chip");
    b.set_visible(false);
    b.set_popover(Some(pop));
    let row = gtk4::Box::new(Orientation::Horizontal, 0);
    let img = gtk4::Image::new();
    let l = Label::new(None);
    row.append(&img);
    row.append(&l);
    b.set_child(Some(&row));
    (b, img, l)
}

/// Rueda sobre un chip: sube o baja de 5 en 5 desde el valor actual (compartido con el evento que lo actualiza).
fn wheel(b: &MenuButton, cur: &std::rc::Rc<std::cell::Cell<u32>>, send: fn(u32)) {
    let sc = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
    let cur = cur.clone();
    sc.connect_scroll(move |_, _, dy| {
        let to = if dy < 0.0 { (cur.get() + 5).min(100) } else { cur.get().saturating_sub(5) };
        cur.set(to);
        send(to);
        glib::Propagation::Stop
    });
    b.add_controller(sc);
}

/// Menú de sesión: bloquear, cerrar sesión, reiniciar y apagar (estas dos piden pulsar otra vez para confirmar).
fn build_power() -> (gtk4::Button, gtk4::Window) {
    const ACTIONS: [(&str, &str, &[&str], bool); 4] = [
        ("Bloquear pantalla", "system-lock-screen-symbolic", &["/usr/libexec/owee/owee-lock"], false),
        ("Cerrar sesión", "system-log-out-symbolic", &["labwc", "--exit"], false),
        ("Reiniciar", "system-reboot-symbolic", &["@reboot"], true),
        ("Apagar", "system-shutdown-symbolic", &["@poweroff"], true),
    ];
    let pop = menu_window("owee-power", true, false, true);
    let col = gtk4::Box::new(Orientation::Vertical, 2);
    col.add_css_class("launcher-card");
    let mut first: Option<gtk4::Button> = None;
    for (label, icon, argv, confirm) in ACTIONS {
        let b = gtk4::Button::new();
        b.add_css_class("pw");
        let row = gtk4::Box::new(Orientation::Horizontal, 8);
        row.append(&gtk4::Image::from_icon_name(icon));
        let l = Label::new(Some(&tr(label)));
        l.set_halign(Align::Start);
        row.append(&l);
        b.set_child(Some(&row));
        let armed = std::rc::Rc::new(std::cell::Cell::new(false));
        let pop = pop.clone();
        b.connect_clicked(move |b| {
            if confirm && !armed.get() {
                armed.set(true);
                b.add_css_class("confirm");
                l.set_text(&tr_args("¿{0}? Pulsa otra vez", &[&tr(label)]));
                return;
            }
            armed.set(false);
            b.remove_css_class("confirm");
            l.set_text(&tr(label));
            pop.set_visible(false);
            std::thread::spawn(move || {
                use owee_pal::Power;
                // Apagar o reiniciar desde el menú deja una marca: al volver a entrar se recuperan las ventanas que había abiertas (owee-run-labwc la lee). Cerrar sesión no la deja.
                if argv[0].starts_with('@') {
                    let dir = std::env::var("XDG_STATE_HOME").unwrap_or_else(|_| format!("{}/.local/state", std::env::var("HOME").unwrap_or_default()));
                    let _ = std::fs::create_dir_all(format!("{dir}/owee"));
                    let _ = std::fs::write(format!("{dir}/owee/keep-session"), "");
                }
                match argv[0] {
                    "@reboot" => { let _ = owee_pal::system().reboot(); }
                    "@poweroff" => { let _ = owee_pal::system().poweroff(); }
                    _ => { let _ = std::process::Command::new(argv[0]).args(&argv[1..]).status(); }
                }
            });
        });
        if first.is_none() { first = Some(b.clone()); }
        col.append(&b);
    }
    pop.set_child(Some(&col));
    // al abrir, el foco está en la primera opción: ↑/↓ o Tab recorren, Intro elige (Reiniciar y Apagar piden pulsar otra vez), Esc cierra
    pop.connect_show(move |_| { if let Some(f) = &first { f.grab_focus(); } });
    let btn = gtk4::Button::from_icon_name("system-shutdown-symbolic");
    btn.add_css_class("launcher");
    let p = pop.clone();
    btn.connect_clicked(move |_| { if p.is_visible() { p.set_visible(false) } else { p.present() } });
    (btn, pop)
}


fn call_async(req: owee_ipc::Request) {
    // Siempre en otro hilo: la interfaz nunca espera al demonio.
    std::thread::spawn(move || {
        let _ = owee_ipc::call(&req);
    });
}

/// Busca el icono de una aplicación por su app_id: .desktop con ese nombre (tal cual o en minúsculas), luego por el nombre de clase
/// de ventana (StartupWMClass) o el final del identificador, y por último un icono genérico (nunca el «prohibido» rojo).
fn find_icon(app_id: &str) -> gio::Icon {
    let lower = app_id.to_lowercase();
    let tail = lower.rsplit('.').next().unwrap_or(&lower).to_string();
    for id in [app_id.to_string(), lower.clone(), tail.clone()] {
        if let Some(i) = gio::DesktopAppInfo::new(&format!("{id}.desktop")).and_then(|a| a.icon()) {
            return i;
        }
    }
    for a in gio::AppInfo::all() {
        let Some(d) = a.downcast_ref::<gio::DesktopAppInfo>() else { continue };
        let wm = d.startup_wm_class().map(|c| c.to_lowercase()).unwrap_or_default();
        let stem = a.id().map(|i| i.trim_end_matches(".desktop").to_lowercase()).unwrap_or_default();
        if wm == lower || stem == lower || stem.ends_with(&format!(".{tail}")) || stem == tail {
            if let Some(i) = a.icon() {
                return i;
            }
        }
    }
    let theme = gtk4::IconTheme::for_display(&gtk4::gdk::Display::default().expect("sin pantalla"));
    for n in [lower.as_str(), tail.as_str()] {
        if theme.has_icon(n) {
            return gio::ThemedIcon::new(n).upcast();
        }
    }
    gio::ThemedIcon::new("application-x-executable").upcast()
}

fn app_icon(app_id: &str) -> gtk4::Image {
    thread_local! { static CACHE: std::cell::RefCell<std::collections::HashMap<String, gio::Icon>> = Default::default(); }
    let icon = CACHE.with(|c| c.borrow_mut().entry(app_id.to_string()).or_insert_with(|| find_icon(app_id)).clone());
    let img = gtk4::Image::from_gicon(&icon);
    img.set_pixel_size(22);
    img
}

fn activate_window(id: u32) {
    // Pulsar activa la ventana; la llamada al demonio va en otro hilo para que la interfaz nunca espere.
    std::thread::spawn(move || {
        let _ = owee_ipc::call(&owee_ipc::Request::Activate { id });
    });
}

/// Una aplicación en la barra: solo su icono. Con varias ventanas abiertas se agrupan en un botón con el número
/// y una ventanita para elegir cuál traer al frente (así la barra no crece sin límite).
fn task_group(ws: &[&Window]) -> gtk4::Widget {
    let first = ws[0];
    let tip = if ws.len() == 1 { first.title.clone() } else { format!("{} ({} ventanas)", first.app_id, ws.len()) };
    let active = ws.iter().any(|w| w.active);
    let all_min = ws.iter().all(|w| w.minimized);
    let content = gtk4::Overlay::new();
    content.set_child(Some(&app_icon(&first.app_id)));
    if ws.len() > 1 {
        let n = Label::new(Some(&ws.len().to_string()));
        n.add_css_class("task-count");
        n.set_halign(Align::End);
        n.set_valign(Align::End);
        content.add_overlay(&n);
    }
    let style = |w: &gtk4::Widget| {
        w.add_css_class("task");
        if active { w.add_css_class("active") }
        if all_min { w.add_css_class("min") }
        w.set_tooltip_text(Some(&tip));
    };
    if ws.len() == 1 {
        let b = gtk4::Button::new();
        b.set_child(Some(&content));
        style(b.upcast_ref());
        let id = first.id;
        b.connect_clicked(move |_| activate_window(id));
        b.upcast()
    } else {
        let pop = Popover::new();
        let col = gtk4::Box::new(Orientation::Vertical, 2);
        for w in ws {
            let row = gtk4::Button::new();
            row.add_css_class("pw");
            let l = Label::new(Some(&w.title));
            l.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            l.set_max_width_chars(34);
            l.set_halign(Align::Start);
            row.set_child(Some(&l));
            let (id, pop) = (w.id, pop.clone());
            row.connect_clicked(move |_| {
                pop.popdown();
                activate_window(id);
            });
            col.append(&row);
        }
        pop.set_child(Some(&col));
        let b = MenuButton::new();
        b.set_child(Some(&content));
        b.set_popover(Some(&pop));
        style(b.upcast_ref());
        b.upcast()
    }
}

/// Agrupa por aplicación manteniendo el orden en que aparecieron.
fn group_by_app(windows: &[Window]) -> Vec<Vec<&Window>> {
    let mut groups: Vec<Vec<&Window>> = vec![];
    for w in windows {
        match groups.iter_mut().find(|g| g[0].app_id == w.app_id) {
            Some(g) => g.push(w),
            None => groups.push(vec![w]),
        }
    }
    groups
}

fn activate(app: &Application) {
    // si ya hay una barra, otra orden de «activar» (un segundo owee-panel que arranca y se la entrega a este) no debe crear una segunda
    if !app.windows().is_empty() {
        return;
    }
    let provider = gtk4::CssProvider::new();
    theme::apply(&provider);   // colores e iconos del tema elegido en Ajustes (y se reaplica solo si cambia)
    gtk4::style_context_add_provider_for_display(
        &gtk4::gdk::Display::default().expect("sin pantalla"),
        &provider,
        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    std::mem::forget(theme::watch(provider.clone()));
    let win = ApplicationWindow::new(app);
    win.add_css_class("owee-panel");
    win.init_layer_shell();
    win.set_layer(Layer::Top);
    win.set_namespace("owee-panel");
    // Sin esto el panel nunca recibe teclado y no se puede escribir en el buscador del lanzador ni en la contraseña del WiFi.
    win.set_keyboard_mode(KeyboardMode::OnDemand);
    for e in [Edge::Top, Edge::Left, Edge::Right] {
        win.set_anchor(e, true);
        win.set_margin(e, 6);
    }
    win.auto_exclusive_zone_enable();
    win.set_default_size(-1, 34);

    let bar = CenterBox::new();
    let left = gtk4::Box::new(Orientation::Horizontal, 4);
    let (launcher_b, launcher_w) = build_launcher();
    left.append(&launcher_b);
    let desks = gtk4::Box::new(Orientation::Horizontal, 2);
    desks.add_css_class("desks");
    left.append(&desks);
    // Rueda sobre los escritorios: anterior/siguiente.
    let cur = std::rc::Rc::new(std::cell::Cell::new((1u32, 1u32)));
    let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
    {
        let cur = cur.clone();
        scroll.connect_scroll(move |_, _, dy| {
            let (c, n) = cur.get();
            let to = if dy > 0.0 { c + 1 } else { c.saturating_sub(1) };
            if (1..=n).contains(&to) { goto_desktop(to) }
            glib::Propagation::Stop
        });
    }
    desks.add_controller(scroll);
    let tasks = gtk4::Box::new(Orientation::Horizontal, 2);
    // con el Dock activo, las ventanas abiertas se ven allí (como en un Mac) y la barra de arriba no las repite
    if !dock_enabled() {
        left.append(&tasks);
    }
    bar.set_start_widget(Some(&left));

    // Suscripción a las ventanas: el hilo se bloquea leyendo el socket y manda cada lista por un canal a la interfaz.
    // Si el demonio no está o se cae, se reintenta cada 3 s en el propio hilo; el panel sigue funcionando.
    let (tx, rx) = async_channel::unbounded::<Event>();
    std::thread::spawn(move || loop {
        let tx2 = tx.clone();
        let _ = owee_ipc::watch(move |e| { let _ = tx2.send_blocking(e); });
        std::thread::sleep(std::time::Duration::from_secs(3));
    });
    // Indicador de grabación (owee-capture --record): botón rojo con el tiempo; pulsarlo para. El reloj solo corre mientras se graba.
    let rec_b = gtk4::Button::new();
    rec_b.add_css_class("rec");
    rec_b.set_visible(false);
    rec_b.set_tooltip_text(Some(&tr("Grabando la pantalla: clic para parar")));
    rec_b.connect_clicked(|_| {
        std::thread::spawn(|| {
            let _ = std::process::Command::new("/usr/libexec/owee/owee-shot").arg("--record").status();
        });
    });
    let rec_timer: std::rc::Rc<std::cell::RefCell<Option<glib::SourceId>>> = std::rc::Rc::new(std::cell::RefCell::new(None));
    let (net_pop, net_cur) = pop::network();
    let vol_s = std::rc::Rc::new(pop::Slider::new(0.0, |p| call_async(owee_ipc::Request::SetVolume { percent: p }), Some(&tr("🔊 Sonido activo · pulsa para silenciar"))));
    let bri_s = std::rc::Rc::new(pop::Slider::new(1.0, |p| call_async(owee_ipc::Request::SetBrightness { percent: p }), None));
    vol_s.extra.as_ref().unwrap().connect_clicked(|_| call_async(owee_ipc::Request::ToggleMute));
    vol_s.pop.connect_show(|_| call_async(owee_ipc::Request::Refresh));   // al abrir, se lee el estado real (puede haber cambiado desde Ajustes)
    let (net_b, net_i, _net_l) = chip(&net_pop);
    let (bri_b, bri_i, bri_l) = chip(&bri_s.pop);
    let (vol_b, vol_i, vol_l) = chip(&vol_s.pop);
    let bri_cur = std::rc::Rc::new(std::cell::Cell::new(50u32));
    let vol_cur = std::rc::Rc::new(std::cell::Cell::new(50u32));
    wheel(&bri_b, &bri_cur, |p| call_async(owee_ipc::Request::SetBrightness { percent: p }));
    wheel(&vol_b, &vol_cur, |p| call_async(owee_ipc::Request::SetVolume { percent: p }));
    {
        let net_b = net_b.clone();
        let net_i = net_i.clone();
        let bri_b = bri_b.clone();
        let bri_i = bri_i.clone();
        let bri_l = bri_l.clone();
        let bri_cur = bri_cur.clone();
        let vol_b = vol_b.clone();
        let vol_i = vol_i.clone();
        let vol_l = vol_l.clone();
        let vol_cur = vol_cur.clone();
        let (vol_s, bri_s, net_cur) = (vol_s.clone(), bri_s.clone(), net_cur.clone());
        let win_c = win.clone();
        let (rec_b, rec_timer) = (rec_b.clone(), rec_timer.clone());
    let all_wins: std::rc::Rc<std::cell::RefCell<Vec<owee_ipc::Window>>> = Default::default();
    // Solo se muestran las ventanas del escritorio actual (desktop 0 = desconocido: se muestra siempre).
    let rebuild = {
        let (tasks, all_wins, cur) = (tasks.clone(), all_wins.clone(), cur.clone());
        move || {
            while let Some(c) = tasks.first_child() { tasks.remove(&c); }
            let here = cur.get().0;
            let shown: Vec<owee_ipc::Window> = all_wins.borrow().iter().filter(|w| w.desktop == 0 || w.desktop == here).cloned().collect();
            for g in group_by_app(&shown) { tasks.append(&task_group(&g)); }
        }
    };
    // Con CUALQUIER ventana maximizada en este escritorio (aunque no sea la activa) el panel se pega a los bordes, sin huecos ni esquinas redondas: no cambia al pasar de una ventana a otra.
    let update_compact = {
        let (all_wins, cur, win_c) = (all_wins.clone(), cur.clone(), win.clone());
        move || {
            let here = cur.get().0;
            let compact = all_wins.borrow().iter().any(|w| w.maximized && !w.minimized && (w.desktop == 0 || w.desktop == here));
            let m = if compact { 0 } else { 6 };
            for e in [Edge::Top, Edge::Left, Edge::Right] { win_c.set_margin(e, m); }
            if compact { win_c.add_css_class("compact") } else { win_c.remove_css_class("compact") }
        }
    };
    glib::spawn_future_local(async move {
        while let Ok(ev) = rx.recv().await {
            match ev {
                Event::Windows { windows } => {
                    *all_wins.borrow_mut() = windows.clone();
                    switcher::update_windows(&windows, cur.get().0);
                    rebuild();
                    update_compact();
                }
                Event::Recording { active, since } => {
                    if let Some(id) = rec_timer.borrow_mut().take() {
                        id.remove();
                    }
                    if active {
                        let b = rec_b.clone();
                        let upd = move || {
                            let el = ((glib::real_time() / 1_000_000) as u64).saturating_sub(since);
                            b.set_label("●");
                            b.set_tooltip_text(Some(&format!("{} {:02}:{:02} · {}", tr("Grabando"), el / 60, el % 60, tr("clic para parar"))));
                        };
                        upd();
                        rec_b.set_visible(true);
                        let u2 = upd.clone();
                        *rec_timer.borrow_mut() = Some(glib::timeout_add_seconds_local(1, move || {
                            u2();
                            glib::ControlFlow::Continue
                        }));
                    } else {
                        rec_b.set_visible(false);
                        // se conserva el archivo: owee-shot lo lee al terminar para tapar el indicador
                    }
                }
                Event::Audio { volume, muted } => {
                    vol_cur.set(volume);
                    vol_s.set(volume);
                    let name = if muted || volume == 0 { "audio-volume-muted-symbolic" } else if volume < 34 { "audio-volume-low-symbolic" } else if volume < 67 { "audio-volume-medium-symbolic" } else { "audio-volume-high-symbolic" };
                    vol_i.set_icon_name(Some(name));
                    vol_l.set_text(&if muted { "silencio".to_string() } else { format!("{volume}%") });
                    if let Some(b) = vol_s.extra.as_ref() { b.set_label(&tr(if muted { "🔇 Silenciado · pulsa para activar el sonido" } else { "🔊 Sonido activo · pulsa para silenciar" })) }
                    if muted { vol_b.add_css_class("off") } else { vol_b.remove_css_class("off") }
                    vol_b.set_tooltip_text(Some(&tr("Volumen: rueda para cambiar, clic para el control")));
                    vol_b.set_visible(true);
                }
                Event::Brightness { percent } => {
                    bri_cur.set(percent);
                    bri_s.set(percent);
                    bri_i.set_icon_name(Some("display-brightness-symbolic"));
                    bri_l.set_text(&format!("{percent}%"));
                    bri_b.set_tooltip_text(Some(&tr("Brillo: rueda para cambiar")));
                    bri_b.set_visible(true);
                }
                Event::Network { kind, name } => {
                    let icon = match kind.as_str() {
                        "wifi" => "network-wireless-symbolic",
                        "ethernet" => "network-wired-symbolic",
                        "none" => "network-offline-symbolic",
                        _ => "network-workgroup-symbolic",
                    };
                    net_i.set_icon_name(Some(icon));
                    net_cur.set_text(&if kind == "none" { tr("Sin conexión") } else { tr_args("Conectado: {0}", &[&name]) });
                    net_b.set_tooltip_text(Some(&if kind == "none" { tr("Sin conexión") } else { name.clone() }));
                    if kind == "none" { net_b.add_css_class("off") } else { net_b.remove_css_class("off") }
                    net_b.set_visible(true);
                }
                Event::Desktops { current, count } => {
                    cur.set((current, count));
                    switcher::update_desktops(current, count);
                    rebuild();
                    update_compact();
                    while let Some(c) = desks.first_child() { desks.remove(&c); }
                    for i in 1..=count {
                        let b = gtk4::Button::with_label(&i.to_string());
                        if i == current { b.add_css_class("on") }
                        b.connect_clicked(move |_| goto_desktop(i));
                        desks.append(&b);
                    }
                }
            }
        }
    });
    }

    let clock = Label::new(None);
    let date = Label::new(None);
    date.add_css_class("dim");
    let clock_row = gtk4::Box::new(Orientation::Horizontal, 0);
    clock_row.append(&clock);
    clock_row.append(&date);
    let clock_b = MenuButton::new();
    clock_b.add_css_class("chip");
    clock_b.set_child(Some(&clock_row));
    clock_b.set_popover(Some(&pop::calendar()));
    let clock_c = clock_b.clone();
    bar.set_center_widget(Some(&clock_b));

    let right = gtk4::Box::new(Orientation::Horizontal, 0);
    let bat = Label::new(None);
    right.append(&rec_b);
    // Bluetooth: solo aparece si el equipo tiene adaptador (se pregunta una vez a la PAL, en otro hilo).
    let bt_pop = pop::bluetooth();
    let (bt_b, bt_i, _bt_l) = chip(&bt_pop);
    bt_i.set_icon_name(Some("bluetooth-active-symbolic"));
    bt_b.set_tooltip_text(Some(&tr("Bluetooth")));
    {
        let (tx, rx) = async_channel::unbounded::<bool>();
        std::thread::spawn(move || {
            use owee_pal::Bluetooth;
            let _ = tx.send_blocking(!matches!(owee_pal::system().powered(), Err(owee_pal::Error::Unsupported)));
        });
        let bt_b = bt_b.clone();
        glib::spawn_future_local(async move {
            if let Ok(true) = rx.recv().await {
                bt_b.set_visible(true);
            }
        });
    }
    let tray_box = gtk4::Box::new(Orientation::Horizontal, 0);
    tray::start(&tray_box);
    right.append(&tray_box);
    right.append(&bt_b);
    right.append(&net_b);
    right.append(&bri_b);
    right.append(&vol_b);
    right.append(&bat);
    let notif_b = notif::notifications();
    let cc_b = notif::control_center();
    right.append(&notif_b);
    right.append(&cc_b);
    let (power_b, power_w) = build_power();
    right.append(&power_b);
    let _ = (&notif_b, &cc_b);
    bar.set_end_widget(Some(&right));
    win.set_child(Some(&bar));

    // Una sola función de refresco; la hora cambia por minuto, así que se despierta 1 vez por minuto (alineada al reloj).
    let refresh = move || {
        let now = glib::DateTime::now_local().unwrap();
        clock.set_text(&now.format("%H:%M").unwrap());
        date.set_text(&now.format("%a %-d %b").unwrap());
        match battery_text() {
            Some((t, low)) => {
                bat.set_text(&t);
                bat.set_visible(true);
                if low { bat.add_css_class("warn") } else { bat.remove_css_class("warn") }
            }
            None => bat.set_visible(false),
        }
        60 - now.second() as u32
    };
    fn schedule(refresh: std::rc::Rc<dyn Fn() -> u32>) {
        let secs = refresh().max(1);
        glib::timeout_add_seconds_local_once(secs, move || schedule(refresh));
    }
    schedule(std::rc::Rc::new(refresh));
    // Acciones que llaman los atajos de rc.xml (`gapplication action org.oweelinux.PanelPrototype <nombre>`).
    {
        let add = |name: &str, f: Box<dyn Fn()>| {
            let a = gio::SimpleAction::new(name, None);
            a.connect_activate(move |_, _| f());
            app.add_action(&a);
        };
        let l = launcher_w.clone();
        add("launcher", Box::new(move || { if l.is_visible() { l.set_visible(false) } else { l.present() } }));
        let c = clock_c.clone();
        add("calendar", Box::new(move || c.popup()));
        let p = power_w.clone();
        add("power", Box::new(move || { if p.is_visible() { p.set_visible(false) } else { p.present() } }));
        let a = app.clone();
        add("overview", Box::new(move || switcher::toggle_desktops(&a)));
        let a = app.clone();
        add("desktops", Box::new(move || switcher::toggle_desktops(&a)));
        let a = app.clone();
        add("switcher-next", Box::new(move || switcher::step(&a, 1)));
        let a = app.clone();
        add("switcher-prev", Box::new(move || switcher::step(&a, -1)));
        // lo que se queda con el teclado (vista de escritorios, Alt+Tab, menús abiertos) se cierra antes de bloquear la pantalla
        let (l, c, p) = (launcher_w.clone(), clock_c.clone(), power_w.clone());
        add("close-overlays", Box::new(move || {
            switcher::close_all();
            l.set_visible(false);
            c.popdown();
            p.set_visible(false);
        }));
    }
    std::mem::forget(corners::start(app));
    win.present();
}

fn main() -> glib::ExitCode {
    i18n::apply_locale();
    let app = Application::builder().application_id("org.oweelinux.PanelPrototype").build();
    app.connect_activate(activate);
    app.run()
}
