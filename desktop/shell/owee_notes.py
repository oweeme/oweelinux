#!/usr/bin/env python3
"""Notas adhesivas de OweeLinux: cada nota es una ventana pequeña de color; lo que escribes se guarda solo (cada pausa al teclear y al cerrar) en
~/.local/share/owee/notas/notas.json, con copia de seguridad de la versión anterior, así que no se pierde ni con un apagado brusco.
Uso: owee-notes   (abre todas tus notas; si ya está abierta, crea una nueva)."""
import json, os, sys, time, uuid
import gi
gi.require_version("Gtk", "4.0"); gi.require_version("Gdk", "4.0")
from gi.repository import Gtk, Gdk, GLib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
try: from owee_i18n import _
except Exception:
    def _(s): return s

DIR = os.path.join(os.environ.get("XDG_DATA_HOME", os.path.expanduser("~/.local/share")), "owee", "notas")
FILE = os.path.join(DIR, "notas.json")
COLORS = {"amarillo": ("#F7E27A", "#2b2500"), "verde": ("#A8E0A0", "#10300c"), "azul": ("#9CCBF2", "#0b2540"), "rosa": ("#F5A9C4", "#400f24"), "gris": ("#D5D8DA", "#1f2326")}


def load():
    for f in (FILE, FILE + ".bak"):
        try:
            d = json.load(open(f, encoding="utf-8"))
            if isinstance(d, list): return d
        except (OSError, ValueError): pass
    return []


def save(notes):
    os.makedirs(DIR, exist_ok=True)
    tmp = FILE + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(notes, f, ensure_ascii=False); f.flush(); os.fsync(f.fileno())
    try: os.replace(FILE, FILE + ".bak")
    except OSError: pass
    os.replace(tmp, FILE)


class App(Gtk.Application):
    def __init__(self):
        super().__init__(application_id="org.oweelinux.Notes")
        self.notes = []; self.wins = {}; self.timer = 0; self.css = Gtk.CssProvider()

    def do_startup(self):
        Gtk.Application.do_startup(self)
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), self.css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION + 1)
        self.css.load_from_data("".join(f"window.nota-{k} {{ background: {bg}; color: {fg}; }} window.nota-{k} textview, window.nota-{k} text {{ background: transparent; color: {fg}; }} "
                                        f"window.nota-{k} headerbar {{ background: {bg}; color: {fg}; box-shadow: none; border: none; }} window.nota-{k} headerbar button {{ color: {fg}; }} "
                                        f"button.sw-{k} {{ background: {bg}; background-image: none; min-width: 20px; min-height: 20px; border-radius: 999px; padding: 0; border: 2px solid rgba(0,0,0,0.45); box-shadow: none; }} button.sw-{k}:hover {{ border-color: rgba(0,0,0,0.9); }} " for k, (bg, fg) in COLORS.items()).encode())

    def do_activate(self):
        if not self.notes:
            self.notes = load()
            for n in self.notes: self.open_note(n)
            if self.notes: return
        self.new_note()

    def new_note(self):
        n = {"id": uuid.uuid4().hex, "text": "", "color": "amarillo", "w": 300, "h": 300, "t": int(time.time())}
        self.notes.append(n); self.open_note(n); self.changed(now=True)

    def open_note(self, n):
        win = Gtk.ApplicationWindow(application=self, default_width=n.get("w", 300), default_height=n.get("h", 300), title=_("Nota"))
        win.set_icon_name("accessories-text-editor")
        hb = Gtk.HeaderBar(show_title_buttons=False)
        add = Gtk.Button(icon_name="list-add-symbolic", tooltip_text=_("Nota nueva")); add.connect("clicked", lambda *_a: self.new_note()); hb.pack_start(add)
        dele = Gtk.Button(icon_name="user-trash-symbolic", tooltip_text=_("Borrar esta nota")); dele.connect("clicked", lambda *_a: self.delete(n, win)); hb.pack_end(dele)
        cb = Gtk.Box(spacing=4, valign=Gtk.Align.CENTER)
        for k in COLORS:
            b = Gtk.Button(css_classes=[f"sw-{k}"], tooltip_text=k.capitalize()); b.connect("clicked", lambda _b, k=k: self.recolor(n, win, k)); cb.append(b)
        hb.pack_end(cb); win.set_titlebar(hb)
        tv = Gtk.TextView(wrap_mode=Gtk.WrapMode.WORD_CHAR, left_margin=10, right_margin=10, top_margin=8, bottom_margin=8, vexpand=True)
        buf = tv.get_buffer(); buf.set_text(n.get("text", ""))
        buf.connect("changed", lambda b: (n.__setitem__("text", b.get_text(b.get_start_iter(), b.get_end_iter(), False)), self.changed()))
        win.set_child(Gtk.ScrolledWindow(child=tv)); self.recolor(n, win, n.get("color", "amarillo"), save_now=False)
        win.connect("close-request", lambda w: (n.update(w=w.get_width(), h=w.get_height()), self.changed(now=True), self.wins.pop(n["id"], None), False)[-1])
        self.wins[n["id"]] = win; win.present()
        if not n.get("text"): tv.grab_focus()

    def recolor(self, n, win, k, save_now=True):
        for c in COLORS: win.remove_css_class(f"nota-{c}")
        win.add_css_class(f"nota-{k}"); n["color"] = k
        if save_now: self.changed()

    def delete(self, n, win):
        if n.get("text", "").strip():
            d = Gtk.AlertDialog(message=_("¿Borrar esta nota?"), detail=_("El texto se perderá."), buttons=[_("Cancelar"), _("Borrar")], cancel_button=0, default_button=0)
            d.choose(win, None, lambda dlg, res: self._del(n, win) if self._choice(dlg, res) == 1 else None)
        else: self._del(n, win)

    @staticmethod
    def _choice(dlg, res):
        try: return dlg.choose_finish(res)
        except GLib.Error: return 0

    def _del(self, n, win):
        self.notes = [x for x in self.notes if x["id"] != n["id"]]; self.wins.pop(n["id"], None); self.changed(now=True); win.destroy()

    def changed(self, now=False):
        if self.timer: GLib.source_remove(self.timer); self.timer = 0
        if now: self.flush()
        else: self.timer = GLib.timeout_add(600, self.flush)

    def flush(self):
        self.timer = 0
        for i, w in self.wins.items():
            n = next((x for x in self.notes if x["id"] == i), None)
            if n: n["w"], n["h"] = w.get_width(), w.get_height()
        try: save(self.notes)
        except OSError as e: print("owee-notes: no se pudo guardar:", e, file=sys.stderr)
        return False


if __name__ == "__main__":
    sys.exit(App().run([sys.argv[0]]))
