"""Atajos de teclado: lista de los atajos activos de labwc (rc.xml del usuario o, si no existe, el del sistema). Solo lectura por ahora: para cambiarlos se edita ~/.config/labwc/rc.xml."""
import os, xml.etree.ElementTree as ET
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk
from .base import Page, page_box, scrolled, row
from . import rcxml
from owee_i18n import _

NICE = {"W": "Super", "A": "Alt", "C": "Ctrl", "S": _("Mayús"), "Return": _("Intro"), "space": _("Espacio"), "Print": _("Impr. Pant.")}
def pretty(k): return " + ".join(NICE.get(p, p) for p in k.replace("XF86", "").split("-"))
def describe(act):
    n = act.get("name"); c = act.get("command", "")
    if n == "Execute":
        for key, txt in (("action org.oweelinux.PanelPrototype launcher", _("Abrir el lanzador")), ("action org.oweelinux.PanelPrototype calendar", _("Abrir el calendario")), ("foot", _("Terminal")), ("dolphin", _("Archivos")), ("owee-lock", _("Bloquear la pantalla")),
                         ("owee-capture --now", _("Captura de pantalla (guarda y copia)")), ("owee-capture --full", _("Captura de pantalla y anotar")), ("owee-capture", _("Captura de una zona")), ("oweecapture --shot", _("Captura de pantalla")), ("owee_capture.py --shot region", _("Captura de una zona")), ("owee_capture.py --shot full", _("Captura de pantalla")), ("--record", _("Grabar la pantalla (otra vez = parar)")), ("--present", _("Modo presentación (dibujar)")), ("--camera", _("Mostrar u ocultar la cámara")), ("oweecapture", _("Capturadora")), ("owee_capture.py", _("Capturadora")), ("grim -g", _("Captura de una zona")), ("grim", _("Captura de pantalla")), ("set-volume", _("Volumen")), ("set-mute", _("Silenciar")), ("brightnessctl", _("Brillo"))):
            if key in c: return txt + (" ↑" if "5%+" in c else " ↓" if "5%-" in c else "")
        return "Ejecutar: " + c[:40]
    return {"Close": "Cerrar ventana", "ToggleMaximize": "Maximizar / restaurar", "SnapToEdge": "Acoplar al lado", "SnapToRegion": "Acoplar en cuadrícula (cuartos, tercios)", "ToggleMaximize": "Maximizar / restaurar", "UnSnap": "Devolver la ventana a su tamaño", "NextWindow": "Siguiente ventana", "Exit": "Cerrar sesión"}.get(n, n)

