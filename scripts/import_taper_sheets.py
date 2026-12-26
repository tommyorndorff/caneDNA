#!/usr/bin/env python3
"""Import tapers from the "2019 Bamboo Taper Sheets" workbook (Tom Morgan style).

Source: data/raw/2019_bamboo_taper_sheets.xlsx — one rod per worksheet, each a
"Finished Rod Measurement" sheet with a top-left metadata block (Length, Line
Size, Ferrule, Diameter, Copyright) and a station table split into Tip and Butt
(and, on the three-piece sheet, Mid) section columns. A guide-station table sits below the taper table and is ignored.

The Tip/Butt header columns vary by sheet, so they are detected per sheet rather
than hard-coded. Each rod is stored losslessly: the raw sections are
kept under provenance.sections, and a continuous assembled profile
cut to the rod's real length is written to `dimensions`/`stations` for plotting.

Output: data/sources/taper_sheets.json
Requires openpyxl. Run build_library.py afterwards to merge into tapers.json.
"""
import json
import re
import sys
from pathlib import Path

import openpyxl

ROOT = Path(__file__).resolve().parent.parent
XLSX = ROOT / "data" / "raw" / "2019_bamboo_taper_sheets.xlsx"
OUT = ROOT / "data" / "sources" / "taper_sheets.json"

IMPORT_DATE = "2026-08-22"
STATION_RE = re.compile(r"^-?\d+(\.\d+)?\"$")  # e.g. -5"  0"  5"  10"

# Sheets that are templates, not real rods.
SKIP_SHEETS = {"Master"}

# These sheets still show the Master template's length, line, ferrule and
# diameter. Length, line weight and the butt's position come from the same
# taper published elsewhere in the library.
TEMPLATE_META = {
    "PHY 17 8.5 8wt": {
        "length": 102.0,
        "line_weight": 8.0,
        "butt_start": 55.0,
        "note": "The sheet's length, line and ferrule are unedited template values. "
                "Length and line weight are from the sheet name; the butt is placed "
                "to match PHY Para 17 version 1, which has the same dimensions.",
    },
    "Sir D": {
        "length": 84.0,
        "line_weight": 4.0,
        "butt_start": 40.0,
        "note": "The sheet's length, line and ferrule are unedited template values. "
                "Length, line weight and butt position are from Cattanach's "
                "Sir D 7042, which has the same tip dimensions.",
    },
}


def g(row, i):
    return row[i] if i < len(row) else None


def num(v):
    try:
        return float(v)
    except (TypeError, ValueError):
        return None


def first_number(s):
    """Extract the first number from a string like "7'", "8.0", "3wt"."""
    if s is None:
        return None
    m = re.search(r"-?\d+(\.\d+)?", str(s))
    return float(m.group()) if m else None


def length_inches(s):
    """Rod length in inches from text such as 7', 7'6" or 8'3"."""
    m = re.fullmatch(r"(\d+)'\s*(?:(\d+(?:\.\d+)?)\")?", str(s or "").strip())
    return int(m.group(1)) * 12 + float(m.group(2) or 0) if m else None


def ferrule_note(s):
    m = re.match(r"F\.?\s*(\d+/64)", s.strip()) if isinstance(s, str) else None
    return m.group(1) if m else None


def section_dim(section, pos):
    """Dimension at `pos` inches along a section, interpolated between rows."""
    for (p0, d0), (p1, d1) in zip(section, section[1:]):
        if p0 <= pos <= p1:
            return round(d0 + (d1 - d0) * (pos - p0) / (p1 - p0), 4)
    raise ValueError(f"no dimension at {pos} in")


def assemble(sections, length, butt_start=None):
    """Join equal-length sections into one tip-to-butt profile.

    A section's 0" row is its tip-side end. The -5" row and the rows past the
    section's length are extensions for planing (the sheets label them
    "extended"), so they are dropped. At a joint the lower section's dimension
    is used. `butt_start` overrides where the butt's 0" row falls.
    """
    size = length / len(sections)
    starts = [i * size for i in range(len(sections))]
    if butt_start is not None:
        starts[-1] = butt_start
    stations, dims = [], []
    for section, start, end in zip(sections, starts, starts[1:] + [length]):
        for pos, dim in section:
            if pos >= 0 and start + pos < end:
                stations.append(start + pos)
                dims.append(dim)
    stations.append(length)
    dims.append(section_dim(sections[-1], length - starts[-1]))
    return stations, dims


