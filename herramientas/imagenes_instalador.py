#!/usr/bin/env python3
"""Dibuja las imágenes del instalador de Inkora (instalador/*.bmp).

Uso: python3 herramientas/imagenes_instalador.py

- asistente.bmp: bienvenida (164 × 314), con un bocadillo que saluda.
- fin.bmp: última página, con «¡A dibujar!».
- adios.bmp: desinstalador.
- cabecera.bmp: cabecera de las páginas interiores (150 × 57).

Se dibujan al triple de tamaño y se reducen para que los bordes queden
suaves. Tipografías: Bangers y Fredoka (OFL), de assets/fuentes.
"""
import math
import pathlib
import random

from PIL import Image, ImageDraw, ImageFilter, ImageFont

RAIZ = pathlib.Path(__file__).resolve().parent.parent
FUENTES = RAIZ / "assets" / "fuentes"
K = 3  # sobremuestreo

FONDO_A = (22, 19, 33)
FONDO_B = (43, 32, 74)
ROSA = (255, 122, 142)
VIOLETA = (124, 92, 255)
ACENTO = (124, 134, 255)


def fuente(familia, archivo, tam):
    return ImageFont.truetype(str(FUENTES / familia / archivo), int(tam * K))


def degradado(w, h, a, b, vertical=True):
    img = Image.new("RGB", (w, h))
    px = img.load()
    for y in range(h):
        for x in range(w):
            t = (y / max(1, h - 1)) if vertical else (x / max(1, w - 1))
            # Un poco en diagonal.
            t = min(1.0, max(0.0, 0.8 * t + 0.2 * (x / max(1, w - 1))))
            px[x, y] = tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))
    return img


def trama(img, caja, color, paso, r_max, sentido=1):
    """Puntos de trama que crecen hacia una esquina (efecto cómic)."""
    capa = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(capa)
    x0, y0, x1, y1 = caja
    for j, y in enumerate(range(y0, y1, paso)):
        for i, x in enumerate(range(x0, x1, paso)):
            xx = x + (paso / 2 if j % 2 else 0)
            t = ((xx - x0) / (x1 - x0) + (y - y0) / (y1 - y0)) / 2
            if sentido < 0:
                t = 1 - t
            r = r_max * max(0.0, t - 0.15)
            if r > 0.4:
                d.ellipse((xx - r, y - r, xx + r, y + r), fill=color)
    img.alpha_composite(capa)


def trazo(img, puntos, grosor, c0, c1):
    """Pincelada que se afila en los extremos, con degradado de color."""
    capa = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(capa)
    n = len(puntos)
    for i in range(n - 1):
        t = i / (n - 1)
        g = grosor * math.sin(math.pi * t) ** 0.6
        c = tuple(int(c0[k] + (c1[k] - c0[k]) * t) for k in range(3)) + (235,)
        (xa, ya), (xb, yb) = puntos[i], puntos[i + 1]
        d.line((xa, ya, xb, yb), fill=c, width=max(1, int(g)))
        d.ellipse((xb - g / 2, yb - g / 2, xb + g / 2, yb + g / 2), fill=c)
    img.alpha_composite(capa)


