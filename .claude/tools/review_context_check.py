#!/usr/bin/env python3
"""Mechanical pre-checks for `/elidex-review` (review-dedup proposal d-1, PM 1771 d / PM 1777).

Counts what an agent would otherwise count by hand over `$BASE...HEAD`; the judgment stays with the
agent (is there a cohesion seam, is the named receiver a real one, is it convention drift).

  python3 .claude/tools/review_context_check.py [--base BASE] [--slot-tool PATH] [--slot-ledger PATH]

Run it inside the checkout under review. BASE defaults to `origin/main`. Offline: git only, plus the
PM's slot tool (`--slot-tool` only, no environment variable; unset => the slot section is unchecked). Prints Markdown, one section per check:

  1. 1000-line files (`CLAUDE.md` "1000-line debt" is >1000; `axes.md` Axis 5 a substantive add is >50).
     For A/M/R tracked text files (binary skipped), merge-base / HEAD line counts and the added-line
     count. Listed: (a) crossed: >1000 lines at HEAD, <=1000 at the merge-base (a new file counts);
     (b) added: already >1000 at the merge-base and more than 50 lines added (added, not net).
  2. TODO / FIXME / `todo!` / `unimplemented!` on added lines, in two groups. A receiver is a `#11-...`
     slot ID or a `<path>:<line>` memo pointer, on the same line or on the comment line directly above or
     below it in the HEAD file (`CLAUDE.md` "TODO 先送り禁止"). (a) no receiver: a deferral-rule violation.
     (b) names a receiver: listed with what was found; a memo pointer is checked mechanically against HEAD
     (OK / MISSING = no such file / SHORT = fewer lines than the pointer says); a slot ID is judged by
     section 3. A syntactically valid receiver is not thereby a real one: the agent judges every (b) line.
  3. Slot IDs on added lines, from the PM's `slot_homing_check.py --added` (open / closed / pointer /
     unhomed). The tool lives outside the repo (per-user ledger); unset, absent or unreadable => unchecked.
  4. Branches (local `refs/heads` and remote `refs/remotes`, each labelled) whose `BASE...branch` diff
     touches a file this diff touches. The current branch, `*/HEAD` and a local branch whose tip equals
     its upstream's remote ref (already listed as remote) are excluded.

Every section prints what it examined, so an empty run is distinguishable from a clean one.

AI-guard: from <incidents: none — a token-cost aid, not a guard against a recorded mistake (PM 1771: each review agent re-did Axis 5's mechanical counts; d-1 of PM 1771 d / PM 1777)>; review on 2027-03-09.
Tier (PM 1662/1665): (3) -- an AI-side review aid; a wrong answer cannot hide an engine defect, and exit 2
sends the check back to the agent.
Stated limit: `is_slot` / `parse_added` mirror $PMD/tools/slot_homing_check.py and CI cannot see the PM
copy; drift is checked by hand when either changes.

Exit: 0 every check ran; 2 some check could not run (the section says which, and a final
"Unchecked" section lists them). Exit 2 is "the agent does that check by hand", never clean.
"""
import argparse
import os
import re
import subprocess
import sys

BIG = 1000  # a file is "big" when it has MORE than this many lines
GROW = 50   # a substantive add is MORE than this many added lines
DEFER_RE = re.compile(r"\b(?:TODO|FIXME)\b|\b(?:todo|unimplemented)!")
SLOT_RE = re.compile(r"#11-[a-z0-9][a-z0-9-]*[a-z0-9](-\*)?")
POINTER_RE = re.compile(r"[A-Za-z0-9_./-]+\.[A-Za-z0-9]+:\d+")
COMMENT_RE = re.compile(r"^\s*(?://|#|/\*|\*|--|<!--)")


class Unchecked(Exception):
    pass


def is_slot(token):
    """Twin of `_is_slot` in the PM's slot_homing_check.py: keep the two in step. A `#11-family-*` glob is a
    family, not a slot; a slot body has a dash and starts with a letter."""
    body = token[4:]
    return not token.endswith("-*") and "-" in body and body[0].isalpha()


def git(repo, *args, raw=False):
    p = subprocess.run(["git", "-C", repo, "-c", "core.quotepath=off", *args], capture_output=True)
    if p.returncode != 0:
        raise Unchecked(f"git {' '.join(args)}: {p.stderr.decode(errors='replace').strip() or p.returncode}")
    return p.stdout if raw else p.stdout.decode("utf-8", errors="replace")


def count_lines(data):
    return data.count(b"\n") + (1 if data and not data.endswith(b"\n") else 0)


