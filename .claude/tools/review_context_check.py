#!/usr/bin/env python3
"""Mechanical pre-checks for `/elidex-review` (review-dedup proposal d-1, PM 1771 d / PM 1777).

Counts what an agent would otherwise count by hand over `$BASE...HEAD`; the judgment stays with the
agent (is there a cohesion seam, is the named receiver a real one, is it convention drift).

  python3 .claude/tools/review_context_check.py [--base BASE] [--slot-tool PATH] [--slot-ledger PATH]

Run it inside the checkout under review. BASE defaults to `origin/main`. Offline: git only, plus the
PM's slot tool when that file exists. Prints Markdown, one section per check:

  1. 1000-line files. For A/M/R tracked text files (binary skipped): the merge-base and HEAD line
     counts and the added-line count. Listed: files with >=1000 lines at HEAD that grew (HEAD lines
     > merge-base lines; a file new at >=1000 counts), and files already >=1000 at the merge-base
     whose net growth is >50 lines (`CLAUDE.md` "1000-line debt", `axes.md` Axis 5).
  2. TODO / FIXME / `todo!` / `unimplemented!` on added lines with no receiver: a `#11-...` slot ID
     or a `<path>:<line>` memo pointer, on the same line or on the comment line directly above or
     below it in the HEAD file (`CLAUDE.md` "TODO 先送り禁止").
  3. Slot IDs on added lines, from the PM's `slot_homing_check.py --added` (open / closed / pointer /
     unhomed). The tool lives outside the repo (per-user ledger); absent or unreadable => unchecked.
  4. Remote branches (`git branch -r`) whose merge-base..branch diff touches a file this diff
     touches. The current branch and BASE are excluded.

Exit: 0 every check ran; 2 some check could not run (the section says which, and a final
"Unchecked" section lists them). Exit 2 is "the agent does that check by hand", never clean.
"""
import argparse
import os
import re
import subprocess
import sys

DEFAULT_SLOT_TOOL = "/Users/kazuaki/repos/send.sh/elidex-pm-trial/tools/slot_homing_check.py"
BIG = 1000
GROW = 50
DEFER_RE = re.compile(r"\b(?:TODO|FIXME)\b|\b(?:todo|unimplemented)!")
SLOT_RE = re.compile(r"#11-[a-z0-9][a-z0-9-]*[a-z0-9]")
POINTER_RE = re.compile(r"[A-Za-z0-9_./-]+\.[A-Za-z0-9]+:\d+")
COMMENT_RE = re.compile(r"^\s*(?://|#|/\*|\*|--|<!--)")


class Unchecked(Exception):
    pass


def git(repo, *args, raw=False):
    p = subprocess.run(["git", "-C", repo, "-c", "core.quotepath=off", *args], capture_output=True)
    if p.returncode != 0:
        raise Unchecked(f"git {' '.join(args)}: {p.stderr.decode(errors='replace').strip() or p.returncode}")
    return p.stdout if raw else p.stdout.decode("utf-8", errors="replace")


def count_lines(data):
    return data.count(b"\n") + (1 if data and not data.endswith(b"\n") else 0)


def blob_lines(repo, rev, path):
    return count_lines(git(repo, "show", f"{rev}:{path}", raw=True))


def changed_files(repo, base):
    """[(status, old, new, added)] for A/M/R text files in base...HEAD; binary files skipped."""
    ns = git(repo, "diff", "--name-status", "-z", "-M", "--diff-filter=AMR", f"{base}...HEAD").split("\0")
    nu = git(repo, "diff", "--numstat", "-z", "-M", "--diff-filter=AMR", f"{base}...HEAD").split("\0")
    ents, i = [], 0
    while i < len(ns) and ns[i]:
        st = ns[i][0]
        if st == "R":
            ents.append((st, ns[i + 1], ns[i + 2]))
            i += 3
        else:
            ents.append((st, ns[i + 1], ns[i + 1]))
            i += 2
    nums, i = [], 0
    while i < len(nu) and nu[i]:
        a, _, _ = nu[i].split("\t", 2)
        rest = nu[i].split("\t", 2)[2]
        if rest == "":  # rename: "a\td\t" then old, new
            i += 3
        else:
            i += 1
        nums.append(a)
    if len(nums) != len(ents):
        raise Unchecked(f"name-status ({len(ents)}) and numstat ({len(nums)}) disagree")
    return [(s, o, n, int(a)) for (s, o, n), a in zip(ents, nums) if a != "-"]


def check_big(repo, base, files):
    mb = git(repo, "merge-base", base, "HEAD").strip()
    grew, debt = [], []
    for st, old, new, added in files:
        head = blob_lines(repo, "HEAD", new)
        before = 0 if st == "A" else blob_lines(repo, mb, old)
        if head >= BIG and head > before:
            grew.append((new, before, head, added))
        if before >= BIG and head - before > GROW:
            debt.append((new, before, head, added))
    return grew, debt


def added_lines(repo, base):
    """[(path, lineno, text)] of added lines in base...HEAD for A/M/R files."""
    out = git(repo, "diff", "-U0", "--no-color", "--no-ext-diff", "-M", "--diff-filter=AMR", f"{base}...HEAD")
    res, path, n = [], None, 0
    for line in out.splitlines():
        if line.startswith("+++ "):
            path = line[6:] if line.startswith("+++ b/") else None
        elif line.startswith("@@"):
            m = re.match(r"@@ -\S+ \+(\d+)", line)
            n = int(m.group(1)) if m else 0
        elif line.startswith("+") and path:
            res.append((path, n, line[1:]))
            n += 1
    return res


