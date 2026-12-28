#!/usr/bin/env python3
"""Turns the pictures of tools/bake into the small files the game contains.

    cargo run --profile try -p bake -- build/light 96
    python tools/pack_light.py build/light
"""

import sys
from pathlib import Path

from PIL import Image

OUT = Path(__file__).resolve().parent.parent / "core/assets/light"


def main():
    src = Path(sys.argv[1])
    OUT.mkdir(parents=True, exist_ok=True)
    for time in ("day", "night"):
        # A part of the work can be packed alone.
        if (src / f"{time}_view.png").exists():
            Image.open(src / f"{time}_view.png").save(OUT / f"{time}_view.webp", quality=88, method=6)
            mask = Image.open(src / f"{time}_mask.png")
            mask.resize((mask.width * 2 // 3, mask.height * 2 // 3), Image.LANCZOS).save(OUT / f"{time}_mask.webp", quality=80, method=6)
        for place in ("meadow", "workshop", "hall"):
            name = f"{place}_{time}"
            if not (src / f"{name}.png").exists():
                continue
            Image.open(src / f"{name}.png").save(OUT / f"{name}.webp", quality=92, method=6)
            for view, quality in (("vase", 92), ("room", 90)):
                Image.open(src / f"{name}_{view}.png").save(OUT / f"{name}_{view}.webp", quality=quality, method=6)
            Image.open(src / f"{name}_soft.png").save(OUT / f"{name}_soft.webp", lossless=True)
    for f in sorted(OUT.glob("*.webp")):
        print(f.name, f.stat().st_size // 1024, "KB")


if __name__ == "__main__":
    main()
