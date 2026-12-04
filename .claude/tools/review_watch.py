#!/usr/bin/env python3
"""Watch one PR for the external reviewer's answer to one trigger (`/drive` §5, PM 697 / PM 1455).

The watch only wakes the caller. It does not decide whether a round is dry, whether a loop is
finished or whether a merge may be requested: on any exit the caller returns to the review skill in
use on that PR (`/external-review` or `/external-converge`), whose Step 1 reads the same channels and
decides.

USAGE
  python3 .claude/tools/review_watch.py --pr N --head SHA --trigger ISO [options]
  python3 .claude/tools/review_watch.py --control --pr N --head SHA --trigger ISO [options]

  Arguments are named, never positional: a swapped positional pair once made a watch compare the
  head against a timestamp and report a silent window that never was (#515 R13).

  --pr N                 the PR number
  --head SHA             the head the trigger asked about (7-40 hex)
  --trigger ISO          when the trigger comment was posted, ISO 8601 with a timezone (`Z` or an
                         offset); a timestamp without one, or more than 5 minutes ahead of now, is
                         refused
  --deadline-minutes M   default: the overlay's `wakeup_surface_threshold`, counted from the trigger
                         (a fixed deadline, PM 697), not from the start of the watch
  --interval S           seconds between polls; default: the overlay's `wakeup_poll`
  --repo OWNER/NAME      default: the overlay's `repo`
  --overlay PATH         default: .claude/skills/external-converge/project.md beside this file
  --fetch-retries K      consecutive failed polls before the fetch-failure exit (default 3)
  --retry-delay S        seconds between those attempts (default 30)
  --gh PATH              the gh executable (default `gh`)

WHAT ONE POLL READS
  The three channels of `/external-review` Step 1, each paginated, filtered to the reviewer bot:
  (1) inline review comments, from GraphQL `reviewThreads` (every page; every thread's comments are
      checked against their totalCount), with each comment's `originalCommit` and its originating
      review's commit. `commit` is not used: GitHub moves an outdated comment's commit to the
      latest head, so it would make an old-head comment look current;
  (2) formal reviews (`pulls/N/reviews`): `submitted_at`, `commit_id`, body;
  (3) issue comments (`issues/N/comments`): `created_at`, body.
  and the PR head (`pulls/N`), before and after the channels.

  Classification words are read from the overlay's `## reviewer` section, never copied here:
  `bot_login`, `assessed_commit_marker`, `dry_verdict_match`, `error_verdict_match`,
  `status_comment_match`, `body_finding_match`, `quota_notice_match`; plus `## repo`,
  `## wakeup_poll`, `## wakeup_surface_threshold`. Each value is the first backticked span after
  `- `key`: `. A missing key is a usage error (exit 2), never "matches nothing".
  `error_verdict_match` and `quota_notice_match` anchor on the comment's opening, as the overlay
  states (leading white space and HTML-comment tags such as `<!-- codex-review-receipt:... -->`
  aside: the bot's verdict comments open with one, measured on #869 2026-12-03), so an item that quotes the phrase is not a notice. The other words
  are searched anywhere in the body.

  Only bot items created strictly after --trigger count. Each is sorted into exactly one of:
    status widget  (`status_comment_match`)   ignored: it is edited in place, and its creation time
                                              says nothing about this trigger
    quota notice   (`quota_notice_match`)     the quota exit
    error notice   (`error_verdict_match`)    the error exit
    assessment     an assessed commit: for an inline comment, its `originalCommit`, else its
                   review's commit (never a link in its text); for a review or issue comment, in
                   order, the marker followed by a backticked sha, the first `/blob/<sha>/` link,
                   then (reviews only) the review's `commit_id`
    ambiguous      none of the above (no sha): ignored, treated as pending
  An assessment of the watched head wakes the watch. An assessment of another head is late output
  for an older head: ignored, polling continues (gate-f97a540f IMP 1). Reactions are never read.

  A poll fails when a gh call exits non-zero (a rate-limited API read included), when its output is
  not the expected JSON shape, when GraphQL returns `errors`, when `totalCount` is missing or the
  fetched count disagrees with it, or when the head is not a hex sha. A failed poll is never read as
  "nothing yet": it is retried after --retry-delay, and --fetch-retries consecutive failures end the
  watch with the fetch-failure exit.

EXIT STATUS (one line on stdout in every case)
  0  WAKE          reviewer output created after the trigger assessed the watched head, and the PR
                   head is still the watched head
  1  (crash)       an unexpected exception; never a verdict
  2  USAGE         bad arguments, or the overlay is unreadable or lacks a key
  3  HEAD-MOVED    the PR head is no longer the watched head (re-arming is the caller's)
  4  REVIEWER-ERROR  an error notice (`error_verdict_match`) created after the trigger
  5  REVIEWER-QUOTA  a usage-limit notice (`quota_notice_match`) created after the trigger
  6  FETCH-FAILED  --fetch-retries consecutive polls failed; the channels were not observed
  7  DEADLINE      the deadline passed with every poll healthy and nothing of the above; the line
                   carries the number of healthy polls
  8  CONTROL-FAILED  (--control only) a control did not give its expected result
  Within one poll the precedence is: head moved, then wake, then quota, then error.

--control (run it, with the arming arguments, before arming)
  Exercises the same fetch and the same loop the watch runs (memory
  feedback_a-monitor-needs-a-negative-control): (a) one live fetch with the given arguments must
  succeed and the head must still be the watched head; (b) the same loop with gh made to fail, made
  to print malformed JSON and made to drop `totalCount` must end with the fetch-failure exit each
  time, never the deadline; (c) a known-round fixture (real-shaped bodies) classified with the
  overlay's words must wake on a current-head dry, and must not wake on a previous round's dry on
  the same head or on a late review of an older head. Prints `CONTROL ok ...` and exits 0, or
  `CONTROL-FAILED ...` and exits 8.
"""
import argparse
import datetime as dt
import json
import os
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_OVERLAY = os.path.join(HERE, "..", "skills", "external-converge", "project.md")
REVIEWER_KEYS = (
    "bot_login",
    "assessed_commit_marker",
    "dry_verdict_match",
    "error_verdict_match",
    "status_comment_match",
    "body_finding_match",
    "quota_notice_match",
)

