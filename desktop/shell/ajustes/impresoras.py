"""Impresoras y escáner: ver las impresoras de CUPS, poner una predeterminada, imprimir una página de prueba, quitar y añadir (buscar en USB y en la red, sin controlador cuando la impresora lo admite: IPP Everywhere)."""
import re
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Gio
from .base import Page, page_box, scrolled, heading, row, run, have
from owee_i18n import _

class Impresoras(Page):
    title = _("Impresoras"); icon = "owee-set-info"; group = "Dispositivos"; order = 30; keywords = _("imprimir impresora escáner cups papel tinta")
    def build(self, app):
        self.box = page_box(_("Impresoras y escáner"), _("Las impresoras de red y USB modernas se añaden solas, sin controlador."))
        self.list = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4); self.found = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4); self.msg = Gtk.Label(label="", xalign=0, wrap=True, css_classes=["dim-label"])
        if not have("lpstat"):
            self.box.append(Gtk.Label(label=_("El servicio de impresión (CUPS) no está instalado en esta imagen."), xalign=0, wrap=True)); return scrolled(self.box)
        self.box.append(heading(_("Mis impresoras"))); self.box.append(self.list)
        self.box.append(heading(_("Añadir"))); self.search = Gtk.Button(label=_("Buscar impresoras")); self.search.connect("clicked", self.on_search); self.search.set_halign(Gtk.Align.START)
        self.box.append(self.search); self.box.append(self.found); self.box.append(self.msg)
        adv = Gtk.Button(label=_("Administración avanzada (CUPS)…")); adv.set_halign(Gtk.Align.START); adv.connect("clicked", lambda *_a: Gio.AppInfo.launch_default_for_uri("http://localhost:631/", None)); self.box.append(adv)
        if have("simple-scan"):
            sc = Gtk.Button(label=_("Abrir el escáner")); sc.set_halign(Gtk.Align.START); sc.connect("clicked", lambda *_a: Gio.Subprocess.new(["simple-scan"], Gio.SubprocessFlags.NONE)); self.box.append(sc)
        self.refresh(); return scrolled(self.box)
    def refresh(self): run(["lpstat", "-p", "-d"], self.on_list)
    def on_list(self, out, code):
        while (c := self.list.get_first_child()): self.list.remove(c)
        default = (re.search(r"destination: (\S+)", out) or [None, ""])[1]
        names = re.findall(r"^printer (\S+) ", out, re.M)
        if not names: self.list.append(Gtk.Label(label=_("No hay impresoras todavía."), xalign=0, css_classes=["dim-label"]))
        for n in names:
            actions = Gtk.Box(spacing=6)
            for label, argv in ((_("Página de prueba"), ["lp", "-d", n, "/usr/share/cups/data/testprint"]), (_("Predeterminada"), ["lpoptions", "-d", n]), (_("Quitar"), ["lpadmin", "-x", n])):
                b = Gtk.Button(label=label); b.connect("clicked", lambda _w, a=argv: run(a, lambda o, c: self.refresh())); actions.append(b)
            self.list.append(row(n + (" · " + _("predeterminada") if n == default else ""), actions))
    def on_search(self, *_a):
        self.msg.set_text(_("Buscando (puede tardar unos segundos)…")); self.search.set_sensitive(False); run(["lpinfo", "-v"], self.on_found, timeout=25)
    def on_found(self, out, code):
        self.search.set_sensitive(True)
        while (c := self.found.get_first_child()): self.found.remove(c)
        devs = [l.split(None, 1) for l in out.splitlines() if l.startswith("network ") or l.startswith("direct ")]
        devs = [d[1].strip() for d in devs if len(d) > 1 and not d[1].strip().startswith(("socket://", "http://", "https://", "beh", "hp ", "hpfax", "cups-brf"))]
        self.msg.set_text("" if devs else _("No se encontró ninguna impresora. ¿Está encendida y conectada a la misma red o por USB?"))
        for uri in devs:
            b = Gtk.Button(label=_("Añadir")); name = re.sub(r"[^A-Za-z0-9_-]", "_", uri.split("/")[-1].split("?")[0] or "Impresora")[:30] or "Impresora"
            b.connect("clicked", lambda _w, u=uri, n=name: self.add(u, n)); self.found.append(row(uri, b))
    def add(self, uri, name):
        self.msg.set_text(_("Añadiendo…"))
        run(["lpadmin", "-p", name, "-E", "-v", uri, "-m", "everywhere"], lambda o, c: (self.msg.set_text(_("Impresora añadida.") if c == 0 else _("No se pudo añadir: esta impresora necesita un controlador (se puede añadir desde la administración avanzada).")), self.refresh()), timeout=30)
PAGE = Impresoras()
