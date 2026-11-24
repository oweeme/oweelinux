# Portabilidad: de OweeLinux (Linux) a OweeOS (FreeBSD)

Todo lo propio (escritorio, frameworks, Reka, paquetes `.app`, apps base) se construye y se usa a diario en OweeLinux. Cuando esté maduro se compila sin cambios sobre FreeBSD. Licencia: MIT en todo el código propio.

Plan completo y hoja de ruta: «Capas portables — de OweeLinux a OweeOS» (documento de Hector, 22 nov 2026). Orden de trabajo: **1.** OS funcional · **2.** estilo OweeKoi (estilo Apple) · **3.** capas (`.app`, después Reka).

## Capa de abstracción de plataforma: `shell-rs/owee-pal`
Un trait por servicio del sistema, tipos propios (nunca de systemd, udev, D-Bus o NetworkManager) y dos backends:
- `linux`: WirePlumber (`wpctl`/`pactl`), sysfs, systemd, NetworkManager por D-Bus. Completo para lo de abajo.
- `mock`: valores en memoria para pruebas sin hardware (`cargo test`).
- FreeBSD: pendiente (rc.d, devd, sysctl, wpa_supplicant, OSS). Debe devolver `Error::Unsupported` hasta la migración.

| Trait | Qué cubre | Estado |
| --- | --- | --- |
| `Audio` | volumen, silencio, avisos de cambio | hecho |
| `Backlight` | brillo de pantalla | hecho |
| `Power` | batería, reiniciar, apagar | hecho |
| `Network` | qué conexión sale a Internet | hecho |
| `Network` (lista de Wi-Fi, conectar) | hoy `nmcli` directo en `owee-panel/src/pop.rs` | **pendiente** |
| Teclas simuladas, `labwc --exit`, bloqueo | hoy `wtype`/órdenes en `owee-shelld` y `owee-panel` | **pendiente** |
| `Services`, `Sandbox`, `Snapshots`, `Devices` | arranque de servicios, aislamiento de apps, copias, USB/monitores | por diseñar |

## Reglas (se revisan en cada cambio)
1. Solo `owee-pal` usa `#[cfg(target_os)]`.
2. Nada de systemd, D-Bus, udev, NetworkManager, Flatpak, `/proc` o `/sys` fuera de la PAL.
3. Antes de añadir un crate, comprobar que compila para `x86_64-unknown-freebsd`.
4. Rutas del sistema desde una sola tabla de constantes (`/System`, `/Applications`, `~/Library`).
5. Procesos propios se hablan solo con `owee-ipc` (sockets Unix, JSON).
6. Las apps nativas se distribuirán solo como `.app`; `.deb`, Flatpak y AppImage son para software de terceros en OweeLinux.
7. Scripts de la capa portable en `sh` POSIX, sin herramientas exclusivas de GNU.
8. Datos de usuario en `~/` y `~/Library/`.

## Estado de la comprobación en FreeBSD
Aún **no verificado**: falta añadir el objetivo `x86_64-unknown-freebsd` a la compilación (`cargo check -p owee-ipc -p owee-pal --target x86_64-unknown-freebsd`). El panel con GTK no se puede comprobar así: necesita las librerías del sistema.

## Decisiones tomadas
- Shell en **Rust + GTK4** (no Quickshell). La UI propia sobre wgpu queda para más adelante.
- Compositor de la fase 1: **labwc** (existente). El compositor propio (Smithay) queda para después.
- Sistema de solo lectura: **ostree** hoy; ZFS se decide al migrar.