EXIT_WAKE = 0
EXIT_USAGE = 2
EXIT_HEAD_MOVED = 3
EXIT_REVIEWER_ERROR = 4
EXIT_REVIEWER_QUOTA = 5
EXIT_FETCH_FAILED = 6
EXIT_DEADLINE = 7
EXIT_CONTROL_FAILED = 8

SHA_RE = re.compile(r"^[0-9a-f]{7,40}$")
BLOB_RE = re.compile(r"/blob/([0-9a-f]{7,40})/")

THREADS_QUERY = """
query($owner: String!, $name: String!, $pr: Int!, $after: String) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $pr) {
      reviewThreads(first: 100, after: $after) {
        totalCount
        pageInfo { hasNextPage endCursor }
        nodes {
          comments(first: 100) {
            totalCount
            nodes {
              createdAt
              body
              author { login }
              originalCommit { oid }
              pullRequestReview { databaseId commit { oid } }
            }
          }
        }
      }
    }
  }
}
"""


class UsageError(Exception):
    pass


class FetchError(Exception):
    pass


# ---------------------------------------------------------------- overlay

def _section(text, heading):
    lines = text.splitlines()
    out, inside = [], False
    for line in lines:
        if line.startswith("## "):
            if inside:
                break
            inside = line.strip() == "## " + heading
            continue
        if inside:
            out.append(line)
    if not inside and not out:
        raise UsageError(f"overlay has no '## {heading}' section")
    return out


