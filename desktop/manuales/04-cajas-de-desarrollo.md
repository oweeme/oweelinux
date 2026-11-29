# Cajas de desarrollo

El sistema base es de solo lectura: no se instalan programas con `apt` en él. Para programar y para los programas `.deb` existen las **cajas**: un Debian dentro de un contenedor, donde `apt`, `pip`, `cargo` y `npm` funcionan como siempre y **no tocan el sistema**.

## La idea en una frase
Escribes el código donde quieras (tu carpeta personal es la misma dentro y fuera de la caja) y lo **ejecutas dentro de la caja**.

## Crear una caja
```
owee-dev init --with python,rust
owee-dev init --with bash,redes --name lab
```
La lista de lenguajes va **sin espacios**: `python go rust php java ada node bash redes`. La primera vez descarga unos cientos de MB.
También desde Ajustes → **Cajas de desarrollo** (casillas y botón «Crear la caja»).

## Entrar y salir
```
owee-dev enter                 # caja «dev»
owee-dev enter --name lab
exit                           # para salir
```
Dentro, el prompt muestra `📦 nombre`. Así sabes dónde estás.

## ¿Está activa mi caja?
```
owee-dev list
```
**Up** = en marcha; **Exited** = parada (arranca sola al entrar). Ajustes → Cajas de desarrollo también las muestra en «Mis cajas».

## Python con ventanas (GTK o tkinter)
Dentro de la caja:
```
python3 -m venv .venv --system-site-packages
source .venv/bin/activate
sudo apt install python3-tk                 # para tkinter
sudo apt install python3-gi gir1.2-gtk-4.0  # para GTK4
python3 app.py
```
La ventana sale en tu escritorio, con su tema.

## Programas .deb
```
owee-dev deb ~/Descargas/programa.deb
owee-dev remove programa
```
Se instalan en la caja **apps** y aparecen en el lanzador. También con doble clic sobre el `.deb`.

## Comandos
| Orden | Qué hace |
|---|---|
| `owee-dev init` | crea una caja |
| `owee-dev enter` | entra en la caja |
| `owee-dev list` | muestra tus cajas |
| `owee-dev update` | actualiza todas las cajas |
| `owee-dev deb` / `remove` | instala o quita un `.deb` |
| `owee-dev check` | comprueba que todo funciona |
| `owee-dev help` | ayuda en la terminal |

## Si algo falla
- *«owee-dev: lenguaje desconocido»*: la lista lleva un espacio o un nombre mal escrito.
- *«cannot change locale»*: la caja no tiene el idioma de tu sesión; `owee-dev init` lo instala.
- Más en [Solución de problemas](10-problemas.md).
