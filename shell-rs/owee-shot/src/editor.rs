//! Editor de capturas: tras capturar se pueden marcar cosas encima (rectángulo, elipse, flecha, línea, lápiz, resaltador, texto, números)
//! y ocultar datos sensibles (pixelar o tachar), recortar, deshacer, copiar y guardar. Todo se dibuja con cairo sobre la imagen original.
use crate::i18n::tr;
use gtk4::cairo::{Context, Filter, Format, ImageSurface};
use gtk4::prelude::*;
use gtk4::{gdk, glib, Align, Orientation};
use std::cell::RefCell;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
enum Tool { Rect, Ellipse, Arrow, Line, Pen, Highlight, Text, Number, Pixel, Black, Crop }

#[derive(Clone)]
enum Kind { Rect, Ellipse, Arrow, Line, Pen(Vec<(f64, f64)>), Highlight, Text(String), Number(u32), Pixel, Black }

#[derive(Clone)]
struct Shape { kind: Kind, a: (f64, f64), b: (f64, f64), color: (f64, f64, f64), width: f64 }

impl Shape {
    fn shift(&mut self, dx: f64, dy: f64) {
        self.a = (self.a.0 + dx, self.a.1 + dy);
        self.b = (self.b.0 + dx, self.b.1 + dy);
        if let Kind::Pen(p) = &mut self.kind { for q in p.iter_mut() { *q = (q.0 + dx, q.1 + dy); } }
    }
}

struct Ed {
    base: ImageSurface,
    shapes: Vec<Shape>,
    redo: Vec<Shape>,
    cur: Option<Shape>,
    tool: Tool,
    color: (f64, f64, f64),
    width: f64,
    num: u32,
    scale: f64,
    ox: f64,
    oy: f64,
    path: PathBuf,
}
type E = Rc<RefCell<Ed>>;

fn load(path: &PathBuf) -> Result<ImageSurface, String> {
    let tex = gdk::Texture::from_filename(path).map_err(|e| e.to_string())?;
    let (w, h) = (tex.width(), tex.height());
    let mut s = ImageSurface::create(Format::ARgb32, w, h).map_err(|e| e.to_string())?;
    let stride = s.stride() as usize;
    {
        let mut d = s.data().map_err(|e| e.to_string())?;
        tex.download(&mut d, stride);
    }
    Ok(s)
}

fn norm(a: (f64, f64), b: (f64, f64)) -> (f64, f64, f64, f64) {
    (a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs().max(1.0), (a.1 - b.1).abs().max(1.0))
}

