# Owee Files — gestor de archivos de OweeLinux

Código en `shell-rs/owee-files/` (Rust + GTK4, sin Qt ni KDE). Se instala en `/usr/libexec/owee/owee-files` y es el programa por defecto para abrir carpetas (`inode/directory`).

## Qué hace
- **Tres vistas** (botones del encabezado): iconos (por defecto), lista (nombre, tamaño, fecha) y columnas, como el Finder de macOS. Se recuerda la elegida en `~/.config/owee/files.json`.
- **Zoom** en el pie de la ventana: cambia el tamaño de los iconos en las tres vistas (64 = 100 %).
- **Dividir** (F3): dos paneles en la misma ventana, cada uno con su historial; F5 copia y F6 mueve lo seleccionado al otro panel. Arrastrar entre paneles mueve; con Ctrl copia.
- **Una sola ventana**: abrir otra carpeta desde otra app o el escritorio navega en el panel activo.
- **Clic como en cualquier otro equipo:** un clic marca y las flechas se mueven; doble clic abre. Quien prefiera abrir con un solo clic lo cambia en Ajustes → Ratón y touchpad → Archivos (se guarda en `~/.config/owee/files.json`, `"open": "single"`).
- **Clic derecho en el fondo vacío:** Pegar, Carpeta nueva, Documento de texto nuevo, Abrir en terminal.
- **Crear y renombrar en el mismo sitio:** una carpeta o un archivo nuevo queda seleccionado con su nombre listo para escribir; F2 hace lo mismo con lo seleccionado, sin abrir ventanas.
- **Miniaturas:** las imágenes y los vídeos (con un ▶) muestran su contenido en la vista de iconos. Se generan con `ffmpeg` en segundo plano y se guardan en `~/.cache/owee/thumbs/`.
- **Propiedades** (clic derecho, Alt+Intro): pestañas General (tipo, tamaño —una carpeta se calcula entera—, fechas, propietario, espacio libre), Permisos (leer, escribir y ejecutar para propietario, grupo y otros) y, en carpetas, Compartir: las publica por SMB con `net usershare` (nombre, comentario, escritura, invitados). Una carpeta compartida lleva una insignia en el icono. Samba va instalado con solo «compartidos de usuario» (`/etc/samba/smb.conf` de fábrica) y `smbd` arranca con el sistema.
- **Red** (barra lateral): las carpetas que se comparten desde este equipo y los equipos de la subred con SMB abierto (se buscan con `nmap`, tarda unos segundos). Abrir uno lo conecta por GVfs y pide usuario y contraseña si hace falta.
- **Pie de la ventana:** con una selección enseña el nombre completo y el peso (con varias, cuántas y el total).
- **Menú del clic derecho**: Abrir, Abrir con, Abrir en terminal, Renombrar (F2), Duplicar (Ctrl+D), Copiar/Cortar/Pegar, Carpeta nueva, Documento de texto nuevo, Color e Icono de la carpeta, Copiar la ruta, Propiedades, Papelera (Supr).
- **Color e icono de carpetas**: se guardan en los metadatos de GVfs (`metadata::owee-color`, `metadata::owee-icon`) y los comparte el escritorio.
- **Servidores**: Conectar a servidor… (sftp, smb, ftp, davs…) por GVfs; los montajes aparecen en la barra lateral.
- **Aplicaciones**: carpeta virtual con todas las aplicaciones instaladas (sistema y Flatpak), con buscador. Es el primer paso de la estructura estilo Apple (`/Applications`).
- **Equipo** para un usuario normal no muestra las carpetas del sistema (`bin`, `etc`, `usr`, `var`…).
- El tema se recarga solo cuando Ajustes → Apariencia reescribe `~/.config/gtk-4.0/gtk.css`, y el tema de iconos (claro/oscuro) sigue al de los colores.

## Teclado
Se puede usar entero sin ratón (guion de prueba en [`PRUEBA-TECLADO.md`](PRUEBA-TECLADO.md)). Flechas mueven (en columnas, → entra y ← vuelve) · Intro abre · Retroceso o Alt+↑ sube · Alt+←/→ historial · Ctrl+Mayús+N carpeta nueva · Ctrl+Alt+N documento nuevo · F2 renombrar · Supr papelera · Ctrl+C/X/V copiar, cortar, pegar · Ctrl+D duplicar · Ctrl+A seleccionar todo · Alt+Intro propiedades · Ctrl+H ocultos · F3 dividir, Tab cambia de panel, F5/F6 copiar/mover al otro panel. Todos están explicados en Ajustes → Atajos de teclado.

## Pruebas sin pantalla
`shell-rs/build.sh` compila; para ver la ventana basta labwc con `WLR_BACKENDS=headless` dentro del contenedor `owee-shell-rs` y `grim` (ver los guiones usados en el desarrollo).
