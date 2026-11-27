#!/usr/bin/env bash
# Sube el repositorio ostree publicado (carpeta «pub» que deja publish.sh) al servidor de actualizaciones.
#   Uso: publicar.sh DIR_PUB DESTINO            ej.: publicar.sh /var/tmp/imagen/pub usuario@servidor:/ruta/repo/
# Orden seguro: primero los objetos nuevos y, al final, el resumen (summary): un equipo que consulte a mitad de la subida sigue viendo la versión anterior completa.
# Antes de publicar comprueba que el resumen está firmado (hace falta publicar con OWEE_SIGN_KEY; ver docs/ACTUALIZACIONES.md).
set -euo pipefail
PUB=${1:?uso: $0 DIR_PUB DESTINO}; DEST=${2:?falta el destino (usuario@servidor:/ruta/)}
[ -d "$PUB/objects" ] || { echo "no parece un repositorio ostree: $PUB" >&2; exit 1; }
[ -f "$PUB/summary.sig" ] || { echo "el repositorio no tiene summary.sig: publica con OWEE_SIGN_KEY (las imágenes rechazarán una actualización sin firma)" >&2; exit 1; }
ostree fsck --repo="$PUB" --quiet || { echo "ostree fsck falló: no se sube nada" >&2; exit 1; }
echo "1/3 objetos…";  rsync -a --info=progress2 --exclude summary --exclude summary.sig --exclude config "$PUB/" "$DEST"
echo "2/3 resumen y firma…"; rsync -a "$PUB/summary" "$PUB/summary.sig" "$DEST"
echo "3/3 config…";   rsync -a "$PUB/config" "$DEST"
echo "Publicado. Comprueba desde un equipo: ostree remote refs owee   (o: owee-update check)"
