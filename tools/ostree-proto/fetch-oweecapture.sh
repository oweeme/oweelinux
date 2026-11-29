#!/usr/bin/env bash
# Descarga OweeCapture (https://github.com/oweeme/oweecapture) a tools/ostree-proto/pkgs/ y comprueba su SHA-256 fijado aquí.
# overlay-lite.sh lo instala en la imagen (dpkg-deb -x). Para actualizar: cambia VERSION y SHA256 (mira SHA256SUMS de la versión en GitHub).
set -euo pipefail
VERSION=0.2.0
SHA256=ab46c9f6fd2d4d98a6e6ecb5fd503d7779e34d769e341ade63ef60a2d16a6985
HERE=$(cd "$(dirname "$0")" && pwd); OUT=$HERE/pkgs; F=$OUT/oweecapture_${VERSION}_all.deb
mkdir -p "$OUT"
if [ ! -f "$F" ]; then
  curl -fsSL -o "$F.part" "https://github.com/oweeme/oweecapture/releases/download/v${VERSION}/oweecapture_${VERSION}_all.deb"
  mv "$F.part" "$F"
fi
echo "$SHA256  $F" | sha256sum -c - >/dev/null || { echo "SHA-256 de $F no coincide: lo borro" >&2; rm -f "$F"; exit 1; }
echo "$F"
