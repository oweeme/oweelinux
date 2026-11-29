# Solución de problemas

## «✗ 127 · no existe esa orden»
La orden no existe o está mal escrita. Revisa las mayúsculas y que el programa esté instalado. Para herramientas de desarrollo, usa una [caja](04-cajas-de-desarrollo.md).

## Un comando largo se pisa en la terminal
Pasa dentro de una caja sin el idioma de tu sesión. Instálalo con `owee-dev init` (repetirlo es seguro).

## Las banderas o letras salen como cuadros en una aplicación de una caja
Cierra la sesión y vuelve a entrar: el sistema le dice a la caja dónde están las fuentes.

## La ventana de una aplicación tiene botones distintos
Firefox y Chromium dibujan los suyos y se ajustan al estilo de Owee. Algunas aplicaciones con barra de título propia (por ejemplo, hechas con Tauri) no se pueden cambiar desde el sistema.

## No hay sonido o micrófono
Ajustes → **Sonido**: revisa el dispositivo de salida y el de entrada, y que no esté en silencio.

## Videollamadas
Ejecuta `/usr/libexec/owee/owee-diag-llamadas`: dice qué falla (sonido, cámara, compartir pantalla).

## Algo no arranca tras una actualización
El sistema vuelve solo a la versión anterior si la nueva no arranca bien. Mira Ajustes → **Actualizaciones**.

## Quiero recuperar lo que tenía abierto tras un corte de luz
Ajustes → **Inicio de sesión** → recuperar las ventanas. Mira el manual de [Sesión](11-sesion.md).
