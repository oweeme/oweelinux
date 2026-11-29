#!/usr/bin/env python3
"""Aplicaciones web de OweeLinux: convierte cualquier sitio en una aplicación con su ventana, su icono y su perfil propios (lo que otros llaman PWA),
sin depender de que el navegador permita instalarlas. Cada una es un lanzador (.desktop) en ~/.local/share/applications con un perfil aparte.
Motores: Chromium (`--app`, el más compatible) y Epiphany (WebKitGTK, el más ligero).

Uso en terminal:
  owee-webapp create --name Nombre --url https://sitio.com [--engine chromium|epiphany] [--icon archivo.png]
  owee-webapp list
  owee-webapp remove ID [--keep-data]
"""
import argparse, html, os, re, shutil, sys, urllib.parse, urllib.request

HOME = os.path.expanduser("~")
DATA = os.environ.get("XDG_DATA_HOME", os.path.join(HOME, ".local", "share"))
APPS = os.path.join(DATA, "applications")
BASE = os.path.join(DATA, "owee", "webapps")          # un directorio por aplicación: perfil/ e icono
ENGINES = {"chromium": ("chromium", "Chromium"), "epiphany": ("epiphany", "Epiphany")}
MARK = "X-Owee-WebApp=true"


def available_engines():
    """Motores instalados, en orden de preferencia."""
    return [k for k, (exe, _n) in ENGINES.items() if shutil.which(exe)]


def slug(name):
    s = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
    return (s or "app")[:40]


def normalize_url(url):
    url = url.strip()
    if not re.match(r"^[a-z][a-z0-9+.-]*://", url, re.I):
        url = "https://" + url
    p = urllib.parse.urlparse(url)
    if p.scheme not in ("http", "https") or not p.netloc:
        raise ValueError("La dirección debe empezar por http:// o https://")
    return url


def _fetch(url, limit):
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (X11; Linux x86_64) OweeLinux"})
    with urllib.request.urlopen(req, timeout=8) as r:
        return r.read(limit), r.headers.get("Content-Type", "")


def fetch_icon(url, dest_dir):
    """Busca el icono del sitio (apple-touch-icon o favicon) y lo guarda; devuelve la ruta o None."""
    try:
        page, _ct = _fetch(url, 300_000)
        text = page.decode("utf-8", "replace")
        cands = []
        for m in re.finditer(r"<link\b[^>]*>", text, re.I):
            tag = m.group(0)
            rel = re.search(r'rel=["\']([^"\']+)["\']', tag, re.I)
            href = re.search(r'href=["\']([^"\']+)["\']', tag, re.I)
            if not rel or not href or "icon" not in rel.group(1).lower():
                continue
            size = re.search(r'sizes=["\'](\d+)x\d+["\']', tag, re.I)
            score = (1000 if "apple-touch" in rel.group(1).lower() else 0) + (int(size.group(1)) if size else 16)
            cands.append((score, urllib.parse.urljoin(url, html.unescape(href.group(1)))))
        cands.sort(reverse=True)
        cands.append((0, urllib.parse.urljoin(url, "/favicon.ico")))
        for _s, u in cands[:4]:
            try:
                data, ct = _fetch(u, 2_000_000)
            except Exception:
                continue
            ext = ".svg" if "svg" in ct or u.lower().split("?")[0].endswith(".svg") else ".png" if data[:4] == b"\x89PNG" else ".ico"
            path = os.path.join(dest_dir, "icono" + ext)
            with open(path, "wb") as f:
                f.write(data)
            if _loads(path):
                return path
            os.remove(path)
    except Exception:
        pass
    return None


def _loads(path):
    """¿Es una imagen que GTK puede mostrar? (sin GTK instalado, se da por buena)"""
    try:
        import gi
        gi.require_version("GdkPixbuf", "2.0")
        from gi.repository import GdkPixbuf
        GdkPixbuf.Pixbuf.new_from_file(path)
        return True
    except ImportError:
        return True
    except Exception:
        return False


def letter_icon(name, dest_dir):
    """Icono de reserva: la inicial sobre un cuadrado redondeado de color (el color sale del nombre)."""
    colors = ["#2A9D8F", "#E76F51", "#8AB17D", "#E9C46A", "#4D908E", "#9B5DE5", "#F28482", "#277DA1"]
    c = colors[sum(map(ord, name)) % len(colors)]
    ch = html.escape((name.strip()[:1] or "?").upper())
    svg = ('<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">'
           f'<rect width="128" height="128" rx="28" fill="{c}"/>'
           f'<text x="64" y="86" font-family="Sans" font-size="70" font-weight="bold" text-anchor="middle" fill="#ffffff">{ch}</text></svg>')
    path = os.path.join(dest_dir, "icono.svg")
    with open(path, "w", encoding="utf-8") as f:
        f.write(svg)
    return path