def changed_files(repo, base):
    """[(old, new, added, deleted)] for A/M/R text files in base...HEAD (one numstat); binary skipped."""
    tok = git(repo, "diff", "--numstat", "-z", "-M", "--diff-filter=AMR", f"{base}...HEAD").split("\0")
    files, i = [], 0
    while i < len(tok) and tok[i]:
        a, d, rest = tok[i].split("\t", 2)
        if rest == "":  # rename: "a\td\t" then old, new
            old, new, i = tok[i + 1], tok[i + 2], i + 3
        else:
            old = new = rest
            i += 1
        if a != "-":
            files.append((old, new, int(a), int(d)))
    return files


def head_blobs(repo, paths):
    """{path: bytes} of the HEAD blobs, in one `git cat-file --batch`."""
    paths = sorted(set(paths))
    if not paths:
        return {}
    p = subprocess.run(["git", "-C", repo, "cat-file", "--batch"], input="".join(f"HEAD:{x}\n" for x in paths).encode(),
                       capture_output=True)
    if p.returncode != 0:
        raise Unchecked(f"git cat-file --batch: {p.stderr.decode(errors='replace').strip() or p.returncode}")
    out, pos, res = p.stdout, 0, {}
    for path in paths:
        nl = out.index(b"\n", pos)
        hdr = out[pos:nl].decode(errors="replace").split()
        if len(hdr) != 3 or hdr[1] != "blob":
            raise Unchecked(f"HEAD:{path}: {' '.join(hdr[1:]) or 'unreadable'}")
        size = int(hdr[2])
        res[path] = out[nl + 1:nl + 1 + size]
        pos = nl + 1 + size + 1
    return res


def check_big(files, blobs):
    crossed, debt = [], []
    for _, new, added, deleted in files:
        head = count_lines(blobs[new])
        before = head - added + deleted  # 0 for an added file
        if head > BIG and before <= BIG:
            crossed.append((new, before, head, added))
        if before > BIG and added > GROW:
            debt.append((new, before, head, added))
    return crossed, debt


