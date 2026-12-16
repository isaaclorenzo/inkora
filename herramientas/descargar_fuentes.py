#!/usr/bin/env python3
"""Descarga la colección de fuentes que Inkora trae de fábrica.

Todas vienen de Google Fonts y tienen licencias libres (SIL Open Font
License o Apache 2.0) que permiten distribuirlas con el programa. Se guardan
en assets/fuentes/<Familia>/ con su licencia, y se escribe
assets/fuentes/catalogo.json con la categoría de cada familia.

Uso: python3 herramientas/descargar_fuentes.py   (desde la raíz del repositorio)
"""

import json
import re
import sys
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
DESTINO = RAIZ / "assets" / "fuentes"

# Estilos que se bajan: "R" normal, "B" negrita, "I" cursiva, "BI" negrita cursiva.
COMPLETA = ("R", "B", "I", "BI")
NEGRITA = ("R", "B")
NORMAL = ("R",)

# (categoría, [(familia, estilos)]). El orden de las categorías es el del selector.
CATALOGO = [
    ("Cómic y bocadillos", [
        ("Comic Neue", COMPLETA), ("Bangers", NORMAL), ("Comic Relief", NEGRITA),
        ("Patrick Hand", NORMAL), ("Patrick Hand SC", NORMAL), ("Short Stack", NORMAL),
        ("Coming Soon", NORMAL), ("Walter Turncoat", NORMAL), ("Schoolbell", NORMAL),
        ("Gochi Hand", NORMAL), ("Architects Daughter", NORMAL), ("Kalam", NEGRITA),
        ("Love Ya Like A Sister", NORMAL), ("Just Another Hand", NORMAL),
        ("Chewy", NORMAL), ("Bubblegum Sans", NORMAL), ("Boogaloo", NORMAL),
        ("Luckiest Guy", NORMAL), ("Fredoka", NEGRITA), ("Sniglet", NEGRITA),
        ("Carter One", NORMAL), ("Lilita One", NORMAL), ("Titan One", NORMAL),
        ("Londrina Solid", NORMAL), ("Baloo 2", NEGRITA), ("Mali", COMPLETA),
        ("Itim", NORMAL), ("Grandstander", NEGRITA), ("Sour Gummy", NORMAL),
        ("Bowlby One SC", NORMAL), ("Ranchers", NORMAL), ("Slackey", NORMAL),
        ("Spicy Rice", NORMAL), ("Sigmar One", NORMAL), ("Lemon", NORMAL),
    ]),
    ("Onomatopeyas y efectos", [
        ("Permanent Marker", NORMAL), ("Rock Salt", NORMAL), ("Knewave", NORMAL),
        ("Freckle Face", NORMAL), ("Creepster", NORMAL), ("Nosifer", NORMAL),
        ("Butcherman", NORMAL), ("Eater", NORMAL), ("Metal Mania", NORMAL),
        ("Frijole", NORMAL), ("Rubik Wet Paint", NORMAL), ("Rubik Glitch", NORMAL),
        ("Rubik Dirt", NORMAL), ("Rubik Beastly", NORMAL), ("Rubik Puddles", NORMAL),
        ("Rubik Moonrocks", NORMAL), ("Rubik Burned", NORMAL), ("Rubik Bubbles", NORMAL),
        ("Rubik Vinyl", NORMAL), ("Rubik Iso", NORMAL), ("Rubik Mono One", NORMAL),
        ("Bungee", NORMAL), ("Bungee Shade", NORMAL), ("Bungee Inline", NORMAL), ("Faster One", NORMAL), ("Monoton", NORMAL),
        ("Black Ops One", NORMAL), ("Russo One", NORMAL), ("Fugaz One", NORMAL),
        ("Passion One", NEGRITA), ("Ultra", NORMAL), ("Rammetto One", NORMAL),
        ("Holtwood One SC", NORMAL), ("Shojumaru", NORMAL), ("Kavoon", NORMAL),
        ("Jolly Lodger", NORMAL), ("Mystery Quest", NORMAL), ("Emblema One", NORMAL),
        ("Shrikhand", NORMAL), ("Fascinate", NORMAL), ("Londrina Shadow", NORMAL),
        ("Londrina Sketch", NORMAL), ("Cabin Sketch", NEGRITA), ("Bagel Fat One", NORMAL),
        ("Modak", NORMAL), ("Tilt Warp", NORMAL),
        ("Bungee Outline", NORMAL), ("Sedgwick Ave Display", NORMAL),
    ]),
    # Las fuentes japonesas y coreanas pesan mucho (miles de caracteres): se
    # incluyen las más útiles para rotular y el resto se descarga desde la app.
    # Arial, Times, Courier, Calibri o Comic Sans no hacen falta: Inkora usa
    # también las fuentes instaladas en Windows.
    ("Japonesa (manga)", [
        ("Dela Gothic One", NORMAL), ("Reggae One", NORMAL), ("RocknRoll One", NORMAL), ("DotGothic16", NORMAL), ("Hachi Maru Pop", NORMAL),
    ]),
    ("Coreana (webtoon)", [
        ("Black Han Sans", NORMAL), ("Do Hyeon", NORMAL),
        ("Gugi", NORMAL), ("Single Day", NORMAL), ("Cute Font", NORMAL),
    ]),
    ("Manuscrita", [
        ("Caveat", NEGRITA), ("Indie Flower", NORMAL), ("Shadows Into Light", NORMAL),
        ("Amatic SC", NEGRITA), ("Handlee", NORMAL), ("Neucha", NORMAL),
        ("Gloria Hallelujah", NORMAL), ("Annie Use Your Telescope", NORMAL),
        ("Covered By Your Grace", NORMAL), ("Reenie Beanie", NORMAL),
        ("Nothing You Could Do", NORMAL), ("Homemade Apple", NORMAL),
        ("The Girl Next Door", NORMAL), ("Sue Ellen Francisco", NORMAL),
        ("Waiting for the Sunrise", NORMAL), ("Zeyada", NORMAL), ("Bad Script", NORMAL), ("Kristi", NORMAL), ("Delius", NORMAL),
        ("Pangolin", NORMAL), ("Sriracha", NORMAL), ("Swanky and Moo Moo", NORMAL),
    ]),
    ("Caligrafía", [
        ("Dancing Script", NEGRITA), ("Pacifico", NORMAL), ("Lobster", NORMAL),
        ("Great Vibes", NORMAL), ("Satisfy", NORMAL), ("Sacramento", NORMAL),
        ("Allura", NORMAL), ("Parisienne", NORMAL), ("Kaushan Script", NORMAL),
        ("Yellowtail", NORMAL), ("Cookie", NORMAL), ("Courgette", NORMAL),
        ("Marck Script", NORMAL), ("Mr Dafoe", NORMAL), ("Mrs Saint Delafield", NORMAL),
        ("Tangerine", NEGRITA), ("Alex Brush", NORMAL), ("Pinyon Script", NORMAL),
        ("Italianno", NORMAL), ("Playball", NORMAL), ("Damion", NORMAL),
        ("Monsieur La Doulaise", NORMAL), ("Herr Von Muellerhoff", NORMAL),
        ("Rouge Script", NORMAL), ("Berkshire Swash", NORMAL), ("Lobster Two", COMPLETA),
    ]),
    ("Sin serifa", [
        ("Roboto", COMPLETA), ("Open Sans", COMPLETA), ("Lato", COMPLETA),
        ("Montserrat", COMPLETA), ("Poppins", NEGRITA), ("Inter", NEGRITA),
        ("Raleway", NEGRITA), ("Nunito", NEGRITA), ("Ubuntu", NEGRITA),
        ("Noto Sans", NEGRITA), ("PT Sans", NEGRITA), ("Source Sans 3", NEGRITA),
        ("Work Sans", NEGRITA), ("Rubik", NEGRITA), ("Mulish", NEGRITA),
        ("Fira Sans", NEGRITA), ("IBM Plex Sans", NEGRITA), ("DM Sans", NEGRITA),
        ("Josefin Sans", NEGRITA), ("Quicksand", NEGRITA), ("Comfortaa", NEGRITA),
        ("Varela Round", NORMAL),
        ("Roboto Condensed", NEGRITA), ("Barlow", NEGRITA), ("Barlow Condensed", NEGRITA),
        ("Manrope", NEGRITA), ("Outfit", NEGRITA), ("Lexend", NEGRITA),
        ("Space Grotesk", NEGRITA), ("Kanit", NEGRITA), ("Exo 2", NEGRITA),
        ("Cabin", NEGRITA), ("Libre Franklin", NEGRITA), ("Hind", NEGRITA),
        ("Titillium Web", NEGRITA), ("Archivo", NEGRITA), ("Asap", NEGRITA),
        ("Figtree", NEGRITA), ("Plus Jakarta Sans", NEGRITA), ("Sora", NEGRITA),
    ]),
    ("Con serifa", [
        ("Playfair Display", NEGRITA), ("Merriweather", NORMAL), ("Lora", NEGRITA),
        ("PT Serif", NEGRITA), ("Noto Serif", NEGRITA), ("Source Serif 4", NEGRITA),
        ("Libre Baskerville", ("R", "B", "I")), ("Crimson Text", NEGRITA),
        ("EB Garamond", NEGRITA), ("Cormorant Garamond", NORMAL), ("Roboto Slab", NEGRITA), ("Bitter", NEGRITA),
        ("Spectral", NEGRITA), ("Zilla Slab", NEGRITA), ("Arvo", NEGRITA),
        ("Old Standard TT", NORMAL), ("Cardo", NORMAL),
        ("Domine", NEGRITA), ("Alegreya", NEGRITA), ("Vollkorn", NEGRITA),
        ("DM Serif Display", ("R", "I")), ("Abril Fatface", NORMAL),
        ("Alfa Slab One", NORMAL), ("Josefin Slab", NEGRITA), ("IBM Plex Serif", NEGRITA),
    ]),
    ("Rótulos", [
        ("Oswald", NEGRITA), ("Bebas Neue", NORMAL), ("Anton", NORMAL),
        ("Archivo Black", NORMAL), ("Righteous", NORMAL), ("Staatliches", NORMAL),
        ("Squada One", NORMAL), ("Teko", NEGRITA), ("Big Shoulders", NEGRITA),
        ("Bowlby One", NORMAL), ("Paytone One", NORMAL), ("Days One", NORMAL),
        ("Changa One", ("R", "I")), ("Racing Sans One", NORMAL), ("Alumni Sans", NEGRITA),
        ("League Spartan", NEGRITA), ("Fjalla One", NORMAL), ("Francois One", NORMAL),
        ("Saira Stencil", NORMAL), ("Stardos Stencil", NEGRITA),
        ("Allerta Stencil", NORMAL), ("Orbitron", NEGRITA), ("Audiowide", NORMAL),
        ("Michroma", NORMAL), ("Poller One", NORMAL), ("Chango", NORMAL),
    ]),
    ("Retro y píxel", [
        ("Press Start 2P", NORMAL), ("VT323", NORMAL), ("Silkscreen", NEGRITA),
        ("Pixelify Sans", NEGRITA), ("Jersey 10", NORMAL), ("Tiny5", NORMAL),
        ("Special Elite", NORMAL), ("Courier Prime", COMPLETA), ("Monofett", NORMAL),
        ("Bungee Hairline", NORMAL), ("Codystar", NORMAL), ("Wallpoet", NORMAL),
    ]),
    ("Monoespaciada", [
        ("Roboto Mono", NEGRITA), ("Source Code Pro", NEGRITA), ("Fira Code", NEGRITA),
        ("JetBrains Mono", NEGRITA), ("IBM Plex Mono", NEGRITA), ("Space Mono", NEGRITA), ("Inconsolata", NEGRITA), ("Ubuntu Mono", NEGRITA),
    ]),
    ("Fantasía y época", [
        ("Cinzel", NEGRITA), ("Cinzel Decorative", NEGRITA), ("UnifrakturMaguntia", NORMAL),
        ("Pirata One", NORMAL), ("Grenze Gotisch", NEGRITA), ("New Rocker", NORMAL),
        ("MedievalSharp", NORMAL), ("Metamorphous", NORMAL), ("Uncial Antiqua", NORMAL),
        ("Almendra", NEGRITA), ("IM Fell English", ("R", "I")), ("Fredericka the Great", NORMAL),
        ("Rye", NORMAL), ("Smokum", NORMAL), ("Sancreek", NORMAL), ("Ewert", NORMAL),
        ("Macondo", NORMAL), ("Germania One", NORMAL), ("Aclonica", NORMAL),
        ("Griffy", NORMAL), ("Henny Penny", NORMAL), ("Mountains of Christmas", NEGRITA),
    ]),
]

