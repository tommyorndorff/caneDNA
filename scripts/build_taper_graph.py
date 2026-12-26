#!/usr/bin/env python3
"""Build the taper relationship graph the design tools can query.

Reads data/tapers.json and data/kb/casting_kb.json, and writes
data/kb/taper_graph.json: flat lists of nodes (tapers, makers, casting-feedback
entries) and edges. Every edge says how sure we are (`confidence`) and why
(`evidence`). No raw downloads needed.

  python3 scripts/build_taper_graph.py               # write the graph
  python3 scripts/build_taper_graph.py --duplicates  # also list duplicate tapers
"""
import argparse
import json
import re
import sys
from collections import Counter, defaultdict
from itertools import combinations
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_library import DEFAULT_TOL  # noqa: E402
from makers import split_maker  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
TAPERS = ROOT / "data" / "tapers.json"
CASTING = ROOT / "data" / "kb" / "casting_kb.json"
OUT = ROOT / "data" / "kb" / "taper_graph.json"

GRID_IN = 5.0          # compare tapers every 5", the usual station spacing
GRIP_IN = 10.0         # ignore the grip: sources pad or drop those stations
MAX_LENGTH_DIFF = 3.0  # rods further apart in length are not compared
MIN_OVERLAP = 0.85     # shared span, as a fraction of the longer taper
MIN_POINTS = 8
SIMILAR_MEAN = 0.004   # inches, average difference
SIMILAR_MAX = 0.012    # inches, worst station

# Hand-curated lineage: (taper, what it came from, quote from the taper's notes).
# The build fails if a quote is no longer in the notes.
LINEAGE = [
    ("PHY Para 15 7' 4 wt (Hexrod #2)", "taper:PHY Para 15",
     "This one is based on Paul Young's para 15"),
    ("Dickerson 8014 (1949, bare cane)", "taper:Dickerson 8014 (1949)",
     "Same table as 'Dickerson 8014 (1949)'"),
    ("Wilcox Tensleep Creek Rd", "taper:Dickerson Lyle  7012", "Modified Dickerson 7012"),
    ("Wilcox Wolverine Creek", "taper:Dickerson Lyle  8615", "It is a modified Dickerson 8615"),
    ("PHY Smithwick Midge", "taper:PHY Midge 6'3\"", "adaptation of a version of the Young midge"),
    ("Young P.H.  Smithwick Midge", "taper:PHY Midge 6'3\"",
     "adaptation of a version of the Young midge"),
    ("Smartt Blackfoot 8' 6 wt", "maker:H.L. Leonard", "based on a Lenard Taper"),
    ("Maulucci Clear Creek Quad DAX 664", "maker:Thomas & Thomas", "Adapted from a Tand T"),
]


def profile(t):
    """Dimensions on a 5" grid from the tip to the grip, or None."""
    pts = [(s, d) for s, d in zip(t.get("stations") or [], t.get("dimensions") or []) if d]
    if len(pts) < 2 or not t.get("length"):
        return None
    end = min(pts[-1][0], t["length"] - GRIP_IN)
    out, i, x = [], 0, GRID_IN
    while x <= end:
        while pts[i + 1][0] < x:
            i += 1
        (s0, d0), (s1, d1) = pts[i], pts[i + 1]
        out.append(d0 + (d1 - d0) * (x - s0) / (s1 - s0) if s1 > s0 else d1)
        x += GRID_IN
    return out if len(out) >= MIN_POINTS else None


def compare(a, b):
    """(mean, max) absolute difference over the shared span, or None."""
    n = min(len(a), len(b))
    if n < MIN_OVERLAP * max(len(a), len(b)):
        return None
    diffs = [abs(x - y) for x, y in zip(a, b)]
    return sum(diffs) / n, max(diffs)