# Atajos explicados, por secciones: (teclas, qué hace). Las teclas están escritas como las ve la persona; los atajos propios que añada
# en ~/.config/labwc/rc.xml y no estén aquí aparecen al final en «Personalizados».
CATALOGO = (
    (_("Aplicaciones"), (
        ("Super", _("Abre el lanzador de aplicaciones: escribe para buscar, ↑ ↓ para moverte, Intro para abrir")),
        ("Super + Espacio", _("Abre el lanzador (otra forma)")),
        ("Super + Intro", _("Abre una terminal nueva")),
        ("Ctrl + Alt + T", _("Abre una terminal nueva (siempre una ventana más, también en el mismo escritorio)")),
        ("Super + E", _("Abre Archivos")),
        ("Super + C", _("Abre el calendario")),
        ("Super + L", _("Bloquea la pantalla")),
        ("Super + F1", _("Abre los manuales del sistema (con buscador)")),
    )),
    (_("Ventanas"), (
        ("Alt + Tab", _("Cambia a la siguiente ventana (Alt + Mayús + Tab, a la anterior)")),
        ("Super + Q", _("Cierra la ventana activa")),
        ("Super + M  /  Super + H", _("Minimiza la ventana")),
        ("Super + F", _("Pone la ventana en pantalla completa")),
        ("Super + ↑", _("Maximiza o restaura la ventana")),
        ("Super + ←  /  Super + →", _("Acopla la ventana a la mitad izquierda o derecha")),
        ("Super + D", _("Muestra el escritorio (oculta todas las ventanas)")),
        ("Alt + arrastrar", _("Mueve la ventana desde cualquier punto; con clic derecho, la redimensiona")),
    )),
    (_("Escritorios"), (
        ("Super + 1 … 4", _("Va al escritorio 1 a 4")),
        ("Super + Mayús + 1 … 4", _("Manda la ventana activa al escritorio 1 a 4")),
        ("Ctrl + Alt + ←  /  →", _("Va al escritorio anterior o siguiente")),
        ("Ctrl + Alt + 1 … 4", _("Va al escritorio 1 a 4")),
        ("Super + Tab", _("Muestra todos los escritorios")),
        ("Super + A", _("Muestra todas las ventanas (vista general)")),
    )),
    (_("Capturas y grabación"), (
        ("Impr. Pant.", _("Captura toda la pantalla y abre el editor (flechas, texto, ocultar datos, recortar)")),
        ("Mayús + Impr. Pant.", _("Captura una región: arrastra con el ratón; Esc cancela")),
        ("Super + Mayús + S", _("Abre el capturador con opciones (retraso, grabar)")),
        ("Super + Mayús + R", _("Empieza a grabar la pantalla; otra vez, para y guarda el vídeo")),
    )),
    (_("En Archivos"), (
        ("↑ ↓ ← →", _("Mueve la selección")),
        ("Intro", _("Abre la carpeta o el archivo seleccionado")),
        ("Retroceso  /  Alt + ↑", _("Sube a la carpeta superior")),
        ("Alt + ←  /  Alt + →", _("Atrás y adelante en el historial")),
        ("Ctrl + Mayús + N", _("Crea una carpeta nueva y deja su nombre listo para escribir")),
        ("Ctrl + Alt + N", _("Crea un documento de texto nuevo")),
        ("F2", _("Renombra el elemento seleccionado, en el mismo sitio")),
        ("Supr", _("Manda a la papelera")),
        ("Ctrl + C  /  Ctrl + X  /  Ctrl + V", _("Copiar, cortar y pegar")),
        ("Ctrl + D", _("Duplica el elemento")),
        ("Ctrl + A", _("Selecciona todo")),
        ("Alt + Intro", _("Propiedades: permisos y compartir en la red")),
        ("Ctrl + H", _("Muestra u oculta los archivos ocultos")),
        ("F3  ·  Tab  ·  F5  ·  F6", _("Divide en dos paneles · cambia de panel · copia · mueve al otro panel")),
    )),
    (_("En la terminal"), (
        ("Ctrl + Mayús + T", _("Pestaña nueva")),
        ("Ctrl + Mayús + W", _("Cierra la pestaña")),
        ("Ctrl + Mayús + C  /  V", _("Copiar y pegar")),
        ("micro archivo", _("Editor para programar: Ctrl + S guarda, Ctrl + Q sale, Ctrl + G ayuda")),
    )),
)

def _heading(txt):
    return Gtk.Label(label=txt, xalign=0, css_classes=["title-4"], margin_top=14)

class Atajos(Page):
    title = _("Atajos de teclado"); icon = "owee-set-shortcuts"; group = "Sistema"; order = 30; keywords = _("teclas combinaciones super capturas grabar archivos")
    def build(self, app):
        b = page_box(_("Atajos de teclado"), _("Todo se puede hacer sin ratón. Para añadir o cambiar atajos, edita ~/.config/labwc/rc.xml (se aplican con `labwc --reconfigure`)."))
        for sec, items in CATALOGO:
            b.append(_heading(sec))
            for keys, what in items:
                k = Gtk.Label(label=keys, css_classes=["heading"], xalign=1, wrap=True, justify=Gtk.Justification.RIGHT)
                b.append(row(what, k))
        # atajos propios: los de rc.xml que no son de fábrica
        try: root = ET.parse(rcxml.USER if os.path.exists(rcxml.USER) else rcxml.SYSTEM).getroot()
        except (OSError, ET.ParseError): root = None
        if root is not None and os.path.exists(rcxml.USER):
            try: base = {kb.get("key") for kb in ET.parse(rcxml.SYSTEM).getroot().iter("keybind")}
            except (OSError, ET.ParseError): base = set()
            own = [kb for kb in root.iter("keybind") if kb.get("key") not in base]
            if own:
                b.append(_heading(_("Personalizados")))
                for kb in own:
                    acts = [describe(a) for a in kb.findall("action")]
                    if acts: b.append(row(" · ".join(acts), Gtk.Label(label=pretty(kb.get("key", "")), css_classes=["heading"])))
        return scrolled(b)
PAGE = Atajos()