SUFIJOS = {"R": "Regular", "B": "Bold", "I": "Italic", "BI": "BoldItalic"}


def leer_lista(familia):
    url = "https://fonts.google.com/download/list?family=" + urllib.parse.quote(familia)
    with urllib.request.urlopen(url, timeout=60) as r:
        texto = r.read().decode("utf-8")
    return json.loads(texto[texto.index("{"):])["manifest"]


def elegir(refs, estilos):
    """Elige los archivos de cada estilo (prefiere los estáticos)."""
    ttf = [f for f in refs if f["filename"].lower().endswith((".ttf", ".otf"))]
    estaticos = [f for f in ttf if "VariableFont" not in f["filename"]]
    elegidos = {}
    if estaticos:
        # Familias con anchos (Roboto_Condensed...): el prefijo más corto es la normal.
        prefijos = {Path(f["filename"]).stem.rsplit("-", 1)[0] for f in estaticos if "-" in f["filename"]}
        base = min(prefijos, key=len) if prefijos else None
        for e in estilos:
            for f in estaticos:
                stem = Path(f["filename"]).stem
                if base is None or stem == f"{base}-{SUFIJOS[e]}":
                    elegidos[e] = f
                    break
        if "R" not in elegidos:
            elegidos["R"] = estaticos[0]
    else:
        # Solo variable: la vertical (no cursiva) basta para el estilo normal.
        rectas = [f for f in ttf if "Italic" not in f["filename"]] or ttf
        elegidos["R"] = rectas[0]
        cursivas = [f for f in ttf if "Italic" in f["filename"]]
        if "I" in estilos and cursivas:
            elegidos["I"] = cursivas[0]
    return elegidos


