# Dock y barra superior

Código: `shell-rs/owee-dock/` (Rust + GTK4 + `gtk4-layer-shell`). Se lanza desde `owee-lite-start` bajo `owee-keep` (que lo relanza si se cae) y se configura en **Ajustes → Dock** o en `~/.config/owee/dock.json`.

## Qué hace
- **Flota encima de las ventanas** (capa `top` de layer-shell, zona exclusiva 0): no ocupa espacio ni empuja a las ventanas maximizadas.
- **Se oculta solo**: una ventana mínima (4 px) en el borde de la pantalla detecta el puntero y hace subir el Dock con una animación; al salir, baja a los 650 ms (no baja mientras hay un menú abierto).
- **Posición**: abajo, izquierda o derecha (`"position"`). Al cambiarla el Dock se reinicia solo en el borde nuevo.
- **Aplicaciones fijadas y abiertas**: las fijadas (`"pinned"`, ids de `.desktop`) van primero; las abiertas que no están fijadas, después de un separador. Puntito bajo el icono: gris = abierta, color de acento = ventana activa.
- **Escritorios independientes**: el Dock solo marca como abiertas las ventanas del escritorio actual. Pulsar una app que no tiene ventana *aquí* abre una nueva (Archivos usa `--new-window`); las aplicaciones de una sola ventana (Ajustes, la tienda) te llevan a donde ya están.
- **Lupa** al pasar el puntero (`"magnify"`), con tamaños que se acercan suavemente a su objetivo; los centros se calculan sobre la disposición sin ampliar y relativos al centro de la ventana, para que los iconos no tiemblen cuando el Dock crece.
- **Rebote** del icono mientras arranca una aplicación (hasta que aparece su ventana, máximo 4 s).
- **Clic derecho**: abrir, ventanas abiertas, mantener o quitar del Dock, cerrar todas. **Arrastrar** reordena (o fija una app abierta).
- El marco se adapta al contenido; si se hace más pequeño, el Dock se vuelve a mostrar para tomar el tamaño nuevo (GTK no achica una superficie ya mostrada).

`dock.json`: `enabled`, `autohide`, `magnify`, `size` (32–96), `position` (`bottom|left|right`), `pinned`.

## Barra superior (`owee-panel`)
Menú **Owee** (lanzador), escritorios, reloj y estados (red, Bluetooth, brillo, volumen, batería, sesión) y la bandeja de iconos. Con el Dock activo ya no repite las ventanas abiertas. Se pega a los bordes (sin huecos ni esquinas) mientras haya cualquier ventana maximizada en el escritorio actual.

## Cómo está repartido (y por qué es portable)
| Pieza | Habla con | Es específica de… |
|---|---|---|
| `owee-dock`, `owee-panel` | `owee-ipc` (socket Unix) para ventanas y escritorios; GTK4 y layer-shell | nada de Linux: cualquier compositor Wayland con `wlr-layer-shell` (labwc, sway, niri, también en FreeBSD) |
| `owee-shelld` | el compositor (`wlr-foreign-toplevel`) y, para cambiar de escritorio o mover ventanas, atajos de labwc simulados con `wtype` | **labwc**: es la única pieza atada a un compositor; el día que haya compositor propio (OweeOS) se sustituye por su API directa |
| `owee-pal` | NetworkManager, PipeWire, sysfs, systemd… detrás de *traits* | un backend por sistema (Linux hoy, FreeBSD mañana) |

Reglas del proyecto (ver `docs/PORTABILIDAD.md`): nada fuera de `owee-pal` toca servicios del sistema; el Dock y el panel no tienen `cfg(target_os)`.

## Lo que no se puede hacer con labwc
Animaciones de ventanas (efecto «genio» al minimizar o abrir, transiciones entre escritorios): las dibuja el compositor y labwc no las tiene. Es uno de los motivos del compositor propio (fase de Smithay).
