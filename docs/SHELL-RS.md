# Shell de OweeLinux en Rust + GTK4 (`shell-rs/`)

Estado: **etapa 2 en curso** (14 nov 2026): ventanas, escritorios, volumen, brillo y red: lista, activar y cerrar ventanas funcionan en labwc sin pantalla (`shell-rs/prueba.sh`). Sustituye poco a poco al shell en Python de `desktop/shell/`. Nada de esto está aún en la imagen.

## Por qué
Python añade ~23 MB por proceso y ~0,9 s de arranque (medido, `docs/ESCRITORIO.md`). Rust + `gtk4-rs` cuesta ≈ GTK4 puro (13 MB).
El objetivo es un escritorio **ligero, rápido y práctico**, con filosofía Unix: piezas pequeñas, scriptables, aisladas.

## Piezas
```
labwc (compositor, se queda)
  └─ owee-shelld   demonio: estado y órdenes por socket Unix ($XDG_RUNTIME_DIR/owee/shell.sock, JSON por línea)
       ├─ owee          CLI (como swaymsg): ping | status | windows [--json] | activate ID | close ID | desktops | desktop N | state | volume N | mute | brightness N
       └─ owee-panel    panel GTK4 + layer-shell: lanzador con búsqueda, escritorios virtuales, ventanas abiertas, red, brillo, volumen, hora, batería, fecha
owee-ipc  biblioteca común: protocolo y cliente con tiempo límite de 2 s
Aplicaciones propias (GTK4, sin demonio): owee-files (archivos) · owee-dock · owee-term (terminal) · owee-shot (capturas y grabación)
```

## Reglas de diseño (anti-cuelgues)
1. Un solo hilo de interfaz por proceso; nada bloquea (D-Bus y sockets siempre con tiempo límite).
2. Sin sondeos por segundo: el reloj se despierta una vez por minuto, alineado al reloj; la batería se lee de `/sys` en ese mismo tick.
3. El demonio lee como máximo 64 KiB por petición: un cliente malo no hace crecer la memoria.
4. Cada pieza será un servicio de usuario con `MemoryMax` y `Restart=on-failure`.
5. Los widgets de usuario serán **ejecutables que imprimen JSON** (como i3blocks), no código dentro del panel: si uno falla, el panel sigue.

## Compilar
```bash
shell-rs/build.sh          # contenedor Debian 13; resultado en shell-rs/target/release/
```

## Pendiente (en este orden)
1. Panel: minimizar/maximizar, ventanas por escritorio (labwc 0.8.3 no dice en qué escritorio está cada ventana), bandeja (StatusNotifierItem), volumen y red (zbus).
3. Switcher (Alt+Tab) y vista general; notificaciones; OSD; lanzador a pantalla completa.
4. Mover colores a un archivo de tokens compartido con Ajustes (hoy están fijos en `owee-panel/src/main.rs`).
5. Medir Pss/arranque contra `owee_panel.py` en hardware real.

## Cómo funcionan las ventanas
`owee-shelld` tiene un hilo Wayland que duerme en `poll()` (cero consumo en reposo) y recibe `wlr-foreign-toplevel-management`. Solo cuando la lista cambia, escribe una línea a los suscriptores (`Watch`); un suscriptor lento se descarta. El panel mantiene un hilo suscrito y reintenta cada 3 s si el demonio no está. Si el compositor no está aún, el demonio reintenta cada 2 s.
Medido (labwc sin pantalla, render por software): panel 29 MB y demonio 2,4 MB de Rss.
`Cargo.lock` fija `wayland-protocols` a 0.32.12 porque la 0.32.13 pide Rust 1.86 y Debian 13 trae 1.85.

## Cambios en la base por los reinicios (13 nov 2026)
- `RuntimeWatchdogSec` de 30 s a 180 s (`overlay-owee.sh`, `publish.sh`): 30 s reiniciaba equipos que solo estaban lentos por falta de memoria. Sigue rescatando cuelgues reales.
- `Storage=persistent` en journald: el registro del arranque anterior sobrevive a un reinicio.
- Servicio `owee-memlog` (cada 15 s: memoria libre, compartida, swap, presión y los 3 procesos mayores): tras un reinicio, `journalctl -b -1 -t owee-mem`.
- **Sin verificar:** no se ha construido ni probado la imagen con esto; la causa de fondo de los GB «compartidos» sigue sin identificar.

