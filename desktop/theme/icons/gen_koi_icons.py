#!/usr/bin/env python3
"""Íconos a todo color de OweeLinux (estilo "OweeKoi"): carpetas redondeadas con hoja de papel, apps en "squircle" con degradado, papelera, discos y documentos.
Dibujo ORIGINAL (inspirado en la limpieza de temas como WhiteSur, sin copiar ninguno): la paleta sale del pez koi del autor (verde estanque, coral, crema, ocre).
Uso: gen_koi_icons.py DESTINO/TEMA   -> escribe scalable/{places,apps,devices,mimetypes}/*.svg y devuelve las líneas de directorios para index.theme (ver gen_icons.py)."""
import os, sys

TEAL, TEAL_L, TEAL_D = "#20776A", "#2FA394", "#12433C"
CORAL, CREAM, BROWN, ORANGE = "#FF5F47", "#FDEBAA", "#4A3F3A", "#FF9955"

# Colores de carpeta: (hoja trasera oscura, frente claro, frente oscuro)
FOLDERS = {"": (TEAL_D, "#3DB5A4", TEAL), "blue": ("#1a4f9c", "#5fb0ff", "#2b7be0"), "green": ("#1c7a3a", "#6fe08a", "#2fb85a"), "yellow": ("#a8800a", "#ffd95a", "#f0b429"),
           "orange": ("#b34d0e", "#ffab5e", "#f57c1f"), "red": ("#a3201c", "#ff7f78", "#e5392f"), "violet": ("#5b2f9e", "#b794f6", "#8450e0"), "pink": ("#a52f78", "#ff94c8", "#ec4a9d"),
           "grey": ("#4b565d", "#aeb8be", "#818c93"), "brown": ("#5b3d28", "#b98b68", "#8f6446"), "cyan": ("#1b6f7a", "#5ecbd8", "#3a9fae")}

# Glifos de 24x24 (trazo) para el frente de las carpetas especiales
G = {
    "documents": '<path d="M7 3.5h7l4 4V20a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V4.5a1 1 0 0 1 1-1z"/><path d="M14 3.5V8h4M9 12h6M9 15.5h6"/>',
    "download": '<path d="M12 4v11M7.5 10.8L12 15.3l4.5-4.5M5 19.5h14"/>',
    "music": '<path d="M9 17.5V6l9-2v11.5"/><circle cx="6.5" cy="17.5" r="2.5"/><circle cx="15.5" cy="15.5" r="2.5"/>',
    "pictures": '<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><path d="M4 16l4.8-4.8 3.8 3.8 2.6-2.6L20 16"/><circle cx="16" cy="9.2" r="1.3"/>',
    "videos": '<rect x="3.5" y="5.5" width="17" height="13" rx="2.5"/><path d="M10.5 9.3v5.4l4.6-2.7z"/>',
    "desktop": '<rect x="3.5" y="5" width="17" height="11.5" rx="2"/><path d="M9 20h6M12 16.5V20"/>',
    "templates": '<rect x="4" y="4" width="16" height="16" rx="2.5"/><path d="M4 9.5h16M9.5 9.5V20"/>',
    "publicshare": '<circle cx="7" cy="12" r="2.4"/><circle cx="17" cy="6.5" r="2.4"/><circle cx="17" cy="17.5" r="2.4"/><path d="M9.2 10.8l5.6-3.1M9.2 13.2l5.6 3.1"/>',
    "home": '<path d="M4 11.5L12 4.5l8 7M6.2 10v9.5h11.6V10M10 19.5v-5h4v5"/>',
}