fn draw_shape(cr: &Context, base: &ImageSurface, s: &Shape) {
    let (r, g, b) = s.color;
    cr.set_source_rgb(r, g, b);
    cr.set_line_width(s.width);
    cr.set_line_cap(gtk4::cairo::LineCap::Round);
    cr.set_line_join(gtk4::cairo::LineJoin::Round);
    match &s.kind {
        Kind::Rect => { let (x, y, w, h) = norm(s.a, s.b); cr.rectangle(x, y, w, h); let _ = cr.stroke(); }
        Kind::Ellipse => {
            let (x, y, w, h) = norm(s.a, s.b);
            let _ = cr.save();
            cr.translate(x + w / 2.0, y + h / 2.0);
            cr.scale(w / 2.0, h / 2.0);
            cr.arc(0.0, 0.0, 1.0, 0.0, std::f64::consts::TAU);
            let _ = cr.restore();
            let _ = cr.stroke();
        }
        Kind::Line => { cr.move_to(s.a.0, s.a.1); cr.line_to(s.b.0, s.b.1); let _ = cr.stroke(); }
        Kind::Arrow => {
            let (dx, dy) = (s.b.0 - s.a.0, s.b.1 - s.a.1);
            let ang = dy.atan2(dx);
            let head = 12.0 + s.width * 3.0;
            // la línea termina un poco antes de la punta para que no sobresalga
            let (ex, ey) = (s.b.0 - head * 0.6 * ang.cos(), s.b.1 - head * 0.6 * ang.sin());
            cr.move_to(s.a.0, s.a.1);
            cr.line_to(ex, ey);
            let _ = cr.stroke();
            cr.move_to(s.b.0, s.b.1);
            cr.line_to(s.b.0 - head * (ang - 0.45).cos(), s.b.1 - head * (ang - 0.45).sin());
            cr.line_to(s.b.0 - head * (ang + 0.45).cos(), s.b.1 - head * (ang + 0.45).sin());
            cr.close_path();
            let _ = cr.fill();
        }
        Kind::Pen(p) => {
            if let Some(f) = p.first() {
                cr.move_to(f.0, f.1);
                for q in &p[1..] { cr.line_to(q.0, q.1); }
                if p.len() == 1 { cr.line_to(f.0 + 0.1, f.1); }
                let _ = cr.stroke();
            }
        }
        Kind::Highlight => { let (x, y, w, h) = norm(s.a, s.b); cr.set_source_rgba(r, g, b, 0.38); cr.rectangle(x, y, w, h); let _ = cr.fill(); }
        Kind::Black => { let (x, y, w, h) = norm(s.a, s.b); cr.set_source_rgb(0.0, 0.0, 0.0); cr.rectangle(x, y, w, h); let _ = cr.fill(); }
        Kind::Pixel => {
            let (x, y, w, h) = norm(s.a, s.b);
            let bs = 10.0;
            let (sw, sh) = (((w / bs).ceil() as i32).max(1), ((h / bs).ceil() as i32).max(1));
            if let Ok(small) = ImageSurface::create(Format::ARgb32, sw, sh) {
                if let Ok(c2) = Context::new(&small) {
                    c2.scale(1.0 / bs, 1.0 / bs);
                    let _ = c2.set_source_surface(base, -x, -y);
                    c2.source().set_filter(Filter::Good);
                    let _ = c2.paint();
                }
                let _ = cr.save();
                cr.rectangle(x, y, w, h);
                cr.clip();
                cr.translate(x, y);
                cr.scale(bs, bs);
                let _ = cr.set_source_surface(&small, 0.0, 0.0);
                cr.source().set_filter(Filter::Nearest);
                let _ = cr.paint();
                let _ = cr.restore();
            }
        }
        Kind::Text(t) => {
            cr.select_font_face("Sans", gtk4::cairo::FontSlant::Normal, gtk4::cairo::FontWeight::Bold);
            cr.set_font_size(14.0 + s.width * 3.0);
            for (i, line) in t.lines().enumerate() {
                cr.move_to(s.a.0, s.a.1 + (i as f64) * (16.0 + s.width * 3.0));
                let _ = cr.show_text(line);
            }
        }
        Kind::Number(n) => {
            let rad = 12.0 + s.width * 2.0;
            cr.arc(s.a.0, s.a.1, rad, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.select_font_face("Sans", gtk4::cairo::FontSlant::Normal, gtk4::cairo::FontWeight::Bold);
            cr.set_font_size(rad * 1.15);
            let t = n.to_string();
            if let Ok(e) = cr.text_extents(&t) {
                cr.move_to(s.a.0 - e.width() / 2.0 - e.x_bearing(), s.a.1 - e.height() / 2.0 - e.y_bearing());
                let _ = cr.show_text(&t);
            }
        }
    }
}

fn render(cr: &Context, ed: &Ed) {
    let _ = cr.set_source_surface(&ed.base, 0.0, 0.0);
    let _ = cr.paint();
    for s in ed.shapes.iter().chain(ed.cur.iter()) {
        let _ = cr.save();
        draw_shape(cr, &ed.base, s);
        let _ = cr.restore();
    }
}

/// La imagen final con las marcas, lista para guardar o copiar.
fn export(ed: &Ed) -> Option<gdk::Texture> {
    let (w, h) = (ed.base.width(), ed.base.height());
    let mut out = ImageSurface::create(Format::ARgb32, w, h).ok()?;
    {
        let cr = Context::new(&out).ok()?;
        let plain = Ed { base: ed.base.clone(), shapes: ed.shapes.clone(), redo: vec![], cur: None, tool: ed.tool, color: ed.color, width: ed.width, num: 0, scale: 1.0, ox: 0.0, oy: 0.0, path: ed.path.clone() };
        render(&cr, &plain);
    }
    out.flush();
    let stride = out.stride() as usize;
    let data = out.data().ok()?.to_vec();
    Some(gdk::MemoryTexture::new(w, h, gdk::MemoryFormat::B8g8r8a8Premultiplied, &glib::Bytes::from_owned(data), stride).upcast())
}

fn copy_to_clipboard(ed: &Ed) -> bool {
    let Some(tex) = export(ed) else { return false };
    let tmp = glib::user_cache_dir().join("owee-shot-copia.png");
    let _ = std::fs::create_dir_all(tmp.parent().unwrap());
    if tex.save_to_png(&tmp).is_err() { return false; }
    match std::fs::File::open(&tmp) {
        Ok(f) => Command::new("wl-copy").args(["--type", "image/png"]).stdin(Stdio::from(f)).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok(),
        Err(_) => false,
    }
}

const COLORS: [(&str, (f64, f64, f64)); 6] = [
    ("sc-red", (0.90, 0.28, 0.30)), ("sc-yellow", (0.98, 0.80, 0.20)), ("sc-green", (0.30, 0.78, 0.45)),
    ("sc-blue", (0.25, 0.55, 0.95)), ("sc-white", (1.0, 1.0, 1.0)), ("sc-black", (0.05, 0.05, 0.05)),
];

pub fn open(app: &gtk4::Application, path: PathBuf) {
    let base = match load(&path) { Ok(b) => b, Err(e) => { eprintln!("owee-shot: {e}"); return; } };
    let (iw, ih) = (base.width() as f64, base.height() as f64);
    let ed: E = Rc::new(RefCell::new(Ed { base, shapes: vec![], redo: vec![], cur: None, tool: Tool::Rect, color: COLORS[0].1, width: 4.0, num: 1, scale: 1.0, ox: 0.0, oy: 0.0, path: path.clone() }));

    let css = gtk4::CssProvider::new();
    css.load_from_data(".sc-color { min-width: 22px; min-height: 22px; padding: 0; border-radius: 11px; border: 2px solid transparent; }\
        .sc-color:checked { border-color: #ffffff; }\
        .sc-red { background: #e5484d; } .sc-yellow { background: #facc33; } .sc-green { background: #4cc772; }\
        .sc-blue { background: #408cf2; } .sc-white { background: #ffffff; } .sc-black { background: #0d0d0d; }\
        .sc-tools button { padding: 4px 9px; }");
    if let Some(d) = gdk::Display::default() { gtk4::style_context_add_provider_for_display(&d, &css, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION); }

    let w = gtk4::ApplicationWindow::builder().application(app).title(tr("Captura")).default_width((iw as i32 + 40).clamp(760, 1200)).default_height((ih as i32 + 150).clamp(520, 800)).build();
    let root = gtk4::Box::new(Orientation::Vertical, 6);
    for m in [&root] { m.set_margin_top(8); m.set_margin_bottom(8); m.set_margin_start(10); m.set_margin_end(10); }

    // lienzo
    let area = gtk4::DrawingArea::new();
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.set_content_width(480);
    area.set_content_height(300);
    {
        let ed = ed.clone();
        area.set_draw_func(move |_, cr, aw, ah| {
            let mut e = ed.borrow_mut();
            let (iw, ih) = (e.base.width() as f64, e.base.height() as f64);
            let sc = ((aw as f64) / iw).min((ah as f64) / ih).min(1.0);
            e.scale = sc;
            e.ox = ((aw as f64) - iw * sc) / 2.0;
            e.oy = ((ah as f64) - ih * sc) / 2.0;
            cr.set_source_rgb(0.08, 0.1, 0.09);
            let _ = cr.paint();
            let _ = cr.save();
            cr.translate(e.ox, e.oy);
            cr.scale(sc, sc);
            render(cr, &e);
            // el recorte se ve como un recuadro punteado
            if let (Some(s), true) = (&e.cur, e.tool == Tool::Crop) {
                let (x, y, ww, hh) = norm(s.a, s.b);
                cr.set_source_rgba(0.0, 0.0, 0.0, 0.45);
                cr.rectangle(0.0, 0.0, iw, ih);
                cr.rectangle(x, y, ww, hh);
                cr.set_fill_rule(gtk4::cairo::FillRule::EvenOdd);
                let _ = cr.fill();
                cr.set_source_rgb(1.0, 1.0, 1.0);
                cr.set_line_width(1.5 / sc);
                cr.set_dash(&[6.0 / sc, 4.0 / sc], 0.0);
                cr.rectangle(x, y, ww, hh);
                let _ = cr.stroke();
            }
            let _ = cr.restore();
        });
    }

    // herramientas
    let tools = gtk4::Box::new(Orientation::Horizontal, 4);
    tools.add_css_class("sc-tools");
    let list: [(Tool, &str, &str); 11] = [
        (Tool::Rect, "▭", "Rectángulo"), (Tool::Ellipse, "◯", "Círculo"), (Tool::Arrow, "↗", "Flecha"), (Tool::Line, "╱", "Línea"),
        (Tool::Pen, "✎", "Lápiz"), (Tool::Highlight, "▮", "Resaltar"), (Tool::Text, "T", "Texto"), (Tool::Number, "①", "Numerar pasos"),
        (Tool::Pixel, "▦", "Pixelar (ocultar)"), (Tool::Black, "■", "Tachar (ocultar)"), (Tool::Crop, "⛶", "Recortar"),
    ];
    let mut first: Option<gtk4::ToggleButton> = None;
    for (t, glyph, tip) in list {
        let b = gtk4::ToggleButton::with_label(glyph);
        b.set_tooltip_text(Some(&tr(tip)));
        if let Some(f) = &first { b.set_group(Some(f)); } else { b.set_active(true); first = Some(b.clone()); }
        let ed = ed.clone();
        b.connect_toggled(move |b| if b.is_active() { ed.borrow_mut().tool = t; });
        tools.append(&b);
    }
    tools.append(&gtk4::Separator::new(Orientation::Vertical));
    let mut cfirst: Option<gtk4::ToggleButton> = None;
    for (cls, rgb) in COLORS {
        let b = gtk4::ToggleButton::new();
        b.add_css_class("sc-color");
        b.add_css_class(cls);
        if let Some(f) = &cfirst { b.set_group(Some(f)); } else { b.set_active(true); cfirst = Some(b.clone()); }
        let ed = ed.clone();
        b.connect_toggled(move |b| if b.is_active() { ed.borrow_mut().color = rgb; });
        tools.append(&b);
    }
    let thick = gtk4::Scale::with_range(Orientation::Horizontal, 1.0, 14.0, 1.0);
    thick.set_value(4.0);
    thick.set_size_request(110, -1);
    thick.set_draw_value(false);
    thick.set_tooltip_text(Some(&tr("Grosor")));
    { let ed = ed.clone(); thick.connect_value_changed(move |s| ed.borrow_mut().width = s.value()); }
    tools.append(&thick);
    let sp = gtk4::Box::new(Orientation::Horizontal, 0);
    sp.set_hexpand(true);
    tools.append(&sp);
    let undo = gtk4::Button::with_label(&tr("Deshacer"));
    let redo = gtk4::Button::with_label(&tr("Rehacer"));
    tools.append(&undo);
    tools.append(&redo);
    let scroll = gtk4::ScrolledWindow::builder().child(&tools).vscrollbar_policy(gtk4::PolicyType::Never).build();
    root.append(&scroll);
    root.append(&area);

    // pie: mensaje y acciones
    let foot = gtk4::Box::new(Orientation::Horizontal, 8);
    let msg = gtk4::Label::new(Some(&format!("{} · {}", tr("Guardada"), path.display())));
    msg.add_css_class("dim");
    msg.set_xalign(0.0);
    msg.set_hexpand(true);
    msg.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    foot.append(&msg);
    let mk = |t: &str| gtk4::Button::with_label(&tr(t));
    let (copy, save, folder, again, close) = (mk("Copiar"), mk("Guardar"), mk("Abrir carpeta"), mk("Nueva captura"), mk("Cerrar"));
    save.add_css_class("suggested-action");
    for b in [&folder, &again, &copy, &save, &close] { foot.append(b); }
    root.append(&foot);
    w.set_child(Some(&root));

    // deshacer / rehacer
    let do_undo = { let (ed, area) = (ed.clone(), area.clone()); move || { let mut e = ed.borrow_mut(); if let Some(s) = e.shapes.pop() { e.redo.push(s); } drop(e); area.queue_draw(); } };
    let do_redo = { let (ed, area) = (ed.clone(), area.clone()); move || { let mut e = ed.borrow_mut(); if let Some(s) = e.redo.pop() { e.shapes.push(s); } drop(e); area.queue_draw(); } };
    { let f = do_undo.clone(); undo.connect_clicked(move |_| f()); }
    { let f = do_redo.clone(); redo.connect_clicked(move |_| f()); }

    // texto: un campo sobre el punto pulsado
    let ask_text = {
        let (ed, area) = (ed.clone(), area.clone());
        move |wx: f64, wy: f64, p: (f64, f64)| {
            let pop = gtk4::Popover::new();
            pop.set_parent(&area);
            pop.set_pointing_to(Some(&gdk::Rectangle::new(wx as i32, wy as i32, 1, 1)));
            let entry = gtk4::Entry::new();
            entry.set_placeholder_text(Some(&tr("Escribe y pulsa Intro")));
            entry.set_width_chars(28);
            pop.set_child(Some(&entry));
            let (ed2, area2, pop2) = (ed.clone(), area.clone(), pop.clone());
            entry.connect_activate(move |e| {
                let t = e.text().to_string();
                if !t.trim().is_empty() {
                    let mut st = ed2.borrow_mut();
                    let (color, width) = (st.color, st.width);
                    st.shapes.push(Shape { kind: Kind::Text(t), a: p, b: p, color, width });
                    st.redo.clear();
                }
                pop2.popdown();
                area2.queue_draw();
            });
            pop.connect_closed(|p| { let p = p.clone(); glib::idle_add_local_once(move || p.unparent()); });
            pop.popup();
            entry.grab_focus();
        }
    };

    // ratón: arrastrar dibuja; Texto y Números se colocan con un clic
    let drag = gtk4::GestureDrag::new();
    drag.set_button(1);
    let start: Rc<RefCell<(f64, f64)>> = Rc::new(RefCell::new((0.0, 0.0)));
    {
        let (ed, area, start) = (ed.clone(), area.clone(), start.clone());
        drag.connect_drag_begin(move |_, x, y| {
            *start.borrow_mut() = (x, y);
            let mut e = ed.borrow_mut();
            let p = ((x - e.ox) / e.scale, (y - e.oy) / e.scale);
            let (color, width, tool) = (e.color, e.width, e.tool);
            let kind = match tool {
                Tool::Rect => Kind::Rect, Tool::Ellipse => Kind::Ellipse, Tool::Arrow => Kind::Arrow, Tool::Line => Kind::Line,
                Tool::Pen => Kind::Pen(vec![p]), Tool::Highlight => Kind::Highlight, Tool::Pixel => Kind::Pixel, Tool::Black => Kind::Black, Tool::Crop => Kind::Rect,
                Tool::Number => { let n = e.num; e.num += 1; e.shapes.push(Shape { kind: Kind::Number(n), a: p, b: p, color, width }); e.redo.clear(); drop(e); area.queue_draw(); return; }
                Tool::Text => { drop(e); return; }
            };
            e.cur = Some(Shape { kind, a: p, b: p, color, width });
            drop(e);
            area.queue_draw();
        });
    }
    {
        let (ed, area, start) = (ed.clone(), area.clone(), start.clone());
        drag.connect_drag_update(move |_, dx, dy| {
            let s0 = *start.borrow();
            let mut e = ed.borrow_mut();
            let p = ((s0.0 + dx - e.ox) / e.scale, (s0.1 + dy - e.oy) / e.scale);
            if let Some(c) = &mut e.cur {
                c.b = p;
                if let Kind::Pen(pts) = &mut c.kind { pts.push(p); }
            }
            drop(e);
            area.queue_draw();
        });
    }
    {
        let (ed, area, start) = (ed.clone(), area.clone(), start.clone());
        let ask = ask_text.clone();
        drag.connect_drag_end(move |_, dx, dy| {
            let s0 = *start.borrow();
            let mut e = ed.borrow_mut();
            if e.tool == Tool::Text && dx.abs() < 4.0 && dy.abs() < 4.0 {
                let p = ((s0.0 - e.ox) / e.scale, (s0.1 - e.oy) / e.scale);
                drop(e);
                ask(s0.0, s0.1, p);
                return;
            }
            let Some(c) = e.cur.take() else { drop(e); area.queue_draw(); return };
            let big = (c.a.0 - c.b.0).abs() > 3.0 || (c.a.1 - c.b.1).abs() > 3.0 || matches!(c.kind, Kind::Pen(_));
            if e.tool == Tool::Crop {
                if big {
                    let (x, y, cw, ch) = norm(c.a, c.b);
                    let (x, y) = (x.max(0.0), y.max(0.0));
                    let (cw, ch) = (cw.min(e.base.width() as f64 - x).max(1.0), ch.min(e.base.height() as f64 - y).max(1.0));
                    if let Ok(ns) = ImageSurface::create(Format::ARgb32, cw as i32, ch as i32) {
                        if let Ok(cr) = Context::new(&ns) {
                            // lo marcado hasta ahora se funde en la imagen recortada
                            let _ = cr.save();
                            cr.translate(-x, -y);
                            render(&cr, &e);
                            let _ = cr.restore();
                        }
                        e.base = ns;
                        e.shapes.clear();
                        e.redo.clear();
                    }
                }
            } else if big {
                e.shapes.push(c);
                e.redo.clear();
            }
            drop(e);
            area.queue_draw();
        });
    }
    area.add_controller(drag);

    // acciones
    {
        let (ed, msg) = (ed.clone(), msg.clone());
        copy.connect_clicked(move |_| msg.set_text(&if copy_to_clipboard(&ed.borrow()) { tr("Copiada al portapapeles") } else { tr("No se pudo copiar") }));
    }
    {
        let (ed, msg) = (ed.clone(), msg.clone());
        save.connect_clicked(move |_| {
            let e = ed.borrow();
            let ok = export(&e).map(|t| t.save_to_png(&e.path).is_ok()).unwrap_or(false);
            if ok { copy_to_clipboard(&e); }
            msg.set_text(&if ok { format!("{} · {}", tr("Guardada y copiada"), e.path.display()) } else { tr("No se pudo guardar") });
        });
    }
    { let p = path.clone(); folder.connect_clicked(move |_| { crate::open_path(p.parent().unwrap_or(&p)); }); }
    { let (app, w2) = (app.clone(), w.clone()); again.connect_clicked(move |_| { crate::chooser(&app); w2.close(); }); }
    { let w2 = w.clone(); close.connect_clicked(move |_| w2.close()); }
    {
        let app = app.clone();
        w.connect_close_request(move |_| { if app.windows().len() <= 1 { app.quit(); } glib::Propagation::Proceed });
    }
    // teclado: Ctrl+Z deshacer, Ctrl+Mayús+Z rehacer, Ctrl+C copiar, Ctrl+S guardar, Esc cierra
    let keys = gtk4::EventControllerKey::new();
    {
        let (w2, copy, save) = (w.clone(), copy.clone(), save.clone());
        keys.connect_key_pressed(move |_, k, _, st| {
            let ctrl = st.contains(gdk::ModifierType::CONTROL_MASK);
            let shift = st.contains(gdk::ModifierType::SHIFT_MASK);
            match (k, ctrl) {
                (gdk::Key::Escape, _) => { w2.close(); glib::Propagation::Stop }
                (gdk::Key::z | gdk::Key::Z, true) => { if shift { do_redo() } else { do_undo() }; glib::Propagation::Stop }
                (gdk::Key::y, true) => { do_redo(); glib::Propagation::Stop }
                (gdk::Key::c, true) => { copy.emit_clicked(); glib::Propagation::Stop }
                (gdk::Key::s, true) => { save.emit_clicked(); glib::Propagation::Stop }
                _ => glib::Propagation::Proceed,
            }
        });
    }
    w.add_controller(keys);
    w.present();
    let _ = Align::Fill;
}