## Hoja de ruta por etapas (objetivo: sin Python en la interfaz)
Cada etapa sustituye a su equivalente en Python solo cuando está probada; mientras, el sistema sigue funcionando con lo que hay. Python sigue instalado como paquete de la base (apt lo usa) y las apps/widgets de usuarios pueden estar en cualquier lenguaje; lo que sale es Python **como lenguaje de la interfaz propia**.
| Etapa | Piezas | Estado |
|---|---|---|
| 1 | demonio, CLI, panel: ventanas, escritorios, lanzador, reloj, batería | en curso (ventanas ✅ escritorios ✅) |
| 2 | volumen ✅, brillo ✅, red (estado) ✅; falta: bandeja (StatusNotifierItem), lista de redes WiFi con contraseña, Bluetooth, batería por UPower | en curso |
| 3 | Alt+Tab, vista general, notificaciones, OSD, lanzador a pantalla completa | pendiente |
| 4 | bloqueo, protector de pantalla, asistente de primer arranque | pendiente |
| 5 | Ajustes, apps propias (calculadora, calendario, capturadora, monitor) | pendiente |
| 6 | quitar `desktop/shell/*.py` de la imagen y de las pruebas | pendiente |

## Escritorios virtuales
labwc 0.8.3 no tiene protocolo de escritorios ni orden externa para cambiarlos. `owee-shelld` hace lo mismo que el panel en Python: «pulsa» Super+Alt+F<N> con `wtype` (teclado virtual), y los atajos de rc.xml llaman a `owee-desktop`, que ahora además avisa al demonio (`owee note-desktop N`) para que lo anote y lo difunda a los suscriptores. El panel dibuja los números, resalta el activo y cambia con la rueda del ratón. El número de escritorios sale de `<number>` en rc.xml.

## Volumen, brillo y red (etapa 2)
- **Un solo estado, un solo flujo de eventos:** el demonio guarda el último evento de cada tipo (`Windows`, `Desktops`, `Audio`, `Brightness`, `Network`) y a quien se suscribe le envía todos al empezar y luego solo los que cambian. `owee state` los muestra.
- **Volumen:** `wpctl` lee y cambia; `pactl subscribe` (pipewire-pulse) avisa de cambios sin sondear. En el panel: rueda cambia de 5 en 5, clic silencia.
- **Brillo:** sysfs (`/sys/class/backlight`, escribible por el grupo `video`); nunca baja del 1 %. Solo aparece si hay retroiluminación. Variable `OWEE_BACKLIGHT_DIR` para pruebas.
- **Red:** NetworkManager por D-Bus con `zbus` (hilo propio, solo se despierta con `PropertiesChanged`). Hoy solo muestra el estado (WiFi/cable/sin red y el nombre en el tooltip); elegir red y contraseña sigue en el widget Python `10-red.py`.
- **Versiones de Rust:** `.cargo/config.toml` hace que cargo elija versiones de dependencias compatibles con el Rust de Debian 13 (1.85), así que ya no hay que fijarlas a mano.
- **Probado** en labwc sin pantalla con `wpctl`/`pactl` simulados (`shell-rs/mock/`), un directorio de retroiluminación falso y NetworkManager real sin dispositivos (estado «sin red»). **Sin probar:** WirePlumber y WiFi/cable reales; el icono de red sin conexión salió roto en la captura del contenedor (puede ser el tema de iconos del contenedor).
- Memoria medida (labwc sin pantalla): panel 30 MB, demonio 3,9 MB de Rss.

