#!/usr/bin/env python3
"""The 100 sites of gate G3 (`docs/plans/2026-12-m4-12-exit-gates-umbrella.md` §7.1) and the rule that picks them.

THE RULE. The candidates are the rows of the two survey files (`SURVEYS`), in that order. Their columns
`url`, `category` and `language` are all it reads.
1. A stratum is a language and a category. The 100 places are shared among the strata in proportion to
   their number of candidates: each gets the whole part of its share, and the places left go one each to
   the largest remainders. A tie for the last place is an error: the rule would have to say more.
2. A stratum takes its first candidates in file order, passing over the excluded ones. One that runs short
   is an error, so that somebody decides; no other stratum fills in unseen. (Today the smallest has 34
   candidates for 4 places.) Exclusions do not change the shares.
3. An exclusion is a fact about the site that prevents a look: it is gone, it needs an account, its
   content is for adults only, an ordinary request that does not name elidex is refused too (the reason
   gives the status), or it shows nothing without an agreement that cannot be refused. That elidex fails on
   a site is never one. `robots.txt` is one only for an unattended walk by an agent.

The list file (`LIST`) holds the exclusions, written by hand, and the sites, written by this script:
    python3 scripts/site_list.py --write
`scripts/test_site_list.py` fails when the two disagree."""

import collections
import csv
import datetime
import os
import sys
import tomllib

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SURVEYS = tuple(f"crates/tools/elidex-crawler/data/sites-{language}.csv" for language in ("ja", "en"))
LIST = "docs/exit-gates/sites.toml"
SIZE = 100
SITES = "# The sites, written by `python3 scripts/site_list.py --write`.\n"


def candidates(root=REPO):
    rows = []
    for path in SURVEYS:
        with open(os.path.join(root, path), encoding="utf-8", newline="") as f:
            rows += [(row["url"], row["category"], row["language"]) for row in csv.DictReader(f)]
    return rows


def shares(counts, size=SIZE):
    """Places per stratum: whole parts, then the largest remainders."""
    total = sum(counts.values())
    places = {k: n * size // total for k, n in counts.items()}
    rest = {k: n * size % total for k, n in counts.items()}
    order = sorted(rest, key=rest.get, reverse=True)
    left = size - sum(places.values())
    if left and rest[order[left - 1]] == rest[order[left]]:
        raise ValueError(f"{order[left - 1]} and {order[left]} tie for the last place")
    for k in order[:left]:
        places[k] += 1
    return places


def pick(rows, excluded, size=SIZE):
    """The sites, stratum by stratum in the order the strata first appear."""
    unknown = set(excluded) - {url for url, _, _ in rows}
    if unknown:
        raise ValueError(f"excluded but not a candidate: {sorted(unknown)}")
    strata = collections.defaultdict(list)
    for row in rows:
        strata[row[2], row[1]].append(row)
    sites = []
    for key, places in shares({k: len(v) for k, v in strata.items()}, size).items():
        usable = [row for row in strata[key] if row[0] not in excluded]
        if len(usable) < places:
            raise ValueError(f"{key} has {len(usable)} candidates left for {places} places")
        sites += usable[:places]
    return sites


def read_list(text):
    """The excluded URLs and the listed sites of a list file."""
    data = tomllib.loads(text)
    if set(data) - {"excluded", "site"}:
        raise ValueError("a key other than `excluded` and `site`")
    excluded = data.get("excluded", [])
    for entry in excluded:
        if set(entry) != {"url", "reason", "date"} or not isinstance(entry["date"], datetime.date):
            raise ValueError(f"an exclusion has a url, a reason and a date: {entry}")
        if not isinstance(entry["reason"], str) or not entry["reason"].strip():
            raise ValueError(f"an exclusion without a reason: {entry}")
    urls = [entry["url"] for entry in excluded]
    if len(urls) != len(set(urls)):
        raise ValueError("a site is excluded twice")
    return urls, [(s["url"], s["category"], s["language"]) for s in data.get("site", [])]


def render(sites):
    return "site = [\n" + "".join(
        f'  {{ url = "{url}", category = "{category}", language = "{language}" }},\n' for url, category, language in sites
    ) + "]\n"


def rewritten(text, rows):
    """A list file's text with the sites that the rule gives for its exclusions."""
    by_hand = text.partition(SITES)[0]
    excluded, _ = read_list(by_hand)
    return by_hand + SITES + render(pick(rows, excluded))


def main(argv):
    if argv != ["--write"]:
        print("usage: site_list.py --write", file=sys.stderr)
        return 2
    path = os.path.join(REPO, LIST)
    with open(path, encoding="utf-8") as f:
        text = rewritten(f.read(), candidates())
    # Opened only now: an error above leaves the exclusions, written by hand, in the file.
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
