#!/usr/bin/env python3
"""Puts the portraits of the customers into the game.

    cargo run --release -p bake -- build/faces 4 faces
    python tools/pack_faces.py build/faces/faces.png
"""

import sys
from pathlib import Path

from PIL import Image

out = Path(__file__).resolve().parent.parent / "core/assets/faces.webp"
Image.open(sys.argv[1]).save(out, quality=86, alpha_quality=90, method=6, exact=True)
print(out.name, out.stat().st_size // 1024, "KB")
