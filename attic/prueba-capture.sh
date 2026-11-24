#!/usr/bin/env bash
# Prueba de owee-capture en labwc sin pantalla: captura inmediata, editor con anotaciones de ejemplo y guardado con Intro.
set -euo pipefail
cd "$(dirname "$0")"
podman run --rm -v "$PWD/..":/work:Z -w /work/shell-rs localhost/owee-shell-rs:trixie bash -c '
set -e
export XDG_RUNTIME_DIR=/tmp/xdg HOME=/tmp/home; mkdir -p $XDG_RUNTIME_DIR $HOME; chmod 700 $XDG_RUNTIME_DIR
B=target/release; mkdir -p /tmp/mock; printf "#!/bin/sh\necho NOTIFY: \"\$@\" >> /tmp/notify.log\n" > /tmp/mock/notify-send; chmod +x /tmp/mock/notify-send; export PATH=/tmp/mock:$PATH
export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman GSK_RENDERER=cairo
labwc >/tmp/labwc.log 2>&1 & sleep 2
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -m1 "^wayland-[0-9]$")
foot -T "Terminal de prueba" sh -c "echo PRUEBA DE CAPTURA; echo 1234 5678 SECRETO; sleep 60" >/dev/null 2>&1 & sleep 2
echo "--- captura inmediata"; $B/owee-capture --now; sleep 1; find $HOME/Pictures -name "*.png" -exec ls -la {} \;
cp $(ls $HOME/Pictures/Capturas/*.png | head -1) target/captura-now.png
echo "--- editor con zona"; OWEE_CAPTURE_DEMO=1 $B/owee-capture --region 280,110,520,360 >/tmp/oc.log 2>&1 & sleep 3
grim target/captura-editor.png
wtype -k Return; sleep 2
echo "--- tras Intro"; ls -la $HOME/Pictures/Capturas/; cat /tmp/notify.log; cat /tmp/oc.log
f=$(ls -t $HOME/Pictures/Capturas/*.png | head -1); cp "$f" target/captura-editada.png
'
