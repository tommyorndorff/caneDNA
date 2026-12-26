#!/usr/bin/env python3
"""Import the Dickerson 8014 (1949) taper from "Rod Design" (p. 47).

Hand-transcribed from the book's table: an 8' 2-piece 6-weight, 14/64"
ferrule (15/64" for the 1952 version), measured over the original varnish
("deduct .006-inch"). The table lists each section separately, with "0" at the
LARGE end of the section (butt section 0 = handle end, tip section 0 = ferrule
end), so rod stations measured from the tip are:

  tip section:  48 - n   (n=48 -> station 0 at the tip, n=0 -> station 48)
  butt section: 96 - n   (n=48 -> station 48 at the ferrule, n=0 -> station 96)

Both sections have a value at the ferrule (tip .222, butt .236 -- the step is
the ferrule shoulder). The library keeps one value per station, so the butt
side (.236) is recorded at 48" and the tip side is noted in `notes`.

The 1949 columns are imported as "Dickerson 8014 (1949)"; the 1952 columns of
the same table (slightly different dimensions, 15/64" ferrule) as
"Dickerson 8014 (1952)", so the two revisions can be overlaid.

A second model, "Dickerson 8014 (1949, bare cane)", applies the book's
"deduct .006-inch" note: every dimension is printed - .006. This matches the
handwritten radii on the owner's annotated copy (radius = (printed - .006)/2,
e.g. .360 -> .177, .222 -> .108); those are stored here as diameters so they
compare directly with the rest of the library.

Output: data/sources/dickerson_8014.json
Run build_library.py afterwards to merge into tapers.json.
"""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "data" / "sources" / "dickerson_8014.json"

# (n as printed, butt, tip) -- 1949 columns, exactly as printed.
TABLE_1949 = [
    (0, .375, .222), (5, .375, .212), (10, .360, .200), (15, .332, .187),
    (20, .320, .174), (25, .303, .160), (30, .287, .145), (35, .276, .125),
    (40, .260, .106), (45, .242, .090), (48, .236, .081),
]

# 1952 columns of the same table (15/64" ferrule), exactly as printed.
TABLE_1952 = [
    (0, .375, .222), (5, .375, .208), (10, .360, .196), (15, .328, .182),
    (20, .316, .170), (25, .298, .156), (30, .282, .141), (35, .272, .121),
    (40, .256, .102), (45, .238, .086), (48, .232, .077),
]

VARNISH = 0.006  # "Deduct .006-inch" (book note)

# Handwritten radii from the annotated copy (butt, tip), n = 0..48. The first two
# butt values are hard to read in the photo; they are (.375-.006)/2 = .1845.
HANDWRITTEN_RADII = {
    0: (.1845, .108), 5: (.1845, .103), 10: (.177, .097), 15: (.163, .0905),
    20: (.157, .084), 25: (.1485, .077), 30: (.1405, .0695), 35: (.135, .0595),
    40: (.127, .05), 45: (.118, .042), 48: (.115, .0375),
}
for n, butt, tip in TABLE_1949:  # sanity: handwritten radii == (printed - .006)/2
    hb, ht = HANDWRITTEN_RADII[n]
    assert abs(hb - (butt - VARNISH) / 2) < 6e-4, (n, "butt", hb, butt)
    assert abs(ht - (tip - VARNISH) / 2) < 6e-4, (n, "tip", ht, tip)


def build(table):
    points = {}
    for n, butt, tip in table:
        points[float(96 - n)] = butt
        points[float(48 - n)] = tip
    # station 48 appears in both sections; butt side wins (see docstring).
    points[48.0] = table[-1][1]
    stations = sorted(points)
    return stations, [round(points[s], 4) for s in stations]


stations, dimensions = build(TABLE_1949)
bare_table = [(n, round(b - VARNISH, 4), round(t - VARNISH, 4)) for n, b, t in TABLE_1949]
bare_stations, bare_dimensions = build(bare_table)

