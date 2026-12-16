#!/usr/bin/env python3
"""Genera la fuente de iconos de Inkora (subconjunto de Phosphor, MIT) y
crates/inkora-app/src/iconos.rs con una constante por icono.

Uso: python3 herramientas/iconos.py RUTA_A/@phosphor-icons/web/src

Para añadir un icono: escribe su nombre en ICONOS y vuelve a ejecutarlo.
Catálogo: https://phosphoricons.com
"""
import re, sys, pathlib
from fontTools import subset
from fontTools.ttLib import TTFont

ICONOS = """
arrows-out-cardinal bounding-box selection rectangle-dashed circle-dashed lasso polygon
magic-wand paint-brush paint-brush-broad pencil-simple pen-nib spray-bottle drop drop-half
eraser paint-bucket gradient eyedropper eyedropper-sample shapes text-t crop hand hand-grabbing
magnifying-glass magnifying-glass-plus magnifying-glass-minus arrows-clockwise arrow-clockwise
arrow-counter-clockwise eye eye-slash lock lock-open lock-simple folder folder-open folder-plus
folder-simple plus minus file-plus copy trash arrow-up arrow-down caret-down caret-right caret-up
caret-left stack stack-plus stack-simple arrow-elbow-down-right arrow-line-down selection-inverse
selection-all selection-slash gear sliders sliders-horizontal image images image-square palette
swatches circle-half flip-horizontal flip-vertical floppy-disk floppy-disk-back file export
download-simple upload-simple corners-out frame-corners squares-four ruler keyboard info question x
check push-pin feather pencil-line highlighter paint-roller star heart list dots-three
dots-six-vertical text-aa lightning compass crosshair faders faders-horizontal intersect
selection-background grid-four sparkle leaf cloud square circle line-segment bezier-curve
scribble-loop drop-simple clipboard clipboard-text scissors arrows-left-right arrows-down-up
arrow-square-out picture-in-picture sun moon monitor warning file-image cube brackets-square
paperclip link link-break sort-ascending funnel graph wave-sine paint-brush-household
cursor-click arrows-in arrows-out mask-happy circle-notch hourglass app-window sidebar
sidebar-simple layout textbox tag bookmark-simple pencil-ruler plus-circle minus-circle
arrow-bend-down-right rows columns aperture flask snowflake fire drop-half-bottom sun-dim
arrow-left arrow-right arrow-up-left arrow-up-right arrow-down-left arrow-down-right
text-align-left text-align-center text-align-right house clock-counter-clockwise grid-nine
text-b text-italic arrows-out-simple file-dashed
chat-circle chat-teardrop-dots chat-centered-dots megaphone speaker-high cloud-arrow-down
rocket-launch sticker book-open seal-check confetti caret-double-down
""".split()

def main():
    src = pathlib.Path(sys.argv[1])
    raiz = pathlib.Path(__file__).resolve().parent.parent
    css = (src / "regular" / "style.css").read_text()
    mapa = dict(re.findall(r'\.ph\.ph-([a-z0-9-]+):before\s*\{\s*content:\s*"\\([0-9a-f]+)"', css))
    faltan = [n for n in ICONOS if n not in mapa]
    if faltan:
        print("No existen:", faltan)
    usados = sorted({n for n in ICONOS if n in mapa})
    cps = [int(mapa[n], 16) for n in usados]
    salida = raiz / "assets" / "iconos.ttf"
    fuente = TTFont(src / "regular" / "Phosphor.ttf")
    op = subset.Options()
    op.layout_features = []
    op.name_IDs = ["*"]
    op.notdef_outline = True
    s = subset.Subsetter(op)
    s.populate(unicodes=cps)
    s.subset(fuente)
    fuente.save(salida)
    lineas = [
        "//! Iconos de la interfaz: subconjunto de Phosphor Icons (MIT).",
        "//! Generado por `herramientas/iconos.py`; no editar a mano.",
        "",
        "#![allow(dead_code)]",
        "",
        "/// Fuente con los glifos de los iconos.",
        'pub const FUENTE: &[u8] = include_bytes!("../../../assets/iconos.ttf");',
        "",
    ]
    for n in usados:
        lineas.append(f'pub const {n.upper().replace("-", "_")}: &str = "\\u{{{mapa[n]}}}";')
    (raiz / "crates" / "inkora-app" / "src" / "iconos.rs").write_text("\n".join(lineas) + "\n")
    print(f"{len(usados)} iconos, {salida.stat().st_size} bytes")

main()
