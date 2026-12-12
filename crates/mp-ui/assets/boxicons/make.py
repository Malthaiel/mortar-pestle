"""Makes Notes' picture font (Notes Icons plan step 1) from the makers' package.

    curl -sL https://registry.npmjs.org/@boxicons/core/-/core-1.0.6.tgz | tar xz
    python3 make.py package

Writes `boxicons-filled.ttf` and `names` beside this file. Every filled Boxicon is one
letter, U+F101 on with no gaps; `names` holds them in that order without `bx-`
(line i = U+F101 + i), from the package's own `boxicons-filled.json` (two pictures
share a drawing, so the font's glyph names are not the list). Changed from the
makers' font, nothing else:
- its units made the words font's (SF Pro Text: 2048 to the em), so the next two are exact;
- every picture moved down so its middle sits at half of the words font's x-height over the
  line the letters stand on (CSS `vertical-align: middle`); the makers' pictures
  stand on that line;
- its line measures made the words font's, so a line holding a picture keeps its words where
  they were (the line takes its tallest letter: M&P Notes chat 6's tag bug);
- its swaps (GSUB), glyph names (post) and second letter tables dropped.
Both numbers are read from `crates/mp-ui/fonts/out/SF-Pro-Text-Regular.otf` (Apple's
file, `fonts/fetch.sh`) each run, never typed here (Lexend's and Onest's 2026-12-09 to
2026-12-11, Rubik's before).
"""

import json
import sys
from pathlib import Path

from fontTools.pens.boundsPen import BoundsPen
from fontTools.ttLib import TTFont
from fontTools.ttLib.scaleUpem import scale_upem

HERE = Path(__file__).resolve().parent
WORDS = HERE.parents[3] / "crates/mp-ui/fonts/out/SF-Pro-Text-Regular.otf"
FIRST = 0xF101


def main(package: Path) -> None:
    words = TTFont(WORDS)
    upm, os2, hhea = words["head"].unitsPerEm, words["OS/2"], words["hhea"]

    makers = TTFont(package / "fonts/filled/boxicons-filled.ttf")
    k = upm / makers["head"].unitsPerEm
    before = {n: b and [v * k for v in b] for n in makers.getGlyphOrder() for b in [bounds(makers, n)]}
    font = TTFont(package / "fonts/filled/boxicons-filled.ttf")
    scale_upem(font, upm)

    down = round(upm / 2 - os2.sxHeight / 2)
    glyf, hmtx = font["glyf"], font["hmtx"]
    for name in font.getGlyphOrder():
        g = glyf[name]
        if g.numberOfContours > 0:
            g.coordinates.translate((0, -down))
    # The makers' glyph boxes say 0 where the drawing starts at 2 in 24 (a stale count):
    # each box counted again, and its left side bearing with it, so every picture keeps
    # its place across (a drawing's start less its bearing is where it is drawn).
    for name in font.getGlyphOrder():
        g = glyf[name]
        if g.numberOfContours != 0:
            g.recalcBounds(glyf)
            hmtx[name] = (hmtx[name][0], g.xMin)
    # Each drawing where the makers put it, `down` lower (a unit either way: scaling rounds).
    for name, b in before.items():
        a = bounds(font, name)
        assert (a is None) == (b is None), name
        if a:
            assert all(abs(x - y) <= 1 for x, y in zip(a, [b[0], b[1] - down, b[2], b[3] - down])), f"{name} moved: {b} to {a}"

    font["hhea"].ascent, font["hhea"].descent, font["hhea"].lineGap = hhea.ascent, hhea.descent, hhea.lineGap
    o = font["OS/2"]
    o.sTypoAscender, o.sTypoDescender, o.sTypoLineGap = os2.sTypoAscender, os2.sTypoDescender, os2.sTypoLineGap
    o.usWinAscent, o.usWinDescent = os2.usWinAscent, os2.usWinDescent
    o.fsSelection = (o.fsSelection & ~0x80) | (os2.fsSelection & 0x80)

    if "GSUB" in font:
        del font["GSUB"]
    font["post"].formatType = 3.0
    font["cmap"].tables = [t for t in font["cmap"].tables if (t.platformID, t.platEncID, t.format) == (3, 1, 4)]
    font.save(HERE / "boxicons-filled.ttf")

    codes = json.loads((package / "fonts/filled/boxicons-filled.json").read_text())
    pictures = sorted((c, n) for n, c in codes.items() if n.startswith("bx-"))
    assert [c for c, _ in pictures] == list(range(FIRST, FIRST + len(pictures))), "letters with gaps"
    letters = font.getBestCmap()
    assert all(c in letters for c, _ in pictures), "a name with no letter"
    (HERE / "names").write_text("".join(n[3:] + "\n" for _, n in pictures))
    print(f"{len(pictures)} pictures, moved down {down} of {upm}")


def bounds(font: TTFont, name: str):
    """Where a picture is drawn (its box placed by its side bearing), none when blank."""
    pen = BoundsPen(font.getGlyphSet())
    font.getGlyphSet()[name].draw(pen)
    return pen.bounds


if __name__ == "__main__":
    main(Path(sys.argv[1]))
