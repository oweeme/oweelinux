# Owee Files — gestor de archivos de OweeLinux

Código en `shell-rs/owee-files/` (Rust + GTK4, sin Qt ni KDE). Se instala en `/usr/libexec/owee/owee-files` y es el programa por defecto para abrir carpetas (`inode/directory`).

## Qué hace
- **Tres vistas** (botones del encabezado): iconos (por defecto), lista (nombre, tamaño, fecha) y columnas, como el Finder de macOS. Se recuerda la elegida en `~/.config/owee/files.json`.
- **Zoom** en el pie de la ventana: cambia el tamaño de los iconos en las tres vistas (64 = 100 %).
- **Dividir** (F3): dos paneles en la misma ventana, cada uno con su historial; F5 copia y F6 mueve lo seleccionado al otro panel. Arrastrar entre paneles mueve; con Ctrl copia.
- **Una sola ventana**: abrir otra carpeta desde otra app o el escritorio navega en el panel activo.
- **Menú del clic derecho**: Abrir, Abrir con, Abrir en terminal, Renombrar (F2), Duplicar (Ctrl+D), Copiar/Cortar/Pegar, Carpeta nueva, Documento de texto nuevo, Color e Icono de la carpeta, Copiar la ruta, Propiedades, Papelera (Supr).
- **Color e icono de carpetas**: se guardan en los metadatos de GVfs (`metadata::owee-color`, `metadata::owee-icon`) y los comparte el escritorio.
- **Servidores**: Conectar a servidor… (sftp, smb, ftp, davs…) por GVfs; los montajes aparecen en la barra lateral.
- **Aplicaciones**: carpeta virtual con todas las aplicaciones instaladas (sistema y Flatpak), con buscador. Es el primer paso de la estructura estilo Apple (`/Applications`).
- **Equipo** para un usuario normal no muestra las carpetas del sistema (`bin`, `etc`, `usr`, `var`…).
- El tema se recarga solo cuando Ajustes → Apariencia reescribe `~/.config/gtk-4.0/gtk.css`, y el tema de iconos (claro/oscuro) sigue al de los colores.

## Teclado
Flechas (columnas: → entra, ← vuelve) · Retroceso sube · Alt+←/→ historial · F2 renombrar · F3 dividir · F5/F6 copiar/mover al otro panel · Ctrl+C/X/V/D · Ctrl+H ocultos · Ctrl+Mayús+N carpeta nueva · Supr papelera.

## Pruebas sin pantalla
`shell-rs/build.sh` compila; para ver la ventana basta labwc con `WLR_BACKENDS=headless` dentro del contenedor `owee-shell-rs` y `grim` (ver los guiones usados en el desarrollo).
