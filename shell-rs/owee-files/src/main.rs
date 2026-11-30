//! Owee Files: gestor de archivos con vista de columnas (como el Finder de Apple). GTK4 + Rust, sin Qt ni KDE.
//! Cada carpeta seleccionada abre su propia columna a la derecha; un archivo seleccionado muestra su vista previa.
//! · Dividir (F3): dos paneles de columnas en la misma ventana; copiar (F5) o mover (F6) lo seleccionado al otro panel, o arrastrar.
//! · Servidores: SFTP, SMB, FTP, WebDAV… por GVfs (Conectar a servidor…); aparecen en la barra lateral mientras estén conectados.
//! · El tema se recarga solo cuando Ajustes cambia gtk.css.
#[path = "../../owee-panel/src/i18n.rs"]
mod i18n;
use gtk4::prelude::*;
use gtk4::{gdk, gio, glib, Align, Orientation};
use i18n::{tr, tr_args};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

const ATTRS: &str = "standard::name,standard::display-name,standard::icon,standard::content-type,standard::is-hidden,standard::size,standard::type,time::modified,time::created,access::can-write,metadata::owee-color,metadata::owee-icon";
const COL_W: i32 = 230;

#[derive(Clone)]
struct Item {
    file: gio::File,
    dir: bool,
    info: gio::FileInfo,
}

struct Col {
    dir: gio::File,
    scroll: gtk4::ScrolledWindow,
    list: gtk4::ListBox,
    items: Rc<RefCell<Vec<Item>>>,
}

/// Estado de la ventana, compartido por los paneles.
struct Shell {
    win: gtk4::ApplicationWindow,
    title: gtk4::Label,
    path_label: gtk4::Label,
    back: gtk4::Button,
    fwd: gtk4::Button,
    copy_btn: gtk4::Button,
    move_btn: gtk4::Button,
    split_btn: gtk4::ToggleButton,
    mode: Cell<u8>,   // 0 = iconos, 1 = lista, 2 = columnas
    zoom: Cell<i32>,  // tamaño de los iconos en píxeles (zoom del pie de la ventana)
    status: gtk4::Label,
    panes_box: gtk4::Box,
    panes: RefCell<Vec<B>>,
    active: Cell<usize>,
    hidden: Cell<bool>,
}
type S = Rc<Shell>;

/// Vista de una sola carpeta (iconos o lista), la alternativa a las columnas.
struct Flat {
    dir: gio::File,
    scroll: gtk4::ScrolledWindow,
    items: Rc<RefCell<Vec<Item>>>,
    flow: Option<gtk4::FlowBox>,
    list: Option<gtk4::ListBox>,
}

/// Un panel: su propia pila de columnas e historial.
struct Browser {
    shell: S,
    widget: gtk4::Box,
    cols_box: gtk4::Box,
    hscroll: gtk4::ScrolledWindow,
    cols: Vec<Col>,
    preview: Option<gtk4::Widget>,
    flat: Option<Flat>,
    history: Vec<gio::File>,
    pos: usize,
    chain: VecDeque<gio::File>,
    restoring: Rc<Cell<bool>>,
    gen: u32,
}
type B = Rc<RefCell<Browser>>;

thread_local! {
    static SHELL: RefCell<Option<S>> = const { RefCell::new(None) };
    /// Carpeta o archivo recién creado: al aparecer en la lista se selecciona y se deja su nombre en edición.
    static PENDING: RefCell<Option<gio::File>> = const { RefCell::new(None) };
}

/// Si hay un elemento recién creado entre `items`, lo selecciona (con `select`) y abre el campo de nombre.
fn take_pending(b: &B, items: &Rc<RefCell<Vec<Item>>>, select: impl Fn(usize)) {
    let Some(p) = PENDING.with(|p| p.borrow().clone()) else { return };
    let pos = items.borrow().iter().position(|i| i.file.equal(&p));
    let Some(pos) = pos else { return };
    PENDING.with(|p| *p.borrow_mut() = None);
    let restoring = b.borrow().restoring.clone();
    restoring.set(true);
    select(pos);
    restoring.set(false);
    let b = b.clone();
    glib::timeout_add_local_once(std::time::Duration::from_millis(80), move || {
        let shell = b.borrow().shell.clone();
        let name = p.basename().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        rename_inline(&b, &shell, &p, name);
    });
}

fn home() -> gio::File {
    gio::File::for_path(glib::home_dir())
}

// ---------------------------------------------------------------- tema (colores con nombre de ~/.config/gtk-4.0/gtk.css, que escribe Ajustes → Apariencia)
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
    let (win, fg, view, side, head, line, acc, on, dim) = (
        g("window_bg_color", "#102019"), g("window_fg_color", "#EFF0F1"), g("view_bg_color", "#16251f"), g("sidebar_bg_color", "#142620"), g("headerbar_bg_color", "#13231c"),
        g("borders", "#2b4a3d"), g("accent_bg_color", "#2A9D8F"), g("accent_fg_color", "#0F1A15"), g("insensitive_fg_color", "#8fa39a"),
    );
    format!(
        "window.owee-files {{ background: {win}; color: {fg}; }}
.owee-files list, .owee-files row {{ color: {fg}; background: transparent; }}
.owee-files headerbar {{ background: {head}; color: {fg}; box-shadow: none; border-bottom: 1px solid {line}; }}
.owee-files headerbar button {{ color: {fg}; background: transparent; border: none; box-shadow: none; border-radius: 8px; }}
.owee-files headerbar button:hover, .owee-files headerbar button:checked {{ background: alpha({acc}, 0.30); }}
.owee-files .side {{ background: {side}; border-right: 1px solid {line}; padding: 8px 6px; }}
.owee-files .side row {{ border-radius: 8px; padding: 6px 8px; margin: 1px 0; background: transparent; }}
.owee-files .side row:hover {{ background: alpha({acc}, 0.18); }}
.owee-files .side .head {{ color: {dim}; font-size: 0.8em; font-weight: bold; padding: 10px 8px 4px; }}
.owee-files .side button.conn {{ background: transparent; color: {fg}; border: none; box-shadow: none; border-radius: 8px; padding: 6px 8px; }}
.owee-files .side button.conn:hover {{ background: alpha({acc}, 0.18); }}
.owee-files .col {{ background: {view}; border-right: 1px solid {line}; }}
.owee-files .col list {{ background: transparent; }}
.owee-files .col row {{ padding: 5px 8px; border-radius: 6px; margin: 1px 4px; background: transparent; }}
.owee-files .col row:hover {{ background: alpha({acc}, 0.15); }}
.owee-files .col row:selected {{ background: {acc}; color: {on}; }}
.owee-files .col row:selected image, .owee-files .col row:selected label {{ color: {on}; }}
.owee-files flowboxchild {{ border-radius: 10px; padding: 8px 4px; }}
.owee-files flowboxchild:hover {{ background: alpha({acc}, 0.15); }}
.owee-files flowboxchild:selected {{ background: {acc}; color: {on}; }}
.owee-files flowboxchild:selected label {{ color: {on}; }}
.owee-files .col.drop {{ box-shadow: inset 0 0 0 2px {acc}; }}
.owee-files .thumb {{ border-radius: 6px; box-shadow: 0 1px 4px rgba(0,0,0,0.35); }}
.owee-files .thumb-play {{ background: rgba(0,0,0,0.55); color: #fff; border-radius: 999px; min-width: 26px; min-height: 26px; font-size: 12px; }}
.owee-files .shared-badge {{ background: {acc}; color: {on}; border-radius: 9px; min-width: 18px; min-height: 18px; font-size: 11px; font-weight: bold; }}
.owee-files .footer {{ background: {side}; border-top: 1px solid {line}; padding: 4px 12px; }}
.owee-files .footer button {{ background: transparent; color: {fg}; border: none; box-shadow: none; min-height: 24px; min-width: 24px; padding: 0; }}
.owee-files .pane {{ border-top: 2px solid transparent; }}
.owee-files .pane.active {{ border-top-color: {acc}; }}
.owee-files .pane-sep {{ background: {acc}; min-width: 3px; }}
.owee-files .preview {{ background: {view}; padding: 24px; }}
.owee-files .preview .name, .owee-files .name {{ font-weight: bold; }}
.owee-files .dim {{ color: {dim}; }}
.owee-files image.fc-azul {{ filter: none; }}
.owee-files image.fc-verde {{ filter: hue-rotate(-95deg) saturate(1.1); }}
.owee-files image.fc-amarillo {{ filter: hue-rotate(-160deg) saturate(1.3) brightness(1.1); }}
.owee-files image.fc-naranja {{ filter: hue-rotate(170deg) saturate(1.3); }}
.owee-files image.fc-rojo {{ filter: hue-rotate(150deg) saturate(1.2); }}
.owee-files image.fc-violeta {{ filter: hue-rotate(60deg); }}
.owee-files image.fc-rosa {{ filter: hue-rotate(115deg) saturate(1.1) brightness(1.1); }}
.owee-files image.fc-gris {{ filter: grayscale(1); }}
.owee-files label.badge {{ font-size: 9px; margin-top: 3px; }}
.owee-files button.swatch {{ min-width: 22px; min-height: 22px; padding: 0; border-radius: 11px; border: 2px solid transparent; box-shadow: none; }}
.owee-files button.swatch:hover {{ border-color: {fg}; }}
.owee-files button.emo {{ padding: 5px; margin: 2px; font-size: 16px; background: alpha({acc}, 0.85); border: none; box-shadow: none; border-radius: 50%; }}
.owee-files button.emo:hover {{ background: {acc}; }}
.owee-files .open, .owee-files button.go {{ background: {acc}; color: {on}; border-radius: 8px; padding: 6px 18px; border: none; box-shadow: none; }}
.owee-files popover contents {{ background: {side}; color: {fg}; border-radius: 10px; }}
.owee-files entry {{ background: {view}; color: {fg}; border: 1px solid {line}; border-radius: 8px; padding: 6px 10px; }}
window.owee-conn {{ background: {win}; color: {fg}; }}
window.owee-conn entry {{ background: {view}; color: {fg}; border: 1px solid {line}; border-radius: 8px; padding: 8px 10px; }}
window.owee-conn button {{ border-radius: 8px; box-shadow: none; }}
window.owee-conn button.go {{ background: {acc}; color: {on}; border: none; padding: 6px 18px; }}
window.owee-conn .dim {{ color: {dim}; }}"
    )
}

fn luminance(hex: &str) -> f32 {
    let h = hex.trim_start_matches('#');
    if h.len() < 6 {
        return 0.0;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f32;
    (0.299 * p(0) + 0.587 * p(2) + 0.114 * p(4)) / 255.0
}

/// ¿Un clic abre carpetas y archivos? Lo elige Ajustes → Ratón y touchpad (~/.config/owee/files.json); por defecto no: un clic selecciona y el doble clic abre.
fn single_click() -> bool {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| glib::home_dir().join(".config"));
    std::fs::read_to_string(base.join("owee").join("files.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|j| j.get("open").and_then(|v| v.as_str().map(|s| s == "single"))).unwrap_or(false)
}

fn load_theme(css: &gtk4::CssProvider) {
    // el tema de iconos sigue al tema de colores: iconos claros sobre fondo oscuro y oscuros sobre fondo claro
    let text = std::fs::read_to_string(gtk_css_path()).unwrap_or_default();
    let win = text.lines().find_map(|l| l.trim().strip_prefix("@define-color window_bg_color ").map(|v| v.trim_end_matches(';').trim().to_string())).unwrap_or_else(|| "#102019".into());
    if let Some(st) = gtk4::Settings::default() {
        st.set_gtk_icon_theme_name(Some(if luminance(&win) > 0.5 { "Owee-Light" } else { "Owee" }));
        st.set_gtk_application_prefer_dark_theme(luminance(&win) <= 0.5);
    }
    let mut c = theme_css();
    for (n, col) in COLORS {
        c.push_str(&format!("\n.owee-files button.sw-{n} {{ background: {col}; }}"));
    }
    css.load_from_data(&c);
}

// ---------------------------------------------------------------- utilidades
const COLORS: [(&str, &str); 8] = [("azul", "#4a90d9"), ("verde", "#3daa6a"), ("amarillo", "#e0b82e"), ("naranja", "#e8873a"), ("rojo", "#d9534f"), ("violeta", "#8e63c9"), ("rosa", "#d96aa7"), ("gris", "#8a949b")];
const EMOJIS: [&str; 24] = ["⭐", "❤️", "🏠", "💼", "📄", "🎵", "🖼️", "🎬", "📚", "🎓", "🛠️", "💻", "🚀", "🎮", "🌐", "🔒", "☁️", "📦", "🧾", "🏆", "🔥", "🎨", "🌱", "🗂️"];

/// Insignia dibujada (tema de iconos) que corresponde a cada emoji guardado, en el mismo orden que EMOJIS.
const BADGE_NAMES: [&str; 24] = ["star", "heart", "home", "work", "doc", "music", "pictures", "video", "books", "school", "tools", "laptop", "rocket", "game", "globe", "lock", "cloud", "box", "receipt", "trophy", "flame", "palette", "sprout", "folder"];

fn badge_icon(emoji: &str) -> Option<String> {
    let i = EMOJIS.iter().position(|e| *e == emoji)?;
    let n = format!("owee-badge-{}", BADGE_NAMES[i]);
    gtk4::IconTheme::for_display(&gdk::Display::default()?).has_icon(&n).then_some(n)
}

/// Nombre del icono de carpeta de color en el tema Papirus (carpetas azul, verde, amarilla…) para un color guardado en español.
fn folder_color_icon(color: &str) -> Option<String> {
    let en = match color {
        "azul" => "blue",
        "verde" => "green",
        "amarillo" => "yellow",
        "naranja" => "orange",
        "rojo" => "red",
        "violeta" => "violet",
        "rosa" => "pink",
        "gris" => "grey",
        _ => return None,
    };
    Some(format!("folder-{en}"))
}

type SharedSet = Rc<std::collections::HashSet<std::path::PathBuf>>;
thread_local! { static SHARED_CACHE: RefCell<Option<(std::time::Instant, SharedSet)>> = const { RefCell::new(None) }; }
fn shared_invalidate() { SHARED_CACHE.with(|c| *c.borrow_mut() = None); }

/// Miniaturas de imágenes y vídeos: se generan con ffmpeg (un fotograma reducido) y se guardan en ~/.cache/owee/thumbs.
fn thumb_video(it: &Item) -> Option<bool> {
    if it.dir { return None; }
    let ct = it.info.content_type()?;
    let ct = ct.as_str();
    if ct.starts_with("video/") { Some(true) }
    else if ct.starts_with("image/") && ct != "image/svg+xml" && it.info.size() < 60_000_000 { Some(false) }
    else { None }
}

fn make_thumb(src: std::path::PathBuf, mtime: u64, size: i64, video: bool) -> Option<std::path::PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (src.to_string_lossy().to_string(), mtime, size).hash(&mut h);
    let dir = glib::user_cache_dir().join("owee").join("thumbs");
    let _ = std::fs::create_dir_all(&dir);
    let out = dir.join(format!("{:016x}.png", h.finish()));
    if out.exists() { return Some(out); }
    let run = |ss: bool| {
        let mut c = std::process::Command::new("ffmpeg");
        c.args(["-y", "-loglevel", "error"]);
        if ss { c.args(["-ss", "1"]); }
        c.arg("-i").arg(&src).args(["-frames:v", "1", "-vf", "scale=256:256:force_original_aspect_ratio=decrease"]).arg(&out);
        c.stdin(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false) && out.exists()
    };
    let ok = if video { run(true) || run(false) } else { run(false) };
    ok.then_some(out)
}

/// Rutas de las carpetas que este equipo comparte por Samba (`net usershare info`); se guarda un segundo para no lanzar la orden por cada icono.
fn shared_paths() -> Rc<std::collections::HashSet<std::path::PathBuf>> {
    SHARED_CACHE.with(|c| {
        if let Some((t, v)) = &*c.borrow() { if t.elapsed().as_millis() < 1500 { return v.clone(); } }
        let mut set = std::collections::HashSet::new();
        if let Ok(o) = std::process::Command::new("net").args(["usershare", "info"]).output() {
            for l in String::from_utf8_lossy(&o.stdout).lines() {
                if let Some(p) = l.trim().strip_prefix("path=") { set.insert(std::path::PathBuf::from(p)); }
            }
        }
        let v = Rc::new(set);
        *c.borrow_mut() = Some((std::time::Instant::now(), v.clone()));
        v
    })
}

/// Icono de carpeta; si la carpeta se comparte en la red, lleva una insignia en la esquina.
fn folder_icon(item: &Item, px: i32) -> gtk4::Widget {
    let base = folder_icon_base(item, px);
    if !item.dir { return base; }
    let Some(path) = item.file.path() else { return base };
    if !shared_paths().contains(&path) { return base; }
    let ov = gtk4::Overlay::new();
    ov.set_child(Some(&base));
    let theme = gtk4::IconTheme::for_display(&gdk::Display::default().unwrap());
    let name = ["emblem-shared", "folder-publicshare", "network-workgroup", "network-server"].into_iter().find(|n| theme.has_icon(n));
    let badge: gtk4::Widget = match name {
        Some(n) => { let i = gtk4::Image::from_icon_name(n); i.set_pixel_size((px as f32 * 0.4) as i32); i.upcast() }
        None => { let l = gtk4::Label::new(Some("⇄")); l.add_css_class("shared-badge"); l.upcast() }
    };
    badge.set_halign(Align::End);
    badge.set_valign(Align::End);
    badge.set_can_target(false);
    badge.set_tooltip_text(Some(&tr("Compartida en la red")));
    ov.add_overlay(&badge);
    ov.upcast()
}

fn folder_icon_base(item: &Item, px: i32) -> gtk4::Widget {
    let color = item.info.attribute_string("metadata::owee-color").map(|s| s.to_string()).unwrap_or_default();
    // con color, el icono de carpeta de ese color del tema (Papirus); si el tema no lo trae, se tiñe el icono normal
    let colored = item.dir.then(|| folder_color_icon(&color)).flatten().filter(|n| gtk4::IconTheme::for_display(&gdk::Display::default().unwrap()).has_icon(n));
    let icon = match &colored {
        Some(n) => gtk4::Image::from_icon_name(n),
        None => item.info.icon().map(|i| gtk4::Image::from_gicon(&i)).unwrap_or_else(|| gtk4::Image::from_icon_name("text-x-generic")),
    };
    icon.set_pixel_size(px);
    if !item.dir {
        return icon.upcast();
    }
    let emoji = item.info.attribute_string("metadata::owee-icon").map(|s| s.to_string()).unwrap_or_default();
    if !color.is_empty() && colored.is_none() {
        icon.add_css_class(&format!("fc-{color}"));
    }
    if emoji.is_empty() {
        return icon.upcast();
    }
    let ov = gtk4::Overlay::new();
    ov.set_child(Some(&icon));
    if let Some(n) = badge_icon(&emoji) {
        let b = gtk4::Image::from_icon_name(&n);
        b.set_pixel_size((px as f32 * 0.36) as i32);
        b.set_halign(Align::Center);
        b.set_valign(Align::Center);
        b.set_margin_top((px as f32 * 0.22) as i32);
        b.set_can_target(false);
        ov.add_overlay(&b);
        return ov.upcast();
    }
    let l = gtk4::Label::new(None);
    l.set_markup(&format!("<span size=\"{}\">{}</span>", (px as f32 * 0.42 * 1024.0) as i32, glib::markup_escape_text(&emoji)));
    l.add_css_class("badge");
    l.set_halign(Align::Center);
    l.set_valign(Align::Center);
    l.set_can_target(false);
    ov.add_overlay(&l);
    ov.upcast()
}

fn make_row(item: &Item, px: i32) -> gtk4::ListBoxRow {
    let row = gtk4::ListBoxRow::new();
    let bx = gtk4::Box::new(Orientation::Horizontal, 8);
    bx.append(&folder_icon(item, px));
    let l = gtk4::Label::new(Some(&item.info.display_name()));
    l.set_halign(Align::Start);
    l.set_hexpand(true);
    l.set_xalign(0.0);
    l.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    bx.append(&l);
    if item.dir {
        let c = gtk4::Image::from_icon_name("go-next-symbolic");
        c.add_css_class("dim");
        bx.append(&c);
    }
    row.set_child(Some(&bx));
    row
}

fn sort_items(v: &mut [Item]) {
    v.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.info.display_name().to_lowercase().cmp(&b.info.display_name().to_lowercase())));
}

