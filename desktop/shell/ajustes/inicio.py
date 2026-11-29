"""Inicio de sesión: aplicaciones que se abren solas al entrar al escritorio y recuperación de las ventanas tras un cierre inesperado (corte de luz, bloqueo). La lógica vive en owee_session.py."""
import json, os, re
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Gio, GLib
from .base import Page, page_box, scrolled, heading, row, dropdown, config_home
from owee_i18n import _
import owee_session as S

MODES = [("crash", _("Tras un cierre inesperado (recomendado)")), ("always", _("Siempre que entre")), ("never", _("Nunca"))]

def save_mode(k):
    os.makedirs(os.path.dirname(S.SETTINGS), exist_ok=True)
    try: d = json.load(open(S.SETTINGS))
    except (OSError, ValueError): d = {}
    d["restore"] = k; tmp = S.SETTINGS + ".tmp"; open(tmp, "w").write(json.dumps(d)); os.replace(tmp, S.SETTINGS)

def slug(s): return re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-") or "app"

class Inicio(Page):
    title = _("Inicio de sesión"); icon = "owee-set-info"; group = "Sistema"; order = 22; keywords = _("autoarranque aplicaciones al iniciar arrancar recuperar ventanas sesión corte de luz reabrir")
    def build(self, app):
        self.app = app
        self.b = page_box(_("Inicio de sesión"), _("Qué se abre solo al entrar al escritorio, y cómo recuperar lo que tenías abierto si el equipo se apaga de golpe."))
        self.b.append(heading(_("Aplicaciones al iniciar")))
        self.list = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4); self.b.append(self.list)
        bar = Gtk.Box(spacing=8)
        add = Gtk.Button(label=_("Añadir una aplicación…")); add.connect("clicked", self.on_add)
        script = Gtk.Button(label=_("Añadir un programa mío…")); script.connect("clicked", self.on_script)
        bar.append(add); bar.append(script); self.b.append(bar)
        self.b.append(Gtk.Label(label=_("«Añadir una aplicación» elige de las aplicaciones instaladas. «Añadir un programa mío» sirve para algo que hiciste tú: un guion (.sh, .py) o un ejecutable cualquiera, por ejemplo un script que te muestre el clima o abra tus herramientas."), xalign=0, wrap=True, css_classes=["dim-label"]))
        self.msg = Gtk.Label(label="", xalign=0, wrap=True, css_classes=["dim-label"]); self.b.append(self.msg)
        self.b.append(heading(_("Recuperar las ventanas")))
        self.b.append(row(_("Volver a abrir las aplicaciones"), dropdown(MODES, S.mode(), save_mode),
                          _("Cada medio minuto se anota qué aplicaciones hay abiertas y en qué escritorio. Si el equipo se apaga de golpe, al volver a entrar se abren otra vez. No recupera lo que una aplicación no había guardado: guarda con frecuencia.")))
        self.saved = Gtk.Label(label="", xalign=0, wrap=True, css_classes=["dim-label"]); self.b.append(self.saved)
        self.refresh(); return scrolled(self.b)
    def refresh(self):
        while (c := self.list.get_first_child()): self.list.remove(c)
        files = sorted(f for f in os.listdir(S.AUTOSTART) if f.endswith(".desktop")) if os.path.isdir(S.AUTOSTART) else []
        if not files: self.list.append(Gtk.Label(label=_("No hay ninguna: no se abre nada solo."), xalign=0, css_classes=["dim-label"]))
        for f in files:
            d = S.kf(os.path.join(S.AUTOSTART, f))
            rm = Gtk.Button(label=_("Quitar")); rm.connect("clicked", lambda _w, f=f: (os.remove(os.path.join(S.AUTOSTART, f)), self.refresh()))
            self.list.append(row(d.get("Name", f), rm, d.get("Exec", "")))
        try: s = json.load(open(S.SAVED)); n = len(s.get("apps", [])); self.saved.set_text(_("Última anotación: %d aplicaciones abiertas.") % n)
        except (OSError, ValueError): self.saved.set_text(_("Aún no se ha anotado nada."))
    def write(self, name, exec_, icon="", origin=""):
        os.makedirs(S.AUTOSTART, exist_ok=True)
        path = os.path.join(S.AUTOSTART, slug(name) + ".desktop")
        with open(path, "w", encoding="utf-8") as f:
            f.write(f"[Desktop Entry]\nType=Application\nName={name}\nExec={exec_}\n" + (f"Icon={icon}\n" if icon else "") + ("X-Owee-Autostart-From=%s\n" % origin if origin else "") + "X-Owee-Autostart=true\n")
        os.sync(); self.refresh(); self.msg.set_text(_("Añadida: se abrirá al entrar."))
    def on_add(self, *_a):
        win = Gtk.Window(title=_("Elige una aplicación"), transient_for=self.app.get_active_window(), modal=True, default_width=420, default_height=520)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6, margin_top=10, margin_bottom=10, margin_start=10, margin_end=10)
        entry = Gtk.SearchEntry(placeholder_text=_("Buscar…")); lb = Gtk.ListBox()
        apps = sorted((a for a in Gio.AppInfo.get_all() if a.should_show()), key=lambda a: a.get_name().lower())
        for a in apps:
            r = Gtk.ListBoxRow(child=Gtk.Label(label=a.get_name(), xalign=0, margin_top=6, margin_bottom=6, margin_start=6)); r.name_l = a.get_name().lower(); lb.append(r)
        lb.set_filter_func(lambda r: entry.get_text().lower() in r.name_l); entry.connect("search-changed", lambda e: lb.invalidate_filter())
        def pick(_lb, r):
            a = apps[r.get_index()]; cmd = re.sub(r"\s%[a-zA-Z]", "", a.get_commandline() or "").strip()
            ic = a.get_icon(); self.write(a.get_name(), cmd, ic.to_string() if ic else "", a.get_id() or ""); win.close()
        lb.connect("row-activated", pick)
        box.append(entry); box.append(Gtk.ScrolledWindow(child=lb, vexpand=True)); win.set_child(box); win.present()
    def on_script(self, *_a):
        dlg = Gtk.FileDialog(title=_("Elige el programa o guion")); dlg.set_initial_folder(Gio.File.new_for_path(os.path.expanduser("~")))
        def done(d, res):
            try: p = d.open_finish(res).get_path()
            except GLib.Error: return
            if p: self.write(os.path.basename(p), GLib.shell_quote(p))
        dlg.open(self.app.get_active_window(), None, done)
PAGE = Inicio()