def taper_edges(tapers):
    profiles = [(t, p) for t in tapers if (p := profile(t))]
    for (a, pa), (b, pb) in combinations(profiles, 2):
        # Unknown geometry never matches: flat-to-flat sizes are not comparable.
        if not a.get("const_type") or a["const_type"] != b.get("const_type"):
            continue
        if abs(a["length"] - b["length"]) > MAX_LENGTH_DIFF:
            continue
        diff = compare(pa, pb)
        if diff is None:
            continue
        mean, worst = diff
        if worst <= DEFAULT_TOL:
            kind = "same_taper"
        elif mean <= SIMILAR_MEAN and worst <= SIMILAR_MAX:
            kind = "similar_to"
        else:
            continue
        yield {"type": kind, "from": f"taper:{a['name']}", "to": f"taper:{b['name']}",
               "confidence": "high" if kind == "same_taper" else "medium",
               "mean_diff_in": round(mean, 4), "max_diff_in": round(worst, 4),
               "evidence": "computed from dimensions"}


# Designators that are everyday words in casting talk ("a fast Digger"), so a
# sentence naming both says nothing about the model.
COMMON_WORDS = {"class", "classic", "clear", "fast", "ice", "light", "pezon",
                "pretty", "small", "special", "step"}


def designator(rest):
    """Model token the casting KB would use ("98" in "Jim 98"), or None."""
    toks = [t.strip("’'\"().") for t in re.split(r"[\s,]+", rest)]
    toks = [t for t in toks if t and t.lower() not in {"model", "no", "rod", "#"}]
    if not toks or len(toks[0]) < 2 or toks[0].lower() in COMMON_WORDS:
        return None
    if re.fullmatch(r"\d+(\.\d+)?['’].*|\d\.\d+", toks[0]):
        return None  # a rod length such as 8'6 or 7.5
    return toks[0].lower()


def kb_index(casting):
    """KB entries keyed by canonical maker, and by (maker, designator)."""
    makers, models = defaultdict(list), defaultdict(list)
    for key in casting["makers"]:
        maker, _, _ = split_maker(key)
        maker = {"Young": "Paul H. Young", "Pezon": "Pezon et Michel",
                 "Pezone": "Pezon et Michel", "Thomas": "F.E. Thomas",
                 "Goodwin": "Granger"}.get(maker, maker)
        # "South" (South Bend) and "Wright" match ordinary words and names.
        if maker and maker not in {"South", "Wright"}:
            makers[maker].append(key)
    for key, entry in casting["models"].items():
        maker, _, rest = split_maker(entry.get("label") or key)
        token = designator(rest)
        if maker and token:
            models[maker, token].append(key)
    return makers, models


def duplicate_groups(tapers, edges):
    """Tapers joined by same_taper edges, each group in library order."""
    parent = {f"taper:{t['name']}": f"taper:{t['name']}" for t in tapers}

    def root(x):
        while parent[x] != x:
            x = parent[x]
        return x

    for e in edges:
        if e["type"] == "same_taper":
            a, b = root(e["from"]), root(e["to"])
            if a != b:
                parent[b] = a
    groups = defaultdict(list)
    for tid in parent:
        groups[root(tid)].append(tid)
    return [g for g in groups.values() if len(g) > 1]


