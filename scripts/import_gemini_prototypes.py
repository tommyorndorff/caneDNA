#!/usr/bin/env python3
"""Generate two prototype tapers: an 11'0" 3-weight trout spey and a 10'0"
2/3-weight Euro-nymph rod. Both are 3-piece hex with taped 24:1 splices, scalloped
hollow. Neither has been built.

They began as Google Gemini drafts, then were reshaped with caneDNA's stress model
(solid cane) at each rod's design load:
  spey   peak stress moved from 10" to 20-35", falling steadily to the grip
  nymph  lower peak near the tip, slightly stiffer mid and butt
The original drafts are not in the library.

The base profiles are listed here. `spliced_sections` thickens the rod around each
splice and derives the tip/mid/butt planing schedules; joined by rod station, those
become `dimensions`/`stations`, since that is the rod to be built. The base profile
and schedules are kept under `provenance`, in inches from the rod tip.

`line_cast` is set so the stress model carries each rod's real load, about 230
grains for the spey head and 72 for the short nymphing line.

Output: data/sources/gemini_prototypes.json
Run build_library.py afterwards to merge into tapers.json.
"""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "data" / "sources" / "gemini_prototypes.json"

GROOVE_WARNING = (
    "WARNING: do not use the \"Vertical Groove (D)\" column in the original Gemini "
    "tables. It is 13% too shallow; set planing forms to half the flat-to-flat."
)

# (inches from rod tip, flat-to-flat inches)
TROUT_SPEY_V2_BASE = [
    (0, 0.076), (5, 0.096), (10, 0.116), (15, 0.129), (20, 0.142), (25, 0.155), (30, 0.167),
    (35, 0.180), (40, 0.194), (45, 0.207), (50, 0.222), (55, 0.237), (60, 0.252), (65, 0.266),
    (70, 0.281), (75, 0.296), (80, 0.312), (85, 0.326), (90, 0.341), (95, 0.357),
    (100, 0.372), (105, 0.388), (110, 0.404), (115, 0.421), (120, 0.425), (125, 0.429),
    (130, 0.433), (132, 0.435),
]

EURO_NYMPH_V2_BASE = [
    (0, 0.056), (5, 0.068), (10, 0.081), (15, 0.093), (20, 0.105), (25, 0.118), (30, 0.130),
    (35, 0.143), (40, 0.156), (45, 0.169), (50, 0.182), (55, 0.195), (60, 0.209), (65, 0.221),
    (70, 0.234), (75, 0.247), (80, 0.261), (85, 0.273), (90, 0.285), (95, 0.297),
    (100, 0.310), (105, 0.322), (110, 0.334), (115, 0.347), (120, 0.359),
]


def width_at(base, x):
    for (x0, d0), (x1, d1) in zip(base, base[1:]):
        if x0 <= x <= x1:
            return d0 + (d1 - d0) * (x - x0) / (x1 - x0)
    raise ValueError(x)


def spliced_sections(base, joints, swell, ramp):
    """Planing schedules for a three-piece rod with 24:1 splices at `joints`.

    The rod is `swell` (a fraction) thicker across each splice, ramping back to
    the base profile over `ramp` inches either side.
    """
    length = base[-1][0]
    splices = []
    for joint in joints:
        half = 24 * width_at(base, joint) * (1 + swell) / 2
        splices.append((round(joint - half, 2), joint, round(joint + half, 2)))

    def planed(x):
        near = max(1 - max(a - x, x - b, 0) / ramp for a, _, b in splices)
        return round(width_at(base, x) * (1 + swell * max(near, 0)), 3)

    stations = sorted({x for x, _ in base} | {x for splice in splices for x in splice})
    (a1, _, b1), (a2, _, b2) = splices
    return {
        name: [(x, planed(x)) for x in stations if start <= x <= end]
        for name, start, end in (("tip", 0, b1), ("mid", a1, b2), ("butt", a2, length))
    }


def splice_note(taper, joints, swell):
    """Splice positions and cut lengths, from the planing schedules."""
    tip, mid, butt = (taper["sections"][k] for k in ("tip", "mid", "butt"))
    cuts = [s[-1][0] - s[0][0] for s in (tip, mid, butt)]
    lengths = [tip[-1][0] - mid[0][0], mid[-1][0] - butt[0][0]]
    return (
        f"Splices: centered at {joints[0]}\" ({lengths[0]:.2f}\" long) and {joints[1]}\" "
        f"({lengths[1]:.2f}\" long), with {swell:.0%} swell included in these dimensions. "
        f"Cut lengths: tip {cuts[0]:.2f}\", mid {cuts[1]:.2f}\", butt {cuts[2]:.2f}\".\n"
    )