def _first_code_span(lines, what):
    for line in lines:
        m = re.search(r"`([^`]+)`", line)
        if m:
            return m.group(1)
    raise UsageError(f"overlay section {what} carries no backticked value")


def _duration_seconds(value, what):
    m = re.fullmatch(r"~?\s*(\d+)\s*(min|m|s)", value.strip())
    if not m:
        raise UsageError(f"overlay {what} value [{value}] is not a duration like 45min / 300s")
    n = int(m.group(1))
    return n * 60 if m.group(2) in ("min", "m") else n


def load_overlay(path):
    try:
        with open(path, encoding="utf-8") as f:
            text = f.read()
    except OSError as e:
        raise UsageError(f"cannot read overlay {path}: {e}")
    words = {}
    for line in _section(text, "reviewer"):
        m = re.match(r"^- `([a-z_]+)`: `([^`]+)`", line)
        if m and m.group(1) in REVIEWER_KEYS:
            words[m.group(1)] = m.group(2)
    missing = [k for k in REVIEWER_KEYS if not words.get(k)]
    if missing:
        raise UsageError(f"overlay {path} '## reviewer' lacks {', '.join(missing)}")
    for k in REVIEWER_KEYS:
        if k == "bot_login":
            continue
        try:
            re.compile(words[k])
        except re.error as e:
            raise UsageError(f"overlay {k} [{words[k]}] is not a valid pattern: {e}")
    words["repo"] = _first_code_span(_section(text, "repo"), "repo")
    words["poll_seconds"] = _duration_seconds(
        _first_code_span(_section(text, "wakeup_poll"), "wakeup_poll"), "wakeup_poll")
    words["deadline_seconds"] = _duration_seconds(
        _first_code_span(_section(text, "wakeup_surface_threshold"), "wakeup_surface_threshold"),
        "wakeup_surface_threshold")
    return words


# ---------------------------------------------------------------- time

def parse_time(value, what):
    if not isinstance(value, str) or not value:
        raise ValueError(f"{what}: no timestamp")
    t = dt.datetime.fromisoformat(value.replace("Z", "+00:00"))
    if t.tzinfo is None:
        raise ValueError(f"{what}: [{value}] has no timezone")
    return t.astimezone(dt.timezone.utc)


def utcnow():
    return dt.datetime.now(dt.timezone.utc)


# ---------------------------------------------------------------- fetch

class Gh:
    """Runs gh. Returns (rc, stdout, stderr); a missing executable is rc 127, not an exception."""

    def __init__(self, path="gh"):
        self.path = path

    def __call__(self, args):
        try:
            p = subprocess.run([self.path, *args], capture_output=True, text=True, timeout=120)
        except (OSError, subprocess.TimeoutExpired) as e:
            return 127, "", str(e)
        return p.returncode, p.stdout, p.stderr


def _call_json(gh, args, what):
    rc, out, err = gh(args)
    if rc != 0:
        first = (err or "").strip().splitlines()[:1]
        raise FetchError(f"{what}: gh exited {rc}: {first[0] if first else '(no stderr)'}")
    try:
        return json.loads(out)
    except (json.JSONDecodeError, TypeError) as e:
        raise FetchError(f"{what}: malformed JSON ({e})")


def fetch_head(gh, repo, pr):
    data = _call_json(gh, ["api", f"repos/{repo}/pulls/{pr}"], "pull")
    sha = data.get("head", {}).get("sha") if isinstance(data, dict) else None
    if not isinstance(sha, str) or not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise FetchError(f"pull: no head sha (got [{sha}])")
    return sha


