//! Owee Shot: capturador de pantalla sencillo (GTK4, sin Qt). Usa grim (captura) y slurp (elegir región) de Wayland y wl-copy (portapapeles).
//!   owee-shot            ventana con las opciones: pantalla completa, región y retraso
//!   owee-shot --full     captura la pantalla entera al momento
//!   owee-shot --region   elige una región con el ratón
//! Cada captura se guarda en Imágenes/Capturas y se copia al portapapeles.
#[path = "../../owee-panel/src/i18n.rs"]
mod i18n;
mod editor;
mod record;
use gtk4::prelude::*;
use gtk4::{gio, glib, Align, Orientation};
use i18n::tr;
use std::cell::RefCell;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;

const APP_ID: &str = "org.oweelinux.Shot";

fn out_dir() -> PathBuf {
    let base = glib::user_special_dir(glib::UserDirectory::Pictures).unwrap_or_else(|| glib::home_dir().join("Pictures"));
    let d = base.join("Capturas");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn new_path() -> PathBuf {
    let stamp = glib::DateTime::now_local().ok().and_then(|d| d.format("%Y-%m-%d %H.%M.%S").ok()).map(|s| s.to_string()).unwrap_or_else(|| "captura".into());
    out_dir().join(format!("{} {}.png", tr("Captura"), stamp))
}

#[derive(Clone, Copy, PartialEq)]
enum Mode { Full, Region }

/// Hace la captura y devuelve el archivo. Para una región, slurp pide el rectángulo (Esc cancela).
fn grab(mode: Mode) -> Result<PathBuf, String> {
    let path = new_path();
    let mut cmd = Command::new("grim");
    if mode == Mode::Region {
        let o = Command::new("slurp").arg("-d").output().map_err(|e| format!("slurp: {e}"))?;
        if !o.status.success() { return Err(String::new()); } // cancelado
        cmd.arg("-g").arg(String::from_utf8_lossy(&o.stdout).trim());
    }
    let st = cmd.arg(&path).status().map_err(|e| format!("grim: {e}"))?;
    if !st.success() { return Err(tr("No se pudo capturar la pantalla.")); }
    // al portapapeles (si wl-copy no está, se guarda igualmente)
    if let Ok(f) = std::fs::File::open(&path) {
        let _ = Command::new("wl-copy").args(["--type", "image/png"]).stdin(Stdio::from(f)).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
    Ok(path)
}

fn show_result(app: &gtk4::Application, path: PathBuf) {
    editor::open(app, path);
}

/// Oculta la ventana, espera `delay` segundos (y un instante para que desaparezca) y captura.
fn capture_after(app: &gtk4::Application, win: Option<gtk4::ApplicationWindow>, mode: Mode, delay: u32) {
    if let Some(w) = &win { w.set_visible(false); }
    let app = app.clone();
    glib::timeout_add_local_once(std::time::Duration::from_millis(350 + delay as u64 * 1000), move || {
        match grab(mode) {
            Ok(p) => show_result(&app, p),
            Err(e) => {
                if !e.is_empty() { eprintln!("owee-shot: {e}"); }
                app.quit();
            }
        }
        if let Some(w) = &win { w.close(); }
    });
}

/// Abre un archivo o carpeta con su aplicación predeterminada (la misma que usa Archivos).
pub fn open_path(p: &std::path::Path) {
    let uri = gio::File::for_path(p).uri();
    if gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>).is_err() {
        let _ = Command::new("xdg-open").arg(p).spawn();
    }
}

pub fn chooser(app: &gtk4::Application) {
    let w = gtk4::ApplicationWindow::builder().application(app).title(tr("Captura de pantalla")).resizable(false).build();
    let bx = gtk4::Box::new(Orientation::Vertical, 12);
    for m in [&bx] { m.set_margin_top(18); m.set_margin_bottom(18); m.set_margin_start(20); m.set_margin_end(20); }
    let h = gtk4::Label::new(Some(&tr("¿Qué quieres capturar?")));
    h.add_css_class("title-4");
    h.set_xalign(0.0);
    bx.append(&h);
    let full = gtk4::Button::with_label(&tr("Pantalla completa"));
    let region = gtk4::Button::with_label(&tr("Una región…"));
    let rec = gtk4::Button::with_label(&tr("Grabar pantalla (vídeo y voz)…"));
    full.add_css_class("suggested-action");
    bx.append(&full);
    bx.append(&region);
    bx.append(&rec);
    let dr = gtk4::Box::new(Orientation::Horizontal, 8);
    let dl = gtk4::Label::new(Some(&tr("Retraso (segundos)")));
    dl.set_hexpand(true);
    dl.set_xalign(0.0);
    let spin = gtk4::SpinButton::with_range(0.0, 30.0, 1.0);
    dr.append(&dl);
    dr.append(&spin);
    bx.append(&dr);
    let hint = gtk4::Label::new(Some(&tr("Imprimir pantalla: pantalla completa · Mayús+Imprimir: región")));
    hint.add_css_class("dim");
    hint.set_wrap(true);
    hint.set_xalign(0.0);
    bx.append(&hint);
    w.set_child(Some(&bx));
    let go = |mode: Mode| {
        let (app, w, spin) = (app.clone(), w.clone(), spin.clone());
        move |_: &gtk4::Button| capture_after(&app, Some(w.clone()), mode, spin.value() as u32)
    };
    full.connect_clicked(go(Mode::Full));
    region.connect_clicked(go(Mode::Region));
    { let (app, w2) = (app.clone(), w.clone()); rec.connect_clicked(move |_| { record::window(&app); w2.close(); }); }
    let esc = gtk4::EventControllerKey::new();
    { let w = w.clone(); esc.connect_key_pressed(move |_, k, _, _| { if k == gtk4::gdk::Key::Escape { w.close(); glib::Propagation::Stop } else { glib::Propagation::Proceed } }); }
    w.add_controller(esc);
    { let app = app.clone(); w.connect_close_request(move |w| { if !w.is_visible() { return glib::Propagation::Proceed; } if app.windows().len() <= 1 { app.quit(); } glib::Propagation::Proceed }); }
    w.present();
}

fn main() -> glib::ExitCode {
    let arg = std::env::args().nth(1).unwrap_or_default();
    let app = gtk4::Application::builder().application_id(APP_ID).flags(gio::ApplicationFlags::NON_UNIQUE).build();
    let holder: Rc<RefCell<()>> = Rc::new(RefCell::new(()));
    let _ = holder;
    app.connect_activate(move |app| { std::mem::forget(app.hold()); match arg.as_str() {
        "--full" => capture_after(app, None, Mode::Full, 0),
        "--region" => capture_after(app, None, Mode::Region, 0),
        "--record" => record::window(app),
        _ => chooser(app),
    } });
    app.run_with_args::<&str>(&[])
}
