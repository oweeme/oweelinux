#!/usr/bin/env bash
# Instala en un rootfs ya preparado para ostree la sesión "OweeLinux Lite" (prototipo): archivo de sesión, arranque,
# configuración y tema de labwc, Waybar de comparación, el panel en Python y la prueba de lista de ventanas.
# Los enlaces de pywayland se generan AQUÍ (en el pod, que tiene la misma versión que la imagen).
# Uso: overlay-lite.sh ROOTFS [REPO_ROOT]
set -euo pipefail
R=${1:?uso: $0 ROOTFS [REPO_ROOT]}; REPO=${2:-/work}; D=$REPO/desktop
ETC=$R/usr/etc; [ -d "$ETC" ] || { echo "rootfs sin preparar" >&2; exit 1; }

# Instala paquetes de Debian en un rootfs sin estado de dpkg: simula las dependencias contra un estado vacío, descarga todo y extrae sin pisar lo que ya hay.
owee_extra_debs() {
  local T LIST
  : > /tmp/owee-empty-status; T=$(mktemp -d)
  LIST=$(apt-get -s --no-install-recommends -o Dir::State::status=/tmp/owee-empty-status install "$@" 2>/dev/null | awk '/^Inst /{print $2}' | grep -vE '^(libc6|libc-bin|libgcc-s1|libstdc\+\+6|gcc-14-base|base-files|dpkg|perl-base|bash|coreutils|util-linux|systemd|systemd-sysv|libsystemd0|init-system-helpers|debconf|debianutils|dash|sed|grep|tar|zlib1g)$')
  ( cd "$T" && apt-get download $LIST >/dev/null 2>&1 )
  for p in "$T"/*.deb; do dpkg-deb --fsys-tarfile "$p" | tar -x --skip-old-files -C "$R"; done
  rm -rf "$T" /tmp/owee-empty-status
}
install -Dm0644 "$D/session/owee-lite.desktop" "$R/usr/share/wayland-sessions/owee-lite.desktop"
for f in owee-session owee-lite-start owee-wallpaper owee-apply-display owee-idle owee-desktop owee-store-setup owee-apply-theme owee-layout owee-lock owee-lock-koi owee-keep owee-add-desktop owee-screensaver owee-account-helper owee-avatar-helper owee-firstboot owee-setup-session owee-setup-run owee-locale owee-installer-session owee-installer-run owee-installer-calamares owee-run-labwc owee-apt-shim owee-panel-run owee-firewall owee-centinela owee-centinela-ctl owee-dev; do install -Dm0755 "$D/session/$f" "$R/usr/libexec/owee/$f"; done
for f in owee_panel.py wl_toplevels.py owee_tray.py owee_theme.py owee_config.py owee_i18n.py owee_windows.py owee_overview.py owee_switcher.py owee_desktops.py owee_keys.py owee_koi.py owee_icons.py owee_settings.py owee_webapp.py owee_help.py owee_session.py owee_welcome.py owee_notes.py $(cd "$D/shell" && ls ajustes/*.py); do install -Dm0755 "$D/shell/$f" "$R/usr/libexec/owee/$f"; done
install -Dm0644 "$D/session/mako/config" "$ETC/xdg/mako/config"; install -Dm0644 "$D/session/labwc/menu.xml" "$ETC/xdg/labwc/menu.xml"; install -Dm0644 "$D/session/labwc/rc.xml" "$ETC/xdg/labwc/rc.xml"; install -Dm0755 "$D/session/labwc/autostart" "$ETC/xdg/labwc/autostart"
# Escritorio en Rust (shell-rs/, docs/SHELL-RS.md): si está compilado se instala SIEMPRE (compilar con shell-rs/build.sh);
# OWEE_SHELL=rust lo deja como panel por defecto (/etc/owee/panel.conf); sin eso el panel por defecto sigue siendo el de Python.
if [ -x "$REPO/shell-rs/target/release/owee-panel" ]; then
  install -Dm0755 "$REPO/shell-rs/target/release/owee-shelld" "$R/usr/libexec/owee/owee-shelld"
  install -Dm0755 "$REPO/shell-rs/target/release/owee-panel" "$R/usr/libexec/owee/owee-panel"
  install -Dm0755 "$REPO/shell-rs/target/release/owee" "$R/usr/bin/owee"
  [ -x "$REPO/shell-rs/target/release/owee-dock" ] && install -Dm0755 "$REPO/shell-rs/target/release/owee-dock" "$R/usr/libexec/owee/owee-dock"
  [ -x "$REPO/shell-rs/target/release/owee-files" ] && install -Dm0755 "$REPO/shell-rs/target/release/owee-files" "$R/usr/libexec/owee/owee-files"
  [ -x "$REPO/shell-rs/target/release/owee-term" ] && install -Dm0755 "$REPO/shell-rs/target/release/owee-term" "$R/usr/libexec/owee/owee-term"
  [ -x "$REPO/shell-rs/target/release/owee-shot" ] && install -Dm0755 "$REPO/shell-rs/target/release/owee-shot" "$R/usr/libexec/owee/owee-shot"
  [ "${OWEE_SHELL:-}" = rust ] && printf 'PANEL=rust\n' | install -Dm0644 /dev/stdin "$ETC/owee/panel.conf"
fi
# widgets del panel: los del sistema van en /usr/share/owee/widgets (el usuario los sustituye con un archivo del mismo nombre
# en ~/.config/owee/widgets); los ejemplos se dejan aparte para copiarlos y cambiarlos.
for f in "$D"/widgets/sistema/*; do install -Dm0755 "$f" "$R/usr/share/owee/widgets/$(basename "$f")"; done
install -Dm0644 "$D/session/org.oweelinux.accounts.policy" "$R/usr/share/polkit-1/actions/org.oweelinux.accounts.policy"      # Ajustes → Usuarios/Acceso: pkexec pide la clave de administrador
install -Dm0644 "$D/session/org.oweelinux.avatar.policy" "$R/usr/share/polkit-1/actions/org.oweelinux.avatar.policy"      # cambiar la propia foto no pide clave de administrador
mkdir -p "$R/usr/share/owee/avatars"; cp "$D"/theme/avatars/*.png "$R/usr/share/owee/avatars/"
mkdir -p "$R/usr/share/owee/koi-pez"; cp "$D"/theme/koi-pez/* "$R/usr/share/owee/koi-pez/"   # estanque del protector de pantalla (hojas de kois y agua de tinta / papel)
# Primer arranque (docs/EXTENSIONES.md → Primer arranque): sesión propia de SDDM con el asistente, usuario de sistema `owee-setup`, regla polkit y servicio que decide cada arranque
install -Dm0644 "$D/session/labwc-setup/rc.xml" "$R/usr/share/owee/labwc-setup/rc.xml"; install -Dm0644 "$D/session/labwc-setup/autostart" "$R/usr/share/owee/labwc-setup/autostart"
# Fcitx5 por defecto (también para usuarios nuevos): sin icono propio en la bandeja (lo reemplaza el indicador del panel) y sin avisos (el de «Wayland Diagnose» no aplica con labwc)
printf '[Behavior]\nDisabledAddons=notificationitem,notifications\n' | install -Dm0644 /dev/stdin "$ETC/xdg/fcitx5/config"
# Reproductor de vídeo y música por defecto: mpv (ligero; con controles en pantalla al abrirlo desde el lanzador o desde Dolphin), para las grabaciones de la Capturadora y cualquier archivo multimedia
{ echo "[Default Applications]"; for t in video/mp4 video/x-matroska video/webm video/quicktime video/x-msvideo video/mpeg video/ogg video/x-flv video/3gpp audio/mpeg audio/mp4 audio/ogg audio/flac audio/x-wav audio/webm audio/aac audio/opus; do echo "$t=mpv.desktop"; done; echo "application/vnd.debian.binary-package=owee-dev-deb.desktop"; for t in text/plain text/markdown text/x-markdown text/css text/xml application/xml application/json application/x-shellscript text/x-python text/x-script.python text/x-csrc text/x-chdr text/x-c++src text/x-java text/javascript application/javascript text/x-log text/x-makefile text/x-readme text/x-go text/x-rust application/x-yaml text/yaml application/toml; do echo "$t=org.gnome.TextEditor.desktop"; done; echo "inode/directory=org.kde.dolphin.desktop"; echo "application/pdf=org.kde.okular.desktop"; for t in image/png image/jpeg image/gif image/webp image/bmp image/svg+xml image/tiff image/avif image/x-icon; do echo "$t=org.kde.gwenview.desktop"; done; for t in application/vnd.openxmlformats-officedocument.wordprocessingml.document application/msword application/vnd.oasis.opendocument.text application/rtf; do echo "$t=libreoffice-writer.desktop"; done; for t in application/vnd.openxmlformats-officedocument.spreadsheetml.sheet application/vnd.ms-excel application/vnd.oasis.opendocument.spreadsheet text/csv; do echo "$t=libreoffice-calc.desktop"; done; for t in application/vnd.openxmlformats-officedocument.presentationml.presentation application/vnd.ms-powerpoint application/vnd.oasis.opendocument.presentation; do echo "$t=libreoffice-impress.desktop"; done; for t in x-scheme-handler/http x-scheme-handler/https text/html application/xhtml+xml; do echo "$t=org.kde.falkon.desktop"; done; echo "inode/directory=owee-files.desktop"; } | install -Dm0644 /dev/stdin "$ETC/xdg/mimeapps.list"
# Instalador (Calamares): scripts, configuración y marca. Solo se activa en el medio de instalación (marca en /var, ver build.sh); si falta el paquete calamares, no se instala nada.
if [ "${OWEE_INSTALLER:-0}" = 1 ]; then
  install -Dm0755 "$D/installer/owee-install-deploy" "$R/usr/libexec/owee/installer/owee-install-deploy"; install -Dm0755 "$D/installer/owee-install-disk" "$R/usr/libexec/owee/installer/owee-install-disk"
  for f in owee-reinstall owee-install-efi owee-installer-scan owee-installer-sethome owee_install_choice.py; do install -Dm0755 "$D/installer/$f" "$R/usr/libexec/owee/installer/$f"; done
  install -Dm0644 "$D/session/owee-installer.desktop" "$R/usr/share/wayland-sessions/owee-installer.desktop"
  for f in settings.conf; do install -Dm0644 "$D/installer/calamares/$f" "$ETC/calamares/$f"; done          # /etc/calamares: la ubicación normal de Calamares (con -c exigiría su propia carpeta qml/)
  for f in welcome partition finished shellprocess-oweedeploy; do install -Dm0644 "$D/installer/calamares/$f.conf" "$ETC/calamares/modules/$f.conf"; done
  for f in branding.desc show.qml owee-logo.png owee-welcome.png; do install -Dm0644 "$D/installer/calamares/branding/oweelinux/$f" "$ETC/calamares/branding/oweelinux/$f"; done
fi
# Tienda de apps = GNOME Software (GTK4) con el complemento de Flatpak (sin PackageKit/apt: el sistema es inmutable); lanzador propio y el de KDE oculto
install -Dm0644 /dev/stdin "$R/usr/share/applications/owee-store.desktop" <<'EOD'
[Desktop Entry]
Type=Application
Name=Tienda de apps
Name[en]=App store
Comment=Instala y quita aplicaciones (Flathub)
Exec=gnome-software
Icon=org.gnome.Software
Categories=System;PackageManager;
StartupWMClass=org.gnome.Software
EOD
# Archivos: gestor propio con vista de columnas (shell-rs/owee-files); abre las carpetas por defecto. Nautilus queda instalado pero oculto
install -Dm0644 /dev/stdin "$R/usr/share/applications/owee-files.desktop" <<'EOD'
[Desktop Entry]
Type=Application
Name=Archivos
Name[en]=Files
GenericName=Gestor de archivos
Exec=/usr/libexec/owee/owee-files %U
Icon=system-file-manager
Categories=System;FileManager;
MimeType=inode/directory;
StartupWMClass=org.oweelinux.Files
Keywords=archivos;carpetas;files;
EOD
[ -f "$R/usr/share/applications/org.gnome.Nautilus.desktop" ] && sed -i '/^NoDisplay=/d; /^\[Desktop Entry\]/a NoDisplay=true' "$R/usr/share/applications/org.gnome.Nautilus.desktop"
# Manuales del sistema (Markdown, con buscador): Super+F1 o el lanzador → «Manuales»
mkdir -p "$R/usr/share/owee/manuales"; cp "$D"/manuales/*.md "$R/usr/share/owee/manuales/"
ln -sf /usr/libexec/owee/owee_help.py "$R/usr/bin/owee-help"; ln -sf /usr/libexec/owee/owee_session.py "$R/usr/bin/owee-session"; ln -sf /usr/libexec/owee/owee_welcome.py "$R/usr/bin/owee-welcome"; ln -sf /usr/libexec/owee/owee_notes.py "$R/usr/bin/owee-notes"
install -Dm0644 /dev/stdin "$R/usr/share/applications/org.oweelinux.Help.desktop" <<'EOD'
[Desktop Entry]
Type=Application
Name=Manuales
Name[en]=Manuals
GenericName=Ayuda y manuales de uso
Comment=Cómo usar OweeLinux: archivos, terminal, cajas de desarrollo, capturas…
Exec=/usr/libexec/owee/owee_help.py
Icon=help-browser
Categories=Utility;Documentation;
StartupWMClass=org.oweelinux.Help
Keywords=ayuda;manual;manuales;guía;documentación;help;
EOD
install -Dm0644 /dev/stdin "$R/usr/share/applications/org.oweelinux.Welcome.desktop" <<'EOD'
[Desktop Entry]
Type=Application
Name=Bienvenida
Name[en]=Welcome
GenericName=Guía de primeros pasos
Comment=Configura OweeLinux a tu gusto paso a paso
Exec=/usr/libexec/owee/owee_welcome.py
Icon=start-here
Categories=Utility;Settings;
StartupWMClass=org.oweelinux.Welcome
Keywords=bienvenida;primeros pasos;configurar;tutorial;welcome;
EOD
install -Dm0644 /dev/stdin "$R/usr/share/applications/org.oweelinux.Notes.desktop" <<'EOD'
[Desktop Entry]
Type=Application
Name=Notas adhesivas
Name[en]=Sticky Notes
GenericName=Notas rápidas
Comment=Notas de colores que se guardan solas
Exec=/usr/libexec/owee/owee_notes.py
Icon=accessories-text-editor
Categories=Utility;
StartupWMClass=org.oweelinux.Notes
Keywords=notas;adhesivas;sticky;post-it;recordatorios;apuntes;
EOD
# Capturador de pantalla (shell-rs/owee-shot, sobre grim + slurp + wl-copy)
if [ -x "$R/usr/libexec/owee/owee-shot" ]; then
  install -Dm0644 /dev/stdin "$R/usr/share/applications/org.oweelinux.Shot.desktop" <<'EOT'
[Desktop Entry]
Type=Application
Name=Capturas
Name[en]=Screenshot
GenericName=Captura de pantalla
Comment=Captura la pantalla o una región
Exec=/usr/libexec/owee/owee-shot
Icon=applets-screenshooter
Categories=Utility;
StartupWMClass=org.oweelinux.Shot
Keywords=captura;pantalla;screenshot;recorte;
EOT
fi
# Terminal propia (shell-rs/owee-term: pestañas, varias ventanas, colores del tema). Necesita VTE para GTK 4: si la imagen base no la trae, se añade desde Debian.
if [ -x "$R/usr/libexec/owee/owee-term" ]; then
  if [ ! -e "$R/usr/lib/x86_64-linux-gnu/libvte-2.91-gtk4.so.0" ]; then
    T=$(mktemp -d); ( cd "$T" && apt-get download libvte-2.91-gtk4-0 libvte-2.91-common libpcre2-32-0 >/dev/null 2>&1 ) && for p in "$T"/*.deb; do dpkg-deb -x "$p" "$R"; done; rm -rf "$T"
  fi
  # Herramientas de desarrollo en la terminal (editor, git, red…): se añaden desde Debian si la imagen base no las trae
  if [ ! -e "$R/usr/bin/nano" ]; then
    T=$(mktemp -d); ( cd "$T" && apt-get download nano less tree htop wget vim-tiny vim-common openssh-client tmux libevent-core-2.1-7t64 libjemalloc2 >/dev/null 2>&1 ) && for p in "$T"/*.deb; do dpkg-deb -x "$p" "$R"; done; rm -rf "$T"
  fi
  [ -e "$R/usr/bin/vim.tiny" ] && ln -sf vim.tiny "$R/usr/bin/vi"
  # Red y seguridad (dig, nmap, tcpdump, mtr, telnet, nc, whois, ping…), el editor micro y Samba para compartir carpetas.
  # apt-get download no resuelve dependencias: se simulan contra un estado vacío y se descargan todas; tar --skip-old-files no pisa lo que ya hay.
  if [ ! -e "$R/usr/bin/nmap" ]; then
    owee_extra_debs micro bind9-dnsutils mtr-tiny nmap tcpdump telnet netcat-openbsd whois traceroute iputils-ping net-tools samba samba-common-bin
  fi
  # telnet y nc llegan como alternativas de Debian (update-alternatives no se ejecuta aquí): se enlazan a mano
  [ -e "$R/usr/bin/inetutils-telnet" ] && ln -sf inetutils-telnet "$R/usr/bin/telnet"
  [ -e "$R/usr/bin/nc.openbsd" ] && ln -sf nc.openbsd "$R/usr/bin/nc"
  # ajustes de micro para quien empieza: la barra de estado dice cómo guardar y salir (el usuario los copia a ~/.config/micro la primera vez)
  install -Dm0644 /dev/stdin "$R/usr/share/owee/micro-settings.json" <<'EOT'
{
    "statusformatl": "$(filename) $(modified)($(line),$(col)) | $(opt:filetype)",
    "statusformatr": "Ctrl+S guardar · Ctrl+Q salir · Ctrl+G ayuda · Ctrl+E órdenes",
    "colorscheme": "monokai",
    "mouse": true,
    "tabstospaces": true,
    "tabsize": 4
}
EOT
  # ping sin privilegios (iputils usa sockets ICMP de datagrama si el núcleo lo permite)
  install -Dm0644 /dev/stdin "$R/usr/lib/sysctl.d/50-owee-ping.conf" <<'EOT'
net.ipv4.ping_group_range = 0 2147483647
EOT
  # Samba: solo «compartidos de usuario» (net usershare), que es lo que usa Archivos → Propiedades → Compartir
  if [ -e "$R/usr/sbin/smbd" ]; then
    install -Dm0644 /dev/stdin "$ETC/samba/smb.conf" <<'EOT'
[global]
   workgroup = WORKGROUP
   server string = OweeLinux
   server role = standalone server
   map to guest = Bad User
   usershare path = /var/lib/samba/usershares
   usershare max shares = 100
   usershare allow guests = yes
   usershare owner only = yes
   disable netbios = yes
   load printers = no
   printing = bsd
   printcap name = /dev/null
EOT
    install -Dm0644 /dev/stdin "$R/usr/lib/tmpfiles.d/owee-samba.conf" <<'EOT'
d /var/lib/samba 0755 root root -
d /var/lib/samba/usershares 1777 root root -
d /var/cache/samba 0755 root root -
d /var/log/samba 0755 root root -
d /run/samba 0755 root root -
EOT
    mkdir -p "$ETC/systemd/system/multi-user.target.wants"
    ln -sf /usr/lib/systemd/system/smbd.service "$ETC/systemd/system/multi-user.target.wants/smbd.service"
  fi
  # colores, prompt y atajos del terminal (se cargan desde bash.bashrc)
  install -Dm0644 "$D/session/owee-bashrc" "$R/usr/share/owee/owee-bashrc"
  grep -q owee-bashrc "$ETC/bash.bashrc" 2>/dev/null || printf '\n# OweeLinux: colores, prompt y alias del terminal\n[ -r /usr/share/owee/owee-bashrc ] && . /usr/share/owee/owee-bashrc\n' >> "$ETC/bash.bashrc"
  # Impresión (CUPS), escáner, llavero, navegador, VPN, accesibilidad y vídeo/llamadas: se añaden desde Debian si la imagen base no los trae
  if [ ! -e "$R/usr/sbin/cupsd" ] || [ ! -e "$R/usr/bin/firefox-esr" ] || [ ! -e "$R/usr/bin/chromium" ] || [ ! -e "$R/usr/bin/epiphany" ]; then
    owee_extra_debs cups cups-filters cups-browsed printer-driver-gutenprint sane-utils simple-scan \
      gnome-keyring libsecret-tools firefox-esr \
      network-manager-openvpn network-manager-vpnc network-manager-openconnect wireguard-tools \
      orca wvkbd wireplumber pipewire-pulse pipewire-audio libspa-0.2-bluetooth v4l-utils cryptsetup \
      chromium epiphany-browser
  fi
  # servicios: los .deb los habilitan en su postinst, que aquí no se ejecuta
  mkdir -p "$ETC/systemd/system/sockets.target.wants" "$ETC/systemd/system/multi-user.target.wants" "$ETC/systemd/system/printer.target.wants"
  for u in cups.socket; do [ -e "$R/usr/lib/systemd/system/$u" ] && ln -sf /usr/lib/systemd/system/$u "$ETC/systemd/system/sockets.target.wants/$u"; done
  for u in cups.path cups-browsed.service; do [ -e "$R/usr/lib/systemd/system/$u" ] && ln -sf /usr/lib/systemd/system/$u "$ETC/systemd/system/multi-user.target.wants/$u"; done
  [ -e "$R/usr/lib/systemd/system/cups.service" ] && ln -sf /usr/lib/systemd/system/cups.service "$ETC/systemd/system/printer.target.wants/cups.service"
  # grupo de administración de impresoras (lpadmin) y de compartidos; el instalador añade a la persona a lpadmin
  printf 'g lpadmin - -\n' | install -Dm0644 /dev/stdin "$R/usr/lib/sysusers.d/owee-print.conf"
  # llamadas: diagnóstico y ajustes de Firefox (compartir pantalla por PipeWire, sin preguntar si es el navegador por defecto)
  install -Dm0755 "$D/session/owee-diag-llamadas" "$R/usr/libexec/owee/owee-diag-llamadas"
  if [ -d "$R/usr/lib/firefox-esr" ]; then
    install -Dm0644 /dev/stdin "$R/usr/lib/firefox-esr/defaults/pref/owee.js" <<'EOJ'
pref("media.webrtc.capture.allow-pipewire", true);
pref("media.navigator.permission.disabled", false);
pref("browser.shell.checkDefaultBrowser", false);
pref("widget.use-xdg-desktop-portal.file-picker", 1);
pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);
pref("widget.use-xdg-desktop-portal.mime-handler", 1);
EOJ
    # Firefox dibuja sus propios botones de ventana y no copia ningún perfil de fábrica: el arranque pasa por owee-firefox, que pone el estilo (userChrome.css + preferencia) en sus perfiles o crea el propio
    install -Dm0755 "$D/session/owee-firefox" "$R/usr/libexec/owee/owee-firefox"
    sed -i 's#^Exec=/usr/lib/firefox-esr/firefox-esr#Exec=/usr/libexec/owee/owee-firefox#' "$R/usr/share/applications/firefox-esr.desktop"
    ln -sf /usr/libexec/owee/owee-firefox "$R/usr/bin/firefox-esr"
    # la misma preferencia por política y por preferencias de la aplicación (cinturón y tirantes)
    install -Dm0644 /dev/stdin "$ETC/firefox/policies/policies.json" <<'EOF2'
{"policies": {"Preferences": {"toolkit.legacyUserProfileCustomizations.stylesheets": {"Value": true, "Status": "default"}}}}
EOF2
    install -Dm0644 "$R/usr/lib/firefox-esr/defaults/pref/owee.js" "$R/usr/lib/firefox-esr/browser/defaults/preferences/owee.js"
  fi
  # Aplicaciones web (Ajustes → Aplicaciones web, o `owee-webapp`): Chromium en modo --app (el más compatible) o Epiphany (el más ligero)
  ln -sf owee_webapp.py "$R/usr/libexec/owee/owee-webapp"; ln -sf /usr/libexec/owee/owee-webapp "$R/usr/bin/owee-webapp"
  # Chromium: Wayland nativo y compartir pantalla por PipeWire; políticas de empresa (sin inicio de sesión de Google ni envío de métricas). Se pueden ampliar:
  # WebAppInstallForceList instala aplicaciones web para todos los usuarios; ExtensionInstallForcelist, extensiones; DefaultSearchProvider*, el buscador.
  install -Dm0644 /dev/stdin "$ETC/chromium.d/owee" <<'EOC'
export CHROMIUM_FLAGS="$CHROMIUM_FLAGS --ozone-platform-hint=auto --enable-features=WebRTCPipeWireCapturer"
EOC
  # Chromium dibuja sus propios botones de ventana; en un perfil nuevo se le pide la barra de título del sistema (la de labwc, con los círculos de color) y que no ofrezca ser el navegador por defecto
  for f in initial_preferences master_preferences; do
    install -Dm0644 /dev/stdin "$ETC/chromium/$f" <<'EOI'
{"browser": {"custom_chrome_frame": false}, "distribution": {"skip_first_run_ui": true, "suppress_first_run_bubble": true, "make_chrome_default_for_user": false, "import_bookmarks": false}}
EOI
  done
  install -Dm0644 /dev/stdin "$ETC/chromium/policies/managed/owee.json" <<'EOP'
{
  "BrowserSignin": 0,
  "SyncDisabled": true,
  "MetricsReportingEnabled": false,
  "PromotionalTabsEnabled": false,
  "DefaultBrowserSettingEnabled": false
}
EOP
  # navegador por defecto: Firefox
  if [ -e "$R/usr/share/applications/firefox-esr.desktop" ]; then
    printf 'text/html=firefox-esr.desktop\nx-scheme-handler/http=firefox-esr.desktop\nx-scheme-handler/https=firefox-esr.desktop\nx-scheme-handler/about=firefox-esr.desktop\n' >> "$ETC/xdg/mimeapps.list"
  fi
  # los .deb traen /etc: en la imagen inmutable la configuración de fábrica vive en /usr/etc
  if [ -d "$R/etc" ] && [ -d "$R/usr/etc" ]; then cp -a "$R/etc/." "$R/usr/etc/" && rm -rf "$R/etc"; fi
  install -Dm0755 /dev/stdin "$R/usr/libexec/owee/owee-terminal" <<'EOT'
#!/bin/sh
# Abre la terminal de OweeLinux; si no puede arrancar (falta una biblioteca), usa foot
T=/usr/libexec/owee/owee-term
if [ -x "$T" ] && ! ldd "$T" 2>/dev/null | grep -q "not found"; then exec "$T" "$@"; fi
exec foot "$@"
EOT
  install -Dm0644 /dev/stdin "$R/usr/share/applications/org.oweelinux.Terminal.desktop" <<'EOT'
[Desktop Entry]
Type=Application
Name=Terminal
Name[en]=Terminal
GenericName=Terminal
Comment=Línea de órdenes con pestañas
Exec=/usr/libexec/owee/owee-terminal
Icon=utilities-terminal
Categories=System;TerminalEmulator;
StartupWMClass=org.oweelinux.Terminal
Keywords=terminal;consola;shell;bash;
Actions=new-window;

[Desktop Action new-window]
Name=Nueva ventana
Exec=/usr/libexec/owee/owee-terminal
EOT
  [ -f "$R/usr/share/applications/foot.desktop" ] && sed -i '/^NoDisplay=/d; /^\[Desktop Entry\]/a NoDisplay=true' "$R/usr/share/applications/foot.desktop"
fi
# NVIDIA privativo (solo si la imagen se construyó con OWEE_NVIDIA=1): Wayland necesita el modo KMS del módulo
if [ "${OWEE_NVIDIA:-0}" = 1 ]; then printf 'options nvidia-drm modeset=1 fbdev=1\n' | install -Dm0644 /dev/stdin "$ETC/modprobe.d/owee-nvidia.conf"; fi
install -Dm0755 "$D/setup/owee_setup.py" "$R/usr/libexec/owee/setup/owee_setup.py"
install -Dm0644 "$D/session/owee-setup.desktop" "$R/usr/share/wayland-sessions/owee-setup.desktop"
install -Dm0644 "$D/session/owee-setup.sysusers" "$R/usr/lib/sysusers.d/owee-setup.conf"; install -Dm0644 "$D/session/owee-setup.tmpfiles" "$R/usr/lib/tmpfiles.d/owee-setup.conf"
install -Dm0644 "$D/session/49-owee-setup.rules" "$R/usr/share/polkit-1/rules.d/49-owee-setup.rules"
install -Dm0644 "$D/session/owee-firstboot.service" "$R/usr/lib/systemd/system/owee-firstboot.service"
mkdir -p "$R/usr/lib/systemd/system/sysinit.target.wants"; ln -sf ../owee-firstboot.service "$R/usr/lib/systemd/system/sysinit.target.wants/owee-firstboot.service"
for f in "$D"/widgets/ejemplos/*; do install -Dm0755 "$f" "$R/usr/share/owee/widgets-ejemplos/$(basename "$f")"; done
mkdir -p "$R/usr/share/owee/koi"; cp "$D"/theme/koi/*.png "$R/usr/share/owee/koi/"      # kois del bloqueo animado
for v in 3.0 4.0; do printf '[Settings]\ngtk-decoration-layout=appmenu:minimize,maximize,close\n' | install -Dm0644 /dev/stdin "$ETC/xdg/gtk-$v/settings.ini"; done      # botones de minimizar y maximizar en las apps GTK que dibujan su propia barra de título
install -Dm0644 "$D/session/61-owee-script.conf" "$ETC/fonts/conf.d/61-owee-script.conf"      # Owee Sans primero para la zona privada de Owee Script (OpenSymbol de LibreOffice la usaba y la escritura salía como dibujos)
install -Dm0644 "$D/../docs/CREAR_WIDGETS.md" "$R/usr/share/doc/oweelinux/CREAR_WIDGETS.md"; install -Dm0644 "$D/../docs/EXTENSIONES.md" "$R/usr/share/doc/oweelinux/EXTENSIONES.md"      # guía para crear widgets y apps
python3 "$D/theme/icons/gen_icons.py" "$R/usr/share/icons" >/dev/null; python3 "$D/theme/icons/gen_icons.py" "$R/usr/share/icons" "#17231e" Owee-Light >/dev/null
install -Dm0644 "$D/theme/themerc" "$R/usr/share/themes/Owee/openbox-3/themerc"; install -Dm0644 "$D/theme/themerc-light" "$R/usr/share/themes/Owee-Light/openbox-3/themerc"
# Botones de ventana como círculos de color (rojo, ámbar, verde) a la derecha, en los dos temas de ventanas del sistema
python3 -c "import sys; sys.path.insert(0, '$D/shell'); import owee_theme as t; t.write_buttons('$R/usr/share/themes/Owee/openbox-3', True, '#2b4a3d'); t.write_buttons('$R/usr/share/themes/Owee-Light/openbox-3', False, '#d6cfbb')"
install -Dm0644 "$D/waybar/config.jsonc" "$ETC/xdg/waybar/config.jsonc"; install -Dm0644 "$D/waybar/style.css" "$ETC/xdg/waybar/style.css"
# Debian instala waybar.service y mako.service (usuario) y arrancan solos con la sesión gráfica: la sesión Lite
# controla sus piezas ella misma, así que se enmascaran (si no, hay dos paneles y dos demonios de notificaciones).
mkdir -p "$ETC/systemd/user"; for u in waybar.service mako.service; do ln -sfn /dev/null "$ETC/systemd/user/$u"; done
rm -rf "$R/usr/lib/owee/wlgen"; mkdir -p "$R/usr/lib/owee/wlgen"
python3 -m pywayland.scanner -o "$R/usr/lib/owee/wlgen" -i \
  /usr/share/wayland-protocols/staging/ext-foreign-toplevel-list/ext-foreign-toplevel-list-v1.xml 2>&1 | tail -1
# Estado de ventanas (wlr-foreign-toplevel-management): el XML va en el repositorio (Debian no lo trae); necesita wayland.xml y se importa como paquete «wlgen.…»
python3 -m pywayland.scanner -o "$R/usr/lib/owee/wlgen" -i /usr/share/wayland/wayland.xml "$D/shell/protocols/wlr-foreign-toplevel-management-unstable-v1.xml" 2>&1 | tail -1
touch "$R/usr/lib/owee/wlgen/__init__.py"
chroot "$R" localedef -i es_ES -f UTF-8 es_ES.UTF-8 2>/dev/null || echo "(aviso: sin locale es_ES)"   # escribe en /usr/lib/locale (la parte inmutable)
# Calculadora propia (desktop/apps/calculadora) + icono + lanzador
for f in "$D"/apps/calculadora/*.py; do case "$(basename "$f")" in test_*) continue;; esac; install -Dm0755 "$f" "$R/usr/libexec/owee/apps/calculadora/$(basename "$f")"; done      # todos los módulos (owee_calc, calc_engine, calc_owee…)
install -Dm0644 "$R/usr/share/icons/Owee/scalable/actions/owee-calc.svg" "$R/usr/share/icons/hicolor/scalable/apps/owee-calc.svg"
install -Dm0644 /dev/stdin "$R/usr/share/applications/owee-calc.desktop" <<'EOD'
[Desktop Entry]
Type=Application
Name=Calculadora
GenericName=Calculadora
Comment=Calculadora con modo científico e historial
Exec=/usr/libexec/owee/apps/calculadora/owee_calc.py
Icon=owee-calc
Categories=Utility;Calculator;
Keywords=calculadora;suma;matemáticas;
EOD
# Calendario propio (desktop/apps/calendario): vista mensual, eventos y avisos (los lanza el panel)
install -Dm0755 "$D/apps/calendario/owee_calendar.py" "$R/usr/libexec/owee/apps/calendario/owee_calendar.py"
install -Dm0644 "$R/usr/share/icons/Owee/scalable/actions/owee-calendar.svg" "$R/usr/share/icons/hicolor/scalable/apps/owee-calendar.svg"
install -Dm0644 /dev/stdin "$R/usr/share/applications/owee-calendar.desktop" <<'EOD'
[Desktop Entry]
Type=Application
Name=Calendario
GenericName=Calendario
Comment=Calendario con eventos y avisos
Exec=/usr/libexec/owee/apps/calendario/owee_calendar.py
Icon=owee-calendar
Categories=Office;Calendar;
Keywords=calendario;agenda;eventos;fecha;
EOD
# Monitor del sistema propio (procesos, CPU, memoria; «Forzar cierre» para lo que se cuelga). Atajo Ctrl+Mayús+Esc
install -Dm0755 "$D/apps/monitor/owee_monitor.py" "$R/usr/libexec/owee/apps/monitor/owee_monitor.py"
install -Dm0644 /dev/stdin "$R/usr/share/applications/owee-monitor.desktop" <<'EOD'
[Desktop Entry]
Type=Application
Name=Monitor del sistema
GenericName=Monitor del sistema
Comment=Procesos, CPU y memoria; cerrar lo que se cuelga
Exec=/usr/libexec/owee/apps/monitor/owee_monitor.py
Icon=utilities-system-monitor
Categories=System;Monitor;
Keywords=procesos;tareas;memoria;cpu;matar;colgado;monitor;
EOD
# Sin capturadora por ahora (se hará una nueva cuando el sistema esté funcional). El rootfs se reutiliza entre imágenes: se borran restos de las anteriores.
rm -rf "$R/usr/lib/oweecapture" "$R/usr/bin/oweecapture" "$R/usr/bin/owee-capture" "$R/usr/share/applications/oweecapture.desktop" "$R/usr/share/applications/owee-capture.desktop"
rm -f "$R/usr/libexec/owee/owee-selftest"   # el rootfs se reutiliza entre imágenes: sin esto la autoprueba se quedaría
[ "${OWEE_SELFTEST:-}" = 1 ] && install -Dm0755 "$D/session/owee-selftest" "$R/usr/libexec/owee/owee-selftest"   # autoprueba de OweeCapture (imágenes de prueba)
# Portales de escritorio para labwc (sesión XDG_CURRENT_DESKTOP=OweeLite): sin este archivo xdg-desktop-portal no sabe qué implementación usar y OweeCapture
# no puede capturar ni grabar. Capturas y compartir pantalla → wlr (wlroots/PipeWire); el resto (ajustes, selector de archivos) → gtk.
install -Dm0644 /dev/stdin "$R/usr/share/xdg-desktop-portal/oweelite-portals.conf" <<'EOP'
[preferred]
default=gtk
org.freedesktop.impl.portal.Screenshot=wlr
org.freedesktop.impl.portal.ScreenCast=wlr
org.freedesktop.impl.portal.Secret=gnome-keyring
EOP
# xdg-desktop-portal-wlr: no pregunta qué pantalla compartir (usa la primera): grabar con un atajo no debe pedir un clic extra
install -Dm0644 /dev/stdin "$ETC/xdg/xdg-desktop-portal-wlr/config" <<'EOP'
[screencast]
chooser_type=none
EOP
# Apps de KDE que OweeLinux reemplaza con las propias: se ocultan del lanzador (siguen instaladas por si otra app las llama)
for f in org.kde.systemsettings.desktop kdesystemsettings.desktop systemsettings.desktop org.kde.kinfocenter.desktop org.kde.kcalc.desktop org.kde.spectacle.desktop org.kde.discover.desktop org.kde.discover.urlhandler.desktop org.kde.discover.notifier.desktop org.kde.discover.flatpak.desktop foot-server.desktop footclient.desktop fcitx5-configtool.desktop fcitx5-wayland-launcher.desktop org.fcitx.Fcitx5.desktop org.fcitx.fcitx5-qt6-gui-wrapper.desktop; do [ -f "$R/usr/share/applications/$f" ] && sed -i '/^NoDisplay=/d; /^\[Desktop Entry\]/a NoDisplay=true' "$R/usr/share/applications/$f"; done
# ---- Idiomas: catálogos de la interfaz, locales del sistema, fuentes y teclados (docs/EXTENSIONES.md → Idiomas)
install -d "$R/usr/share/owee/i18n"; cp "$D"/i18n/*.json "$R/usr/share/owee/i18n/"
for l in es_ES en_US pt_BR fr_FR de_DE it_IT ru_RU uk_UA zh_CN ja_JP ko_KR ar_SA fa_IR hi_IN ur_PK id_ID ms_MY pl_PL fi_FI sv_SE; do chroot "$R" localedef -i "$l" -f UTF-8 "$l.UTF-8" 2>/dev/null || echo "(aviso: sin locale $l)"; done
# Nombres de nuestras apps en cada idioma dentro del lanzador (Name[xx]= en los .desktop), a partir de los mismos catálogos
python3 - "$R" "$D/i18n" <<'PYEOF'
import json, os, sys
R, cat = sys.argv[1], sys.argv[2]
SRC = {"owee-files.desktop": "Archivos", "owee-settings.desktop": "Ajustes de OweeLinux", "owee-calc.desktop": "Calculadora", "owee-capture.desktop": "Capturadora", "owee-calendar.desktop": "Calendario"}
WMC = {"owee-files.desktop": "org.oweelinux.Files", "owee-settings.desktop": "org.oweelinux.Settings", "owee-calc.desktop": "org.oweelinux.Calculator", "owee-capture.desktop": "org.oweelinux.Capture", "owee-calendar.desktop": "org.oweelinux.Calendar"}       # app_id de la ventana: la barra de ventanas del panel encuentra así el icono
LOC = {lg: lg for lg in ("en", "pt", "fr", "de", "it", "ru", "uk", "ja", "ko", "ar", "fa", "hi", "ur", "id", "ms")}; LOC["zh"] = "zh_CN"
for f, es in SRC.items():
    p = os.path.join(R, "usr/share/applications", f)
    if not os.path.exists(p): continue
    lines = open(p, encoding="utf-8").read().splitlines(); out = []
    for l in lines:
        out.append(l)
        if l.startswith("Name=") and not l.startswith("Name["):
            out += ["StartupWMClass=" + WMC[f], "Name[es]=" + es] + [f"Name[{loc}]=" + json.load(open(os.path.join(cat, lg + ".json"), encoding="utf-8")).get(es, es) for lg, loc in LOC.items()]
    open(p, "w", encoding="utf-8").write("\n".join(out) + "\n")
PYEOF
# Owee: fuentes, teclado (Fcitx5) y locale qow_BO del proyecto del idioma (build-owee-debs.sh); catálogos de interfaz desde su glosario
OWEE_DEBS=${OWEE_DEBS:-/var/tmp/owee-debs}; OWEE_SRC=${OWEE_SRC:-/var/tmp/owee-src}
if ls "$OWEE_DEBS"/*.deb >/dev/null 2>&1; then
  for p in "$OWEE_DEBS"/*.deb; do dpkg-deb -x "$p" "$R"; done
  chroot "$R" localedef -i qow_BO -f UTF-8 qow_BO.UTF-8 2>/dev/null || echo "(aviso: sin locale qow_BO)"
  python3 "$D/../tools/i18n/build_owee_catalog.py" "$OWEE_SRC" "$R/usr/share/owee/i18n" || echo "(aviso: sin catálogos de Owee)"
  # Cifras Owee (owee-numerals): la fuente se instala, pero la regla que las impone a TODO el sistema NO (la activa Ajustes → Idioma solo con «Owee (Owee Script)», por usuario)
  install -Dm0644 "$OWEE_SRC/08_Integracion/linux/fontconfig/60-owee-numerals.conf" "$R/usr/share/owee/fontconfig/60-owee-numerals.conf"
  rm -rf "$R/etc/fonts"; rm -f "$R/usr/etc/fonts/conf.d/60-owee-numerals.conf"      # ostree exige /etc vacío (la configuración va en /usr/etc)
  [ -z "$(ls -A "$R/etc" 2>/dev/null)" ] || echo "(AVISO: /etc no está vacío: $(ls -A "$R/etc"))"
  # Catálogos de Owee para las apps ya instaladas (KDE, GTK…): LANGUAGE=qow:es / qow@owee:qow:es; lo que el glosario no cubre se ve en español
  python3 "$OWEE_SRC/08_Integracion/herramientas/gettext_rellenar.py" --origen "$R/usr/share/locale/es/LC_MESSAGES" --salida "$R/usr/share/locale" | head -2 || echo "(aviso: sin catálogos de apps en Owee)"
else echo "(aviso: sin paquetes de Owee: el idioma Owee no estará disponible)"; fi
# Fondos de pantalla propios (15 paisajes de tecnología, ilusiones y sueños, dibujados con desktop/wallpapers/generar.py): aparecen en Ajustes → Fondo de pantalla
install -d "$R/usr/share/backgrounds/oweelinux"; cp "$D"/wallpapers/fondos/*.jpg "$R/usr/share/backgrounds/oweelinux/"
# Tienda de apps: Bazaar (Flatpak). El servicio la instala en el primer arranque con red; Discover (de KDE) se oculta
install -Dm0644 "$D/session/flathub.flatpakrepo" "$ETC/flatpak/remotes.d/flathub.flatpakrepo"      # Flathub ya viene configurado (sin red en el primer arranque); Discover solo necesita descargar el catálogo
install -Dm0644 "$D/session/owee-store.service" "$R/usr/lib/systemd/system/owee-store.service"
mkdir -p "$ETC/systemd/system/multi-user.target.wants"; ln -sf /usr/lib/systemd/system/owee-store.service "$ETC/systemd/system/multi-user.target.wants/owee-store.service"
# Hora por red: sin NTP el reloj de equipos con la pila agotada se queda atrás y Discover/HTTPS fallan con «certificado aún no válido»
mkdir -p "$ETC/systemd/system/sysinit.target.wants"; ln -sf /usr/lib/systemd/system/systemd-timesyncd.service "$ETC/systemd/system/sysinit.target.wants/systemd-timesyncd.service"
# Carpetas personales de siempre (Escritorio, Documentos, Descargas, Música, Imágenes, Vídeos): el gestor de archivos las muestra en su barra lateral
for d in Desktop Documents Downloads Music Pictures Videos; do install -d "$ETC/skel/$d"; done
printf 'XDG_DESKTOP_DIR="$HOME/Desktop"\nXDG_DOCUMENTS_DIR="$HOME/Documents"\nXDG_DOWNLOAD_DIR="$HOME/Downloads"\nXDG_MUSIC_DIR="$HOME/Music"\nXDG_PICTURES_DIR="$HOME/Pictures"\nXDG_VIDEOS_DIR="$HOME/Videos"\n' | install -Dm0644 /dev/stdin "$ETC/skel/.config/user-dirs.dirs"
# apt/apt-get explican cómo instalar en un sistema inmutable (apt de verdad se conserva como .real y sigue funcionando en contenedores y al construir)
install -d "$R/usr/libexec/owee"
for b in apt apt-get; do [ -x "$R/usr/bin/$b" ] && [ ! -e "$R/usr/libexec/owee/$b.real" ] && mv "$R/usr/bin/$b" "$R/usr/libexec/owee/$b.real"; install -Dm0755 "$D/session/owee-apt-shim" "$R/usr/bin/$b"; done
# Brillo de la pantalla (y del teclado): el paquete brightnessctl de Debian NO trae la regla de permisos y /sys/class/backlight/*/brightness solo lo escribe root, así que ni Ajustes ni las teclas Fn podían cambiarlo
install -Dm0644 /dev/stdin "$R/usr/lib/udev/rules.d/90-owee-backlight.rules" <<'EOR'
ACTION=="add", SUBSYSTEM=="backlight", RUN+="/bin/chgrp video /sys/class/backlight/%k/brightness", RUN+="/bin/chmod g+w /sys/class/backlight/%k/brightness"
ACTION=="add", SUBSYSTEM=="leds", KERNEL=="*kbd_backlight*", RUN+="/bin/chgrp video /sys/class/leds/%k/brightness", RUN+="/bin/chmod g+w /sys/class/leds/%k/brightness"
EOR
# Rendimiento y recursos (equipos de 2-4 GB y discos lentos): ajustes conservadores
install -Dm0644 /dev/stdin "$R/usr/lib/sysctl.d/90-owee.conf" <<'EOS'
# zram hace barato el intercambio: se usa antes de tirar la caché de archivos; sin lecturas por adelantado en zram; caché de nombres de archivo más duradera; escrituras a disco más suaves
vm.swappiness = 100
vm.page-cluster = 0
vm.vfs_cache_pressure = 50
vm.dirty_background_ratio = 5
vm.dirty_ratio = 15
vm.watermark_boost_factor = 0
kernel.nmi_watchdog = 0
EOS
install -Dm0644 /dev/stdin "$R/usr/lib/udev/rules.d/60-owee-ioscheduler.rules" <<'EOS'
# planificador de disco según el tipo: HDD con bfq (reparte bien entre apps), SSD y NVMe sin planificador (lo mejor para memorias flash)
ACTION=="add|change", KERNEL=="sd[a-z]*|mmcblk[0-9]*", ATTR{queue/rotational}=="1", ATTR{queue/scheduler}="bfq"
ACTION=="add|change", KERNEL=="sd[a-z]*|mmcblk[0-9]*", ATTR{queue/rotational}=="0", ATTR{queue/scheduler}="mq-deadline"
ACTION=="add|change", KERNEL=="nvme[0-9]*n[0-9]*", ATTR{queue/scheduler}="none"
EOS
install -Dm0644 /dev/stdin "$R/usr/lib/systemd/system.conf.d/90-owee.conf" <<'EOS'
[Manager]
# un servicio que no responde no debe retrasar el apagado más de 15 s
DefaultTimeoutStopSec=15s
EOS
install -Dm0644 /dev/stdin "$R/usr/lib/systemd/journald.conf.d/90-owee.conf" <<'EOS'
[Journal]
# registros acotados: no llenan un disco pequeño ni la RAM del modo en vivo
SystemMaxUse=150M
RuntimeMaxUse=40M
Compress=yes
# el registro del arranque anterior debe sobrevivir a un reinicio (sin esto, tras un reinicio inesperado no queda nada que leer)
Storage=persistent
EOS
# Registro de presión de memoria cada 15 s (para diagnosticar congelaciones y reinicios: journalctl -b -1 -t owee-mem)
install -Dm0755 /dev/stdin "$R/usr/libexec/owee-memlog" <<'EOS'
#!/bin/sh
while :; do
  a=$(awk '/MemAvailable/{print int($2/1024)}' /proc/meminfo); s=$(awk '/^Shmem:/{print int($2/1024)}' /proc/meminfo)
  z=$(awk '/SwapTotal/{t=$2}/SwapFree/{f=$2}END{print int((t-f)/1024)}' /proc/meminfo)
  p=$(awk '/^some/{print $2}' /proc/pressure/memory 2>/dev/null); top=$(ps -eo rss=,comm= --sort=-rss | head -3 | awk '{printf "%s=%dM ",$2,$1/1024}')
  logger -t owee-mem "libre=${a}M compartida=${s}M swap=${z}M presion(${p}) top: ${top}"
  sleep 15
done
EOS
install -Dm0644 /dev/stdin "$R/usr/lib/systemd/system/owee-memlog.service" <<'EOS'
[Unit]
Description=Registro ligero de memoria (diagnostico)
[Service]
ExecStart=/usr/libexec/owee-memlog
Nice=19
MemoryMax=20M
[Install]
WantedBy=multi-user.target
EOS
mkdir -p "$R/usr/lib/systemd/system/multi-user.target.wants"; ln -sf ../owee-memlog.service "$R/usr/lib/systemd/system/multi-user.target.wants/owee-memlog.service"
install -Dm0644 /dev/stdin "$ETC/default/zramswap" <<'EOS'
# zram: memoria comprimida como intercambio (50 % de la RAM, comprime ~3:1 con zstd)
ALGO=zstd
PERCENT=50
PRIORITY=100
EOS
install -Dm0644 /dev/stdin "$ETC/default/earlyoom" <<'EOS'
# earlyoom: actúa ANTES de que el equipo se ahogue (a partir de menos del 8 % de memoria disponible; a menos del 4 % ya sin pedir permiso). Con zram hay intercambio de sobra, así que no espera a que se llene (-s 100): cuando se llena ya está todo bloqueado.
# Nunca toca el escritorio, el sonido ni los servicios del sistema (los nombres se comparan truncados a 15 letras); prefiere navegadores, grabadoras y apps pesadas.
EARLYOOM_ARGS="-r 0 -m 8,4 -s 100,100 --avoid '(^|/)(labwc|sddm.*|Xwayland|Xorg|pipewire.*|wireplumber|systemd.*|dbus-daemon|NetworkManager|wpa_supplicant|polkitd|polkit-mate.*|mako|foot|python3|fcitx5|swaybg|swayidle|xdg-.*|flatpak-.*|dconf-service|gvfs.*|kded6|udisksd|upowerd|bluetoothd)$' --prefer '(^|/)(QtWebEngineProc|falkon|chrome|chromium|firefox|firefox-esr|electron|java|code|slack|discord|steam|wf-recorder|ffmpeg|DesktopEditors|editors_helper)$'"
EOS
mkdir -p "$ETC/systemd/system/timers.target.wants"; ln -sf /usr/lib/systemd/system/fstrim.timer "$ETC/systemd/system/timers.target.wants/fstrim.timer"
# Fcitx5 no debe arrancarse solo por D-Bus (lo activaban Ajustes y el panel nada más abrirse, +32 MB): se lanza cuando el usuario activa un método de escritura (Ajustes → Teclado) o ya tiene uno
rm -f "$R/usr/share/dbus-1/services/org.fcitx.Fcitx5.service"
# Un escritorio no necesita esperar a que haya red para arrancar (NetworkManager-wait-online retrasaba el inicio unos 9 s)
mkdir -p "$ETC/systemd/system"; ln -sf /dev/null "$ETC/systemd/system/NetworkManager-wait-online.service"
# Inicio de sesión de OweeLinux (tema SDDM «owee») y bloqueo de pantalla (gtklock): el aspecto se elige en Ajustes → Acceso
T="$R/usr/share/sddm/themes/owee"; mkdir -p "$T"
for f in Main.qml metadata.desktop theme.conf logo.png; do install -m0644 "$D/sddm/owee/$f" "$T/$f"; done
ln -sf /usr/share/wallpapers/OweeLinux/contents/images/1920x1080.jpg "$T/background-default.jpg"          # imagen por defecto: el fondo de OweeLinux
ln -sf /var/lib/owee/login/theme.conf.user "$T/theme.conf.user"                                         # lo que elige el usuario vive en /var (el tema, en /usr, es de solo lectura)
printf '[Theme]\nCurrent=owee\nFacesDir=/var/lib/owee/faces\n' | install -Dm0644 /dev/stdin "$ETC/sddm.conf.d/25-owee-login-theme.conf"
printf 'd /var/lib/owee/login 0755 root root -\nd /var/lib/owee/faces 0755 root root -\n' | install -Dm0644 /dev/stdin "$R/usr/lib/tmpfiles.d/owee-login.conf"
install -Dm0644 "$D/session/gtklock-layout.ui.in" "$R/usr/share/owee/gtklock/layout.ui.in"
# owee-dev: cajas de desarrollo y programas .deb (Podman + distrobox, sin root); un .deb abre el asistente en una terminal
ln -sf /usr/libexec/owee/owee-dev "$R/usr/bin/owee-dev"
install -Dm0644 /dev/stdin "$R/usr/share/applications/owee-dev-deb.desktop" <<'EOD'
[Desktop Entry]
Type=Application
Name=Instalar programa .deb (en una caja)
Comment=Instala un paquete .deb con sus dependencias en la caja «apps», sin tocar el sistema
Exec=foot -e sh -c 'owee-dev deb "$1"; echo; printf "Pulsa Intro para cerrar"; read x' sh %f
Icon=package-x-generic
MimeType=application/vnd.debian.binary-package;
NoDisplay=true
Categories=System;
EOD
# sin LLMNR ni mDNS en el resolutor: no hace falta en un escritorio y deja puertos abiertos
install -Dm0644 /dev/stdin "$R/usr/lib/systemd/resolved.conf.d/90-owee.conf" <<'EOS'
[Resolve]
LLMNR=no
MulticastDNS=no
EOS
# Seguridad: cortafuegos (bloquea lo entrante; activo por defecto), Centinela (señuelo de red pasivo; apagado por defecto) y endurecimiento del kernel
install -Dm0644 "$D/session/owee-firewall.service" "$R/usr/lib/systemd/system/owee-firewall.service"
install -Dm0644 "$D/session/owee-centinela.service" "$R/usr/lib/systemd/system/owee-centinela.service"
install -Dm0644 "$D/session/owee-centinela.sysusers" "$R/usr/lib/sysusers.d/owee-centinela.conf"
ln -sf /usr/lib/systemd/system/owee-firewall.service "$ETC/systemd/system/multi-user.target.wants/owee-firewall.service"
install -Dm0644 /dev/stdin "$R/usr/lib/sysctl.d/91-owee-hardening.conf" <<'EOS'
# Endurecimiento de escritorio: no rompe navegadores, Flatpak ni Podman (se dejan los espacios de nombres de usuario sin restringir)
kernel.kptr_restrict = 2
kernel.dmesg_restrict = 1
kernel.unprivileged_bpf_disabled = 1
net.core.bpf_jit_harden = 2
kernel.kexec_load_disabled = 1
kernel.yama.ptrace_scope = 1
fs.protected_hardlinks = 1
fs.protected_symlinks = 1
fs.protected_fifos = 2
fs.protected_regular = 2
net.ipv4.conf.all.rp_filter = 1
net.ipv4.conf.default.rp_filter = 1
net.ipv4.conf.all.accept_redirects = 0
net.ipv4.conf.default.accept_redirects = 0
net.ipv4.conf.all.send_redirects = 0
net.ipv6.conf.all.accept_redirects = 0
net.ipv6.conf.default.accept_redirects = 0
net.ipv4.tcp_syncookies = 1
net.ipv4.icmp_echo_ignore_broadcasts = 1
EOS
echo "sesión Lite instalada en $R"
install -Dm0644 /dev/stdin "$R/usr/share/applications/owee-settings.desktop" <<'EOD'
[Desktop Entry]
Type=Application
Name=Ajustes de OweeLinux
GenericName=Ajustes
Comment=Apariencia y fondo de pantalla
Exec=/usr/libexec/owee/owee_settings.py
Icon=preferences-system
Categories=Settings;
Keywords=ajustes;tema;fondo;color;apariencia;
EOD
# Índice de aplicaciones (mimeinfo.cache), al final, cuando ya están todos los .desktop: sin él, GIO y los portales no saben qué abre cada tipo de archivo y salía «No hay aplicaciones…»
[ -x "$R/usr/bin/update-desktop-database" ] && chroot "$R" update-desktop-database -q /usr/share/applications || echo "(aviso: sin update-desktop-database; falta desktop-file-utils)"
# Sin sesión de KDE Plasma: OweeLinux no la usa (el escritorio es labwc + panel propio); queda fuera del inicio de sesión y de Ajustes → Acceso
rm -f "$R/usr/share/wayland-sessions/plasma.desktop" "$R/usr/share/xsessions/plasmax11.desktop" "$R/usr/share/xsessions/plasma.desktop"
# Sin indexador de archivos: Nautilus lo trae como dependencia, pero en un sistema ligero no debe gastar CPU ni RAM en segundo plano
for u in localsearch-3.service localsearch-extractor-3.service localsearch-writeback-3.service tracker-miner-fs-3.service tracker-extract-3.service tracker-miner-fs-control-3.service tracker-writeback-3.service; do mkdir -p "$ETC/systemd/user"; ln -sf /dev/null "$ETC/systemd/user/$u"; done
# GNOME Software: sin avisos ni descargas automáticas de actualizaciones (el sistema se actualiza desde Ajustes)
install -d "$R/usr/share/glib-2.0/schemas"; printf '[org.gnome.software]\ndownload-updates=false\nallow-updates=false\n' > "$R/usr/share/glib-2.0/schemas/99-owee-software.gschema.override"; chroot "$R" glib-compile-schemas /usr/share/glib-2.0/schemas 2>/dev/null || true
# Valores de GSettings por defecto de las apps GTK4/libadwaita (Archivos, Tienda…): oscuro, iconos Owee y botones de minimizar y maximizar (si no, libadwaita pone solo «cerrar» y el tema no se aplica)
printf '[org.gnome.desktop.interface]\ncolor-scheme=\x27prefer-dark\x27\nicon-theme=\x27Owee\x27\n\n[org.gnome.desktop.wm.preferences]\nbutton-layout=\x27appmenu:minimize,maximize,close\x27\n' > "$R/usr/share/glib-2.0/schemas/98-owee-desktop.gschema.override"
chroot "$R" glib-compile-schemas /usr/share/glib-2.0/schemas 2>/dev/null || echo "(aviso: no se compilaron los esquemas de GSettings)"
# Pantalla de arranque (Plymouth): los kois nadan solos como en el protector de pantalla
[ -d "$R/usr/share/plymouth/themes/oweelinux" ] && cp "$D"/theme/plymouth/oweelinux/* "$R/usr/share/plymouth/themes/oweelinux/"
# Identidad: «OweeLinux» (sin número) también en las imágenes que no pasan por overlay-branding
[ -f "$R/usr/lib/os-release" ] && install -m0644 "$REPO/livebuild-profile/config/includes.chroot_after_packages/etc/os-release" "$R/usr/lib/os-release"