# Insignias para decorar carpetas (en lugar de emojis): trazo blanco sobre el frente de la carpeta. Mismo orden que EMOJIS en Owee Files / owee_icons.py.
BADGES = {
    "star": '<path d="M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.9L12 17l-5.2 2.7 1-5.9L3.5 9.7l5.9-.8z"/>',
    "heart": '<path d="M12 20s-7.5-4.6-7.5-10A4.2 4.2 0 0 1 12 7.6 4.2 4.2 0 0 1 19.5 10c0 5.4-7.5 10-7.5 10z"/>',
    "home": G["home"], "work": '<rect x="3.5" y="7.5" width="17" height="12" rx="2.4"/><path d="M9 7.5V6a1.5 1.5 0 0 1 1.5-1.5h3A1.5 1.5 0 0 1 15 6v1.5M3.5 12.5h17"/>',
    "doc": G["documents"], "music": G["music"], "pictures": G["pictures"], "video": G["videos"],
    "books": '<rect x="4.5" y="4.5" width="4.5" height="15" rx="1"/><rect x="10" y="4.5" width="4.5" height="15" rx="1"/><path d="M16.2 6l3.6-.9 2.7 13.6-3.6.9z"/>',
    "school": '<path d="M2.5 9.5L12 5l9.5 4.5L12 14zM6.5 11.5v4.2c0 1 2.5 2.3 5.5 2.3s5.5-1.3 5.5-2.3v-4.2"/>',
    "tools": '<path d="M14.5 6.5a4 4 0 0 0-5 5L4 17l3 3 5.5-5.5a4 4 0 0 0 5-5l-2.5 2.5-2.2-.5-.5-2.2z"/>',
    "laptop": '<path d="M5 6.5h14a1 1 0 0 1 1 1V15H4V7.5a1 1 0 0 1 1-1zM2.5 18h19"/>',
    "rocket": '<path d="M12 3c3.5 2 5 5.5 4.5 10l-2.5 2.5h-4L7.5 13C7 8.5 8.5 5 12 3zM9.5 15.5L7 18.5l3 .5M14.5 15.5l2.5 3-3 .5"/><circle cx="12" cy="10" r="1.6"/>',
    "game": '<path d="M7 8h10a4 4 0 0 1 4 4v1.5a3 3 0 0 1-5.4 1.8L15 14.5H9l-.6.8A3 3 0 0 1 3 13.5V12a4 4 0 0 1 4-4zM8 10.5v3M6.5 12h3M16 11.5h.01M18 13h.01"/>',
    "globe": '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c3 3 3 14 0 17M12 3.5c-3 3-3 14 0 17"/>',
    "lock": '<rect x="5" y="10.5" width="14" height="10" rx="2.4"/><path d="M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5"/>',
    "cloud": '<path d="M7 18.5a4.5 4.5 0 0 1-.5-9A6 6 0 0 1 18 10.5a4 4 0 0 1-.5 8z"/>',
    "box": '<path d="M12 3.5l8 4.2v8.6l-8 4.2-8-4.2V7.7zM4 7.7l8 4.3 8-4.3M12 12v8.5"/>',
    "receipt": '<path d="M6 3.5h12v17l-2-1.5-2 1.5-2-1.5-2 1.5-2-1.5zM9 8.5h6M9 12h6"/>',
    "trophy": '<path d="M8 4.5h8v5a4 4 0 0 1-8 0zM8 6.5H5v1.5a3 3 0 0 0 3 3M16 6.5h3v1.5a3 3 0 0 1-3 3M12 13.5v3.5M8.5 20h7"/>',
    "flame": '<path d="M12 3.5c1 3.5 5 5.5 5 10a5 5 0 0 1-10 0c0-2 1-3.2 2-4 .3 1.2 1 1.8 1.7 2C10.5 8.5 10.7 5.5 12 3.5z"/>',
    "palette": '<path d="M12 3a9 9 0 1 0 0 18c1.2 0 1.8-.9 1.4-1.9-.5-1.1.1-2.1 1.3-2.1H17a4 4 0 0 0 4-4c0-5-4-10-9-10z"/><circle cx="7.6" cy="11" r="1"/><circle cx="10.2" cy="7.3" r="1"/><circle cx="14.8" cy="7.3" r="1"/>',
    "sprout": '<path d="M12 20v-8M12 12c0-4 3-6 7-6 0 4-3 6-7 6zM12 14c0-3-2.2-5-6-5 0 3.2 2.2 5 6 5z"/>',
    "folder": '<path d="M3.5 7a2 2 0 0 1 2-2h4l2 2.5h7a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>',
}


