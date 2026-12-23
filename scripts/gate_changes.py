"""The change check of the gate files (`scripts/gate_files.py`): a change that weakens them is red unless
it declares that. Plan of record: docs/plans/2026-12-gc1-gate-table-and-known-failures.md (§4.3).

The new version is the working tree. The old one: in CI (`GITHUB_ACTIONS`), the first parent of HEAD,
which must be `GITHUB_SHA` (of a pull request's merge commit it is `main` as merged); locally, the merge
base with `origin/main`, and without a usable one the run passes, since CI is the gate. A file absent from
the old version counts as empty.

Each weakening needs exactly one declaration that this change adds (the new list minus the old one, all
fields compared) with the same subject and `change`, and each added one must match a weakening.
"""

import collections
import json
import os

import gate_files
from ci_change_set import Full, git, merge_base

SUBJECT = ("gate", "id", "facet", "job")
DOWN = (("live", "unguarded"), ("pending", "unguarded"), ("live", "pending"))


def subject(entry):
    """What a weakening is about, and what a declaration names."""
    return tuple((name, entry[name]) for name in SUBJECT if name in entry)


def table_weakenings(old, new):
    out = []
    before = {gate_files.key(row): row for row in old["row"]}
    after = {gate_files.key(row): row for row in new["row"]}
    for key, row in before.items():
        if key not in after:
            out.append((subject(row), "row removed"))
            continue
        state, now = row.get("state"), after[key].get("state")
        if (state, now) in DOWN:
            out.append((subject(row), f"{state} -> {now}"))
            if now == "unguarded":
                continue
        kept = {(c.get("job"), c.get("test")) for c in after[key].get("checks", [])}
        for job, test in dict.fromkeys((c.get("job"), c.get("test")) for c in row.get("checks", [])):
            if (job, test) not in kept:
                out.append((subject(row), f"check removed: {job}, {test}"))
    crates = {key[:2] for key in before}
    out += [(subject(row), "unguarded added") for key, row in after.items()
            if key not in before and row.get("state") == "unguarded" and key[:2] in crates]
    jobs = {job.get("name"): job for job in new["job"]}
    for job in old["job"]:
        named = (("job", job.get("name")),)
        if job.get("name") not in jobs:
            out.append((named, "job removed"))
            continue
        legs = jobs[job.get("name")].get("legs", {})
        out += [(named, f"leg removed: {leg}") for leg in job.get("legs", {}) if leg not in legs]
    return out


def failure_weakenings(old, new):
    known = {gate_files.key(failure) for failure in old["failure"]}
    return [(subject(f), "known failure added") for f in new["failure"] if gate_files.key(f) not in known]


# The files that hold coverage: (path, reader, the weakenings from old to new).
SOURCES = (
    (gate_files.TABLE, gate_files.read_table, table_weakenings),
    (gate_files.FAILURES, gate_files.read_failures, failure_weakenings),
)
PATHS = tuple(path for path, _, _ in SOURCES) + (gate_files.DECLARATIONS,)


def _block(about, change):
    lines = [*about, ("change", change), ("reason", ""), ("basis", "")]
    # A JSON string is a TOML basic string.
    return "\n".join(["[[declaration]]"] + [f"{name} = {json.dumps(value, ensure_ascii=False)}" for name, value in lines])


def compare(old, new):
    """(passed, report lines) for two versions, each {path: bytes} over `PATHS`."""
    weakenings, counts = [], {}

    def both(path, reader):
        documents = reader(old[path]), reader(new[path])
        for name in documents[0]:
            counts[name] = f"{len(documents[0][name])} -> {len(documents[1][name])}"
        return documents

    try:
        for path, reader, weaker in SOURCES:
            weakenings += weaker(*both(path, reader))
        before, after = (document["declaration"] for document in both(gate_files.DECLARATIONS, gate_files.read_declarations))
    except gate_files.FormError as e:
        return False, [str(e)]
    lines = ["entries (base -> working tree): " + ", ".join(f"{name} {n}" for name, n in counts.items())]
    fields = lambda entries: collections.Counter(tuple(sorted(e.items())) for e in entries)
    added = [dict(entry) for entry in (fields(after) - fields(before)).elements()]
    passed = True
    for about, change in weakenings:
        named = " ".join(value for _, value in about)
        match = next((d for d in added if subject(d) == about and d.get("change") == change), None)
        if match is not None:
            added.remove(match)
            lines.append(f"declared: {named}: {change} -- {match.get('reason')}")
        else:
            passed = False
            lines.append(f"UNDECLARED: {named}: {change}. To declare it, add to {gate_files.DECLARATIONS} "
                         f"and fill `reason` and `basis`:\n\n{_block(about, change)}\n")
    for declaration in added:
        passed = False
        lines.append(f"UNMATCHED: a declaration this change adds matches no weakening: {declaration}")
    if not passed:
        lines.append("A declaration makes a weakening visible; it is not approval.")
    return passed, lines


def base_commit(root, env):
    """(commit, how it was chosen); the commit is None for a local run without a usable base."""
    if env.get("GITHUB_ACTIONS"):
        head, parent = (git(root, ["rev-parse", "--verify", rev], env)[1].decode().strip() for rev in ("HEAD", "HEAD^1"))
        if head != env.get("GITHUB_SHA"):
            raise Full(f"HEAD is {head}, not GITHUB_SHA ({env.get('GITHUB_SHA')})")
        return parent, "the first parent of HEAD"
    try:
        return merge_base(root, env), "the merge base of HEAD and origin/main"
    except Full as e:
        return None, str(e)


def run(root, env):
    """(passed, report lines) for the repository at `root`."""
    try:
        base, how = base_commit(root, env)
        if base is None:
            return True, [f"gate changes: not compared ({how}); CI is the gate"]
        old = {}
        for path in PATHS:
            listed = git(root, ["ls-tree", base, "--", path], env)[1]
            old[path] = git(root, ["cat-file", "blob", f"{base}:{path}"], env)[1] if listed else b""
    except Full as e:
        return False, [f"gate changes: cannot compare: {e}"]
    passed, lines = compare(old, {path: gate_files.read_bytes(os.path.join(root, path)) for path in PATHS})
    return passed, [f"gate changes: base {base} ({how})"] + lines