def _exec_line(engine, app_id, url, profile):
    cls = "owee-webapp-" + app_id
    if engine == "epiphany":
        return f'epiphany --application-mode --profile="{profile}" "{url}"', cls
    return f'chromium --app="{url}" --user-data-dir="{profile}" --class={cls} --name={cls}', cls


def create(name, url, engine=None, icon=None):
    """Crea la aplicación web. Devuelve (id, ruta del .desktop). Lanza ValueError con un mensaje legible si algo falla."""
    name = name.strip()
    url = normalize_url(url)
    if not name:
        name = urllib.parse.urlparse(url).netloc.replace("www.", "").split(".")[0].capitalize()
    engines = available_engines()
    engine = engine or (engines[0] if engines else "chromium")
    if engine not in ENGINES:
        raise ValueError("Motor desconocido: " + engine)
    if engine not in engines:
        raise ValueError(f"{ENGINES[engine][1]} no está instalado en este equipo.")
    app_id = slug(name)
    base = os.path.join(BASE, app_id)
    if os.path.exists(os.path.join(APPS, f"owee-webapp-{app_id}.desktop")):
        raise ValueError(f"Ya hay una aplicación web llamada «{name}». Elige otro nombre o quítala primero.")
    os.makedirs(os.path.join(base, "perfil"), exist_ok=True)
    ico = None
    if icon and os.path.isfile(icon) and _loads(icon):
        ext = os.path.splitext(icon)[1].lower() or ".png"
        ico = os.path.join(base, "icono" + ext)
        shutil.copyfile(icon, ico)
    ico = ico or fetch_icon(url, base) or letter_icon(name, base)
    cmd, cls = _exec_line(engine, app_id, url, os.path.join(base, "perfil"))
    os.makedirs(APPS, exist_ok=True)
    path = os.path.join(APPS, f"owee-webapp-{app_id}.desktop")
    safe_name = name.replace("\n", " ")
    with open(path, "w", encoding="utf-8") as f:
        f.write("[Desktop Entry]\nType=Application\n"
                f"Name={safe_name}\nComment={url}\nExec={cmd}\nIcon={ico}\n"
                f"StartupWMClass={cls}\nCategories=Network;\nTerminal=false\n"
                f"{MARK}\nX-Owee-WebApp-ID={app_id}\nX-Owee-WebApp-URL={url}\nX-Owee-WebApp-Engine={engine}\n")
    os.chmod(path, 0o755)
    return app_id, path


def list_apps():
    """Lista las aplicaciones web creadas: [{id, name, url, engine, icon, path}]."""
    out = []
    try:
        names = sorted(os.listdir(APPS))
    except OSError:
        return out
    for fn in names:
        if not (fn.startswith("owee-webapp-") and fn.endswith(".desktop")):
            continue
        path = os.path.join(APPS, fn)
        try:
            kv = dict(l.rstrip("\n").split("=", 1) for l in open(path, encoding="utf-8") if "=" in l and not l.startswith("#"))
        except OSError:
            continue
        if kv.get("X-Owee-WebApp") != "true":
            continue
        out.append({"id": kv.get("X-Owee-WebApp-ID", fn[12:-8]), "name": kv.get("Name", fn), "url": kv.get("X-Owee-WebApp-URL", ""),
                    "engine": kv.get("X-Owee-WebApp-Engine", "chromium"), "icon": kv.get("Icon", ""), "path": path})
    return out


def remove(app_id, keep_data=False):
    """Quita el lanzador y, salvo que se pida lo contrario, su perfil (sesión, cookies, datos)."""
    if not re.fullmatch(r"[a-z0-9-]{1,40}", app_id):
        raise ValueError("Identificador no válido")
    try:
        os.remove(os.path.join(APPS, f"owee-webapp-{app_id}.desktop"))
    except FileNotFoundError:
        pass
    if not keep_data:
        shutil.rmtree(os.path.join(BASE, app_id), ignore_errors=True)


def main(argv):
    ap = argparse.ArgumentParser(prog="owee-webapp", description="Crea aplicaciones web (PWA) con ventana, icono y perfil propios.")
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("create"); c.add_argument("--name", default=""); c.add_argument("--url", required=True)
    c.add_argument("--engine", choices=list(ENGINES)); c.add_argument("--icon")
    sub.add_parser("list")
    r = sub.add_parser("remove"); r.add_argument("id"); r.add_argument("--keep-data", action="store_true")
    a = ap.parse_args(argv)
    try:
        if a.cmd == "create":
            i, p = create(a.name, a.url, a.engine, a.icon)
            print(f"Creada «{i}»: {p}")
        elif a.cmd == "list":
            for x in list_apps():
                print(f"{x['id']}\t{x['name']}\t{x['engine']}\t{x['url']}")
        else:
            remove(a.id, a.keep_data)
            print("Quitada.")
    except ValueError as e:
        print("owee-webapp:", e, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
