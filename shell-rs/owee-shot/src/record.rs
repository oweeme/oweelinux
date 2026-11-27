//! Grabación de pantalla con wf-recorder: pantalla completa o región, con micrófono, con el sonido del sistema o sin audio.
//! Formatos: MP4 (H.264 + AAC, el más compatible), WebM y GIF animado. Se detiene con Súper+Mayús+R (o `owee-shot --record` otra vez).
use crate::i18n::tr;
use gtk4::prelude::*;
use gtk4::{gio, glib, Orientation};
use std::path::PathBuf;
use std::process::Command;

fn out_dir() -> PathBuf {
    let base = glib::user_special_dir(glib::UserDirectory::Videos).unwrap_or_else(|| glib::home_dir().join("Videos"));
    let d = base.join("Grabaciones");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn running() -> bool {
    Command::new("pgrep").args(["-x", "wf-recorder"]).output().map(|o| o.status.success()).unwrap_or(false)
}

/// Detiene la grabación en curso (wf-recorder cierra bien el archivo al recibir SIGINT).
pub fn stop() -> bool {
    Command::new("pkill").args(["-INT", "-x", "wf-recorder"]).status().map(|s| s.success()).unwrap_or(false)
}

/// Si ya se está grabando, la detiene y devuelve true; si no, devuelve false.
pub fn toggle_stop() -> bool {
    running() && stop()
}

fn default_sink_monitor() -> Option<String> {
    let o = Command::new("pactl").arg("get-default-sink").output().ok()?;
    let n = String::from_utf8_lossy(&o.stdout).trim().to_string();
    (!n.is_empty()).then(|| format!("{n}.monitor"))
}

fn done_window(app: &gtk4::Application, path: PathBuf, note: &str) {
    let w = gtk4::ApplicationWindow::builder().application(app).title(tr("Grabación")).resizable(false).build();
    let bx = gtk4::Box::new(Orientation::Vertical, 10);
    for m in [&bx] { m.set_margin_top(16); m.set_margin_bottom(16); m.set_margin_start(20); m.set_margin_end(20); }
    let h = gtk4::Label::new(Some(&tr("Grabación guardada")));
    h.add_css_class("title-4");
    h.set_xalign(0.0);
    bx.append(&h);
    let size = std::fs::metadata(&path).map(|m| glib::format_size(m.len()).to_string()).unwrap_or_default();
    let l = gtk4::Label::new(Some(&format!("{}\n{} · {}", path.display(), size, note)));
    l.add_css_class("dim");
    l.set_xalign(0.0);
    l.set_wrap(true);
    l.set_selectable(true);
    bx.append(&l);
    let row = gtk4::Box::new(Orientation::Horizontal, 8);
    row.set_halign(gtk4::Align::End);
    let (play, folder, close) = (gtk4::Button::with_label(&tr("Reproducir")), gtk4::Button::with_label(&tr("Abrir carpeta")), gtk4::Button::with_label(&tr("Cerrar")));
    close.add_css_class("suggested-action");
    for b in [&play, &folder, &close] { row.append(b); }
    bx.append(&row);
    w.set_child(Some(&bx));
    { let p = path.clone(); play.connect_clicked(move |_| { crate::open_path(&p); }); }
    { let p = path.clone(); folder.connect_clicked(move |_| { crate::open_path(p.parent().unwrap_or(&p)); }); }
    { let w2 = w.clone(); close.connect_clicked(move |_| w2.close()); }
    { let app = app.clone(); w.connect_close_request(move |_| { if app.windows().len() <= 1 { app.quit(); } glib::Propagation::Proceed }); }
    w.present();
}

fn start(app: &gtk4::Application, win: gtk4::ApplicationWindow, area: u32, audio: u32, fmt: u32, quality: u32) {
    let stamp = glib::DateTime::now_local().ok().and_then(|d| d.format("%Y-%m-%d %H.%M.%S").ok()).map(|s| s.to_string()).unwrap_or_else(|| "grabacion".into());
    let ext = ["mp4", "webm", "gif"][fmt as usize];
    let final_path = out_dir().join(format!("{} {}.{}", tr("Grabación"), stamp, ext));
    // el GIF se graba primero como vídeo (sin audio) y luego se convierte
    let work = if fmt == 2 { glib::user_cache_dir().join("owee-shot-gif.mp4") } else { final_path.clone() };
    let _ = std::fs::create_dir_all(work.parent().unwrap());
    let _ = std::fs::remove_file(&work);
    let region = area == 2;
    // sin la barra superior: el indicador rojo de grabación vive en la barra y así no sale en el vídeo
    let bar_cut = if area == 1 {
        gtk4::gdk::Display::default().and_then(|d| d.monitors().item(0)).and_then(|m| m.downcast::<gtk4::gdk::Monitor>().ok()).map(|m| {
            let g = m.geometry();
            let top = 46;
            format!("{},{} {}x{}", g.x(), g.y() + top, g.width() & !1, (g.height() - top) & !1)
        })
    } else { None };
    let geom = if region {
        win.set_visible(false);
        let o = Command::new("slurp").arg("-d").output();
        match o { Ok(o) if o.status.success() => Some(String::from_utf8_lossy(&o.stdout).trim().to_string()), _ => { app.quit(); return; } }
    } else { bar_cut };
    let mut cmd = Command::new("wf-recorder");
    cmd.arg("-f").arg(&work);
    if let Some(g) = &geom { cmd.arg("-g").arg(g); }
    // calidad: Alta (clases y manuales), Media, Ligera (cabe en WhatsApp o Telegram: 720p y más compresión)
    let q = quality.min(2) as usize;
    let crf = [["18", "23", "29"], ["8", "12", "20"]];
    let bv = ["4M", "2M", "900k"];
    match fmt {
        0 => { cmd.args(["-c", "libx264", "-x", "yuv420p", "-p", "preset=veryfast", "-p"]).arg(format!("crf={}", crf[0][q])); }
        1 => { cmd.args(["-c", "libvpx", "-p", "deadline=realtime", "-p", "cpu-used=5", "-p"]).arg(format!("crf={}", crf[1][q])).args(["-p"]).arg(format!("b={}", bv[q])); }
        _ => { cmd.args(["-c", "libx264", "-x", "yuv420p", "-p", "preset=ultrafast"]); }
    }
    if fmt != 2 && q == 2 { cmd.args(["-F", "scale=1280:-2"]); }
    if fmt != 2 {
        match audio {
            0 => { cmd.arg("-a"); }                                                    // micrófono (la entrada predeterminada)
            1 => { match default_sink_monitor() { Some(m) => { cmd.arg(format!("--audio={m}")); } None => { cmd.arg("-a"); } } }
            _ => {}
        }
        if audio != 2 { cmd.args(["-C", if fmt == 0 { "aac" } else { "libopus" }]); }
    }
    let log = glib::user_cache_dir().join("owee-shot-grabacion.log");
    if let Ok(f) = std::fs::File::create(&log) { cmd.stderr(f); }
    let child = cmd.spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => { eprintln!("owee-shot: wf-recorder: {e}"); app.quit(); return; }
    };
    // el panel muestra «● 00:12» en rojo mientras se graba; pulsarlo detiene
    let since = (glib::real_time() / 1_000_000) as u64;
    std::thread::spawn(move || { let _ = owee_ipc::call(&owee_ipc::Request::SetRecording { active: true, since }); });
    win.set_title(Some(&tr("Grabando… (Súper+Mayús+R para detener)")));
    win.minimize();
    let app = app.clone();
    glib::spawn_future_local(async move {
        let _ = gio::spawn_blocking(move || child.wait()).await;
        std::thread::spawn(|| { let _ = owee_ipc::call(&owee_ipc::Request::SetRecording { active: false, since: 0 }); });
        if fmt == 2 {
            let (w2, f2) = (work.clone(), final_path.clone());
            let ok = gio::spawn_blocking(move || {
                Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-i"]).arg(&w2)
                    .args(["-vf", "fps=12,scale='min(960,iw)':-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse", "-loop", "0"]).arg(&f2)
                    .status().map(|s| s.success()).unwrap_or(false)
            }).await.unwrap_or(false);
            let _ = std::fs::remove_file(&work);
            if !ok { eprintln!("owee-shot: no se pudo convertir a GIF"); app.quit(); return; }
        }
        if final_path.exists() { done_window(&app, final_path, ""); win.close(); } else {
            // no se creó el archivo: se enseña lo que dijo wf-recorder en lugar de cerrar sin más
            let txt = std::fs::read_to_string(&log).unwrap_or_default();
            let tail: Vec<&str> = txt.lines().rev().take(8).collect();
            let msg = if tail.is_empty() { tr("No se pudo grabar la pantalla.") } else { tail.into_iter().rev().collect::<Vec<_>>().join("\n") };
            let w = gtk4::ApplicationWindow::builder().application(&app).title(tr("Grabación")).default_width(480).build();
            let l = gtk4::Label::new(Some(&msg));
            l.set_wrap(true);
            l.set_selectable(true);
            l.set_margin_top(16); l.set_margin_bottom(16); l.set_margin_start(20); l.set_margin_end(20);
            w.set_child(Some(&l));
            { let app = app.clone(); w.connect_close_request(move |_| { if app.windows().len() <= 1 { app.quit(); } glib::Propagation::Proceed }); }
            w.present();
            win.close();
        }
    });
}

