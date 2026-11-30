#!/usr/bin/env bash
# Crea la ISO de OweeLinux (arranque UEFI, híbrida: sirve en DVD virtual y en USB con dd) a partir de una construcción con OWEE_INSTALLER=1 (DIR = su directorio de trabajo, con rootfs/ y sysroot/).
# La ISO contiene: núcleo + initramfs de dracut (con los módulos `ostree` y `dmsquash-live`), y LiveOS/squashfs.img (xz) con una imagen ext4 del sysroot de ostree (repositorio + despliegue).
# Al arrancar, dracut monta esa imagen de solo lectura con una capa de escritura en RAM y ostree entra en el despliegue como en un disco normal. Menú: «Instalar» (instalador) y «Probar» (escritorio sin instalar).
# Se ejecuta DENTRO del pod. Uso: make-iso.sh DIR [SALIDA.iso]       ISO_COMP=zstd para pruebas rápidas (más grande); por defecto xz.
set -euo pipefail
W=${1:?uso: $0 DIR_TRABAJO [SALIDA.iso]}; OUT=${2:-$W/OweeLinux.iso}; R=$W/rootfs; S=$W/sysroot
[ -d "$R/usr/lib/modules" ] && [ -d "$S/ostree/repo" ] || { echo "faltan $R o $S: ¿es una construcción con OWEE_INSTALLER=1?" >&2; exit 1; }
KVER=$(ls "$R/usr/lib/modules" | head -1); T=$(mktemp -d "$W/iso.XXXXXX"); trap 'rm -rf "$T"' EXIT; mkdir -p "$T/iso/LiveOS" "$T/iso/boot/grub" "$T/sq/LiveOS"
log() { echo "[iso] $*"; }
log "initramfs en vivo (dracut: ostree + dmsquash-live) para $KVER"
chroot "$R" sh -c 'command -v dracut >/dev/null && ls /usr/lib/dracut/modules.d | grep -q dmsquash-live' || { log "instalando dracut-live en el rootfs de trabajo"; chroot "$R" sh -c 'apt-get -o Acquire::http::Proxy="http://127.0.0.1:3142" install -y --no-install-recommends dracut-live dmsetup >/dev/null'; }
mkdir -p "$R/proc" "$R/sys" "$R/dev" "$R/var/tmp" "$R/tmp"
# dracut averigua el tema de Plymouth con plymouth-set-default-theme, que necesita awk; sin él cae al tema de texto genérico (tres cuadros, y «?» en la consola)
chroot "$R" sh -c 'command -v awk >/dev/null' || { [ -x "$R/usr/bin/mawk" ] && ln -sf mawk "$R/usr/bin/awk"; }      # (con /etc movido a /usr/etc el enlace de «alternatives» queda roto)

