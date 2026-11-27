#!/usr/bin/env python3
"""Iconos del escritorio de OweeLinux: muestra el contenido de la carpeta Escritorio (~/Desktop o la de XDG) sobre el fondo, como en Deepin.
 · Doble clic: abre (carpetas, documentos y lanzadores .desktop). Un clic selecciona; Ctrl+clic selecciona varios.
 · Clic derecho en un hueco: Nueva carpeta, Nuevo documento, Seleccionar todo, Pegar, Actualizar, Ordenar por, Configuración del escritorio, Abrir en terminal, Configuración de pantalla, Establecer fondo.
 · Clic derecho en un icono: Abrir, Copiar, Cortar, Cambiar nombre, Mover a la papelera.
Es una capa de layer-shell POR DEBAJO de las ventanas y por encima del fondo, respeta el panel y no roba el teclado salvo para escribir un nombre. Se apaga en Ajustes → Fondo de pantalla («Mostrar iconos en el escritorio»)."""
import json, os, shutil, subprocess, sys
for d in ("/usr/libexec/owee", os.path.dirname(os.path.abspath(__file__))): sys.path.append(d)
_LS = "/usr/lib/x86_64-linux-gnu/libgtk4-layer-shell.so.0"
if "libgtk4-layer-shell" not in os.environ.get("LD_PRELOAD", "") and os.path.exists(_LS):
    os.environ["LD_PRELOAD"] = (_LS + " " + os.environ.get("LD_PRELOAD", "")).strip(); os.execv(sys.executable, [sys.executable] + sys.argv)
import gi
gi.require_version("Gtk", "4.0"); gi.require_version("Gtk4LayerShell", "1.0")
from gi.repository import Gtk, Gdk, Gio, GLib, GObject, Gtk4LayerShell as LS
os.environ.pop("LD_PRELOAD", None)          # la capa de paneles ya está cargada en ESTE proceso; los programas que lance (terminales, cajas de desarrollo…) no deben heredarla: en otros entornos no existe y escribía un error en cada comando
from owee_i18n import _
import owee_i18n; owee_i18n.apply_direction()

HOME = os.path.expanduser("~"); STATE = os.path.join(os.environ.get("XDG_CONFIG_HOME", os.path.join(HOME, ".config")), "owee", "desktop.json")
SETTINGS = "/usr/libexec/owee/owee_settings.py"
CSS = b"""
window.desk { background: transparent; }
box.desk-root { background-color: rgba(0, 0, 0, 0.012); }          /* casi invisible: GTK siempre pinta y recibe el raton en todo el fondo */
box.desk-item { padding: 6px 4px; border-radius: 10px; background: transparent; }
box.desk-item.sel { background: alpha(#2A9D8F, 0.50); }
box.desk-item:hover { background: alpha(#ffffff, 0.14); }
box.desk-item.sel:hover { background: alpha(#2A9D8F, 0.60); }
box.desk-item:drop(active) { background: alpha(#2A9D8F, 0.65); }
box.desk-rubber { background-color: alpha(#2A9D8F, 0.25); border: 1px solid #2A9D8F; border-radius: 3px; }
label.desk-name { color: #ffffff; font-size: 10pt; text-shadow: 0 1px 3px rgba(0,0,0,0.9), 0 0 2px rgba(0,0,0,0.9); }
image.fc-azul { filter: none; }
image.fc-verde { filter: hue-rotate(-95deg) saturate(1.1); }
image.fc-amarillo { filter: hue-rotate(-160deg) saturate(1.3) brightness(1.1); }
image.fc-naranja { filter: hue-rotate(170deg) saturate(1.3); }
image.fc-rojo { filter: hue-rotate(150deg) saturate(1.2); }
image.fc-violeta { filter: hue-rotate(60deg); }
image.fc-rosa { filter: hue-rotate(115deg) saturate(1.1) brightness(1.1); }
image.fc-gris { filter: grayscale(1); }
label.desk-badge { font-size: 22px; margin-top: 8px; }
button.emo { padding: 5px; margin: 2px; border-radius: 50%; background: alpha(@theme_selected_bg_color, 0.85); }
"""

def desktop_dir():
    try: d = subprocess.run(["xdg-user-dir", "DESKTOP"], capture_output=True, text=True, timeout=3).stdout.strip()
    except Exception: d = ""
    if not d or d == HOME: d = os.path.join(HOME, "Desktop")
    os.makedirs(d, exist_ok=True); return d

