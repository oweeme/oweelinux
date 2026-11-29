"""Aplicaciones web: cualquier sitio como aplicación con ventana, icono y perfil propios (PWA sin límites). La lógica vive en owee_webapp.py (también usable desde la terminal: owee-webapp)."""
import threading
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Gio, GLib
from .base import Page, page_box, scrolled, heading, row
from owee_i18n import _
import owee_webapp as W

class WebApps(Page):
    title = _("Aplicaciones web"); icon = "owee-set-apps"; group = "Sistema"; order = 21; keywords = _("pwa web app aplicación sitio instalar chromium epiphany ventana propia")
    def build(self, app):
        self.box = page_box(_("Aplicaciones web"), _("Convierte cualquier sitio en una aplicación: con su ventana, su icono en el lanzador y su propia sesión. Sin límites."))
        engines = W.available_engines()
        if not engines:
            self.box.append(Gtk.Label(label=_("No hay ningún motor instalado (Chromium o Epiphany)."), xalign=0, wrap=True)); return scrolled(self.box)
        self.box.append(heading(_("Crear una aplicación web")))
        self.name = Gtk.Entry(placeholder_text=_("Nombre (opcional)"), hexpand=True)
        self.url = Gtk.Entry(placeholder_text=_("Dirección, por ejemplo mi-tienda.com"), hexpand=True)
        self.url.connect("activate", self.on_create)
        self.engine = Gtk.DropDown.new_from_strings([W.ENGINES[e][1] + (" · " + _("el más compatible") if e == "chromium" else " · " + _("el más ligero")) for e in engines]); self.engines = engines
        self.box.append(row(_("Nombre"), self.name)); self.box.append(row(_("Dirección"), self.url)); self.box.append(row(_("Motor"), self.engine))
        self.create = Gtk.Button(label=_("Crear aplicación"), css_classes=["suggested-action"], halign=Gtk.Align.START); self.create.connect("clicked", self.on_create)
        self.msg = Gtk.Label(label="", xalign=0, wrap=True, css_classes=["dim-label"])
        self.box.append(self.create); self.box.append(self.msg)
        self.box.append(heading(_("Mis aplicaciones web")))
        self.list = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4); self.box.append(self.list)
        self.refresh(); return scrolled(self.box)
    def refresh(self):
        while (c := self.list.get_first_child()): self.list.remove(c)
        apps = W.list_apps()
        if not apps: self.list.append(Gtk.Label(label=_("Aún no has creado ninguna."), xalign=0, css_classes=["dim-label"]))
        for a in apps:
            acts = Gtk.Box(spacing=6)
            op = Gtk.Button(label=_("Abrir")); op.connect("clicked", lambda _w, p=a["path"]: self.launch(p)); acts.append(op)
            rm = Gtk.Button(label=_("Quitar")); rm.connect("clicked", lambda _w, i=a["id"]: self.ask_remove(i)); acts.append(rm)
            self.list.append(row(a["name"], acts, a["url"] + " · " + W.ENGINES.get(a["engine"], (0, a["engine"]))[1]))
    def launch(self, path):
        try: Gio.DesktopAppInfo.new_from_filename(path).launch([], None)
        except Exception as e: self.msg.set_text(str(e))
    def on_create(self, *_a):
        name, url = self.name.get_text(), self.url.get_text()
        if not url.strip(): self.msg.set_text(_("Escribe la dirección del sitio.")); return
        eng = self.engines[self.engine.get_selected()]
        self.create.set_sensitive(False); self.msg.set_text(_("Creando (buscando el icono del sitio)…"))
        def work():
            try: res = W.create(name, url, eng); err = None
            except ValueError as e: res, err = None, str(e)
            except Exception as e: res, err = None, str(e)
            GLib.idle_add(self.done, res, err)
        threading.Thread(target=work, daemon=True).start()
    def done(self, res, err):
        self.create.set_sensitive(True)
        if err: self.msg.set_text(err)
        else:
            self.msg.set_text(_("Creada. Ya está en el lanzador."))
            self.name.set_text(""); self.url.set_text(""); self.refresh()
        return False
    def ask_remove(self, app_id):
        dlg = Gtk.AlertDialog(); dlg.set_message(_("¿Quitar esta aplicación web?")); dlg.set_detail(_("Se borra también su sesión y sus datos."))
        dlg.set_buttons([_("Cancelar"), _("Quitar")]); dlg.set_cancel_button(0); dlg.set_default_button(0)
        dlg.choose(None, None, lambda d, r: self._removed(d, r, app_id))
    def _removed(self, dlg, res, app_id):
        try:
            if dlg.choose_finish(res) == 1: W.remove(app_id); self.refresh()
        except Exception: pass
PAGE = WebApps()