def check_todos(repo, adds):
    cache, bad = {}, []
    for path, n, text in adds:
        if not DEFER_RE.search(text):
            continue
        near = [text]
        if path not in cache:
            cache[path] = git(repo, "show", f"HEAD:{path}").splitlines()
        lines = cache[path]
        for j in (n - 2, n):  # the lines directly above and below (0-based index of n is n-1)
            if 0 <= j < len(lines) and COMMENT_RE.match(lines[j]):
                near.append(lines[j])
        if not any(SLOT_RE.search(t) or POINTER_RE.search(t) for t in near):
            bad.append((path, n, text.strip()))
    return bad


def check_slots(repo, base, tool, ledger):
    if not (os.path.isfile(tool) and os.access(tool, os.R_OK)):
        raise Unchecked(f"slot tool not readable: {tool}")
    cmd = [sys.executable, tool, "--repo", repo, "--added", f"{base}...HEAD"]
    if ledger:
        cmd += ["--ledger", ledger]
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode not in (0, 1):
        raise Unchecked(f"slot tool exit {p.returncode}: {p.stderr.strip()}")
    return [l for l in p.stdout.splitlines() if l.strip()]


def check_branches(repo, base, touched):
    cur = git(repo, "branch", "--show-current").strip()
    refs = git(repo, "branch", "-r", "--format=%(refname:short)").split()
    hits, skipped = [], []
    base_sha = git(repo, "rev-parse", "--verify", base + "^{commit}").strip()
    for ref in refs:
        if ref.endswith("/HEAD") or "->" in ref:
            continue
        if cur and ref.split("/", 1)[-1] == cur:
            continue
        try:
            if git(repo, "rev-parse", "--verify", ref + "^{commit}").strip() == base_sha:
                continue
            mb = git(repo, "merge-base", base, ref).strip()
            names = set(git(repo, "diff", "--name-only", "-z", f"{mb}..{ref}").split("\0")) - {""}
        except Unchecked:
            skipped.append(ref)
            continue
        both = sorted(names & touched)
        if both:
            hits.append((ref, both))
    return hits, skipped


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--base", default="origin/main")
    ap.add_argument("--slot-tool", default=DEFAULT_SLOT_TOOL)
    ap.add_argument("--slot-ledger", default="")
    ap.add_argument("--repo", default=".")
    a = ap.parse_args(argv)
    repo, base = a.repo, a.base
    unchecked, out = [], [f"# context-check: {base}...HEAD", ""]
    try:
        files = changed_files(repo, base)
        adds = added_lines(repo, base)
    except Unchecked as e:
        print(f"# context-check: {base}...HEAD\n\n## Unchecked\n- all checks: {e}")
        return 2
    touched = set()
    for _, o, n, _ in files:
        touched.update((o, n))

    out.append("## 1000-line files")
    try:
        grew, debt = check_big(repo, base, files)
        out.append(f"{len(files)} A/M/R text files in the diff.")
        out.append(f"- >={BIG} lines at HEAD and grew: {len(grew)}")
        out += [f"  - `{p}`: {b} -> {h} lines (+{ad} added)" for p, b, h, ad in grew]
        out.append(f"- already >={BIG} lines and net growth >{GROW}: {len(debt)}")
        out += [f"  - `{p}`: {b} -> {h} lines (+{ad} added)" for p, b, h, ad in debt]
    except Unchecked as e:
        unchecked.append("1000-line files")
        out.append(f"UNCHECKED: {e}")

    out += ["", "## TODO / FIXME / todo! / unimplemented! without a receiver"]
    try:
        bad = check_todos(repo, adds)
        out.append(f"{len(bad)} added line(s) with no `#11-...` slot or `path:line` pointer on the line or an adjacent comment line.")
        out += [f"- `{p}:{n}`: `{t[:120]}`" for p, n, t in bad]
    except Unchecked as e:
        unchecked.append("TODO receivers")
        out.append(f"UNCHECKED: {e}")

    out += ["", "## Slot IDs on added lines"]
    try:
        out += check_slots(repo, base, a.slot_tool, a.slot_ledger) or ["(none)"]
    except Unchecked as e:
        unchecked.append("slot IDs")
        out.append(f"UNCHECKED: {e}")

    out += ["", "## Remote branches touching the same files"]
    try:
        hits, skipped = check_branches(repo, base, touched)
        out.append(f"{len(hits)} branch(es) (current branch and base excluded).")
        out += [f"- `{r}`: " + ", ".join(f"`{f}`" for f in fs[:8]) + (f" (+{len(fs) - 8} more)" if len(fs) > 8 else "")
                for r, fs in hits]
        if skipped:
            unchecked.append(f"{len(skipped)} remote branch(es) with no merge-base")
            out.append("UNCHECKED: no merge-base / unreadable: " + ", ".join(f"`{r}`" for r in skipped))
    except Unchecked as e:
        unchecked.append("remote branches")
        out.append(f"UNCHECKED: {e}")

    if unchecked:
        out += ["", "## Unchecked (exit 2: the agent does these by hand; this is not clean)"]
        out += [f"- {u}" for u in unchecked]
    print("\n".join(out))
    return 2 if unchecked else 0


if __name__ == "__main__":
    sys.exit(main())