def load_state():
    try: d = json.load(open(STATE))
    except (OSError, ValueError): d = {}
    if not isinstance(d, dict): d = {}
    sort = d.get("sort", "name"); pos = d.get("pos", {})
    pos = {k: (int(v[0]), int(v[1])) for k, v in pos.items() if isinstance(v, (list, tuple)) and len(v) == 2} if isinstance(pos, dict) else {}
    return (sort if sort in ("name", "date", "size", "type") else "name"), pos

def load_sort(): return load_state()[0]

def save_state(sort, pos):
    try: os.makedirs(os.path.dirname(STATE), exist_ok=True); json.dump({"sort": sort, "pos": {k: list(v) for k, v in pos.items()}}, open(STATE, "w"))
    except OSError: pass

CELL_W, CELL_H, MARGIN = 100, 112, 10
COLORS = [("azul", _("Azul")), ("verde", _("Verde")), ("amarillo", _("Amarillo")), ("naranja", _("Naranja")), ("rojo", _("Rojo")), ("violeta", _("Violeta")), ("rosa", _("Rosa")), ("gris", _("Gris"))]
BADGES = ["star", "heart", "home", "work", "doc", "music", "pictures", "video", "books", "school", "tools", "laptop", "rocket", "game", "globe", "lock", "cloud", "box", "receipt", "trophy", "flame", "palette", "sprout", "folder"]

def badge_name(e):
    """Insignia dibujada del tema de iconos para un emoji guardado (o None si el tema no la trae)."""
    try: n = "owee-badge-" + BADGES[EMOJIS.index(e)]
    except ValueError: return None
    return n if Gtk.IconTheme.get_for_display(Gdk.Display.get_default()).has_icon(n) else None
EMOJIS = ["⭐", "❤️", "🏠", "💼", "📄", "🎵", "🖼️", "🎬", "📚", "🎓", "🛠️", "💻", "🚀", "🎮", "🌐", "🔒", "☁️", "📦", "🧾", "🏆", "🔥", "🎨", "🌱", "🗂️"]

class DeskItem(Gtk.Box):
    """Un icono del escritorio: su ruta, si está seleccionado y su celda en la cuadrícula."""
    def __init__(self, path, sel_cb):
        super().__init__(orientation=Gtk.Orientation.VERTICAL, spacing=4, width_request=CELL_W - 8); self.add_css_class("desk-item"); self.path = path; self.cell = (0, 0); self.selected = False
    def is_selected(self): return self.selected
    def set_selected(self, v):
        self.selected = v
        (self.add_css_class if v else self.remove_css_class)("sel")

def unique(d, name, ext=""):
    n, i = name + ext, 2
    while os.path.exists(os.path.join(d, n)): n = f"{name} {i}{ext}"; i += 1
    return os.path.join(d, n)

