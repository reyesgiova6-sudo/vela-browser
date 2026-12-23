"""Genera los iconos de Vela (assets/icon.ico, icon.png, icon_64.rgba).

Uso: python scripts/make_icon.py
Requiere Pillow.
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
ASSETS.mkdir(exist_ok=True)


def bezier(p0, p1, p2, p3, steps=80):
    pts = []
    for i in range(steps + 1):
        t = i / steps
        mt = 1 - t
        x = mt**3 * p0[0] + 3 * mt**2 * t * p1[0] + 3 * mt * t**2 * p2[0] + t**3 * p3[0]
        y = mt**3 * p0[1] + 3 * mt**2 * t * p1[1] + 3 * mt * t**2 * p2[1] + t**3 * p3[1]
        pts.append((x, y))
    return pts


def path(*segments):
    pts = []
    for seg in segments:
        pts.extend(bezier(*seg))
    return pts


def vertical_gradient(size, top, bottom):
    img = Image.new("RGBA", size)
    px = img.load()
    for y in range(size[1]):
        t = y / max(1, size[1] - 1)
        c = tuple(int(top[i] * (1 - t) + bottom[i] * t) for i in range(3)) + (255,)
        for x in range(size[0]):
            px[x, y] = c
    return img


def make_master():
    S = 1024
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    # Fondo: cuadrado redondeado con degradado profundo.
    bg = vertical_gradient((S, S), (24, 28, 36), (8, 10, 14))
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle((40, 40, S - 40, S - 40), radius=220, fill=255)
    img.paste(bg, (0, 0), mask)

    # Halo cálido detrás de la llama.
    glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse((230, 260, 800, 850), fill=(245, 180, 92, 150))
    glow = glow.filter(ImageFilter.GaussianBlur(150))
    glow.putalpha(Image.composite(glow.getchannel("A"), Image.new("L", (S, S), 0), mask))
    img = Image.alpha_composite(img, glow)

    # Llama / vela: contorno con hueco interior.
    outer = path(
        ((512, 828), (350, 810), (238, 690), (262, 540)),
        ((262, 540), (284, 396), (420, 310), (512, 138)),
        ((512, 138), (604, 310), (740, 396), (762, 540)),
        ((762, 540), (786, 690), (674, 810), (512, 828)),
    )
    inner = path(
        ((512, 700), (432, 686), (384, 622), (398, 556)),
        ((398, 556), (412, 490), (464, 442), (512, 350)),
        ((512, 350), (560, 442), (612, 490), (626, 556)),
        ((626, 556), (640, 622), (592, 686), (512, 700)),
    )
    fmask = Image.new("L", (S, S), 0)
    fd = ImageDraw.Draw(fmask)
    fd.polygon(outer, fill=255)
    fd.polygon(inner, fill=0)
    # Pequeña chispa inferior.
    fd.ellipse((486, 742, 538, 794), fill=255)

    flame = vertical_gradient((S, S), (255, 226, 170), (240, 154, 62))
    img.paste(flame, (0, 0), fmask)

    # Brillo suave en el borde superior izquierdo.
    shine = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    sd = ImageDraw.Draw(shine)
    sd.arc((70, 70, S - 70, S - 70), 190, 255, fill=(255, 255, 255, 42), width=10)
    shine.putalpha(Image.composite(shine.getchannel("A"), Image.new("L", (S, S), 0), mask))
    img = Image.alpha_composite(img, shine)

    # Borde interior sutil.
    border = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    bd = ImageDraw.Draw(border)
    bd.rounded_rectangle((42, 42, S - 42, S - 42), radius=218, outline=(255, 255, 255, 28), width=6)
    img = Image.alpha_composite(img, border)
    return img


def main():
    master = make_master()
    master.save(ASSETS / "icon.png")
    sizes = [256, 128, 64, 48, 32, 24, 16]
    icons = [master.resize((s, s), Image.LANCZOS) for s in sizes]
    icons[0].save(ASSETS / "icon.ico", format="ICO", sizes=[(s, s) for s in sizes], append_images=icons[1:])
    icon64 = master.resize((64, 64), Image.LANCZOS).convert("RGBA")
    (ASSETS / "icon_64.rgba").write_bytes(icon64.tobytes())
    print("Iconos generados en", ASSETS)


if __name__ == "__main__":
    main()
