#!/usr/bin/env python3
"""Genera el icono de los documentos .ink y las imágenes del instalador.

Dibuja todo a partir de formas (sin recursos externos) con los mismos
colores que el logo: una gota con degradado coral → violeta.

Uso: python3 herramientas/iconos_documento.py   (desde la raíz del repositorio)
Salida:
  assets/inkora_documento.ico     icono de los archivos .ink (16…256 px)
  assets/inkora_documento_256.png el mismo icono a 256 px (vista previa)
  assets/inkora_documento_tamanos.png  todos los tamaños en una tira
  instalador/asistente.bmp        imagen lateral del asistente (164 × 314)
  instalador/cabecera.bmp         cabecera de las páginas (150 × 57)
"""

import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

RAIZ = Path(__file__).resolve().parent.parent
CORAL = (255, 122, 107)
VIOLETA = (123, 92, 255)
FONDO = (30, 31, 36)


def degradado(w, h, arriba, abajo):
    """Degradado vertical de `arriba` a `abajo`."""
    m = Image.linear_gradient("L").resize((max(1, w), max(1, h)), Image.BILINEAR)
    a = Image.new("RGBA", m.size, tuple(arriba) + (255,))
    b = Image.new("RGBA", m.size, tuple(abajo) + (255,))
    return Image.composite(b, a, m)


def gota(lado, cx, cy, alto):
    """Máscara de una gota con la punta arriba, centrada en (cx, cy)."""
    m = Image.new("L", (lado, lado), 0)
    d = ImageDraw.Draw(m)
    a = alto / 2
    pts = []
    for k in range(400):
        t = k / 400 * 2 * math.pi
        x = a * 0.78 * math.sin(t) * math.sin(t / 2) ** 1.25
        y = -a * math.cos(t)
        pts.append((cx + x, cy + y))
    d.polygon(pts, fill=255)
    return m


def pegar_gota(img, cx, cy, alto, brillo=True):
    lado = img.size[0]
    m = gota(lado, cx, cy, alto)
    g = degradado(lado, lado, CORAL, VIOLETA)
    # El degradado sigue a la gota, no al lienzo entero.
    y0, y1 = int(cy - alto / 2), int(cy + alto / 2)
    g = degradado(lado, max(1, y1 - y0), CORAL, VIOLETA)
    capa = Image.new("RGBA", img.size, (0, 0, 0, 0))
    capa.paste(g, (0, y0))
    img.paste(capa, (0, 0), m)
    if brillo:
        d = ImageDraw.Draw(img)
        r = alto * 0.06
        bx, by = cx - alto * 0.17, cy + alto * 0.12
        d.ellipse((bx - r * 0.8, by - r * 1.3, bx + r * 0.8, by + r * 1.3), fill=(235, 215, 245, 230))


# ───────────────────────── Icono de los documentos .ink ─────────────────────────
#
# Estilo de los iconos de archivo de Windows 11: hoja con las esquinas suaves
# y la esquina doblada con sombra. La hoja entera lleva el fondo oscuro del
# logo y en el centro va la gota grande. Los tamaños pequeños engrosan el
# filo y quitan el brillo de la gota para que se lean bien.

BASE = 1024  # se dibuja grande y se reduce: bordes limpios a cualquier tamaño


def gradiente(w, h, c0, c1, horizontal=False):
    """Degradado rápido de c0 a c1 (de arriba abajo o de izquierda a derecha)."""
    m = Image.linear_gradient("L")
    if horizontal:
        m = m.rotate(90, expand=True)
    m = m.resize((max(1, w), max(1, h)), Image.BILINEAR)
    a = Image.new("RGBA", m.size, tuple(c0) + (255,))
    b = Image.new("RGBA", m.size, tuple(c1) + (255,))
    return Image.composite(b, a, m)


def sombra(mascara, desplazamiento, radio, opacidad):
    """Capa de sombra a partir de una máscara."""
    m = mascara.filter(ImageFilter.GaussianBlur(radio))
    m = m.point(lambda v: int(v * opacidad))
    capa = Image.new("RGBA", mascara.size, (16, 18, 28, 0))
    capa.putalpha(m)
    fondo = Image.new("RGBA", mascara.size, (0, 0, 0, 0))
    fondo.paste(capa, (int(desplazamiento[0]), int(desplazamiento[1])), capa)
    return fondo