def fetch_inline(gh, repo, pr):
    owner, name = repo.split("/", 1)
    comments, after, page, total, fetched = [], None, 1, None, 0
    while True:
        args = ["api", "graphql", "-f", "query=" + THREADS_QUERY,
                "-F", f"owner={owner}", "-F", f"name={name}", "-F", f"pr={pr}"]
        if after:
            args += ["-f", f"after={after}"]
        data = _call_json(gh, args, f"reviewThreads page {page}")
        if not isinstance(data, dict) or data.get("errors"):
            raise FetchError(f"reviewThreads page {page}: GraphQL errors "
                             f"{json.dumps(data.get('errors') if isinstance(data, dict) else data)[:200]}")
        try:
            rt = data["data"]["repository"]["pullRequest"]["reviewThreads"]
            tc = rt["totalCount"]
            nodes = rt["nodes"]
            has_next = rt["pageInfo"]["hasNextPage"]
            cursor = rt["pageInfo"]["endCursor"]
        except (KeyError, TypeError):
            raise FetchError(f"reviewThreads page {page}: missing totalCount / nodes / pageInfo "
                             "(a failed lookup, not 0 threads)")
        if not isinstance(tc, int) or isinstance(tc, bool) or not isinstance(nodes, list):
            raise FetchError(f"reviewThreads page {page}: totalCount or nodes of the wrong type")
        total = tc if total is None else total
        for th in nodes:
            try:
                cs = th["comments"]
                ctc, cnodes = cs["totalCount"], cs["nodes"]
            except (KeyError, TypeError):
                raise FetchError(f"reviewThreads page {page}: a thread without comments.totalCount")
            if not isinstance(cnodes, list) or len(cnodes) != ctc:
                raise FetchError(f"reviewThreads page {page}: a thread holds {ctc} comments, "
                                 f"{len(cnodes) if isinstance(cnodes, list) else '?'} fetched")
            comments.extend(cnodes)
        fetched += len(nodes)
        if has_next is not True:
            break
        if not cursor:
            raise FetchError(f"reviewThreads page {page}: hasNextPage without endCursor")
        after, page = cursor, page + 1
    if fetched != total:
        raise FetchError(f"reviewThreads: totalCount={total} fetched={fetched}")
    return comments, total


def fetch_rest_list(gh, path, what):
    pages = _call_json(gh, ["api", "--paginate", "--slurp", path], what)
    if not isinstance(pages, list) or not all(isinstance(p, list) for p in pages):
        raise FetchError(f"{what}: expected a list of pages")
    items = [x for p in pages for x in p]
    if not all(isinstance(x, dict) for x in items):
        raise FetchError(f"{what}: an item is not an object")
    return items


def fetch_snapshot(gh, repo, pr):
    head = fetch_head(gh, repo, pr)
    inline, threads = fetch_inline(gh, repo, pr)
    reviews = fetch_rest_list(gh, f"repos/{repo}/pulls/{pr}/reviews", "reviews")
    comments = fetch_rest_list(gh, f"repos/{repo}/issues/{pr}/comments", "issue-comments")
    head_after = fetch_head(gh, repo, pr)
    return {"head": head, "head_after": head_after, "inline": inline, "threads": threads,
            "reviews": reviews, "comments": comments}


# ---------------------------------------------------------------- classify

def _strip_bot(login):
    return re.sub(r"\[bot\]$", "", login or "")


def _same_sha(a, b):
    if not a or not b:
        return False
    n = min(len(a), len(b))
    return n >= 7 and a[:n] == b[:n]


LEADING_TAGS_RE = re.compile(r"^(?:\s*<!--.*?-->)*\s*", re.S)


def _opens_with(pattern, body):
    """The pattern matches at the comment's visible opening (leading HTML-comment tags skipped)."""
    text = body or ""
    return re.match(pattern, text[LEADING_TAGS_RE.match(text).end():]) is not None


