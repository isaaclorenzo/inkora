# Inkora

Estudio de ilustración digital ligero para Windows, escrito en Rust y pensado
de principio a fin para dibujar con tableta.

> Estado: v0.1 en desarrollo. Se instala con un instalador normal (`.exe`) y
> sus documentos son archivos `.ink` con su propio icono.

## Instalar

1. Descarga `Inkora-0.1.0-instalador.exe` (artefacto **inkora-instalador** de
   la última compilación en GitHub Actions).
2. Ábrelo y sigue el asistente. Puedes elegir:
   - asociar los archivos `.ink` con Inkora (doble clic para abrirlos y su
     icono en el Explorador),
   - crear un acceso directo en el escritorio.
3. Inkora aparece en el menú Inicio. Se desinstala desde *Configuración →
   Aplicaciones* como cualquier programa; al desinstalar pregunta si quieres
   conservar tus ajustes y pinceles propios.

Para usarlo sin instalar, basta con `inkora.exe` (artefacto **inkora**).

## Qué hace

**Lápiz y pinceles**
- Lee Windows Ink (`WM_POINTER`) con todas las muestras intermedias, presión,
  inclinación, rotación, goma y botón lateral. Curva de presión editable.
- Más de 75 pinceles de fábrica en 10 categorías (lápiz, tinta, rotulador,
  pintura, acuarela, aerógrafo, difuminar, textura, decoración y borrador),
  inspirados en los conjuntos de Krita, Clip Studio y GIMP.
- Editor de pinceles: punta (redonda, imagen, ángulo, aplastado), presión y
  velocidad, dispersión, variación de color, textura de papel y mezcla de
  color. Guardar cambios, restablecer o guardar como pincel nuevo.
- **Importar pinceles propios**: ABR (Photoshop), KPP y `.bundle` (Krita), SUT
  (Clip Studio), GBR/GIH (GIMP) o cualquier imagen como punta. También se
  pueden arrastrar sobre la ventana o dejar en la carpeta de pinceles propios.

**Capas**
- Capas y carpetas, 28 modos de fusión (más «pasar a través» en carpetas), opacidad, bloqueo de transparencia,
  máscara de recorte, capa de referencia, etiquetas de color y bloqueo.
- Miniaturas, arrastrar para reordenar o meter en carpetas, doble clic para
  renombrar, menú contextual y propiedades.
- Historial visible: clic en un paso para volver a él.

**Selección y edición**
- Selección rectangular y elíptica, lazo libre y poligonal, varita mágica.
  `Mayús` suma, `Alt` resta, ambas intersecan. Crecer, reducir y calar.
- Transformación libre (`Ctrl+T`) con asas de escala y giro.
- Bote de pintura, degradado, cortar, copiar y pegar (también con otras
  aplicaciones a través del portapapeles).
- Ajustes: niveles, tono/saturación, equilibrio de color, desaturar,
  invertir. Filtros con vista previa: desenfoque, enfocar, ruido y mosaico.

**Referencias**
- Imágenes de referencia guardadas dentro del `.ink`: *Archivo → Añadir imagen
  de referencia*, `Ctrl+Mayús+V` para pegar una del portapapeles o arrastrar
  una imagen con `Alt`. Se ven en su propia ventana y el cuentagotas toma
  colores de ellas.

**Documentos**
- Nuevo documento al estilo de Clip Studio: tamaños por uso (ilustración,
  cómic, pantalla y redes), unidades en px, mm, cm o pulgadas, resolución,
  color del papel o transparente, capas iniciales y tamaños propios.
- Formato `.ink` (SQLite) con guardado incremental y miniatura. Abre también
  los antiguos `.inkora`. Exporta PNG y JPG; abre PNG, JPG, WebP, BMP, GIF y TIFF.
- Autoguardado y recuperación tras un cierre inesperado. Archivos recientes.

