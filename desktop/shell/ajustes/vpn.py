"""VPN: ver, conectar y desconectar las redes privadas de NetworkManager (OpenVPN, WireGuard, Cisco/vpnc, OpenConnect) e importar un archivo de configuración."""
import os
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Gio
from .base import Page, page_box, scrolled, heading, row, run, have
from owee_i18n import _

class VPN(Page):
    title = _("VPN"); icon = "owee-set-network"; group = "Dispositivos"; order = 14; keywords = _("vpn openvpn wireguard red privada túnel trabajo")
    def build(self, app):
        self.app = app; self.box = page_box(_("VPN"), _("Conecta con la red de tu trabajo o protege tu conexión. Importa el archivo que te dio tu proveedor."))
        if not have("nmcli"):
            self.box.append(Gtk.Label(label=_("NetworkManager no está disponible."), xalign=0)); return scrolled(self.box)
        self.list = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4); self.msg = Gtk.Label(label="", xalign=0, wrap=True, css_classes=["dim-label"])
        self.box.append(heading(_("Mis VPN"))); self.box.append(self.list)
        imp = Gtk.Button(label=_("Importar un archivo…")); imp.set_halign(Gtk.Align.START); imp.connect("clicked", self.on_import)
        self.box.append(imp); self.box.append(self.msg)
        self.box.append(Gtk.Label(label=_("Formatos: .ovpn (OpenVPN), .conf (WireGuard), .pcf (Cisco). Para OpenConnect, créala con «nmcli» o desde la red de tu empresa."), xalign=0, wrap=True, css_classes=["dim-label"]))
        self.refresh(); return scrolled(self.box)
    def refresh(self): run(["nmcli", "-t", "-f", "NAME,TYPE,DEVICE", "connection", "show"], self.on_list)
    def on_list(self, out, code):
        while (c := self.list.get_first_child()): self.list.remove(c)
        found = False
        for l in out.splitlines():
            parts = l.replace("\\:", "\0").split(":")
            if len(parts) < 3 or parts[1] not in ("vpn", "wireguard"): continue
            found = True; name = parts[0].replace("\0", ":"); active = bool(parts[2])
            actions = Gtk.Box(spacing=6)
            b = Gtk.Button(label=_("Desconectar") if active else _("Conectar")); b.connect("clicked", lambda _w, n=name, a=active: run(["nmcli", "connection", "down" if a else "up", n], lambda o, c: (self.msg.set_text("" if c == 0 else _("No se pudo cambiar el estado de la VPN.")), self.refresh()), timeout=30)); actions.append(b)
            d = Gtk.Button(label=_("Quitar")); d.connect("clicked", lambda _w, n=name: run(["nmcli", "connection", "delete", n], lambda o, c: self.refresh())); actions.append(d)
            self.list.append(row(name + (" · " + _("conectada") if active else ""), actions))
        if not found: self.list.append(Gtk.Label(label=_("No hay ninguna VPN configurada."), xalign=0, css_classes=["dim-label"]))
    def on_import(self, *_a):
        dlg = Gtk.FileDialog(title=_("Elige el archivo de la VPN"))
        dlg.open(self.app.get_active_window(), None, self.picked)
    def picked(self, dlg, res):
        try: f = dlg.open_finish(res)
        except Exception: return
        path = f.get_path(); ext = os.path.splitext(path)[1].lower()
        kind = {".ovpn": "openvpn", ".conf": "wireguard", ".pcf": "cisco"}.get(ext, "openvpn")
        self.msg.set_text(_("Importando…"))
        run(["nmcli", "connection", "import", "type", kind, "file", path], lambda o, c: (self.msg.set_text(_("VPN importada.") if c == 0 else _("No se pudo importar: ¿el archivo es de ese tipo?")), self.refresh()), timeout=20)
PAGE = VPN()
