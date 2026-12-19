"""Original MIT test outlines. Run with uv run --with fonttools==4.68.0."""
from pathlib import Path
from fontTools.ttLib.tables._c_m_a_p import CmapSubtable
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen


def outline(width):
    pen = TTGlyphPen(None)
    if width:
        pen.moveTo((0, 0))
        pen.lineTo((0, 600))
        pen.lineTo((width, 300))
        pen.closePath()
    return pen.glyph()


def fixture(file, family, chars, advance, weight=400):
    names = [".notdef"] + [f"uni{ord(c):04X}" for c in chars]
    font = FontBuilder(1000, isTTF=True)
    font.setupGlyphOrder(names)
    font.setupCharacterMap(dict(zip(map(ord, chars), names[1:])))
    font.setupGlyf({n: outline(0 if n == "uni0020" else 100 + i * 10)
                   for i, n in enumerate(names)})
    widths = {n: (advance if i else 700, 0) for i, n in enumerate(names)}
    font.setupHorizontalMetrics(widths)
    font.setupHorizontalHeader(ascent=800, descent=-200)
    font.setupVerticalMetrics({n: (1000, 100) for n in names})
    font.setupVerticalHeader(ascent=800, descent=-200)
    font.setupNameTable({
        "familyName": {"en": family, "ja": family + "書体"},
        "styleName": "Regular", "fullName": family,
        "psName": "Elidex" + str(weight),
        "copyright": "Copyright 2026 elidex contributors",
        "licenseDescription": "MIT License (see the repository LICENSE).",
    })
    font.setupOS2(fsType=0, usWeightClass=weight, sTypoAscender=800,
                  sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
    font.setupPost()
    if file == "kana":
        variants = CmapSubtable.newSubtable(14)
        variants.platformID, variants.platEncID, variants.language = 0, 5, 0
        variants.cmap = {}
        variants.uvsDict = {0xFE0F: [(0x2764, "uni6F22")]}
        font.font["cmap"].tables.append(variants)
        addOpenTypeFeaturesFromString(font.font, """
            languagesystem DFLT dflt;
            languagesystem kana dflt;
            feature liga {
                sub uni3042 uni3044 uni3046 by uni6F22;
            } liga;
            feature kern {
                pos uni3044 uni3046 200;
                pos uni3044 uni3042 -200;
            } kern;
        """)
    font.font["head"].created = font.font["head"].modified = 3900000000
    font.font.recalcTimestamp = False
    font.save(Path(__file__).with_name(file + ".ttf"))


fixture("latin", "Straße Å", " ABאגÅ❤", 500)
fixture("alternate", "Straße Å", " AB", 600)
fixture("medium", "Straße Å", " AB漢", 500, 500)
fixture("kana", "Kana", " あ漢いうב❤\u00a0\ue001", 800)
