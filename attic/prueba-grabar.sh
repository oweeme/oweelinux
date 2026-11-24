#!/usr/bin/env bash
# Prueba de la grabación nativa en labwc sin pantalla: graba 6 s, comprueba el indicador del panel y que el vídeo sea real (ffprobe).
set -euo pipefail
cd "$(dirname "$0")"
podman run --rm -v "$PWD/..":/work:Z -w /work/shell-rs localhost/owee-shell-rs:trixie bash -c '
set -e
export XDG_RUNTIME_DIR=/tmp/xdg HOME=/tmp/home; mkdir -p $XDG_RUNTIME_DIR $HOME; chmod 700 $XDG_RUNTIME_DIR
B=$PWD/target/release; export PATH=$B:$PATH
mkdir -p /tmp/mock; printf "#!/bin/sh\necho NOTIFY: \"\$@\" >> /tmp/notify.log\n" > /tmp/mock/notify-send; chmod +x /tmp/mock/notify-send; export PATH=/tmp/mock:$PATH
export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman GSK_RENDERER=cairo
labwc >/tmp/labwc.log 2>&1 & sleep 2
export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -m1 "^wayland-[0-9]$")
owee-shelld >/tmp/shelld.log 2>&1 & sleep 1
owee-panel >/tmp/panel.log 2>&1 & sleep 2
foot -T "Terminal de prueba" sh -c "while true; do date; sleep 0.5; done" >/dev/null 2>&1 & sleep 2
echo "--- empezar a grabar (pantalla completa, sin audio)"
owee-capture --record --full --audio none >/tmp/rec.log 2>&1 &
sleep 4; grim target/grabando.png; echo "estado:"; cat $XDG_RUNTIME_DIR/owee/recording.json; echo; owee state | tr "}" "\n" | grep -i record
sleep 3
echo "--- parar (mismo orden)"; owee-capture --record; sleep 4
echo "--- resultado"; ls -la $HOME/Videos/Grabaciones/; cat /tmp/notify.log; cat /tmp/rec.log; owee state | tr "}" "\n" | grep -i record
f=$(ls -t $HOME/Videos/Grabaciones/*.mp4 | head -1); ffprobe -v error -show_entries stream=codec_name,width,height,nb_frames,duration -of default=nw=1 "$f"
cp "$f" target/grabacion.mp4; ffmpeg -v error -y -ss 3 -i "$f" -frames:v 1 target/grabacion-frame.png
'
