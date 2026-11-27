# Probar OweeLinux en la HP (y qué comprobar)

Antes de la HP, todo lo que se puede validar en una VM ya está: la ISO arranca con Secure Boot, instala, reinicia y llega al escritorio (probado en QEMU). Lo que sigue es lo que **solo se ve en hardware real**.

## Cómo llegar
1. Construir la ISO: `docs/CONSTRUIR.md` (sección «Construir la ISO de instalación»; ~1 h la primera vez) o usar la última que haya en `~/.cache/oweelinux/OweeLinux.iso`.
2. Grabarla en un USB de 4 GB o más: `tools/usuario/write-usb.sh /dev/sdX OweeLinux.iso` (comprueba antes con `lsblk -o NAME,SIZE,MODEL,TRAN`; el guion se niega a escribir en algo que no sea un USB).
3. Arrancar desde el USB (F9 o Esc en las HP). Menú: **Probar OweeLinux** (en vivo, sin tocar el disco) → **Instalar OweeLinux** → **Modo seguro** (gráficos por software si la pantalla sale negra).
4. **Empieza por «Probar»**: si todo lo de abajo funciona en vivo, instala. Haz copia de lo importante del disco antes de instalar; el asistente de particiones borra lo que le digas.

## Qué comprobar (marca lo que falle)
| Área | Qué probar | Si falla |
|---|---|---|
| Arranque | Secure Boot activado y desactivado; logo con los kois | `tools/usuario/owee-diag.sh` |
| Pantalla | Resolución nativa, brillo (teclas Fn y Ajustes → Pantalla), escala | Modo seguro |
| Wi‑Fi | Red en la barra de arriba: lista, contraseña, conexión; Ajustes → Red | `nmcli device`, `dmesg \| grep -i firmware` |
| Bluetooth | Chip de la barra: encender, emparejar un ratón o auriculares | `bluetoothctl show` |
| Sonido | Altavoces, auriculares, micrófono; teclas de volumen | Ajustes → Sonido |
| Teclado y touchpad | Distribución (Ajustes → Teclado), toque para clic, desplazamiento, gestos | Ajustes → Ratón y touchpad |
| Batería y energía | Porcentaje en la barra, aviso de batería baja, bloqueo y **suspensión** al cerrar la tapa y al despertar | `journalctl -b -u systemd-logind` |
| Cámara | Una app que la use (si hay) | `ls /dev/video*` |
| Discos | Montar un USB (Archivos → Volúmenes), ver el disco interno | `lsblk` |
| Escritorio | Dock, vista de escritorios, bloqueo (Super+L), cambio de idioma y de tema | `/run/user/1000/owee-*.log` |
| Desarrollo | Ajustes → Cajas de desarrollo: crear la caja «dev» y compilar algo (requiere red) | `owee-dev check` |

## Cómo informar de un fallo
`tools/usuario/owee-diag.sh` guarda `~/owee-diag-FECHA.txt` (solo lee; revísalo antes de compartirlo: lleva tu usuario y el nombre del equipo). Añade qué hacías y qué esperabas.

## Lo que falta y no se ha podido probar sin la HP
Wi‑Fi y Bluetooth reales, batería, suspensión, gráficos Intel/AMD, touchpad, teclas Fn, cámara, y el rendimiento en hardware real (la VM usa gráficos por software). Controlador NVIDIA: no incluido (usa nouveau; `OWEE_NVIDIA=1` aún no construye).

## Pruebas añadidas el 27 nov 2026
- [ ] **Cifrado de disco:** instalar con la casilla de cifrar (o `owee-install-disk … --luks`); al arrancar debe pedir la contraseña; reiniciar con la contraseña mal y bien.
- [ ] **Impresión:** Ajustes → Impresoras → Buscar impresoras → Añadir → Página de prueba. Probar USB y de red.
- [ ] **Escáner:** abrir el escáner y escanear una hoja.
- [ ] **Llamadas:** ejecutar `/usr/libexec/owee/owee-diag-llamadas`; llamada de prueba en Jitsi/Meet con cámara y micrófono; compartir pantalla completa y una ventana.
- [ ] **VPN:** importar un `.ovpn` o `.conf` de WireGuard y conectar/desconectar desde Ajustes → VPN.
- [ ] **Llavero:** entrar en una página con contraseña guardada en Firefox y comprobar que no pide la clave del llavero cada vez.
- [ ] **Notificaciones:** `notify-send hola`; abrir la campana; No molestar; Borrar todo.
- [ ] **Centro de control:** Wi-Fi, Bluetooth, teclado en pantalla y lector de pantalla.
- [ ] **Grabación con micrófono real** (MP4, calidad Alta y Ligera).

