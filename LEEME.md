# Inkora

Estudio de ilustración digital **ultraligero** para Windows, escrito en Rust.
Un solo `.exe` portable, sin instalador ni DLL externas.

> Estado: v0.1 en desarrollo (hitos M0–M3 hechos; capas, archivos y
> rendimiento en curso).

## Qué hace hoy

- **Lápiz de verdad**: lee Windows Ink (`WM_POINTER`) con todas las muestras
  intermedias, presión, inclinación, rotación, goma y botón lateral. Desactiva
  las ondas y el «mantener pulsado = clic derecho» de Windows.
- **Pincel, lápiz y borrador** con presión sobre tamaño, opacidad y flujo,
  dureza, espaciado y suavizado. La opacidad no se acumula dentro de un mismo
  trazo (como en Krita o Clip Studio).
- **Lienzo por tiles** de 64×64: solo se recompone y se sube a la GPU lo que
  cambia. Zoom de 1 % a 6400 %, giro libre y espejo sin tocar los píxeles.
- **Capas** (nueva, duplicar, borrar, mover, fusionar abajo, visibilidad y
  opacidad) y **deshacer/rehacer** que solo guarda los tiles modificados.
- Interfaz profesional en español, tema gris neutro que no altera la
  percepción del color.

## Atajos

| Tecla | Acción |
|---|---|
| `B` / `P` / `E` | Pincel / Lápiz / Borrador |
| `I` (o `Alt` mantenido) | Cuentagotas |
| `H` / `Z` / `R` | Mano / Lupa / Girar vista |
| `[` / `]` | Reducir / aumentar el tamaño del pincel |
| `X` | Intercambiar color principal y secundario |
| `Espacio` + arrastrar | Desplazar (también botón central o botón del lápiz) |
| `Ctrl` + `Espacio` + arrastrar | Zoom |
| `Mayús` + `Espacio` + arrastrar | Girar la vista |
| Rueda | Zoom hacia el cursor (`Mayús` + rueda: girar) |
| `+` / `−` | Acercar / alejar |
| `0` | Ajustar a la ventana |
| `Ctrl` + `1` | Tamaño real (100 %) |
| `M` | Espejo horizontal de la vista |
| `Ctrl` + `Z` | Deshacer |
| `Ctrl` + `Mayús` + `Z` / `Ctrl` + `Y` | Rehacer |
| `Ctrl` + `N` | Nuevo documento |
| `Tab` | Ocultar o mostrar los paneles |
| `F11` | Pantalla completa |
| `F12` | Panel de depuración (latencia, RAM, datos del lápiz) |

## Archivos de la aplicación

- Registro: `%LOCALAPPDATA%\Inkora\inkora.log`
- Ajustes: `%APPDATA%\Inkora\`

## Compilar

La compilación se hace en GitHub Actions (`.github/workflows/compilar.yml`):
cada `push` a `main` genera `inkora.exe` como artefacto descargable.

En local (si el sistema lo permite):

```powershell
cargo build --release -p inkora-app
```

El ejecutable queda en `target\release\inkora.exe`.

## Estructura

```
crates/
  inkora-core/    tiles, capas, composición, historial y vista
  inkora-brush/   motor de pincel (interpolación, espaciado, presión, búfer de trazo)
  inkora-input/   lápiz de Windows (WM_POINTER)
  inkora-render/  lienzo en la GPU (wgpu, DirectX 12)
  inkora-io/      archivos .inkora, PNG/JPG y recuperación
  inkora-app/     el programa: ventana, interfaz y herramientas
```