def _items(snap, words):
    """Every bot item of the three channels as (channel, created_at, body, fallback_sha)."""
    bot = _strip_bot(words["bot_login"])
    out = []
    for c in snap["inline"]:
        if not isinstance(c, dict):
            raise FetchError("inline: a comment is not an object")
        if _strip_bot((c.get("author") or {}).get("login")) != bot:
            continue
        sha = (c.get("originalCommit") or {}).get("oid") or \
            ((c.get("pullRequestReview") or {}).get("commit") or {}).get("oid")
        out.append(("inline", c.get("createdAt"), c.get("body", ""), sha))
    for r in snap["reviews"]:
        if _strip_bot((r.get("user") or {}).get("login")) != bot:
            continue
        if r.get("submitted_at") is None:
            continue  # a pending review has no submission yet
        out.append(("review", r.get("submitted_at"), r.get("body") or "", r.get("commit_id")))
    for c in snap["comments"]:
        if _strip_bot((c.get("user") or {}).get("login")) != bot:
            continue
        out.append(("comment", c.get("created_at"), c.get("body") or "", None))
    return out


def classify(snap, watched, trigger, words):
    """Return (exit_code or None, detail). None = nothing yet, keep polling."""
    for h in (snap["head"], snap["head_after"]):
        if not _same_sha(h, watched):
            return EXIT_HEAD_MOVED, f"HEAD-MOVED watched={watched[:10]} now={h[:10]}"
    marker_re = re.compile(words["assessed_commit_marker"] + r"[^`]*`([0-9a-f]{7,40})")
    wake, errors, quotas, old = [], [], [], 0
    for channel, at, body, fallback in _items(snap, words):
        try:
            created = parse_time(at, f"{channel} item")
        except ValueError as e:
            raise FetchError(str(e))
        if created <= trigger:
            continue
        if re.search(words["status_comment_match"], body):
            continue
        if _opens_with(words["quota_notice_match"], body):
            quotas.append(at)
            continue
        if _opens_with(words["error_verdict_match"], body):
            errors.append(at)
            continue
        if channel == "inline":
            sha = fallback  # the commit the comment was made on (originalCommit, else its review's)
        else:
            m = marker_re.search(body) or BLOB_RE.search(body)
            sha = m.group(1) if m else fallback
        if not sha:
            continue  # ambiguous: no assessed commit, treated as pending
        if _same_sha(sha, watched):
            wake.append((channel, at, body))
        else:
            old += 1
    if wake:
        by = {k: sum(1 for c, _, _ in wake if c == k) for k in ("inline", "review", "comment")}
        dry = sum(1 for c, _, b in wake if c != "inline" and re.search(words["dry_verdict_match"], b))
        badge = sum(1 for c, _, b in wake if re.search(words["body_finding_match"], b) or BLOB_RE.search(b))
        first = min(at for _, at, _ in wake)
        return EXIT_WAKE, (f"WAKE head={watched[:10]} items={len(wake)} inline={by['inline']} "
                           f"review={by['review']} comment={by['comment']} dry_text={dry} "
                           f"finding_text={badge + by['inline']} first_at={first} "
                           f"(classify with the review skill's Step 1)")
    if quotas:
        return EXIT_REVIEWER_QUOTA, f"REVIEWER-QUOTA at={quotas[0]} head={watched[:10]}"
    if errors:
        return EXIT_REVIEWER_ERROR, f"REVIEWER-ERROR at={errors[0]} head={watched[:10]}"
    return None, f"nothing yet (late items for other heads: {old})"


# ---------------------------------------------------------------- loop

