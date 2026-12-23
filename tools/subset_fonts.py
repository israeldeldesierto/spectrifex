r"""Cuts the Lucide icon font down to the icons Spectrifex draws.

The icons are found as `\u{eXXX}` in the sources of `spectrifex-ui`. The full
font lives in `crates/spectrifex-ui/assets/fonts/full/` (it is not compiled
into the program); the cut one is written next to it, where `lib.rs` includes
it. Run it again after adding an icon:

    python tools/subset_fonts.py

It needs fontTools (`pip install fonttools`). A test in `spectrifex-ui` checks
that every icon has its glyph in the cut font. The letters are the system's,
so there is nothing else to cut.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
FONTS = ROOT / "crates" / "spectrifex-ui" / "assets" / "fonts"


def icon_codepoints() -> set[int]:
    r"""The private-use code points of the icons written as `\u{eXXX}`."""
    found: set[int] = set()
    for source in (ROOT / "crates" / "spectrifex-ui" / "src").rglob("*.rs"):
        for match in re.finditer(r"\x5cu\{(e[0-9a-fA-F]{3})\}", source.read_text(encoding="utf-8")):
            found.add(int(match.group(1), 16))
    return found


def kit_icons() -> set[int]:
    """The icons fexarium-kit draws by itself, read from the copy cargo uses."""
    metadata = subprocess.run(
        ["cargo", "metadata", "--format-version", "1"], cwd=ROOT, capture_output=True, check=True
    )
    assets = next(p for p in json.loads(metadata.stdout)["packages"] if p["name"] == "fx-assets")
    source = Path(assets["manifest_path"]).parent / "src" / "icons.rs"
    codes = re.finditer(r"\x5cu\{(e[0-9a-fA-F]{3})\}", source.read_text(encoding="utf-8"))
    return {int(match.group(1), 16) for match in codes}


def keep_places(font: TTFont) -> None:
    """Makes each left bearing say where its outline starts.

    The full font writes zero for all of them and, once it is saved again, a
    renderer would push every icon to the left edge of its square.
    """
    glyf, metrics = font["glyf"], font["hmtx"]
    for name in font.getGlyphOrder():
        glyph = glyf[name]
        glyph.recalcBounds(glyf)
        advance, _ = metrics[name]
        metrics[name] = (advance, getattr(glyph, "xMin", 0))


def main() -> int:
    unicodes = icon_codepoints() | kit_icons()
    if not unicodes:
        print("no icon found in the sources", file=sys.stderr)
        return 1
    options = subset.Options()
    options.layout_features = []
    options.hinting = True
    options.glyph_names = False
    options.notdef_outline = True
    options.name_IDs = ["*"]
    font = TTFont(str(FONTS / "full" / "lucide.ttf"))
    # The ligatures of the full font (icon names typed as text) are not used,
    # and some of its layout tables do not even parse.
    for table in ("GSUB", "GPOS", "GDEF"):
        if table in font:
            del font[table]
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=sorted(unicodes))
    subsetter.subset(font)
    keep_places(font)
    target = FONTS / "lucide.ttf"
    subset.save_font(font, str(target), options)
    font.close()
    print(f"{len(unicodes)} icons, {target.stat().st_size} bytes -> {target}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
