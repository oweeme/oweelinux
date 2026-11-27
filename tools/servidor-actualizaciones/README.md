# Servidor de actualizaciones de OweeLinux

El repositorio ostree son archivos estáticos: no hace falta ningún programa especial en el servidor, solo HTTPS. Esta carpeta trae lo mínimo para ponerlo en marcha (Caddy, que consigue y renueva el certificado solo) y el guion para subir cada versión.

## Una sola vez
1. **Clave de firma** (en TU máquina): `tools/ostree-proto/gen-release-key.sh`. La privada no sale de tu equipo (copia cifrada fuera de línea). La pública queda en `tools/ostree-proto/keys/oweelinux.gpg` y se incluye en la imagen.
2. **Servidor**: un VPS pequeño con Docker o Podman y un dominio. Copia esta carpeta, edita `Caddyfile` con tu dominio y `docker compose up -d`.
3. **Construir las imágenes apuntando al servidor**: `OWEE_UPDATE_URL=https://actualizaciones.tu-dominio.com ./build-image-full.sh …` (ver `docs/ACTUALIZACIONES.md`).

## Cada versión
```
OWEE_SIGN_KEY=<HUELLA> OWEE_GNUPGHOME=~/.gnupg tools/ostree-proto/publish.sh ROOTFS DIR_TRABAJO N
tools/servidor-actualizaciones/publicar.sh DIR_TRABAJO/pub usuario@servidor:/ruta/a/repo/
```
`publicar.sh` verifica el repositorio, sube primero los objetos y al final el resumen firmado, así nadie ve una versión a medias.

## Qué NO está hecho aquí
- No se ha generado ninguna clave ni se ha contratado ningún servidor: eso es tuyo (la clave privada no debe crearse en un equipo de construcción).
- Sin servidor real las imágenes de producción no pueden actualizarse (rechazan todo lo que no venga firmado con tu clave). Para probar localmente: `OWEE_DEV_REMOTE=1` al construir.
