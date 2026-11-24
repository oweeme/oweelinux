//! Selector de zona y editor de anotaciones de owee-capture (GTK4 + layer-shell), todo en una sola superficie a pantalla completa
//! que muestra la captura «congelada». Teclas: Intro = guardar y copiar · Ctrl+C = solo copiar · Ctrl+Z = deshacer · Esc = cancelar.
use crate::screencopy::Shot;
use gtk4::{cairo, gdk, glib, prelude::*, Align, Application, ApplicationWindow, Button, DrawingArea, EventControllerKey, GestureDrag, Orientation, Overlay, ToggleButton};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{cell::RefCell, io::Write, path::PathBuf, process::{Command, Stdio}, rc::Rc};

pub struct Config {
    pub full: bool,
    pub now: bool,
    pub region: Option<(f64, f64, f64, f64)>,
    /// Solo elegir una zona y escribir su geometría (x,y WxH, en coordenadas de la pantalla) en la salida estándar; «FULL» si se pulsa Intro.
    pub pick: bool,
}

type Rect = (f64, f64, f64, f64);

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Tool {
    Pen,
    Highlight,
    Arrow,
    Rect,
    Ellipse,
    Text,
    Pixel,
    /// Solo en el modo presentación: puntero láser (rastro que se apaga solo); no deja trazos.
    Laser,
}

#[derive(Clone)]
pub(crate) struct Item {
    pub tool: Tool,
    pub pts: Vec<(f64, f64)>,
    pub color: (f64, f64, f64),
    pub width: f64,
    /// Solo para la herramienta Texto.
    pub text: String,
}

struct Model {
    img: cairo::ImageSurface,
    iw: f64,
    ih: f64,
    sel: Option<Rect>,
    editing: bool,
    items: Vec<Item>,
    cur: Option<Item>,
    tool: Tool,
    color: (f64, f64, f64),
    width: f64,
    start: (f64, f64),
    hint: Option<&'static str>,
}

pub(crate) const COLORS: [(f64, f64, f64); 5] = [(0.96, 0.54, 0.46), (0.58, 0.81, 0.61), (0.91, 0.71, 0.36), (0.93, 0.90, 0.84), (0.18, 0.16, 0.17)];
const ACCENT: (f64, f64, f64) = (0.58, 0.81, 0.61);