def parse_added(diff):
    """[(path, lineno, text)] of the added lines of a `git diff -U0` text (run with --src-prefix=a/ --dst-prefix=b/).
    Twin of `parse_added` in the PM's slot_homing_check.py: keep the two in step.
    A `+++ ` line is a header only right after a `--- ` line that follows `diff --git`; inside a hunk the
    `@@ -a,b +c,d @@` counts decide what is content, so an added line `++ b/zz` stays content. A hunk whose
    file name cannot be read raises ValueError (the callers turn it into UNCHECKED / exit 2): lines are never dropped."""
    res, path, state, rem_old, rem_new, n = [], None, "idle", 0, 0, 0
    for line in diff.split("\n"):  # not splitlines(): it also splits on \r, \x0b, \x0c, \x1c.. inside content
        if rem_old > 0 or rem_new > 0:
            c = line[:1]
            if c == "+":
                if path is None:
                    raise ValueError("added line under a file header that could not be parsed")
                res.append((path, n, line[1:]))
                n += 1
                rem_new -= 1
            elif c == "-":
                rem_old -= 1
            elif c == " ":
                rem_old -= 1
                rem_new -= 1
                n += 1
            continue  # "\\ No newline at end of file" and the like count for nothing
        if line.startswith("diff --git "):
            path, state = None, "diff"
        elif line.startswith("--- ") and state == "diff":
            state = "minus"
        elif line.startswith("+++ ") and state == "minus":
            state = "plus"
            name = line[4:]
            if name == "/dev/null":
                path = None
            elif name.startswith("b/") and not name.startswith('b/"'):
                path = name[2:].rstrip("\t") if name.endswith("\t") else name[2:]  # git adds a TAB after a name with a space
            else:
                path = None
                state = "bad"  # C-quoted or otherwise unreadable name
        elif line.startswith("@@") and state in ("plus", "bad"):
            m = re.match(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", line)
            if not m:
                raise ValueError(f"unreadable hunk header: {line[:80]}")
            if state == "bad":
                raise ValueError("a file header could not be parsed (quoted or unusual path)")
            rem_old = int(m.group(2)) if m.group(2) is not None else 1
            rem_new = int(m.group(4)) if m.group(4) is not None else 1
            n = int(m.group(3))
        elif line.startswith("@@"):
            raise ValueError(f"hunk without a file header: {line[:80]}")
    return res


def added_lines(repo, base):
    """[(path, lineno, text)] of added lines in base...HEAD for A/M/R files."""
    out = git(repo, "diff", "--no-color", "--no-ext-diff", "--src-prefix=a/", "--dst-prefix=b/", "-U0", "-M",
              "--diff-filter=AMR", f"{base}...HEAD")
    try:
        return parse_added(out)
    except ValueError as e:
        raise Unchecked(f"diff parse: {e}")


def has_receiver(text):
    return any(is_slot(m.group(0)) for m in SLOT_RE.finditer(text)) or bool(POINTER_RE.search(text))


def pointer_status(repo, blobs, ptr):
    """OK / MISSING (no such file at HEAD) / SHORT (fewer lines than the pointer's line number) for `path:line`."""
    path, _, num = ptr.rpartition(":")
    path = path[2:] if path.startswith("./") else path
    data = blobs.get(path)
    if data is None:
        p = subprocess.run(["git", "-C", repo, "cat-file", "blob", f"HEAD:{path}"], capture_output=True)
        if p.returncode != 0:
            return "MISSING"
        data = p.stdout
    return "OK" if int(num) <= count_lines(data) else f"SHORT ({count_lines(data)} lines)"


def check_todos(adds, blobs, repo="."):
    """(no_receiver, with_receiver): [(path, n, text)] and [(path, n, text, [receiver description])].
    A syntactically valid receiver is not a real one: a memo pointer is checked against HEAD; a slot ID is covered by
    the slot section."""
    bad, named = [], []
    for path, n, text in adds:
        if not DEFER_RE.search(text):
            continue
        near = [text]
        lines = blobs[path].decode("utf-8", errors="replace").split("\n")  # \n only, like parse_added (splitlines() also splits on U+2028, \x0c..)
        for j in (n - 2, n):  # the lines directly above and below (0-based index of n is n-1)
            if 0 <= j < len(lines) and COMMENT_RE.match(lines[j]):
                near.append(lines[j])
        recv = []
        for t in near:
            recv += [f"slot `{m.group(0)}` (see the slot section)" for m in SLOT_RE.finditer(t) if is_slot(m.group(0))]
            recv += [f"pointer `{m.group(0)}`: {pointer_status(repo, blobs, m.group(0))}" for m in POINTER_RE.finditer(t)]
        if recv:
            named.append((path, n, text.strip(), list(dict.fromkeys(recv))))
        else:
            bad.append((path, n, text.strip()))
    return bad, named


def check_slots(repo, base, tool, ledger):
    if not tool:
        raise Unchecked("slot tool not set: pass --slot-tool")
    if not (os.path.isfile(tool) and os.access(tool, os.R_OK)):
        raise Unchecked(f"slot tool not readable: {tool}")
    cmd = [sys.executable, tool, "--repo", repo, "--added", f"{base}...HEAD"]
    if ledger:
        cmd += ["--ledger", ledger]
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode not in (0, 1):
        raise Unchecked(f"slot tool exit {p.returncode}: {p.stderr.strip()}")
    return [l for l in p.stdout.split("\n") if l.strip()]


def touched_paths(repo, base):
    """Every path this branch touches, any status (deletes and binaries too; with --no-renames a rename is a delete + an add)."""
    tok = git(repo, "diff", "--name-status", "-z", "--no-renames", f"{base}...HEAD").split("\0")
    return {tok[i + 1] for i in range(0, len(tok) - 1, 2)}


def check_branches(repo, base, touched):
    """(hits, skipped, n_local, n_remote): hits = [(label, ref, files)]; label is "local" or "remote"."""
    cur = git(repo, "branch", "--show-current").strip()
    # full refname, not :short -- the short form of refs/remotes/origin/HEAD is "origin"
    rows = [l.split(" ") for l in git(repo, "for-each-ref", "--format=%(refname) %(objectname) %(upstream)",
                                       "refs/remotes", "refs/heads").splitlines()]
    tips = {r[0]: r[1] for r in rows}
    base_tip = git(repo, "rev-parse", "--verify", f"{base}^{{commit}}").strip()
    cand = []
    for ref, _, up in ((r + ["", ""])[:3] for r in rows):
        if ref.endswith("/HEAD") or tips[ref] == base_tip:  # a branch at BASE has an empty diff
            continue
        if ref.startswith("refs/remotes/"):
            name = ref[len("refs/remotes/"):]
            if cur and name.split("/", 1)[-1] == cur:
                continue
            cand.append(("remote", name, ref))
        else:
            name = ref[len("refs/heads/"):]
            if name == cur or (up and tips.get(up) == tips[ref]):
                continue  # the current branch, or a local branch the remote ref already covers
            cand.append(("local", name, ref))
    hits, skipped = [], []
    for label, ref, full in cand:  # git gets the fully qualified ref (a same-named tag must not win); ref is display only
        try:
            names = set(git(repo, "diff", "--name-only", "-z", "--no-renames", f"{base}...{full}").split("\0")) - {""}
        except Unchecked:  # no merge-base / unreadable
            skipped.append(f"{label} {ref}")
            continue
        both = sorted(names & touched)
        if both:
            hits.append((label, ref, both))
    n_local = sum(1 for l, _, _ in cand if l == "local")
    return hits, skipped, n_local, len(cand) - n_local


def section_big(ctx):
    crossed, debt = check_big(ctx["files"], ctx["blobs"])
    out = [f"Examined {len(ctx['files'])} changed A/M/R text files (binary skipped).",
           f"- crossed >{BIG} lines (<={BIG} at the merge-base): {len(crossed)}"]
    out += [f"  - `{p}`: before {b} / after {h} / added {ad}" for p, b, h, ad in crossed]
    out.append(f"- already >{BIG} lines at the merge-base and >{GROW} lines added: {len(debt)}")
    out += [f"  - `{p}`: before {b} / after {h} / added {ad}" for p, b, h, ad in debt]
    return out, []


def section_todos(ctx):
    bad, named = check_todos(ctx["adds"], ctx["blobs"], ctx["repo"])
    out = [f"Scanned {len(ctx['adds'])} added lines in {len({a[0] for a in ctx['adds']})} files.",
           f"(a) {len(bad)} added line(s) with no `#11-...` slot or `path:line` pointer on the line or an adjacent comment line:"]
    out += [f"- `{p}:{n}`: `{t[:120]}`" for p, n, t in bad]
    out.append(f"(b) {len(named)} added line(s) naming a receiver (pointer status is checked against HEAD; slot IDs are judged by the slot section):")
    out += [f"- `{p}:{n}`: `{t[:120]}` -> " + "; ".join(r) for p, n, t, r in named]
    return out, []


def section_slots(ctx):
    res = check_slots(ctx["repo"], ctx["base"], ctx["slot_tool"], ctx["slot_ledger"])
    pre = f"Scanned {len(ctx['adds'])} added lines in {len({a[0] for a in ctx['adds']})} files by the PM slot tool."
    return [pre] + (res or ["(none)"]), []


def section_branches(ctx):
    hits, skipped, n_local, n_remote = check_branches(ctx["repo"], ctx["base"], ctx["touched"])
    out = [f"Examined {n_local} local and {n_remote} remote branch(es) (current branch, `*/HEAD`, branches at BASE and local branches "
           f"equal to their upstream excluded); {len(hits)} overlap."]
    out += [f"- {lab} `{r}`: " + ", ".join(f"`{f}`" for f in fs[:8]) + (f" (+{len(fs) - 8} more)" if len(fs) > 8 else "")
            for lab, r, fs in hits]
    extra = []
    if skipped:
        extra.append(f"{len(skipped)} branch(es) with no merge-base")
        out.append("UNCHECKED: no merge-base / unreadable: " + ", ".join(f"`{r}`" for r in skipped))
    return out, extra


# (title, label in the Unchecked list, fn(ctx) -> (lines, extra unchecked labels))
SECTIONS = [
    ("1000-line files", "1000-line files", section_big),
    ("TODO / FIXME / todo! / unimplemented! and their receivers", "TODO receivers", section_todos),
    ("Slot IDs on added lines", "slot IDs", section_slots),
    ("Branches touching the same files", "branches", section_branches),
]


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--base", default="origin/main")
    ap.add_argument("--slot-tool", default="")
    ap.add_argument("--slot-ledger", default="")
    ap.add_argument("--repo", default=".")
    a = ap.parse_args(argv)
    repo, base = a.repo, a.base
    header = f"# context-check: {base}...HEAD"
    try:
        files = changed_files(repo, base)
        adds = added_lines(repo, base)
        blobs = head_blobs(repo, [f[1] for f in files])
        touched = touched_paths(repo, base)
    except Exception as e:
        print(f"{header}\n\n## Unchecked\n- all checks: {e if isinstance(e, Unchecked) else type(e).__name__ + ': ' + str(e)}")
        return 2
    ctx = {"repo": repo, "base": base, "files": files, "adds": adds, "blobs": blobs,
           "touched": touched, "slot_tool": a.slot_tool, "slot_ledger": a.slot_ledger}
    unchecked, out = [], [header]
    for title, label, fn in SECTIONS:
        out += ["", f"## {title}"]
        try:
            lines, extra = fn(ctx)
            out += lines
            unchecked += extra
        except Exception as e:  # Unchecked or anything unexpected: this section is by hand, never a traceback
            unchecked.append(label)
            out.append(f"UNCHECKED: {e if isinstance(e, Unchecked) else type(e).__name__ + ': ' + str(e)}")
    if unchecked:
        out += ["", "## Unchecked (exit 2: the agent does these by hand; this is not clean)"]
        out += [f"- {u}" for u in unchecked]
    print("\n".join(out))
    return 2 if unchecked else 0


if __name__ == "__main__":
    sys.exit(main())