model = {
    "name": "Dickerson 8014 (1949)",
    "type": "Fly-Rod",
    "length": 96.0,
    "action_length": 96.0,
    "line_weight": 6,
    "pieces": 2,
    "ferrule1_size": "14/64",
    "ferrule1_loc": 48.0,
    "notes": (
        "Dickerson 8014, 1949 version; 8' 2-piece, 6-weight (\"a very nice "
        "6-weight\"). Dimensions are as published, measured over the original "
        "varnish; the source says to deduct .006\" for the bare cane. Geometry "
        "(hex vs. quad) is not stated. Published as separate tip and butt "
        "tables at 5\" steps; merged here by station from the tip. The tip "
        "section reads .222 at the ferrule where the butt section reads .236 "
        "(ferrule shoulder); .236 is recorded at 48\". Because the book counts from each "
        "section's large end, tip-section stations land at 3, 8, 13... inches from the tip. "
        "A 1952 version "
        "of this rod (15/64\" ferrule) appears in the same table but is not "
        "imported."
    ),
    "dimensions": dimensions,
    "stations": stations,
    "stresses": [],
    "guide_spacings": [],
    "guide_sizes": [],
    "provenance": {
        "source": "Rod Design (book table, hand-transcribed)",
        "author": "Dickerson 8014 as measured/published in Rod Design, p. 47 (author not recorded)",
        "source_url": "",
        "collection": "Rod Design, p. 47: Dickerson 8014 (1949 and 1952)",
        "license": "Published dimensions of a historical rod; attribution preserved, remove on request.",
        "imported": "2026-12-24",
    },
}

URL = "https://www.reddit.com/r/flyfishing/comments/1ysxr1k/lets_make_a_bamboo_fly_rod_part_3/"

bare = json.loads(json.dumps(model))  # deep copy
bare.update({
    "name": "Dickerson 8014 (1949, bare cane)",
    "dimensions": bare_dimensions,
    "stations": bare_stations,
    "notes": (
        "Dickerson 8014, 1949 version; 8' 2-piece, 6-weight. Same table as "
        "'Dickerson 8014 (1949)' with the book's \"deduct .006-inch\" applied to "
        "every dimension, i.e. estimated bare-cane (unvarnished) dimensions. "
        "Cross-checked against handwritten radii on an annotated copy of the "
        "page ((printed - .006)/2). Geometry (hex vs. quad) is not stated. "
        "Station layout follows the varnished entry: the tip section reads .075 "
        "at the ferrule where the butt section reads .230 (ferrule shoulder); "
        "the butt value is recorded at 48\". Tip-section stations land at 3, 8, "
        "13... inches from the tip. Annotated page photo from " + URL
    ),
})
bare["provenance"]["source_url"] = URL

# 1952 version: as printed (over varnish), 15/64" ferrule.
stations52, dimensions52 = build(TABLE_1952)
v52 = json.loads(json.dumps(model))
v52.update({
    "name": "Dickerson 8014 (1952)",
    "ferrule1_size": "15/64",
    "dimensions": dimensions52,
    "stations": stations52,
    "notes": (
        "Dickerson 8014, 1952 version; 8' 2-piece, 6-weight, 15/64\" ferrule "
        "(the 1949 version used 14/64\"). Dimensions are as published, "
        "measured over the original varnish; the source says to deduct .006\" "
        "for the bare cane. Imported alongside 'Dickerson 8014 (1949)' so the "
        "two revisions can be overlaid. Geometry (hex vs. quad) is not stated. "
        "The tip section reads .222 at the ferrule where the butt section "
        "reads .232 (ferrule shoulder); .232 is recorded at 48\". Tip-section "
        "stations land at 3, 8, 13... inches from the tip."
    ),
})
v52["provenance"]["source_url"] = URL

OUT.write_text(json.dumps([model, bare, v52], indent=2), encoding="utf-8")
print(f"wrote {OUT} (3 models, {len(stations)} stations each)")
