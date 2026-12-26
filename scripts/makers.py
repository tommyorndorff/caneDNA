"""Canonical rod makers.

Source libraries spell the same maker several ways ("PHY Para 15",
"Young P.H.  Para 15 Rod #1"). split_maker() maps a rod name to one canonical
maker plus the rest of the name. Only the graph uses it; names in tapers.json
stay as their sources wrote them.
"""
import re

# (canonical maker, regex matched at the start of the rod name). First match
# wins, so put the more specific pattern first.
ALIASES = [
    ("Paul H. Young", r"PHY\b(?: -)?|P\.H\. Young|Young P\.H\."),
    ("Pezon et Michel", r"P&M|Pezone? et Michel"),
    ("Granger", r"Wright(?: &|-)\s*Mc\s?Gill? Granger|Goodwin Granger|Granger Goodwin|Grai?nger"),
    ("F.E. Thomas", r"FE Thomas|Thomas F\.?E\.?"),
    ("Fred Divine", r"Divine Fred|Divine|Devine"),
    ("Jim Payne", r"Payne Jim|Payne"),
    ("H.L. Leonard", r"Leonard H\.L\.?|Leonard"),
    ("Lyle Dickerson", r"Dickerson Lyle|Dickerson"),
    ("Everett Garrison", r"Garrison"),
    ("Wayne Cattanach", r"Cattanach Wayne|Cattanach"),
    ("Chris Bogart", r"Bogart Chris|Bogart"),
    ("Digger Degere", r"Digger Degere|Degree Digger|Digger"),
    ("Bill Fink", r"Fink Bill|Fink"),
    ("A.J. Thramer", r"Thramer A\.J\.|Thrame[rt]"),
    ("R.L. Winston", r"RL Winston|Winston, R\.L\.|Winston"),
    ("Cross", r"South Bend Cross|Cross South Bend|Cross"),
    ("South Bend", r"South Bend"),
    ("Sharpe's", r"Sharpes of Aberdeen|Sharpes?"),
    ("Constable", r"Const2able|Constable"),
    ("E.C. Powell", r"Powell E\.? ?C\.?"),
    ("Walton Powell", r"Powell Walton"),
    ("Bill Waara", r"Warra Bill|Warra|Waara"),
    ("George Maurer", r"George Maurer|Maurer George"),
    ("T.M. Zeitner", r"Zeitner T\.M\."),
    ("Thomas & Thomas", r"T&T"),
    ("Gale & Sons", r"Gale & Sons"),
    ("Hunt & Maxwell", r"Hunt Maxwell"),
    ("Richard Walker", r"Walker Richard"),
    ("Walker Brampton", r"Walker Brampton|Brampton Walker|Brampton"),
    ("David Ray", r"Ray David H?\.?|Ray"),
    ("John Bokstrom", r"Bokstrom John|Bokstrom"),
    ("Don Anderson", r"Anderson Don"),
    ("Earl Osten", r"Osten, Earl"),
    ("Nat Uslan", r"Uslan Nat"),
    ("Ron Grantham", r"Grantham\s+Ron"),
    ("Bob Clay", r"Bob Clay"),
    ("Bob Norwood", r"Norwood Bob"),
    ("Dave LeClair", r"LeClair Dave"),
    ("L & C", r"L & C"),
]
ALIASES = [(m, re.compile(rf"(?:{rx})(?![A-Za-z])", re.I)) for m, rx in ALIASES]

# Leading words that describe the rod instead of naming who made it.
NOT_MAKERS = {"baitcast", "spin", "spinning", "ultra", "mystery", "calcutta",
              "prototype", "sir", "lee", "the"}


def split_maker(name, source=""):
    """(canonical maker or None, name as spelled for the maker, rest of name)."""
    name = " ".join((name or "").split())
    if "Tom Morgan" in source:  # these sheets name rods by length and weight only
        return "Tom Morgan", "", name
    for maker, rx in ALIASES:
        m = rx.match(name)
        if m:
            return maker, m.group(0), name[m.end():].strip(" -,")
    first, _, rest = name.partition(" ")
    first = first.strip(",.")
    if not first[:1].isalpha() or first.lower() in NOT_MAKERS:
        return None, "", name
    return first, first, rest