def curva(p0, p1, p2, p3, n=120):
    pts = []
    for i in range(n + 1):
        t = i / n
        a, b, c, e = (1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t**3
        pts.append((a * p0[0] + b * p1[0] + c * p2[0] + e * p3[0],
                    a * p0[1] + b * p1[1] + c * p2[1] + e * p3[1]))
    return pts


def gota(img, cx, cy, alto):
    """La gota de tinta del logo, sacada del icono de la aplicación (sin su
    fondo), con una sombra suave."""
    icono = Image.open(RAIZ / "assets" / "inkora_icono_256.png").convert("RGBA")
    px = icono.load()
    mascara = Image.new("L", icono.size, 0)
    m = mascara.load()
    for y in range(icono.size[1]):
        for x in range(icono.size[0]):
            r, g, b, a = px[x, y]
            color = max(r, g, b) - min(r, g, b)
            if a > 0 and (color > 45 or max(r, g, b) > 110):
                m[x, y] = 255
    mascara = mascara.filter(ImageFilter.MinFilter(3)).filter(ImageFilter.GaussianBlur(0.7))
    caja = mascara.getbbox()
    gota = icono.crop(caja)
    gota.putalpha(mascara.crop(caja))
    esc = alto / gota.size[1]
    gota = gota.resize((int(gota.size[0] * esc), int(alto)), Image.LANCZOS)
    pos = (int(cx - gota.size[0] / 2), int(cy - alto / 2))
    sombra = Image.new("RGBA", img.size, (0, 0, 0, 0))
    negra = Image.new("RGBA", gota.size, (0, 0, 0, 120))
    sombra.paste(negra, (pos[0], pos[1] + int(5 * K)), gota.split()[3])
    img.alpha_composite(sombra.filter(ImageFilter.GaussianBlur(6 * K)))
    img.alpha_composite(gota, pos)


def bocadillo(img, caja, texto, tam, cola, inclinacion=-4):
    """Bocadillo blanco con borde negro, cola y texto en Bangers."""
    capa = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(capa)
    x0, y0, x1, y1 = caja
    borde = 2.2 * K
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    cola_pts = [(cx - (x1 - x0) * 0.12, cy), (cx + (x1 - x0) * 0.08, cy), cola]
    # Borde: figuras engordadas en negro, luego el blanco encima.
    d.ellipse((x0 - borde, y0 - borde, x1 + borde, y1 + borde), fill=(12, 10, 18, 255))
    d.polygon(cola_pts, fill=(12, 10, 18, 255))
    d.line(cola_pts[1:] + cola_pts[:1], fill=(12, 10, 18, 255), width=int(borde * 2))
    d.ellipse((x0, y0, x1, y1), fill=(255, 255, 255, 255))
    interior = [(cola_pts[0][0] + borde, cola_pts[0][1]), (cola_pts[1][0] - borde, cola_pts[1][1]),
                (cola[0] + (cx - cola[0]) * 0.12, cola[1] + (cy - cola[1]) * 0.12)]
    d.polygon(interior, fill=(255, 255, 255, 255))
    f = fuente("Bangers", "Bangers-Regular.ttf", tam)
    while f.getlength(texto) > (x1 - x0) * 0.8 and tam > 8:
        tam -= 1
        f = fuente("Bangers", "Bangers-Regular.ttf", tam)
    t = Image.new("RGBA", img.size, (0, 0, 0, 0))
    dt = ImageDraw.Draw(t)
    dt.text((cx, cy + tam * K * 0.04), texto, font=f, fill=(20, 16, 30, 255), anchor="mm")
    t = t.rotate(inclinacion, center=(cx, cy), resample=Image.BICUBIC)
    capa.alpha_composite(t)
    capa = capa.rotate(inclinacion * 0.6, center=(cx, cy), resample=Image.BICUBIC)
    img.alpha_composite(capa)


def estrellas(img, zona, n, semilla):
    random.seed(semilla)
    d = ImageDraw.Draw(img)
    x0, y0, x1, y1 = zona
    for _ in range(n):
        x, y = random.uniform(x0, x1), random.uniform(y0, y1)
        r = random.uniform(0.6, 1.6) * K
        a = random.randint(90, 200)
        d.line((x - r * 2, y, x + r * 2, y), fill=(255, 255, 255, a), width=max(1, int(K * 0.6)))
        d.line((x, y - r * 2, x, y + r * 2), fill=(255, 255, 255, a), width=max(1, int(K * 0.6)))


def lateral(texto_bocadillo, lema, semilla, cola_der=True):
    w, h = 164 * K, 314 * K
    img = degradado(w, h, FONDO_A, FONDO_B).convert("RGBA")
    trama(img, (0, int(h * 0.55), w, h), (124, 134, 255, 70), int(7 * K), 2.6 * K)
    trama(img, (0, 0, w, int(h * 0.3)), (255, 122, 142, 45), int(8 * K), 2.4 * K, sentido=-1)
    estrellas(img, (0, 0, w, h * 0.5), 14, semilla)
    # Pincelada detrás del logo.
    trazo(img, curva((-10 * K, 190 * K), (40 * K, 120 * K), (110 * K, 230 * K), (175 * K, 140 * K)),
          16 * K, ROSA, VIOLETA)
    gota(img, 82 * K, 150 * K, 92 * K)
    caja = (14 * K, 22 * K, 128 * K, 78 * K) if cola_der else (36 * K, 22 * K, 150 * K, 78 * K)
    cola = (90 * K, 98 * K) if cola_der else (74 * K, 98 * K)
    bocadillo(img, caja, texto_bocadillo, 25, cola)
    d = ImageDraw.Draw(img)
    f = fuente("Fredoka", "Fredoka-Bold.ttf", 30)
    d.text((82 * K + 2 * K, 236 * K + 2 * K), "Inkora", font=f, fill=(0, 0, 0, 120), anchor="mm")
    d.text((82 * K, 236 * K), "Inkora", font=f, fill=(255, 255, 255, 255), anchor="mm")
    f2 = fuente("ComicNeue", "ComicNeue-Bold.ttf", 10.5)
    for i, linea in enumerate(lema.split("\n")):
        d.text((82 * K, (262 + i * 14) * K), linea, font=f2, fill=(205, 200, 235, 255), anchor="mm")
    return img.resize((164, 314), Image.LANCZOS).convert("RGB")


def cabecera():
    w, h = 150 * K, 57 * K
    img = Image.new("RGBA", (w, h), (255, 255, 255, 255))
    trama(img, (0, 0, w, h), (124, 134, 255, 60), int(6 * K), 2.2 * K)
    trazo(img, curva((20 * K, 44 * K), (60 * K, 20 * K), (100 * K, 52 * K), (150 * K, 22 * K)),
          9 * K, ROSA, VIOLETA)
    gota(img, 122 * K, 28 * K, 40 * K)
    return img.resize((150, 57), Image.LANCZOS).convert("RGB")


def main():
    dest = RAIZ / "instalador"
    lateral("¡Hola!", "Dibuja, entinta\ny cuenta historias", 3).save(dest / "asistente.bmp")
    lateral("¡A dibujar!", "Tu estudio\nestá listo", 7, cola_der=False).save(dest / "fin.bmp")
    lateral("¡Hasta pronto!", "Gracias por\ndibujar con Inkora", 11).save(dest / "adios.bmp")
    cabecera().save(dest / "cabecera.bmp")
    print("imágenes del instalador listas")


if __name__ == "__main__":
    main()
