//! Modo presentación nativo: dibujar sobre la pantalla (lápiz, resaltador, flecha, rectángulo), puntero láser y zoom.
//! Una sola instancia: `owee-capture --present` empieza (o alterna dibujar / usar el escritorio) y las órdenes `stop`, `clear`, `zoom`, `draw`, `pass`
//! se envían a la que ya está en marcha. Con «usar el escritorio» los clics atraviesan la superposición (los dibujos siguen visibles).
//! Límite de labwc: los clientes no reciben la posición del puntero fuera de su superficie; por eso el halo del cursor solo se ve al dibujar o con zoom.
use crate::{screencopy, ui::{draw_item, Item, Tool, BAR_CSS, COLORS}};
use gtk4::{cairo, gdk, gio, glib, prelude::*, Align, Application, ApplicationWindow, Button, DrawingArea, EventControllerKey, EventControllerMotion, EventControllerScroll, EventControllerScrollFlags, GestureDrag, Orientation, Overlay, ToggleButton};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{cell::RefCell, rc::Rc, time::{Duration, Instant}};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Draw,
    Pass,
    Zoom,
}

struct St {
    mode: Mode,
    items: Vec<Item>,
    cur: Option<Item>,
    tool: Tool,
    color: (f64, f64, f64),
    width: f64,
    pointer: Option<(f64, f64)>,
    trail: Vec<((f64, f64), Instant)>,
    zoom_img: Option<cairo::ImageSurface>,
    zoom_k: f64,
    hide_chrome: bool,
    bar_off: bool,
}

struct Ui {
    st: Rc<RefCell<St>>,
    win: ApplicationWindow,
    da: DrawingArea,
    bar: gtk4::Box,
    output: String,
}

const FADE: Duration = Duration::from_millis(900);

impl Ui {
    /// Aplica el modo: región de entrada (todo / solo la barra) y teclado.
    fn apply_mode(&self, mode: Mode) {
        self.st.borrow_mut().mode = mode;
        self.win.set_keyboard_mode(if mode == Mode::Pass { KeyboardMode::None } else { KeyboardMode::Exclusive });
        self.da.set_cursor_from_name(Some(if mode == Mode::Zoom { "zoom-in" } else if mode == Mode::Draw { "crosshair" } else { "default" }));
        let off = self.st.borrow().bar_off;
        self.bar.set_visible(mode != Mode::Zoom && !off);
        self.update_input();
        self.da.queue_draw();
    }

    fn update_input(&self) {
        let Some(surface) = self.win.surface() else { return };
        let mode = self.st.borrow().mode;
        let region = if mode == Mode::Pass {
            // Solo la barra recibe el ratón; el resto de la pantalla es del escritorio.
            let r = cairo::Region::create();
            if let Some(b) = self.bar.compute_bounds(&self.win) {
                let _ = r.union_rectangle(&cairo::RectangleInt::new(b.x() as i32 - 2, b.y() as i32 - 2, b.width() as i32 + 4, b.height() as i32 + 4));
            }
            r
        } else {
            cairo::Region::create_rectangle(&cairo::RectangleInt::new(0, 0, self.win.width().max(1), self.win.height().max(1)))
        };
        surface.set_input_region(&region);
    }

    fn start_zoom(&self) {
        // Se oculta la barra y el halo un instante para que no salgan en la imagen que se amplía.
        self.st.borrow_mut().hide_chrome = true;
        self.bar.set_visible(false);
        self.da.queue_draw();
        let (st, da, output) = (self.st.clone(), self.da.clone(), self.output.clone());
        let this = self.handle();
        glib::timeout_add_local_once(Duration::from_millis(150), move || {
            match screencopy::capture(Some(&output)) {
                Ok(shot) => {
                    let mut s = st.borrow_mut();
                    s.zoom_img = Some(crate::ui::surface_of(&shot));
                    s.zoom_k = 2.5;
                    s.hide_chrome = false;
                }
                Err(e) => {
                    st.borrow_mut().hide_chrome = false;
                    crate::ui::notify("Zoom", &format!("No se pudo capturar la pantalla: {e}"));
                }
            }
            let zoomed = st.borrow().zoom_img.is_some();
            this.apply_mode(if zoomed { Mode::Zoom } else { Mode::Draw });
            da.queue_draw();
        });
    }