def build(tapers, casting):
    kb_makers, kb_models = kb_index(casting)
    by_name = {t["name"]: t for t in tapers}
    if len(by_name) != len(tapers):
        sys.exit("taper names are not unique; they are the graph's node ids")

    taper_nodes, edges, spellings, used_kb = [], [], defaultdict(Counter), {}
    for t in tapers:
        source = (t.get("provenance") or {}).get("source") or ""
        maker, spelled, rest = split_maker(t["name"], source)
        tid = f"taper:{t['name']}"
        taper_nodes.append({
            "id": tid, "type": "taper", "label": t["name"], "maker": maker,
            "geometry": t.get("const_type"), "length_in": t["length"],
            "line_weight": t.get("line_weight"), "pieces": t.get("pieces"),
            "source": source,
        })
        if not maker:
            continue
        spellings[maker][spelled or maker] += 1
        edges.append({"type": "made_by", "from": tid, "to": f"maker:{maker}",
                      "confidence": "high", "evidence": "maker named in the source library"})
        token = designator(rest)
        for key in kb_models.get((maker, token), []):
            used_kb[f"feedback:model:{key}"] = casting["models"][key]
            edges.append({"type": "has_feedback", "from": tid, "to": f"feedback:model:{key}",
                          # "50" or "98" may be a line length or a year instead.
                          "confidence": "low" if re.fullmatch(r"\d{1,2}", token) else "medium",
                          "evidence": "maker and model named in the same sentence"})
    for maker in spellings:
        for key in kb_makers.get(maker, []):
            used_kb[f"feedback:maker:{key}"] = casting["makers"][key]
            edges.append({"type": "has_feedback", "from": f"maker:{maker}",
                          "to": f"feedback:maker:{key}", "confidence": "low",
                          "evidence": "maker reputation, not a specific taper"})

    edges.extend(taper_edges(tapers))
    for name, target, quote in LINEAGE:
        notes = " ".join((by_name[name].get("notes") or "").split())
        if quote not in notes:
            sys.exit(f"lineage quote not found in notes of {name!r}: {quote!r}")
        edges.append({"type": "derived_from", "from": f"taper:{name}", "to": target,
                      "confidence": "medium", "evidence": quote})

    groups = duplicate_groups(tapers, edges)
    group_of = {tid: g[0] for g in groups for tid in g}
    for n in taper_nodes:
        n["same_as"] = group_of.get(n["id"])  # shared by every copy of one taper

    nodes = taper_nodes + [
        {"id": f"maker:{m}", "type": "maker", "label": m,
         "spellings": sorted(c), "tapers": sum(c.values())}
        for m, c in sorted(spellings.items())
    ] + [
        {"id": fid, "type": "feedback", "label": fid.split(":", 2)[2],
         "mentions": e["mentions_with_casting"], "actions": e["action_counts"]}
        for fid, e in sorted(used_kb.items())
    ]
    ids = {n["id"] for n in nodes}
    dangling = [e for e in edges if e["from"] not in ids or e["to"] not in ids]
    if dangling:
        sys.exit(f"edges point at missing nodes: {dangling[:3]}")
    return nodes, edges, groups


def dump(meta, nodes, edges):
    """JSON with one node or edge per line, so diffs stay readable."""
    def rows(items):
        return ",\n".join("  " + json.dumps(i, ensure_ascii=False) for i in items)
    return (f'{{\n"meta": {json.dumps(meta, indent=1, ensure_ascii=False)},\n'
            f'"nodes": [\n{rows(nodes)}\n],\n"edges": [\n{rows(edges)}\n]\n}}\n')


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--duplicates", action="store_true",
                    help="print groups of tapers that are the same under different names")
    args = ap.parse_args()

    tapers = json.loads(TAPERS.read_text(encoding="utf-8"))["models"]
    casting = json.loads(CASTING.read_text(encoding="utf-8"))
    nodes, edges, groups = build(tapers, casting)
    meta = {
        "version": 1,
        "generated_by": "scripts/build_taper_graph.py",
        "inputs": ["data/tapers.json", "data/kb/casting_kb.json"],
        "thresholds_in": {"same_taper_max": DEFAULT_TOL, "similar_mean": SIMILAR_MEAN,
                          "similar_max": SIMILAR_MAX, "length_diff": MAX_LENGTH_DIFF},
        "nodes": dict(Counter(n["type"] for n in nodes)),
        "edges": dict(Counter(e["type"] for e in edges)),
        "duplicate_groups": len(groups),
    }
    OUT.write_text(dump(meta, nodes, edges), encoding="utf-8")

    if args.duplicates:
        maker = {n["id"]: n["maker"] for n in nodes if n["type"] == "taper"}
        for g in sorted(groups):
            clash = "  [makers differ]" if len({maker[t] for t in g}) > 1 else ""
            print(" = ".join(t.removeprefix("taper:") for t in g) + clash)
    print(f"wrote {OUT}: nodes {meta['nodes']}, edges {meta['edges']}, "
          f"{len(groups)} duplicate groups", file=sys.stderr)


if __name__ == "__main__":
    main()