fn ctrl_down() -> bool {
    gdk::Display::default().and_then(|d| d.default_seat()).and_then(|s| s.keyboard()).map(|k| k.modifier_state().contains(gdk::ModifierType::CONTROL_MASK)).unwrap_or(false)
}

fn open_file(f: &gio::File) {
    let _ = gio::AppInfo::launch_default_for_uri(&f.uri(), None::<&gio::AppLaunchContext>);
}

fn is_remote(f: &gio::File) -> bool {
    f.uri_scheme().map(|s| s != "file").unwrap_or(false)
}

fn copy_tree(src: &gio::File, dest: &gio::File, copy: bool) -> Result<(), glib::Error> {
    // GIO copia o mueve archivos; para carpetas (copia recursiva) se recorre a mano
    let info = src.query_info("standard::type", gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS, None::<&gio::Cancellable>)?;
    if copy && info.file_type() == gio::FileType::Directory {
        dest.make_directory_with_parents(None::<&gio::Cancellable>).ok();
        let en = src.enumerate_children("standard::name,standard::type", gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS, None::<&gio::Cancellable>)?;
        for i in en.flatten() {
            copy_tree(&src.child(i.name()), &dest.child(i.name()), true)?;
        }
        Ok(())
    } else if copy {
        src.copy(dest, gio::FileCopyFlags::NONE, None::<&gio::Cancellable>, None)
    } else {
        match src.move_(dest, gio::FileCopyFlags::NONE, None::<&gio::Cancellable>, None) {
            Ok(()) => Ok(()),
            Err(e) if e.matches(gio::IOErrorEnum::WouldRecurse) => {
                copy_tree(src, dest, true)?;
                src.delete(None::<&gio::Cancellable>)
            }
            Err(e) => Err(e),
        }
    }
}

fn move_into(shell: &S, files: Vec<gio::File>, dest_dir: &gio::File, copy: bool) {
    for f in files {
        let Some(name) = f.basename() else { continue };
        let dest = dest_dir.child(name);
        if dest.equal(&f) {
            continue;
        }
        if let Err(e) = copy_tree(&f, &dest, copy) {
            eprintln!("owee-files: {e}");
        }
    }
    refresh_all(shell);
}

// ---------------------------------------------------------------- paneles y columnas
fn pane_index(shell: &S, b: &B) -> Option<usize> {
    shell.panes.borrow().iter().position(|p| Rc::ptr_eq(p, b))
}

fn active_pane(shell: &S) -> B {
    let p = shell.panes.borrow();
    p[shell.active.get().min(p.len() - 1)].clone()
}

fn is_active(b: &B) -> bool {
    let shell = b.borrow().shell.clone();
    pane_index(&shell, b) == Some(shell.active.get())
}

fn deepest_dir(b: &B) -> gio::File {
    let bb = b.borrow();
    if let Some(f) = &bb.flat {
        return f.dir.clone();
    }
    bb.cols.last().map(|c| c.dir.clone()).unwrap_or_else(home)
}

/// Pone el título, la ruta y los botones de historial según el panel activo.
fn sync_header(shell: &S) {
    let b = active_pane(shell);
    let dir = deepest_dir(&b);
    if is_apps(&dir) {
        shell.title.set_text(&tr("Aplicaciones"));
        shell.path_label.set_text("");
    } else {
        let name = dir.basename().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "/".into());
        let is_root = dir.path().map(|p| p == std::path::Path::new("/")).unwrap_or(false);
        shell.title.set_text(&if dir.equal(&home()) { tr("Carpeta personal") } else if is_root { tr("Equipo") } else { name });
        shell.path_label.set_text(&dir.parse_name());
    }
    let bb = b.borrow();
    shell.back.set_sensitive(bb.pos > 0);
    shell.fwd.set_sensitive(bb.pos + 1 < bb.history.len());
}

fn set_active(shell: &S, idx: usize) {
    if idx >= shell.panes.borrow().len() {
        return;
    }
    shell.active.set(idx);
    for (i, p) in shell.panes.borrow().iter().enumerate() {
        let w = p.borrow().widget.clone();
        if i == idx { w.add_css_class("active") } else { w.remove_css_class("active") }
    }
    sync_header(shell);
}

fn activate_pane(b: &B) {
    let shell = b.borrow().shell.clone();
    if let Some(i) = pane_index(&shell, b) {
        if shell.active.get() != i {
            set_active(&shell, i);
        }
    }
}

fn new_pane(shell: &S) -> B {
    let cols_box = gtk4::Box::new(Orientation::Horizontal, 0);
    let hscroll = gtk4::ScrolledWindow::builder().child(&cols_box).vscrollbar_policy(gtk4::PolicyType::Never).hexpand(true).vexpand(true).build();
    let widget = gtk4::Box::new(Orientation::Vertical, 0);
    widget.add_css_class("pane");
    widget.set_hexpand(true);
    widget.append(&hscroll);
    let b: B = Rc::new(RefCell::new(Browser {
        shell: shell.clone(), widget: widget.clone(), cols_box, hscroll, cols: vec![], preview: None, flat: None, history: vec![], pos: 0, chain: VecDeque::new(), restoring: Rc::new(Cell::new(false)), gen: 0,
    }));
    // un clic en cualquier parte del panel lo hace el activo
    let g = gtk4::GestureClick::new();
    g.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let bw = b.clone();
    g.connect_pressed(move |_, _, _, _| activate_pane(&bw));
    widget.add_controller(g);
    b
}

fn add_column(b: &B, dir: gio::File) {
    let list = gtk4::ListBox::new();
    list.set_selection_mode(gtk4::SelectionMode::Single);
    list.set_activate_on_single_click(false);
    let scroll = gtk4::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk4::PolicyType::Never).min_content_width(COL_W).vexpand(true).build();
    scroll.add_css_class("col");
    scroll.set_size_request(COL_W, -1);
    let items: Rc<RefCell<Vec<Item>>> = Default::default();
    let idx = {
        let mut bb = b.borrow_mut();
        bb.cols.push(Col { dir: dir.clone(), scroll: scroll.clone(), list: list.clone(), items: items.clone() });
        bb.cols_box.append(&scroll);
        bb.cols.len() - 1
    };
    {
        let b = b.clone();
        let items = items.clone();
        list.connect_row_selected(move |_, row| {
            let Some(row) = row else { return };
            let Some(item) = items.borrow().get(row.index() as usize).cloned() else { return };
            on_select(&b, idx, item);
        });
    }
    {
        let items = items.clone();
        list.connect_row_activated(move |_, row| {
            if let Some(item) = items.borrow().get(row.index() as usize) {
                if !item.dir {
                    open_file(&item.file);
                }
            }
        });
    }
    // soltar archivos: en la carpeta sobre la que se suelta o, si no hay, en la carpeta de la columna
    let dt = gtk4::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY | gdk::DragAction::MOVE);
    {
        let (list, items, dir, b) = (list.clone(), items.clone(), dir.clone(), b.clone());
        let s1 = scroll.clone();
        let s2 = scroll.clone();
        dt.connect_enter(move |_, _, _| {
            s1.add_css_class("drop");
            gdk::DragAction::MOVE
        });
        dt.connect_leave(move |_| s2.remove_css_class("drop"));
        let s3 = scroll.clone();
        dt.connect_drop(move |_, v, _x, y| {
            s3.remove_css_class("drop");
            let Ok(fl) = v.get::<gdk::FileList>() else { return false };
            let target = list.row_at_y(y as i32).and_then(|r| items.borrow().get(r.index() as usize).cloned()).filter(|i| i.dir).map(|i| i.file).unwrap_or_else(|| dir.clone());
            let shell = b.borrow().shell.clone();
            move_into(&shell, fl.files(), &target, ctrl_down());
            true
        });
    }
    list.add_controller(dt);
    // clic derecho: menú
    {
        let b = b.clone();
        let items = items.clone();
        let g = gtk4::GestureClick::new();
        g.set_button(3);
        let list2 = list.clone();
        g.connect_pressed(move |g, _, x, y| {
            activate_pane(&b);
            let sel = list2.row_at_y(y as i32).and_then(|r| {
                list2.select_row(Some(&r));
                items.borrow().get(r.index() as usize).cloned()
            });
            context_menu(&b, list2.upcast_ref(), sel, x, y);
            g.set_state(gtk4::EventSequenceState::Claimed);
        });
        list.add_controller(g);
    }
    // llenado asíncrono
    let gen = b.borrow().gen;
    let b2 = b.clone();
    glib::spawn_future_local(async move {
        let hidden = b2.borrow().shell.hidden.get();
        let all = match read_items(&dir, hidden).await {
            Ok(v) => v,
            Err(e) => {
                let l = gtk4::Label::new(Some(&e.to_string()));
                l.add_css_class("dim");
                l.set_wrap(true);
                list.set_placeholder(Some(&l));
                Vec::new()
            }
        };
        if b2.borrow().gen != gen {
            return; // la vista se rehizo mientras se leía
        }
        if all.is_empty() {
            let l = gtk4::Label::new(Some(&tr("vacío")));
            l.add_css_class("dim");
            list.set_placeholder(Some(&l));
        }
        for it in &all {
            let row = make_row(it, col_icon_px(&b2));
            attach_drag(&row, it);
            list.append(&row);
        }
        if is_active(&b2) {
            b2.borrow().shell.status.set_text(&tr_args("{0} elementos", &[&all.len().to_string()]));
        }
        *items.borrow_mut() = all;
        // si hay una ruta pendiente (volver a una carpeta), se selecciona su siguiente tramo
        let next = {
            let bb = b2.borrow();
            bb.chain.front().filter(|f| f.parent().map(|p| p.equal(&dir)).unwrap_or(false)).cloned()
        };
        if let Some(n) = next {
            let pos = items.borrow().iter().position(|i| i.file.equal(&n));
            if let Some(p) = pos {
                let restoring = b2.borrow().restoring.clone();
                b2.borrow_mut().chain.pop_front();
                restoring.set(true);
                if let Some(r) = list.row_at_index(p as i32) {
                    list.select_row(Some(&r));
                }
                restoring.set(false);
            }
        }
        {
            let l = list.clone();
            take_pending(&b2, &items, move |p| {
                if let Some(r) = l.row_at_index(p as i32) { l.select_row(Some(&r)); }
            });
        }
        scroll_to_end(&b2);
        if is_active(&b2) {
            sync_header(&b2.borrow().shell.clone());
        }
    });
}