def watch(cfg, gh, now=utcnow, sleep=time.sleep, log=None):
    """Run the poll loop. Returns (exit_code, line)."""
    deadline = cfg["trigger"] + dt.timedelta(seconds=cfg["deadline_seconds"])
    healthy, failures, last_err = 0, 0, ""
    while True:
        try:
            snap = fetch_snapshot(gh, cfg["repo"], cfg["pr"])
            code, line = classify(snap, cfg["head"], cfg["trigger"], cfg["words"])
        except FetchError as e:
            failures += 1
            last_err = str(e)
            if log:
                log(f"poll failed ({failures}/{cfg['fetch_retries']}): {e}")
            if failures >= cfg["fetch_retries"]:
                return EXIT_FETCH_FAILED, (f"FETCH-FAILED pr={cfg['pr']} after {failures} attempts "
                                           f"(not a quiet round): {last_err}")
            sleep(cfg["retry_delay"])
            continue
        failures = 0
        healthy += 1
        if log:
            log(f"poll {healthy} ok: threads={snap['threads']} reviews={len(snap['reviews'])} "
                f"comments={len(snap['comments'])}: {line}")
        if code is not None:
            return code, line
        remaining = (deadline - now()).total_seconds()
        if remaining <= 0:
            return EXIT_DEADLINE, (f"DEADLINE pr={cfg['pr']} head={cfg['head'][:10]} "
                                   f"deadline={deadline.strftime('%Y-%m-%dT%H:%M:%SZ')} "
                                   f"healthy_polls={healthy} (probe healthy throughout; "
                                   f"trigger likely dropped)")
        sleep(min(cfg["interval"], remaining))


# ---------------------------------------------------------------- control

OLD = "0123456789abcdef0123456789abcdef01234567"


def fixture_bodies(words, head):
    """Real-shaped reviewer bodies (shapes measured on #869 and #295, and the overlay's `## reviewer` notes)."""
    short = head[:10]
    return {
        "dry": ("<!-- codex-review-receipt:x -->\n\nCodex Review: Didn't find any major issues. "
                f"More of your lovely PRs please.\n\n**Reviewed commit:** `{short}`\n\n"
                "<details> <summary>ℹ️ About Codex in GitHub</summary>\n<br/>\n\n"
                'Comment "@codex review".\n</details>'),
        "review_finding": ("### 💡 Codex Review\n\nhttps://github.com/o/r/blob/"
                           f"{head}/crates/x/src/lib.rs#L10-L12\n"
                           "![P1 Badge](https://img.shields.io/badge/P1-orange?style=flat) **Fix it**\n\n"
                           f"Reviewed commit: `{short}`"),
        "comment_finding": (f"## Review finding\n\nhttps://github.com/o/r/blob/{head}/a.rs#L3\n"
                            "The guard drops the error."),
        "error": 'Codex Review: Something went wrong. Try again later by commenting "@codex review".',
        "quota": ("You have reached your Codex usage limits for code reviews. You can see your limits "
                  "in the [Codex usage dashboard](https://chatgpt.com/codex/cloud/settings/usage)."),
        "status": ("<!-- codex-pull-request-review-summary -->\n## Codex Review Summary\n\n"
                   "| Review | Status | Commit | Review trigger |\n|---|---|---|---|\n"
                   f"| 1 | 🔄 Running since 10:00 | `{short}` | Manual request |"),
    }


def scripted_gh(states, repo, pr):
    """A gh stand-in serving `states[i]` on the i-th poll (the last one repeats).

    Each state: {"head": sha, "head_after": sha (optional, default head), "inline": [thread comment
    lists], "reviews": [...], "comments": [...]}, or {"fail": (rc, stdout)} to make the poll's first
    call return (rc, stdout). A poll starts at a head read that does not follow the issue-comments
    read. Threads are served two per GraphQL page and REST lists two per page, so pagination is
    exercised.
    """
    st = {"poll": -1, "last": None}

    def gh(args):
        is_head = args[:2] == ["api", f"repos/{repo}/pulls/{pr}"]
        closing = is_head and st["last"] == "comments"
        if is_head and not closing:
            st["poll"] += 1
        s = states[min(max(st["poll"], 0), len(states) - 1)]
        if "fail" in s:
            st["last"] = None
            rc, out = s["fail"]
            return rc, out, "gh: API rate limit exceeded (HTTP 403)" if rc else ""
        if is_head:
            st["last"] = "head"
            sha = s.get("head_after", s["head"]) if closing else s["head"]
            return 0, json.dumps({"head": {"sha": sha}}), ""
        if args[:2] == ["api", "graphql"]:
            st["last"] = "graphql"
            threads = s.get("inline", [])
            after = next((a.split("=", 1)[1] for a in args if a.startswith("after=")), None)
            start = int(after) if after else 0
            chunk = threads[start:start + 2]
            nxt = start + 2 < len(threads)
            body = {"data": {"repository": {"pullRequest": {"reviewThreads": {
                "totalCount": len(threads),
                "pageInfo": {"hasNextPage": nxt, "endCursor": str(start + 2) if nxt else None},
                "nodes": [{"comments": {"totalCount": len(t), "nodes": t}} for t in chunk]}}}}}
            return 0, json.dumps(body), ""
        if args[:3] == ["api", "--paginate", "--slurp"]:
            key = "reviews" if args[3].endswith("/reviews") else "comments"
            st["last"] = key
            xs = s.get(key, [])
            pages = [xs[i:i + 2] for i in range(0, len(xs), 2)] or [[]]
            return 0, json.dumps(pages), ""
        return 1, "", f"unexpected gh call {args[:3]}"

    return gh


