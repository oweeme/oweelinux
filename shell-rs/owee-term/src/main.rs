//! owee-term — terminal de OweeLinux: pestañas, varias ventanas y los colores del tema (GTK 4 + VTE, sin libadwaita).
//!
//! Atajos: Ctrl+Mayús+T pestaña nueva · Ctrl+Mayús+N ventana nueva · Ctrl+Mayús+W cierra la pestaña · Ctrl+Mayús+C/V copiar/pegar ·
//! Ctrl+Re Pág / Av Pág o Alt+1…9 cambia de pestaña · Ctrl+ + / − / 0 tamaño de letra.
//! Uso: `owee-term [-T título] [--working-directory DIR] [-e orden args…]`.
#[path = "../../owee-panel/src/i18n.rs"]
mod i18n;

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib};
use i18n::tr;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use vte4::prelude::*;

const APP_ID: &str = "org.oweelinux.Terminal";

#[derive(Clone, Default)]
struct Opts {
    title: Option<String>,
    cwd: Option<String>,
    cmd: Vec<String>,
}

fn gtk_css_path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| glib::home_dir().join(".config"));
    base.join("gtk-4.0").join("gtk.css")
}

fn theme_colors() -> HashMap<String, String> {
    let text = std::fs::read_to_string(gtk_css_path()).unwrap_or_default();
    let mut m = HashMap::new();
    for l in text.lines() {
        if let Some(rest) = l.trim().strip_prefix("@define-color ") {
            let mut it = rest.trim_end_matches(';').split_whitespace();
            if let (Some(k), Some(v)) = (it.next(), it.next()) {
                m.insert(k.to_string(), v.to_string());
            }
        }
    }
    m
}