/// Lee una carpeta: sin ocultos (salvo que se pidan), ordenada (carpetas primero) y, para un usuario normal, sin las carpetas del sistema en «/».
/// Nombre de la vista de red (equipos de la red local que comparten carpetas).
fn is_network(f: &gio::File) -> bool {
    f.uri().starts_with("network://")
}

fn net_item(file: gio::File, name: &str, icon: &str) -> Item {
    let info = gio::FileInfo::new();
    info.set_name(name);
    info.set_display_name(name);
    info.set_file_type(gio::FileType::Directory);
    info.set_content_type("inode/directory");
    info.set_icon(&gio::ThemedIcon::new(icon));
    Item { file, dir: true, info }
}

/// Carpetas que este equipo comparte y equipos de la red local con SMB abierto (puerto 445), buscados con nmap en las subredes locales.
fn scan_network() -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    let Ok(out) = std::process::Command::new("ip").args(["-4", "-o", "addr", "show", "scope", "global"]).output() else { return found };
    let mut nets: Vec<String> = Vec::new();
    for l in String::from_utf8_lossy(&out.stdout).lines() {
        if let Some(cidr) = l.split_whitespace().skip_while(|w| *w != "inet").nth(1) {
            if let Some((ip, pre)) = cidr.split_once('/') {
                let pre: u32 = pre.parse().unwrap_or(24);
                // se limita a 256 direcciones para que el rastreo sea corto
                let o: Vec<&str> = ip.split('.').collect();
                if o.len() == 4 { nets.push(if pre >= 24 { format!("{}/{}", ip, pre) } else { format!("{}.{}.{}.0/24", o[0], o[1], o[2]) }); }
            }
        }
    }
    for n in nets {
        let Ok(o) = std::process::Command::new("nmap").args(["-p", "445", "--open", "-T4", "--host-timeout", "4s", "-oG", "-", &n]).output() else { continue };
        for l in String::from_utf8_lossy(&o.stdout).lines() {
            if let Some(rest) = l.strip_prefix("Host: ") {
                let mut it = rest.split_whitespace();
                let ip = it.next().unwrap_or("").to_string();
                let name = it.next().unwrap_or("").trim_matches(|c| c == '(' || c == ')').to_string();
                if l.contains("445/open") && !ip.is_empty() { found.push((ip, name)); }
            }
        }
    }
    found
}

async fn read_network() -> Vec<Item> {
    let mut all = Vec::new();
    // carpetas compartidas desde este mismo equipo
    for p in shared_paths().iter() {
        let n = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        all.push(net_item(gio::File::for_path(p), &format!("{} · {}", n, tr("compartida desde este equipo")), "folder-publicshare"));
    }
    let hosts = gio::spawn_blocking(scan_network).await.unwrap_or_default();
    for (ip, name) in hosts {
        let label = if name.is_empty() { ip.clone() } else { format!("{name} ({ip})") };
        all.push(net_item(gio::File::for_uri(&format!("smb://{ip}/")), &label, "network-server"));
    }
    all
}

async fn read_items(dir: &gio::File, hidden: bool) -> Result<Vec<Item>, glib::Error> {
    if is_network(dir) {
        return Ok(read_network().await);
    }
    let en = match dir.enumerate_children_future(ATTRS, gio::FileQueryInfoFlags::NONE, glib::Priority::DEFAULT).await {
        Ok(e) => e,
        // un servidor (SMB, SFTP…) aún sin conectar: se conecta (pide usuario y contraseña si hace falta) y se vuelve a intentar
        Err(e) if e.matches(gio::IOErrorEnum::NotMounted) => {
            let win = SHELL.with(|s| s.borrow().as_ref().map(|s| s.win.clone()));
            let op = gtk4::MountOperation::new(win.as_ref());
            dir.mount_enclosing_volume_future(gio::MountMountFlags::NONE, Some(&op)).await?;
            dir.enumerate_children_future(ATTRS, gio::FileQueryInfoFlags::NONE, glib::Priority::DEFAULT).await?
        }
        Err(e) => return Err(e),
    };
    let mut all: Vec<Item> = Vec::new();
    loop {
        match en.next_files_future(300, glib::Priority::DEFAULT).await {
            Ok(v) if !v.is_empty() => {
                for info in v {
                    if info.is_hidden() && !hidden {
                        continue;
                    }
                    let dirflag = info.file_type() == gio::FileType::Directory;
                    all.push(Item { file: dir.child(info.name()), dir: dirflag, info });
                }
            }
            _ => break,
        }
    }
    // «Equipo» a la manera de un Mac: a un usuario normal no se le enseñan las carpetas del sistema (bin, etc, usr, var…) sino una raíz ordenada: Aplicaciones, Usuarios, Sistema y Volúmenes
    if dir.path().map(|p| p == std::path::Path::new("/")).unwrap_or(false) && glib::user_name().to_string_lossy() != "root" {
        return Ok(mac_root());
    }
    sort_items(&mut all);
    Ok(all)
}

/// Tamaño de los iconos en la vista de columnas y en la lista (el zoom del pie: 64 px = tamaño normal).
fn col_icon_px(b: &B) -> i32 {
    let z = b.borrow().shell.zoom.get();
    (z / 3).clamp(16, 40)
}

/// «Aplicaciones»: carpeta virtual (como /Applications de macOS) con todas las aplicaciones instaladas, del sistema y de Flatpak, como iconos. Se lanzan con doble clic.
fn apps_location() -> gio::File {
    gio::File::for_uri("owee-apps:///")
}

fn is_apps(f: &gio::File) -> bool {
    f.uri_scheme().map(|s| s == "owee-apps").unwrap_or(false)
}

fn add_apps(b: &B, dir: gio::File) {
    let shell = b.borrow().shell.clone();
    let zoom = shell.zoom.get();
    let flow = gtk4::FlowBox::new();
    flow.set_selection_mode(gtk4::SelectionMode::Single);
    flow.set_activate_on_single_click(false);
    flow.set_valign(Align::Start);
    flow.set_homogeneous(true);
    flow.set_max_children_per_line(60);
    flow.set_column_spacing(6);
    flow.set_row_spacing(6);
    flow.set_margin_top(6);
    flow.set_margin_bottom(10);
    flow.set_margin_start(10);
    flow.set_margin_end(10);
    let search = gtk4::SearchEntry::new();
    search.set_placeholder_text(Some(&tr("Buscar")));
    search.set_margin_top(10);
    search.set_margin_start(14);
    search.set_margin_end(14);
    search.set_max_width_chars(40);
    search.set_halign(Align::Start);
    let content = gtk4::Box::new(Orientation::Vertical, 0);
    content.append(&search);
    let sc_inner = gtk4::ScrolledWindow::builder().child(&flow).hexpand(true).vexpand(true).hscrollbar_policy(gtk4::PolicyType::Never).build();
    content.append(&sc_inner);
    let scroll = gtk4::ScrolledWindow::builder().child(&content).hexpand(true).vexpand(true).hscrollbar_policy(gtk4::PolicyType::Never).vscrollbar_policy(gtk4::PolicyType::Never).build();
    scroll.add_css_class("col");
    let mut apps: Vec<gio::AppInfo> = gio::AppInfo::all().into_iter().filter(|a| a.should_show()).collect();
    apps.sort_by_key(|a| a.name().to_lowercase());
    let names: Vec<String> = apps.iter().map(|a| a.name().to_lowercase()).collect();
    for a in &apps {
        let tile = gtk4::Box::new(Orientation::Vertical, 4);
        tile.set_halign(Align::Center);
        tile.set_size_request(zoom + 28, -1);
        let img = a.icon().map(|i| gtk4::Image::from_gicon(&i)).unwrap_or_else(|| gtk4::Image::from_icon_name("application-x-executable"));
        img.set_pixel_size(zoom);
        tile.append(&img);
        let l = gtk4::Label::new(Some(&a.name()));
        l.set_wrap(true);
        l.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
        l.set_lines(2);
        l.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        l.set_max_width_chars(((zoom + 20) / 8).max(8));
        l.set_justify(gtk4::Justification::Center);
        tile.append(&l);
        let child = gtk4::FlowBoxChild::new();
        child.set_child(Some(&tile));
        flow.insert(&child, -1);
    }
    {
        let apps = apps.clone();
        flow.connect_child_activated(move |_, c| {
            if let Some(a) = apps.get(c.index() as usize) {
                let _ = a.launch(&[], None::<&gio::AppLaunchContext>);
            }
        });
    }
    {
        let (flow2, names) = (flow.clone(), names.clone());
        flow.set_filter_func(move |c| {
            let q = search.text().to_lowercase();
            let _ = &flow2;
            q.is_empty() || names.get(c.index() as usize).map(|n| n.contains(q.as_str())).unwrap_or(true)
        });
    }
    // el buscador vuelve a filtrar al escribir
    let first = content.first_child().and_then(|w| w.downcast::<gtk4::SearchEntry>().ok());
    if let Some(se) = first {
        let f = flow.clone();
        se.connect_search_changed(move |_| f.invalidate_filter());
    }
    {
        let mut bb = b.borrow_mut();
        bb.flat = Some(Flat { dir, scroll: scroll.clone(), items: Default::default(), flow: Some(flow), list: None });
        bb.cols_box.append(&scroll);
    }
    shell.status.set_text(&tr_args("{0} elementos", &[&apps.len().to_string()]));
    if is_active(b) {
        sync_header(&shell);
    }
}

/// Elemento de una carpeta virtual: no existe como archivo, pero se comporta como una carpeta.
fn virtual_dir(name: &str, icon: &str, file: gio::File) -> Item {
    let info = gio::FileInfo::new();
    info.set_name(name);
    info.set_display_name(name);
    info.set_file_type(gio::FileType::Directory);
    info.set_content_type("inode/directory");
    info.set_icon(&gio::ThemedIcon::new(icon));
    Item { file, dir: true, info }
}

/// La raíz para un usuario normal, como el disco de un Mac: pocas carpetas con nombre claro en lugar de la estructura de Linux.
fn mac_root() -> Vec<Item> {
    let mut v = vec![virtual_dir(&tr("Aplicaciones"), "view-app-grid-symbolic", apps_location()), virtual_dir(&tr("Usuarios"), "system-users", gio::File::for_path("/home")), virtual_dir(&tr("Sistema"), "preferences-system", gio::File::for_path("/usr"))];
    let media = if std::path::Path::new("/run/media").exists() { "/run/media" } else { "/media" };
    if std::path::Path::new(media).exists() {
        v.push(virtual_dir(&tr("Volúmenes"), "drive-harddisk", gio::File::for_path(media)));
    }
    v
}

fn item_under(items: &Rc<RefCell<Vec<Item>>>, idx: i32) -> Option<Item> {
    items.borrow().get(idx.max(0) as usize).cloned()
}