def head(extra=""):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256">{extra}'


def folder_svg(color, glyph=None, open_=False):
    back, hi, lo = FOLDERS[color]
    sheet = f'<rect x="34" y="{66 if open_ else 74}" width="188" height="70" rx="8" fill="{CREAM}"/><rect x="34" y="{66 if open_ else 74}" width="188" height="70" rx="8" fill="#000" opacity="0.05"/>'
    top = 104 if open_ else 96
    front = (f'<path d="M20 {top + 14}a14 14 0 0 1 14-14h188a14 14 0 0 1 14 14v{216 - top - 28}a14 14 0 0 1-14 14H34a14 14 0 0 1-14-14z" fill="url(#f)"/>'
             f'<path d="M21 {top + 14}a13 13 0 0 1 13-13h188a13 13 0 0 1 13 13" fill="none" stroke="#fff" stroke-opacity="0.45" stroke-width="2"/>')
    if open_:
        front = (f'<path d="M14 {top + 20}a14 14 0 0 1 14-14h200a14 14 0 0 1 13.6 17.4l-17 66.2a14 14 0 0 1-13.6 10.4H34a14 14 0 0 1-14-14z" fill="url(#f)"/>')
    g = ""
    if glyph:
        g = f'<g transform="translate(98 {top + 36}) scale(2.55)" fill="none" stroke="#fff" stroke-opacity="0.9" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">{G[glyph]}</g>'
    return (head(f'<defs><linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{back}"/><stop offset="1" stop-color="{back}" stop-opacity="0.8"/></linearGradient>'
                 f'<linearGradient id="f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{hi}"/><stop offset="1" stop-color="{lo}"/></linearGradient>'
                 '<filter id="s" x="-20%" y="-20%" width="140%" height="160%"><feGaussianBlur stdDeviation="5"/></filter></defs>')
            + '<ellipse cx="128" cy="226" rx="96" ry="9" fill="#000" opacity="0.28" filter="url(#s)"/>'
            + '<path d="M20 52a14 14 0 0 1 14-14h58a14 14 0 0 1 10 4.2l10 10.3h102a14 14 0 0 1 14 14v138a14 14 0 0 1-14 14H34a14 14 0 0 1-14-14z" fill="url(#b)"/>'
            + sheet + front + g + '</svg>\n')


def squircle(body, c1=TEAL_L, c2=TEAL_D, glyph_color="#fff"):
    """Icono de aplicación: cuadrado muy redondeado con degradado, brillo arriba y sombra suave."""
    return (head(f'<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{c1}"/><stop offset="1" stop-color="{c2}"/></linearGradient>'
                 '<linearGradient id="h" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="0.32"/><stop offset="0.5" stop-color="#fff" stop-opacity="0"/></linearGradient>'
                 '<filter id="s" x="-20%" y="-20%" width="140%" height="150%"><feGaussianBlur stdDeviation="6"/></filter></defs>')
            + '<rect x="22" y="30" width="212" height="212" rx="58" fill="#000" opacity="0.3" filter="url(#s)"/>'
            + '<rect x="20" y="16" width="216" height="216" rx="58" fill="url(#g)"/><rect x="20" y="16" width="216" height="216" rx="58" fill="url(#h)"/>'
            + f'<g color="{glyph_color}">{body}</g></svg>\n')


def glyph(d, w=2.0, fill="none"):
    return f'<g transform="translate(128 124) scale(6.6) translate(-12 -12)" fill="{fill}" stroke="#fff" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round">{d}</g>'


