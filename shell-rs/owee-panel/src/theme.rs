//! Colores del panel: salen de los `@define-color` que escribe Ajustes → Apariencia en ~/.config/gtk-4.0/gtk.css
//! (los mismos que usan las apps GTK). Así el panel sigue al tema sin hablar con Ajustes, y se recarga solo al cambiarlo.
use gtk4::{gio, glib, prelude::*};
use std::{collections::HashMap, path::PathBuf, time::Duration};

/// Plantilla con marcas `@nombre@` que se sustituyen por los colores del tema (como hacía el panel de Python).
const TEMPLATE: &str = "
window.owee-panel { background: @bg@; color: @fg@; border-radius: 14px; }
.owee-panel label { padding: 0 10px; }
.owee-panel .dim { color: @dim@; }
.owee-panel .warn { color: @coral@; }
menubutton.launcher > button { background: transparent; color: @fg@; border: none; box-shadow: none; border-radius: 10px; padding: 2px 10px; min-height: 0; }
menubutton.launcher > button:hover, menubutton.launcher > button:checked { background: @hover@; }
box.desks button { background: transparent; color: @dim@; border: none; box-shadow: none; border-radius: 999px; padding: 1px 8px; min-height: 0; min-width: 0; }
box.desks button:hover { color: @fg@; background: @fg10@; }
box.desks button.on { background: @acc@; color: @on@; font-weight: bold; }
menubutton.chip > button { background: transparent; color: @fg@; border: none; box-shadow: none; border-radius: 10px; padding: 2px 6px; min-height: 0; min-width: 0; }
menubutton.chip > button:hover, menubutton.chip > button:checked { background: @fg10@; }
menubutton.chip > button label { padding: 0 0 0 4px; }
menubutton.chip.off > button { color: @dim@; }
@keyframes rec-pulse { 0% { opacity: 1; } 50% { opacity: 0.35; } 100% { opacity: 1; } }
button.rec { background: transparent; color: @coral@; border: none; box-shadow: none; padding: 0 8px; min-height: 0; min-width: 0; font-size: 17px; margin: 4px 4px; animation: rec-pulse 1.4s ease-in-out infinite; }
button.rec:hover { opacity: 0.85; }
button.pw { background: transparent; color: @fg@; border: none; box-shadow: none; padding: 4px 10px; min-height: 0; border-radius: 8px; }
button.pw:hover { background: @hover@; }
button.pw.confirm { background: @coral@; color: @on@; }
button.task, menubutton.task > button { background: transparent; color: @fg@; border: none; box-shadow: none; border-radius: 10px; padding: 2px 8px; min-height: 0; }
button.task:hover, menubutton.task > button:hover { background: @fg10@; }
button.task.active, menubutton.task.active > button { background: @sel@; }
button.task.min, menubutton.task.min > button { opacity: 0.5; }
label.task-count { font-size: 7pt; font-weight: bold; background: @acc@; color: @on@; border-radius: 999px; padding: 0 4px; min-width: 8px; }
window.owee-panel.compact { border-radius: 0; background: @win@; border-bottom: 1px solid @line@; }
window.launcher-win { background: transparent; }
.launcher-card { background: @pop@; color: @fg@; border: 1px solid @acc@; border-radius: 14px; padding: 8px; }
.launcher-card list, .launcher-card scrolledwindow, .launcher-card viewport { background: transparent; color: @fg@; }
.launcher-card row { background: transparent; color: @fg@; border-radius: 8px; padding: 4px 8px; }
.launcher-card row:hover, .launcher-card row:selected { background: @hover@; }
.launcher-card entry, .launcher-card searchentry, .launcher-card text, .launcher-card searchentry text { background: @win@; color: @fg@; border-radius: 8px; box-shadow: none; }
.launcher-card searchentry image { color: @dim@; }
popover > contents { background: @pop@; color: @fg@; border: 1px solid @acc@; border-radius: 14px; padding: 8px; }
popover calendar { background: transparent; color: @fg@; border-color: @line@; }
popover calendar.view, popover calendar button { color: @fg@; background: transparent; background-image: none; box-shadow: none; border: none; }
popover calendar:selected, popover calendar label:selected, popover calendar .day-number:selected { background: @acc@; color: @on@; border-radius: 6px; }
popover calendar .day-number.other-month { color: @dim@; }
popover label.heading { color: @acc@; font-weight: bold; }
popover .dim { color: @dim@; }
popover button { background: @acc@; color: @on@; border: none; border-radius: 8px; box-shadow: none; background-image: none; }
popover scale trough { background: @line@; } popover scale highlight { background: @acc@; } popover scale slider { background: @fg@; }
popover list, popover scrolledwindow, popover viewport { background: transparent; color: @fg@; }
popover row { background: transparent; color: @fg@; border-radius: 8px; padding: 4px 8px; }
popover entry, popover passwordentry, popover searchentry, popover text, popover searchentry text { background: @win@; color: @fg@; border-radius: 8px; box-shadow: none; }
popover searchentry image { color: @dim@; }
popover row:hover, popover row:selected { background: @hover@; }
button.tray { background: transparent; border: none; box-shadow: none; border-radius: 8px; padding: 2px 5px; min-height: 0; min-width: 0; }
button.tray:hover { background: @fg10@; }
window.owee-overview { background: alpha(@win@, 0.97); color: @fg@; }
.mc-thumb { padding: 8px; border-radius: 16px; border: 2px solid transparent; background: alpha(@fg@, 0.06); }
.mc-thumb:hover { background: alpha(@fg@, 0.12); }
.mc-thumb.sel { border-color: @acc@; background: alpha(@acc@, 0.16); }
.mc-thumb.drop { border-color: @acc@; background: alpha(@acc@, 0.35); }
.mc-pic { border-radius: 10px; }
.mc-pic picture { border-radius: 10px; }
.mc-mini { background: alpha(@win@, 0.72); border-radius: 9px; padding: 3px 4px; margin: 6px; }
.mc-name { color: @fg@; font-weight: 600; }
.mc-add { background: alpha(@fg@, 0.08); color: @fg@; border: none; border-radius: 16px; font-size: 32px; min-width: 70px; min-height: 100px; box-shadow: none; }
.mc-add:hover { background: alpha(@acc@, 0.30); }
.mc-card { background: alpha(@fg@, 0.07); border-radius: 18px; padding: 16px; min-width: 210px; min-height: 160px; border: 1px solid alpha(@fg@, 0.12); }
.mc-card:hover { background: alpha(@acc@, 0.18); border-color: @acc@; }
.mc-card.min { opacity: 0.55; }
.mc-card.dragging { opacity: 0.35; }
.mc-x { background: #d9705d; color: #ffffff; border-radius: 12px; min-width: 24px; min-height: 24px; padding: 0; margin: 8px; border: none; box-shadow: none; font-weight: bold; }
.mc-empty { color: @dim@; font-size: 1.2em; margin-top: 60px; }
searchentry.mc-search { background: alpha(@fg@, 0.10); color: @fg@; border-radius: 12px; border: 1px solid alpha(@fg@, 0.15); padding: 6px 10px; }
window.owee-corner, window.owee-corner > box { background: rgba(0,0,0,0.01); }
window.owee-switcher { border-radius: 18px; border: 1px solid @acc@; background: @bg@; }
.ov-card { background: @fg10@; border-radius: 14px; padding: 12px; }
.ov-card:hover { background: @hover@; }
.ov-card.sel { background: @sel@; box-shadow: inset 0 0 0 2px @acc@; }
.ov-card.min { opacity: 0.55; }
.ov-name { color: @fg@; padding: 0; }
.ov-head { color: @acc@; font-weight: bold; padding: 0; }
.ov-col { background: @bg@; border-radius: 16px; padding: 12px; }
.ov-col.here { box-shadow: inset 0 0 0 2px @acc@; }
.ov-col.drop { box-shadow: inset 0 0 0 2px @acc@; background: @sel@; }
.ov-card.dragging { opacity: 0.35; }
";

fn gtk_css_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"));
    base.join("gtk-4.0").join("gtk.css")
}

