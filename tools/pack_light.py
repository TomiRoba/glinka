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
        Image.open(src / f"{time}.png").save(OUT / f"{time}.webp", quality=93, method=6)
        for view, quality in (("vase", 92), ("water", 90)):
            Image.open(src / f"{time}_{view}.png").save(OUT / f"{time}_{view}.webp", quality=quality, method=6)
        Image.open(src / f"{time}_soft.png").save(OUT / f"{time}_soft.webp", lossless=True)
    Image.open(src / "fire.png").convert("RGB").resize((512, 512), Image.BOX).save(OUT / "fire.webp", quality=88, method=6)
    for f in sorted(OUT.glob("*.webp")):
        print(f.name, f.stat().st_size // 1024, "KB")


if __name__ == "__main__":
    main()