def _iso(t):
    return t.strftime("%Y-%m-%dT%H:%M:%SZ")


def fake_clock(start):
    st = {"t": start}

    def now():
        return st["t"]

    def sleep(s):
        st["t"] = st["t"] + dt.timedelta(seconds=s)

    return now, sleep


def control(cfg, gh):
    results, ok = [], True
    # (a) the live fetch, through the same call the watch makes
    try:
        snap = fetch_snapshot(gh, cfg["repo"], cfg["pr"])
        live_ok = _same_sha(snap["head"], cfg["head"]) and _same_sha(snap["head_after"], cfg["head"])
        bot = sum(1 for _ in _items(snap, cfg["words"]))
        results.append(f"live-fetch {'ok' if live_ok else 'HEAD-MOVED'} (threads={snap['threads']} "
                       f"reviews={len(snap['reviews'])} comments={len(snap['comments'])} bot_items={bot} "
                       f"head={snap['head'][:10]})")
        ok &= live_ok
    except FetchError as e:
        results.append(f"live-fetch FAILED: {e}")
        ok = False
    # (b) the same loop with a broken fetch: must be the fetch-failure exit, never the deadline
    repo, pr, head, trig = cfg["repo"], cfg["pr"], cfg["head"], cfg["trigger"]
    later = trig + dt.timedelta(seconds=cfg["deadline_seconds"] + 60)
    broken = {
        "gh-fails": {"fail": (1, "")},
        "malformed-json": {"fail": (0, "{not json")},
        "no-totalCount": None,
    }
    for name, state in broken.items():
        if state is None:
            base = scripted_gh([{"head": head}], repo, pr)

            def g(args, base=base):
                if args[:2] == ["api", "graphql"]:
                    return 0, json.dumps({"data": {"repository": {"pullRequest": {"reviewThreads": {
                        "pageInfo": {"hasNextPage": False, "endCursor": None}, "nodes": []}}}}}), ""
                return base(args)
        else:
            g = scripted_gh([state], repo, pr)
        now, sleep = fake_clock(later)
        code, _ = watch(dict(cfg, interval=1, retry_delay=1), g, now=now, sleep=sleep)
        good = code == EXIT_FETCH_FAILED
        ok &= good
        results.append(f"broken-fetch[{name}]={code}{'' if good else ' (expected 6)'}")
    # (c) the known-round fixture, classified with the overlay's words
    fx = fixture_bodies(cfg["words"], head)
    bot = cfg["words"]["bot_login"]
    before, after = _iso(trig - dt.timedelta(minutes=5)), _iso(trig + dt.timedelta(minutes=3))
    cases = {
        "current-head-dry": ([{"head": head, "comments": [
            {"user": {"login": bot}, "created_at": after, "body": fx["dry"]}]}], EXIT_WAKE),
        "previous-round-dry": ([{"head": head, "comments": [
            {"user": {"login": bot}, "created_at": before, "body": fx["dry"]}]}], EXIT_DEADLINE),
        "late-old-head-review": ([{"head": head, "reviews": [
            {"user": {"login": bot}, "submitted_at": after, "commit_id": OLD,
             "body": fixture_bodies(cfg["words"], OLD)["review_finding"]}]}], EXIT_DEADLINE),
    }
    for name, (states, want) in cases.items():
        now, sleep = fake_clock(trig + dt.timedelta(minutes=4))
        code, _ = watch(dict(cfg, interval=600), scripted_gh(states, repo, pr), now=now, sleep=sleep)
        good = code == want
        ok &= good
        results.append(f"fixture[{name}]={code}{'' if good else f' (expected {want})'}")
    head_line = "CONTROL ok" if ok else "CONTROL-FAILED"
    return (EXIT_WAKE if ok else EXIT_CONTROL_FAILED), head_line + ": " + "; ".join(results)