def koi_body():
    """El pez del logo, redibujado en vector: cuerpo crema con manchas coral y ocre, cola y aleta coral, ojo naranja; sobre ondas de estanque."""
    return ('<g fill="none" stroke="#fff" stroke-opacity="0.13" stroke-width="3"><ellipse cx="86" cy="196" rx="52" ry="22"/><ellipse cx="86" cy="196" rx="30" ry="12"/><ellipse cx="190" cy="70" rx="40" ry="16"/></g>'
            '<defs><linearGradient id="k" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#FFF6CC"/><stop offset="1" stop-color="#F7DD8E"/></linearGradient>'
            '<linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FF7A5E"/><stop offset="1" stop-color="#E8452F"/></linearGradient></defs>'
            '<g transform="translate(128 124) scale(0.25) translate(-492 -445)">'
            '<path d="M505 135C500 170 560 220 620 265C670 300 690 340 695 400C700 350 725 320 725 275C725 255 700 255 690 235C685 190 670 155 635 152C615 152 610 170 590 160C570 150 545 115 520 118Z" fill="url(#t)"/>'
            '<path d="M600 690C640 650 720 625 790 640C820 650 815 680 790 685C765 685 745 670 735 690C735 710 715 718 700 710C670 690 630 690 600 690Z" fill="url(#t)"/>'
            '<path d="M165 665C165 600 230 560 300 555C420 545 540 520 600 450C625 415 630 340 620 305C660 350 690 400 690 440L690 560C690 590 670 615 650 610C600 690 450 770 340 773C250 775 165 730 165 665Z" fill="url(#k)"/>'
            '<path d="M300 555C400 545 480 525 520 500C525 530 500 545 470 560C450 575 470 600 440 612C400 620 350 600 320 608C295 600 295 570 300 555Z" fill="url(#t)"/>'
            f'<path d="M470 412C500 405 530 420 530 440C525 480 480 505 430 516C460 490 465 450 470 412Z" fill="{BROWN}"/>'
            f'<path d="M688 442C668 440 660 460 665 470C645 480 650 500 640 520C615 540 615 580 650 610C685 590 690 560 690 540Z" fill="{BROWN}"/>'
            f'<ellipse cx="214" cy="681" rx="33" ry="27" fill="{ORANGE}"/><ellipse cx="203" cy="685" rx="7" ry="5" fill="#fff"/></g>')


def trash(full):
    junk = f'<path d="M98 76l10-22 24 9-6 14M146 78l20-16 16 16" fill="none" stroke="{CREAM}" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"/>' if full else ""
    return (head('<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#9fb3ad"/><stop offset="1" stop-color="#5e726c"/></linearGradient><filter id="s"><feGaussianBlur stdDeviation="5"/></filter></defs>')
            + '<ellipse cx="128" cy="232" rx="70" ry="8" fill="#000" opacity="0.28" filter="url(#s)"/>' + junk
            + '<path d="M54 84h148l-10 134a14 14 0 0 1-14 13H78a14 14 0 0 1-14-13z" fill="url(#g)" fill-opacity="0.92"/>'
            + '<g stroke="#fff" stroke-opacity="0.45" stroke-width="7" stroke-linecap="round"><path d="M96 112v92M128 112v92M160 112v92"/></g>'
            + '<rect x="40" y="62" width="176" height="24" rx="12" fill="#c9d6d2"/><rect x="40" y="62" width="176" height="24" rx="12" fill="#fff" opacity="0.25"/>'
            + '<path d="M104 62v-6a10 10 0 0 1 10-10h28a10 10 0 0 1 10 10v6" fill="none" stroke="#c9d6d2" stroke-width="10"/></svg>\n')


