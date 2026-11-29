"""Escritura del tema en archivos (sin interfaz gráfica): lo usan Ajustes → Apariencia y `owee-apply-theme` (primer arranque de un usuario).
 · gtk-3.0/4.0: settings.ini (modo oscuro) y gtk.css (@define-color de libadwaita/GTK) · Qt/KDE: ~/.config/kdeglobals (esquema Breeze + colores del tema)
 · labwc: tema de barras de título «Owee-Tema». Todo parte de owee_config.palette()."""
import configparser, os, shutil, subprocess
import owee_config

SCHEME_DIRS = ["/usr/share/color-schemes", os.path.expanduser("~/.local/share/color-schemes")]

def _rgbs(h): return "%d,%d,%d" % tuple(int(h[i:i + 2], 16) for i in (1, 3, 5))

def write_gtk_prefs(mode):
    for v in ("3.0", "4.0"):
        d = os.path.expanduser(f"~/.config/gtk-{v}"); os.makedirs(d, exist_ok=True); p = os.path.join(d, "settings.ini")
        lines = [l for l in (open(p).read().splitlines() if os.path.exists(p) else []) if not l.startswith("gtk-application-prefer-dark-theme") and l != "[Settings]"]
        extra = [] if any(l.startswith("gtk-decoration-layout") for l in lines) else ["gtk-decoration-layout=appmenu:minimize,maximize,close"]      # apps GTK con barra propia (Flutter, GNOME…): minimizar y maximizar además de cerrar
        open(p, "w").write("\n".join(["[Settings]", f"gtk-application-prefer-dark-theme={1 if mode == 'dark' else 0}"] + extra + lines) + "\n")
    write_gsettings(mode)