/// Vista de una sola carpeta, en iconos grandes o en lista, con la misma barra de navegación, arrastre y menús que las columnas.
fn add_flat(b: &B, dir: gio::File) {
    let (shell, mode, zoom) = {
        let bb = b.borrow();
        (bb.shell.clone(), bb.shell.mode.get(), bb.shell.zoom.get())
    };
    let items: Rc<RefCell<Vec<Item>>> = Default::default();
    let flow = gtk4::FlowBox::new();
    let list = gtk4::ListBox::new();
    let scroll = gtk4::ScrolledWindow::builder().hexpand(true).vexpand(true).hscrollbar_policy(gtk4::PolicyType::Never).build();
    scroll.add_css_class("col");
    let target: gtk4::Widget = if mode == 0 {
        flow.set_selection_mode(gtk4::SelectionMode::Multiple);
        flow.set_activate_on_single_click(false);
        flow.set_valign(Align::Start);
        flow.set_homogeneous(true);
        flow.set_min_children_per_line(1);
        flow.set_max_children_per_line(60);
        flow.set_column_spacing(6);
        flow.set_row_spacing(6);
        flow.set_margin_top(10);
        flow.set_margin_bottom(10);
        flow.set_margin_start(10);
        flow.set_margin_end(10);
        scroll.set_child(Some(&flow));
        flow.clone().upcast()
    } else {
        list.set_selection_mode(gtk4::SelectionMode::Multiple);
        list.set_activate_on_single_click(false);
        scroll.set_child(Some(&list));
        list.clone().upcast()
    };
    {
        let mut bb = b.borrow_mut();
        bb.flat = Some(Flat { dir: dir.clone(), scroll: scroll.clone(), items: items.clone(), flow: if mode == 0 { Some(flow.clone()) } else { None }, list: if mode == 1 { Some(list.clone()) } else { None } });
        bb.cols_box.append(&scroll);
    }
    {
        let (b1, it1) = (b.clone(), items.clone());
        flow.connect_selected_children_changed(move |f| { let v: Vec<usize> = f.selected_children().iter().map(|c| c.index() as usize).collect(); set_sel_status(&b1, &it1, &v); });
        let (b2, it2) = (b.clone(), items.clone());
        list.connect_selected_rows_changed(move |l| { let v: Vec<usize> = l.selected_rows().iter().map(|c| c.index() as usize).collect(); set_sel_status(&b2, &it2, &v); });
    }
    // doble clic o Intro: una carpeta se abre en el mismo lugar; un archivo, con su aplicación
    let open_idx = {
        let (b, items) = (b.clone(), items.clone());
        move |idx: i32| {
            if let Some(it) = item_under(&items, idx) {
                if it.dir {
                    show_path(&b, &it.file, true);
                } else {
                    open_file(&it.file);
                }
            }
        }
    };
    // un solo clic abre (como Dolphin); con Ctrl o Mayús es selección múltiple. Tras abrir, se ignora otro clic durante medio segundo
    // para que el segundo clic de un doble clic no abra lo que haya bajo el puntero en la carpeta nueva.
    {
        thread_local! { static LAST_OPEN: Cell<Option<std::time::Instant>> = const { Cell::new(None) }; }
        let mk = |pick: Box<dyn Fn(f64, f64) -> Option<i32>>, o: Rc<dyn Fn(i32)>| {
            let g = gtk4::GestureClick::new();
            g.set_button(1);
            g.connect_released(move |g, n, x, y| {
                let st = g.current_event_state();
                // el clic en una ventanita (menú, campo de renombrar) también llega a su padre: solo cuenta el que ocurre en la ventana de la lista
                let mine = g.widget().and_then(|w| w.native()).and_then(|nt| nt.surface());
                if g.current_event().and_then(|e| e.surface()) != mine { return; }
                if !single_click() { return; }
                if n != 1 || st.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK) { return; }
                if LAST_OPEN.with(|l| l.get().map(|t| t.elapsed().as_millis() < 500).unwrap_or(false)) { return; }
                if let Some(i) = pick(x, y) {
                    LAST_OPEN.with(|l| l.set(Some(std::time::Instant::now())));
                    o(i);
                }
            });
            g
        };
        let o: Rc<dyn Fn(i32)> = Rc::new(open_idx.clone());
        let f2 = flow.clone();
        flow.add_controller(mk(Box::new(move |x, y| f2.child_at_pos(x as i32, y as i32).map(|c| c.index())), o.clone()));
        let l2 = list.clone();
        list.add_controller(mk(Box::new(move |_, y| l2.row_at_y(y as i32).map(|r| r.index())), o));
    }
    {
        let o = open_idx.clone();
        flow.connect_child_activated(move |_, c| o(c.index()));
        let o = open_idx.clone();
        list.connect_row_activated(move |_, r| o(r.index()));
    }
    // clic derecho
    {
        let (b, items, flow, list) = (b.clone(), items.clone(), flow.clone(), list.clone());
        let g = gtk4::GestureClick::new();
        g.set_button(3);
        let target2 = target.clone();
        let scroll2 = scroll.clone();
        g.connect_pressed(move |g, _, x, y| {
            activate_pane(&b);
            // el clic puede caer en el fondo vacío (fuera de los iconos): se pasa a las coordenadas de la lista
            let (x, y) = scroll2.translate_coordinates(&target2, x, y).unwrap_or((x, y));
            let idx = if mode == 0 { flow.child_at_pos(x as i32, y as i32).map(|c| c.index()) } else { list.row_at_y(y as i32).map(|r| r.index()) };
            let sel = idx.and_then(|i| {
                if mode == 0 {
                    if let Some(c) = flow.child_at_index(i) {
                        if !c.is_selected() {
                            flow.unselect_all();
                            flow.select_child(&c);
                        }
                    }
                } else if let Some(r) = list.row_at_index(i) {
                    if !r.is_selected() {
                        list.unselect_all();
                        list.select_row(Some(&r));
                    }
                }
                item_under(&items, i)
            });
            context_menu(&b, target2.upcast_ref(), sel, x, y);
            g.set_state(gtk4::EventSequenceState::Claimed);
        });
        scroll.add_controller(g);
    }
    // el teclado funciona nada más abrir la carpeta: flechas para moverse, Intro abre, F2 renombra, Supr elimina
    {
        let t = target.clone();
        glib::idle_add_local_once(move || { t.grab_focus(); });
    }
    // soltar sobre el fondo = en esta carpeta
    {
        let (b, dir) = (b.clone(), dir.clone());
        let dt = gtk4::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY | gdk::DragAction::MOVE);
        dt.connect_drop(move |_, v, _x, _y| {
            let Ok(fl) = v.get::<gdk::FileList>() else { return false };
            let shell = b.borrow().shell.clone();
            move_into(&shell, fl.files(), &dir, ctrl_down());
            true
        });
        scroll.add_controller(dt);
    }
    // tocar una zona vacía quita la selección y hace activo este panel
    {
        let b = b.clone();
        let g = gtk4::GestureClick::new();
        g.set_propagation_phase(gtk4::PropagationPhase::Capture);
        g.connect_pressed(move |_, _, _, _| activate_pane(&b));
        scroll.add_controller(g);
    }
    let gen = b.borrow().gen;
    let b2 = b.clone();
    glib::spawn_future_local(async move {
        let hidden = shell.hidden.get();
        let all = read_items(&dir, hidden).await.unwrap_or_default();
        if b2.borrow().gen != gen {
            return;
        }
        if all.is_empty() {
            let l = gtk4::Label::new(Some(&tr("vacío")));
            l.add_css_class("dim");
            l.set_margin_top(40);
            if mode == 0 {
                flow.insert(&l, -1);
            } else {
                list.set_placeholder(Some(&l));
            }
        }
        let mut thumbs: Vec<(Item, gtk4::Box, gtk4::Widget, bool)> = Vec::new();
        for it in &all {
            if mode == 0 {
                let tile = gtk4::Box::new(Orientation::Vertical, 4);
                tile.set_halign(Align::Center);
                tile.set_size_request(zoom + 28, -1);
                let ic = folder_icon(it, zoom);
                ic.set_halign(Align::Center);
                tile.append(&ic);
                if let Some(v) = thumb_video(it) { thumbs.push((it.clone(), tile.clone(), ic.clone(), v)); }
                let l = gtk4::Label::new(Some(&it.info.display_name()));
                l.set_wrap(true);
                l.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
                l.set_lines(2);
                l.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                l.set_max_width_chars(((zoom + 20) / 8).max(8));
                l.set_justify(gtk4::Justification::Center);
                tile.append(&l);
                let child = gtk4::FlowBoxChild::new();
                child.set_child(Some(&tile));
                attach_drag_child(&child, it, flow.clone(), items.clone());
                if it.dir {
                    attach_dir_drop(&child, &b2, it.file.clone());
                }
                flow.insert(&child, -1);
            } else {
                let row = make_list_row(it, (zoom / 3).clamp(16, 40));
                attach_drag(&row, it);
                if it.dir {
                    attach_dir_drop(&row, &b2, it.file.clone());
                }
                list.append(&row);
            }
        }
        shell.status.set_text(&tr_args("{0} elementos", &[&all.len().to_string()]));
        *items.borrow_mut() = all;
        scroll.set_vexpand(true);
        // miniaturas: de una en una, sin bloquear la ventana; el icono genérico se cambia por la imagen o el fotograma del vídeo
        if !thumbs.is_empty() {
            let b3 = b2.clone();
            glib::spawn_future_local(async move {
                for (it, tile, ic, video) in thumbs.into_iter().take(300) {
                    if b3.borrow().gen != gen { break; }
                    let Some(src) = it.file.path() else { continue };
                    let (mt, sz) = (it.info.attribute_uint64("time::modified"), it.info.size());
                    let Ok(Some(out)) = gio::spawn_blocking(move || make_thumb(src, mt, sz, video)).await else { continue };
                    if b3.borrow().gen != gen { break; }
                    let Ok(tex) = gdk::Texture::from_filename(&out) else { continue };
                    let pic = gtk4::Picture::for_paintable(&tex);
                    pic.set_can_shrink(true);
                    pic.set_size_request(zoom, zoom);
                    pic.set_halign(Align::Center);
                    pic.add_css_class("thumb");
                    let ov = gtk4::Overlay::new();
                    ov.set_child(Some(&pic));
                    ov.set_halign(Align::Center);
                    if video {
                        let l = gtk4::Label::new(Some("▶"));
                        l.add_css_class("thumb-play");
                        l.set_halign(Align::Center);
                        l.set_valign(Align::Center);
                        l.set_can_target(false);
                        ov.add_overlay(&l);
                    }
                    tile.remove(&ic);
                    tile.prepend(&ov);
                }
            });
        }
        {
            let (flow, list) = (flow.clone(), list.clone());
            take_pending(&b2, &items, move |p| {
                if mode == 0 {
                    if let Some(c) = flow.child_at_index(p as i32) { flow.unselect_all(); flow.select_child(&c); }
                } else if let Some(r) = list.row_at_index(p as i32) { list.unselect_all(); list.select_row(Some(&r)); }
            });
        }
        if is_active(&b2) {
            sync_header(&shell);
        }
    });
}

/// Fila de la vista de lista: icono, nombre, tamaño y fecha.
fn make_list_row(item: &Item, px: i32) -> gtk4::ListBoxRow {
    let row = gtk4::ListBoxRow::new();
    let bx = gtk4::Box::new(Orientation::Horizontal, 10);
    bx.append(&folder_icon(item, px));
    let l = gtk4::Label::new(Some(&item.info.display_name()));
    l.set_hexpand(true);
    l.set_xalign(0.0);
    l.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    bx.append(&l);
    let size = if item.dir { String::from("—") } else { glib::format_size(item.info.size() as u64).to_string() };
    let sl = gtk4::Label::new(Some(&size));
    sl.add_css_class("dim");
    sl.set_width_chars(10);
    sl.set_xalign(1.0);
    bx.append(&sl);
    let date = item.info.modification_date_time().and_then(|d| d.format("%x %H:%M").ok()).map(|s| s.to_string()).unwrap_or_default();
    let dl = gtk4::Label::new(Some(&date));
    dl.add_css_class("dim");
    dl.set_width_chars(17);
    dl.set_xalign(0.0);
    bx.append(&dl);
    row.set_child(Some(&bx));
    row
}

fn attach_drag_child(child: &gtk4::FlowBoxChild, item: &Item, flow: gtk4::FlowBox, items: Rc<RefCell<Vec<Item>>>) {
    let ds = gtk4::DragSource::new();
    ds.set_actions(gdk::DragAction::COPY | gdk::DragAction::MOVE);
    let (me, c2) = (item.file.clone(), child.clone());
    ds.connect_prepare(move |_, _, _| {
        // se arrastra todo lo seleccionado (o este solo si no lo estaba)
        let mut files: Vec<gio::File> = flow.selected_children().iter().filter_map(|c| item_under(&items, c.index()).map(|i| i.file)).collect();
        if !c2.is_selected() || files.is_empty() {
            files = vec![me.clone()];
        }
        let fl = gdk::FileList::from_array(&files);
        Some(gdk::ContentProvider::for_value(&fl.to_value()))
    });
    child.add_controller(ds);
}

fn attach_dir_drop(w: &impl IsA<gtk4::Widget>, b: &B, dir: gio::File) {
    let dt = gtk4::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY | gdk::DragAction::MOVE);
    let b = b.clone();
    dt.connect_drop(move |_, v, _x, _y| {
        let Ok(fl) = v.get::<gdk::FileList>() else { return false };
        let shell = b.borrow().shell.clone();
        move_into(&shell, fl.files(), &dir, ctrl_down());
        true
    });
    w.add_controller(dt);
}

fn attach_drag(row: &gtk4::ListBoxRow, item: &Item) {
    let ds = gtk4::DragSource::new();
    ds.set_actions(gdk::DragAction::COPY | gdk::DragAction::MOVE);
    let f = item.file.clone();
    ds.connect_prepare(move |_, _, _| {
        let fl = gdk::FileList::from_array(&[f.clone()]);
        Some(gdk::ContentProvider::for_value(&fl.to_value()))
    });
    row.add_controller(ds);
}

fn scroll_to_end(b: &B) {
    let hs = b.borrow().hscroll.clone();
    glib::timeout_add_local_once(std::time::Duration::from_millis(60), move || {
        let a = hs.hadjustment();
        a.set_value(a.upper() - a.page_size());
    });
}

fn truncate(b: &B, keep: usize) {
    let mut bb = b.borrow_mut();
    while bb.cols.len() > keep {
        if let Some(c) = bb.cols.pop() {
            bb.cols_box.remove(&c.scroll);
        }
    }
    if let Some(p) = bb.preview.take() {
        bb.cols_box.remove(&p);
    }
    if keep == 0 {
        if let Some(f) = bb.flat.take() {
            bb.cols_box.remove(&f.scroll);
        }
    }
}

/// Pie de la ventana: con una selección enseña el nombre completo y el peso; sin selección, cuántos elementos hay.
fn set_sel_status(b: &B, items: &Rc<RefCell<Vec<Item>>>, idxs: &[usize]) {
    let shell = b.borrow().shell.clone();
    if !is_active(b) { return; }
    let it = items.borrow();
    let one = |i: &Item| if i.dir { format!("{} · {}", i.info.display_name(), tr("carpeta")) } else { format!("{} · {}", i.info.display_name(), glib::format_size(i.info.size() as u64)) };
    let t = match idxs.len() {
        0 => tr_args("{0} elementos", &[&it.len().to_string()]),
        1 => it.get(idxs[0]).map(one).unwrap_or_default(),
        n => {
            let total: u64 = idxs.iter().filter_map(|i| it.get(*i)).filter(|i| !i.dir).map(|i| i.info.size() as u64).sum();
            format!("{} {} · {}", n, tr("seleccionados"), glib::format_size(total))
        }
    };
    shell.status.set_text(&t);
}

fn on_select(b: &B, idx: usize, item: Item) {
    if is_active(b) {
        let shell = b.borrow().shell.clone();
        let sz = if item.dir { tr("carpeta") } else { glib::format_size(item.info.size() as u64).to_string() };
        shell.status.set_text(&format!("{} · {}", item.info.display_name(), sz));
    }
    if is_apps(&item.file) {
        show_path(b, &item.file, true);
        return;
    }
    truncate(b, idx + 1);
    let restoring = b.borrow().restoring.get();
    if !restoring {
        activate_pane(b);
    }
    if item.dir {
        if !restoring {
            push_history(b, item.file.clone());
        }
        add_column(b, item.file.clone());
    } else {
        show_preview(b, &item);
    }
    if is_active(b) {
        let shell = b.borrow().shell.clone();
        sync_header(&shell);
    }
}

fn push_history(b: &B, dir: gio::File) {
    {
        let mut bb = b.borrow_mut();
        if bb.history.get(bb.pos).map(|h| h.equal(&dir)).unwrap_or(false) {
            return;
        }
        let keep = (bb.pos + 1).min(bb.history.len());
        bb.history.truncate(keep);
        bb.history.push(dir);
        bb.pos = bb.history.len() - 1;
    }
    if is_active(b) {
        let shell = b.borrow().shell.clone();
        sync_header(&shell);
    }
}

fn show_preview(b: &B, it: &Item) {
    let p = gtk4::Box::new(Orientation::Vertical, 10);
    p.add_css_class("preview");
    p.set_size_request(300, -1);
    p.set_hexpand(true);
    let ctype = it.info.content_type().map(|s| s.to_string()).unwrap_or_default();
    if ctype.starts_with("image/") && !is_remote(&it.file) {
        let pic = gtk4::Picture::for_file(&it.file);
        pic.set_can_shrink(true);
        pic.set_size_request(-1, 220);
        p.append(&pic);
    } else {
        let icon = it.info.icon().map(|i| gtk4::Image::from_gicon(&i)).unwrap_or_else(|| gtk4::Image::from_icon_name("text-x-generic"));
        icon.set_pixel_size(112);
        icon.set_margin_top(20);
        p.append(&icon);
    }
    let n = gtk4::Label::new(Some(&it.info.display_name()));
    n.add_css_class("name");
    n.set_wrap(true);
    n.set_justify(gtk4::Justification::Center);
    p.append(&n);
    let kind = gio::content_type_get_description(&ctype);
    let mut lines = vec![kind.to_string(), glib::format_size(it.info.size() as u64).to_string()];
    if let Some(d) = it.info.modification_date_time().and_then(|d| d.format("%x %H:%M").ok()) {
        lines.push(tr_args("Modificado: {0}", &[d.as_str()]));
    }
    for l in lines {
        let lab = gtk4::Label::new(Some(&l));
        lab.add_css_class("dim");
        p.append(&lab);
    }
    let open = gtk4::Button::with_label(&tr("Abrir"));
    open.add_css_class("open");
    open.set_halign(Align::Center);
    open.set_margin_top(10);
    let f = it.file.clone();
    open.connect_clicked(move |_| open_file(&f));
    p.append(&open);
    let mut bb = b.borrow_mut();
    bb.cols_box.append(&p);
    bb.preview = Some(p.upcast());
    drop(bb);
    scroll_to_end(b);
}

/// Rehace las columnas hasta la carpeta más profunda de un panel (tras mover, crear o borrar).
fn refresh(b: &B) {
    let target = deepest_dir(b);
    show_path(b, &target, false);
}

fn refresh_all(shell: &S) {
    let panes: Vec<B> = shell.panes.borrow().clone();
    for p in &panes {
        refresh(p);
    }
}

/// Raíz desde la que se dibujan las columnas de una ruta: la carpeta personal, «/» o la raíz del servidor.
fn root_for(target: &gio::File) -> gio::File {
    let h = home();
    if target.equal(&h) || target.has_prefix(&h) {
        return h;
    }
    if is_remote(target) {
        if let Ok(m) = target.find_enclosing_mount(None::<&gio::Cancellable>) {
            return m.root();
        }
        return target.clone();
    }
    gio::File::for_path("/")
}