/// Estilo de las barras de herramientas (editor de capturas y modo presentación): paleta «tinta» de OweeKoi.
pub(crate) const BAR_CSS: &str = "box.oc-bar { background: #2d2a2c; color: #ece6d6; border-radius: 14px; padding: 6px; border: 1px solid #55514f; }
         box.oc-bar button, box.oc-bar togglebutton { background: transparent; color: #ece6d6; border: none; box-shadow: none; border-radius: 10px; min-height: 0; min-width: 0; padding: 4px 9px; font-size: 14pt; }
         box.oc-bar button:hover, box.oc-bar togglebutton:hover { background: rgba(236,230,214,0.12); }
         box.oc-bar togglebutton:checked { background: #93cf9b; color: #0f1d0b; }
         box.oc-bar button.go { background: #93cf9b; color: #0f1d0b; }
         box.oc-bar .c0 { color: #f58a76; } box.oc-bar .c1 { color: #93cf9b; } box.oc-bar .c2 { color: #e8b65c; } box.oc-bar .c3 { color: #ece6d6; } box.oc-bar .c4 { color: #2d2a2c; background: #ece6d6; }
         box.oc-bar togglebutton.col:checked { background: rgba(236,230,214,0.25); }
         window.oc { background: transparent; }";

pub fn notify(title: &str, body: &str) {
    let _ = Command::new("notify-send").args(["-a", "OweeLinux", "-i", "camera-photo", title, body]).spawn();
}

pub(crate) fn surface_of(shot: &Shot) -> cairo::ImageSurface {
    let mut data = shot.data.clone();
    if shot.y_invert {
        let st = shot.stride as usize;
        for r in 0..(shot.height as usize / 2) {
            let (a, b) = (r * st, (shot.height as usize - 1 - r) * st);
            for i in 0..st {
                data.swap(a + i, b + i);
            }
        }
    }
    let fmt = if shot.alpha { cairo::Format::ARgb32 } else { cairo::Format::Rgb24 };
    cairo::ImageSurface::create_for_data(data, fmt, shot.width, shot.height, shot.stride).expect("superficie de captura")
}

fn norm(a: (f64, f64), b: (f64, f64)) -> Rect {
    (a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs())
}

fn pixelate(cr: &cairo::Context, img: &cairo::ImageSurface, (x, y, w, h): Rect) {
    let block = 14.0;
    if w < 2.0 || h < 2.0 {
        return;
    }
    let Ok(small) = cairo::ImageSurface::create(cairo::Format::ARgb32, ((w / block).ceil() as i32).max(1), ((h / block).ceil() as i32).max(1)) else { return };
    if let Ok(c2) = cairo::Context::new(&small) {
        c2.scale(1.0 / block, 1.0 / block);
        c2.translate(-x, -y);
        let _ = c2.set_source_surface(img, 0.0, 0.0);
        let _ = c2.paint();
    }
    let _ = cr.save();
    cr.rectangle(x, y, w, h);
    cr.clip();
    cr.translate(x, y);
    cr.scale(block, block);
    let _ = cr.set_source_surface(&small, 0.0, 0.0);
    cr.source().set_filter(cairo::Filter::Nearest);
    let _ = cr.paint();
    let _ = cr.restore();
}

pub(crate) fn draw_item(cr: &cairo::Context, img: &cairo::ImageSurface, it: &Item) {
    let (r, g, b) = it.color;
    let (a, z) = (it.pts[0], *it.pts.last().unwrap());
    let _ = cr.save();
    match it.tool {
        Tool::Pen | Tool::Highlight => {
            let hl = it.tool == Tool::Highlight;
            cr.set_source_rgba(r, g, b, if hl { 0.35 } else { 1.0 });
            cr.set_line_width(if hl { it.width * 4.0 } else { it.width });
            cr.set_line_cap(cairo::LineCap::Round);
            cr.set_line_join(cairo::LineJoin::Round);
            cr.move_to(a.0, a.1);
            for p in &it.pts[1..] {
                cr.line_to(p.0, p.1);
            }
            if it.pts.len() == 1 {
                cr.line_to(a.0 + 0.1, a.1);
            }
            let _ = cr.stroke();
        }
        Tool::Rect => {
            let (x, y, w, h) = norm(a, z);
            cr.set_source_rgba(r, g, b, 1.0);
            cr.set_line_width(it.width);
            cr.set_line_join(cairo::LineJoin::Round);
            cr.rectangle(x, y, w, h);
            let _ = cr.stroke();
        }
        Tool::Ellipse => {
            let (x, y, w, h) = norm(a, z);
            if w > 1.0 && h > 1.0 {
                cr.set_source_rgba(r, g, b, 1.0);
                cr.set_line_width(it.width);
                cr.translate(x + w / 2.0, y + h / 2.0);
                cr.scale(w / 2.0, h / 2.0);
                cr.arc(0.0, 0.0, 1.0, 0.0, std::f64::consts::TAU);
                let _ = cr.identity_matrix();
                let _ = cr.stroke();
            }
        }
        Tool::Text => {
            cr.set_source_rgba(r, g, b, 1.0);
            cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Bold);
            cr.set_font_size(it.width * 4.5 + 10.0);
            for (i, line) in it.text.lines().enumerate() {
                cr.move_to(a.0, a.1 + (i as f64 + 1.0) * (it.width * 4.5 + 14.0));
                let _ = cr.show_text(line);
            }
        }
        Tool::Arrow => {
            cr.set_source_rgba(r, g, b, 1.0);
            cr.set_line_width(it.width);
            cr.set_line_cap(cairo::LineCap::Round);
            cr.move_to(a.0, a.1);
            cr.line_to(z.0, z.1);
            let _ = cr.stroke();
            let ang = (z.1 - a.1).atan2(z.0 - a.0);
            let len = (it.width * 5.0).max(16.0);
            for d in [0.45f64, -0.45] {
                cr.move_to(z.0, z.1);
                cr.line_to(z.0 - len * (ang + d).cos(), z.1 - len * (ang + d).sin());
                let _ = cr.stroke();
            }
        }
        Tool::Pixel => pixelate(cr, img, norm(a, z)),
        Tool::Laser => {}
    }
    let _ = cr.restore();
}

/// La imagen final: la zona elegida con las anotaciones, en píxeles de la captura.
fn render(m: &Model) -> Option<cairo::ImageSurface> {
    let (x, y, w, h) = m.sel?;
    let (x, y, w, h) = (x.round(), y.round(), w.round().max(1.0), h.round().max(1.0));
    let out = cairo::ImageSurface::create(cairo::Format::ARgb32, w as i32, h as i32).ok()?;
    let cr = cairo::Context::new(&out).ok()?;
    cr.translate(-x, -y);
    cr.set_source_surface(&m.img, 0.0, 0.0).ok()?;
    cr.paint().ok()?;
    for it in &m.items {
        draw_item(&cr, &m.img, it);
    }
    drop(cr);
    Some(out)
}

fn png_bytes(s: &cairo::ImageSurface) -> Option<Vec<u8>> {
    let mut v = Vec::new();
    s.write_to_png(&mut v).ok()?;
    Some(v)
}

fn save_dir() -> PathBuf {
    let base = glib::user_special_dir(glib::UserDirectory::Pictures).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Pictures"));
    base.join("Capturas")
}

/// Guarda el PNG y/o lo copia al portapapeles (wl-copy) y avisa. Devuelve la ruta si se guardó.
fn deliver(png: &[u8], save: bool, copy: bool) -> Option<PathBuf> {
    let mut path = None;
    if save {
        let dir = save_dir();
        if std::fs::create_dir_all(&dir).is_ok() {
            let name = glib::DateTime::now_local().ok().and_then(|d| d.format("captura-%Y%m%d-%H%M%S.png").ok()).map(|s| s.to_string()).unwrap_or_else(|| "captura.png".into());
            let p = dir.join(name);
            if std::fs::write(&p, png).is_ok() {
                path = Some(p);
            }
        }
    }
    let mut copied = false;
    if copy {
        if let Ok(mut c) = Command::new("wl-copy").args(["--type", "image/png"]).stdin(Stdio::piped()).spawn() {
            if let Some(mut si) = c.stdin.take() {
                copied = si.write_all(png).is_ok();
            }
        }
    }
    let msg = match (&path, copied) {
        (Some(p), true) => format!("Guardada en {} y copiada al portapapeles", p.display()),
        (Some(p), false) => format!("Guardada en {}", p.display()),
        (None, true) => "Copiada al portapapeles".to_string(),
        (None, false) => "No se pudo guardar ni copiar la captura".to_string(),
    };
    notify("Captura de pantalla", &msg);
    path
}

pub fn run(shot: Shot, cfg: Config) -> glib::ExitCode {
    let img = surface_of(&shot);
    let (iw, ih) = (shot.width as f64, shot.height as f64);
    if cfg.now {
        let m = Model { img, iw, ih, sel: Some((0.0, 0.0, iw, ih)), editing: true, items: vec![], cur: None, tool: Tool::Pen, color: COLORS[0], width: 4.0, start: (0.0, 0.0), hint: None };
        return match render(&m).and_then(|s| png_bytes(&s)) {
            Some(png) => {
                deliver(&png, true, true);
                glib::ExitCode::SUCCESS
            }
            None => glib::ExitCode::FAILURE,
        };
    }
    let sel0 = cfg.region.or(if cfg.full { Some((0.0, 0.0, iw, ih)) } else { None });
    let model = Rc::new(RefCell::new(Model { img, iw, ih, sel: sel0, editing: sel0.is_some(), items: vec![], cur: None, tool: Tool::Pen, color: COLORS[0], width: 4.0, start: (0.0, 0.0), hint: if cfg.pick { Some("Arrastra para elegir la zona a grabar · Intro: pantalla completa · Esc: cancelar") } else { None } }));
    // Solo para pruebas automáticas: anotaciones de ejemplo (OWEE_CAPTURE_DEMO=1)
    if std::env::var_os("OWEE_CAPTURE_DEMO").is_some() {
        let mut m = model.borrow_mut();
        let (x, y) = m.sel.map(|s| (s.0, s.1)).unwrap_or((0.0, 0.0));
        m.items.push(Item { tool: Tool::Rect, pts: vec![(x + 20.0, y + 60.0), (x + 220.0, y + 140.0)], color: COLORS[0], width: 4.0, text: String::new() });
        m.items.push(Item { tool: Tool::Arrow, pts: vec![(x + 320.0, y + 200.0), (x + 230.0, y + 120.0)], color: COLORS[1], width: 4.0, text: String::new() });
        m.items.push(Item { tool: Tool::Pixel, pts: vec![(x + 20.0, y + 160.0), (x + 260.0, y + 200.0)], color: COLORS[0], width: 4.0, text: String::new() });
        m.items.push(Item { tool: Tool::Highlight, pts: vec![(x + 20.0, y + 20.0), (x + 200.0, y + 24.0)], color: COLORS[2], width: 4.0, text: String::new() });
    }
    let output = shot.output.clone();
    let app = Application::builder().application_id("org.oweelinux.Capture").flags(gtk4::gio::ApplicationFlags::NON_UNIQUE).build();
    let pick = cfg.pick;
    app.connect_activate(move |app| build(app, model.clone(), &output, pick));
    app.run_with_args::<&str>(&[])
}

fn build(app: &Application, model: Rc<RefCell<Model>>, output: &str, pick: bool) {
    let css = gtk4::CssProvider::new();
    css.load_from_data(BAR_CSS);
    gtk4::style_context_add_provider_for_display(&gdk::Display::default().expect("sin pantalla"), &css, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);

    let win = ApplicationWindow::new(app);
    win.add_css_class("oc");
    win.init_layer_shell();
    win.set_layer(Layer::Overlay);
    win.set_namespace("owee-capture");
    win.set_keyboard_mode(KeyboardMode::Exclusive);
    win.set_exclusive_zone(-1);
    for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
        win.set_anchor(e, true);
    }
    let mut mon_geom = (0, 0, 0, 0);
    if let Some(mon) = gdk::Display::default().and_then(|d| (0..d.monitors().n_items()).filter_map(|i| d.monitors().item(i).and_downcast::<gdk::Monitor>()).find(|m| m.connector().as_deref() == Some(output))) {
        win.set_monitor(&mon);
        let g = mon.geometry();
        mon_geom = (g.x(), g.y(), g.width(), g.height());
    }

    let da = DrawingArea::new();
    da.set_hexpand(true);
    da.set_vexpand(true);
    da.set_cursor_from_name(Some("crosshair"));
    {
        let model = model.clone();
        da.set_draw_func(move |_, cr, w, h| {
            let m = model.borrow();
            let (sx, sy) = (w as f64 / m.iw, h as f64 / m.ih);
            cr.scale(sx, sy);
            let _ = cr.set_source_surface(&m.img, 0.0, 0.0);
            let _ = cr.paint();
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.5);
            match m.sel {
                Some((x, y, sw, sh)) => {
                    cr.set_fill_rule(cairo::FillRule::EvenOdd);
                    cr.rectangle(0.0, 0.0, m.iw, m.ih);
                    cr.rectangle(x, y, sw, sh);
                    let _ = cr.fill();
                    let _ = cr.save();
                    cr.rectangle(x, y, sw, sh);
                    cr.clip();
                    for it in m.items.iter().chain(m.cur.iter()) {
                        draw_item(cr, &m.img, it);
                    }
                    let _ = cr.restore();
                    cr.set_source_rgba(ACCENT.0, ACCENT.1, ACCENT.2, 1.0);
                    cr.set_line_width(2.0 / sx);
                    cr.rectangle(x, y, sw, sh);
                    let _ = cr.stroke();
                    cr.set_font_size(14.0 / sx);
                    cr.move_to(x, (y - 6.0 / sy).max(14.0 / sy));
                    let _ = cr.show_text(&format!("{} × {}", sw.round(), sh.round()));
                }
                None => {
                    let _ = cr.paint();
                    if let Some(h) = m.hint {
                        cr.set_source_rgba(0.93, 0.90, 0.84, 1.0);
                        cr.set_font_size(22.0 / sx);
                        let ext = cr.text_extents(h).ok();
                        cr.move_to((m.iw - ext.map(|e| e.width()).unwrap_or(0.0)) / 2.0, m.ih / 2.0);
                        let _ = cr.show_text(h);
                    }
                }
            }
        });
    }

    // ---- Barra de herramientas ----
    let bar = gtk4::Box::new(Orientation::Horizontal, 2);
    bar.add_css_class("oc-bar");
    bar.set_halign(Align::Start);
    bar.set_valign(Align::Start);
    bar.set_visible(false);
    let mk_tool = |label: &str, tip: &str, tool: Tool, group: Option<&ToggleButton>| {
        let b = ToggleButton::with_label(label);
        b.set_tooltip_text(Some(tip));
        if let Some(g) = group {
            b.set_group(Some(g));
        }
        let model = model.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                model.borrow_mut().tool = tool;
            }
        });
        b
    };
    let t_pen = mk_tool("✎", "Lápiz", Tool::Pen, None);
    t_pen.set_active(true);
    let tools = [t_pen.clone(), mk_tool("▮", "Resaltador", Tool::Highlight, Some(&t_pen)), mk_tool("➚", "Flecha", Tool::Arrow, Some(&t_pen)), mk_tool("▭", "Rectángulo", Tool::Rect, Some(&t_pen)), mk_tool("◯", "Elipse", Tool::Ellipse, Some(&t_pen)), mk_tool("T", "Texto: clic donde va y escribe; Intro lo fija", Tool::Text, Some(&t_pen)), mk_tool("▦", "Ocultar datos (pixelar)", Tool::Pixel, Some(&t_pen))];
    for t in &tools {
        bar.append(t);
    }
    bar.append(&gtk4::Separator::new(Orientation::Vertical));
    let c0 = ToggleButton::with_label("●");
    for (i, (lbl, tip)) in [("●", "Coral"), ("●", "Verde"), ("●", "Ámbar"), ("●", "Crema"), ("●", "Tinta")].iter().enumerate() {
        let b = if i == 0 { c0.clone() } else { ToggleButton::with_label(lbl) };
        b.add_css_class("col");
        b.add_css_class(&format!("c{i}"));
        b.set_tooltip_text(Some(tip));
        if i > 0 {
            b.set_group(Some(&c0));
        }
        let model = model.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                model.borrow_mut().color = COLORS[i];
            }
        });
        bar.append(&b);
    }
    c0.set_active(true);
    let thick = Button::with_label("━");
    thick.set_tooltip_text(Some("Grosor del trazo"));
    {
        let model = model.clone();
        thick.connect_clicked(move |_| {
            let mut m = model.borrow_mut();
            m.width = if m.width < 5.0 { 8.0 } else if m.width < 9.0 { 14.0 } else { 4.0 };
        });
    }
    bar.append(&thick);
    bar.append(&gtk4::Separator::new(Orientation::Vertical));
    let undo = Button::with_label("↶");
    undo.set_tooltip_text(Some("Deshacer (Ctrl+Z)"));
    let reselect = Button::with_label("⤢");
    reselect.set_tooltip_text(Some("Elegir otra zona"));
    let copy = Button::with_label("⎘");
    copy.set_tooltip_text(Some("Copiar al portapapeles (Ctrl+C)"));
    let save = Button::with_label("✔");
    save.add_css_class("go");
    save.set_tooltip_text(Some("Guardar y copiar (Intro)"));
    let close = Button::with_label("✕");
    close.set_tooltip_text(Some("Cancelar (Esc)"));
    for b in [&undo, &reselect, &copy, &save, &close] {
        bar.append(b);
    }

    let overlay = Overlay::new();
    overlay.set_child(Some(&da));
    overlay.add_overlay(&bar);
    // Texto: un campo que aparece donde se hace clic; Intro lo fija en la imagen, Esc lo descarta.
    let txt = gtk4::Entry::new();
    txt.set_halign(Align::Start);
    txt.set_valign(Align::Start);
    txt.set_width_chars(22);
    txt.set_visible(false);
    overlay.add_overlay(&txt);
    let txt_at: Rc<std::cell::Cell<(f64, f64)>> = Rc::new(std::cell::Cell::new((0.0, 0.0)));
    {
        let (model, da, txt2, at) = (model.clone(), da.clone(), txt.clone(), txt_at.clone());
        txt.connect_activate(move |e| {
            let t = e.text().to_string();
            if !t.trim().is_empty() {
                let mut m = model.borrow_mut();
                let it = Item { tool: Tool::Text, pts: vec![at.get()], color: m.color, width: m.width, text: t };
                m.items.push(it);
            }
            e.set_text("");
            txt2.set_visible(false);
            da.queue_draw();
        });
        let k = EventControllerKey::new();
        let txt3 = txt.clone();
        k.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                txt3.set_text("");
                txt3.set_visible(false);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        txt.add_controller(k);
    }
    win.set_child(Some(&overlay));

    // Coloca la barra bajo la zona (o encima si no cabe).
    let place = {
        let (da, bar, model) = (da.clone(), bar.clone(), model.clone());
        move || {
            let m = model.borrow();
            let Some((x, y, w, h)) = m.sel else { return };
            let (dw, dh) = (da.width() as f64, da.height() as f64);
            if dw <= 0.0 {
                return;
            }
            let (sx, sy) = (dw / m.iw, dh / m.ih);
            let bw = bar.measure(Orientation::Horizontal, -1).1 as f64;
            let bh = (bar.measure(Orientation::Vertical, -1).1 as f64).max(52.0);
            let mut ty = (y + h) * sy + 10.0;
            if ty + bh > dh {
                ty = y * sy - bh - 10.0;
                if ty < 10.0 {
                    // Selección casi de pantalla completa: no cabe fuera, la barra va dentro, abajo y centrada.
                    ty = dh - bh - 24.0;
                }
            }
            let ty = ty.min(dh - bh - 12.0).max(10.0);
            let tx = (x * sx + w * sx - bw).clamp(10.0, (dw - bw - 10.0).max(10.0));
            bar.set_margin_start(tx as i32);
            bar.set_margin_top(ty as i32);
        }
    };
    let enter_edit = {
        let (bar, da, place) = (bar.clone(), da.clone(), place.clone());
        move || {
            bar.set_visible(true);
            da.set_cursor_from_name(Some("default"));
            let place = place.clone();
            glib::idle_add_local_once(move || place());
        }
    };
    if model.borrow().editing {
        let e = enter_edit.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || e());
    }

    // ---- Ratón ----
    let drag = GestureDrag::new();
    let to_img = {
        let (da, model) = (da.clone(), model.clone());
        move |x: f64, y: f64| {
            let m = model.borrow();
            ((x * m.iw / da.width().max(1) as f64).clamp(0.0, m.iw), (y * m.ih / da.height().max(1) as f64).clamp(0.0, m.ih))
        }
    };
    {
        let (model, da, to_img, txt, txt_at) = (model.clone(), da.clone(), to_img.clone(), txt.clone(), txt_at.clone());
        drag.connect_drag_begin(move |_, x, y| {
            let p = to_img(x, y);
            let mut m = model.borrow_mut();
            m.start = p;
            if !m.editing {
                m.sel = Some((p.0, p.1, 0.0, 0.0));
            } else if m.tool == Tool::Text {
                txt_at.set(p);
                txt.set_margin_start(x as i32);
                txt.set_margin_top(y as i32);
                txt.set_visible(true);
                txt.grab_focus();
            } else {
                let it = Item { tool: m.tool, pts: vec![p], color: m.color, width: m.width, text: String::new() };
                m.cur = Some(it);
            }
            drop(m);
            da.queue_draw();
        });
    }
    {
        let (model, da, to_img) = (model.clone(), da.clone(), to_img.clone());
        drag.connect_drag_update(move |g, dx, dy| {
            let Some((x0, y0)) = g.start_point() else { return };
            let p = to_img(x0 + dx, y0 + dy);
            let mut m = model.borrow_mut();
            if !m.editing {
                m.sel = Some(norm(m.start, p));
            } else if let Some(it) = m.cur.as_mut() {
                match it.tool {
                    Tool::Pen | Tool::Highlight => it.pts.push(p),
                    _ => it.pts = vec![it.pts[0], p],
                }
            }
            drop(m);
            da.queue_draw();
        });
    }
    {
        let (model, da, enter_edit, app2) = (model.clone(), da.clone(), enter_edit.clone(), app.clone());
        drag.connect_drag_end(move |_, _, _| {
            let mut m = model.borrow_mut();
            if !m.editing {
                match m.sel {
                    Some((x, y, w, h)) if w > 6.0 && h > 6.0 && pick => {
                        // Geometría lógica (la de la pantalla en el compositor); pares, que el vídeo H.264 lo exige.
                        let k = if mon_geom.2 > 0 { mon_geom.2 as f64 / m.iw } else { 1.0 };
                        let ev = |v: f64| ((v * k).round() as i32 / 2) * 2;
                        println!("{},{} {}x{}", mon_geom.0 + ev(x), mon_geom.1 + ev(y), ev(w).max(2), ev(h).max(2));
                        app2.quit();
                    }
                    Some((_, _, w, h)) if w > 6.0 && h > 6.0 => {
                        m.editing = true;
                        drop(m);
                        enter_edit();
                    }
                    _ => m.sel = None,
                }
            } else if let Some(it) = m.cur.take() {
                m.items.push(it);
            }
            da.queue_draw();
        });
    }
    da.add_controller(drag);

    // ---- Acciones ----
    let finish = {
        let (model, app) = (model.clone(), app.clone());
        move |save: bool, copy: bool| {
            let png = render(&model.borrow()).and_then(|s| png_bytes(&s));
            if let Some(png) = png {
                deliver(&png, save, copy);
            }
            app.quit();
        }
    };
    {
        let f = finish.clone();
        save.connect_clicked(move |_| f(true, true));
        let f = finish.clone();
        copy.connect_clicked(move |_| f(false, true));
    }
    {
        let app = app.clone();
        close.connect_clicked(move |_| app.quit());
    }
    let do_undo = {
        let (model, da) = (model.clone(), da.clone());
        move || {
            model.borrow_mut().items.pop();
            da.queue_draw();
        }
    };
    {
        let u = do_undo.clone();
        undo.connect_clicked(move |_| u());
    }
    {
        let (model, da, bar) = (model.clone(), da.clone(), bar.clone());
        reselect.connect_clicked(move |_| {
            let mut m = model.borrow_mut();
            m.sel = None;
            m.editing = false;
            m.items.clear();
            drop(m);
            bar.set_visible(false);
            da.set_cursor_from_name(Some("crosshair"));
            da.queue_draw();
        });
    }
    let keys = EventControllerKey::new();
    {
        let (app, finish) = (app.clone(), finish.clone());
        keys.connect_key_pressed(move |_, key, _, state| {
            let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
            match key {
                gdk::Key::Escape => app.quit(),
                gdk::Key::Return | gdk::Key::KP_Enter if pick => {
                    println!("FULL");
                    app.quit()
                }
                gdk::Key::Return | gdk::Key::KP_Enter => finish(true, true),
                gdk::Key::z if ctrl => do_undo(),
                gdk::Key::c if ctrl => finish(false, true),
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
    }
    win.add_controller(keys);
    win.present();
}