def bajar(familia, estilos, categoria):
    carpeta = DESTINO / re.sub(r"[^A-Za-z0-9]+", "", familia)
    carpeta.mkdir(parents=True, exist_ok=True)
    m = leer_lista(familia)
    archivos = {}
    for e, f in elegir(m["fileRefs"], estilos).items():
        nombre = Path(f["filename"]).name
        ruta = carpeta / nombre
        if not ruta.exists():
            with urllib.request.urlopen(f["url"], timeout=120) as r:
                ruta.write_bytes(r.read())
        archivos[e] = f"{carpeta.name}/{nombre}"
    licencia = None
    for f in m["files"]:
        if f["filename"].upper().startswith(("OFL", "LICENSE", "UFL")):
            licencia = f["filename"]
            (carpeta / licencia).write_text(f["contents"], encoding="utf-8")
            break
    return {"familia": familia, "categoria": categoria, "archivos": archivos, "licencia": licencia}


def catalogo_google():
    """Lista de todas las familias de Google Fonts (para descargarlas desde la app)."""
    with urllib.request.urlopen("https://fonts.google.com/metadata/fonts", timeout=120) as r:
        t = r.read().decode("utf-8")
    d = json.loads(t[t.index("{"):])
    salida = []
    for f in d["familyMetadataList"]:
        if not f.get("isOpenSource", True):
            continue
        subs = f.get("subsets", [])
        escritura = "ja" if "japanese" in subs else "ko" if "korean" in subs else ""
        salida.append([f["family"], f["category"], f.get("popularity", 9999), escritura])
    salida.sort(key=lambda x: x[2])
    ruta = RAIZ / "crates" / "inkora-text" / "datos" / "google_fonts.json"
    ruta.parent.mkdir(parents=True, exist_ok=True)
    ruta.write_text(json.dumps(salida, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    print(f"catálogo de Google Fonts: {len(salida)} familias")


def main():
    catalogo_google()
    trabajos = []
    vistos = set()
    for cat, familias in CATALOGO:
        for fam, est in familias:
            if fam in vistos:
                continue
            vistos.add(fam)
            trabajos.append((fam, est, cat))
    resultado, fallos = [], []
    with ThreadPoolExecutor(8) as ex:
        futuros = [(t, ex.submit(bajar, *t)) for t in trabajos]
        for t, fu in futuros:
            try:
                resultado.append(fu.result())
            except Exception as e:  # noqa: BLE001
                fallos.append((t[0], str(e)))
    (DESTINO / "catalogo.json").write_text(
        json.dumps({"familias": resultado}, ensure_ascii=False, indent=1), encoding="utf-8"
    )
    total = sum(p.stat().st_size for p in DESTINO.rglob("*") if p.is_file())
    print(f"{len(resultado)} familias, {total / 1e6:.1f} MB")
    for f, e in fallos:
        print("FALLO", f, e, file=sys.stderr)


if __name__ == "__main__":
    main()
