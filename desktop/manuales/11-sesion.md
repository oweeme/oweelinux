# Inicio de sesión y recuperar ventanas

## Aplicaciones al iniciar
Ajustes → **Inicio de sesión** → **Aplicaciones al iniciar**: añade cualquier aplicación (o tu propio programa) y se abrirá sola al entrar al escritorio. Quita la que no quieras. Para un programa tuyo, créale un lanzador `.desktop` o elige un script.

## Recuperar lo que tenías abierto
Si el equipo se apaga de golpe (corte de luz, bloqueo), al volver a entrar OweeLinux puede **volver a abrir las aplicaciones** que estaban en pantalla. Se activa en Ajustes → **Inicio de sesión**: «Recuperar las aplicaciones tras un cierre inesperado».

Qué hace exactamente:
- Cada medio minuto anota qué aplicaciones y en qué escritorio estaban abiertas.
- Si el cierre fue normal (apagar o cerrar sesión), no hace nada.
- Si fue inesperado, al entrar vuelve a abrirlas.

Qué **no** puede hacer: recuperar lo que una aplicación no había guardado. Eso depende de la aplicación:
- **Firefox** y **LibreOffice** recuperan sus pestañas y documentos solos.
- **Editor de texto** guarda borradores.
- En programas sin recuperación, **guarda con frecuencia** (Ctrl+S).
