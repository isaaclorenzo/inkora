# Inkora

Estudio de ilustración digital **ultraligero** para Windows, escrito en Rust.
Un solo `.exe` portable, sin instalador ni DLL externas.

Versión 0.2.0 para Windows x64.

## Dibujar

Elige **Pincel** con `B` y abre **Puntas** para probar Redondo, Tinta fina,
Aerógrafo o Carbón. **Dinámica** controla el grano, el espaciado de las
estampaciones y la respuesta a la presión. El lápiz conserva su borde duro
y ofrece una punta de un píxel. El borrador tiene variantes dura y suave.

Sobre el lienzo, mantén `Alt` y arrastra con el botón derecho o izquierdo,
o con la punta de la tableta. Hacia la derecha crece el diámetro y hacia la
izquierda disminuye. Hacia arriba se suaviza el borde y hacia abajo se
endurece. La vista previa muestra el tamaño y la dureza sin pintar.
Suelta para aceptar o pulsa `Esc` para cancelar. Un clic izquierdo con
`Alt` sin arrastrar sigue tomando color.

Con **Simetría**, cada trazo se refleja en el eje vertical del documento.
Las dos mitades se deshacen juntas. La guía no se imprime ni se exporta.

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
- Archivos `.inkora` con capas, importación de PNG y JPG, exportación en
  segundo plano y copias de recuperación cada dos minutos si hay cambios.

## Atajos

| Tecla | Acción |
|---|---|
| `B` / `P` / `E` | Pincel / Lápiz / Borrador |
| `I` o `Alt` + clic | Cuentagotas |
| `Alt` + arrastrar | Tamaño horizontal y dureza vertical |
| `Esc` | Cancelar el ajuste de punta |
| `H` / `Z` / `R` | Mano / Lupa / Girar vista |
| `[` / `]` o `,` / `.` | Reducir / aumentar el tamaño del pincel |
| `Mayús` + `,` / `.` | Reducir / aumentar la dureza |
| `1` a `9` / `Mayús + 0` | Opacidad del 10 al 90 % / 100 % |
| `D` | Restablecer negro y blanco |
| `X` | Intercambiar color principal y secundario |
| `Espacio` + arrastrar | Desplazar (también botón central o botón del lápiz) |
| `Ctrl` + `Espacio` + arrastrar | Zoom |
| `Mayús` + `Espacio` + arrastrar | Girar la vista |
| Rueda | Zoom hacia el cursor (`Mayús` + rueda: girar) |
| `+` / `−` | Acercar / alejar |
| `0` | Ajustar a la ventana |
| `Ctrl` + `1` | Tamaño real (100 %) |
| `M` | Espejo horizontal de la vista |
| `Mayús + M` | Dibujar con simetría vertical |
| `Mayús + R` | Restablecer giro |
| `Ctrl + Mayús + N` / `Ctrl + J` | Crear / duplicar capa |
| `Ctrl` + `Z` | Deshacer |
| `Ctrl` + `Mayús` + `Z` / `Ctrl` + `Y` | Rehacer |
| `Ctrl` + `N` | Nuevo documento |
| `Ctrl + O` / `Ctrl + S` / `Ctrl + Mayús + S` | Abrir / guardar / guardar como |
| `Ctrl + Mayús + I` | Importar imagen como capa |
| `Ctrl + E` / `Ctrl + Mayús + E` | Exportar PNG / JPG |
| `F1` | Mostrar u ocultar los atajos |
| `Tab` | Ocultar o mostrar los paneles |
| `F11` | Pantalla completa |
| `F12` | Panel de depuración (latencia, RAM, datos del lápiz) |

## Actualizar sin reinstalar

Desde la versión 0.2, abre **Ayuda → Buscar actualizaciones → Buscar y
descargar**. Si vienes de una versión sin este menú, necesitas obtener
el nuevo ejecutable una primera vez. Guárdalo en una carpeta donde tengas
permiso de escritura. El actualizador utiliza Windows PowerShell y solo
consulta GitHub cuando lo solicitas.

Inkora busca una [versión estable](https://github.com/isaaclorenzo/inkora/releases)
posterior, comprueba el tamaño y el SHA-256 de `inkora.exe` y espera a que
elijas **Actualizar y reiniciar**. Guarda los cambios antes de cerrar.
Si cancelas el guardado, Inkora permanece abierta. La versión anterior se
conserva junto al ejecutable como `.bak`. Si Windows no puede iniciar
el nuevo ejecutable, el ayudante restaura el anterior.

## Archivos de la aplicación

- Registro: `%LOCALAPPDATA%\Inkora\inkora.log`
- Recuperación en `%LOCALAPPDATA%\Inkora\recuperacion\`

## Compilar

GitHub Actions compila y prueba las solicitudes de cambio y cada actualización
de `main`. El artefacto `inkora` contiene el ejecutable de prueba.

Para publicar una actualización estable, sincroniza la versión de
`Cargo.toml`, `Cargo.lock` y `crates/inkora-app/inkora.rc`. Al subir la
etiqueta correspondiente (por ejemplo, `v0.2.0`), el flujo comprueba las
versiones y publica `inkora.exe` en GitHub Releases si pasan las pruebas.
Las compilaciones de ramas no se distribuyen como actualizaciones.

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
