"""Accesibilidad: lector de pantalla (Orca), teclado en pantalla, cursor grande y menos animaciones. Se guarda en ~/.config/owee/a11y.json."""
import configparser, json, os
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, Gio, GLib
from .base import Page, page_box, scrolled, heading, row, dropdown, switch, run, have, config_home
from owee_i18n import _
SAVE = os.path.join(config_home(), "owee", "a11y.json")
GTK_INI = os.path.join(config_home(), "gtk-4.0", "settings.ini")
CURSORS = [("24", _("Normal")), ("32", _("Un poco más grande")), ("36", _("Grande")), ("48", _("Muy grande")), ("64", _("Enorme"))]

def load():
    try: return json.load(open(SAVE))
    except (OSError, ValueError): return {}
def save(d):
    os.makedirs(os.path.dirname(SAVE), exist_ok=True); tmp = SAVE + ".tmp"; open(tmp, "w").write(json.dumps(d)); os.replace(tmp, SAVE)
def spawn(argv):
    """Lanza un programa que sigue en marcha (no pasa por run(), que lo mataría al vencer su tiempo límite)."""
    try: Gio.Subprocess.new(argv, Gio.SubprocessFlags.NONE)
    except GLib.Error as e: print("[ajustes]", argv[0], e, flush=True)

def set_animations(on):
    """gtk-enable-animations en settings.ini de GTK 4: las aplicaciones lo leen al abrirse."""
    c = configparser.ConfigParser(interpolation=None); c.optionxform = str; c.read(GTK_INI)
    if "Settings" not in c: c["Settings"] = {}
    c["Settings"]["gtk-enable-animations"] = "true" if on else "false"
    os.makedirs(os.path.dirname(GTK_INI), exist_ok=True)
    with open(GTK_INI, "w") as f: c.write(f)

class Accesibilidad(Page):
    title = _("Accesibilidad"); icon = "owee-set-info"; group = "Sistema"; order = 28; keywords = _("lector de pantalla orca teclado en pantalla cursor grande animaciones visión")
    def build(self, app):
        self.cfg = load(); b = page_box(_("Accesibilidad"), _("Ayudas para ver, oír y manejar el equipo. El centro de control de la barra superior las activa también."))
        b.append(heading(_("Ver")))
        if have("orca"):
            b.append(row(_("Lector de pantalla (Orca)"), switch(self.cfg.get("orca", False), self.set_orca), _("Lee en voz alta lo que hay en pantalla. Se inicia con la sesión si lo dejas activado.")))
        else:
            b.append(row(_("Lector de pantalla (Orca)"), Gtk.Label(label=_("No instalado")), _("Instala el paquete «orca» en una caja de desarrollo o pide una imagen que lo incluya.")))
        b.append(row(_("Tamaño del cursor"), dropdown(CURSORS, str(self.cfg.get("cursor_size", 24)), self.set_cursor), _("Se aplica al volver a iniciar sesión.")))
        b.append(row(_("Reducir animaciones"), switch(self.cfg.get("no_anim", False), self.set_anim), _("Quita los efectos de movimiento en las aplicaciones (se aplica al abrirlas de nuevo).")))
        b.append(Gtk.Label(label=_("El tamaño del texto y el tema de alto contraste están en «Texto y ventanas» y «Apariencia»."), xalign=0, wrap=True, css_classes=["dim-label"]))
        b.append(heading(_("Manejar")))
        if have("wvkbd-mobintl"):
            b.append(row(_("Teclado en pantalla"), switch(self._running("wvkbd-mobintl"), self.set_osk), _("Un teclado táctil en la parte baja de la pantalla.")))
        else:
            b.append(row(_("Teclado en pantalla"), Gtk.Label(label=_("No instalado"))))
        b.append(Gtk.Label(label=_("Todo el escritorio se maneja también con el teclado: mira «Atajos de teclado»."), xalign=0, wrap=True, css_classes=["dim-label"]))
        return scrolled(b)
    def _running(self, name):
        return os.system("pgrep -x %s >/dev/null 2>&1" % name) == 0
    def _put(self, **kw): self.cfg.update(kw); save(self.cfg)
    def set_orca(self, on):
        self._put(orca=on)
        spawn(["sh", "-c", "pgrep -x orca >/dev/null || exec orca"] if on else ["pkill", "-x", "orca"])
    def set_osk(self, on):
        spawn(["sh", "-c", "pgrep -x wvkbd-mobintl >/dev/null || exec wvkbd-mobintl -L 280"] if on else ["pkill", "-x", "wvkbd-mobintl"])
    def set_cursor(self, k): self._put(cursor_size=int(k))
    def set_anim(self, on):
        self._put(no_anim=on); set_animations(not on)
PAGE = Accesibilidad()
