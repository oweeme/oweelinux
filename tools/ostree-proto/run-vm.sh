#!/usr/bin/env bash
# Abre la imagen de OweeLinux en una ventana de QEMU para VER el escritorio funcionando. Se ejecuta en el HOST.
# Uso: run-vm.sh DISCO.img [MiB_RAM] [CPUs]
# - El disco se abre con -snapshot: nada de lo que hagas dentro se guarda (se descarta al cerrar la ventana).
# - OWEE_VM_PERSIST=1 guarda los cambios EN la imagen (para probar reinicios, autostart y recuperación de ventanas; la imagen queda modificada: no sirve para pruebas limpias).
# - Usuario de prueba "oweeuser" (sin contraseña) con inicio de sesión automático.
# - Ratón: se captura al hacer clic en la ventana; para soltarlo, Ctrl+Alt+G. Cerrar la ventana apaga la VM.
# - Pantalla: 1280x672 con zoom automático. Si el monitor del equipo anfitrión es de 768 px de alto, una ventana más alta se sale por abajo y se «pierde» la barra de estado de las apps; OWEE_VM_FULLSCREEN=1 la abre a pantalla completa (Ctrl+Alt+F alterna), OWEE_VM_W / OWEE_VM_H cambian el tamaño.
# - Gráficos por software (sin GPU en la VM): irá más lento que en un equipo real.
# - SIN PROBAR: en la máquina de desarrollo actual el QEMU no trae los módulos de ventana (ui-gtk/sdl;
#   `qemu-system-x86_64 -display help` solo lista "none"), así que este script necesita un QEMU con GTK o SDL.
#   Alternativas: `tour.py` (capturas de pantalla) o un visor VNC con `-vnc`.
set -euo pipefail
DISK=${1:?uso: $0 DISCO.img [MiB_RAM] [CPUs]}; MEM=${2:-3072}; CPUS=${3:-2}
TMP=$HOME/.cache/oweelinux/tmp; mkdir -p "$TMP"; export TMPDIR=$TMP   # el overlay de -snapshot va al disco, no a la RAM
VARS=$(mktemp "$TMP/vars.XXXXXX"); cp /usr/share/OVMF/OVMF_VARS_4M.fd "$VARS"; trap 'rm -f "$VARS"' EXIT
exec qemu-system-x86_64 -name "OweeLinux (VM sin guardar cambios)" -enable-kvm -cpu host -smp "$CPUS" -m "$MEM" -machine q35 \
  ${OWEE_VM_PERSIST:+} $([ -n "${OWEE_VM_PERSIST:-}" ] || echo -snapshot) -display gtk,zoom-to-fit=on${OWEE_VM_FULLSCREEN:+,full-screen=on} -device virtio-vga,xres=${OWEE_VM_W:-1280},yres=${OWEE_VM_H:-672} -device qemu-xhci -device usb-tablet -device usb-kbd \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive if=pflash,format=raw,file="$VARS" \
  -drive file="$DISK",format=raw,if=virtio -nic user