pub fn window(app: &gtk4::Application) {
    if toggle_stop() { app.quit(); return; }
    let w = gtk4::ApplicationWindow::builder().application(app).title(tr("Grabar pantalla")).resizable(false).build();
    let bx = gtk4::Box::new(Orientation::Vertical, 10);
    for m in [&bx] { m.set_margin_top(18); m.set_margin_bottom(18); m.set_margin_start(20); m.set_margin_end(20); }
    let h = gtk4::Label::new(Some(&tr("Grabar pantalla")));
    h.add_css_class("title-4");
    h.set_xalign(0.0);
    bx.append(&h);
    let row = |label: &str, items: &[&str]| -> gtk4::DropDown {
        let r = gtk4::Box::new(Orientation::Horizontal, 8);
        let l = gtk4::Label::new(Some(&tr(label)));
        l.set_hexpand(true);
        l.set_xalign(0.0);
        let tr_items: Vec<String> = items.iter().map(|i| tr(i)).collect();
        let refs: Vec<&str> = tr_items.iter().map(|s| s.as_str()).collect();
        let dd = gtk4::DropDown::from_strings(&refs);
        r.append(&l);
        r.append(&dd);
        bx.append(&r);
        dd
    };
    let area = row("Qué grabar", &["Pantalla completa", "Pantalla sin la barra superior", "Una región…"]);
    let audio = row("Audio", &["Micrófono", "Sonido del sistema", "Sin audio"]);
    let quality = row("Calidad", &["Alta (clases y manuales)", "Media", "Ligera (WhatsApp / Telegram)"]);
    let fmt = row("Formato", &["MP4 (el más compatible)", "WebM", "GIF animado (sin audio)"]);
    let go = gtk4::Button::with_label(&tr("● Empezar a grabar"));
    go.add_css_class("suggested-action");
    bx.append(&go);
    let hint = gtk4::Label::new(Some(&tr("Para detener: Súper+Mayús+R. Se guarda en Vídeos/Grabaciones.")));
    hint.add_css_class("dim");
    hint.set_wrap(true);
    hint.set_xalign(0.0);
    bx.append(&hint);
    w.set_child(Some(&bx));
    {
        let (app, w2) = (app.clone(), w.clone());
        go.connect_clicked(move |_| start(&app, w2.clone(), area.selected(), audio.selected(), fmt.selected(), quality.selected()));
    }
    { let app = app.clone(); w.connect_close_request(move |_| { if app.windows().len() <= 1 && !running() { app.quit(); } glib::Propagation::Proceed }); }
    w.present();
}
