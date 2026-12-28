#!/usr/bin/env python3
"""Cuts the fonts down to the letters the game uses.

    npm i --prefix build/fonts @fontsource/nunito @fontsource/m-plus-rounded-1c @fontsource/jua @fontsource/noto-sans-sc
    pip install fonttools brotli
    python tools/make_fonts.py build/fonts/node_modules/@fontsource

Run it again after changing a text in Japanese, Korean or Chinese.
"""

import sys
import tempfile
from pathlib import Path

from fontTools import merge, subset
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "core/assets/fonts"
NAMES = "한국어日本語中文"


def cut(sources, letters, out):
    left, parts = set(map(ord, letters)), []
    with tempfile.TemporaryDirectory() as tmp:
        for f in sources:
            font = TTFont(f)
            have = left & set(font.getBestCmap())
            if not have:
                continue
            left -= have
            o = subset.Options(layout_features=[], hinting=False, notdef_outline=True, name_IDs=[0, 1, 2, 13, 14], drop_tables=["GSUB", "GPOS", "GDEF", "vhea", "vmtx", "VORG", "BASE", "gasp", "STAT", "DSIG", "meta"])
            s = subset.Subsetter(o)
            s.populate(unicodes=have)
            s.subset(font)
            font.flavor = None
            p = Path(tmp) / f"{len(parts)}.ttf"
            font.save(p)
            parts.append(str(p))
        font = TTFont(parts[0]) if len(parts) == 1 else merge.Merger().merge(parts)
        font.save(out)
    missing = "".join(map(chr, sorted(left)))
    print(out.name, out.stat().st_size // 1024, "KB", len(parts), "parts", f"missing: {missing}" if missing else "")


def main():
    src = Path(sys.argv[1])
    OUT.mkdir(parents=True, exist_ok=True)
    text = {p.stem: set(p.read_text("utf-8")) - {"\n"} for p in (ROOT / "core/lang").glob("*.txt")}
    plain = {chr(c) for c in (*range(32, 127), *range(0xA0, 0x180), *range(0x400, 0x460), 0x490, 0x491, *b"")} | set("–—‘’“”„…•×→←%+")
    n = src / "nunito/files"
    for weight, name in ((700, "text"), (900, "head")):
        files = [n / f"nunito-{s}-{weight}-normal.woff2" for s in ("latin", "latin-ext", "cyrillic", "cyrillic-ext")]
        cut(files, plain - {chr(c) for c in range(0x80, 0xA0)}, OUT / f"{name}.ttf")
    for lang, pack, weight in (("ja", "m-plus-rounded-1c", 800), ("ko", "jua", 400), ("zh", "noto-sans-sc", 800)):
        letters = {c for c in text[lang] | set(NAMES) if ord(c) > 0x2E7F}
        files = sorted((src / pack / "files").glob(f"*-{weight}-normal*.woff2"), key=lambda p: ("japanese" not in p.name and "korean" not in p.name and "chinese" not in p.name, p.name))
        cut(files, letters, OUT / f"{lang}.ttf")


if __name__ == "__main__":
    main()