def scallop_note(zones, lighter, stress):
    """Hollowing layout: scoops between solid dams 1/2" long. `lighter` and
    `stress` are the modelled changes from a solid rod."""
    parts = []
    for start, end, scoops, walls in zones:
        pitch = (end - start) / scoops
        dams = ", ".join(f"{start + i * pitch:.1f}" for i in range(1, scoops))
        parts.append(
            f"{start}-{end}\" from the tip: {scoops} scallops, {walls}\" walls at the "
            f"thinnest, 1/2\" solid dams centered at {dams}\"."
        )
    return (
        "Scalloped hollow, solid everywhere else including the tip and splices.\n"
        + "\n".join(parts)
        + f"\nEstimated {lighter} lighter than solid, with up to {stress} more stress in the "
        "hollowed areas. The app's curves assume solid cane."
    )


TROUT_SPEY_V2 = {
    "base": TROUT_SPEY_V2_BASE,
    "sections": spliced_sections(TROUT_SPEY_V2_BASE, (44, 88), 0.08, 5),
}
EURO_NYMPH_V2 = {
    "base": EURO_NYMPH_V2_BASE,
    "sections": spliced_sections(EURO_NYMPH_V2_BASE, (40, 80), 0.05, 4),
}


def build(name, rod_type, length, line_weight, line_cast, notes, collection, taper):
    points = {}
    for section in taper["sections"].values():
        for station, dim in section:
            assert points.setdefault(station, dim) == dim, (name, station)
    stations = sorted(points)
    assert stations[0] == 0 and stations[-1] == length, name
    return {
        "name": name,
        "type": rod_type,
        "const_type": "Hex",
        "length": length,
        "line_weight": line_weight,
        "line_cast": line_cast,
        "pieces": 3,
        "ferrule_type": "Spliced (24:1, taped)",
        "notes": "\n".join([
            "PROTOTYPE, NOT BUILT. Drafted with Google Gemini, revised with Claude; untested.",
            notes,
            GROOVE_WARNING,
        ]),
        "dimensions": [points[s] for s in stations],
        "stations": stations,
        "stresses": [],
        "guide_spacings": [],
        "guide_sizes": [],
        "provenance": {
            "source": "Prototypes (AI-drafted, unbuilt)",
            "author": "Google Gemini, revised with Claude",
            "source_url": "",
            "collection": collection,
            "license": "AI-generated design",
            "imported": "2026-12-26",
            "base_profile": taper["base"],
            "sections": taper["sections"],
        },
    }


models = [
    build(
        "Prototype 11'0\" 3wt Trout Spey v2", "Spey-Rod", 132.0, 3, 73,
        "For a 230 grain Skagit head; line cast is set to 73 ft so the stress model carries "
        "it. Stress peaks at 20-35\" from the tip. Nearly level under the grip "
        "(115-132\") to save weight.\n"
        + splice_note(TROUT_SPEY_V2, (44, 88), 0.08)
        + scallop_note(((52, 78, 7, "0.060-0.065"), (98, 116, 5, "0.070-0.075")), "9%", "14%"),
        "11'0\" 3-weight trout spey", TROUT_SPEY_V2,
    ),
    build(
        "Prototype 10'0\" 2/3wt Euro Nymph v2", "Fly-Rod", 120.0, 2, 30,
        "Tightline nymph rod for mono rigs, with a fine 0.056\" tip. Rated 2/3-weight, "
        "recorded as 2. Line cast is set to 30 ft for close-in fishing.\n"
        + splice_note(EURO_NYMPH_V2, (40, 80), 0.05)
        + scallop_note(((46, 73, 8, "0.048-0.052"), (87, 108, 6, "0.055-0.060")), "10%", "11%")
        + "\n"
        "Down-locking reel seat at 114-120\"; 12-13 light single-foot guides.",
        "10'0\" 2/3-weight Euro nymph", EURO_NYMPH_V2,
    ),
]

OUT.write_text(json.dumps(models, indent=2), encoding="utf-8")
print(f"wrote {OUT} ({len(models)} models)")
