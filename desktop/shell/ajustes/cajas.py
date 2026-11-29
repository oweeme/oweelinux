"""Cajas de desarrollo: pantalla de Ajustes para `owee-dev` (Podman + distrobox sin permisos de administrador).
Lo lento (crear una caja descarga una imagen) se hace en una terminal visible, para que se vea el progreso y los errores."""
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Gio, GLib
from .base import Page, page_box, scrolled, heading, row, run, have
from owee_i18n import _

LANGS = (("python", "Python"), ("node", "Node.js"), ("rust", "Rust"), ("go", "Go"), ("java", "Java"), ("php", "PHP"), ("ada", "Ada"), ("bash", "Bash (guiones)"), ("redes", "Redes y seguridad"))

def in_terminal(cmd):
    """Abre `cmd` en una terminal y la deja abierta hasta pulsar Intro. Devuelve False si no hay terminal."""
    term = next((t for t in ("foot", "konsole") if have(t)), None)
    if not term: return False
    sh = cmd + '; echo; printf "Pulsa Intro para cerrar"; read x'
    try: Gio.Subprocess.new([term, "-e", "sh", "-c", sh], Gio.SubprocessFlags.NONE)
    except GLib.Error: return False
    return True

class Cajas(Page):
    title = _("Cajas de desarrollo"); icon = "owee-set-info"; group = "Sistema"; order = 90; keywords = _("desarrollo cajas contenedor podman distrobox python rust go node java php deb programas")
    def build(self, app):
        self.sel = {"python"}
        self.b = page_box(_("Cajas de desarrollo"), _("El sistema es de solo lectura. Los lenguajes y los programas .deb viven en cajas (Debian dentro de un contenedor, sin contraseña de administrador): ahí apt funciona como siempre."))
        self.b.append(heading(_("Estado")))
        self.state = Gtk.Label(label=_("Comprobando…"), xalign=0, wrap=True); self.b.append(self.state)
        self.b.append(heading(_("Crear la caja «dev»")))
        self.b.append(Gtk.Label(label=_("Elige los lenguajes. Siempre lleva herramientas de compilación y git. La primera vez descarga unos cientos de MB."), xalign=0, wrap=True, css_classes=["dim-label"]))
        grid = Gtk.Box(spacing=12)
        for key, name in LANGS:
            c = Gtk.CheckButton(label=name, active=key in self.sel); c.connect("toggled", lambda w, k=key: self.sel.add(k) if w.get_active() else self.sel.discard(k)); grid.append(c)
        self.b.append(grid)
        bar = Gtk.Box(spacing=8)
        for label, fn in ((_("Crear la caja"), self.create), (_("Abrir terminal en la caja"), lambda: self.term("owee-dev enter")), (_("Actualizar las cajas"), lambda: self.term("owee-dev update")), (_("Comprobar Podman"), lambda: self.term("owee-dev check"))):
            b = Gtk.Button(label=label); b.connect("clicked", lambda _b, fn=fn: fn()); bar.append(b)
        self.b.append(bar)
        self.b.append(heading(_("Mis cajas")))
        self.boxes = Gtk.Label(label="", xalign=0, wrap=True, selectable=True, css_classes=["monospace"]); self.b.append(self.boxes)
        self.b.append(Gtk.Label(label=_("«Up» = en marcha, «Exited» = parada (arranca sola al entrar). Para usarla: «Abrir terminal en la caja»; dentro, el prompt muestra 📦 dev y tus archivos son los mismos. Para salir, escribe exit."), xalign=0, wrap=True, css_classes=["dim-label"]))
        self.b.append(heading(_("Programas .deb")))
        self.b.append(Gtk.Label(label=_("Un archivo .deb (Chrome, Yandex, un editor…) se instala en la caja «apps» sin tocar el sistema y aparece en el menú. Haz doble clic en el .deb, o elígelo aquí."), xalign=0, wrap=True, css_classes=["dim-label"]))
        pick = Gtk.Button(label=_("Elegir un .deb…"), halign=Gtk.Align.START); pick.connect("clicked", lambda b: self.pick_deb()); self.b.append(pick)
        self.msg = Gtk.Label(xalign=0, wrap=True, css_classes=["dim-label"]); self.b.append(self.msg)
        self.refresh(); self.refresh_boxes(); return scrolled(self.b)

    def refresh(self):
        if not hasattr(self, "state"): return
        if not have("owee-dev"): self.state.set_text(_("Falta owee-dev en este sistema.")); return
        run(["owee-dev", "check"], lambda out, code: self.state.set_text(out.strip().splitlines()[-1] if out.strip() else _("Podman no está listo: pulsa «Comprobar Podman» para ver el motivo.")) if code == 0 else self.state.set_text(_("Podman no está listo: pulsa «Comprobar Podman» para ver el motivo.")), timeout=20)

    def refresh_boxes(self):
        if have("distrobox"): run(["distrobox", "list"], lambda out, code: self.boxes.set_text(out.strip() if code == 0 and len(out.strip().splitlines()) > 1 else _("Aún no tienes ninguna caja.")), timeout=10)
        else: self.boxes.set_text(_("distrobox no está disponible."))

    def term(self, cmd):
        if not in_terminal(cmd): self.msg.set_text(_("No hay ninguna terminal instalada."))

    def create(self):
        langs = ",".join(k for k, _n in LANGS if k in self.sel)
        self.term("owee-dev init" + (f" --with {langs}" if langs else ""))

    def pick_deb(self):
        dlg = Gtk.FileDialog(); f = Gtk.FileFilter(); f.set_name(".deb"); f.add_pattern("*.deb")
        store = Gio.ListStore.new(Gtk.FileFilter); store.append(f); dlg.set_filters(store)
        def done(d, res):
            try: path = d.open_finish(res).get_path()
            except GLib.Error: return
            if path: self.term("owee-dev deb '" + path.replace("'", "'\\''") + "'")
        dlg.open(self.b.get_root(), None, done)

PAGE = Cajas()