**Interfaz**
- Disposición tipo Clip Studio: herramientas y color/pinceles a la izquierda,
  capas e historial a la derecha. Iconos [Phosphor](https://phosphoricons.com).
- Tema oscuro, medio o claro, en grises neutros que no alteran la percepción
  del color. Escala de la interfaz, fondo del área de trabajo y cursor
  configurables.
- Más de 75 comandos con atajos al estilo de Photoshop, todos editables en
  *Edición → Atajos de teclado* (`Ctrl+Mayús+Alt+K`).

## Atajos principales

| Atajo | Acción |
|---|---|
| `B` / `E` / `G` / `Mayús+G` | Pincel / Borrador / Bote / Degradado |
| `M` / `L` / `W` / `V` | Selección (repite: elipse) / Lazo (repite: poligonal) / Varita / Mover |
| `I` (o `Alt` mantenido) | Cuentagotas |
| `H` / `Z` / `R` | Mano / Lupa / Girar vista |
| `[` / `]` | Tamaño del pincel (`Mayús`: dureza) |
| `,` / `.` | Pincel anterior / siguiente |
| `1`…`0` | Opacidad del pincel del 10 % al 100 % |
| `D` / `X` | Colores por defecto / Intercambiar |
| `Espacio` + arrastrar | Desplazar (también botón central o del lápiz) |
| `Ctrl+Espacio` / `Mayús+Espacio` + arrastrar | Zoom / Girar la vista |
| Rueda (`Mayús`: girar, `Alt`: tamaño) | Zoom hacia el cursor |
| `Ctrl+Z` / `Ctrl+Mayús+Z` | Deshacer / Rehacer |
| `Ctrl+N` / `Ctrl+O` / `Ctrl+S` | Nuevo / Abrir / Guardar |
| `Ctrl+Mayús+N` / `Ctrl+J` / `Ctrl+G` / `Ctrl+E` | Nueva capa / Duplicar / Carpeta / Combinar abajo |
| `Ctrl+Alt+G` / `/` | Máscara de recorte / Bloquear transparencia |
| `Ctrl+A` / `Ctrl+D` / `Ctrl+Mayús+I` | Seleccionar todo / Deseleccionar / Invertir |
| `Ctrl+T` | Transformación libre (`Intro` aplica, `Esc` cancela) |
| `Alt+Retroceso` / `Ctrl+Retroceso` | Rellenar con el color principal / secundario |
| `Ctrl+L` / `Ctrl+U` / `Ctrl+B` / `Ctrl+I` | Niveles / Tono-saturación / Equilibrio / Invertir |
| `Ctrl+0` / `Ctrl+1` | Ajustar a la ventana / 100 % |
| `Mayús+M` | Espejo de la vista |
| `Tab` / `F11` | Ocultar paneles / Pantalla completa |
| `Ctrl+K` / `F1` | Preferencias / Lista completa de atajos |

## Archivos de la aplicación

- Ajustes, atajos, tamaños propios y pinceles propios: `%APPDATA%\Inkora\`
- Registro y autoguardado: `%LOCALAPPDATA%\Inkora\`

## Compilar

La compilación se hace en GitHub Actions (`.github/workflows/compilar.yml`):
cada `push` genera `inkora.exe` y el instalador como artefactos.

En local:

```powershell
cargo build --release -p inkora-app
makensis /DVERSION=0.1.0 instalador\inkora.nsi   # opcional: instalador
```

El ejecutable queda en `target\release\inkora.exe` y el instalador en
`target\release\Inkora-0.1.0-instalador.exe`. Los iconos de documento y las
imágenes del asistente se regeneran con `python3 herramientas/iconos_documento.py`.

## Estructura

```
crates/
  inkora-core/    tiles, capas, carpetas, fusión, selección, filtros, historial y vista
  inkora-brush/   motor de pincel, puntas, texturas y biblioteca de pinceles
  inkora-input/   lápiz de Windows (WM_POINTER)
  inkora-render/  lienzo en la GPU (wgpu, DirectX 12)
  inkora-io/      archivos .ink, PNG/JPG, importadores de pinceles y recuperación
  inkora-app/     el programa: ventana, interfaz, comandos y herramientas
instalador/       script NSIS e imágenes del asistente
herramientas/     scripts que generan iconos e imágenes
```

## Créditos

- Iconos: [Phosphor Icons](https://phosphoricons.com) (licencia MIT, ver
  `assets/LICENCIA-iconos-phosphor.txt`).
- Formatos de pinceles documentados por GIMP
  ([GBR](https://developer.gimp.org/core/standards/gbr),
  [Kaitai](https://formats.kaitai.io/gimp_brush)) y por los proyectos
  [CSPExtract](https://github.com/Loperamide/CSPExtract) y el
  [extractor de puntas de Clip Studio](https://krita-artists.org/t/csp-brush-png-extractor/31626)
  de la comunidad de Krita.
