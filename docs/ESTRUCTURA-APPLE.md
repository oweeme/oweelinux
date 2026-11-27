# Estructura de carpetas al estilo Apple

Meta (plan de «Capas portables»): que el usuario vea el sistema como un Mac — **Aplicaciones**, **Usuarios**, **Sistema**, **Volúmenes** — y que instalar una app sea poner un paquete `.app` en Aplicaciones, sin saber nada de `/usr`, `/etc` ni `/var`.

## Estado
| Paso | Qué es | Estado |
|---|---|---|
| 1 | Raíz «Equipo» ordenada en Owee Files (Aplicaciones, Usuarios, Sistema, Volúmenes) para usuarios normales; root ve todo | **hecho** |
| 2 | «Aplicaciones»: carpeta virtual con todas las apps instaladas (sistema y Flatpak), con buscador | **hecho** |
| 3 | Rutas del sistema en una sola tabla de constantes (`/System`, `/Applications`, `~/Library`) | pendiente |
| 4 | Formato de paquete `.app` (manifiesto, permisos, icono, binario) y su instalador (arrastrar a Aplicaciones, doble clic) | pendiente |
| 5 | `/System` de solo lectura como volumen propio (ostree ya da `/usr` de solo lectura; ZFS más adelante en OweeOS) | pendiente |
| 6 | Sandbox por app (Landlock + seccomp en Linux; Capsicum en FreeBSD) a través de `owee-pal` | pendiente |

## Cómo se ve hoy (sin tocar Linux por debajo)
Owee Files traduce la estructura de Linux a la de un Mac **solo en la presentación**:

| Lo que ve el usuario | Lo que hay debajo |
|---|---|
| Aplicaciones | lanzadores `.desktop` del sistema y de Flatpak (carpeta virtual `owee-apps:///`) |
| Usuarios | `/home` |
| Sistema | `/usr` (de solo lectura por ostree) |
| Volúmenes | `/run/media` o `/media` (discos y USB) |
| Carpeta personal | `~` con Escritorio, Documentos, Descargas, Música, Imágenes y Vídeos |

Root (administrador) sigue viendo `/` completo.

## Paquete `.app` (diseño propuesto, sin implementar)
```
Nombre.app/
  Contents/
    Info.json        # id (org.ejemplo.Nombre), nombre en varios idiomas, versión, categoría, permisos pedidos
    Resources/       # icono (svg/png), traducciones, datos
    bin/nombre       # binario (Rust/Reka) o script
```
- **Instalar** = copiar `Nombre.app` a `/Applications` (sistema) o `~/Applications` (usuario); el shell lee `Info.json`, genera el lanzador y aplica los permisos. **Desinstalar** = moverlo a la papelera.
- Los permisos (red, carpetas, cámara…) los pide `Info.json` y los aplica `owee-pal` (Landlock/seccomp hoy, Capsicum en OweeOS).
- Reglas de portabilidad: sin rutas escritas a mano (tabla de constantes), sin depender de `.deb`, Flatpak ni AppImage para apps nativas (siguen valiendo como software de terceros en OweeLinux).
- Las apps de Flatpak se muestran en Aplicaciones tal cual, con su propio sandbox.

## Lo siguiente
1. Tabla de rutas (paso 3) como crate `owee-paths` (o módulo de `owee-pal`) usada por Owee Files, el panel y Ajustes.
2. Prototipo de `.app` con una app pequeña propia (por ejemplo la calculadora) y su lanzador generado.
3. Instalar `.app` arrastrándolo a «Aplicaciones» en Owee Files.