/// Muestra la ruta `target`: una columna por carpeta desde la raíz, con cada tramo seleccionado.
fn show_path(b: &B, target: &gio::File, push: bool) {
    if is_apps(target) {
        b.borrow_mut().gen += 1;
        truncate(b, 0);
        if push {
            push_history(b, target.clone());
        }
        add_apps(b, target.clone());
        return;
    }
    let root = root_for(target);
    let mut chain = VecDeque::new();
    let mut cur = Some(target.clone());
    while let Some(c) = cur {
        if c.equal(&root) {
            break;
        }
        chain.push_front(c.clone());
        cur = c.parent();
    }
    {
        let mut bb = b.borrow_mut();
        bb.gen += 1;
        bb.chain = chain;
    }
    truncate(b, 0);
    if push {
        push_history(b, target.clone());
    }
    if b.borrow().shell.mode.get() == 2 {
        add_column(b, root);
    } else {
        b.borrow_mut().chain.clear();
        add_flat(b, target.clone());
    }
    if is_active(b) {
        let shell = b.borrow().shell.clone();
        sync_header(&shell);
    }
}

fn go_history(b: &B, delta: isize) {
    let target = {
        let mut bb = b.borrow_mut();
        let np = bb.pos as isize + delta;
        if np < 0 || np as usize >= bb.history.len() {
            return;
        }
        bb.pos = np as usize;
        bb.history[bb.pos].clone()
    };
    show_path(b, &target, false);
}

fn new_folder(b: &B) {
    let dir = deepest_dir(b);
    let mut n = 0;
    let target = loop {
        let name = if n == 0 { tr("Carpeta sin título") } else { format!("{} {}", tr("Carpeta sin título"), n + 1) };
        let f = dir.child(name);
        if !f.query_exists(None::<&gio::Cancellable>) {
            break f;
        }
        n += 1;
    };
    match target.make_directory(None::<&gio::Cancellable>) {
        Ok(()) => PENDING.with(|p| *p.borrow_mut() = Some(target.clone())),
        Err(e) => eprintln!("owee-files: {e}"),
    }
    let shell = b.borrow().shell.clone();
    refresh_all(&shell);
}

fn trash(shell: &S, f: &gio::File) {
    if let Err(e) = f.trash(None::<&gio::Cancellable>) {
        eprintln!("owee-files: {e}");
    }
    refresh_all(shell);
}

/// Lo seleccionado en la columna más profunda que tenga algo seleccionado.
fn selected_item(b: &B) -> Option<Item> {
    let bb = b.borrow();
    if let Some(f) = &bb.flat {
        let idx = if let Some(fl) = &f.flow { fl.selected_children().first().map(|c| c.index()) } else { f.list.as_ref().and_then(|l| l.selected_rows().first().map(|r| r.index())) };
        return idx.and_then(|i| item_under(&f.items, i));
    }
    bb.cols.iter().rev().find_map(|c| c.list.selected_row().and_then(|r| c.items.borrow().get(r.index() as usize).cloned()))
}

/// Copia o mueve lo seleccionado del panel activo a la carpeta del otro panel.
fn to_other_pane(shell: &S, copy: bool) {
    let panes: Vec<B> = shell.panes.borrow().clone();
    if panes.len() < 2 {
        return;
    }
    let a = shell.active.get().min(1);
    let (src, dst) = (&panes[a], &panes[1 - a]);
    if let Some(it) = selected_item(src) {
        move_into(shell, vec![it.file], &deepest_dir(dst), copy);
    }
}

// ---------------------------------------------------------------- acciones sobre archivos
thread_local! {
    /// ¿Lo que hay en el portapapeles se cortó (se mueve al pegar) o se copió?
    static CUT: Cell<bool> = const { Cell::new(false) };
}

fn clipboard_set(files: Vec<gio::File>, cut: bool) {
    if let Some(d) = gdk::Display::default() {
        let fl = gdk::FileList::from_array(&files);
        let _ = d.clipboard().set_content(Some(&gdk::ContentProvider::for_value(&fl.to_value())));
        CUT.with(|c| c.set(cut));
    }
}

fn paste(b: &B) {
    let Some(d) = gdk::Display::default() else { return };
    let (b, cut) = (b.clone(), CUT.with(|c| c.get()));
    glib::spawn_future_local(async move {
        if let Ok(v) = d.clipboard().read_value_future(gdk::FileList::static_type(), glib::Priority::DEFAULT).await {
            if let Ok(fl) = v.get::<gdk::FileList>() {
                let shell = b.borrow().shell.clone();
                move_into(&shell, fl.files(), &deepest_dir(&b), !cut);
                if cut {
                    clipboard_set(vec![], false);
                }
            }
        }
    });
}

fn unique_child(dir: &gio::File, name: &str) -> gio::File {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let mut n = 0;
    loop {
        let candidate = if n == 0 { name.to_string() } else { format!("{stem} {}{ext}", n + 1) };
        let f = dir.child(&candidate);
        if !f.query_exists(None::<&gio::Cancellable>) {
            return f;
        }
        n += 1;
    }
}

fn duplicate(shell: &S, f: &gio::File) {
    if let (Some(parent), Some(name)) = (f.parent(), f.basename()) {
        let name = name.to_string_lossy().into_owned();
        let (stem, ext) = match name.rfind('.') {
            Some(i) if i > 0 => (name[..i].to_string(), name[i..].to_string()),
            _ => (name.clone(), String::new()),
        };
        let dest = unique_child(&parent, &format!("{stem} {}{ext}", tr("copia")));
        if let Err(e) = copy_tree(f, &dest, true) {
            eprintln!("owee-files: {e}");
        }
    }
    refresh_all(shell);
}

fn new_text_file(b: &B) {
    let dir = deepest_dir(b);
    let f = unique_child(&dir, &format!("{}.txt", tr("Documento sin título")));
    match f.create(gio::FileCreateFlags::NONE, None::<&gio::Cancellable>) {
        Ok(_) => PENDING.with(|p| *p.borrow_mut() = Some(f.clone())),
        Err(e) => eprintln!("owee-files: {e}"),
    }
    let shell = b.borrow().shell.clone();
    refresh_all(&shell);
}

fn open_terminal(dir: &gio::File) {
    if let Some(p) = dir.path() {
        let t = if std::path::Path::new("/usr/libexec/owee/owee-terminal").exists() { "/usr/libexec/owee/owee-terminal" } else { "foot" };
        let _ = std::process::Command::new(t).arg("-D").arg(p).spawn();
    }
}

/// El elemento seleccionado (su widget en pantalla), para anclarle el campo de renombrar.
fn selected_widget(b: &B) -> Option<gtk4::Widget> {
    let bb = b.borrow();
    if let Some(f) = &bb.flat {
        return if let Some(fl) = &f.flow { fl.selected_children().first().map(|c| c.clone().upcast()) } else { f.list.as_ref().and_then(|l| l.selected_rows().first().map(|r| r.clone().upcast())) };
    }
    bb.cols.iter().rev().find_map(|c| c.list.selected_row().map(|r| r.upcast::<gtk4::Widget>()))
}

/// Renombrar en el mismo sitio (F2 o clic derecho → Renombrar): un campo sobre el elemento, sin abrir una ventana.
fn rename_inline(b: &B, shell: &S, f: &gio::File, name: String) {
    let Some(anchor) = selected_widget(b) else { return rename_dialog(shell, f, name) };
    let pop = gtk4::Popover::new();
    pop.set_parent(&anchor);
    pop.set_position(gtk4::PositionType::Bottom);
    pop.set_autohide(true);
    pop.set_has_arrow(false);
    let entry = gtk4::Entry::new();
    entry.set_text(&name);
    entry.set_width_chars(26);
    pop.set_child(Some(&entry));
    let done = Rc::new(Cell::new(false));
    {
        let (shell, f, pop, done) = (shell.clone(), f.clone(), pop.clone(), done.clone());
        entry.connect_activate(move |e| {
            if done.replace(true) { return; }
            let n = e.text().trim().to_string();
            pop.popdown();
            if !n.is_empty() && n != name {
                if let Err(err) = f.set_display_name(&n, None::<&gio::Cancellable>) {
                    eprintln!("owee-files: {err}");
                }
            }
            let shell = shell.clone();
            glib::idle_add_local_once(move || refresh_all(&shell));
        });
    }
    pop.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
    });
    pop.popup();
    let text = entry.text().to_string();
    let end = text.rfind('.').filter(|i| *i > 0).unwrap_or(text.len());
    entry.grab_focus();
    entry.select_region(0, text[..end].chars().count() as i32);
}

/// Pequeña ventana con un campo de texto: sirve para renombrar (solo si no hay dónde anclar el campo).
fn rename_dialog(shell: &S, f: &gio::File, name: String) {
    let w = gtk4::Window::builder().transient_for(&shell.win).modal(true).title(tr("Renombrar")).default_width(380).build();
    w.add_css_class("owee-conn");
    let bx = gtk4::Box::new(Orientation::Vertical, 10);
    for m in [bx.clone()] {
        m.set_margin_top(16);
        m.set_margin_bottom(16);
        m.set_margin_start(18);
        m.set_margin_end(18);
    }
    let entry = gtk4::Entry::new();
    entry.set_text(&name);
    entry.set_activates_default(true);
    bx.append(&entry);
    let row = gtk4::Box::new(Orientation::Horizontal, 8);
    row.set_halign(Align::End);
    let cancel = gtk4::Button::with_label(&tr("Cancelar"));
    let ok = gtk4::Button::with_label(&tr("Renombrar"));
    ok.add_css_class("go");
    row.append(&cancel);
    row.append(&ok);
    bx.append(&row);
    w.set_child(Some(&bx));
    w.set_default_widget(Some(&ok));
    {
        let w = w.clone();
        cancel.connect_clicked(move |_| w.close());
    }
    let (shell2, f2, w2, e2) = (shell.clone(), f.clone(), w.clone(), entry.clone());
    let go = move || {
        let n = e2.text().trim().to_string();
        if !n.is_empty() {
            if let Err(e) = f2.set_display_name(&n, None::<&gio::Cancellable>) {
                eprintln!("owee-files: {e}");
            }
            refresh_all(&shell2);
        }
        w2.close();
    };
    let g2 = go.clone();
    ok.connect_clicked(move |_| g2());
    entry.connect_activate(move |_| go());
    w.present();
    // se selecciona el nombre sin la extensión
    let end = name.rfind('.').filter(|i| *i > 0).unwrap_or(name.len());
    entry.select_region(0, name[..end].chars().count() as i32);
    entry.grab_focus();
}

/// Tamaño total de una carpeta (recursivo, sin seguir enlaces) y número de elementos.
fn dir_size(path: &std::path::Path) -> (u64, u64) {
    let (mut bytes, mut n) = (0u64, 0u64);
    let mut stack = vec![path.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.path().symlink_metadata() else { continue };
            n += 1;
            if m.is_dir() { stack.push(e.path()); } else { bytes += m.len(); }
        }
    }
    (bytes, n)
}

/// Comparte una carpeta en la red con Samba (compartidos de usuario: `net usershare`).
fn share_tab(w: &gtk4::Window, path: std::path::PathBuf, base: &str) -> gtk4::Box {
    let bx = gtk4::Box::new(Orientation::Vertical, 10);
    for m in [&bx] {
        m.set_margin_top(14);
        m.set_margin_bottom(14);
        m.set_margin_start(18);
        m.set_margin_end(18);
    }
    let net_ok = std::process::Command::new("net").arg("usershare").arg("help").output().is_ok();
    if !net_ok {
        let l = gtk4::Label::new(Some(&tr("Falta Samba en el sistema: instala el paquete «samba» (por ejemplo en una caja con owee-dev) para compartir carpetas.")));
        l.set_wrap(true);
        l.set_xalign(0.0);
        l.add_css_class("dim");
        bx.append(&l);
        return bx;
    }
    // ¿ya está compartida? `net usershare info` lista todos los recursos con su ruta
    let find = {
        let path = path.clone();
        move || -> Option<String> {
            let out = std::process::Command::new("net").args(["usershare", "info"]).output().ok()?;
            let txt = String::from_utf8_lossy(&out.stdout).to_string();
            let mut cur = String::new();
            for l in txt.lines() {
                let l = l.trim();
                if let Some(n) = l.strip_prefix('[').and_then(|x| x.strip_suffix(']')) { cur = n.to_string(); }
                else if let Some(p) = l.strip_prefix("path=") { if std::path::Path::new(p) == path { return Some(cur.clone()); } }
            }
            None
        }
    };
    let existing = find();
    let sw = gtk4::Switch::new();
    sw.set_active(existing.is_some());
    sw.set_valign(Align::Center);
    let head = gtk4::Box::new(Orientation::Horizontal, 12);
    let hl = gtk4::Label::new(Some(&tr("Compartir esta carpeta en la red (SMB)")));
    hl.set_hexpand(true);
    hl.set_xalign(0.0);
    head.append(&hl);
    head.append(&sw);
    bx.append(&head);
    let name = gtk4::Entry::new();
    name.set_text(existing.as_deref().unwrap_or(base));
    let comment = gtk4::Entry::new();
    comment.set_placeholder_text(Some(&tr("Comentario (opcional)")));
    let write = gtk4::CheckButton::with_label(&tr("Permitir que otros modifiquen los archivos"));
    let guest = gtk4::CheckButton::with_label(&tr("Permitir acceso sin contraseña (invitados)"));
    guest.set_active(true);
    let status = gtk4::Label::new(None);
    status.set_wrap(true);
    status.set_xalign(0.0);
    status.add_css_class("dim");
    let lbl = |t: &str| { let l = gtk4::Label::new(Some(&tr(t))); l.set_xalign(0.0); l.add_css_class("dim"); l };
    bx.append(&lbl("Nombre del recurso compartido"));
    bx.append(&name);
    bx.append(&comment);
    bx.append(&write);
    bx.append(&guest);
    bx.append(&status);
    let apply = {
        let (name, comment, write, guest, status, path) = (name.clone(), comment.clone(), write.clone(), guest.clone(), status.clone(), path.clone());
        move |on: bool| {
            let n = name.text().trim().to_string();
            if n.is_empty() { status.set_text(&tr("Escribe un nombre para el recurso.")); return; }
            let r = if on {
                let acl = if write.is_active() { "Everyone:F" } else { "Everyone:R" };
                std::process::Command::new("net").args(["usershare", "add", &n, &path.to_string_lossy(), &comment.text(), acl, if guest.is_active() { "guest_ok=y" } else { "guest_ok=n" }]).output()
            } else {
                std::process::Command::new("net").args(["usershare", "delete", &n]).output()
            };
            match r {
                Ok(o) if o.status.success() => { shared_invalidate(); if let Some(sh) = SHELL.with(|s| s.borrow().clone()) { refresh_all(&sh); } status.set_text(&if on { format!("{} \\\\{}\\{}", tr("Compartida en la red:"), glib::host_name(), n) } else { tr("Ya no se comparte.") }) }
                Ok(o) => status.set_text(&String::from_utf8_lossy(&o.stderr)),
                Err(e) => status.set_text(&e.to_string()),
            }
        }
    };
    {
        let apply = apply.clone();
        sw.connect_state_set(move |_, on| { apply(on); glib::Propagation::Proceed });
    }
    let _ = w;
    bx
}

