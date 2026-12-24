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

Only the 1949 columns are imported; the 1952 columns of the same table
(slightly different dimensions, 15/64" ferrule) are not.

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

points = {}
for n, butt, tip in TABLE_1949:
    points[float(96 - n)] = butt
    points[float(48 - n)] = tip
# station 48 appears in both sections; butt side (.236) wins (see docstring).
points[48.0] = 0.236
stations = sorted(points)
dimensions = [points[s] for s in stations]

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

OUT.write_text(json.dumps([model], indent=2), encoding="utf-8")
print(f"wrote {OUT} (1 model, {len(stations)} stations)")