fn luminance(hex: &str) -> f32 {
    let h = hex.trim_start_matches('#');
    if h.len() < 6 {
        return 0.0;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f32;
    (0.299 * p(0) + 0.587 * p(2) + 0.114 * p(4)) / 255.0
}

fn rgba(s: &str) -> gdk::RGBA {
    gdk::RGBA::parse(s).unwrap_or(gdk::RGBA::BLACK)
}

/// Fondo/texto del tema y los 16 colores ANSI (suaves en oscuro, intensos en claro).
fn palette() -> (gdk::RGBA, gdk::RGBA, Vec<gdk::RGBA>, String) {
    let m = theme_colors();
    let g = |k: &str, d: &str| m.get(k).cloned().unwrap_or_else(|| d.to_string());
    let bg = g("view_bg_color", &g("window_bg_color", "#0e1a15"));
    let fg = g("window_fg_color", "#e6ece8");
    let acc = g("accent_bg_color", "#2A9D8F");
    let dark = luminance(&bg) <= 0.5;
    let ansi: [&str; 16] = if dark {
        ["#1b2b24", "#e06c75", "#7fd6a0", "#e5c07b", "#6fb3f2", "#c792ea", "#4fd1c5", "#cfd8d3", "#51665c", "#ff8a92", "#9be8b8", "#f2d58f", "#8cc7ff", "#dcaaf5", "#7fe5da", "#ffffff"]
    } else {
        ["#2b3a33", "#c4352f", "#1f8a4c", "#a8730a", "#1f64c4", "#8a43b5", "#13857a", "#d7ddd9", "#5b6c63", "#e0463f", "#2aa35d", "#c2890d", "#2f7be0", "#a057cc", "#1c9d90", "#f4f7f5"]
    };
    (rgba(&bg), rgba(&fg), ansi.iter().map(|c| rgba(c)).collect(), acc)
}

fn css(acc: &str) -> String {
    let m = theme_colors();
    let g = |k: &str, d: &str| m.get(k).cloned().unwrap_or_else(|| d.to_string());
    let (win, fg, head, line) = (g("window_bg_color", "#102019"), g("window_fg_color", "#EFF0F1"), g("headerbar_bg_color", "#13231c"), g("borders", "#2b4a3d"));
    format!(
        "window.owee-term {{ background: {win}; color: {fg}; }}
.owee-term headerbar {{ background: {head}; color: {fg}; box-shadow: none; border-bottom: 1px solid {line}; }}
.owee-term headerbar button {{ color: {fg}; background: transparent; border: none; box-shadow: none; border-radius: 8px; }}
.owee-term headerbar button:hover {{ background: alpha({acc}, 0.30); }}
.owee-term notebook > header {{ background: {head}; border: none; padding: 0 4px; }}
.owee-term notebook > header.top > tabs > tab {{ background: transparent; color: alpha({fg}, 0.65); border: none; border-radius: 8px 8px 0 0; padding: 4px 8px; margin: 3px 2px 0; min-height: 24px; box-shadow: none; }}
.owee-term notebook > header.top > tabs > tab:hover {{ background: alpha({acc}, 0.15); }}
.owee-term notebook > header.top > tabs > tab:checked {{ background: alpha({acc}, 0.28); color: {fg}; }}
.owee-term notebook > header > tabs > tab button {{ min-width: 18px; min-height: 18px; padding: 0; margin-left: 4px; border-radius: 50%; background: transparent; border: none; box-shadow: none; }}
.owee-term notebook > header > tabs > tab button:hover {{ background: alpha({fg}, 0.18); }}
.owee-term notebook {{ background: transparent; border: none; }}
.owee-term vte-terminal {{ padding: 6px 8px; }}"
    )
}

fn apply_style(t: &vte4::Terminal) {
    let (bg, fg, ansi, acc) = palette();
    let refs: Vec<&gdk::RGBA> = ansi.iter().collect();
    t.set_colors(Some(&fg), Some(&bg), &refs);
    t.set_color_cursor(Some(&rgba(&acc)));
    t.set_color_cursor_foreground(Some(&bg));
}

struct Win {
    nb: gtk4::Notebook,
    win: gtk4::ApplicationWindow,
    scale: Cell<f64>,
    opts: Opts,
}

fn terminal_of(nb: &gtk4::Notebook, page: Option<u32>) -> Option<vte4::Terminal> {
    let p = nb.nth_page(page.or_else(|| nb.current_page()))?;
    p.downcast::<vte4::Terminal>().ok()
}

fn new_tab(w: &Rc<Win>, cwd: Option<String>, cmd: &[String]) {
    let t = vte4::Terminal::new();
    t.set_scrollback_lines(20000);
    t.set_mouse_autohide(true);
    t.set_cursor_blink_mode(vte4::CursorBlinkMode::Off);
    t.set_audible_bell(false);
    t.set_allow_hyperlink(true);
    t.set_font_scale(w.scale.get());
    t.set_hexpand(true);
    t.set_vexpand(true);
    apply_style(&t);
    let argv: Vec<String> = if cmd.is_empty() { vec![std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into())] } else { cmd.to_vec() };
    let argv_ref: Vec<&str> = argv.iter().map(|s| s.as_str()).collect();
    let cwd = cwd.or_else(|| std::env::var("HOME").ok());
    t.spawn_async(vte4::PtyFlags::DEFAULT, cwd.as_deref(), &argv_ref, &[], glib::SpawnFlags::SEARCH_PATH, || {}, -1, gio::Cancellable::NONE, |_| {});

    let label = gtk4::Label::new(Some(&tr("Terminal")));
    label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    label.set_width_chars(10);
    label.set_max_width_chars(24);
    let close = gtk4::Button::from_icon_name("window-close-symbolic");
    close.add_css_class("flat");
    let tab = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    tab.append(&label);
    tab.append(&close);

    let page = w.nb.append_page(&t, Some(&tab));
    w.nb.set_tab_reorderable(&t, true);
    w.nb.set_current_page(Some(page));

    {
        let l = label.clone();
        let win = w.win.clone();
        let nb = w.nb.clone();
        let tt = t.clone();
        t.connect_window_title_notify(move |t| {
            let s = t.window_title().map(|s| s.to_string()).unwrap_or_default();
            l.set_text(if s.is_empty() { "Terminal" } else { &s });
            if nb.current_page().and_then(|p| nb.nth_page(Some(p))).map(|c| c == tt.clone().upcast::<gtk4::Widget>()).unwrap_or(false) {
                win.set_title(Some(if s.is_empty() { "Terminal" } else { &s }));
            }
        });
    }
    // sin título propio de la orden (bash de Debian no lo envía), la pestaña muestra la carpeta actual
    {
        let l = label.clone();
        t.connect_current_directory_uri_notify(move |t| {
            if t.window_title().map(|s| s.is_empty()).unwrap_or(true) {
                if let Some(p) = t.current_directory_uri().and_then(|u| gio::File::for_uri(&u).path()) {
                    let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
                    l.set_text(&n);
                }
            }
        });
    }
    {
        let (nb, win) = (w.nb.clone(), w.win.clone());
        let tt = t.clone();
        t.connect_child_exited(move |_, _| close_page(&nb, &win, &tt));
    }
    {
        let (nb, win) = (w.nb.clone(), w.win.clone());
        let tt = t.clone();
        close.connect_clicked(move |_| close_page(&nb, &win, &tt));
    }
    t.grab_focus();
}

