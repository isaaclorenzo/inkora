#!/usr/bin/env python3
"""Genera el icono de los documentos .ink y las imágenes del instalador.

Dibuja todo a partir de formas (sin recursos externos) con los mismos
colores que el logo: una gota con degradado coral → violeta.

Uso: python3 herramientas/iconos_documento.py   (desde la raíz del repositorio)
Salida:
  assets/inkora_documento.ico     icono de los archivos .ink (16…256 px)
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
    img = Image.new("RGBA", (w, h))
    px = img.load()
    for y in range(h):
        f = y / max(1, h - 1)
        c = tuple(round(arriba[k] + (abajo[k] - arriba[k]) * f) for k in range(3))
        for x in range(w):
            px[x, y] = c + (255,)
    return img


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


def icono_documento(lado=1024):
    img = Image.new("RGBA", (lado, lado), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    # Hoja con la esquina doblada.
    x0, y0, x1, y1 = lado * 0.16, lado * 0.04, lado * 0.84, lado * 0.96
    pliegue = lado * 0.2
    hoja = [(x0, y0), (x1 - pliegue, y0), (x1, y0 + pliegue), (x1, y1), (x0, y1)]
    sombra = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ImageDraw.Draw(sombra).polygon([(x + lado * 0.012, y + lado * 0.02) for x, y in hoja], fill=(0, 0, 0, 110))
    sombra = sombra.filter(ImageFilter.GaussianBlur(lado * 0.015))
    img.alpha_composite(sombra)
    d.polygon(hoja, fill=(250, 250, 252, 255), outline=(170, 172, 182, 255))
    d.line(hoja + [hoja[0]], fill=(150, 152, 165, 255), width=max(2, lado // 90))
    d.polygon([(x1 - pliegue, y0), (x1 - pliegue, y0 + pliegue), (x1, y0 + pliegue)], fill=(214, 216, 226, 255))
    d.line([(x1 - pliegue, y0), (x1 - pliegue, y0 + pliegue), (x1, y0 + pliegue)], fill=(150, 152, 165, 255), width=max(2, lado // 90))
    # Banda inferior con el color de la marca.
    banda = degradado(int(x1 - x0), int(lado * 0.17), CORAL, VIOLETA).rotate(90, expand=True)
    banda = banda.resize((int(x1 - x0) - lado // 45, int(lado * 0.17)))
    img.paste(banda, (int(x0) + lado // 90, int(y1 - lado * 0.17) - lado // 90))
    # Gota en el centro de la hoja.
    pegar_gota(img, lado * 0.5, lado * 0.44, lado * 0.46)
    try:
        f = ImageFont.truetype("DejaVuSans-Bold.ttf", int(lado * 0.11))
        d = ImageDraw.Draw(img)
        d.text((lado * 0.5, y1 - lado * 0.095), "INK", font=f, fill=(255, 255, 255, 255), anchor="mm")
    except OSError:
        pass
    return img


def icono_pequeno(lado):
    """A 16-24 px el texto no se lee: hoja y gota grandes."""
    img = Image.new("RGBA", (256, 256), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    x0, y0, x1, y1 = 34, 8, 222, 248
    p = 56
    hoja = [(x0, y0), (x1 - p, y0), (x1, y0 + p), (x1, y1), (x0, y1)]
    d.polygon(hoja, fill=(250, 250, 252, 255))
    d.line(hoja + [hoja[0]], fill=(120, 122, 135, 255), width=12)
    d.polygon([(x1 - p, y0), (x1 - p, y0 + p), (x1, y0 + p)], fill=(200, 202, 212, 255))
    pegar_gota(img, 128, 140, 170, brillo=False)
    return img.resize((lado, lado), Image.LANCZOS)


def ico():
    grande = icono_documento()
    tams = [16, 24, 32, 48, 64, 128, 256]
    imgs = [icono_pequeno(t) if t <= 24 else grande.resize((t, t), Image.LANCZOS) for t in tams]
    dest = RAIZ / "assets" / "inkora_documento.ico"
    imgs[-1].save(dest, format="ICO", sizes=[(t, t) for t in tams], append_images=imgs[:-1])
    grande.resize((256, 256), Image.LANCZOS).save(RAIZ / "assets" / "inkora_documento_256.png")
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