# ---------------------------------------------------------------- main

def build_config(argv):
    ap = argparse.ArgumentParser(prog="review_watch.py", add_help=True)
    ap.add_argument("--control", action="store_true")
    ap.add_argument("--pr", type=int, required=True)
    ap.add_argument("--head", required=True)
    ap.add_argument("--trigger", required=True)
    ap.add_argument("--deadline-minutes", type=float)
    ap.add_argument("--interval", type=float)
    ap.add_argument("--repo")
    ap.add_argument("--overlay", default=DEFAULT_OVERLAY)
    ap.add_argument("--fetch-retries", type=int, default=3)
    ap.add_argument("--retry-delay", type=float, default=30)
    ap.add_argument("--gh", default="gh")
    ap.add_argument("--verbose", action="store_true")
    try:
        a = ap.parse_args(argv)
    except SystemExit as e:
        if e.code == 0:
            raise
        raise UsageError(f"bad arguments (argparse exit {e.code})")
    words = load_overlay(a.overlay)
    head = a.head.strip().lower()
    if not SHA_RE.match(head):
        raise UsageError(f"--head [{a.head}] is not 7-40 hex")
    try:
        trigger = parse_time(a.trigger, "--trigger")
    except ValueError as e:
        raise UsageError(str(e))
    if trigger > utcnow() + dt.timedelta(minutes=5):
        raise UsageError(f"--trigger {a.trigger} is in the future (now {utcnow():%Y-%m-%dT%H:%M:%SZ}); "
                         "pass the trigger comment's UTC time")
    repo = a.repo or words["repo"]
    if not re.fullmatch(r"[^/\s]+/[^/\s]+", repo):
        raise UsageError(f"repo [{repo}] is not OWNER/NAME")
    if a.pr <= 0 or a.fetch_retries < 1:
        raise UsageError("--pr must be positive and --fetch-retries at least 1")
    cfg = {
        "pr": a.pr, "head": head, "trigger": trigger, "repo": repo, "words": words,
        "deadline_seconds": a.deadline_minutes * 60 if a.deadline_minutes is not None
        else words["deadline_seconds"],
        "interval": a.interval if a.interval is not None else words["poll_seconds"],
        "fetch_retries": a.fetch_retries, "retry_delay": a.retry_delay,
    }
    return cfg, a


def main(argv=None):
    try:
        cfg, a = build_config(sys.argv[1:] if argv is None else argv)
    except UsageError as e:
        print(f"USAGE {e}")
        return EXIT_USAGE
    gh = Gh(a.gh)
    if a.control:
        code, line = control(cfg, gh)
    else:
        log = (lambda m: print(m, file=sys.stderr, flush=True)) if a.verbose else None
        code, line = watch(cfg, gh, log=log)
    print(line, flush=True)
    return code


if __name__ == "__main__":
    sys.exit(main())