fn close_page(nb: &gtk4::Notebook, win: &gtk4::ApplicationWindow, t: &vte4::Terminal) {
    if let Some(p) = nb.page_num(t) {
        nb.remove_page(Some(p));
    }
    if nb.n_pages() == 0 {
        win.close();
    }
}

fn new_window_process(cwd: Option<String>) {
    let mut c = std::process::Command::new(std::env::current_exe().unwrap_or_else(|_| "owee-term".into()));
    if let Some(d) = cwd {
        c.arg("--working-directory").arg(d);
    }
    let _ = c.spawn();
}

fn current_dir(w: &Win) -> Option<String> {
    terminal_of(&w.nb, None).and_then(|t| t.current_directory_uri()).and_then(|u| gio::File::for_uri(&u).path()).map(|p| p.to_string_lossy().to_string())
}

fn build(app: &gtk4::Application, opts: &Opts) {
    let (_, _, _, acc) = palette();
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(&css(&acc));
    if let Some(d) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(&d, &provider, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
        // iconos claros sobre fondo oscuro, igual que Archivos
        if let Some(st) = gtk4::Settings::default() {
            let m = theme_colors();
            let win = m.get("window_bg_color").cloned().unwrap_or_else(|| "#102019".into());
            st.set_gtk_icon_theme_name(Some(if luminance(&win) > 0.5 { "Owee-Light" } else { "Owee" }));
            st.set_gtk_application_prefer_dark_theme(luminance(&win) <= 0.5);
        }
    }
    let win = gtk4::ApplicationWindow::builder().application(app).default_width(900).default_height(560).title(opts.title.clone().unwrap_or_else(|| tr("Terminal"))).build();
    win.add_css_class("owee-term");
    let nb = gtk4::Notebook::new();
    nb.set_scrollable(true);
    nb.set_show_border(false);
    nb.set_tab_pos(gtk4::PositionType::Top);
    let w = Rc::new(Win { nb: nb.clone(), win: win.clone(), scale: Cell::new(1.0), opts: opts.clone() });

    let header = gtk4::HeaderBar::new();
    let plus = gtk4::Button::from_icon_name("tab-new-symbolic");
    plus.set_tooltip_text(Some(&tr("Pestaña nueva (Ctrl+Mayús+T)")));
    {
        let w = w.clone();
        plus.connect_clicked(move |_| {
            let d = current_dir(&w);
            new_tab(&w, d, &[]);
        });
    }
    header.pack_start(&plus);
    win.set_titlebar(Some(&header));
    win.set_child(Some(&nb));

    {
        let win = win.clone();
        nb.connect_switch_page(move |nb, page, _| {
            if let Ok(t) = page.clone().downcast::<vte4::Terminal>() {
                let s = t.window_title().map(|s| s.to_string()).unwrap_or_default();
                win.set_title(Some(if s.is_empty() { "Terminal" } else { &s }));
                let _ = nb;
                t.grab_focus();
            }
        });
    }

    // teclado
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    {
        let w = w.clone();
        keys.connect_key_pressed(move |_, key, _, st| {
            let ctrl = st.contains(gdk::ModifierType::CONTROL_MASK);
            let shift = st.contains(gdk::ModifierType::SHIFT_MASK);
            let alt = st.contains(gdk::ModifierType::ALT_MASK);
            use gdk::Key;
            if ctrl && shift {
                match key {
                    Key::T | Key::t => { let d = current_dir(&w); new_tab(&w, d, &[]); return glib::Propagation::Stop; }
                    Key::N | Key::n => { new_window_process(current_dir(&w)); return glib::Propagation::Stop; }
                    Key::W | Key::w => { if let Some(t) = terminal_of(&w.nb, None) { close_page(&w.nb, &w.win, &t); } return glib::Propagation::Stop; }
                    Key::C | Key::c => { if let Some(t) = terminal_of(&w.nb, None) { t.copy_clipboard_format(vte4::Format::Text); } return glib::Propagation::Stop; }
                    Key::V | Key::v => { if let Some(t) = terminal_of(&w.nb, None) { t.paste_clipboard(); } return glib::Propagation::Stop; }
                    _ => {}
                }
            }
            if ctrl && !shift && !alt {
                let zoom = |d: f64| {
                    let s = if d == 0.0 { 1.0 } else { (w.scale.get() + d).clamp(0.5, 3.0) };
                    w.scale.set(s);
                    for i in 0..w.nb.n_pages() {
                        if let Some(t) = terminal_of(&w.nb, Some(i)) { t.set_font_scale(s); }
                    }
                    glib::Propagation::Stop
                };
                match key {
                    Key::plus | Key::equal | Key::KP_Add => return zoom(0.1),
                    Key::minus | Key::KP_Subtract => return zoom(-0.1),
                    Key::_0 | Key::KP_0 => return zoom(0.0),
                    Key::Page_Up => { w.nb.prev_page(); return glib::Propagation::Stop; }
                    Key::Page_Down => { w.nb.next_page(); return glib::Propagation::Stop; }
                    _ => {}
                }
            }
            if alt && !ctrl {
                let n = match key { Key::_1 => 0, Key::_2 => 1, Key::_3 => 2, Key::_4 => 3, Key::_5 => 4, Key::_6 => 5, Key::_7 => 6, Key::_8 => 7, Key::_9 => 8, _ => u32::MAX };
                if n != u32::MAX && n < w.nb.n_pages() {
                    w.nb.set_current_page(Some(n));
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
    }
    win.add_controller(keys);

    // recarga los colores cuando Ajustes cambia el tema
    if let Ok(mon) = gio::File::for_path(gtk_css_path()).monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE) {
        let (w2, p2) = (w.clone(), provider.clone());
        let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        mon.connect_changed(move |_, _, _, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let (w3, p3, pend) = (w2.clone(), p2.clone(), pending.clone());
            *pending.borrow_mut() = Some(glib::timeout_add_local_once(std::time::Duration::from_millis(250), move || {
                pend.borrow_mut().take();
                let (_, _, _, acc) = palette();
                p3.load_from_data(&css(&acc));
                for i in 0..w3.nb.n_pages() {
                    if let Some(t) = terminal_of(&w3.nb, Some(i)) { apply_style(&t); }
                }
            }));
        });
        std::mem::forget(mon);
    }

    new_tab(&w, opts.cwd.clone(), &opts.cmd);
    let _ = &w.opts;
    win.present();
}

fn parse() -> Opts {
    let mut o = Opts::default();
    let mut a = std::env::args().skip(1);
    while let Some(x) = a.next() {
        match x.as_str() {
            "-T" | "--title" => o.title = a.next(),
            "-D" | "--working-directory" => o.cwd = a.next(),
            "-e" | "--" => { o.cmd = a.by_ref().collect(); }
            _ => {}
        }
    }
    o
}

fn main() -> glib::ExitCode {
    let opts = parse();
    // NON_UNIQUE: cada ejecución es su propia ventana (varias terminales en el mismo escritorio)
    let app = gtk4::Application::builder().application_id(APP_ID).flags(gio::ApplicationFlags::NON_UNIQUE | gio::ApplicationFlags::HANDLES_COMMAND_LINE).build();
    app.connect_command_line(|app, _| { app.activate(); 0.into() });
    app.connect_activate(move |app| build(app, &opts));
    app.run_with_args::<&str>(&[])
}