## Ventanitas del panel y tema (14 nov 2026)
- **Popovers:** clic en hora/fecha → calendario; volumen y brillo → deslizador (el volumen, además, «Silenciar / activar»; mover el deslizador con el silencio puesto lo quita); red → conexión actual, WiFi visibles y contraseña para redes nuevas (usa `nmcli`, la clave viaja como argumento como en el widget de Python). Al abrir el de volumen se relee el estado real (`owee refresh`).
- **El panel sigue el tema de Ajustes:** lee los `@define-color` de `~/.config/gtk-4.0/gtk.css` (los mismos que usan las apps GTK) y se recolorea solo al cambiar el tema; elige iconos `Owee` u `Owee-Light` según la luminosidad del fondo.
- **Temas OweeKoi:** `Tinta` (oscuro: fondo #2d2a2c, texto crema #ece6d6, acento lima #93cf9b) y `Papel` (claro: #f2eee2, texto #252223, acento #488c54), con la paleta de https://oweeme.github.io/oweekoi/ (`v2/herramientas/paleta.py`). Están en `desktop/shell/owee_config.py` y salen en Ajustes → Apariencia.
- **Pendiente del estilo OweeKoi:** tipografía Inter, radios de 12 px, halo de ondas en menús, protector y bloqueo con ese diseño.

## Barra de tareas y ventana maximizada (14 nov 2026)
- **Solo iconos y agrupadas:** cada aplicación es un icono; con varias ventanas se agrupan en un botón con el número y una ventanita para elegir cuál traer al frente. La barra ya no empuja la hora ni los chips.
- **Maximizada:** con una ventana maximizada en primer plano, el panel se pega a los bordes (márgenes 0, sin esquinas redondas, línea inferior). Limitación: labwc 0.8.3 no dice en qué escritorio está cada ventana, así que cuenta la ventana activa.
- **Silencio:** el icono pasa a silencio, el texto dice «silencio» y el botón de la ventanita cambia entre «Sonido activo · pulsa para silenciar» y «Silenciado · pulsa para activar el sonido». En la VM la salida es virtual (Dummy Output) y puede no reflejar el silencio real: confirmar en hardware.

> **Nota (27 nov 2026):** el capturador de este apartado (`owee-capture`) no está en el repositorio; lo sustituye `owee-shot`, descrito al final de este documento. Se deja el texto como referencia del diseño.

## Capturador y grabador nativos: owee-capture (14 nov 2026)
Crate `shell-rs/owee-capture` (Rust + GTK4 + `wlr-screencopy`, sin portal, sin PipeWire y sin Qt). Sustituye a la Capturadora en Python y a OweeCapture para capturas y grabación.
- **Captura:** `owee-capture` (zona + editor), `--full` (pantalla completa + editor), `--now` (guarda y copia sin abrir nada), `--region X,Y,W,H` (zona fija, para scripts). Editor: lápiz, resaltador, flecha, rectángulo, pixelar, 5 colores, 3 grosores, deshacer, Intro = guardar y copiar. Guarda en `Imágenes/Capturas/`, copia con `wl-copy`, avisa con `notify-send`.
- **Grabación:** `owee-capture --record [--full] [--audio system|mic|none]`. Es un interruptor: la misma orden para y cierra bien el archivo. Elige zona con el mismo selector (Intro = pantalla completa), lanza `wf-recorder` (H.264, yuv420p, `preset=veryfast`, `crf=26`) dentro de `systemd-run --user --scope` con `MemoryMax=40%` y `MemorySwapMax=0` (en una prueba real, grabar con varias apps llenó la memoria y reinició el equipo: el grabador no debe arrastrar al resto), lo vigila y avisa al terminar o fallar. Guarda en `Vídeos/Grabaciones/`. Mientras graba, el panel muestra un botón rojo con el tiempo; pulsarlo para.
- **Atajos (labwc):** `Print` zona · `Mayús+Print` pantalla completa con editor · `Ctrl+Print` pantalla completa al instante · `Super+Alt+R` grabar pantalla · `Super+Alt+Mayús+R` grabar zona. Presentación y cámara siguen apuntando a OweeCapture (Python).
- **Probado** en labwc sin pantalla (`prueba-capture.sh`, `prueba-grabar.sh`): vídeo H.264 1280×720 real (ffprobe), indicador en el panel, parar con la misma orden. **Sin probar:** audio del sistema, grabar una zona con ratón (el selector se ve pero el arrastre automático es poco fiable), varios monitores, hardware real.
- **Pendiente:** modo presentación nativo (dibujar encima, zoom, halo del cursor), texto en anotaciones, mover/redimensionar la zona, aceleración por GPU (VAAPI) en la grabación.

### Modo presentación nativo (14 nov 2026)
`owee-capture --present` (Super+Alt+P): superposición transparente a pantalla completa con una barra abajo: lápiz, resaltador, flecha, rectángulo, **puntero láser** (rastro rojo que se apaga solo), 5 colores, grosor, deshacer, borrar todo, **zoom** y «usar el escritorio».
- **Modos:** *dibujar* (la superposición recibe el ratón y el teclado: P/H/A/R/L eligen herramienta, 1–5 colores, Supr borra, Ctrl+Z deshace, Z zoom, Esc pasa al escritorio); *usar el escritorio* (los clics atraviesan la superposición —región de entrada solo en la barra—; los dibujos siguen visibles); *zoom* (captura fresca con `wlr-screencopy`, se amplía 2,5× alrededor del puntero, el ratón recorre la pantalla, la rueda cambia el aumento, clic o Esc salen).
- **Una sola instancia** (GApplication por el bus de sesión): `owee-capture --present` alterna dibujar/escritorio; `stop`, `clear`, `zoom`, `draw`, `pass` se envían a la que está en marcha. Atajos: Super+Alt+P alternar · Super+Alt+Mayús+P terminar · Super+Alt+Z zoom · Super+Alt+X borrar.
- **Límite de labwc:** un cliente no recibe la posición del puntero fuera de su superficie, así que el halo del cursor solo se ve mientras se dibuja o con zoom, y no hay resaltado de clics sobre otras apps (OweeCapture en KDE lo hacía con scripts de KWin). La barra sale en las grabaciones.
- Probado en labwc sin pantalla (`prueba-presentar.sh`): dibujo, zoom con paneo, paso al escritorio (el puntero vuelve a ser el de la terminal) y `stop`.

## owee-pal: capa de plataforma (22 nov 2026)
Crate `shell-rs/owee-pal`: audio, brillo, batería/energía y estado de red detrás de traits, con backend Linux y `mock`. `owee-shelld` y `owee-panel` ya hablan con la PAL. Detalle y reglas en [`PORTABILIDAD.md`](PORTABILIDAD.md).

## Dock y barra superior
Ver `docs/DOCK.md` (Dock flotante que se oculta solo, posiciones, escritorios independientes, qué es portable) y `docs/OWEE-FILES.md` (gestor de archivos).

## Terminal, capturador y grabador propios (27 nov 2026)

### owee-term (`shell-rs/owee-term`)
Terminal GTK4 + VTE con **pestañas** y **varias ventanas** a la vez (`NON_UNIQUE`: cada ejecución es una ventana más, también en el mismo escritorio). Colores y fuente salen del tema de Ajustes (`~/.config/gtk-4.0/gtk.css`). Se lanza con `/usr/libexec/owee/owee-terminal` (recurre a `foot` si falta VTE). Atajos: Ctrl+Mayús+T pestaña, Ctrl+Mayús+W cerrar, Ctrl+Mayús+C/V copiar y pegar, Ctrl+Mayús+N ventana nueva, Ctrl++ y Ctrl+- zoom, Ctrl+Re Pág/Av Pág cambia de pestaña; Ctrl+Alt+T y Súper+Intro abren una terminal nueva desde labwc.
Entorno de desarrollo listo (`desktop/session/owee-bashrc`, cargado desde `bash.bashrc`): prompt de dos líneas con rama de git, `ls` con carpetas primero y colores (carpetas en negrita turquesa, programas en verde, comprimidos en rojo…), alias de red (`ports`, `myip`, `route`, `headers`) y `micro` como editor (`edit`).
Herramientas incluidas (`packages-plasma.txt`): nano, micro, vim-tiny, less, tree, htop, tmux, git, curl, wget, jq, ssh, rsync; red y seguridad: dig, mtr, ping, traceroute, whois, ifconfig, ip, ss, lsof, nmap, tcpdump, telnet, nc, openssl. `nmap` y `tcpdump` piden `sudo`; `ping` funciona sin privilegios (`net.ipv4.ping_group_range`).

### owee-shot (`shell-rs/owee-shot`)
Capturador y grabador (GTK4 + `grim`, `slurp`, `wl-copy`, `wf-recorder`, `ffmpeg`).
- **Capturas:** `owee-shot --full` (Impr. Pant.), `--region` (Mayús+Impr. Pant.), sin argumentos abre la ventana con retraso y grabación (Súper+Mayús+S). Guarda en `Imágenes/Capturas/` y copia al portapapeles. Se abre el **editor**: rectángulo, círculo, flecha, línea, lápiz, resaltador, texto, números de paso, pixelar y tachar (para ocultar claves), recortar, 6 colores, grosor, deshacer/rehacer; Guardar reemplaza el archivo con la versión anotada.
- **Grabación** (`--record`, Súper+Mayús+R, es un interruptor): pantalla completa, sin la barra superior o una región; audio del micrófono, del sistema o ninguno; formato MP4 (H.264+AAC), WebM o GIF; calidad Alta, Media o Ligera (720p, para WhatsApp/Telegram). Mientras graba, el panel muestra un punto rojo que parpadea (el tiempo sale al pasar el ratón); pulsarlo detiene. Guarda en `Vídeos/Grabaciones/`. Se avisa al panel con `SetRecording` de `owee-ipc`.
- **Sin probar:** el micrófono y el audio del sistema (la VM no los tiene), varios monitores y hardware real. Una limitación conocida: wlr-screencopy incluye el panel, así que el indicador rojo sale en el vídeo si se graba la pantalla completa.

### Archivos
Ver [`OWEE-FILES.md`](OWEE-FILES.md): clic y doble clic configurables, renombrar en el mismo sitio, miniaturas, propiedades con permisos y compartir por SMB, vista de Red y teclado completo.

### Notificaciones y centro de control (27 nov 2026, `owee-panel/src/notif.rs`)
- **Campana:** historial de notificaciones (de `makoctl history`, las últimas 30) con «Borrar todo» y el interruptor **No molestar** (modo `silencio` de mako).
- **Centro de control** (engranaje): interruptores de Wi-Fi (`nmcli radio wifi`), Bluetooth (`bluetoothctl power`) y No molestar; accesibilidad (teclado en pantalla `wvkbd`, lector de pantalla Orca); accesos rápidos a Captura, Grabar, Bloquear y Ajustes. El estado real se lee al abrirlo. Todo lo externo se llama en otro hilo.
- **Ajustes:** páginas nuevas *VPN* (NetworkManager: OpenVPN, WireGuard, Cisco, OpenConnect; importar `.ovpn` / `.conf` / `.pcf`), *Impresoras* (CUPS: añadir sin controlador, página de prueba, escáner) y *Accesibilidad* (Orca, cursor grande al reiniciar sesión, menos animaciones, teclado en pantalla).
- **Llamadas y compartir pantalla:** portales (`oweelite-portals.conf`: pantalla por `wlr`, llavero por `gnome-keyring`), PipeWire/WirePlumber y Firefox con captura por PipeWire; `/usr/libexec/owee/owee-diag-llamadas` comprueba todo y dice qué falla. **Sin probar con Meet, Zoom o Teams.**

### Aplicaciones web propias (27 nov 2026, `desktop/shell/owee_webapp.py`)
Convierte cualquier sitio en una aplicación con ventana, icono y perfil propios, **sin depender de que el navegador permita instalar PWA** (Firefox de escritorio no puede). Ajustes → Aplicaciones web, o en terminal: `owee-webapp create --name X --url https://… [--engine chromium|epiphany] [--icon archivo]`, `list`, `remove ID`.
- Crea un lanzador `~/.local/share/applications/owee-webapp-ID.desktop` (aparece en el lanzador y se puede fijar al dock) y un perfil aparte en `~/.local/share/owee/webapps/ID/` (sesión, cookies y datos independientes). El icono se busca en el sitio (apple-touch-icon o favicon); si no hay, se dibuja la inicial.
- Motores: **Chromium** (`--app`, el más compatible: Meet, Docs…) y **Epiphany** (`--application-mode`, WebKitGTK, el más ligero). Chromium arranca con Wayland nativo y captura de pantalla por PipeWire (`/etc/chromium.d/owee`) y con políticas en `/etc/chromium/policies/managed/owee.json` (sin sesión de Google ni métricas); ahí mismo se puede preinstalar aplicaciones para todos con `WebAppInstallForceList`.
- Firefox sigue siendo el navegador por defecto.
- **Probado:** crear, listar y quitar (con un perfil temporal). **Sin probar:** abrir una aplicación real de Chromium/Epiphany en la imagen, y la descarga de iconos con red.


### Manuales, aplicaciones al iniciar y recuperar ventanas (28 nov 2026)
- **Manuales** (`desktop/shell/owee_help.py`, `desktop/manuales/*.md`): aplicación GTK4 que muestra los manuales del sistema en Markdown (títulos, listas, tablas, bloques de código, enlaces entre manuales) con buscador de texto completo. Super+F1, el lanzador («Manuales») o `owee-help [tema]`. Para añadir un manual basta dejar un `.md` en `/usr/share/owee/manuales/`. Probado con una captura sin pantalla.
- **Aplicaciones al iniciar** (`owee_session.py autostart`, Ajustes → Inicio de sesión): abre los lanzadores de `~/.config/autostart` (solo los del usuario; respeta `Hidden`, `OnlyShowIn` y el retraso). Se pueden añadir aplicaciones del lanzador o cualquier programa o guion.
- **Recuperar ventanas** (`owee_session.py save|restore`): cada 30 s anota qué aplicaciones hay abiertas y en qué escritorio (`owee windows --json`). `owee-run-labwc` borra la marca `~/.local/state/owee/session-running` solo si labwc termina con normalidad; si al entrar la marca sigue puesta, la sesión anterior acabó de golpe y se vuelven a abrir las aplicaciones, escritorio por escritorio. Modos en Ajustes: tras un cierre inesperado (por defecto), siempre o nunca. Probado con simulaciones; **sin probar con un corte real**. Límites: no recupera lo que una aplicación no había guardado (eso lo hacen Firefox, LibreOffice o el Editor de texto por su cuenta), no restaura el tamaño ni la posición de las ventanas, y un apagado forzado tras agotar el tiempo del sistema puede tomarse por un cierre inesperado (se reabrirían las aplicaciones sin necesidad).
