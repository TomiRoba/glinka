#!/usr/bin/env python3
"""Stores the picture with all icons, patterns and tattoos. Run it after a change of them.

    glinka --atlas build/icons.png
    python tools/pack_icons.py build/icons.png
"""

import sys
from pathlib import Path

from PIL import Image

out = Path(__file__).resolve().parent.parent / "core/assets/icons.webp"
Image.open(sys.argv[1]).getchannel("A").convert("RGB").save(out, lossless=True, quality=100, method=6)
print(out.name, out.stat().st_size // 1024, "KB")
