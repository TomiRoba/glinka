#!/usr/bin/env python3
"""Turns two square pictures of the vase into all icons of the game.

    glinka --shot build/light.png --size 1024x1024 --icon light
    glinka --shot build/dark.png --size 1024x1024 --icon dark
    python tools/make_icon.py build/light.png build/dark.png
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
RES = ROOT / "android/res"


def rounded(art, size):
    big = art.resize((size * 4, size * 4), Image.LANCZOS).convert("RGBA")
    mask = Image.new("L", big.size)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, size * 4 - 1, size * 4 - 1), size * 4 // 5, fill=255)
    big.putalpha(mask)
    return big.resize((size, size), Image.LANCZOS)


def save(image, file, **kw):
    file.parent.mkdir(parents=True, exist_ok=True)
    image.save(file, **kw)


def main():
    for path, name, launcher in ((sys.argv[1], "light", "ic_launcher"), (sys.argv[2], "dark", "ic_launcher_dark")):
        art = Image.open(path).convert("RGB")
        # Launchers show the inner two thirds of an adaptive icon and move the rest a little.
        save(art.resize((432, 432), Image.LANCZOS), RES / f"drawable-nodpi/icon_{name}.webp", quality=92)
        edge = art.width // 6
        art = art.crop((edge, edge, art.width - edge, art.height - edge))
        # Android 7 and older.
        for density, size in (("mdpi", 48), ("xhdpi", 96), ("xxhdpi", 144)):
            save(rounded(art, size), RES / f"mipmap-{density}/{launcher}.png", optimize=True)
        save(rounded(art, 128), ROOT / f"desktop/icon/{name}.png", optimize=True)
        if name == "light":
            save(rounded(art, 256), ROOT / "desktop/icon/glinka.ico", sizes=[(n, n) for n in (16, 32, 48, 256)])


if __name__ == "__main__":
    main()
