"""Ajustes del Dock: se guardan en ~/.config/owee/dock.json y el Dock los aplica al instante (vigila ese archivo)."""
import json, os
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib
from .base import Page, page_box, scrolled, heading, row, switch, slider
from owee_i18n import _

PATH = os.path.join(os.environ.get("XDG_CONFIG_HOME", os.path.expanduser("~/.config")), "owee", "dock.json")
DEFAULT_PINNED = ["owee-files.desktop", "owee-store.desktop", "owee-settings.desktop", "org.kde.falkon.desktop", "org.gnome.TextEditor.desktop", "libreoffice-writer.desktop", "owee-calc.desktop", "org.oweelinux.Terminal.desktop"]

def load():
    try: d = json.load(open(PATH))
    except (OSError, ValueError): d = {}
    if not isinstance(d, dict): d = {}
    d.setdefault("enabled", True); d.setdefault("autohide", True); d.setdefault("magnify", True); d.setdefault("size", 52); d.setdefault("pinned", list(DEFAULT_PINNED))
    return d

def save(d):
    try: os.makedirs(os.path.dirname(PATH), exist_ok=True); tmp = PATH + ".tmp"; json.dump(d, open(tmp, "w")); os.replace(tmp, PATH)
    except OSError: pass

class DockPage(Page):
    title = _("Dock"); icon = "owee-set-apps"; group = "Personal"; order = 35; keywords = _("dock barra aplicaciones iconos ocultar zoom tamaño")
    def build(self, app):
        d = load(); self.d = d; self.timer = 0
        def change(k, v):
            self.d[k] = v; save(self.d)
        def change_size(v):
            if self.timer: GLib.source_remove(self.timer)
            def go(): self.d["size"] = int(v); save(self.d); self.timer = 0; return False
            self.timer = GLib.timeout_add(250, go)
        b = page_box(_("Dock"), _("La barra de aplicaciones de abajo: flota sobre las ventanas y se oculta sola."))
        b.append(row(_("Mostrar el Dock"), switch(d["enabled"], lambda on: change("enabled", on)), _("Al apagarlo, las ventanas abiertas vuelven a la barra de arriba (al reiniciar la sesión)")))
        POS = ["bottom", "left", "right"]
        dd = Gtk.DropDown.new_from_strings([_("Abajo"), _("Izquierda"), _("Derecha")]); dd.set_selected(POS.index(d.get("position", "bottom")) if d.get("position", "bottom") in POS else 0)
        dd.connect("notify::selected", lambda w, _p: change("position", POS[w.get_selected()]))
        b.append(row(_("Posición en la pantalla"), dd, _("Abajo, a la izquierda o a la derecha")))
        b.append(row(_("Ocultar automáticamente"), switch(d["autohide"], lambda on: change("autohide", on)), _("Sube al llevar el puntero al borde de abajo")))
        b.append(row(_("Ampliar al pasar el ratón"), switch(d["magnify"], lambda on: change("magnify", on)), ""))
        b.append(row(_("Tamaño de los iconos"), slider(32, 96, d["size"], change_size, 4), ""))
        b.append(Gtk.Label(label=_("Arrastra un icono del Dock para cambiar su orden. Clic derecho para fijarlo o quitarlo."), xalign=0, wrap=True, css_classes=["dim-label"]))
        rst = Gtk.Button(label=_("Restaurar las aplicaciones fijadas"), halign=Gtk.Align.START); rst.connect("clicked", lambda _b: change("pinned", list(DEFAULT_PINNED))); b.append(rst)
        return scrolled(b)

PAGE = DockPage()
