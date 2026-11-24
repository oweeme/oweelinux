#!/usr/bin/env bash
# Prueba del modo presentación en labwc sin pantalla: dibuja (anotaciones de demostración), pasa al escritorio, zoom y parar por órdenes.
set -euo pipefail
cd "$(dirname "$0")"
podman run --rm -v "$PWD/..":/work:Z -w /work/shell-rs localhost/owee-shell-rs:trixie bash -c '
set -e
export XDG_RUNTIME_DIR=/tmp/xdg HOME=/tmp/home; mkdir -p $XDG_RUNTIME_DIR $HOME; chmod 700 $XDG_RUNTIME_DIR
B=$PWD/target/release; export PATH=$B:$PATH
export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman GSK_RENDERER=cairo
export DBUS_SESSION_BUS_ADDRESS=unix:path=$XDG_RUNTIME_DIR/bus
dbus-daemon --session --address=$DBUS_SESSION_BUS_ADDRESS --fork --nopidfile
labwc >/tmp/labwc.log 2>&1 & sleep 2
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -m1 "^wayland-[0-9]$")
owee-shelld >/tmp/shelld.log 2>&1 & sleep 1; owee-panel >/tmp/panel.log 2>&1 & sleep 2
foot -T "Diapositiva de prueba" sh -c "echo; echo   PRESENTACION DE PRUEBA; echo; echo   texto pequeno que se ampliara con el zoom; sleep 120" >/dev/null 2>&1 & sleep 2
echo "--- empezar (dibujar)"; OWEE_PRESENT_DEMO=1 owee-capture --present >/tmp/pr.log 2>&1 & sleep 3; grim target/presentando.png
echo "--- zoom"; wlrctl pointer move -3000 -3000; wlrctl pointer move 330 190; sleep 1; owee-capture --present zoom; sleep 2; grim target/presentando-zoom.png
echo "--- salir del zoom y pasar al escritorio"; owee-capture --present zoom; sleep 1; owee-capture --present pass; sleep 1; grim target/presentando-escritorio.png
echo "--- alternar de nuevo y parar"; owee-capture --present; sleep 1; owee-capture --present stop; sleep 2
sleep 1; ps -eo comm | grep -c "^owee-capture$" | sed "s/^0$/terminado/;s/^[1-9].*/SIGUE VIVO/"; cat /tmp/pr.log | head
'
