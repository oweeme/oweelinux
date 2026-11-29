# Desarrollo en OweeLinux: cajas con `owee-dev`

El sistema es de solo lectura, así que los lenguajes y herramientas viven en **cajas** (contenedores Debian con Podman y distrobox, sin permisos de administrador). Dentro de una caja `apt update / upgrade / install` funcionan como en cualquier Debian, y tu carpeta personal se comparte con el sistema.

```
owee-dev init --with python,go,rust,php,java,ada,node   # crea la caja «dev» con esos lenguajes
owee-dev enter                                          # terminal dentro de la caja
owee-dev deb programa.deb                               # instala un .deb (Chrome, Yandex…) en la caja «apps» y lo añade al menú
owee-dev remove paquete                                 # lo quita
owee-dev update                                         # apt upgrade en todas las cajas
owee-dev check                                          # comprueba que Podman puede funcionar
```

Hacer doble clic en un `.deb` abre el mismo asistente. Las descargas reintentan solas si la red falla.

## Verificado y límites
- Probado en una VM sobre el sistema **instalado**: `check`, creación de la caja, PHP 8.4 dentro de ella, carpeta personal compartida y lanzador en el menú.
- **En la sesión «Probar» (en vivo) Podman no funciona**: el disco es una capa en memoria y Podman no puede guardar imágenes ahí. Instala el sistema para usarlo.
- Cada usuario necesita rangos `subuid/subgid`; el asistente de cuentas de OweeLinux los crea (verificado).
- Sin verificar aún: apps gráficas desde cajas, `distrobox-export` en el menú con varias apps, Chrome/Yandex dentro de una caja, Go/Rust/Java/Ada (mismo mecanismo, no probados uno a uno).

## Fuentes en las cajas (28 nov 2026)
Las aplicaciones que corren en cajas (`owee-dev`: .deb de terceros, OweeCode…) usan un Debian mínimo sin fuentes: las banderas, los emoji y escrituras como el coreano salían como cuadros. Las cajas ven el sistema anfitrión en `/run/host` y comparten el HOME, así que `owee-lite-start` escribe `~/.config/fontconfig/conf.d/60-owee-host-fonts.conf` (una sola vez) con `/run/host/usr/share/fonts`; en el anfitrión esas rutas no existen y se ignoran. Comprobado con OweeCode en la VM (banderas y coreano correctos). Las aplicaciones Flatpak ya reciben las fuentes del sistema por su cuenta.

## Perfiles de la caja de desarrollo: bash y redes (28 nov 2026)
`owee-dev init --with python,rust,bash,redes` (se pueden combinar). Además de los lenguajes, hay dos perfiles:
- **`bash`:** `shellcheck` (analiza guiones y avisa de errores), `shfmt` (formato), `bats` (pruebas), `jq` y `tmux`.
- **`redes`** (alias `seguridad`): `tshark` (Wireshark en terminal), `nmap`, `tcpdump`, `ncat`/`netcat`, `socat`, `iperf3`, `mtr`, `dig`, `whois`, `ssh`, `rsync`, `ansible`, `lynis` (audita la configuración de un sistema) y `shellcheck`.
**Límite importante:** dentro de la caja no hay permisos de administrador del sistema, así que la captura de paquetes y los escaneos en bruto (`tcpdump`, `nmap -sS`) pueden no funcionar. Para eso están las mismas herramientas en el sistema base, que se usan con `sudo`. Úsalas solo en equipos y redes propios o con autorización. `fail2ban` y `ufw` no se incluyen en la caja porque configuran el servidor, no la caja; para practicarlos, crea una máquina virtual o un contenedor de laboratorio.
**Sin probar:** la instalación de estos perfiles en la imagen (solo se comprobó que los paquetes existen en Debian 13).
