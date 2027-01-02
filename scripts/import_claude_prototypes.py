#!/usr/bin/env python3
"""Generate one prototype taper: a 10'6" 2/3-weight trout spey, 3-piece hex with
24:1 splices. NOT BUILT. Drafted by Claude with caneDNA's stress model; no maker
designed or tested it.

How `BASE` was made (solid cane, 2-weight, 87.1 ft line cast = a 210 grain head):
the fixed-point inversion behind `Taper::solve_to_stress` (d *= (stress/target)^1/3,
monotonic from the tip, repeated until it settles), but against the sloped stress
target in `TARGET_STRESS` instead of a flat one, so that stress peaks 40" from the
tip ("Medium" in `action_profile`). The target's shape is a design choice, sized
against the other spey tapers in the library; the solver does not produce it. The
tip is held at 0.072", where the model's tip stresses mean little.

`spliced_sections` then adds the splice swell and derives the planing schedules, as
in import_gemini_prototypes.py. The taper's `dimensions` include the swell.

Output: data/sources/claude_prototypes.json
Run build_library.py afterwards to merge into tapers.json.
"""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "data" / "sources" / "claude_prototypes.json"

LENGTH = 126
JOINTS = (42, 84)
SWELL = 0.06
RAMP = 5

# (inches from rod tip, oz/in^2), linear between points
TARGET_STRESS = [
    (0, 110000), (5, 120000), (20, 132000), (40, 140000), (60, 134000),
    (84, 126000), (126, 118000),
]

# (inches from rod tip, flat-to-flat inches), unswelled
BASE = [
    (0, 0.072), (5, 0.092), (10, 0.115), (15, 0.130), (20, 0.143), (25, 0.156), (30, 0.167),
    (35, 0.178), (40, 0.189), (45, 0.202), (50, 0.214), (55, 0.226), (60, 0.238), (65, 0.251),
    (70, 0.264), (75, 0.278), (80, 0.291), (85, 0.305), (90, 0.319), (95, 0.333),
    (100, 0.347), (105, 0.362), (110, 0.377), (115, 0.392), (120, 0.408), (125, 0.424),
    (126, 0.426),
]

def width_at(base, x):
    for (x0, d0), (x1, d1) in zip(base, base[1:]):
        if x0 <= x <= x1:
            return d0 + (d1 - d0) * (x - x0) / (x1 - x0)
    raise ValueError(x)

def spliced_sections():
    """Tip, mid and butt schedules, and the (start, joint, end) of each splice.

    The rod is `SWELL` thicker across each splice, ramping back to the base
    profile over `RAMP` inches. Each splice is 24 times its swelled width.
    """
    splices = []
    for joint in JOINTS:
        half = 24 * width_at(BASE, joint) * (1 + SWELL) / 2
        splices.append((round(joint - half, 2), joint, round(joint + half, 2)))

    def planed(x):
        near = max(1 - max(a - x, x - b, 0) / RAMP for a, _, b in splices)
        return round(width_at(BASE, x) * (1 + SWELL * max(near, 0)), 3)

    stations = sorted({x for x, _ in BASE} | {x for splice in splices for x in splice})
    (a1, _, b1), (a2, _, b2) = splices
    sections = {
        name: [(x, planed(x)) for x in stations if start <= x <= end]
        for name, start, end in (("tip", 0, b1), ("mid", a1, b2), ("butt", a2, LENGTH))
    }
    return sections, splices

def main():
    sections, splices = spliced_sections()
    points = dict(p for section in sections.values() for p in section)
    stations = sorted(points)
    (a1, j1, b1), (a2, j2, b2) = splices
    notes = [
        "PROTOTYPE, NOT BUILT. Machine-drafted by Claude with caneDNA's stress model; untested.",
        "For a 210 grain Skagit head (180-240, also 180 grain Scandi). Rated 2/3-weight, "
        "recorded as 2; line cast is set to 87.1 ft so the stress model carries 210 grains. "
        "Solid cane; butt hollowing is not designed yet.",
        f"Splices: centered at {j1}\" ({b1 - a1:.2f}\" long, {points[j1]:.3f}\" F2F) and "
        f"{j2}\" ({b2 - a2:.2f}\" long, {points[j2]:.3f}\" F2F), with {SWELL:.0%} swell "
        f"included in these dimensions. Cut lengths, before any trim allowance: tip {b1:.2f}\", "
        f"mid {b2 - a1:.2f}\", butt {LENGTH - a2:.2f}\".",
    ]
    model = {
        "name": "Prototype 10'6\" 2/3wt Trout Spey",
        "type": "Spey-Rod",
        "const_type": "Hex",
        "length": float(LENGTH),
        "line_weight": 2,
        "line_cast": 87.1,
        "pieces": 3,
        "ferrule_type": "Spliced (24:1, taped)",
        "notes": "\n".join(notes),
        "dimensions": [points[s] for s in stations],
        "stations": stations,
        "stresses": [],
        "guide_spacings": [],
        "guide_sizes": [],
        "provenance": {
            "source": "Prototypes (AI-drafted, unbuilt)",
            "author": "Claude, with caneDNA's stress model",
            "source_url": "",
            "collection": "10'6\" 2/3-weight trout spey",
            "license": "AI-generated design",
            "imported": "2027-01-01",
            "target_stress": TARGET_STRESS,
            "base_profile": BASE,
            "sections": sections,
        },
    }
    OUT.write_text(json.dumps([model], indent=2), encoding="utf-8")
    print(f"wrote {OUT} (1 model)")

if __name__ == "__main__":
    main()