/// `@define-color nombre #RRGGBB;` → mapa nombre → valor.
fn parse(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("@define-color "))
        .filter_map(|l| l.trim_end_matches(';').split_once(' '))
        .map(|(k, v)| (k.to_string(), v.trim().to_string()))
        .collect()
}

fn rgb(h: &str) -> Option<(u8, u8, u8)> {
    let h = h.strip_prefix('#')?;
    (h.len() == 6).then_some(())?;
    Some((u8::from_str_radix(&h[0..2], 16).ok()?, u8::from_str_radix(&h[2..4], 16).ok()?, u8::from_str_radix(&h[4..6], 16).ok()?))
}

fn rgba(h: &str, a: f32) -> String {
    let (r, g, b) = rgb(h).unwrap_or((128, 128, 128));
    format!("rgba({r},{g},{b},{a})")
}

fn luminance(h: &str) -> f32 {
    let (r, g, b) = rgb(h).unwrap_or((0, 0, 0));
    (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0
}

pub struct Theme {
    pub css: String,
    pub light: bool,
}

pub fn load() -> Theme {
    let map = std::fs::read_to_string(gtk_css_path()).map(|t| parse(&t)).unwrap_or_default();
    let get = |k: &str, d: &str| map.get(k).cloned().filter(|v| rgb(v).is_some()).unwrap_or_else(|| d.to_string());
    // Por defecto, el tema Koi (oscuro); cada valor lo sustituye el de Ajustes si existe.
    let (win, fg, pop, line) = (get("window_bg_color", "#102019"), get("window_fg_color", "#EFF0F1"), get("popover_bg_color", "#16251f"), get("borders", "#2b4a3d"));
    let (acc, on, dim) = (get("accent_bg_color", "#2A9D8F"), get("accent_fg_color", "#0F1A15"), get("insensitive_fg_color", "#8fa39a"));
    let light = luminance(&win) > 0.5;
    let coral = if light { "#C9412C" } else { "#F06548" };
    let css = TEMPLATE
        .replace("@bg@", &rgba(&win, if light { 0.94 } else { 0.88 }))
        .replace("@win@", &win)
        .replace("@fg10@", &rgba(&fg, 0.10))
        .replace("@fg@", &fg)
        .replace("@pop@", &pop)
        .replace("@line@", &line)
        .replace("@hover@", &rgba(&acc, if light { 0.22 } else { 0.35 }))
        .replace("@sel@", &rgba(&acc, if light { 0.30 } else { 0.45 }))
        .replace("@acc@", &acc)
        .replace("@on@", &on)
        .replace("@dim@", &dim)
        .replace("@coral@", coral);
    Theme { css, light }
}

/// Aplica el tema: colores y tema de iconos (claro u oscuro).
pub fn apply(provider: &gtk4::CssProvider) {
    let t = load();
    provider.load_from_data(&t.css);
    if let Some(st) = gtk4::Settings::default() {
        st.set_gtk_icon_theme_name(Some(if t.light { "Owee-Light" } else { "Owee" }));
    }
}

/// Vigila gtk.css y reaplica el tema 150 ms después del último cambio (Ajustes lo reescribe al cambiar de tema).
pub fn watch(provider: gtk4::CssProvider) -> Option<gio::FileMonitor> {
    let mon = gio::File::for_path(gtk_css_path()).monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE).ok()?;
    let pending = std::rc::Rc::new(std::cell::Cell::new(false));
    mon.connect_changed(move |_, _, _, _| {
        if pending.replace(true) {
            return;
        }
        let (p, pending) = (provider.clone(), pending.clone());
        glib::timeout_add_local_once(Duration::from_millis(150), move || {
            pending.set(false);
            apply(&p);
        });
    });
    Some(mon)
}
