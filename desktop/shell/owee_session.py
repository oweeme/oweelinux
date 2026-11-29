#!/usr/bin/env python3
"""Aplicaciones al iniciar y recuperación de ventanas de OweeLinux.
  owee-session autostart   abre los lanzadores de ~/.config/autostart (los que gestiona Ajustes → Inicio de sesión)
  owee-session save        bucle: cada 30 s anota qué aplicaciones hay abiertas y en qué escritorio (lo lanza owee-lite-start)
  owee-session restore     vuelve a abrir lo anotado (lo lanza owee-lite-start solo si la sesión anterior terminó mal)
  owee-session status      qué se anotó la última vez
Ajuste en ~/.config/owee/session.json: {"restore": "never" | "crash" | "always"}  (por defecto «crash»: solo tras un cierre inesperado)."""
import glob, json, os, re, subprocess, sys, time

HOME = os.path.expanduser("~")
CONF = os.environ.get("XDG_CONFIG_HOME", os.path.join(HOME, ".config"))
STATE = os.environ.get("XDG_STATE_HOME", os.path.join(HOME, ".local", "state"))
AUTOSTART = os.path.join(CONF, "autostart")
SETTINGS = os.path.join(CONF, "owee", "session.json")
SAVED = os.path.join(STATE, "owee", "session.json")
IGNORE = re.compile(r"^(owee-panel|owee-dock|owee-wallpaper|owee-lock.*|gtklock|org\.oweelinux\.(PanelPrototype|DesktopIcons|Welcome)|owee_icons\.py|org\.oweelinux\.Setup|)$", re.I)
SHOWN_IN = {"oweelite", "labwc", "wlroots"}


def mode():
    try: return json.load(open(SETTINGS)).get("restore", "crash")
    except (OSError, ValueError): return "crash"


def kf(path):
    """Lee un .desktop como {clave: valor} del grupo [Desktop Entry]."""
    d, ok = {}, False
    try:
        for l in open(path, encoding="utf-8", errors="replace"):
            l = l.strip()
            if l.startswith("["): ok = l == "[Desktop Entry]"; continue
            if ok and "=" in l and not l.startswith("#"):
                k, v = l.split("=", 1); d.setdefault(k.strip(), v.strip())
    except OSError: pass
    return d


def log(msg):
    try:
        os.makedirs(os.path.join(STATE, "owee"), exist_ok=True)
        with open(os.path.join(STATE, "owee", "session.log"), "a") as f: f.write(time.strftime("%F %T ") + msg + "\n")
    except OSError: pass


def wait_shell(limit=40):
    """Espera a que el panel responda: abrir aplicaciones antes de que el escritorio esté listo es lo que las hace fallar en el arranque."""
    for _i in range(limit):
        try:
            if subprocess.run(["owee", "windows", "--json"], capture_output=True, timeout=5).returncode == 0: return
        except Exception: pass
        time.sleep(1)


def autostart():
    wait_shell(); log("autostart")
    for f in sorted(glob.glob(os.path.join(AUTOSTART, "*.desktop"))):
        d = kf(f)
        if d.get("Hidden", "").lower() == "true" or d.get("X-GNOME-Autostart-enabled", "").lower() == "false": continue
        only = {x.lower() for x in d.get("OnlyShowIn", "").split(";") if x}
        if only and not (only & SHOWN_IN): continue
        try: delay = max(0, min(int(d.get("X-GNOME-Autostart-Delay", "0")), 120))
        except ValueError: delay = 0
        log("lanzo " + f)
        subprocess.Popen(["sh", "-c", 'sleep "$1"; exec gio launch "$2" 2>>"$3"', "x", str(delay), f, os.path.join(STATE, "owee", "session.log")], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)


def windows():
    try: return json.loads(subprocess.run(["owee", "windows", "--json"], capture_output=True, text=True, timeout=5).stdout or "[]")
    except Exception: return []


def desktop_file_for(app_id):
    """Busca el .desktop de una ventana: por nombre (app_id.desktop) o por StartupWMClass."""
    want = app_id.lower()
    dirs = [os.path.join(HOME, ".local/share/applications"), "/usr/share/applications", "/usr/local/share/applications"]
    for base in dirs:
        for n in (app_id + ".desktop", want + ".desktop"):
            p = os.path.join(base, n)
            if os.path.isfile(p): return p
    for base in dirs:
        for p in glob.glob(os.path.join(base, "*.desktop")):
            if kf(p).get("StartupWMClass", "").lower() == want: return p
    return None


def snapshot():
    seen, out = set(), []
    for w in windows():
        a = w.get("app_id", "")
        if IGNORE.match(a) or a.lower() in seen: continue
        f = desktop_file_for(a)
        if not f: continue
        seen.add(a.lower()); out.append({"app_id": a, "file": f, "desktop": w.get("desktop", 0) or 1})
    return out


def write_saved(apps):
    os.makedirs(os.path.dirname(SAVED), exist_ok=True)
    tmp = SAVED + ".tmp"; json.dump({"time": int(time.time()), "apps": apps}, open(tmp, "w")); os.replace(tmp, SAVED); os.sync()


def save_loop():
    if mode() == "never": return
    last = None
    while True:
        apps = snapshot()
        # una lista vacía no pisa lo anotado: así un cierre a medias de la sesión no borra lo que había
        if apps and apps != last:
            write_saved(apps); last = apps
        time.sleep(30)
        if mode() == "never": return


def restore():
    if mode() == "never": return
    try: apps = json.load(open(SAVED)).get("apps", [])
    except (OSError, ValueError): return
    running = {w.get("app_id", "").lower() for w in windows()}
    by_desktop = {}
    for a in apps[:20]:
        if a["app_id"].lower() in running or not os.path.isfile(a["file"]): continue
        by_desktop.setdefault(int(a.get("desktop") or 1), []).append(a)
    for n in sorted(by_desktop):
        subprocess.run(["owee", "desktop", str(n)], capture_output=True, timeout=5)
        for a in by_desktop[n]:
            subprocess.Popen(["gio", "launch", a["file"]], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
            time.sleep(1.5)
        time.sleep(4)          # que las ventanas se abran en este escritorio antes de pasar al siguiente
    subprocess.run(["owee", "desktop", "1"], capture_output=True, timeout=5)


def status():
    try: d = json.load(open(SAVED))
    except (OSError, ValueError): print("Aún no se ha anotado nada."); return
    print("Anotado hace %d s:" % (time.time() - d.get("time", 0)))
    for a in d.get("apps", []): print("  escritorio %s  %s" % (a.get("desktop"), os.path.basename(a["file"])))


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    {"autostart": autostart, "save": save_loop, "restore": restore, "status": status}.get(cmd, lambda: print(__doc__))()