fn properties_dialog(shell: &S, it: &Item) {
    let w = gtk4::Window::builder().transient_for(&shell.win).modal(true).title(tr("Propiedades")).default_width(460).build();
    w.add_css_class("owee-conn");
    let outer = gtk4::Box::new(Orientation::Vertical, 0);
    // cabecera: icono y nombre
    let head = gtk4::Box::new(Orientation::Horizontal, 14);
    head.set_margin_top(16);
    head.set_margin_start(20);
    head.set_margin_end(20);
    head.set_margin_bottom(8);
    head.append(&folder_icon(it, 56));
    let nm = gtk4::Label::new(Some(&it.info.display_name()));
    nm.add_css_class("title-3");
    nm.set_xalign(0.0);
    nm.set_hexpand(true);
    nm.set_wrap(true);
    nm.set_selectable(true);
    head.append(&nm);
    outer.append(&head);
    let nb = gtk4::Notebook::new();
    nb.set_margin_start(8);
    nb.set_margin_end(8);
    nb.set_margin_bottom(8);
    // General
    let g = gtk4::Grid::new();
    g.set_row_spacing(8);
    g.set_column_spacing(16);
    for m in [&g] { m.set_margin_top(14); m.set_margin_bottom(14); m.set_margin_start(16); m.set_margin_end(16); }
    let ctype = it.info.content_type().map(|s| s.to_string()).unwrap_or_default();
    let when = |d: u64| if d == 0 { String::new() } else { glib::DateTime::from_unix_local(d as i64).ok().and_then(|d| d.format("%x %H:%M").ok()).map(|s| s.to_string()).unwrap_or_default() };
    let fresh = it.file.query_info("time::access,time::created,time::modified,owner::user,owner::group,unix::mode", gio::FileQueryInfoFlags::NONE, None::<&gio::Cancellable>).ok();
    let size_label = gtk4::Label::new(None);
    size_label.set_xalign(0.0);
    if it.dir { size_label.set_text(&tr("Calculando…")); } else { size_label.set_text(&format!("{} ({} bytes)", glib::format_size(it.info.size() as u64), it.info.size())); }
    let mut rows: Vec<(String, gtk4::Widget)> = Vec::new();
    let txt = |s: String| -> gtk4::Widget { let l = gtk4::Label::new(Some(&s)); l.set_xalign(0.0); l.set_selectable(true); l.set_wrap(true); l.upcast() };
    rows.push((tr("Tipo"), txt(gio::content_type_get_description(&ctype).to_string())));
    rows.push((tr("Tamaño"), size_label.clone().upcast()));
    rows.push((tr("Ubicación"), txt(it.file.parent().map(|p| p.parse_name().to_string()).unwrap_or_default())));
    if let Some(f) = &fresh {
        rows.push((tr("Creado"), txt(when(f.attribute_uint64("time::created")))));
        rows.push((tr("Modificado"), txt(when(f.attribute_uint64("time::modified")))));
        rows.push((tr("Último acceso"), txt(when(f.attribute_uint64("time::access")))));
        if let (Some(u), Some(gr)) = (f.attribute_string("owner::user"), f.attribute_string("owner::group")) {
            rows.push((tr("Propietario"), txt(format!("{u} : {gr}"))));
        }
    }
    if let Ok(fs) = it.file.query_filesystem_info("filesystem::free,filesystem::size", None::<&gio::Cancellable>) {
        let (free, total) = (fs.attribute_uint64("filesystem::free"), fs.attribute_uint64("filesystem::size"));
        if total > 0 { rows.push((tr("Espacio libre"), txt(format!("{} {} {}", glib::format_size(free), tr("de"), glib::format_size(total))))); }
    }
    for (i, (k, v)) in rows.iter().enumerate() {
        let kl = gtk4::Label::new(Some(k));
        kl.add_css_class("dim");
        kl.set_xalign(1.0);
        kl.set_yalign(0.0);
        g.attach(&kl, 0, i as i32, 1, 1);
        g.attach(v, 1, i as i32, 1, 1);
    }
    nb.append_page(&g, Some(&gtk4::Label::new(Some(&tr("General")))));
    // tamaño de carpeta: se calcula aparte para no congelar la ventana
    if let (true, Some(path)) = (it.dir, it.file.path()) {
        let sl = size_label.clone();
        glib::spawn_future_local(async move {
            if let Ok((bytes, n)) = gio::spawn_blocking(move || dir_size(&path)).await {
                sl.set_text(&format!("{} · {} {}", glib::format_size(bytes), n, tr("elementos")));
            }
        });
    }
    // Permisos (solo archivos locales)
    if let (Some(path), Some(f)) = (it.file.path(), &fresh) {
        let mode0 = f.attribute_uint32("unix::mode") & 0o777;
        let pg = gtk4::Grid::new();
        pg.set_row_spacing(8);
        pg.set_column_spacing(18);
        for m in [&pg] { m.set_margin_top(14); m.set_margin_bottom(14); m.set_margin_start(16); m.set_margin_end(16); }
        let mode = Rc::new(Cell::new(mode0));
        let msg = gtk4::Label::new(None);
        msg.set_xalign(0.0);
        msg.add_css_class("dim");
        for (c, t) in ["Leer", "Escribir", "Ejecutar"].iter().enumerate() {
            let l = gtk4::Label::new(Some(&tr(t)));
            l.add_css_class("dim");
            pg.attach(&l, c as i32 + 1, 0, 1, 1);
        }
        for (r, who) in ["Propietario", "Grupo", "Otros"].iter().enumerate() {
            let l = gtk4::Label::new(Some(&tr(who)));
            l.set_xalign(0.0);
            l.set_hexpand(true);
            pg.attach(&l, 0, r as i32 + 1, 1, 1);
            for c in 0..3u32 {
                let bit = 1u32 << (8 - (r as u32 * 3 + c));
                let cb = gtk4::CheckButton::new();
                cb.set_active(mode0 & bit != 0);
                let (mode, path, msg) = (mode.clone(), path.clone(), msg.clone());
                cb.connect_toggled(move |cb| {
                    let m = if cb.is_active() { mode.get() | bit } else { mode.get() & !bit };
                    use std::os::unix::fs::PermissionsExt;
                    match std::fs::set_permissions(&path, std::fs::Permissions::from_mode(m)) {
                        Ok(()) => { mode.set(m); msg.set_text(&format!("{:03o}", m)); }
                        Err(e) => msg.set_text(&e.to_string()),
                    }
                });
                pg.attach(&cb, c as i32 + 1, r as i32 + 1, 1, 1);
            }
        }
        msg.set_text(&format!("{:03o}", mode0));
        pg.attach(&msg, 0, 4, 4, 1);
        nb.append_page(&pg, Some(&gtk4::Label::new(Some(&tr("Permisos")))));
        if it.dir {
            let base = it.info.display_name().to_string();
            nb.append_page(&share_tab(&w, path, &base), Some(&gtk4::Label::new(Some(&tr("Compartir")))));
        }
    }
    outer.append(&nb);
    let row = gtk4::Box::new(Orientation::Horizontal, 8);
    row.set_halign(Align::End);
    row.set_margin_end(14);
    row.set_margin_bottom(12);
    let close = gtk4::Button::with_label(&tr("Cerrar"));
    close.add_css_class("go");
    { let w = w.clone(); close.connect_clicked(move |_| w.close()); }
    row.append(&close);
    outer.append(&row);
    let esc = gtk4::EventControllerKey::new();
    { let w = w.clone(); esc.connect_key_pressed(move |_, k, _, _| { if k == gdk::Key::Escape { w.close(); glib::Propagation::Stop } else { glib::Propagation::Proceed } }); }
    w.add_controller(esc);
    w.set_child(Some(&outer));
    w.present();
}

fn set_folder_style(shell: &S, f: &gio::File, color: Option<&str>, icon: Option<&str>) {
    if let Some(c) = color {
        let _ = f.set_attribute_string("metadata::owee-color", c, gio::FileQueryInfoFlags::NONE, None::<&gio::Cancellable>);
    }
    if let Some(i) = icon {
        let _ = f.set_attribute_string("metadata::owee-icon", i, gio::FileQueryInfoFlags::NONE, None::<&gio::Cancellable>);
    }
    refresh_all(shell);
}

// ---------------------------------------------------------------- menú del clic derecho
#[derive(Clone, Copy, PartialEq)]
enum MenuView {
    Main,
    Colors,
    Icons,
    OpenWith,
}

fn menu_button(label: &str, f: impl Fn() + 'static) -> gtk4::Button {
    let btn = gtk4::Button::with_label(label);
    btn.set_halign(Align::Fill);
    btn.add_css_class("flat");
    if let Some(l) = btn.child().and_then(|c| c.downcast::<gtk4::Label>().ok()) {
        l.set_xalign(0.0);
    }
    btn.connect_clicked(move |_| f());
    btn
}

/// Dónde se abrió el menú: los submenús («Color de la carpeta ›»…) se abren como menús nuevos en el mismo sitio.
#[derive(Clone)]
struct Anchor {
    parent: gtk4::Widget,
    x: f64,
    y: f64,
}

fn show_popover(b: &B, anchor: &Anchor, sel: Option<Item>, view: MenuView) {
    let pop = gtk4::Popover::new();
    pop.set_parent(&anchor.parent);
    pop.set_pointing_to(Some(&gdk::Rectangle::new(anchor.x as i32, anchor.y as i32, 1, 1)));
    pop.set_has_arrow(false);
    pop.set_child(Some(&menu_page(b, &pop, sel, view, anchor)));
    // al cerrarse se quita del widget (si no, cada clic derecho dejaba un menú más colgado de la vista)
    pop.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
    });
    pop.popup();
}

/// Pasa a un submenú: cierra este menú y, al terminar el clic, abre el otro. (Reemplazar el contenido del menú desde el propio botón pulsado cerraba la aplicación: GTK destruía el botón a medio clic.)
fn nav(b: &B, anchor: &Anchor, sel: Option<Item>, pop: &gtk4::Popover, view: MenuView) -> impl Fn() + 'static {
    let (b, anchor, pop) = (b.clone(), anchor.clone(), pop.clone());
    move || {
        pop.popdown();
        let (b, anchor, sel) = (b.clone(), anchor.clone(), sel.clone());
        glib::idle_add_local_once(move || show_popover(&b, &anchor, sel, view));
    }
}

fn menu_page(b: &B, pop: &gtk4::Popover, sel: Option<Item>, view: MenuView, anchor: &Anchor) -> gtk4::Box {
    let shell = b.borrow().shell.clone();
    let split = shell.panes.borrow().len() > 1;
    let col = gtk4::Box::new(Orientation::Vertical, 2);
    let closing = |pop: &gtk4::Popover, f: Box<dyn Fn()>| {
        let pop = pop.clone();
        move || {
            pop.popdown();
            f();
        }
    };
    match view {
        MenuView::Main => {
            if let Some(it) = sel.clone() {
                let f = it.file.clone();
                col.append(&menu_button(&tr("Abrir"), closing(pop, Box::new(move || open_file(&f)))));
                if !it.dir {
                    let (pop2, b2, sel2) = (pop.clone(), b.clone(), sel.clone());
                    col.append(&menu_button(&format!("{} ›", tr("Abrir con")), nav(&b2, anchor, sel2.clone(), &pop2, MenuView::OpenWith)));
                } else {
                    let f = it.file.clone();
                    col.append(&menu_button(&tr("Abrir en terminal"), closing(pop, Box::new(move || open_terminal(&f)))));
                }
                col.append(&gtk4::Separator::new(Orientation::Horizontal));
                let (s, f, b3) = (shell.clone(), it.file.clone(), b.clone());
                let name = it.info.display_name().to_string();
                col.append(&menu_button(&format!("{}   F2", tr("Renombrar")), closing(pop, Box::new(move || rename_inline(&b3, &s, &f, name.clone())))));
                let (s, f) = (shell.clone(), it.file.clone());
                col.append(&menu_button(&format!("{}   Ctrl+D", tr("Duplicar")), closing(pop, Box::new(move || duplicate(&s, &f)))));
                let f = it.file.clone();
                col.append(&menu_button(&format!("{}   Ctrl+C", tr("Copiar")), closing(pop, Box::new(move || clipboard_set(vec![f.clone()], false)))));
                let f = it.file.clone();
                col.append(&menu_button(&format!("{}   Ctrl+X", tr("Cortar")), closing(pop, Box::new(move || clipboard_set(vec![f.clone()], true)))));
            }
            let b2 = b.clone();
            col.append(&menu_button(&format!("{}   Ctrl+V", tr("Pegar")), closing(pop, Box::new(move || paste(&b2)))));
            col.append(&gtk4::Separator::new(Orientation::Horizontal));
            let b2 = b.clone();
            col.append(&menu_button(&tr("Carpeta nueva"), closing(pop, Box::new(move || new_folder(&b2)))));
            let b2 = b.clone();
            col.append(&menu_button(&tr("Documento de texto nuevo"), closing(pop, Box::new(move || new_text_file(&b2)))));
            if let Some(it) = sel.clone() {
                if it.dir && !is_remote(&it.file) {
                    col.append(&gtk4::Separator::new(Orientation::Horizontal));
                    let (pop2, b2, sel2) = (pop.clone(), b.clone(), sel.clone());
                    col.append(&menu_button(&format!("{} ›", tr("Color de la carpeta")), nav(&b2, anchor, sel2.clone(), &pop2, MenuView::Colors)));
                    let (pop2, b2, sel2) = (pop.clone(), b.clone(), sel.clone());
                    col.append(&menu_button(&format!("{} ›", tr("Icono de la carpeta")), nav(&b2, anchor, sel2.clone(), &pop2, MenuView::Icons)));
                }
                if split {
                    col.append(&gtk4::Separator::new(Orientation::Horizontal));
                    let s = shell.clone();
                    col.append(&menu_button(&tr("Copiar al otro panel"), closing(pop, Box::new(move || to_other_pane(&s, true)))));
                    let s = shell.clone();
                    col.append(&menu_button(&tr("Mover al otro panel"), closing(pop, Box::new(move || to_other_pane(&s, false)))));
                }
                col.append(&gtk4::Separator::new(Orientation::Horizontal));
                let uri = it.file.parse_name().to_string();
                col.append(&menu_button(&tr("Copiar la ruta"), closing(pop, Box::new(move || {
                    if let Some(d) = gdk::Display::default() {
                        d.clipboard().set_text(&uri);
                    }
                }))));
                let (s, it2) = (shell.clone(), it.clone());
                col.append(&menu_button(&tr("Propiedades"), closing(pop, Box::new(move || properties_dialog(&s, &it2)))));
                let (s, f) = (shell.clone(), it.file.clone());
                col.append(&menu_button(&format!("{}   Supr", tr("Mover a la papelera")), closing(pop, Box::new(move || trash(&s, &f)))));
            } else {
                col.append(&gtk4::Separator::new(Orientation::Horizontal));
                let d = deepest_dir(b);
                col.append(&menu_button(&tr("Abrir en terminal"), closing(pop, Box::new(move || open_terminal(&d)))));
            }
        }
        MenuView::Colors | MenuView::Icons | MenuView::OpenWith => {
            let Some(it) = sel.clone() else { return col };
            match view {
                MenuView::Colors => {
                    let row = gtk4::Box::new(Orientation::Horizontal, 6);
                    row.set_margin_start(6);
                    row.set_margin_end(6);
                    row.set_margin_bottom(6);
                    for (name, hex) in COLORS {
                        let sw = gtk4::Button::new();
                        sw.add_css_class("flat");
                        let l = gtk4::Label::new(None);
                        l.set_markup(&format!("<span foreground=\"{hex}\" size=\"x-large\">●</span>"));
                        sw.set_child(Some(&l));
                        sw.set_tooltip_text(Some(&tr(&format!("{}{}", name[..1].to_uppercase(), &name[1..]))));
                        let (s, f, pop2) = (shell.clone(), it.file.clone(), pop.clone());
                        sw.connect_clicked(move |_| {
                            pop2.popdown();
                            set_folder_style(&s, &f, Some(name), None);
                        });
                        row.append(&sw);
                    }
                    col.append(&row);
                }
                MenuView::Icons => {
                    let grid = gtk4::Grid::new();
                    grid.set_margin_start(4);
                    grid.set_margin_end(4);
                    for (i, e) in EMOJIS.iter().enumerate() {
                        let btn = match badge_icon(e) {
                            Some(n) => {
                                let b = gtk4::Button::new();
                                let img = gtk4::Image::from_icon_name(&n);
                                img.set_pixel_size(20);
                                b.set_child(Some(&img));
                                b
                            }
                            None => gtk4::Button::with_label(e),
                        };
                        btn.add_css_class("emo");
                        let (s, f, pop2) = (shell.clone(), it.file.clone(), pop.clone());
                        let e = e.to_string();
                        btn.connect_clicked(move |_| {
                            pop2.popdown();
                            set_folder_style(&s, &f, None, Some(&e));
                        });
                        grid.attach(&btn, (i % 6) as i32, (i / 6) as i32, 1, 1);
                    }
                    col.append(&grid);
                    let (s, f, pop2) = (shell.clone(), it.file.clone(), pop.clone());
                    col.append(&menu_button(&tr("Quitar"), move || {
                        pop2.popdown();
                        set_folder_style(&s, &f, None, Some(""));
                    }));
                }
                MenuView::OpenWith => {
                    let ctype = it.info.content_type().map(|c| c.to_string()).unwrap_or_default();
                    for app in gio::AppInfo::all_for_type(&ctype) {
                        let (f, pop2, a) = (it.file.clone(), pop.clone(), app.clone());
                        col.append(&menu_button(&app.name(), move || {
                            pop2.popdown();
                            let _ = a.launch(&[f.clone()], None::<&gio::AppLaunchContext>);
                        }));
                    }
                }
                MenuView::Main => {}
            }
        }
    }
    col
}

