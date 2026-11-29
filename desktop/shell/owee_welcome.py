#!/usr/bin/env python3
"""Bienvenida de OweeLinux: una guía gráfica para la primera vez (y cuando se quiera): se elige para qué se usará el equipo y se recorren, una a una, las
configuraciones útiles para eso, cada una con un botón que abre la página de Ajustes o el manual correspondiente.
Se abre sola una vez en el primer inicio de sesión (la marca es ~/.config/owee/welcome.json); también en el lanzador («Bienvenida») o con `owee-welcome`."""
import json, os, subprocess, sys
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
try: from owee_i18n import _
except Exception:
    def _(s): return s

CONF = os.path.join(os.environ.get("XDG_CONFIG_HOME", os.path.expanduser("~/.config")), "owee", "welcome.json")
LIB = "/usr/libexec/owee/"
HERE = os.path.dirname(os.path.abspath(__file__))

# perfil → (título, descripción)
PERFILES = [
    ("oficina", _("Oficina y estudio"), _("Documentos, correo, videollamadas, impresora, aplicaciones web.")),
    ("desarrollo", _("Programación"), _("Terminal, editor, cajas de desarrollo (Python, Rust, Node…).")),
    ("redes", _("Redes y seguridad"), _("Herramientas de red, VPN, cifrado, auditoría.")),
    ("creacion", _("Contenido y enseñanza"), _("Capturas, grabar la pantalla con micrófono, video, manuales.")),
]
# pasos: (id, perfiles a los que aplica o None = todos, título, texto, [(botón, acción)])   acción = ("ajustes", página) | ("manual", clave) | ("cmd", [args])
PASOS = [
    ("apariencia", None, _("Aspecto"), _("Elige claro u oscuro, el color de acento, el fondo y el tamaño de letra."), [(_("Abrir Apariencia"), ("ajustes", "apariencia")), (_("Fondo de pantalla"), ("ajustes", "fondo"))]),
    ("idioma", None, _("Idioma y teclado"), _("Idioma del sistema, distribución del teclado y métodos de escritura (chino, japonés, coreano…)."), [(_("Idioma"), ("ajustes", "idioma")), (_("Teclado"), ("ajustes", "teclado"))]),
    ("red", None, _("Red y Wi-Fi"), _("Conéctate a una red inalámbrica o por cable, y a dispositivos Bluetooth."), [(_("Red"), ("ajustes", "red")), (_("Bluetooth"), ("ajustes", "bluetooth"))]),
    ("pantalla", None, _("Pantalla y sonido"), _("Resolución, escala (para que todo se vea más grande) y salida de audio."), [(_("Pantalla"), ("ajustes", "pantalla")), (_("Sonido"), ("ajustes", "sonido"))]),
    ("inicio", None, _("Qué se abre al entrar"), _("Elige aplicaciones que se abran solas al iniciar y recupera tus ventanas si el equipo se apaga de golpe."), [(_("Inicio de sesión"), ("ajustes", "inicio"))]),
    ("impresoras", ["oficina"], _("Impresoras y escáneres"), _("Añade tu impresora; la mayoría de las de red se detectan solas."), [(_("Impresoras"), ("ajustes", "impresoras"))]),
    ("webapps", ["oficina", "creacion"], _("Aplicaciones web"), _("Convierte tus sitios favoritos (correo, Notion, Tervat…) en aplicaciones con su propia ventana e icono."), [(_("Aplicaciones web"), ("ajustes", "webapps"))]),
    ("cajas", ["desarrollo", "redes"], _("Cajas de desarrollo"), _("Entornos separados para programar sin ensuciar el sistema: Python, Rust, Bash, herramientas de red…"), [(_("Cajas"), ("ajustes", "cajas")), (_("Manual de cajas"), ("manual", "cajas"))]),
    ("vpn", ["redes", "oficina"], _("VPN"), _("Importa tu archivo de WireGuard u OpenVPN y conéctate desde el panel."), [(_("VPN"), ("ajustes", "vpn"))]),
    ("seguridad", ["redes", "desarrollo"], _("Seguridad y cifrado"), _("Cortafuegos, actualizaciones firmadas y copias de seguridad."), [(_("Seguridad"), ("ajustes", "seguridad")), (_("Copias"), ("ajustes", "copias"))]),
    ("captura", ["creacion"], _("Capturas y grabación"), _("Imprimir = captura; Súper+Mayús+R = grabar pantalla con micrófono. Calidad para YouTube, WhatsApp o Telegram."), [(_("Abrir el capturador"), ("cmd", [LIB + "owee-shot"])), (_("Atajos"), ("ajustes", "atajos"))]),
    ("acceso", None, _("Accesibilidad"), _("Cursor grande, contraste alto, lector de pantalla y teclado en pantalla."), [(_("Accesibilidad"), ("ajustes", "accesibilidad"))]),
    ("manuales", None, _("Manuales"), _("Todo explicado en español: archivos, terminal, atajos, cajas, aplicaciones web…  Se abren con Súper+F1."), [(_("Abrir los manuales"), ("manual", ""))]),
]


def hecho():
    try: return bool(json.load(open(CONF)).get("done"))
    except (OSError, ValueError): return False


def marcar(perfiles):
    os.makedirs(os.path.dirname(CONF), exist_ok=True)
    json.dump({"done": True, "profiles": perfiles}, open(CONF, "w")); os.sync()