def write_gsettings(mode):
    """GTK4/libadwaita (y las apps Flatpak por el portal) toman el modo claro/oscuro, los iconos y los botones de la ventana de GSettings, que manda sobre settings.ini: se cambian aquí.
    Las apps libadwaita ya abiertas pasan a claro/oscuro al instante; los colores de gtk.css los leen al abrirse."""
    if not shutil.which("gsettings"): return
    light = mode != "dark"
    for schema, key, val in (("org.gnome.desktop.interface", "color-scheme", "prefer-light" if light else "prefer-dark"), ("org.gnome.desktop.interface", "icon-theme", "Owee-Light" if light else "Owee"),
                             ("org.gnome.desktop.wm.preferences", "button-layout", "appmenu:minimize,maximize,close")):
        try: subprocess.run(["gsettings", "set", schema, key, val], timeout=5, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        except (OSError, subprocess.SubprocessError): pass

def write_qt_scheme(cfg):
    """Apps Qt/KDE: se parte del esquema Breeze (BreezeDark o BreezeLight, según el tema) y se pintan por encima los colores del tema de OweeLinux en kdeglobals
    (ventana, vistas, botones, selección con el acento, tooltips). Las apps ya abiertas se repintan con la señal de KGlobalSettings; las nuevas lo leen al abrir."""
    pal = owee_config.palette(cfg); mode = pal["mode"]; name = "BreezeDark" if mode == "dark" else "BreezeLight"
    src = next((os.path.join(d, name + ".colors") for d in SCHEME_DIRS if os.path.exists(os.path.join(d, name + ".colors"))), None)
    if not src and mode != "dark": src = next((os.path.join(d, "BreezeClassic.colors") for d in SCHEME_DIRS if os.path.exists(os.path.join(d, "BreezeClassic.colors"))), None)
    if not src: return False
    cp = configparser.RawConfigParser(strict=False); cp.optionxform = str; dst = os.path.expanduser("~/.config/kdeglobals")
    cp.read(dst, encoding="utf-8"); sch = configparser.RawConfigParser(strict=False); sch.optionxform = str; sch.read(src, encoding="utf-8")
    for sec in sch.sections():
        if sec.startswith("Colors:") or sec in ("WM",):
            if not cp.has_section(sec): cp.add_section(sec)
            for k, v in sch.items(sec): cp.set(sec, k, v)
    fg, win, acc = pal["fg"], pal["win"], pal["accent"]; alt = owee_config.mix(win, fg, 0.06); view = pal["entry"] if mode == "dark" else owee_config.mix(win, "#FFFFFF", 0.65)
    over = {"Colors:Window": dict(BackgroundNormal=win, BackgroundAlternate=alt, ForegroundNormal=fg, ForegroundInactive=pal["dim"], DecorationFocus=acc, DecorationHover=acc),
            "Colors:View": dict(BackgroundNormal=view, BackgroundAlternate=owee_config.mix(view, fg, 0.05), ForegroundNormal=fg, ForegroundInactive=pal["dim"], DecorationFocus=acc, DecorationHover=acc),
            "Colors:Button": dict(BackgroundNormal=pal["key"], BackgroundAlternate=pal["keyh"], ForegroundNormal=fg, ForegroundInactive=pal["dim"], DecorationFocus=acc, DecorationHover=acc),
            "Colors:Selection": dict(BackgroundNormal=acc, BackgroundAlternate=acc, ForegroundNormal=pal["on"], ForegroundActive=pal["on"], ForegroundInactive=pal["on"], DecorationFocus=acc, DecorationHover=acc),
            "Colors:Tooltip": dict(BackgroundNormal=pal["pop"], BackgroundAlternate=pal["pop"], ForegroundNormal=fg, DecorationFocus=acc, DecorationHover=acc),
            "Colors:Complementary": dict(BackgroundNormal=win, BackgroundAlternate=alt, ForegroundNormal=fg, DecorationFocus=acc, DecorationHover=acc),
            "Colors:Header": dict(BackgroundNormal=pal["title_active"], BackgroundAlternate=pal["title_inactive"], ForegroundNormal=fg, DecorationFocus=acc, DecorationHover=acc)}
    for sec, vals in over.items():
        if not cp.has_section(sec): cp.add_section(sec)
        for k, v in vals.items(): cp.set(sec, k, _rgbs(v))
    if not cp.has_section("General"): cp.add_section("General")
    cp.set("General", "ColorScheme", "OweeLinux-" + pal["theme"]); cp.set("General", "AccentColor", _rgbs(acc))
    if not cp.has_section("Icons"): cp.add_section("Icons")
    cp.set("Icons", "Theme", "breeze-dark" if mode == "dark" else "breeze")         # iconos claros sobre fondo oscuro (y al revés): sin esto los iconos de las apps de KDE no se ven
    os.makedirs(os.path.dirname(dst), exist_ok=True); tmp = dst + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f: cp.write(f, space_around_delimiters=False)
    os.replace(tmp, dst); return True

FF_MARK = "owee-ff-v1"
FF_USERJS = 'user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);  // owee-ff-v1\n'    # sin esta preferencia Firefox ignora userChrome.css

def firefox_css(b):
    """Firefox dibuja sus propios botones de ventana (no usa los de GTK): este userChrome.css los deja como círculos de color, igual que el resto del escritorio."""
    return f"""/* {FF_MARK}: generado por OweeLinux (Ajustes → Apariencia). Se reescribe al cambiar de tema. */
.titlebar-button {{ padding-inline: 4px !important; }}
.titlebar-button > .toolbarbutton-icon {{ width: 14px !important; height: 14px !important; background-size: 9px !important; color: transparent !important; box-shadow: none !important; }}
.titlebar-button:hover > .toolbarbutton-icon {{ color: rgba(15, 29, 11, 0.75) !important; }}
.titlebar-close > .toolbarbutton-icon {{ background-color: {b["close"]} !important; }}
.titlebar-min > .toolbarbutton-icon {{ background-color: {b["iconify"]} !important; }}
.titlebar-max > .toolbarbutton-icon, .titlebar-restore > .toolbarbutton-icon {{ background-color: {b["max"]} !important; }}
.titlebar-button:hover > .toolbarbutton-icon {{ filter: brightness(1.08); }}
"""

FF_OWN = os.path.expanduser("~/.config/mozilla/firefox/owee.default-esr")   # perfil propio cuando la persona aún no tenía ninguno

def firefox_profiles():
    """Carpetas de perfil de Firefox del usuario: las de ~/.config/mozilla/firefox (Firefox reciente) y ~/.mozilla/firefox (antiguo) con prefs.js, y la propia de Owee si existe."""
    import glob
    out = [d for pat in ("~/.config/mozilla/firefox/*/", "~/.mozilla/firefox/*/") for d in glob.glob(os.path.expanduser(pat)) if os.path.exists(os.path.join(d, "prefs.js"))]
    if os.path.isdir(FF_OWN) and not any(os.path.samefile(FF_OWN, d) for d in out): out.append(FF_OWN)
    return out

def firefox_css_ok():
    """¿Todos los perfiles existentes ya tienen el userChrome.css y la preferencia actuales?"""
    for d in firefox_profiles():
        try:
            if FF_MARK not in open(os.path.join(d, "chrome", "userChrome.css")).read(): return False
            if "legacyUserProfileCustomizations" not in open(os.path.join(d, "user.js")).read(): return False
        except OSError: return False
    return True

def write_firefox_css(b):
    css = firefox_css(b)
    for d in firefox_profiles():
        try:
            os.makedirs(os.path.join(d, "chrome"), exist_ok=True); p = os.path.join(d, "chrome", "userChrome.css")
            tmp = p + ".tmp"; open(tmp, "w").write(css); os.replace(tmp, p)
            uj = os.path.join(d, "user.js")
            try: cur = open(uj).read()
            except OSError: cur = ""
            if "legacyUserProfileCustomizations" not in cur:
                with open(uj, "a") as f: f.write(("\n" if cur and not cur.endswith("\n") else "") + FF_USERJS)
        except OSError: pass

def firefox_prepare(b):
    """Antes de abrir Firefox: pone el estilo de Owee en sus perfiles. Firefox no copia ningún perfil de fábrica, así que si la persona aún no tiene perfil se le crea el propio de Owee
    (con el estilo ya puesto) y se devuelve su ruta para abrirlo con --profile; si ya tenía perfiles, se les aplica el estilo y se devuelve None."""
    others = [d for d in firefox_profiles() if os.path.normpath(d) != os.path.normpath(FF_OWN)]
    if others and not os.path.isdir(FF_OWN):
        write_firefox_css(b); return None
    os.makedirs(FF_OWN, exist_ok=True)
    write_firefox_css(b); return FF_OWN

def write_gtk_css(cfg):
    """Apps GTK3/GTK4 (incluida libadwaita): colores del tema mediante @define-color en gtk.css del usuario."""
    pal = owee_config.palette(cfg); defs = owee_config.gtk_colors(pal)
    css = "/* Generado por Ajustes de OweeLinux (Apariencia). No lo edites a mano: se reescribe al cambiar de tema. */\n" + "".join(f"@define-color {k} {v};\n" for k, v in defs.items())
    b = BTN["dark" if pal["mode"] == "dark" else "light"]
    css += f"""
/* Botones de ventana como círculos de color (OweeKoi), a la derecha; el símbolo aparece al pasar el puntero */
windowcontrols > button {{ min-width: 14px; min-height: 14px; padding: 0; margin: 0 2px; padding: 0 3px; min-height: 26px; border-radius: 0; border: none; box-shadow: none; background-image: none; background-color: transparent; }}
windowcontrols > button > image {{ min-width: 14px; min-height: 14px; padding: 0; margin: 0; border-radius: 50%; box-shadow: none; background-image: none; -gtk-icon-size: 10px; color: alpha(#0f1d0b, 0); }}
windowcontrols > button:hover > image {{ color: alpha(#0f1d0b, 0.75); }}
windowcontrols > button.close > image {{ background-color: {b["close"]}; }}
windowcontrols > button.minimize > image {{ background-color: {b["iconify"]}; }}
windowcontrols > button.maximize > image {{ background-color: {b["max"]}; }}
windowcontrols:backdrop > button > image {{ background-color: {pal["line"]}; }}
"""
    # GTK3 (Firefox, Escáner, Visor de imágenes…) llama a los botones de la barra de título «button.titlebutton» (en GTK4 son «windowcontrols > button»): mismos círculos de color en las dos
    css3 = "/* Generado por Ajustes de OweeLinux (Apariencia). owee-gtk3-v2 */\n" + "".join(f"@define-color {k} {v};\n" for k, v in defs.items()) + f"""
headerbar button.titlebutton, .titlebar button.titlebutton, button.titlebutton {{ min-width: 14px; min-height: 14px; padding: 0; margin: 0 4px; border-radius: 50%; border: none; box-shadow: none; background-image: none; -gtk-icon-shadow: none; color: alpha(#0f1d0b, 0); }}
button.titlebutton:hover {{ color: alpha(#0f1d0b, 0.75); }}
button.titlebutton image {{ min-width: 10px; min-height: 10px; -gtk-icon-size: 10px; }}
button.titlebutton.close {{ background-color: {b["close"]}; }}
button.titlebutton.minimize {{ background-color: {b["iconify"]}; }}
button.titlebutton.maximize, button.titlebutton.restore {{ background-color: {b["max"]}; }}
headerbar:backdrop button.titlebutton, .titlebar:backdrop button.titlebutton {{ background-color: {pal["line"]}; }}
"""
    for v, text in (("3.0", css3), ("4.0", css)):
        d = os.path.expanduser(f"~/.config/gtk-{v}"); os.makedirs(d, exist_ok=True); p = os.path.join(d, "gtk.css")
        tmp = p + ".tmp"; open(tmp, "w").write(text); os.replace(tmp, p)
    write_firefox_css(b)

def write_window_theme(cfg):
    """Barras de título y menús de labwc con los colores del tema (se escribe un tema de usuario «Owee-Tema» y labwc lo recarga)."""
    pal = owee_config.palette(cfg); fg, acc = pal["fg"], pal["accent"]; ph, bw = owee_config.DENSITY.get(cfg.get("window_density", "normal"), (4, 1))
    t = f"""# Generado por Ajustes de OweeLinux (Apariencia)
border.width: {bw}
padding.height: {ph}
window.active.border.color: {acc}
window.inactive.border.color: {pal["line"]}
window.active.title.bg.color: {pal["title_active"]}
window.inactive.title.bg.color: {pal["title_inactive"]}
window.active.label.text.color: {fg}
window.inactive.label.text.color: {pal["dim"]}
window.active.button.unpressed.image.color: {fg}
window.inactive.button.unpressed.image.color: {pal["dim"]}
window.active.button.hover.image.color: #F06548
window.button.width: 22
window.button.height: 22
window.button.spacing: 4
menu.items.bg.color: {pal["pop"]}
menu.items.text.color: {fg}
menu.items.active.bg.color: {acc}
menu.items.active.text.color: {pal["on"]}
osd.bg.color: {pal["pop"]}
osd.border.color: {acc}
osd.label.text.color: {fg}
"""
    d = os.path.expanduser("~/.local/share/themes/Owee-Tema/openbox-3"); os.makedirs(d, exist_ok=True); p = os.path.join(d, "themerc"); tmp = p + ".tmp"; open(tmp, "w").write(t); os.replace(tmp, p)
    write_buttons(d, pal["mode"] == "dark", pal["line"])

# Colores de los botones de ventana (paleta de OweeKoi): cerrar, minimizar y maximizar
BTN = {"dark": {"close": "#e08a78", "iconify": "#e3bb70", "max": "#8cc093"}, "light": {"close": "#d9705d", "iconify": "#d9ab4f", "max": "#74ad7d"}}

def write_buttons(d, dark, inactive):
    """Botones de las barras de título como círculos de color (rojo, ámbar, verde), siempre a la derecha; al pasar el puntero muestran su símbolo. Imágenes SVG que labwc busca junto al themerc."""
    col = BTN["dark" if dark else "light"]
    glyph = {"close": '<path d="M7.6 7.6l6.8 6.8M14.4 7.6l-6.8 6.8" stroke="#0f1d0b" stroke-opacity=".75" stroke-width="1.7" stroke-linecap="round" fill="none"/>',
             "iconify": '<path d="M7.4 11h7.2" stroke="#0f1d0b" stroke-opacity=".75" stroke-width="1.7" stroke-linecap="round" fill="none"/>',
             "max": '<rect x="7.6" y="7.6" width="6.8" height="6.8" rx="1.4" stroke="#0f1d0b" stroke-opacity=".75" stroke-width="1.6" fill="none"/>',
             "max_toggled": '<path d="M8 10.2V14h3.8M14 11.8V8h-3.8" stroke="#0f1d0b" stroke-opacity=".75" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" fill="none"/>'}
    for name, g in glyph.items():
        base = col["max" if name.startswith("max") else name]
        for state, fill in (("active", base), ("inactive", inactive)):
            for hover in ("", "_hover"):
                body = f'<svg xmlns="http://www.w3.org/2000/svg" width="22" height="22" viewBox="0 0 22 22"><circle cx="11" cy="11" r="7" fill="{fill}"/>' + (g if hover else "") + "</svg>"
                with open(os.path.join(d, f"{name}{hover}-{state}.svg"), "w") as f: f.write(body)



def write_fonts(cfg):
    """Tipo y tamaño de letra para las apps: GTK3/GTK4 (settings.ini → gtk-font-name) y Qt/KDE (kdeglobals → font, menuFont, toolBarFont, smallestReadableFont, fixed).
    El texto de las barras de título de labwc se pone en rc.xml (theme/font) desde Ajustes → Texto y ventanas."""
    fam, size, mono = owee_config.fonts(cfg)
    for v in ("3.0", "4.0"):
        d = os.path.expanduser(f"~/.config/gtk-{v}"); os.makedirs(d, exist_ok=True); p = os.path.join(d, "settings.ini")
        lines = [l for l in (open(p).read().splitlines() if os.path.exists(p) else []) if not l.startswith("gtk-font-name") and l != "[Settings]"]
        open(p, "w").write("\n".join(["[Settings]", f"gtk-font-name={fam} {size}"] + lines) + "\n")
    cp = configparser.RawConfigParser(strict=False); cp.optionxform = str; dst = os.path.expanduser("~/.config/kdeglobals"); cp.read(dst, encoding="utf-8")
    if not cp.has_section("General"): cp.add_section("General")
    q = lambda f, n, fixed=0: f"{f},{n},-1,5,400,0,0,0,{fixed},0,0,0,0,0,0,1"
    for k, v in (("font", q(fam, size)), ("menuFont", q(fam, size)), ("toolBarFont", q(fam, max(8, size - 1))), ("smallestReadableFont", q(fam, max(7, size - 2))), ("fixed", q(mono, size, 1))): cp.set("General", k, v)
    os.makedirs(os.path.dirname(dst), exist_ok=True); tmp = dst + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f: cp.write(f, space_around_delimiters=False)
    os.replace(tmp, dst)