fn context_menu(b: &B, list: &gtk4::Widget, sel: Option<Item>, x: f64, y: f64) {
    show_popover(b, &Anchor { parent: list.clone(), x, y }, sel, MenuView::Main);
}

// ---------------------------------------------------------------- dividir
fn toggle_split(shell: &S, on: bool) {
    let n = shell.panes.borrow().len();
    if on && n == 1 {
        let first = shell.panes.borrow()[0].clone();
        let target = deepest_dir(&first);
        let p = new_pane(shell);
        let sep = gtk4::Separator::new(Orientation::Vertical);
        sep.add_css_class("pane-sep");
        shell.panes_box.append(&sep);
        shell.panes_box.append(&p.borrow().widget);
        shell.panes.borrow_mut().push(p.clone());
        show_path(&p, &target, true);
        shell.copy_btn.set_visible(true);
        shell.move_btn.set_visible(true);
        set_active(shell, 1);
    } else if !on && n > 1 {
        let last = shell.panes.borrow_mut().pop();
        if let Some(l) = last {
            let w = l.borrow().widget.clone();
            if let Some(prev) = w.prev_sibling() {
                shell.panes_box.remove(&prev);
            }
            shell.panes_box.remove(&w);
        }
        shell.copy_btn.set_visible(false);
        shell.move_btn.set_visible(false);
        set_active(shell, 0);
    }
    if shell.split_btn.is_active() != (shell.panes.borrow().len() > 1) {
        shell.split_btn.set_active(shell.panes.borrow().len() > 1);
    }
}

// ---------------------------------------------------------------- servidores y dispositivos
fn connect_dialog(shell: &S) {
    let w = gtk4::Window::builder().transient_for(&shell.win).modal(true).title(tr("Conectar a servidor…")).default_width(460).build();
    w.add_css_class("owee-conn");
    let bx = gtk4::Box::new(Orientation::Vertical, 10);
    bx.set_margin_top(18);
    bx.set_margin_bottom(18);
    bx.set_margin_start(20);
    bx.set_margin_end(20);
    let l = gtk4::Label::new(Some(&tr("Dirección del servidor")));
    l.set_xalign(0.0);
    bx.append(&l);
    let entry = gtk4::Entry::new();
    entry.set_placeholder_text(Some("sftp://usuario@servidor/carpeta"));
    entry.set_activates_default(true);
    bx.append(&entry);
    let h = gtk4::Label::new(Some(&tr("Ejemplos: sftp://usuario@servidor · smb://servidor/recurso · ftp://servidor · davs://servidor/ruta")));
    h.add_css_class("dim");
    h.set_wrap(true);
    h.set_xalign(0.0);
    bx.append(&h);
    let msg = gtk4::Label::new(None);
    msg.set_wrap(true);
    msg.set_xalign(0.0);
    bx.append(&msg);
    let row = gtk4::Box::new(Orientation::Horizontal, 8);
    row.set_halign(Align::End);
    let cancel = gtk4::Button::with_label(&tr("Cancelar"));
    let go = gtk4::Button::with_label(&tr("Conectar"));
    go.add_css_class("go");
    row.append(&cancel);
    row.append(&go);
    bx.append(&row);
    w.set_child(Some(&bx));
    w.set_default_widget(Some(&go));
    {
        let w = w.clone();
        cancel.connect_clicked(move |_| w.close());
    }
    let (shell2, w2, entry2, msg2) = (shell.clone(), w.clone(), entry.clone(), msg.clone());
    let do_connect = move || {
        let text = entry2.text().trim().to_string();
        if text.is_empty() {
            return;
        }
        let uri = if text.contains("://") { text } else { format!("sftp://{text}") };
        let (shell, w, msg) = (shell2.clone(), w2.clone(), msg2.clone());
        msg.set_text(&tr("Conectando…"));
        glib::spawn_future_local(async move {
            let f = gio::File::for_uri(&uri);
            let op = gtk4::MountOperation::new(Some(&shell.win));
            let r = f.mount_enclosing_volume_future(gio::MountMountFlags::NONE, Some(&op)).await;
            match r {
                Ok(()) => {}
                Err(e) if e.matches(gio::IOErrorEnum::AlreadyMounted) => {}
                Err(e) => {
                    msg.set_text(&e.to_string());
                    return;
                }
            }
            w.close();
            let b = active_pane(&shell);
            show_path(&b, &f, true);
        });
    };
    let dc = do_connect.clone();
    go.connect_clicked(move |_| dc());
    entry.connect_activate(move |_| do_connect());
    w.present();
}