# ostree movió /etc a /usr/etc: dracut busca el tema de Plymouth en /etc/plymouth, así que se pone ahí un momento (si no, el arranque en vivo usa el tema genérico de tres cuadros en vez del koi)
PLYTMP=0; if [ -f "$R/usr/etc/plymouth/plymouthd.conf" ] && [ ! -e "$R/etc/plymouth/plymouthd.conf" ]; then mkdir -p "$R/etc/plymouth" && cp "$R/usr/etc/plymouth/plymouthd.conf" "$R/etc/plymouth/" && PLYTMP=1; fi
chroot "$R" dracut --force --no-hostonly --add "ostree dmsquash-live plymouth" --omit "nfs iscsi" --install /usr/lib/x86_64-linux-gnu/libkmod.so.2 --compress gzip --kver "$KVER" /tmp/live-initramfs.img
[ "$PLYTMP" = 1 ] && rm -rf "$R/etc/plymouth"
cp "$R/tmp/live-initramfs.img" "$T/iso/boot/initramfs.img"; rm -f "$R/tmp/live-initramfs.img"; install -m0644 "$R/usr/lib/modules/$KVER/vmlinuz" "$T/iso/boot/vmlinuz"
log "imagen del sistema (ext4 con el sysroot de ostree)"
MB=$(( $(du -sm "$S" | cut -f1) * 112 / 100 + 64 ))
mke2fs -q -F -t ext4 -m 0 -L OWEEROOT -d "$S" "$T/sq/LiveOS/rootfs.img" "${MB}M"
log "squashfs (${ISO_COMP:-xz})"
if [ "${ISO_COMP:-xz}" = zstd ]; then COMP="-comp zstd -Xcompression-level 6 -b 256K"; else COMP="-comp xz -Xbcj x86 -b 1M -Xdict-size 100%"; fi
mksquashfs "$T/sq" "$T/iso/LiveOS/squashfs.img" $COMP -noappend -quiet
OSTREE=$(sed -n 's/^options //p' "$S"/boot/loader/entries/*.conf | head -1 | tr ' ' '\n' | grep '^ostree=' | head -1)
[ -n "$OSTREE" ] || { echo "no encuentro ostree= en las entradas de arranque" >&2; exit 1; }
BASE="root=live:LABEL=OWEELIVE rd.live.image rd.live.overlay.overlayfs=1 rd.live.overlay.size=1536 $OSTREE rw quiet splash loglevel=3 rd.shell=0 rd.emergency=reboot panic=10"
cat > "$T/iso/boot/grub/grub.cfg" <<EOC
set timeout=4
set default=0
menuentry 'Instalar OweeLinux' --id install { linux /boot/vmlinuz $BASE; initrd /boot/initramfs.img; }
menuentry 'Probar OweeLinux (sin instalar)' --id try { linux /boot/vmlinuz $BASE owee.mode=try; initrd /boot/initramfs.img; }
menuentry 'Instalar OweeLinux (modo seguro: gráficos por software)' --id safe { linux /boot/vmlinuz $BASE owee.safe=1; initrd /boot/initramfs.img; }
EOC
log "imagen de arranque UEFI"
printf 'search --no-floppy --label OWEELIVE --set=root\nconfigfile /boot/grub/grub.cfg\n' > "$T/early.cfg"
SHIM="$R/usr/lib/shim/shimx64.efi.signed"; MM="$R/usr/lib/shim/mmx64.efi.signed"; GRS="$R/usr/lib/grub/x86_64-efi-signed/grubx64.efi.signed"
if [ -f "$SHIM" ] && [ -f "$GRS" ]; then
  # Secure Boot: shim firmado por Microsoft → GRUB firmado de Debian → núcleo firmado de Debian. El GRUB firmado trae sus módulos dentro y lee su configuración de EFI/debian/grub.cfg
  log "  con shim y GRUB firmados (arranca con Secure Boot activado)"
  # al arrancar desde el CD, GRUB lee EFI/debian/grub.cfg del propio CD (ISO9660), no de la partición FAT
  mkdir -p "$T/iso/EFI/debian" "$T/iso/EFI/BOOT"; cp "$T/early.cfg" "$T/iso/EFI/debian/grub.cfg"; cp "$T/early.cfg" "$T/iso/EFI/BOOT/grub.cfg"
  EFISZ=$(( ($(stat -c %s "$SHIM") + $(stat -c %s "$GRS") + $(stat -c %s "$MM" 2>/dev/null || echo 0)) / 1048576 + 4 )); [ "$EFISZ" -ge 20 ] || EFISZ=20   # FAT16 necesita un mínimo de clusters
  dd if=/dev/zero of="$T/iso/boot/grub/efi.img" bs=1M count="$EFISZ" status=none; mkfs.vfat -F16 "$T/iso/boot/grub/efi.img" >/dev/null
  mmd -i "$T/iso/boot/grub/efi.img" ::/EFI ::/EFI/BOOT ::/EFI/debian ::/boot ::/boot/grub
  mcopy -i "$T/iso/boot/grub/efi.img" "$SHIM" ::/EFI/BOOT/BOOTX64.EFI; mcopy -i "$T/iso/boot/grub/efi.img" "$GRS" ::/EFI/BOOT/grubx64.efi
  [ -f "$MM" ] && mcopy -i "$T/iso/boot/grub/efi.img" "$MM" ::/EFI/BOOT/mmx64.efi
  for d in ::/EFI/debian ::/EFI/BOOT ::/boot/grub; do mcopy -i "$T/iso/boot/grub/efi.img" "$T/early.cfg" "$d/grub.cfg"; done
else
  log "  AVISO: no hay shim/GRUB firmados en el sistema de trabajo: GRUB sin firmar (solo con Secure Boot desactivado)"
  grub-mkstandalone -O x86_64-efi -o "$T/BOOTX64.EFI" --modules="part_gpt part_msdos fat iso9660 search search_label linux normal echo configfile gzio all_video" "boot/grub/grub.cfg=$T/early.cfg" 2>/dev/null
  EFIMB=$(( $(stat -c %s "$T/BOOTX64.EFI") / 1048576 + 4 )); [ "$EFISZ" -ge 20 ] || EFISZ=20   # FAT16 necesita un mínimo de clusters
  dd if=/dev/zero of="$T/iso/boot/grub/efi.img" bs=1M count="$EFIMB" status=none; mkfs.vfat -F16 "$T/iso/boot/grub/efi.img" >/dev/null
  mmd -i "$T/iso/boot/grub/efi.img" ::/EFI ::/EFI/BOOT; mcopy -i "$T/iso/boot/grub/efi.img" "$T/BOOTX64.EFI" ::/EFI/BOOT/BOOTX64.EFI
fi
log "ISO"
xorriso -as mkisofs -iso-level 3 -full-iso9660-filenames -volid OWEELIVE -appid "OweeLinux" -eltorito-alt-boot -e boot/grub/efi.img -no-emul-boot \
  -isohybrid-gpt-basdat -append_partition 2 0xef "$T/iso/boot/grub/efi.img" -o "$OUT" "$T/iso" 2>&1 | tail -2
ls -la "$OUT"; log "listo: $OUT ($(du -h "$OUT" | cut -f1))"
