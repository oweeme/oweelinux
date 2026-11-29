# Terminal

Se abre con **Ctrl+Alt+T** o **Super+Intro** y siempre es una ventana nueva, también en el mismo escritorio.

## Pestañas y ventanas
- **Ctrl+Mayús+T** pestaña nueva; **Ctrl+Mayús+W** la cierra; **Ctrl+Mayús+N** ventana nueva.
- **Ctrl+Re Pág / Av Pág** cambia de pestaña; **Ctrl++** y **Ctrl+-** cambian el tamaño de la letra.
- **Ctrl+Mayús+C / V** copian y pegan.

## El prompt
- Muestra tu usuario, la carpeta y, dentro de un repositorio, la **rama de git** (✱ si hay cambios sin guardar).
- Si una orden falla, sale en rojo: `❯ ✗ 127 · no existe esa orden`. El número es el **código de salida** (0 = bien). Los más habituales: 1 error, 2 uso incorrecto, 126 sin permiso, 127 la orden no existe, 130 interrumpida con Ctrl+C.
- Dentro de una caja de desarrollo verás delante `📦` y su nombre.

## Colores y atajos
`ls` ordena las carpetas primero y las colorea. Alias útiles: `ll` y `la` (lista larga), `..` (subir), `gs` (git status), `ports` (puertos abiertos), `myip` (tus direcciones), `headers` (cabeceras HTTP de una web).

## Editores
- **micro archivo** es el editor para programar: **Ctrl+S** guarda, **Ctrl+Q** sale, **Ctrl+G** ayuda, ratón y colores incluidos. También `edit archivo`.
- **nano** sigue ahí: **Ctrl+O** guarda, **Ctrl+X** sale.

## Herramientas incluidas
git, curl, wget, jq, ssh, rsync, tmux, htop, tree, less. Para red: `dig`, `mtr`, `ping`, `traceroute`, `whois`, `ip`, `ss`, `lsof`, `nmap`, `tcpdump`, `telnet`, `nc`, `openssl` (mira [Red y seguridad](09-red-y-seguridad.md)).