def drive(kind):
    body = {"harddisk": '<rect x="24" y="92" width="208" height="92" rx="20" fill="url(#d)"/><circle cx="196" cy="140" r="9" fill="#2FE08B"/><rect x="48" y="132" width="76" height="16" rx="8" fill="#000" opacity="0.28"/>',
            "removable": '<rect x="44" y="96" width="168" height="84" rx="18" fill="url(#d)"/><rect x="204" y="118" width="14" height="40" rx="4" fill="#cdd9d5"/><circle cx="76" cy="138" r="8" fill="#2FE08B"/>',
            "server": '<rect x="48" y="40" width="160" height="56" rx="14" fill="url(#d)"/><rect x="48" y="104" width="160" height="56" rx="14" fill="url(#d)"/><rect x="48" y="168" width="160" height="48" rx="14" fill="url(#d)"/>'
                      '<g fill="#2FE08B"><circle cx="76" cy="68" r="6"/><circle cx="76" cy="132" r="6"/><circle cx="76" cy="192" r="6"/></g>'}[kind]
    return (head('<defs><linearGradient id="d" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#9db0aa"/><stop offset="1" stop-color="#56696a"/></linearGradient><filter id="s"><feGaussianBlur stdDeviation="5"/></filter></defs>')
            + '<ellipse cx="128" cy="226" rx="90" ry="8" fill="#000" opacity="0.28" filter="url(#s)"/>' + body + '</svg>\n')


def doc(kind):
    """Hoja con esquina doblada y una marca de color según el tipo."""
    marks = {"text": '<path d="M70 120h116M70 150h116M70 180h76" stroke="#8aa09a" stroke-width="10" stroke-linecap="round"/>', "pdf": f'<rect x="64" y="140" width="128" height="52" rx="12" fill="{CORAL}"/><text x="128" y="178" font-family="sans-serif" font-weight="700" font-size="34" text-anchor="middle" fill="#fff">PDF</text>',
             "image": f'<rect x="64" y="104" width="128" height="92" rx="12" fill="#bfe3dd"/><path d="M64 180l38-38 30 30 20-20 40 40v4H76a12 12 0 0 1-12-12z" fill="{TEAL}"/><circle cx="160" cy="132" r="10" fill="{ORANGE}"/>',
             "audio": f'<g fill="none" stroke="{TEAL}" stroke-width="12" stroke-linecap="round" stroke-linejoin="round"><path d="M110 188V118l60-14v70"/></g><circle cx="94" cy="190" r="16" fill="{TEAL}"/><circle cx="154" cy="176" r="16" fill="{TEAL}"/>',
             "video": f'<rect x="60" y="112" width="136" height="88" rx="14" fill="{TEAL}"/><path d="M114 134v44l38-22z" fill="#fff"/>',
             "zip": f'<rect x="108" y="64" width="40" height="128" rx="6" fill="{ORANGE}"/><g fill="#fff" opacity="0.85"><rect x="120" y="76" width="16" height="10"/><rect x="120" y="96" width="16" height="10"/><rect x="120" y="116" width="16" height="10"/></g>',
             "generic": f'<circle cx="128" cy="152" r="34" fill="none" stroke="{TEAL}" stroke-width="12"/>'}[kind]
    return (head('<defs><linearGradient id="p" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#dfe9e6"/></linearGradient><filter id="s"><feGaussianBlur stdDeviation="5"/></filter></defs>')
            + '<ellipse cx="128" cy="236" rx="74" ry="7" fill="#000" opacity="0.28" filter="url(#s)"/>'
            + '<path d="M52 30a14 14 0 0 1 14-14h92l50 50v158a14 14 0 0 1-14 14H66a14 14 0 0 1-14-14z" fill="url(#p)"/>'
            + '<path d="M158 16l50 50h-36a14 14 0 0 1-14-14z" fill="#b6c9c4"/>' + marks + '</svg>\n')