def choose_app(path):
    """«Abrir con…»: lista las aplicaciones que entienden ese tipo de archivo y abre con la que se elija."""
    f = Gio.File.new_for_path(path)
    try: ctype = f.query_info("standard::content-type", 0, None).get_content_type()
    except GLib.Error: ctype = "application/octet-stream"
    if not Gio.AppInfo.get_all_for_type(ctype) and not Gio.AppInfo.get_recommended_for_type(ctype):
        subprocess.Popen(["notify-send", "-i", "dialog-information", _("No hay una aplicación para este tipo de archivo"), _("Instala una desde la Tienda de aplicaciones")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); return
    dlg = Gtk.AppChooserDialog.new_for_content_type(None, 0, ctype); dlg.set_title(_("Abrir con…")); dlg.set_modal(False)
    def resp(d, r):
        if r == Gtk.ResponseType.OK:
            ai = d.get_app_info()
            if ai: ai.launch([f], None)
        d.destroy()
    dlg.connect("response", resp); dlg.present()

def open_path(path, ask=False):
    """Abre con la aplicación predeterminada de ese tipo (carpetas: Archivos (Nautilus); texto y código: Editor de texto; vídeo y música: mpv; etc., ver /etc/xdg/mimeapps.list). Los lanzadores .desktop se ejecutan.
    Si el tipo no tiene aplicación predeterminada (o se pide «Abrir con…») se muestra la lista de las que lo entienden."""
    if ask: choose_app(path); return
    if os.path.isdir(path) and os.path.exists("/usr/libexec/owee/owee-files"):        # carpetas: ventana propia de Archivos en ESTE escritorio (los escritorios son independientes)
        try: subprocess.Popen(["/usr/libexec/owee/owee-files", "--new-window", path], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True); return
        except OSError: pass
    try:
        if path.endswith(".desktop"):
            ai = Gio.DesktopAppInfo.new_from_filename(path)
            if ai: ai.launch([], None); return
        f = Gio.File.new_for_path(path); info = f.query_info("standard::content-type", 0, None); ai = Gio.AppInfo.get_default_for_type(info.get_content_type(), False)
        if ai: ai.launch([f], None); return
    except GLib.Error as e: print("[icons] sin aplicación predeterminada:", e, flush=True)
    if os.path.isdir(path):
        try: subprocess.Popen(["/usr/libexec/owee/owee-files", "--new-window", path], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True); return
        except OSError: pass
    choose_app(path)

def settings(page=""):
    env = dict(os.environ); env["OWEE_PAGE"] = page
    subprocess.Popen([SETTINGS], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)

class Desk(Gtk.Application):
    def __init__(self): super().__init__(application_id="org.oweelinux.DesktopIcons"); self.cut = []; self.sort, self.pos = load_state(); self.items = []; self.rows = 6

    def do_activate(self):
        if self.get_windows(): return
        self.dir = desktop_dir(); prov = Gtk.CssProvider(); prov.load_from_data(CSS)
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), prov, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        w = self.win = Gtk.ApplicationWindow(application=self, decorated=False); w.add_css_class("desk")
        LS.init_for_window(w); LS.set_layer(w, LS.Layer.BOTTOM); LS.set_namespace(w, "owee-desktop-icons")
        for e in (LS.Edge.TOP, LS.Edge.BOTTOM, LS.Edge.LEFT, LS.Edge.RIGHT): LS.set_anchor(w, e, True)
        LS.set_keyboard_mode(w, LS.KeyboardMode.NONE if os.environ.get("OWEE_KBD") == "none" else LS.KeyboardMode.ON_DEMAND)          # con teclado: flechas para moverse entre iconos, Intro abre, F2 renombra, Supr a la papelera
        self.fixed = Gtk.Fixed(hexpand=True, vexpand=True)
        self.root = Gtk.Box(hexpand=True, vexpand=True, css_classes=["desk-root"]); self.root.append(self.fixed); w.set_child(self.root)
        bg = Gtk.GestureClick(button=3); bg.connect("pressed", self.on_bg_menu); self.root.add_controller(bg)
        bgdt = Gtk.DropTarget.new(Gdk.FileList, Gdk.DragAction.MOVE | Gdk.DragAction.COPY); bgdt.connect("drop", lambda t, v, x, y: self.on_drop(t, v, self.dir, x, y)); self.root.add_controller(bgdt)     # soltar archivos de otras apps en el escritorio
        bl = Gtk.GestureClick(button=1); bl.connect("pressed", lambda g, n, x, y: self.on_bg_left(x, y)); self.root.add_controller(bl)
        # selección arrastrando un rectángulo sobre el fondo (con Ctrl se suma a lo ya seleccionado)
        self.rubber = Gtk.Box(css_classes=["desk-rubber"], can_target=False); self.rubber.set_visible(False); self.fixed.put(self.rubber, 0, 0); self.rb_on = False
        rb = Gtk.GestureDrag(button=1); rb.connect("drag-begin", self.rb_begin); rb.connect("drag-update", self.rb_update); rb.connect("drag-end", self.rb_end); self.root.add_controller(rb)
        self.build_actions(); self.reload()
        kc = Gtk.EventControllerKey(); kc.connect("key-pressed", self.on_key); w.add_controller(kc)
        try: self.mon = Gio.File.new_for_path(self.dir).monitor_directory(Gio.FileMonitorFlags.NONE, None); self.mon.connect("changed", lambda *a: GLib.idle_add(self.reload))
        except GLib.Error: pass
        w.present(); w.realize()
        try: w.get_surface().connect("layout", lambda s, wd, ht: self.fit(ht))
        except Exception: pass
        GLib.timeout_add(800, lambda: (self.fit(self.root.get_height()), False)[1])

    # --- lista
    def fit(self, height):
        rows = max(1, (height - 2 * MARGIN) // CELL_H)
        if rows != self.rows: self.rows = rows; self.reload()

    def entries(self):
        out = []
        try: names = [n for n in os.listdir(self.dir) if not n.startswith(".")]
        except OSError: names = []
        for n in names:
            p = os.path.join(self.dir, n)
            try: st = os.stat(p)
            except OSError: continue
            out.append((n, p, os.path.isdir(p), st.st_mtime, st.st_size))
        key = {"name": lambda e: (not e[2], e[0].lower()), "date": lambda e: (not e[2], -e[3]), "size": lambda e: (not e[2], -e[4]), "type": lambda e: (not e[2], os.path.splitext(e[0])[1].lower(), e[0].lower())}[self.sort]
        return sorted(out, key=key)

    def icon_for(self, path):
        if path.endswith(".desktop"):
            ai = Gio.DesktopAppInfo.new_from_filename(path)
            if ai and ai.get_icon(): return ai.get_icon(), ai.get_name()
        try:
            info = Gio.File.new_for_path(path).query_info("standard::icon,standard::display-name", 0, None); return info.get_icon(), info.get_display_name()
        except GLib.Error: return Gio.ThemedIcon.new("text-x-generic"), os.path.basename(path)

    def folder_style(self, path):
        """(color, emoji) guardados en los metadatos de la carpeta (los mismos que usa Archivos)."""
        try: info = Gio.File.new_for_path(path).query_info("metadata::owee-color,metadata::owee-icon", 0, None)
        except GLib.Error: return "", ""
        return info.get_attribute_string("metadata::owee-color") or "", info.get_attribute_string("metadata::owee-icon") or ""

    # --- cuadrícula: cada icono ocupa una celda; la celda se recuerda por nombre y se cambia arrastrando el icono a otro sitio
    def cell_xy(self, cell): return MARGIN + cell[0] * CELL_W, MARGIN + cell[1] * CELL_H

    def cell_at(self, x, y): return (max(0, int((x - MARGIN) // CELL_W)), max(0, min(self.rows - 1, int((y - MARGIN) // CELL_H))))

    def free_cell(self, used, want=None):
        """La celda pedida si está libre; si no, la libre más cercana (o la primera libre columna a columna)."""
        if want is not None and want[1] < self.rows:
            if want not in used: return want
            for d in range(1, 40):
                for dc in range(-d, d + 1):
                    for dr in range(-d, d + 1):
                        c = (want[0] + dc, want[1] + dr)
                        if max(abs(dc), abs(dr)) == d and c[0] >= 0 and 0 <= c[1] < self.rows and c not in used: return c
        col = 0
        while True:
            for r in range(self.rows):
                if (col, r) not in used: return (col, r)
            col += 1

    def reload(self):
        c = self.fixed.get_first_child()
        while c is not None:
            nxt = c.get_next_sibling()
            if c is not self.rubber: self.fixed.remove(c)                       # la banda de selección se queda
            c = nxt
        self.items = []; used = set(); placed = set(); entries = self.entries(); names = {n for n, *_r in entries}
        self.pos = {k: v for k, v in self.pos.items() if k in names}                     # lo que ya no existe se olvida
        for n, p, isdir, _m, _s in entries:
            if n in self.pos and tuple(self.pos[n]) not in used: used.add(tuple(self.pos[n]))
        for n, p, isdir, _m, _s in entries:
            icon, label = self.icon_for(p)
            if p.endswith(".desktop") and label: shown = label
            else: shown = n
            item = DeskItem(p, None)
            img = Gtk.Image(gicon=icon, pixel_size=56); badge = None
            if isdir:
                color, emoji = self.folder_style(p)
                EN = {"azul": "blue", "verde": "green", "amarillo": "yellow", "naranja": "orange", "rojo": "red", "violeta": "violet", "rosa": "pink", "gris": "grey"}
                if color in EN and Gtk.IconTheme.get_for_display(Gdk.Display.get_default()).has_icon("folder-" + EN[color]): img.set_from_icon_name("folder-" + EN[color])      # carpeta de color del tema (Papirus)
                elif color: img.add_css_class("fc-" + color)
                if emoji:
                    bn = badge_name(emoji)
                    badge = Gtk.Image(icon_name=bn, pixel_size=22, margin_top=14, can_target=False) if bn else Gtk.Label(label=emoji, css_classes=["desk-badge"], can_target=False)
            if badge is not None:
                ov = Gtk.Overlay(child=img); ov.add_overlay(badge); item.append(ov)
            else: item.append(img)
            item.append(Gtk.Label(label=shown, wrap=True, wrap_mode=2, lines=2, ellipsize=3, max_width_chars=11, justify=Gtk.Justification.CENTER, css_classes=["desk-name"]))
            cell = tuple(self.pos[n]) if n in self.pos else None
            if cell is None or cell[1] >= self.rows or cell in placed:
                cell = self.free_cell(used, cell)
                used.add(cell)
            placed.add(cell)
            item.cell = cell; item.name_key = n
            self.fixed.put(item, *self.cell_xy(cell)); self.items.append(item)
            lc = Gtk.GestureClick(button=1); lc.connect("pressed", lambda g, np, x, y, c=item: self.on_item_click(g, np, c)); item.add_controller(lc)
            rc = Gtk.GestureClick(button=3); rc.connect("pressed", lambda g, n_, x, y, c=item: self.on_item_menu(c, x, y)); item.add_controller(rc)
            ds = Gtk.DragSource(actions=Gdk.DragAction.COPY | Gdk.DragAction.MOVE); ds.connect("prepare", lambda src, x, y, c=item: self.drag_prepare(c))
            ds.connect("drag-begin", lambda src, drag, ic=img: (os.environ.get("OWEE_DEBUG") and print("[icons] drag-begin", flush=True), src.set_icon(Gtk.WidgetPaintable.new(ic), 28, 28)))
            ds.connect("drag-end", lambda src, drag, ok: os.environ.get("OWEE_DEBUG") and print("[icons] drag-end", ok, flush=True)); item.add_controller(ds)      # arrastrar a una carpeta, a otra app (Kate, VS Code…) o a otro sitio del escritorio
            if isdir:
                dt = Gtk.DropTarget.new(Gdk.FileList, Gdk.DragAction.MOVE | Gdk.DragAction.COPY); dt.set_preload(False)
                dt.connect("drop", lambda t, v, x, y, d=p: self.on_drop(t, v, d)); item.add_controller(dt)                                     # soltar archivos o carpetas DENTRO de esta carpeta
        return False

    # --- selección (propia: los iconos viven en una cuadrícula libre, no en una lista)
    def on_item_click(self, gesture, n_press, item):
        ctrl = bool(gesture.get_current_event_state() & Gdk.ModifierType.CONTROL_MASK)
        # NO se reclama la secuencia: si no, el arrastre del icono (DragSource) nunca empezaría
        if n_press >= 2: open_path(item.path); return
        if ctrl: item.set_selected(not item.selected)
        elif not item.selected: self.unselect_all(); item.set_selected(True)

    def unselect_all(self):
        for i in self.items: i.set_selected(False)

    def select_all(self):
        for i in self.items: i.set_selected(True)

    def get_selected_children(self): return [i for i in self.items if i.selected]

    def drag_prepare(self, child):
        if os.environ.get("OWEE_DEBUG"): print("[icons] prepare", child.path, flush=True)
        if not child.is_selected(): self.unselect_all(); child.set_selected(True)
        files = [Gio.File.new_for_path(p) for p in self.selected()]
        return Gdk.ContentProvider.new_for_value(GObject.Value(Gdk.FileList, Gdk.FileList.new_from_list(files))) if files else None

    def on_drop(self, target, value, dstdir, x=None, y=None):
        """Soltar archivos sobre una carpeta o sobre el fondo: se mueven (arrastre normal) o se copian (Ctrl); lo que ya está ahí o una carpeta dentro de sí misma se ignora."""
        if os.environ.get("OWEE_DEBUG"): print("[icons] drop en", dstdir, [f.get_path() for f in value.get_files()], flush=True)
        # soltar iconos del propio escritorio sobre el fondo = ponerlos en esa celda (con Ctrl se copian, como siempre)
        files = [f.get_path() for f in value.get_files() if f.get_path()]
        if x is not None and files and all(os.path.dirname(os.path.abspath(f)) == os.path.abspath(self.dir) for f in files):
            try: copying = target.get_current_drop().get_selected_action() == Gdk.DragAction.COPY
            except Exception: copying = False
            if not copying: self.place(files, x, y); return True
        try: move = target.get_current_drop().get_selected_action() == Gdk.DragAction.MOVE
        except Exception: move = True
        for f in value.get_files():
            src = f.get_path()
            if not src or not os.path.exists(src) or os.path.dirname(os.path.abspath(src)) == os.path.abspath(dstdir): continue
            if os.path.isdir(src) and (os.path.abspath(dstdir) + os.sep).startswith(os.path.abspath(src) + os.sep): continue
            dst = os.path.join(dstdir, os.path.basename(src))
            if os.path.exists(dst): base, ext = os.path.splitext(os.path.basename(src)); dst = unique(dstdir, base, ext) if os.path.isfile(src) else unique(dstdir, os.path.basename(src))
            try: shutil.move(src, dst) if move else (subprocess.run(["cp", "-a", src, dst], check=True))
            except (OSError, subprocess.CalledProcessError) as e: print("[icons] soltar:", e, flush=True)
        GLib.idle_add(self.reload); return True

    # --- rectángulo de selección
    def over_item(self, x, y):
        w = self.root.pick(x, y, Gtk.PickFlags.DEFAULT)
        while w is not None:
            if isinstance(w, DeskItem): return True
            w = w.get_parent()
        return False

    def rb_begin(self, g, x, y):
        self.rb_on = not self.over_item(x, y)
        if not self.rb_on: return
        self.rb_start = (x, y); ctrl = bool(g.get_current_event_state() & Gdk.ModifierType.CONTROL_MASK)
        self.rb_base = {i.path for i in self.items if i.selected} if ctrl else set()
        if not ctrl: self.unselect_all()

    def rb_update(self, g, dx, dy):
        if not self.rb_on: return
        sx, sy = self.rb_start; x0, y0, x1, y1 = min(sx, sx + dx), min(sy, sy + dy), max(sx, sx + dx), max(sy, sy + dy)
        if x1 - x0 < 4 and y1 - y0 < 4: return
        self.rubber.set_size_request(int(x1 - x0), int(y1 - y0)); self.fixed.move(self.rubber, x0, y0); self.rubber.set_visible(True)
        for i in self.items:
            ok, r = i.compute_bounds(self.fixed)
            hit = ok and r.get_x() < x1 and r.get_x() + r.get_width() > x0 and r.get_y() < y1 and r.get_y() + r.get_height() > y0
            i.set_selected(hit or i.path in self.rb_base)

    def rb_end(self, g, dx, dy):
        self.rb_on = False; self.rubber.set_visible(False)

    # --- moverse con las flechas: el icono más cercano en esa dirección
    def move_sel(self, keyval):
        sel = [i for i in self.items if i.selected]
        if not self.items: return
        if not sel: self.unselect_all(); self.items[0].set_selected(True); return
        cur = sel[0]; best = None
        for i in self.items:
            if i is cur: continue
            dc, dr = i.cell[0] - cur.cell[0], i.cell[1] - cur.cell[1]
            if keyval == Gdk.KEY_Right and dc > 0: k = (dc, abs(dr))
            elif keyval == Gdk.KEY_Left and dc < 0: k = (-dc, abs(dr))
            elif keyval == Gdk.KEY_Down and dr > 0: k = (dr, abs(dc))
            elif keyval == Gdk.KEY_Up and dr < 0: k = (-dr, abs(dc))
            else: continue
            if best is None or k < best[0]: best = (k, i)
        if best: self.unselect_all(); best[1].set_selected(True)

    def place(self, files, x, y):
        """Pone los iconos arrastrados en la celda bajo el puntero (los demás seleccionados se colocan a continuación, columna a columna)."""
        used = {tuple(i.cell) for i in self.items if i.path not in files}
        want = self.cell_at(x - 40, y - 30)
        for f in files:
            c = self.free_cell(used, want); used.add(c); self.pos[os.path.basename(f)] = c
            want = (c[0], c[1] + 1) if c[1] + 1 < self.rows else (c[0] + 1, 0)
        save_state(self.sort, self.pos); self.reload()

    def set_style(self, color=None, emoji=None):
        for p in [c.path for c in self.get_selected_children() if os.path.isdir(c.path)]:
            f = Gio.File.new_for_path(p)
            try:
                if color is not None: f.set_attribute_string("metadata::owee-color", "" if color == "azul" else color, 0, None)
                if emoji is not None: f.set_attribute_string("metadata::owee-icon", emoji, 0, None)
            except GLib.Error as e: print("[icons] estilo de carpeta:", e, flush=True)
        self.reload()

    def pick_emoji(self):
        d = Gtk.Window(title=_("Icono de la carpeta"), default_width=330, resizable=False, icon_name="folder"); g = Gtk.Grid(margin_top=14, margin_bottom=14, margin_start=14, margin_end=14, row_spacing=4, column_spacing=4)
        for i, e in enumerate(EMOJIS):
            b = Gtk.Button(css_classes=["emo", "flat"]); bn = badge_name(e); (b.set_child(Gtk.Image(icon_name=bn, pixel_size=20)) if bn else b.set_label(e)); b.connect("clicked", lambda _b, e=e: (self.set_style(emoji=e), d.close())); g.attach(b, i % 6, i // 6, 1, 1)
        rm = Gtk.Button(label=_("Quitar"), halign=Gtk.Align.END, margin_top=8); rm.connect("clicked", lambda _b: (self.set_style(emoji=""), d.close())); g.attach(rm, 0, 4, 6, 1)
        d.set_child(g); d.present()

    def on_key(self, ctl, keyval, keycode, state):
        ctrl = bool(state & Gdk.ModifierType.CONTROL_MASK)
        if keyval in (Gdk.KEY_Left, Gdk.KEY_Right, Gdk.KEY_Up, Gdk.KEY_Down): self.move_sel(keyval)
        elif ctrl and (state & Gdk.ModifierType.SHIFT_MASK) and keyval in (Gdk.KEY_n, Gdk.KEY_N): self.new_item(True)
        elif ctrl and (state & Gdk.ModifierType.ALT_MASK) and keyval in (Gdk.KEY_n, Gdk.KEY_N): self.new_item(False)
        elif keyval == Gdk.KEY_F2: self.rename()
        elif keyval in (Gdk.KEY_Return, Gdk.KEY_KP_Enter): [open_path(c.path) for c in self.get_selected_children()]
        elif keyval == Gdk.KEY_Delete: self.trash()
        elif ctrl and keyval in (Gdk.KEY_c, Gdk.KEY_C): self.copy(False)
        elif ctrl and keyval in (Gdk.KEY_x, Gdk.KEY_X): self.copy(True)
        elif ctrl and keyval in (Gdk.KEY_v, Gdk.KEY_V): self.paste()
        elif ctrl and keyval in (Gdk.KEY_a, Gdk.KEY_A): self.select_all()
        else: return False
        return True

    # --- acciones y menús
    def act(self, name, fn, state=None):
        a = Gio.SimpleAction.new(name, None) if state is None else Gio.SimpleAction.new_stateful(name, GLib.VariantType.new("s"), GLib.Variant.new_string(state))
        a.connect("activate" if state is None else "change-state", fn); self.win.add_action(a)

    def build_actions(self):
        self.act("new-folder", lambda *a: self.new_item(True)); self.act("new-text", lambda *a: self.new_item(False))
        self.act("select-all", lambda *a: self.select_all()); self.act("paste", lambda *a: self.paste()); self.act("refresh", lambda *a: self.reload())
        self.act("sort", self.on_sort, self.sort)
        self.act("desk-settings", lambda *a: settings("fondo")); self.act("display-settings", lambda *a: settings("pantalla")); self.act("wallpaper", lambda *a: settings("fondo"))
        self.act("terminal", lambda *a: subprocess.Popen(["foot", "-D", self.dir], start_new_session=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
        self.act("open", lambda *a: [open_path(c.path) for c in self.get_selected_children()]); self.act("open-with", lambda *a: [open_path(c.path, True) for c in self.get_selected_children()[:1]]); self.act("copy", lambda *a: self.copy(False)); self.act("cut", lambda *a: self.copy(True))
        self.act("rename", lambda *a: self.rename()); self.act("trash", lambda *a: self.trash())
        a = Gio.SimpleAction.new("fcolor", GLib.VariantType.new("s")); a.connect("activate", lambda act, v: self.set_style(color=v.get_string())); self.win.add_action(a)
        self.act("ficon", lambda *a: self.pick_emoji())
        for n, fn in (("new-folder", lambda *a: self.new_item(True)), ("new-text", lambda *a: self.new_item(False))):          # atajos globales de labwc: gapplication action org.oweelinux.DesktopIcons new-folder
            ac = Gio.SimpleAction.new(n, None); ac.connect("activate", fn); self.add_action(ac)

    def bg_model(self):
        m = Gio.Menu(); m.append(_("Nueva carpeta"), "win.new-folder")
        doc = Gio.Menu(); doc.append(_("Documento de texto"), "win.new-text"); m.append_submenu(_("Nuevo documento"), doc)
        s1 = Gio.Menu(); s1.append(_("Seleccionar todo"), "win.select-all"); s1.append(_("Pegar"), "win.paste"); s1.append(_("Actualizar"), "win.refresh"); m.append_section(None, s1)
        srt = Gio.Menu()
        for k, t in (("name", _("Nombre")), ("date", _("Fecha de modificación")), ("size", _("Tamaño")), ("type", _("Tipo"))): srt.append(t, f"win.sort::{k}")
        s2 = Gio.Menu(); s2.append_submenu(_("Ordenar por"), srt); s2.append(_("Configuración del escritorio"), "win.desk-settings"); m.append_section(None, s2)
        s3 = Gio.Menu(); s3.append(_("Abrir en terminal"), "win.terminal"); s3.append(_("Configuración de pantalla"), "win.display-settings"); s3.append(_("Establecer fondo"), "win.wallpaper"); m.append_section(None, s3)
        return m

    def item_model(self):
        m = Gio.Menu(); m.append(_("Abrir"), "win.open"); m.append(_("Abrir con…"), "win.open-with")
        s = Gio.Menu(); s.append(_("Copiar"), "win.copy"); s.append(_("Cortar"), "win.cut"); m.append_section(None, s)
        s = Gio.Menu(); s.append(_("Cambiar nombre"), "win.rename"); s.append(_("Mover a la papelera"), "win.trash"); m.append_section(None, s)
        if any(os.path.isdir(c.path) for c in self.get_selected_children()):
            col = Gio.Menu()
            for k, name in COLORS:
                it = Gio.MenuItem.new(name, None); it.set_action_and_target_value("win.fcolor", GLib.Variant.new_string(k)); col.append_item(it)
            s = Gio.Menu(); s.append_submenu(_("Color de la carpeta"), col); s.append(_("Icono de la carpeta") + "…", "win.ficon"); m.append_section(None, s)
        return m

    def popup(self, model, parent, x, y):
        LS.set_keyboard_mode(self.win, LS.KeyboardMode.ON_DEMAND)
        pop = Gtk.PopoverMenu.new_from_model(model); pop.set_parent(parent); pop.set_has_arrow(False); pop.set_halign(Gtk.Align.START)
        r = Gdk.Rectangle(); r.x, r.y, r.width, r.height = int(x), int(y), 1, 1; pop.set_pointing_to(r)
        pop.connect("closed", lambda p: (LS.set_keyboard_mode(self.win, LS.KeyboardMode.ON_DEMAND), GLib.idle_add(p.unparent)))
        pop.popup()

    def on_bg_menu(self, g, n, x, y): self.unselect_all(); self.popup(self.bg_model(), self.root, x, y)
    def on_bg_left(self, x, y):
        if not self.over_item(x, y): self.unselect_all()
    def on_item_menu(self, child, x, y):
        if not child.is_selected(): self.unselect_all(); child.set_selected(True)
        self.popup(self.item_model(), child, x, y)
    def on_sort(self, action, value): self.sort = value.get_string(); action.set_state(value); self.pos = {}; save_state(self.sort, self.pos); self.reload()      # ordenar recoloca todo en cuadrícula

    # --- operaciones con archivos
    def new_item(self, folder):
        p = unique(self.dir, _("Nueva carpeta") if folder else _("Documento de texto"), "" if folder else ".txt")
        try: os.mkdir(p) if folder else open(p, "w").close()
        except OSError as e: print("[icons]", e, flush=True); return
        self.reload(); GLib.timeout_add(300, lambda: (self.ask_name(p), False)[1])

    def selected(self): return [c.path for c in self.get_selected_children()]

    def ask_name(self, path):
        d = Gtk.Window(title=_("Cambiar nombre"), default_width=380, resizable=False, icon_name="folder"); b = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10, margin_top=14, margin_bottom=14, margin_start=14, margin_end=14)
        e = Gtk.Entry(text=os.path.basename(path)); b.append(e); ok = Gtk.Button(label=_("Aceptar"), css_classes=["suggested-action"], halign=Gtk.Align.END); b.append(ok); d.set_child(b)
        def done(*_a):
            new = e.get_text().strip().replace("/", "")
            if new and new != os.path.basename(path):
                dst = os.path.join(self.dir, new)
                if not os.path.exists(dst):
                    try: os.rename(path, dst)
                    except OSError as ex: print("[icons]", ex, flush=True)
            d.close(); self.reload()
        ok.connect("clicked", done); e.connect("activate", done); d.present(); e.grab_focus(); e.select_region(0, len(os.path.splitext(os.path.basename(path))[0]))

    def rename(self):
        s = self.selected()
        if s: self.ask_name(s[0])

    def trash(self):
        for p in self.selected():
            try: Gio.File.new_for_path(p).trash(None)
            except GLib.Error as e: print("[icons] papelera:", e, flush=True)
        self.reload()

    def copy(self, cut):
        files = [Gio.File.new_for_path(p) for p in self.selected()]
        if not files: return
        self.cut = self.selected() if cut else []
        self.win.get_clipboard().set_content(Gdk.ContentProvider.new_for_value(GObject.Value(Gdk.FileList, Gdk.FileList.new_from_list(files))))

    def paste(self):
        cb = self.win.get_clipboard()
        def got(c, res):
            try: fl = c.read_value_finish(res)
            except GLib.Error: return
            for f in fl.get_files():
                src = f.get_path()
                if not src: continue
                dst = unique(self.dir, os.path.splitext(os.path.basename(src))[0] if os.path.isfile(src) else os.path.basename(src), os.path.splitext(src)[1] if os.path.isfile(src) else "") if os.path.exists(os.path.join(self.dir, os.path.basename(src))) else os.path.join(self.dir, os.path.basename(src))
                try:
                    if src in self.cut: os.rename(src, dst) if os.stat(src).st_dev == os.stat(self.dir).st_dev else subprocess.run(["mv", src, dst])
                    else: subprocess.run(["cp", "-a", src, dst])
                except OSError as e: print("[icons] pegar:", e, flush=True)
            self.cut = []; self.reload()
        cb.read_value_async(Gdk.FileList, GLib.PRIORITY_DEFAULT, None, got)

if __name__ == "__main__": sys.exit(Desk().run([]))
