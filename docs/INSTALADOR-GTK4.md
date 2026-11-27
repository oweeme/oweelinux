# Instalador propio en GTK4 (plan)

Hoy se instala con **Calamares**, que es Qt: arrastra Qt a la imagen de instalación y choca con la regla del proyecto (todo GTK4, sin Qt ni KDE). Este documento deja el plan para sustituirlo **cuando lo demás esté estable**; no se ha empezado a escribir código.

## Qué hace hoy el instalador (y no cambia)
Calamares solo particiona, formatea y monta; el trabajo real lo hacen guiones propios que no dependen de Qt:
- `desktop/installer/owee-install-deploy`: copia y despliega la versión ostree, escribe `fstab`, kargs (incluye `rd.luks.uuid` si el disco está cifrado) y el menú de GRUB.
- `desktop/installer/owee-install-efi`: cargador UEFI (shim + GRUB firmados).
- `desktop/installer/owee-install-disk`: lo mismo sin interfaz (`--luks` para disco cifrado).
Un instalador GTK4 solo tendría que sustituir las **pantallas** y la **partición**, y llamar a esos mismos guiones.

## Diseño propuesto
- Programa `owee-installer` (Rust + GTK4, como el resto del escritorio), que corre en la sesión `owee-installer-session` como root (polkit/ejecución directa en el medio vivo).
- Pantallas: Bienvenida → Disco (lista de discos con `lsblk -J`, borrar todo / usar espacio libre / elegir `/home` aparte) → Cifrado (casilla «Cifrar el disco» y contraseña con medidor de fuerza) → Resumen con lo que se va a borrar → Progreso → Fin (reiniciar).
- Partición con `sfdisk` y `cryptsetup`, igual que `owee-install-disk`; nada de libparted.
- Progreso: el guion escribe líneas `owee-install: …` y la interfaz las muestra (barra y texto).
- Idioma y accesibilidad desde el principio (Orca y teclado en pantalla en el medio vivo).

## Por qué esperar
- Calamares ya cubre los casos raros (discos con Windows, particionado manual) y está probado.
- El riesgo está en el borrado de discos: cada línea nueva de ese código necesita pruebas en máquinas virtuales con discos distintos (vacío, con Windows, NVMe, SATA).
- Antes hay que cerrar: prueba en el HP real, cifrado probado de punta a punta y servidor de actualizaciones.

## Hecho previo
`owee-install-disk` ya instala sin Calamares (con o sin LUKS), y es la base del instalador nuevo.