def build(dest):
    w = lambda sub, name, text: (os.makedirs(os.path.join(dest, "scalable", sub), exist_ok=True), open(os.path.join(dest, "scalable", sub, name + ".svg"), "w").write(text))
    # --- lugares
    for c in FOLDERS:
        w("places", "folder-" + c if c else "folder", folder_svg(c))
    w("places", "folder-open", folder_svg("", open_=True)); w("places", "folder-drag-accept", folder_svg("", open_=True))
    for n, gl in (("documents", "documents"), ("download", "download"), ("music", "music"), ("pictures", "pictures"), ("videos", "videos"), ("desktop", "desktop"),
                  ("templates", "templates"), ("publicshare", "publicshare"), ("remote", "publicshare")):
        w("places", "folder-" + n, folder_svg("", gl))
    w("places", "user-home", folder_svg("", "home")); w("places", "user-desktop", folder_svg("", "desktop"))
    w("places", "inode-directory", folder_svg("")); w("places", "folder-visiting", folder_svg("", open_=True))
    w("places", "user-trash", trash(False)); w("places", "user-trash-full", trash(True))
    w("places", "network-server", drive("server")); w("places", "folder-network", folder_svg("", "publicshare"))
    for n in ("harddisk", "removable"):
        w("devices", "drive-" + n + ("-media" if n == "removable" else ""), drive(n))
    w("devices", "drive-harddisk-system", drive("harddisk")); w("devices", "drive-removable-media-usb", drive("removable"))
    w("devices", "computer", squircle(glyph('<rect x="3.5" y="5" width="17" height="11.5" rx="2"/><path d="M9 20h6M12 16.5V20"/>')))
    for n, d in BADGES.items():
        w("places", "owee-badge-" + n, f'<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{d}</svg>\n')
    # --- aplicaciones
    koi = squircle(koi_body())
    for n in ("owee-files", "system-file-manager", "org.oweelinux.files", "org.oweelinux.Files", "org.gnome.Nautilus"):
        w("apps", n, koi)
    A = {
        ("preferences-system", "owee-settings", "org.oweelinux.settings", "org.gnome.Settings"): glyph('<circle cx="12" cy="12" r="3.2"/><path d="M12 3v2.6M12 18.4V21M3 12h2.6M18.4 12H21M5.6 5.6l1.9 1.9M16.5 16.5l1.9 1.9M18.4 5.6l-1.9 1.9M7.5 16.5l-1.9 1.9"/>', 1.9),
        ("org.gnome.Software", "owee-store", "org.kde.discover"): glyph('<path d="M12 3.5l8 4.2v8.6l-8 4.2-8-4.2V7.7zM4 7.7l8 4.3 8-4.3M12 12v8.5"/>', 1.8),
        ("utilities-terminal", "foot", "org.gnome.Terminal", "terminal"): glyph('<path d="M5 8l4.5 4L5 16M12 17h7"/>', 2.2),
        ("utilities-system-monitor", "org.gnome.SystemMonitor", "owee-monitor"): glyph('<path d="M3 13h4l2.5-6 4 11 2.5-5H21"/>', 2.1),
        ("accessories-text-editor", "org.gnome.TextEditor", "gedit", "text-editor"): glyph('<path d="M7 3.5h7l4 4V20a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V4.5a1 1 0 0 1 1-1z"/><path d="M14 3.5V8h4M9 12.5h6M9 16h4"/>', 1.7),
        ("web-browser", "firefox-esr", "firefox", "org.kde.falkon", "falkon", "org.gnome.Epiphany", "internet-web-browser"): glyph('<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c3 3 3 14 0 17M12 3.5c-3 3-3 14 0 17"/>', 1.6),
        ("owee-calendar", "org.gnome.Calendar", "x-office-calendar"): glyph('<rect x="4" y="5.5" width="16" height="14.5" rx="2.6"/><path d="M4 10h16M8.5 3.5v4M15.5 3.5v4"/>', 1.8),
        ("libreoffice-writer", "libreoffice-startcenter"): glyph('<path d="M7 3.5h7l4 4V20a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V4.5a1 1 0 0 1 1-1z"/><path d="M14 3.5V8h4M9 12h6M9 15.5h6"/>', 1.7),
    }
    cols = {"preferences-system": ("#7d8e96", "#3d4a50"), "org.gnome.Software": (TEAL_L, TEAL_D), "utilities-terminal": ("#3c4b52", "#161e22"), "utilities-system-monitor": ("#3FBF8E", "#15614a"),
            "accessories-text-editor": ("#f0b85a", "#c27a22"), "web-browser": ("#4ea8e6", "#1d5fa0"), "owee-calendar": (CORAL, "#b8321f"), "libreoffice-writer": ("#5aa5ee", "#2a5fa6")}
    for names, body in A.items():
        c1, c2 = cols[names[0]]
        for n in names:
            w("apps", n, squircle(body, c1, c2))
    # Segunda tanda: oficina, medios, utilidades y las páginas de preferencias (antes salían de Papirus)
    B = [
        (("libreoffice-calc", "libreoffice-oasis-spreadsheet"), "#47c27a", "#17653d", glyph('<rect x="4" y="4.5" width="16" height="15" rx="2.4"/><path d="M4 9.5h16M4 14.5h16M10 4.5v15"/>', 1.7)),
        (("libreoffice-impress", "libreoffice-oasis-presentation"), "#ff8a5c", "#b83a1c", glyph('<rect x="3.5" y="5" width="17" height="11.5" rx="2.2"/><path d="M10.2 8.4v4.7l4-2.35zM12 16.5V20M8.5 20h7"/>', 1.7)),
        (("libreoffice-draw", "libreoffice-oasis-drawing"), "#f4c545", "#b8860f", glyph('<circle cx="8.3" cy="8.3" r="3.6"/><rect x="12.4" y="12.4" width="7.2" height="7.2" rx="1.6"/><path d="M4.5 19.5l3.8-6.6 3.8 6.6z"/>', 1.7)),
        (("libreoffice-math", "libreoffice-oasis-formula"), "#9a7be0", "#53348f", glyph('<path d="M17.5 5.5H7l5.5 6.5L7 18.5h10.5"/>', 2.1)),
        (("libreoffice-base", "libreoffice-oasis-database"), "#b98b68", "#6a452c", glyph('<ellipse cx="12" cy="6.5" rx="7" ry="2.8"/><path d="M5 6.5v11c0 1.6 3.1 2.8 7 2.8s7-1.2 7-2.8v-11M5 12c0 1.6 3.1 2.8 7 2.8s7-1.2 7-2.8"/>', 1.7)),
        (("libreoffice-startcenter", "libreoffice-main"), TEAL_L, TEAL_D, glyph('<rect x="4" y="4" width="7" height="7" rx="1.8"/><rect x="13" y="4" width="7" height="7" rx="1.8"/><rect x="4" y="13" width="7" height="7" rx="1.8"/><rect x="13" y="13" width="7" height="7" rx="1.8"/>', 1.7)),
        (("mpv", "org.gnome.Totem", "video-player"), "#7a6bd0", "#3b2f86", glyph('<circle cx="12" cy="12" r="8.5"/><path d="M10 8.4v7.2l6-3.6z"/>', 1.7)),
        (("org.gnome.DiskUtility", "gnome-disks", "drive-harddisk-app"), "#8c9ba2", "#46555c", glyph('<rect x="3.5" y="8" width="17" height="8.5" rx="2.4"/><path d="M7 12.2h5"/><circle cx="16.8" cy="12.2" r=".6"/>', 1.7)),
        (("org.gnome.FileRoller", "file-roller", "ark"), "#e9a35a", "#9c5a1a", glyph('<rect x="4.5" y="4" width="15" height="16.5" rx="2.4"/><path d="M12 4v6M10.3 7h3.4M10 12.5h4v4h-4z"/>', 1.7)),
        (("org.gnome.Loupe", "eog", "image-viewer"), "#56b8c9", "#1d6f80", glyph('<rect x="3.5" y="5" width="17" height="14" rx="2.5"/><path d="M4 16l4.8-4.8 3.8 3.8 2.6-2.6L20 16"/><circle cx="16" cy="9.2" r="1.3"/>', 1.7)),
        (("org.gnome.Papers", "evince", "okular", "org.kde.okular"), "#ef6a5c", "#a62b22", glyph('<path d="M7 3.5h7l4 4V20a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V4.5a1 1 0 0 1 1-1z"/><path d="M14 3.5V8h4M9 14.5l2 2 4-4"/>', 1.7)),
        (("fcitx", "input-keyboard-virtual", "preferences-desktop-keyboard", "org.fcitx.Fcitx5"), "#8c9ba2", "#46555c", glyph('<rect x="3" y="6.5" width="18" height="11" rx="2.4"/><path d="M6.5 10h.01M10 10h.01M14 10h.01M17.5 10h.01M8 14h8"/>', 1.7)),
        (("kfontview", "preferences-desktop-font", "preferences-desktop-font-installer", "font-x-generic"), "#8c9ba2", "#46555c", glyph('<path d="M4.5 19l6-14.5 6 14.5M6.6 14h7.8M17 19l2.5-6 2.5 6"/>', 1.8)),
    ]
    for names, c1, c2, body in B:
        for n in names: w("apps", n, squircle(body, c1, c2))
    gear = A[("preferences-system", "owee-settings", "org.oweelinux.settings", "org.gnome.Settings")]
    for n in ("preferences-desktop", "preferences-desktop-color", "preferences-desktop-cursors", "preferences-desktop-display-randr", "preferences-desktop-effects", "preferences-desktop-feedback",
              "preferences-desktop-filetype-association", "preferences-desktop-icons", "preferences-desktop-locale", "preferences-desktop-notification-bell", "preferences-desktop-plasma-theme",
              "preferences-desktop-theme", "preferences-desktop-theme-applications", "preferences-desktop-theme-global", "preferences-desktop-theme-windowdecorations", "preferences-desktop-user-password",
              "preferences-desktop-virtual", "preferences-desktop-wallpaper", "preferences-system-power-management", "preferences-system-tabbox", "preferences-system-users", "preferences-system-windows",
              "preferences-system-windows-actions", "systemsettings", "applications-system", "org.kde.systemsettings"):
        w("apps", n, squircle(gear, "#7d8e96", "#3d4a50"))
    w("apps", "application-x-executable", squircle(glyph('<path d="M8 6.5L3.5 12 8 17.5M16 6.5l4.5 5.5-4.5 5.5M13.6 4.5l-3.2 15"/>', 1.8), "#8c9ba2", "#46555c"))
    w("apps", "system-software-install", A_STORE if False else squircle(glyph('<path d="M12 3.5l8 4.2v8.6l-8 4.2-8-4.2V7.7zM4 7.7l8 4.3 8-4.3M12 12v8.5"/>', 1.8), TEAL_L, TEAL_D))
    calc = glyph('<rect x="5.5" y="3.5" width="13" height="17" rx="2.6"/><path d="M8.5 8h7M9 12h.01M12 12h.01M15 12h.01M9 16h.01M12 16h.01M15 16h.01"/>', 1.8)
    for n in ("owee-calc", "org.gnome.Calculator", "accessories-calculator"):
        w("apps", n, squircle(calc, ORANGE, "#c8581f"))
    # --- tipos de archivo
    for n, k in (("text-x-generic", "text"), ("application-pdf", "pdf"), ("image-x-generic", "image"), ("audio-x-generic", "audio"), ("video-x-generic", "video"),
                 ("application-zip", "zip"), ("package-x-generic", "zip"), ("application-x-generic", "generic"), ("application-octet-stream", "generic"), ("unknown", "generic"), ("text-plain", "text")):
        w("mimetypes", n, doc(k))
    w("mimetypes", "x-office-document", doc("text"))
    return ["scalable/places", "scalable/apps", "scalable/devices", "scalable/mimetypes"]


if __name__ == "__main__":
    print("\n".join(build(sys.argv[1])))
