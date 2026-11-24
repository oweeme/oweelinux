#!/usr/bin/env bash
# Prueba en contenedor: demonio + CLI, y panel dentro de labwc sin pantalla (captura con grim).
#   ./prueba.sh            → deja la captura en target/panel.png
set -euo pipefail
cd "$(dirname "$0")"
IMG=localhost/owee-shell-rs:trixie
podman run --rm -v "$PWD/..":/work:Z -w /work/shell-rs "$IMG" bash -c '
set -e
export XDG_RUNTIME_DIR=/tmp/xdg; mkdir -p $XDG_RUNTIME_DIR; chmod 700 $XDG_RUNTIME_DIR
B=target/release
export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman GSK_RENDERER=cairo
mkdir -p /usr/libexec/owee; install -m755 ../desktop/session/owee-desktop /usr/libexec/owee/owee-desktop; ln -sf $PWD/target/release/owee /usr/local/bin/owee
labwc -C ../desktop/session/labwc >/tmp/labwc.log 2>&1 & sleep 2
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -m1 "^wayland-[0-9]$")
# Simulados: volumen (wpctl/pactl), retroiluminación y NetworkManager real sin dispositivos
mkdir -p /tmp/mock /tmp/bl/intel; export PATH=/tmp/mock:$PATH OWEE_BACKLIGHT_DIR=/tmp/bl
echo 500 > /tmp/bl/intel/brightness; echo 1000 > /tmp/bl/intel/max_brightness; echo 0.40 > /tmp/vol
cp mock/wpctl mock/pactl /tmp/mock/; chmod +x /tmp/mock/*
mkdir -p /run/dbus; dbus-daemon --system --fork 2>/dev/null; NetworkManager --no-daemon >/tmp/nm.log 2>&1 & sleep 3
$B/owee-shelld & sleep 1
echo "--- CLI"; $B/owee ping; $B/owee status
echo "--- petición mala"; echo basura | nc -U -q1 $XDG_RUNTIME_DIR/owee/shell.sock
$B/owee-panel >/tmp/panel.log 2>&1 & sleep 3
echo "--- ventanas (vacío)"; $B/owee windows
foot -T "Terminal de prueba" >/dev/null 2>&1 & foot -a otra -T "Segunda ventana" >/dev/null 2>&1 & sleep 3
echo "--- ventanas"; $B/owee windows; $B/owee windows --json
ID=$($B/owee windows | awk "/otra/{print \$1}")
$B/owee activate $ID; sleep 1; echo "--- tras activar"; $B/owee windows
grim target/panel-ventanas.png
foot -T "Tercera" >/dev/null 2>&1 & foot -T "Cuarta" >/dev/null 2>&1 & sleep 2; grim target/panel-grupos.png
wlrctl window maximize; sleep 1.5; grim target/panel-maximizada.png; wlrctl window unmaximize; sleep 0.5
$B/owee close $ID; sleep 1; echo "--- sistema"; $B/owee state | tr "}" "\n" | grep -E "audio|brightness|network" ; $B/owee volume 70; sleep 1; $B/owee mute; sleep 1; $B/owee brightness 30; sleep 1; $B/owee state | tr "}" "\n" | grep -E "audio|brightness"; cat /tmp/bl/intel/brightness
grim target/panel-sistema.png
# Clics reales con el puntero virtual: se lleva a la esquina (0,0) y se mueve a cada chip
click() { wlrctl pointer move -3000 -3000; wlrctl pointer move "$1" "$2"; wlrctl pointer click left; sleep 1.5; }
click ${CLICK_VOL:-1085} 22; grim target/pop-volumen.png; wlrctl pointer click left; sleep 0.5
click ${CLICK_NET:-1020} 22; grim target/pop-red.png; wlrctl pointer click left; sleep 0.5
click 100 22; grim target/pop-lanzador.png; wlrctl pointer click left; sleep 0.5
click 640 22; grim target/pop-calendario.png; wlrctl pointer click left; sleep 0.5
# Tema OweeKoi «tinta» escrito como lo hace Ajustes: el panel debe recolorearse solo
mkdir -p ~/.config/gtk-4.0; printf "@define-color window_bg_color #2d2a2c;\n@define-color window_fg_color #ece6d6;\n@define-color popover_bg_color #353234;\n@define-color borders #55514f;\n@define-color accent_bg_color #93cf9b;\n@define-color accent_fg_color #0F1A15;\n@define-color insensitive_fg_color #b8b0a1;\n" > ~/.config/gtk-4.0/gtk.css; sleep 1
click 100 22; grim target/tema-tinta.png; wlrctl pointer click left; sleep 0.5
echo "--- escritorios"; $B/owee desktops; $B/owee desktop 3; sleep 1; $B/owee desktops; grim target/panel-escritorio3.png; $B/owee desktop 9 || true
echo "--- tras cerrar"; $B/owee windows; $B/owee status
grim target/panel.png && echo "captura ok"
ps -o rss,comm -C owee-panel,owee-shelld,labwc; cat /tmp/panel.log | head
'