def ejecutar(accion):
    kind, arg = accion
    if kind == "ajustes":
        subprocess.Popen([LIB + "owee_settings.py" if os.path.exists(LIB + "owee_settings.py") else os.path.join(HERE, "owee_settings.py")], env={**os.environ, "OWEE_PAGE": arg}, start_new_session=True)
    elif kind == "manual":
        h = LIB + "owee_help.py" if os.path.exists(LIB + "owee_help.py") else os.path.join(HERE, "owee_help.py")
        subprocess.Popen([h] + ([arg] if arg else []), start_new_session=True)
    else:
        subprocess.Popen(arg, start_new_session=True)


class App(Gtk.Application):
    def __init__(self):
        super().__init__(application_id="org.oweelinux.Welcome")
        self.sel = set(); self.pasos = []; self.i = -1

    def do_activate(self):
        w = self.get_active_window()
        if w: w.present(); return
        self.win = Gtk.ApplicationWindow(application=self, title=_("Bienvenida a OweeLinux"), default_width=720, default_height=520, icon_name="start-here")
        root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        self.stack = Gtk.Stack(vexpand=True, transition_type=Gtk.StackTransitionType.SLIDE_LEFT_RIGHT)
        root.append(self.stack)
        bar = Gtk.Box(spacing=8, margin_start=16, margin_end=16, margin_bottom=14, margin_top=8)
        self.dots = Gtk.Label(xalign=0, hexpand=True, css_classes=["dim-label"])
        self.back = Gtk.Button(label=_("Atrás")); self.back.connect("clicked", lambda *_a: self.go(self.i - 1))
        self.next = Gtk.Button(label=_("Empezar"), css_classes=["suggested-action"]); self.next.connect("clicked", lambda *_a: self.advance())
        skip = Gtk.Button(label=_("Omitir")); skip.connect("clicked", lambda *_a: self.close())
        for x in (self.dots, skip, self.back, self.next): bar.append(x)
        root.append(bar); self.win.set_child(root)
        self.win.connect("close-request", lambda *_a: (marcar(sorted(self.sel)) if not hecho() else None, False)[-1])      # cerrar con la X también cuenta: no vuelve a salir sola
        self.build_intro(); self.go(-1); self.win.present()

    def page(self, title, sub, content=None):
        b = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12, margin_top=28, margin_start=32, margin_end=32)
        b.append(Gtk.Label(label=title, xalign=0, css_classes=["title-1"]))
        if sub: b.append(Gtk.Label(label=sub, xalign=0, wrap=True, css_classes=["dim-label"]))
        if content: b.append(content)
        return b

    def build_intro(self):
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6, margin_top=8)
        self.checks = {}
        for k, t, d in PERFILES:
            c = Gtk.CheckButton(); c.set_child(Gtk.Label(label=f"{t}\n{d}", xalign=0, wrap=True)); c.connect("toggled", lambda b, k=k: (self.sel.add(k) if b.get_active() else self.sel.discard(k)))
            box.append(c); self.checks[k] = c
        self.stack.add_named(self.page(_("Te damos la bienvenida a OweeLinux"), _("¿Para qué vas a usar este equipo? Marca lo que quieras (puedes cambiarlo después): te mostraré solo lo que te sirve."), box), "intro")

    def build_steps(self):
        self.pasos = [p for p in PASOS if p[1] is None or (set(p[1]) & self.sel)]
        for old in [c for c in (self.stack.get_child_by_name(f"p{n}") for n in range(40)) if c]: self.stack.remove(old)
        for n, (_id, _pf, t, d, acts) in enumerate(self.pasos):
            row = Gtk.Box(spacing=8, margin_top=12)
            for label, act in acts:
                bt = Gtk.Button(label=label); bt.connect("clicked", lambda _b, a=act: ejecutar(a)); row.append(bt)
            self.stack.add_named(self.page(t, d, row), f"p{n}")
        fin = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        fin.append(Gtk.Label(label=_("Puedes volver a esta guía cuando quieras desde el lanzador («Bienvenida»). Los manuales están en Súper+F1 y los atajos en Ajustes → Atajos de teclado."), xalign=0, wrap=True))
        old = self.stack.get_child_by_name("fin")
        if old: self.stack.remove(old)
        self.stack.add_named(self.page(_("Todo listo"), _("Ya puedes empezar a usar OweeLinux."), fin), "fin")

    def advance(self):
        if self.i == -1: self.build_steps()
        if self.i >= len(self.pasos): marcar(sorted(self.sel)); self.close(); return
        self.go(self.i + 1)

    def go(self, i):
        self.i = max(-1, i); n = len(self.pasos)
        self.stack.set_visible_child_name("intro" if self.i < 0 else "fin" if self.i >= n else f"p{self.i}")
        self.back.set_sensitive(self.i >= 0)
        self.next.set_label(_("Empezar") if self.i < 0 else _("Terminar") if self.i >= n else _("Siguiente"))
        self.dots.set_text("" if self.i < 0 else "%d / %d" % (min(self.i + 1, n), n))

    def close(self):
        if not hecho(): marcar(sorted(self.sel))     # «Omitir» también cuenta: no se vuelve a abrir sola
        self.win.destroy()


if __name__ == "__main__":
    if "--primera-vez" in sys.argv and hecho(): sys.exit(0)
    sys.exit(App().run([sys.argv[0]]))