def find_header(rows):
    """Locate (row_idx, tip_col, mid_col, butt_col) of the section table header.
    mid_col is None except on three-piece sheets."""
    for i, r in enumerate(rows):
        tip_col = mid_col = butt_col = None
        for j in range(min(len(r), 20)):
            v = g(r, j)
            if isinstance(v, str):
                if v.strip() == "Tip":
                    tip_col = j
                elif v.strip() == "Mid":
                    mid_col = j
                elif v.strip() == "Butt":
                    butt_col = j
        if tip_col is not None and butt_col is not None:
            return i, tip_col, mid_col, butt_col
    return None


def meta_value(rows, label):
    for r in rows[:8]:
        c0 = g(r, 0)
        if isinstance(c0, str) and c0.strip().lower().startswith(label.lower()):
            return g(r, 1)
    return None


def copyright_text(rows):
    for r in rows[:4]:
        c0 = g(r, 0)
        if isinstance(c0, str) and "opyright" in c0:
            return c0.strip()
    return None


def parse_sheet(ws):
    rows = list(ws.iter_rows(values_only=True))
    hdr = find_header(rows)
    if hdr is None:
        return None
    hrow, tip_col, mid_col, butt_col = hdr
    tip_dim_col = tip_col + 1  # tip dims sit one column right of the station labels

    tip, mid, butt = [], [], []
    tip_ferrule = butt_ferrule = None
    for r in rows[hrow + 1:]:
        st = g(r, tip_col)
        if not (isinstance(st, str) and STATION_RE.match(st.strip())):
            continue
        pos = float(st.strip().rstrip('"'))
        for section, col in ((tip, tip_dim_col), (mid, mid_col), (butt, butt_col)):
            d = num(g(r, col)) if col is not None else None
            if d is not None:
                section.append([pos, d])
        # Three-piece sheets note each ferrule beside its joint ("F. 10/64").
        tip_ferrule = tip_ferrule or ferrule_note(g(r, tip_dim_col + 1))
        butt_ferrule = butt_ferrule or ferrule_note(g(r, butt_col + 1))

    if not tip or not butt or all(d == 0 for _, d in tip):
        return None  # template / empty

    title = ws.title.strip()
    fix = TEMPLATE_META.get(title)
    length = fix["length"] if fix else length_inches(meta_value(rows, "Length"))
    if not length:
        return None
    sections = [tip, mid, butt] if mid else [tip, butt]
    stations, dims = assemble(sections, length, fix and fix["butt_start"])

    # On template sheets these are all the template's own values.
    line = fix["line_weight"] if fix else first_number(meta_value(rows, "Line Size"))
    ferrule = None if fix else meta_value(rows, "Ferrule")
    diameter = None if fix else first_number(meta_value(rows, "Diameter"))
    cp = copyright_text(rows)

    provenance = {
        "source": "2019 Bamboo Taper Sheets (Tom Morgan)",
        "author": "Tom W. Morgan",
        "source_url": None,
        "collection": "2019_bamboo_taper_sheets.xlsx",
        "license": cp or "see workbook copyright notice",
        "imported": IMPORT_DATE,
        "sections": {"tip": tip, **({"mid": mid} if mid else {}), "butt": butt},
        "const_inferred": True,
        "butt_diameter_in": diameter,
    }

    model = {
        "name": title,
        "type": "Fly-Rod",
        "const_type": "Hex",  # Tom Morgan / PHY rods are hex (inferred)
        "length": length,
        "line_weight": line,
        "pieces": len(sections),
        "ferrule1_size": str(ferrule).strip() if ferrule else tip_ferrule,
        "station_increment": 5,
        "notes": "\n".join(filter(None, [cp, fix and fix["note"]])),
        "dimensions": dims,
        "stations": stations,
        "stresses": [],
        "guide_spacings": [],
        "guide_sizes": [],
        "provenance": provenance,
    }
    if model["ferrule1_size"]:
        model["ferrule1_loc"] = length / len(sections)
    if mid and butt_ferrule:
        model["ferrule2_size"] = butt_ferrule
        model["ferrule2_loc"] = 2 * length / 3
    return model


def main():
    if not XLSX.exists():
        sys.exit(f"missing {XLSX}")
    wb = openpyxl.load_workbook(XLSX, read_only=True, data_only=True)
    models = []
    for name in wb.sheetnames:
        if name in SKIP_SHEETS:
            print(f"skip template: {name}", file=sys.stderr)
            continue
        m = parse_sheet(wb[name])
        if m is None:
            print(f"skip (no taper): {name}", file=sys.stderr)
            continue
        models.append(m)
        print(f"{name}: {len(m['dimensions'])} pts "
              f"(tip {len(m['provenance']['sections']['tip'])}, "
              f"butt {len(m['provenance']['sections']['butt'])})", file=sys.stderr)

    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(models, indent=2), encoding="utf-8")
    print(f"wrote {OUT} ({len(models)} models)", file=sys.stderr)


if __name__ == "__main__":
    main()