    fn handle(&self) -> Ui {
        Ui { st: self.st.clone(), win: self.win.clone(), da: self.da.clone(), bar: self.bar.clone(), output: self.output.clone() }
    }

    fn clear(&self) {
        let mut s = self.st.borrow_mut();
        s.items.clear();
        s.cur = None;
        drop(s);
        self.da.queue_draw();
    }

    fn command(&self, app: &Application, cmd: &str) {
        let mode = self.st.borrow().mode;
        match cmd {
            "stop" => app.quit(),
            "clear" => self.clear(),
            // La barra no debe salir en capturas ni grabaciones: se oculta mientras dura (los dibujos sí se ven).
            "hidebar" | "showbar" | "togglebar" => {
                let off = self.st.borrow().bar_off;
                self.st.borrow_mut().bar_off = if cmd == "togglebar" { !off } else { cmd == "hidebar" };
                self.apply_mode(mode);
            }
            "zoom" => {
                if mode == Mode::Zoom {
                    self.st.borrow_mut().zoom_img = None;
                    self.apply_mode(Mode::Draw);
                } else {
                    self.start_zoom();
                }
            }
            "draw" => self.apply_mode(Mode::Draw),
            "pass" => self.apply_mode(Mode::Pass),
            _ => self.apply_mode(if mode == Mode::Pass { Mode::Draw } else { Mode::Pass }), // toggle
        }
    }
}