fn sidebar(shell: &S) -> gtk4::Box {
    let side = gtk4::Box::new(Orientation::Vertical, 0);
    side.add_css_class("side");
    side.set_size_request(200, -1);
    let head = |t: String| {
        let l = gtk4::Label::new(Some(&t));
        l.add_css_class("head");
        l.set_xalign(0.0);
        l
    };
    side.append(&head(tr("Favoritos")));
    let places = gtk4::ListBox::new();
    places.set_selection_mode(gtk4::SelectionMode::None);
    let mut files: Vec<(String, &'static str, gio::File)> = vec![(tr("Carpeta personal"), "user-home-symbolic", home())];
    for (name, icon, d) in [
        ("Escritorio", "user-desktop-symbolic", glib::UserDirectory::Desktop),
        ("Documentos", "folder-documents-symbolic", glib::UserDirectory::Documents),
        ("Descargas", "folder-download-symbolic", glib::UserDirectory::Downloads),
        ("Música", "folder-music-symbolic", glib::UserDirectory::Music),
        ("Imágenes", "folder-pictures-symbolic", glib::UserDirectory::Pictures),
        ("Vídeos", "folder-videos-symbolic", glib::UserDirectory::Videos),
    ] {
        if let Some(p) = glib::user_special_dir(d) {
            if p != glib::home_dir() && p.exists() {
                files.push((tr(name), icon, gio::File::for_path(p)));
            }
        }
    }
    files.insert(1, (tr("Aplicaciones"), "view-app-grid-symbolic", apps_location()));
    files.push((tr("Red"), "network-workgroup-symbolic", gio::File::for_uri("network:///")));
    files.push((tr("Papelera"), "user-trash-symbolic", gio::File::for_uri("trash:///")));
    files.push((tr("Equipo"), "drive-harddisk-symbolic", gio::File::for_path("/")));
    let targets: Rc<Vec<gio::File>> = Rc::new(files.iter().map(|f| f.2.clone()).collect());
    for (name, icon, _) in &files {
        places.append(&place_row(name, icon));
    }
    {
        let shell = shell.clone();
        places.connect_row_activated(move |_, row| {
            if let Some(t) = targets.get(row.index() as usize) {
                show_path(&active_pane(&shell), t, true);
            }
        });
    }
    side.append(&places);
    // dispositivos y servidores conectados (se actualizan solos)
    let dev_head = head(tr("Dispositivos"));
    let dev_list = gtk4::ListBox::new();
    dev_list.set_selection_mode(gtk4::SelectionMode::None);
    let srv_head = head(tr("Servidores"));
    let srv_list = gtk4::ListBox::new();
    srv_list.set_selection_mode(gtk4::SelectionMode::None);
    side.append(&dev_head);
    side.append(&dev_list);
    side.append(&srv_head);
    side.append(&srv_list);
    let conn = gtk4::Button::new();
    conn.add_css_class("conn");
    let cb = gtk4::Box::new(Orientation::Horizontal, 8);
    cb.append(&gtk4::Image::from_icon_name("network-server-symbolic"));
    let cl = gtk4::Label::new(Some(&tr("Conectar a servidor…")));
    cl.set_xalign(0.0);
    cb.append(&cl);
    conn.set_child(Some(&cb));
    conn.set_margin_top(10);
    {
        let shell = shell.clone();
        conn.connect_clicked(move |_| connect_dialog(&shell));
    }
    side.append(&conn);
    let mount_targets: Rc<RefCell<Vec<gio::File>>> = Default::default();
    let rebuild = {
        let (dev_list, srv_list, dev_head, srv_head, mt) = (dev_list.clone(), srv_list.clone(), dev_head.clone(), srv_head.clone(), mount_targets.clone());
        move || {
            while let Some(c) = dev_list.first_child() {
                dev_list.remove(&c);
            }
            while let Some(c) = srv_list.first_child() {
                srv_list.remove(&c);
            }
            let mut all = Vec::new();
            let (mut nd, mut ns) = (0, 0);
            for m in gio::VolumeMonitor::get().mounts() {
                let root = m.root();
                let remote = is_remote(&root);
                let icon = m.icon();
                let row = gtk4::ListBoxRow::new();
                let bx = gtk4::Box::new(Orientation::Horizontal, 8);
                bx.append(&gtk4::Image::from_gicon(&icon));
                let l = gtk4::Label::new(Some(&m.name()));
                l.set_xalign(0.0);
                l.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                bx.append(&l);
                row.set_child(Some(&bx));
                // índice global = posición en `all`; cada lista guarda el suyo en el nombre del widget
                row.set_widget_name(&all.len().to_string());
                all.push(root);
                if remote {
                    srv_list.append(&row);
                    ns += 1;
                } else {
                    dev_list.append(&row);
                    nd += 1;
                }
            }
            dev_head.set_visible(nd > 0);
            dev_list.set_visible(nd > 0);
            srv_head.set_visible(ns > 0);
            srv_list.set_visible(ns > 0);
            *mt.borrow_mut() = all;
        }
    };
    rebuild();
    for list in [&dev_list, &srv_list] {
        let (shell, mt) = (shell.clone(), mount_targets.clone());
        list.connect_row_activated(move |_, row| {
            let i: usize = row.widget_name().parse().unwrap_or(usize::MAX);
            if let Some(t) = mt.borrow().get(i).cloned() {
                show_path(&active_pane(&shell), &t, true);
            }
        });
    }
    let vm = gio::VolumeMonitor::get();
    let rb = Rc::new(rebuild);
    for sig in 0..3 {
        let rb = rb.clone();
        match sig {
            0 => { vm.connect_mount_added(move |_, _| rb()); }
            1 => { vm.connect_mount_removed(move |_, _| rb()); }
            _ => { vm.connect_mount_changed(move |_, _| rb()); }
        };
    }
    side
}

fn place_row(name: &str, icon: &str) -> gtk4::ListBoxRow {
    let row = gtk4::ListBoxRow::new();
    let bx = gtk4::Box::new(Orientation::Horizontal, 8);
    bx.append(&gtk4::Image::from_icon_name(icon));
    let l = gtk4::Label::new(Some(name));
    l.set_xalign(0.0);
    bx.append(&l);
    row.set_child(Some(&bx));
    row
}

// ---------------------------------------------------------------- ventana
fn focus_loc(shell: &S) -> Option<(usize, usize)> {
    let fw = gtk4::prelude::GtkWindowExt::focus(&shell.win)?;
    for (pi, p) in shell.panes.borrow().iter().enumerate() {
        let bb = p.borrow();
        if let Some(ci) = bb.cols.iter().position(|c| fw.is_ancestor(&c.list) || fw == *c.list.upcast_ref::<gtk4::Widget>()) {
            return Some((pi, ci));
        }
    }
    None
}

fn handle_key(shell: &S, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
    let alt = state.contains(gdk::ModifierType::ALT_MASK);
    let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
    // Alt+←/→/↑ (atrás, adelante, subir) funcionan siempre, aunque el foco esté en un campo de texto: no son teclas de edición
    if alt && !ctrl {
        match key {
            gdk::Key::Left | gdk::Key::Right => { go_history(&active_pane(shell), if key == gdk::Key::Left { -1 } else { 1 }); return glib::Propagation::Stop; }
            gdk::Key::Up => { go_up(shell); return glib::Propagation::Stop; }
            _ => {}
        }
    }
    // escribiendo en un campo (renombrar, buscar…): las teclas son del campo
    if gtk4::prelude::GtkWindowExt::focus(&shell.win).map(|w| w.dynamic_cast_ref::<gtk4::Editable>().is_some()).unwrap_or(false) {
        return glib::Propagation::Proceed;
    }
    let focus = focus_loc(shell);
    let b = focus.map(|(p, _)| shell.panes.borrow()[p].clone()).unwrap_or_else(|| active_pane(shell));
    match key {
        gdk::Key::Right if !alt => {
            if let Some((_, i)) = focus {
                let next = b.borrow().cols.get(i + 1).map(|c| c.list.clone());
                if let Some(l) = next {
                    if let Some(r) = l.selected_row().or_else(|| l.row_at_index(0)) {
                        l.select_row(Some(&r));
                        r.grab_focus();
                        return glib::Propagation::Stop;
                    }
                }
            }
            glib::Propagation::Proceed
        }
        gdk::Key::Left if !alt => {
            if let Some((_, i)) = focus.filter(|(_, i)| *i > 0) {
                let prev = b.borrow().cols.get(i - 1).map(|c| c.list.clone());
                if let Some(r) = prev.and_then(|l| l.selected_row()) {
                    r.grab_focus();
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        }
        gdk::Key::Left | gdk::Key::Right if alt => {
            go_history(&active_pane(shell), if key == gdk::Key::Left { -1 } else { 1 });
            glib::Propagation::Stop
        }
        gdk::Key::Up if alt => {
            go_up(shell);
            glib::Propagation::Stop
        }
        gdk::Key::n | gdk::Key::N if ctrl && alt => {
            new_text_file(&b);
            glib::Propagation::Stop
        }
        gdk::Key::Delete => {
            if let Some(it) = selected_item(&b) {
                trash(shell, &it.file);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
        gdk::Key::Return | gdk::Key::KP_Enter if alt => {
            if let Some(it) = selected_item(&b) { properties_dialog(shell, &it); return glib::Propagation::Stop; }
            glib::Propagation::Proceed
        }
        gdk::Key::a | gdk::Key::A if ctrl => {
            let bb = b.borrow();
            if let Some(f) = &bb.flat {
                if let Some(fl) = &f.flow { fl.select_all(); } else if let Some(l) = &f.list { l.select_all(); }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
        gdk::Key::BackSpace => {
            go_up(shell);
            glib::Propagation::Stop
        }
        gdk::Key::F2 => {
            if let Some(it) = selected_item(&b) {
                rename_inline(&b, shell, &it.file, it.info.display_name().to_string());
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
        gdk::Key::c | gdk::Key::C if ctrl && !state.contains(gdk::ModifierType::SHIFT_MASK) => {
            if let Some(it) = selected_item(&b) {
                clipboard_set(vec![it.file], false);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
        gdk::Key::x | gdk::Key::X if ctrl => {
            if let Some(it) = selected_item(&b) {
                clipboard_set(vec![it.file], true);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
        gdk::Key::v | gdk::Key::V if ctrl => {
            paste(&b);
            glib::Propagation::Stop
        }
        gdk::Key::d | gdk::Key::D if ctrl => {
            if let Some(it) = selected_item(&b) {
                duplicate(shell, &it.file);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        }
        gdk::Key::F3 => {
            let on = shell.panes.borrow().len() < 2;
            toggle_split(shell, on);
            glib::Propagation::Stop
        }
        gdk::Key::F5 => {
            to_other_pane(shell, true);
            glib::Propagation::Stop
        }
        gdk::Key::F6 => {
            to_other_pane(shell, false);
            glib::Propagation::Stop
        }
        gdk::Key::Tab if shell.panes.borrow().len() > 1 && !ctrl => {
            let n = 1 - shell.active.get().min(1);
            set_active(shell, n);
            let l = shell.panes.borrow()[n].borrow().cols.iter().rev().find_map(|c| c.list.selected_row());
            if let Some(r) = l {
                r.grab_focus();
            }
            glib::Propagation::Stop
        }
        gdk::Key::n | gdk::Key::N if ctrl && state.contains(gdk::ModifierType::SHIFT_MASK) => {
            new_folder(&b);
            glib::Propagation::Stop
        }
        gdk::Key::h | gdk::Key::H if ctrl => {
            shell.hidden.set(!shell.hidden.get());
            refresh_all(shell);
            glib::Propagation::Stop
        }
        _ => glib::Propagation::Proceed,
    }
}

fn build(app: &gtk4::Application) -> S {
    let css = gtk4::CssProvider::new();
    load_theme(&css);
    if let Some(d) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(&d, &css, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
    // el tema se recarga solo cuando Ajustes reescribe gtk.css
    if let Ok(mon) = gio::File::for_path(gtk_css_path()).monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE) {
        let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        let css2 = css.clone();
        mon.connect_changed(move |_, _, _, _| {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let (css, p2) = (css2.clone(), pending.clone());
            *pending.borrow_mut() = Some(glib::timeout_add_local_once(std::time::Duration::from_millis(200), move || {
                p2.borrow_mut().take();
                load_theme(&css);
            }));
        });
        std::mem::forget(mon);
    }
    let win = gtk4::ApplicationWindow::builder().application(app).default_width(1120).default_height(660).title(tr("Archivos")).build();
    win.add_css_class("owee-files");
    let header = gtk4::HeaderBar::new();
    let back = gtk4::Button::from_icon_name("go-previous-symbolic");
    let fwd = gtk4::Button::from_icon_name("go-next-symbolic");
    back.set_sensitive(false);
    fwd.set_sensitive(false);
    header.pack_start(&back);
    header.pack_start(&fwd);
    let up = gtk4::Button::from_icon_name("go-up-symbolic");
    up.set_tooltip_text(Some(&tr("Subir")));
    header.pack_start(&up);
    // vistas: iconos, lista o columnas (como el Finder)
    let views = gtk4::Box::new(Orientation::Horizontal, 0);
    views.add_css_class("linked");
    let vb: Vec<gtk4::ToggleButton> = [("view-grid-symbolic", "Iconos"), ("view-list-symbolic", "Lista"), ("", "Columnas")]
        .iter()
        .map(|(ic, name)| {
            let t = gtk4::ToggleButton::new();
            if ic.is_empty() { t.set_label("▥") } else { t.set_icon_name(ic) }
            t.set_tooltip_text(Some(&tr(name)));
            views.append(&t);
            t
        })
        .collect();
    for t in &vb[1..] {
        t.set_group(Some(&vb[0]));
    }
    header.pack_start(&views);
    let tb = gtk4::Box::new(Orientation::Vertical, 0);
    let title = gtk4::Label::new(None);
    title.add_css_class("name");
    let path_label = gtk4::Label::new(None);
    path_label.add_css_class("dim");
    path_label.set_ellipsize(gtk4::pango::EllipsizeMode::Start);
    path_label.set_max_width_chars(48);
    tb.append(&title);
    tb.append(&path_label);
    header.set_title_widget(Some(&tb));
    let newf = gtk4::Button::from_icon_name("folder-new-symbolic");
    newf.set_tooltip_text(Some(&tr("Carpeta nueva")));
    header.pack_end(&newf);
    let hid = gtk4::ToggleButton::new();
    hid.set_icon_name("view-reveal-symbolic");
    hid.set_tooltip_text(Some(&tr("Mostrar archivos ocultos")));
    header.pack_end(&hid);
    let split_btn = gtk4::ToggleButton::new();
    split_btn.set_icon_name("view-dual-symbolic");
    split_btn.set_tooltip_text(Some(&format!("{} (F3)", tr("Dividir"))));
    header.pack_end(&split_btn);
    let move_btn = gtk4::Button::from_icon_name("go-jump-symbolic");
    move_btn.set_tooltip_text(Some(&format!("{} (F6)", tr("Mover al otro panel"))));
    move_btn.set_visible(false);
    let copy_btn = gtk4::Button::from_icon_name("edit-copy-symbolic");
    copy_btn.set_tooltip_text(Some(&format!("{} (F5)", tr("Copiar al otro panel"))));
    copy_btn.set_visible(false);
    header.pack_end(&move_btn);
    header.pack_end(&copy_btn);
    win.set_titlebar(Some(&header));
    let panes_box = gtk4::Box::new(Orientation::Horizontal, 0);
    panes_box.set_hexpand(true);
    let prefs = load_prefs();
    let status = gtk4::Label::new(None);
    let shell: S = Rc::new(Shell { win: win.clone(), title, path_label, back: back.clone(), fwd: fwd.clone(), copy_btn: copy_btn.clone(), move_btn: move_btn.clone(), split_btn: split_btn.clone(), mode: Cell::new(prefs.0), zoom: Cell::new(prefs.1), status: status.clone(), panes_box: panes_box.clone(), panes: RefCell::new(vec![]), active: Cell::new(0), hidden: Cell::new(false) });
    let first = new_pane(&shell);
    panes_box.append(&first.borrow().widget);
    shell.panes.borrow_mut().push(first.clone());
    first.borrow().widget.add_css_class("active");
    let root = gtk4::Box::new(Orientation::Horizontal, 0);
    root.append(&sidebar(&shell));
    root.append(&panes_box);
    // pie: número de elementos y zoom del tamaño de los iconos (como el de LibreOffice)
    let footer = gtk4::Box::new(Orientation::Horizontal, 8);
    footer.add_css_class("footer");
    status.add_css_class("dim");
    status.set_xalign(0.0);
    status.set_hexpand(true);
    footer.append(&status);
    let minus = gtk4::Button::with_label("−");
    let plus = gtk4::Button::with_label("+");
    let scale = gtk4::Scale::with_range(Orientation::Horizontal, 32.0, 128.0, 8.0);
    scale.set_value(shell.zoom.get() as f64);
    scale.set_size_request(150, -1);
    scale.set_draw_value(false);
    let pct = gtk4::Label::new(Some(&format!("{} %", shell.zoom.get() * 100 / 64)));
    pct.set_width_chars(6);
    pct.add_css_class("dim");
    for w in [minus.clone().upcast::<gtk4::Widget>(), scale.clone().upcast(), plus.clone().upcast(), pct.clone().upcast()] {
        footer.append(&w);
    }
    {
        let (s, pct) = (shell.clone(), pct.clone());
        let timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        scale.connect_value_changed(move |sc| {
            let z = (sc.value() as i32 / 8) * 8;
            if z == s.zoom.get() {
                return;
            }
            s.zoom.set(z);
            pct.set_text(&format!("{} %", z * 100 / 64));
            // se espera un instante a que el usuario suelte el deslizador antes de rehacer las vistas
            if let Some(id) = timer.borrow_mut().take() {
                id.remove();
            }
            let (s2, t2) = (s.clone(), timer.clone());
            *timer.borrow_mut() = Some(glib::timeout_add_local_once(std::time::Duration::from_millis(180), move || {
                t2.borrow_mut().take();
                save_prefs(&s2);
                refresh_all(&s2);
            }));
        });
        let sc = scale.clone();
        minus.connect_clicked(move |_| sc.set_value((sc.value() - 8.0).max(32.0)));
        let sc = scale.clone();
        plus.connect_clicked(move |_| sc.set_value((sc.value() + 8.0).min(128.0)));
    }
    let outer = gtk4::Box::new(Orientation::Vertical, 0);
    root.set_vexpand(true);
    outer.append(&root);
    outer.append(&footer);
    win.set_child(Some(&outer));
    // los botones de vista reflejan el modo actual y lo cambian
    vb[shell.mode.get() as usize].set_active(true);
    for (i, t) in vb.iter().enumerate() {
        let s = shell.clone();
        t.connect_toggled(move |t| {
            if t.is_active() {
                set_mode(&s, i as u8);
            }
        });
    }
    {
        let s = shell.clone();
        up.connect_clicked(move |_| go_up(&s));
    }
    {
        let s = shell.clone();
        back.connect_clicked(move |_| go_history(&active_pane(&s), -1));
        let s = shell.clone();
        fwd.connect_clicked(move |_| go_history(&active_pane(&s), 1));
        let s = shell.clone();
        newf.connect_clicked(move |_| new_folder(&active_pane(&s)));
        let s = shell.clone();
        hid.connect_toggled(move |t| {
            s.hidden.set(t.is_active());
            refresh_all(&s);
        });
        let s = shell.clone();
        split_btn.connect_toggled(move |t| toggle_split(&s, t.is_active()));
        let s = shell.clone();
        copy_btn.connect_clicked(move |_| to_other_pane(&s, true));
        let s = shell.clone();
        move_btn.connect_clicked(move |_| to_other_pane(&s, false));
    }
    let k = gtk4::EventControllerKey::new();
    k.set_propagation_phase(gtk4::PropagationPhase::Capture);
    {
        let s = shell.clone();
        k.connect_key_pressed(move |_, key, _, state| handle_key(&s, key, state));
    }
    win.add_controller(k);
    shell
}

fn prefs_path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| glib::home_dir().join(".config"));
    base.join("owee").join("files.json")
}

/// (modo de vista, zoom): iconos por defecto; el zoom 64 es el tamaño normal.
fn load_prefs() -> (u8, i32) {
    let v = std::fs::read_to_string(prefs_path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let mode = v.as_ref().and_then(|j| j.get("mode")).and_then(|m| m.as_u64()).filter(|m| *m <= 2).unwrap_or(0) as u8;
    let zoom = v.as_ref().and_then(|j| j.get("zoom")).and_then(|z| z.as_i64()).map(|z| (z as i32).clamp(32, 128)).unwrap_or(64);
    (mode, zoom)
}

fn save_prefs(shell: &S) {
    let _ = std::fs::create_dir_all(prefs_path().parent().unwrap_or(std::path::Path::new(".")));
    let _ = std::fs::write(prefs_path(), serde_json::json!({ "mode": shell.mode.get(), "zoom": shell.zoom.get() }).to_string());
}

fn set_mode(shell: &S, m: u8) {
    if shell.mode.get() == m {
        return;
    }
    shell.mode.set(m);
    save_prefs(shell);
    refresh_all(shell);
}

fn go_up(shell: &S) {
    let b = active_pane(shell);
    if let Some(p) = deepest_dir(&b).parent() {
        show_path(&b, &p, true);
    }
}

fn start_path(arg: Option<String>) -> gio::File {
    arg.map(|a| if a.contains("://") { gio::File::for_uri(&a) } else { gio::File::for_path(a) }).filter(|f| is_remote(f) || f.query_exists(None::<&gio::Cancellable>)).unwrap_or_else(home)
}

/// Carpetas personales de siempre (Documentos, Descargas, Música, Imágenes, Vídeos): los usuarios nuevos ya las traen; a uno antiguo se las crea.
fn ensure_user_dirs() {
    let h = glib::home_dir();
    let conf = h.join(".config").join("user-dirs.dirs");
    if conf.exists() {
        return;
    }
    let dirs = ["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos"];
    for d in dirs {
        let _ = std::fs::create_dir_all(h.join(d));
    }
    let _ = std::fs::create_dir_all(h.join(".config"));
    let _ = std::fs::write(&conf, "XDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_DOCUMENTS_DIR=\"$HOME/Documents\"\nXDG_DOWNLOAD_DIR=\"$HOME/Downloads\"\nXDG_MUSIC_DIR=\"$HOME/Music\"\nXDG_PICTURES_DIR=\"$HOME/Pictures\"\nXDG_VIDEOS_DIR=\"$HOME/Videos\"\n");
}

fn main() -> glib::ExitCode {
    ensure_user_dirs();
    i18n::apply_locale();
    let app = gtk4::Application::builder().application_id("org.oweelinux.Files").flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE).build();
    app.connect_command_line(|app, cl| {
        let args: Vec<String> = cl.arguments().iter().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
        // --new-window: ventana propia (los escritorios son independientes: un escritorio nuevo no debe llevarte a la ventana de otro)
        let new_window = args.iter().any(|a| a == "--new-window");
        let arg = args.into_iter().find(|a| !a.starts_with("--"));
        let existing = SHELL.with(|s| s.borrow().clone());
        let fresh = new_window || existing.is_none();
        let shell = match existing {
            Some(s) if !new_window => s,
            _ => {
                let s = build(app);
                SHELL.with(|c| *c.borrow_mut() = Some(s.clone()));
                s
            }
        };
        // abrir otra carpeta (desde el escritorio, otra app…) lleva el panel activo de la ventana más reciente a ella; sin ruta, a la carpeta personal en una ventana nueva
        if arg.is_some() || fresh {
            show_path(&active_pane(&shell), &start_path(arg), true);
        }
        shell.win.present();
        0.into()
    });
    app.run()
}
