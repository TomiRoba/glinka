#!/usr/bin/env python3
"""Puts the portraits of the customers and of the guests of the auction into the game.

    cargo run --release -p bake -- build/faces 4 faces
    cargo run --release -p bake -- build/guests 3 guests
    python tools/pack_faces.py build/faces/faces.png
    python tools/pack_faces.py build/guests
"""

import io
import sys
from pathlib import Path

from PIL import Image

assets = Path(__file__).resolve().parent.parent / "core/assets"
source = Path(sys.argv[1])
if source.is_dir():
    # One picture after the other, each with its length before it.
    out = assets / "guests.bin"
    data = b""
    for f in sorted(source.glob("guest*.png")):
        b = io.BytesIO()
        Image.open(f).save(b, "webp", quality=84, alpha_quality=88, method=6, exact=True)
        data += len(b.getvalue()).to_bytes(4, "little") + b.getvalue()
    out.write_bytes(data)
else:
    out = assets / "faces.webp"
    Image.open(source).save(out, quality=86, alpha_quality=90, method=6, exact=True)
print(out.name, out.stat().st_size // 1024, "KB")
