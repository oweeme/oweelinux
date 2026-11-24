#!/usr/bin/env bash
# Construye el shell en Rust dentro de un contenedor Debian 13 (no hace falta instalar nada en el host).
#   ./build.sh          compila en modo release → target/release/{owee,owee-shelld,owee-panel}
#   ./build.sh test     compila y ejecuta las pruebas
set -euo pipefail
cd "$(dirname "$0")"
IMG=localhost/owee-shell-rs:trixie
podman image exists "$IMG" || podman build -t "$IMG" -f Containerfile .
podman run --rm -v "$PWD/..":/work:Z -v owee-cargo-cache:/root/.cargo -w /work/shell-rs "$IMG" \
    cargo ${1:-build} --release