fn build(app: &Application) -> Ui {
    let css = gtk4::CssProvider::new();
    css.load_from_data(BAR_CSS);
    gtk4::style_context_add_provider_for_display(&gdk::Display::default().expect("sin pantalla"), &css, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);

    let win = ApplicationWindow::new(app);
    win.add_css_class("oc");
    win.init_layer_shell();
    win.set_layer(Layer::Overlay);
    win.set_namespace("owee-present");
    win.set_keyboard_mode(KeyboardMode::Exclusive);
    win.set_exclusive_zone(-1);
    for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
        win.set_anchor(e, true);
    }
    let mut output = String::new();
    if let Some(d) = gdk::Display::default() {
        if let Some(mon) = d.monitors().item(0).and_downcast::<gdk::Monitor>() {
            output = mon.connector().map(|c| c.to_string()).unwrap_or_default();
            win.set_monitor(&mon);
        }
    }

    let st = Rc::new(RefCell::new(St { mode: Mode::Draw, items: vec![], cur: None, tool: Tool::Pen, color: COLORS[0], width: 5.0, pointer: None, trail: vec![], zoom_img: None, zoom_k: 2.5, hide_chrome: false, bar_off: false }));
    // Solo para pruebas automáticas: trazos de ejemplo (OWEE_PRESENT_DEMO=1)
    if std::env::var_os("OWEE_PRESENT_DEMO").is_some() {
        let mut s = st.borrow_mut();
        s.items.push(Item { tool: Tool::Rect, pts: vec![(280.0, 150.0), (560.0, 215.0)], color: COLORS[0], width: 5.0, text: String::new() });
        s.items.push(Item { tool: Tool::Arrow, pts: vec![(700.0, 330.0), (520.0, 210.0)], color: COLORS[1], width: 5.0, text: String::new() });
        s.items.push(Item { tool: Tool::Highlight, pts: vec![(290.0, 168.0), (430.0, 169.0)], color: COLORS[2], width: 5.0, text: String::new() });
    }
    let da = DrawingArea::new();
    da.set_hexpand(true);
    da.set_vexpand(true);
    da.set_cursor_from_name(Some("crosshair"));
    {
        let st = st.clone();
        da.set_draw_func(move |_, cr, w, h| {
            let s = st.borrow();
            let dummy = cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1).unwrap();
            if s.mode == Mode::Zoom {
                // Si aún no llegó ningún movimiento del puntero (zoom desde el teclado), se centra en la pantalla.
                if let Some(img) = &s.zoom_img {
                    let (px, py) = s.pointer.unwrap_or((w as f64 / 2.0, h as f64 / 2.0));
                    let k = s.zoom_k;
                    cr.translate(px * (1.0 - k), py * (1.0 - k));
                    cr.scale(k * w as f64 / img.width() as f64, k * h as f64 / img.height() as f64);
                    let _ = cr.set_source_surface(img, 0.0, 0.0);
                    cr.source().set_filter(cairo::Filter::Good);
                    let _ = cr.paint();
                }
                return;
            }
            for it in s.items.iter().chain(s.cur.iter()) {
                draw_item(cr, &dummy, it);
            }
            if s.hide_chrome {
                return;
            }
            // Rastro del láser: se apaga solo.
            let now = Instant::now();
            for pair in s.trail.windows(2) {
                let age = now.duration_since(pair[1].1).as_secs_f64() / FADE.as_secs_f64();
                if age < 1.0 {
                    cr.set_source_rgba(1.0, 0.15, 0.1, 1.0 - age);
                    cr.set_line_width(5.0 * (1.0 - age * 0.6));
                    cr.set_line_cap(cairo::LineCap::Round);
                    cr.move_to((pair[0].0).0, (pair[0].0).1);
                    cr.line_to((pair[1].0).0, (pair[1].0).1);
                    let _ = cr.stroke();
                }
            }
            // Halo del puntero mientras se dibuja.
            if s.mode == Mode::Draw {
                if let Some((px, py)) = s.pointer {
                    if s.tool == Tool::Laser {
                        cr.set_source_rgba(1.0, 0.15, 0.1, 0.9);
                        cr.arc(px, py, 7.0, 0.0, std::f64::consts::TAU);
                        let _ = cr.fill();
                    } else {
                        cr.set_source_rgba(0.91, 0.71, 0.36, 0.28);
                        cr.arc(px, py, 26.0, 0.0, std::f64::consts::TAU);
                        let _ = cr.fill();
                    }
                }
            }
        });
    }

    let bar = gtk4::Box::new(Orientation::Horizontal, 2);
    bar.add_css_class("oc-bar");
    bar.set_halign(Align::Center);
    bar.set_valign(Align::End);
    bar.set_margin_bottom(28);
    let ui = Ui { st: st.clone(), win: win.clone(), da: da.clone(), bar: bar.clone(), output };

    let mk_tool = |label: &str, tip: &str, tool: Tool, group: Option<&ToggleButton>| {
        let b = ToggleButton::with_label(label);
        b.set_tooltip_text(Some(tip));
        if let Some(g) = group {
            b.set_group(Some(g));
        }
        let st = st.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                st.borrow_mut().tool = tool;
            }
        });
        b
    };
    let t_pen = mk_tool("✎", "Lápiz (P)", Tool::Pen, None);
    t_pen.set_active(true);
    for t in [t_pen.clone(), mk_tool("▮", "Resaltador (H)", Tool::Highlight, Some(&t_pen)), mk_tool("➚", "Flecha (A)", Tool::Arrow, Some(&t_pen)), mk_tool("▭", "Rectángulo (R)", Tool::Rect, Some(&t_pen)), mk_tool("◉", "Puntero láser (L)", Tool::Laser, Some(&t_pen))] {
        bar.append(&t);
    }
    bar.append(&gtk4::Separator::new(Orientation::Vertical));
    let c0 = ToggleButton::with_label("●");
    for (i, tip) in ["Coral (1)", "Verde (2)", "Ámbar (3)", "Crema (4)", "Tinta (5)"].iter().enumerate() {
        let b = if i == 0 { c0.clone() } else { ToggleButton::with_label("●") };
        b.add_css_class("col");
        b.add_css_class(&format!("c{i}"));
        b.set_tooltip_text(Some(tip));
        if i > 0 {
            b.set_group(Some(&c0));
        }
        let st = st.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                st.borrow_mut().color = COLORS[i];
            }
        });
        bar.append(&b);
    }
    c0.set_active(true);
    let thick = Button::with_label("━");
    thick.set_tooltip_text(Some("Grosor del trazo"));
    {
        let st = st.clone();
        thick.connect_clicked(move |_| {
            let mut s = st.borrow_mut();
            s.width = if s.width < 6.0 { 10.0 } else if s.width < 11.0 { 18.0 } else { 5.0 };
        });
    }
    bar.append(&thick);
    bar.append(&gtk4::Separator::new(Orientation::Vertical));
    let undo = Button::with_label("↶");
    undo.set_tooltip_text(Some("Deshacer (Ctrl+Z)"));
    let clear = Button::with_label("⌫");
    clear.set_tooltip_text(Some("Borrar todo (Supr)"));
    let zoom = Button::with_label("⌕");
    zoom.set_tooltip_text(Some("Zoom (Z): mueve el ratón para recorrer la pantalla, rueda para cambiar el aumento"));
    let pass = Button::with_label("✋");
    pass.set_tooltip_text(Some("Usar el escritorio (Esc): los dibujos se quedan; vuelve a dibujar con el mismo atajo"));
    let hide = Button::with_label("⌄");
    hide.set_tooltip_text(Some("Ocultar la barra (Super+Alt+B la muestra de nuevo): así no sale en una grabación"));
    let close = Button::with_label("✕");
    close.set_tooltip_text(Some("Terminar la presentación"));
    for b in [&undo, &clear, &zoom, &pass, &hide, &close] {
        bar.append(b);
    }
    {
        let u = ui.handle();
        undo.connect_clicked(move |_| {
            u.st.borrow_mut().items.pop();
            u.da.queue_draw();
        });
        let u = ui.handle();
        clear.connect_clicked(move |_| u.clear());
        let u = ui.handle();
        hide.connect_clicked(move |_| {
            u.st.borrow_mut().bar_off = true;
            let m = u.st.borrow().mode;
            u.apply_mode(m);
        });
        let (u, app2) = (ui.handle(), app.clone());
        zoom.connect_clicked(move |_| u.command(&app2, "zoom"));
        let (u, app2) = (ui.handle(), app.clone());
        pass.connect_clicked(move |_| u.command(&app2, "pass"));
        let app2 = app.clone();
        close.connect_clicked(move |_| app2.quit());
    }

    let overlay = Overlay::new();
    overlay.set_child(Some(&da));
    overlay.add_overlay(&bar);
    win.set_child(Some(&overlay));

    // ---- Puntero ----
    let motion = EventControllerMotion::new();
    {
        let (st1, da1) = (st.clone(), da.clone());
        motion.connect_motion(move |_, x, y| {
            let mut s = st1.borrow_mut();
            s.pointer = Some((x, y));
            let laser = s.tool == Tool::Laser && s.mode == Mode::Draw;
            if laser {
                s.trail.push(((x, y), Instant::now()));
                let n = s.trail.len();
                if n > 400 {
                    s.trail.drain(0..n - 400);
                }
            }
            drop(s);
            da1.queue_draw();
        });
        let (st2, da2) = (st.clone(), da.clone());
        motion.connect_leave(move |_| {
            st2.borrow_mut().pointer = None;
            da2.queue_draw();
        });
    }
    da.add_controller(motion);
    // Mientras haya rastro de láser, se redibuja para que se apague (el reloj solo corre entonces).
    {
        let (st, da) = (st.clone(), da.clone());
        glib::timeout_add_local(Duration::from_millis(40), move || {
            let mut s = st.borrow_mut();
            let now = Instant::now();
            s.trail.retain(|(_, t)| now.duration_since(*t) < FADE);
            let busy = !s.trail.is_empty();
            drop(s);
            if busy {
                da.queue_draw();
            }
            glib::ControlFlow::Continue
        });
    }
    let drag = GestureDrag::new();
    {
        let (st1, da1) = (st.clone(), da.clone());
        drag.connect_drag_begin(move |_, x, y| {
            let mut s = st1.borrow_mut();
            if s.mode == Mode::Draw && s.tool != Tool::Laser {
                let it = Item { tool: s.tool, pts: vec![(x, y)], color: s.color, width: s.width, text: String::new() };
                s.cur = Some(it);
            }
            drop(s);
            da1.queue_draw();
        });
        let (st2, da2) = (st.clone(), da.clone());
        drag.connect_drag_update(move |g, dx, dy| {
            let Some((x0, y0)) = g.start_point() else { return };
            let p = (x0 + dx, y0 + dy);
            let mut s = st2.borrow_mut();
            if let Some(it) = s.cur.as_mut() {
                match it.tool {
                    Tool::Pen | Tool::Highlight => it.pts.push(p),
                    _ => it.pts = vec![it.pts[0], p],
                }
            }
            drop(s);
            da2.queue_draw();
        });
        let (u, app2) = (ui.handle(), app.clone());
        drag.connect_drag_end(move |_, _, _| {
            let mut s = u.st.borrow_mut();
            if s.mode == Mode::Zoom {
                drop(s);
                u.command(&app2, "zoom"); // un clic sale del zoom
                return;
            }
            if let Some(it) = s.cur.take() {
                s.items.push(it);
            }
            drop(s);
            u.da.queue_draw();
        });
    }
    da.add_controller(drag);
    let scroll = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
    {
        let (st, da) = (st.clone(), da.clone());
        scroll.connect_scroll(move |_, _, dy| {
            let mut s = st.borrow_mut();
            if s.mode == Mode::Zoom {
                s.zoom_k = (s.zoom_k * if dy < 0.0 { 1.15 } else { 0.87 }).clamp(1.3, 8.0);
                drop(s);
                da.queue_draw();
            }
            glib::Propagation::Stop
        });
    }
    da.add_controller(scroll);

    // ---- Teclado (solo llega en los modos dibujar y zoom) ----
    let keys = EventControllerKey::new();
    {
        let (u, app2) = (ui.handle(), app.clone());
        keys.connect_key_pressed(move |_, key, _, state| {
            let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
            match key {
                gdk::Key::Escape => {
                    let m = u.st.borrow().mode;
                    if m == Mode::Zoom {
                        u.command(&app2, "zoom")
                    } else {
                        u.command(&app2, "pass")
                    }
                }
                gdk::Key::Delete | gdk::Key::BackSpace => u.clear(),
                gdk::Key::z if ctrl => {
                    u.st.borrow_mut().items.pop();
                    u.da.queue_draw();
                }
                gdk::Key::z => u.command(&app2, "zoom"),
                gdk::Key::q if ctrl => app2.quit(),
                gdk::Key::p => u.st.borrow_mut().tool = Tool::Pen,
                gdk::Key::h => u.st.borrow_mut().tool = Tool::Highlight,
                gdk::Key::a => u.st.borrow_mut().tool = Tool::Arrow,
                gdk::Key::r => u.st.borrow_mut().tool = Tool::Rect,
                gdk::Key::l => u.st.borrow_mut().tool = Tool::Laser,
                k @ (gdk::Key::_1 | gdk::Key::_2 | gdk::Key::_3 | gdk::Key::_4 | gdk::Key::_5) => {
                    let i = (k.to_unicode().unwrap_or('1') as usize).saturating_sub('1' as usize).min(4);
                    u.st.borrow_mut().color = COLORS[i];
                }
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
    }
    win.add_controller(keys);
    // La región de entrada necesita la superficie y el tamaño reales.
    {
        let u = ui.handle();
        win.connect_map(move |_| {
            let u = u.handle();
            glib::timeout_add_local_once(Duration::from_millis(200), move || u.update_input());
        });
    }
    win.present();
    ui
}

/// Punto de entrada: `owee-capture --present [stop|clear|zoom|draw|pass]`.
pub fn run(args: Vec<String>) -> glib::ExitCode {
    let app = Application::builder().application_id("org.oweelinux.Present").flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE).build();
    let ui: Rc<RefCell<Option<Ui>>> = Rc::new(RefCell::new(None));
    {
        let ui = ui.clone();
        app.connect_command_line(move |app, cl| {
            let argv: Vec<String> = cl.arguments().iter().map(|a| a.to_string_lossy().to_string()).collect();
            let cmd = argv.iter().position(|a| a == "--present").and_then(|i| argv.get(i + 1)).cloned().unwrap_or_else(|| "toggle".into());
            let mut slot = ui.borrow_mut();
            match slot.as_ref() {
                None => {
                    if matches!(cmd.as_str(), "stop" | "hidebar" | "showbar" | "togglebar") {
                        return glib::ExitCode::SUCCESS.into();
                    }
                    *slot = Some(build(app));
                    std::mem::forget(app.hold()); // la app sigue viva aunque no haya ventanas visibles; `stop` la cierra con quit()
                }
                Some(u) => u.command(app, &cmd),
            }
            glib::ExitCode::SUCCESS.into()
        });
    }
    app.run_with_args(&args.iter().map(String::as_str).collect::<Vec<_>>())
}
