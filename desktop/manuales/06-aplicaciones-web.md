# Aplicaciones web

Cualquier sitio web puede ser una aplicación con su **propia ventana, su icono en el lanzador y su propia sesión** (lo que otros llaman PWA), sin límites.

## Crear una
Ajustes → **Aplicaciones web**: escribe la dirección (y un nombre, si quieres), elige el motor y pulsa **Crear aplicación**. En la terminal:
```
owee-webapp create --name Tienda --url mi-tienda.com
```
Busca el icono del propio sitio; si no lo encuentra, dibuja la inicial.

## Qué motor elegir
- **Chromium:** el más compatible. Úsalo para Google Meet, Docs y webs complejas.
- **Epiphany:** el más ligero. Va bien para webs sencillas.

## Administrar
`owee-webapp list` muestra las que tienes; `owee-webapp remove ID` quita una (con su sesión). También desde Ajustes → Aplicaciones web (**Abrir** y **Quitar**).

## Firefox
Firefox es el navegador por defecto, pero **no sabe instalar PWA**. Por eso existe esta herramienta.