def erosion(m, r):
    """Encoge una máscara `r` píxeles (desenfoque de caja y umbral: rápido)."""
    if r <= 0:
        return m
    return m.filter(ImageFilter.BoxBlur(r)).point(lambda v: max(0, min(255, (v - 200) * 255 // 55)))


# Colores de la hoja: los mismos de la baldosa del logo de la aplicación.
HOJA_ARRIBA = (50, 51, 64)
HOJA_ABAJO = (21, 22, 28)
FILO = (84, 86, 104)
SOLAPA_ARRIBA = (104, 106, 126)
SOLAPA_ABAJO = (70, 72, 88)


def pegar_degradado(img, mascara, caja, c0, c1):
    """Pinta `mascara` con un degradado vertical que va de arriba abajo de `caja`."""
    x0, y0, x1, y1 = (int(v) for v in caja)
    g = gradiente(x1 - x0, y1 - y0, c0, c1)
    capa = Image.new("RGBA", img.size, (0, 0, 0, 0))
    capa.paste(g, (x0, y0))
    img.paste(capa, (0, 0), mascara)


def hoja(L, x0, y0, x1, y1, radio, pliegue, borde):
    """Hoja oscura con la esquina doblada. Devuelve la imagen."""
    img = Image.new("RGBA", (L, L), (0, 0, 0, 0))
    m = Image.new("L", (L, L), 0)
    d = ImageDraw.Draw(m)
    d.rounded_rectangle((x0, y0, x1, y1), radius=radio, fill=255)
    # La esquina doblada se recorta en diagonal.
    d.polygon([(x1 - pliegue, y0 - 2), (x1 + 2, y0 - 2), (x1 + 2, y0 + pliegue)], fill=0)
    img.alpha_composite(sombra(m, (0, L * 0.014), L * 0.018, 0.35))
    img.alpha_composite(sombra(m, (0, L * 0.003), L * 0.004, 0.30))
    # El fondo del logo cubre toda la hoja, con un filo algo más claro.
    interior = erosion(m, borde)
    img.paste(Image.new("RGBA", (L, L), FILO + (255,)), (0, 0), m)
    pegar_degradado(img, interior, (x0, y0, x1, y1), HOJA_ARRIBA, HOJA_ABAJO)
    # Solapa doblada: sombra que cae sobre la hoja y el triángulo más claro.
    solapa = Image.new("L", (L, L), 0)
    ImageDraw.Draw(solapa).polygon(
        [(x1 - pliegue, y0), (x1 - pliegue, y0 + pliegue), (x1, y0 + pliegue)], fill=255
    )
    caida = sombra(solapa, (-L * 0.006, L * 0.010), L * 0.016, 0.55)
    caida.putalpha(Image.composite(caida.getchannel("A"), Image.new("L", (L, L), 0), interior))
    img.alpha_composite(caida)
    img.paste(Image.new("RGBA", (L, L), FILO + (255,)), (0, 0), solapa)
    pegar_degradado(
        img, erosion(solapa, borde), (x1 - pliegue, y0, x1, y0 + pliegue), SOLAPA_ARRIBA, SOLAPA_ABAJO
    )
    return img


def icono_documento(lado):
    """Icono del documento dibujado para `lado` píxeles."""
    L = BASE
    if lado <= 24:
        # Filo más grueso y gota sin brillo: que se lea a 16 px.
        img = hoja(L, L * 0.13, L * 0.03, L * 0.87, L * 0.97, L * 0.07, L * 0.26, int(L * 0.035))
        pegar_gota(img, L * 0.5, L * 0.58, L * 0.66, brillo=False)
    elif lado <= 48:
        img = hoja(L, L * 0.15, L * 0.04, L * 0.85, L * 0.96, L * 0.055, L * 0.22, int(L * 0.018))
        pegar_gota(img, L * 0.5, L * 0.57, L * 0.64)
    else:
        img = hoja(L, L * 0.17, L * 0.05, L * 0.83, L * 0.95, L * 0.045, L * 0.19, int(L * 0.008))
        pegar_gota(img, L * 0.5, L * 0.56, L * 0.62)
    return img.resize((lado, lado), Image.LANCZOS)


def ico():
    tams = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
    imgs = {t: icono_documento(t) for t in tams}
    dest = RAIZ / "assets" / "inkora_documento.ico"
    imgs[256].save(
        dest,
        format="ICO",
        sizes=[(t, t) for t in tams],
        append_images=[imgs[t] for t in tams[:-1]],
    )
    imgs[256].save(RAIZ / "assets" / "inkora_documento_256.png")
    # Muestra de todos los tamaños (para revisarlos de un vistazo).
    hoja_muestra = Image.new("RGBA", (sum(tams) + 12 * len(tams) + 12, 256 + 24), (243, 243, 243, 255))
    x = 12
    for t in tams:
        hoja_muestra.alpha_composite(imgs[t], (x, 12 + 256 - t))
        x += t + 12
    hoja_muestra.save(RAIZ / "assets" / "inkora_documento_tamanos.png")
    print("escrito", dest)


def logo(lado):
    img = Image.new("RGBA", (lado, lado), (0, 0, 0, 0))
    pegar_gota(img, lado * 0.5, lado * 0.52, lado * 0.82)
    return img


def instalador():
    out = RAIZ / "instalador"
    out.mkdir(exist_ok=True)
    # Lateral del asistente (bienvenida y final): 164 × 314, sin transparencia.
    w, h = 164, 314
    s = 3
    img = degradado(w * s, h * s, (38, 36, 52), (20, 20, 26)).convert("RGBA")
    g = logo(96 * s)
    img.alpha_composite(g, ((w * s - g.size[0]) // 2, 70 * s))
    d = ImageDraw.Draw(img)
    try:
        f = ImageFont.truetype("DejaVuSans-Bold.ttf", 26 * s)
        f2 = ImageFont.truetype("DejaVuSans.ttf", 10 * s)
        d.text((w * s / 2, 200 * s), "Inkora", font=f, fill=(245, 245, 250), anchor="mm")
        d.text((w * s / 2, 226 * s), "Estudio de ilustración", font=f2, fill=(190, 190, 205), anchor="mm")
    except OSError:
        pass
    img = img.resize((w, h), Image.LANCZOS).convert("RGB")
    img.save(out / "asistente.bmp")
    # Cabecera: 150 × 57, fondo blanco (el de las páginas interiores).
    w, h = 150, 57
    img = Image.new("RGBA", (w * s, h * s), (255, 255, 255, 255))
    g = logo(50 * s)
    img.alpha_composite(g, (w * s - g.size[0] - 6 * s, (h * s - g.size[1]) // 2))
    img.resize((w, h), Image.LANCZOS).convert("RGB").save(out / "cabecera.bmp")
    print("escritos", out / "asistente.bmp", out / "cabecera.bmp")


if __name__ == "__main__":
    ico()
    instalador()
