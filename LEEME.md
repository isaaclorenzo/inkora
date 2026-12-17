# Inkora

Estudio de ilustración digital ligero para Windows, escrito en Rust y pensado
de principio a fin para dibujar con tableta.

Esta rama contiene Inkora 0.3.0 para Windows x64. Guarda en `.ink` y abre también
los documentos `.inkora`. Para conservar las capas de texto, edita esos archivos
con una versión que incluya la herramienta **Texto**.

## Instalar

1. Consulta las [versiones publicadas](https://github.com/isaaclorenzo/inkora/releases).
   A partir de 0.3.0, cada publicación estable requiere una firma reconocida
   por Windows. Las compilaciones de prueba de Actions pueden estar sin firmar.
2. Cuando esté disponible, abre `Inkora-0.3.0-instalador.exe`. Puedes elegir
   - asociar los archivos `.ink` con Inkora (doble clic para abrirlos y su
     icono en el Explorador),
   - crear un acceso directo en el escritorio.
3. Inkora aparece en el menú Inicio. Se desinstala desde *Configuración →
   Aplicaciones* como cualquier programa; al desinstalar pregunta si quieres
   conservar tus ajustes y pinceles propios.

La edición portable usa `inkora.exe` en una carpeta donde tengas permiso
de escritura. Para tener las fuentes incluidas, coloca `assets/fuentes`
junto al ejecutable con el nombre `fuentes`. Se conservan las licencias.

### Actualizar sin reinstalar

*Ayuda → Buscar actualizaciones* comprueba si hay una versión nueva, la
descarga y la instala sin perder ajustes, pinceles ni accesos directos;
Inkora se cierra y vuelve a abrirse solo. También mira una vez al día al
arrancar (se desactiva en *Preferencias → Actualizaciones*), y cuando hay
novedad aparece un botón **Versión nueva** en la barra de menús.

- La edición portable descarga el ejecutable y guarda una copia anterior.
  La edición instalada usa el paquete con fuentes. Ambas comprueban el
  SHA-256 de GitHub y la firma de la actualización.
- En una instalación firmada, **Desde un archivo…** permite seleccionar un
  instalador firmado por el mismo editor. Las fuentes personalizadas de
  actualizaciones deben usar HTTPS.
- La [guía de firma](FIRMA.md) explica la diferencia entre la firma de
  desarrollo y el perfil necesario para publicar.

## Qué hace

**Lápiz y pinceles**
- Lee Windows Ink (`WM_POINTER`) con todas las muestras intermedias, presión,
  inclinación, rotación, goma y botón lateral. Curva de presión editable.
- 161 pinceles de fábrica en 12 categorías (lápiz, tinta, manga, rotulador,
  pintura, acuarela, aerógrafo, difuminar, textura, decoración, efectos y
  borrador), inspirados en los conjuntos de Krita, Clip Studio y GIMP.
- Cada pincel tiene su carácter: entrada y salida afiladas, **borde
  irregular** (el grosor ondula como tinta en papel con fibra) y **carga**
  (la pintura se gasta y el final sale seco).
- **Presión simulada con el ratón**: sin lápiz, la velocidad del trazo hace
  de presión para que los pinceles sensibles no den todos la misma línea
  (se desactiva en *Preferencias*).
- **Categoría Efectos**: explosiones, chispas, humo, salpicaduras, grietas,
  roca, madera, follaje, burbujas… con las puntas libres (CC0) de
  *60 free GIMP & Krita brushes*.
- **Categoría Manga** con lo que usan los mangakas: plumillas G, Maru, Saji y
  Kabura (con entrada y salida afiladas), entintado limpio, mechones de pelo,
  rotuladores técnicos, pincel fude, pincel seco (kasure), relleno beta,
  corrector, tramas de puntos, líneas, cruzadas, arena y círculos (con
  densidad por presión y raspador de trama), flores shoujo, burbujas,
  brillos kira-kira y humo.
- Texturas nuevas: ocho tramas (screentones) y papeles washi, kraft, grano de
  acuarela, lino, vaquero, madera, mármol, pergamino y malla.
- **Estabilizador por tiempo, al estilo de PaintTool SAI** (el preferido de
  muchos mangakas para entintar). La entrada se vuelve a muestrear a un
  reloj fijo y cada punto es la media gaussiana de lo que hizo el lápiz en
  los últimos milisegundos: quita el temblor en los trazos lentos, redondea
  las curvas rápidas, se acorta un poco con la velocidad para no sentirse
  pesado y, si el lápiz se queda quieto, el trazo termina de llegar a él.
  Un solo control con el retraso a la vista (≈ 30 ms al 40 %) y la opción
  *Terminar en el lápiz*. Más **salida afilada** (adelgaza el final aunque
  se levante el lápiz de golpe).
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
- Hasta 250 pasos para deshacer (`Ctrl+Z`) y rehacer, ajustables en
  *Preferencias → Rendimiento*.

**Selección y edición**
- Selección exacta al píxel: rectangular y elíptica, lazo libre y poligonal, varita mágica.
  `Mayús` suma, `Alt` resta, ambas intersecan. Crecer, reducir y calar.
- Transformación libre (`Ctrl+T`) con asas de escala y giro.
- Bote de pintura, degradado, cortar, copiar y pegar.
- **Copiar y pegar con otros programas**: una imagen copiada en el
  navegador, Photoshop o una captura de pantalla se pega con `Ctrl+V` como
  capa nueva, y también los archivos de imagen copiados en el Explorador.
- Ajustes: niveles, tono/saturación, equilibrio de color, desaturar,
  invertir. Filtros con vista previa: desenfoque, enfocar, ruido y mosaico.

**Manga y cómic** (menú *Cómic* y panel desplegable `F7`)
- Páginas de imprenta con sangrado, línea de acabado y marco interior:
  manga comercial B4, A4 (acabado B5), doujinshi B5 y A5, tankōbon B6,
  cómic americano, novela gráfica, álbum europeo, A6 y yonkoma; y formatos
  digitales (webtoon, Tapas, tiras, storyboard y redes).
- **49 plantillas de página** en seis grupos: básicas, cómic americano
  (rejilla de 9, splash, widescreen…), manga (columnas partidas, clímax),
  acción (separadores en diagonal), con viñeta insertada y tiras, yonkoma y
  webtoon. Calles, grosor e inclinación ajustables; se ajustan al marco
  interior de la página.
- **Globos de diálogo**: diálogo, pensamiento (nube), grito, susurro
  (discontinuo), webtoon, cartela y radio (eléctrico). Crecen solos con el
  texto y la cola se orienta arrastrando su punta. Borde, relleno y grosor
  a tu gusto.
- **Onomatopeyas** listas para usar (¡BOOM!, ¡POW!, ドドドド, 쾅!…), más de 50
  en ocho estilos (explosión, cómic clásico, manga, webtoon, terror, tierno…)
  con contorno y **relieve 3D**. Se insertan como texto editable.
- Tramas en 19 preajustes (puntos de 32,5 a 85 líneas, líneas, cruzadas,
  arena, círculos) con lineatura, ángulo y densidad; rellenan la selección.
- Líneas de concentración y de velocidad con vista previa en vivo y nueve
  preajustes de efecto.
- Cada generador crea su propia capa y se puede cancelar sin dejar rastro.

**Pluma y mesas de trabajo** (como en Photoshop)
- Pluma (`P`): clic pone esquinas, arrastrar crea curvas Bézier con manecillas
  simétricas (`Alt` las rompe), `Ctrl` mueve puntos, clic en el primer punto
  cierra. El trazado se convierte en selección (`Ctrl+Intro`), se rellena o
  se contornea con el pincel actual simulando presión.
- Mesa de trabajo (`Mayús+V`): varias mesas dentro del documento, con tamaños
  de páginas, pantallas y redes, mover y cambiar tamaño por los bordes, y
  *Exportar mesas* para guardar cada una como PNG.
- Guías, trazados y mesas se guardan en el `.ink` y siguen al lienzo al
  girarlo, voltearlo o recortarlo.

**Referencias**
- Imágenes de referencia guardadas dentro del `.ink`: *Archivo → Añadir imagen
  de referencia*, `Ctrl+Mayús+V` para pegar una del portapapeles o arrastrar
  una imagen con `Alt`. Se ven en su propia ventana y el cuentagotas toma
  colores de ellas.

**Página de inicio**
- Al abrir Inkora aparece una página con tus trabajos, como en Photoshop:
  el último en grande (*Continuar*) y debajo todos los demás con su miniatura,
  tamaño, capas y fecha. Vista de cuadrícula o lista, búsqueda y orden por
  fecha o nombre.
- Reúne los archivos recientes y los `.ink` de sus carpetas, de la carpeta
  de trabajo y de `Documentos\Inkora` (la carpeta que propone *Guardar*).
- Botones para empezar rápido (A4, manga B4 con guías, webtoon, redes y
  pantalla), menú con *Abrir*, *Mostrar en la carpeta* y *Quitar de la lista*.
- Se vuelve a ella con el botón de la casa o *Archivo → Inicio*; `Esc` regresa
  al lienzo. Se puede desactivar al arrancar.

**Texto y tipografías** (`T`)
- Clic para escribir en una línea; arrastrar para escribir dentro de una caja
  con ajuste de líneas. Cada texto es una capa editable: vuelve a hacer clic
  para cambiarlo y arrástralo por fuera para moverlo. `Esc` o `Ctrl+Intro`
  lo confirman.
- Fuente, tamaño, negrita, cursiva, alineación, interlineado, espaciado,
  color y **contorno** (para onomatopeyas). **Escritura vertical** de manga, en
  columnas de derecha a izquierda, con la puntuación japonesa girada.
- Japonés, coreano y chino con entrada de texto del sistema (IME).
- **274 familias incluidas** en 12 categorías: cómic y bocadillos (Comic
  Neue, Bangers, Luckiest Guy…), onomatopeyas y efectos, japonesas para manga
  (Dela Gothic One, Reggae One, Hachi Maru Pop…), coreanas para webtoon (Black
  Han Sans, Do Hyeon…), manuscritas, caligrafía, sin serifa, con serifa,
  rótulos, retro y píxel, monoespaciadas y de fantasía y época.
- Se usan también las fuentes instaladas en Windows.
- Pestaña **Google Fonts** en el selector: busca entre las más de 1900
  familias del catálogo y las descarga con un clic.
- **Fuentes propias** (de DaFont, 1001 Fonts, etc.): arrastra el `.ttf` u
  `.otf` sobre la ventana o usa *Archivo → Importar fuente…*. Quedan en la
  carpeta de fuentes propias. Revisa la licencia de cada fuente antes de
  usarla en un trabajo comercial: en esas páginas muchas son solo para uso
  personal.
- Pintar sobre una capa de texto la convierte en imagen (con su propio paso
  en el historial, para poder deshacerlo).

**Recortar** (`C`)
- Marco con asas en bordes y esquinas. Arrastra por dentro para moverlo, por
  fuera para **girar y enderezar** (`Mayús`: de 15° en 15°) o más lejos para
  trazar un marco nuevo. Puede salirse del lienzo para ampliarlo.
- Proporciones: libre, original, 1:1, 4:5, 2:3, 3:4, 9:16, 16:9, A (1:√2),
  manga B4/B5, cómic americano y webtoon, con botón para girarlas.
- Guías: regla de tercios, cuadrícula y diagonales. `Intro` aplica y `Esc`
  restablece. Capas, textos, guías, trazados y mesas siguen al recorte.

**Documentos**
- Nuevo documento al estilo de Clip Studio: tamaños por uso (ilustración,
  cómic, pantalla y redes), unidades en px, mm, cm o pulgadas, resolución,
  color del papel o transparente, capas iniciales y tamaños propios.
- Formato `.ink` (SQLite) con guardado incremental y miniatura. Abre también
  los antiguos `.inkora`. Exporta PNG y JPG; abre PNG, JPG, WebP, BMP, GIF y TIFF.
- Autoguardado y recuperación tras un cierre inesperado. Archivos recientes.

**Interfaz**
- Disposición tipo Clip Studio: herramientas y color/pinceles a la izquierda,
  capas a la derecha. Iconos [Phosphor](https://phosphoricons.com).
- **Minimalista**: lo secundario está plegado y se despliega cuando hace
  falta (color, paleta, pinceles, panel de cómic y las opciones
  menos usadas del pincel en el botón `⋯`). `Tab` oculta todos los paneles.
- Tema oscuro, medio o claro, en grises neutros que no alteran la percepción
  del color. Escala de la interfaz, fondo del área de trabajo y cursor
  configurables.
- Más de 120 comandos con atajos al estilo de Photoshop, todos editables en
  *Edición → Atajos de teclado* (`Ctrl+Mayús+Alt+K`).

## Atajos principales

| Atajo | Acción |
|---|---|
| `B` / `E` / `G` / `Mayús+G` | Pincel / Borrador / Bote / Degradado |
| `M` / `L` / `W` / `V` | Selección (repite: elipse) / Lazo (repite: poligonal) / Varita / Mover |
| `I` o `Alt` + clic izquierdo | Cuentagotas |
| `Alt` + arrastrar con botón derecho, izquierdo o lápiz | Derecha agranda, izquierda reduce, arriba suaviza y abajo endurece. `Esc` cancela el ajuste |
| `P` / `Mayús+V` | Pluma / Mesa de trabajo |
| `T` / `C` | Texto / Recortar (`Intro` aplica, `Esc` restablece) |
| `Ctrl+Intro` | Trazado a selección (con la Pluma) |
| `Ctrl+Alt+T` / `Ctrl+;` / `F7` | Trama / Mostrar guías de página / Panel Manga y cómic |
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
| `Mayús+M` | Simetría vertical del trazo. Ambas mitades se deshacen juntas |
| `Ctrl+Mayús+M` | Espejo de la vista |
| `Tab` / `F11` | Ocultar paneles / Pantalla completa |
| `Ctrl+K` / `F1` | Preferencias / Lista completa de atajos |

## Archivos de la aplicación

- Ajustes, atajos, tamaños propios, pinceles y fuentes propias: `%APPDATA%\Inkora\`
- Carpeta de trabajos que propone *Guardar*: `Documentos\Inkora\`
- Tipografías incluidas: carpeta `fuentes` junto a `inkora.exe`
- Registro y autoguardado: `%LOCALAPPDATA%\Inkora\`

## Compilar

GitHub Actions genera un ejecutable de prueba y valida el formato,
el actualizador, los módulos de Rust y la interfaz de Windows.

En local:

```powershell
cargo build --release -p inkora-app
makensis /DVERSION=0.3.0 instalador\inkora.nsi
```

El ejecutable queda en `target\release\inkora.exe` y el instalador en
`target\release\Inkora-0.3.0-instalador.exe`. Los iconos de documento y las
imágenes del asistente se regeneran con `python3 herramientas/iconos_documento.py`.

## Estructura

```
crates/
  inkora-core/    tiles, capas, carpetas, fusión, selección, filtros, historial, vista,
                  trazados Bézier y generadores de manga (tramas, viñetas, líneas)
  inkora-brush/   motor de pincel, puntas, texturas y biblioteca de pinceles
  inkora-input/   lápiz de Windows (WM_POINTER)
  inkora-render/  lienzo en la GPU (wgpu, DirectX 12)
  inkora-io/      archivos .ink, PNG/JPG, importadores de pinceles y recuperación
  inkora-text/    maquetación y dibujo de texto (cosmic-text) y catálogo de Google Fonts
  inkora-app/     el programa: ventana, interfaz, comandos y herramientas
instalador/       script NSIS e imágenes del asistente
assets/fuentes/   tipografías libres incluidas, cada una con su licencia
herramientas/     scripts que generan iconos e imágenes
```

## Créditos

- Iconos: [Phosphor Icons](https://phosphoricons.com) (licencia MIT, ver
  `assets/LICENCIA-iconos-phosphor.txt`).
- Tipografías: [Google Fonts](https://fonts.google.com), todas con licencia
  libre (SIL Open Font License o Apache 2.0) que permite incluirlas en el
  programa; el texto de cada licencia está en su carpeta de `assets/fuentes`.
  Gracias a sus autoras y autores.
- Formatos de pinceles documentados por GIMP
  ([GBR](https://developer.gimp.org/core/standards/gbr),
  [Kaitai](https://formats.kaitai.io/gimp_brush)) y por los proyectos
  [CSPExtract](https://github.com/Loperamide/CSPExtract) y el
  [extractor de puntas de Clip Studio](https://krita-artists.org/t/csp-brush-png-extractor/31626)
  de la comunidad de Krita.
- Puntas de la categoría Efectos: [60 free GIMP & Krita brushes](https://opengameart.org/content/60-free-gimp-krita-brushes)
  de rubberduck en OpenGameArt (CC0).
