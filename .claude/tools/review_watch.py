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
  --head SHA             the head the trigger asked about (7-40 hex). Resolved once, before the first
                         poll, against the PR's commits (`pulls/N/commits`) to one full sha; a prefix of
                         no PR commit or of several is refused (exit 2), a failed read of that list is
                         a fetch failure. From then on every head comparison is exact equality with
                         the full sha (gate-f7e48b1c IMP 3)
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
  The deadline and the interval, given or read from the overlay, must be finite and positive, and
  the retry delay finite and not negative; anything else is a usage error.
  --gh PATH              the gh executable (default `gh`)

WHAT ONE POLL READS
  The three channels of `/external-review` Step 1, each paginated, filtered to the reviewer bot:
  (1) inline review comments, from GraphQL `reviewThreads` (every page; every thread's comments are
      checked against their totalCount), with each comment's `originalCommit` and its originating
      review's commit. `commit` is not used: GitHub moves an outdated comment's commit to the
      latest head, so it would make an old-head comment look current;
  (2) formal reviews (`pulls/N/reviews`): `submitted_at`, `commit_id`, body;
  (3) issue comments (`issues/N/comments`): `created_at`, body (every author: the trigger comments
      are read from here too).
  and the PR head (`pulls/N`), before and after the channels.

  Classification words are read from the overlay's `## reviewer` section, never copied here:
  `bot_login`, `trigger`, `assessed_commit_marker`, `dry_verdict_match`, `error_verdict_match`,
  `status_comment_match`, `body_finding_match`, `quota_notice_match`; plus `## repo`,
  `## wakeup_poll`, `## wakeup_surface_threshold`. Each value is the first backticked span after
  `- `key`: `. A missing key is a usage error (exit 2), never "matches nothing". `trigger` is
  literal text (a comment containing it is a trigger comment); the others are patterns.
  The overlay's `error_verdict_match` also carries `quota_notice_match` as an alternative (for the
  global Step 1, which has no quota slot); the quota test runs first, so a quota notice still
  takes the quota exit.
  `error_verdict_match` and `quota_notice_match` anchor on the comment's opening, as the overlay
  states (leading white space and HTML-comment tags such as `<!-- codex-review-receipt:... -->`
  aside: the bot's verdict comments open with one, measured on #869 2026-12-03), so an item that quotes the phrase is not a notice. The other words
  are searched anywhere in the body.

  Only bot items created strictly after --trigger count. Each is sorted into exactly one of:
    status widget  (`status_comment_match`)   ignored: it is edited in place, and its creation time
                                              says nothing about this trigger
    quota notice   (`quota_notice_match`)     the quota exit
    error notice   (`error_verdict_match`)    the error exit
    assessment     an assessed commit (gate-f7e48b1c IMP 2). For an inline comment, its
                   `originalCommit`, else its review's commit; a link in its text is never read.
                   For a review or issue comment, the structured evidence: the marker followed by a
                   backticked sha, and (reviews only) the review's `commit_id`. A `/blob/<sha>/...#L<n>`
                   link counts only when it points into this repository (--repo) and carries a
                   line anchor; it is the evidence only when there is no structured evidence, and
                   any piece that disagrees with another (one is not a prefix of the other) leaves
                   the item unattributed ("conflicting", ignored like ambiguous)
    ambiguous      none of the above (no sha): ignored, treated as pending
  An assessment of the watched head wakes the watch: a full sha must equal the watched sha, an
  abbreviated one (the marker's) must be a prefix of it. An assessment of another head is late
  output for an older head: ignored, polling continues (gate-f97a540f IMP 1). Reactions are never
  read.

  Earlier triggers on the same head (gate-f7e48b1c IMP 1). Creation time and sha cannot tell this
  trigger's answer from the late answer to an earlier trigger on the same head. A trigger comment
  (not by the bot, containing `trigger`) is outstanding when it was posted before --trigger, after
  both the watched head's committer date and the last assessment of the watched head created at or
  before --trigger, and no error or quota notice followed it before --trigger. WAKE carries
  `prior_outstanding_triggers=N` and, when N > 0, `earliest_outstanding_at=<time>`: the output that
  woke the watch may answer that earlier trigger rather than this one, and the review skill reads
  the items from the earliest outstanding trigger on.

  A poll fails when a gh call exits non-zero (a rate-limited API read included), when its output is
  not the expected JSON shape, when GraphQL returns `errors`, when a page lacks `totalCount`, a
  page's `totalCount` differs from the first page's, the cursor does not advance, or the fetched
  count disagrees with the total, when a REST list has no page at all (an empty list is `[[]]`),
  when a record lacks a field the classification reads (or carries the wrong type: null only where
  the API allows it, such as a pending review's `submitted_at`), or when the head is not a full hex
  sha. A failed poll is never read as "nothing yet": it is retried after --retry-delay, and
  --fetch-retries consecutive failures end the watch with the fetch-failure exit.

EXIT STATUS (the single statement of the exit codes)
  0  WAKE          reviewer output created after the trigger assessed the watched head, and the PR
                   head is still the watched head; carries `prior_outstanding_triggers=N`
  1  (crash)       an unexpected exception; never a verdict
  2  USAGE         bad arguments, the overlay is unreadable or lacks a key, or --head names no single
                   commit of the PR
  3  HEAD-MOVED    the PR head is no longer the watched head (re-arming is the caller's)
  4  REVIEWER-ERROR  an error notice (`error_verdict_match`) created after the trigger
  5  REVIEWER-QUOTA  a usage-limit notice (`quota_notice_match`) created after the trigger
  6  FETCH-FAILED  --fetch-retries consecutive polls (or reads of the PR's commits) failed; the
                   channels were not observed
  7  DEADLINE      the deadline passed with every poll healthy and nothing of the above; the line
                   carries the number of healthy polls
  8  CONTROL-FAILED  (--control only) a control did not give its expected result
  9  DEADLINE-INTERRUPTED  the deadline passed with nothing of the above, but at least one poll
                   failed and was retried; the line carries `healthy_polls` and `failed_polls`. It is
                   not "healthy throughout", so it is no evidence by itself that the trigger dropped
  Within one poll the precedence is: head moved, then wake, then quota, then error.
  Exits 0 and 2-9 print exactly one line on stdout (with --verbose, the per-poll log goes to
  stderr). The exceptions: exit 1 prints a Python traceback on stderr and no status line, and
  --help prints the multi-line usage and exits 0.

--control (run it, with the arming arguments, before arming)
  Exercises the same fetch and the same loop the watch runs (memory
  feedback_a-monitor-needs-a-negative-control): (a) one read of the PR's commits must resolve
  --head, then one live fetch with the given arguments must succeed, pass the same record checks
  and classification the watch applies, and show the head still at the watched head; (b) the same
  loop with gh made to fail, made to print malformed JSON and made to drop `totalCount` must end
  with the fetch-failure exit each time, never the deadline; (c) a known-round fixture
  (real-shaped bodies) classified with the overlay's words must wake on a current-head dry, must
  not wake on a previous round's dry on the same head or on a late review of an older head, and a
  move to a head sharing the watched head's first digits must be HEAD-MOVED. Prints
  `CONTROL ok ...` and exits 0, or `CONTROL-FAILED ...` and exits 8.
"""
import argparse
import datetime as dt
import json
import math
import os
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_OVERLAY = os.path.join(HERE, "..", "skills", "external-converge", "project.md")
REVIEWER_KEYS = (
    "bot_login",
    "trigger",
    "assessed_commit_marker",
    "dry_verdict_match",
    "error_verdict_match",
    "status_comment_match",
    "body_finding_match",
    "quota_notice_match",
)
LITERAL_KEYS = ("bot_login", "trigger")  # compared as text; the other keys are patterns

EXIT_WAKE = 0
EXIT_USAGE = 2
EXIT_HEAD_MOVED = 3
EXIT_REVIEWER_ERROR = 4
EXIT_REVIEWER_QUOTA = 5
EXIT_FETCH_FAILED = 6
EXIT_DEADLINE = 7
EXIT_CONTROL_FAILED = 8
EXIT_DEADLINE_INTERRUPTED = 9

SHA_RE = re.compile(r"^[0-9a-f]{7,40}$")
FULL_SHA_RE = re.compile(r"[0-9a-f]{40}")
BLOB_RE = re.compile(r"/blob/([0-9a-f]{7,40})/")  # finding diagnostic only, never attribution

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
    if n <= 0:
        raise UsageError(f"overlay {what} value [{value}] is not positive")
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
        if k in LITERAL_KEYS:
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
    try:
        t = dt.datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError:
        raise ValueError(f"{what}: [{value}] is not an ISO 8601 time")
    if t.tzinfo is None:
        raise ValueError(f"{what}: [{value}] has no timezone")
    return t.astimezone(dt.timezone.utc)


def utcnow():
    return dt.datetime.now(dt.timezone.utc)


def _iso(t):
    return t.strftime("%Y-%m-%dT%H:%M:%SZ")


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


def _field(record, key, types, what):
    """record[key], which must be present and of `types` (include type(None) where the API allows null)."""
    if not isinstance(record, dict) or key not in record:
        raise FetchError(f"{what}: a record without `{key}`")
    value = record[key]
    if not isinstance(value, types) or isinstance(value, bool):
        raise FetchError(f"{what}: `{key}` is {type(value).__name__}")
    return value


NULLABLE_DICT = (dict, type(None))
NULLABLE_STR = (str, type(None))


def fetch_head(gh, repo, pr):
    data = _call_json(gh, ["api", f"repos/{repo}/pulls/{pr}"], "pull")
    head = data.get("head") if isinstance(data, dict) else None
    sha = head.get("sha") if isinstance(head, dict) else None
    if not isinstance(sha, str) or not FULL_SHA_RE.fullmatch(sha):
        raise FetchError(f"pull: no head sha (got [{sha}])")
    return sha


def fetch_inline(gh, repo, pr):
    owner, name = repo.split("/", 1)
    comments, after, page, total, fetched, cursors = [], None, 1, None, 0, set()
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
        if not isinstance(tc, int) or isinstance(tc, bool) or not isinstance(nodes, list) \
                or not isinstance(has_next, bool):
            raise FetchError(f"reviewThreads page {page}: totalCount, nodes or hasNextPage of the wrong type")
        if total is None:
            total = tc
        elif tc != total:
            raise FetchError(f"reviewThreads page {page}: totalCount={tc}, page 1 said {total} "
                             "(the connection changed while it was read)")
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
        if not has_next:
            break
        if not cursor:
            raise FetchError(f"reviewThreads page {page}: hasNextPage without endCursor")
        if cursor in cursors:
            raise FetchError(f"reviewThreads page {page}: endCursor repeats an earlier page's "
                             "(the cursor does not advance)")
        cursors.add(cursor)
        after, page = cursor, page + 1
    if fetched != total:
        raise FetchError(f"reviewThreads: totalCount={total} fetched={fetched}")
    return comments, total


def fetch_rest_list(gh, path, what):
    pages = _call_json(gh, ["api", "--paginate", "--slurp", path], what)
    if not isinstance(pages, list) or not pages or not all(isinstance(p, list) for p in pages):
        raise FetchError(f"{what}: expected a non-empty list of pages (an empty list is [[]])")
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


def resolve_head(gh, repo, pr, head):
    """The one full sha of the PR's commits that `head` abbreviates, and its committer date.

    UsageError when no commit or several match; FetchError when the list cannot be read."""
    commits = fetch_rest_list(gh, f"repos/{repo}/pulls/{pr}/commits", "pull-commits")
    hits = {}
    for c in commits:
        sha = _field(c, "sha", str, "pull-commits")
        if not FULL_SHA_RE.fullmatch(sha):
            raise FetchError(f"pull-commits: [{sha}] is not a full sha")
        if not sha.startswith(head):
            continue
        commit = _field(c, "commit", dict, "pull-commits")
        committer = _field(commit, "committer", dict, "pull-commits")
        try:
            hits[sha] = parse_time(_field(committer, "date", str, "pull-commits"), "pull-commits")
        except ValueError as e:
            raise FetchError(str(e))
    if len(hits) > 1:
        raise UsageError(f"--head {head} is ambiguous among PR {pr}'s commits: "
                         f"{', '.join(sorted(hits))}")
    if not hits:
        cap = "; the API lists at most 250" if len(commits) >= 250 else ""
        raise UsageError(f"--head {head} is not a commit of PR {pr} ({len(commits)} commits read{cap})")
    return next(iter(hits.items()))


# ---------------------------------------------------------------- classify

def _strip_bot(login):
    return re.sub(r"\[bot\]$", "", login or "")


def _assesses(sha, watched):
    """`sha` names the watched (full) head: equal when full, a prefix when abbreviated."""
    return bool(sha) and len(sha) >= 7 and watched.startswith(sha)


LEADING_TAGS_RE = re.compile(r"^(?:\s*<!--.*?-->)*\s*", re.S)


def _opens_with(pattern, body):
    """The pattern matches at the comment's visible opening (leading HTML-comment tags skipped)."""
    text = body or ""
    return re.match(pattern, text[LEADING_TAGS_RE.match(text).end():]) is not None


def _time(value, what):
    try:
        return parse_time(value, what)
    except ValueError as e:
        raise FetchError(str(e))


def _items(snap, words):
    """Every bot item of the three channels, and the times of the trigger comments.

    Each item: {channel, at, t, body, sha}; `sha` is the structured commit (inline: originalCommit,
    else its review's commit; review: commit_id; issue comment: None). Records missing a field this
    reads raise FetchError."""
    bot = _strip_bot(words["bot_login"])
    out, triggers = [], []
    for c in snap["inline"]:
        w = "inline comment"
        if not isinstance(c, dict):
            raise FetchError(f"{w}: not an object")
        author = _field(c, "author", NULLABLE_DICT, w)
        login = _field(author, "login", str, w) if author else ""
        body = _field(c, "body", str, w)
        at = _field(c, "createdAt", str, w)
        oc = _field(c, "originalCommit", NULLABLE_DICT, w)
        prr = _field(c, "pullRequestReview", NULLABLE_DICT, w)
        rc = _field(prr, "commit", NULLABLE_DICT, w) if prr else None
        sha = (_field(oc, "oid", str, w) if oc else None) or (_field(rc, "oid", str, w) if rc else None)
        if _strip_bot(login) != bot:
            continue
        out.append({"channel": "inline", "at": at, "t": _time(at, w), "body": body, "sha": sha})
    for r in snap["reviews"]:
        w = "review"
        user = _field(r, "user", NULLABLE_DICT, w)
        if _strip_bot(_field(user, "login", str, w) if user else "") != bot:
            continue
        state = _field(r, "state", str, w)
        at = _field(r, "submitted_at", NULLABLE_STR, w)
        body = _field(r, "body", NULLABLE_STR, w) or ""
        sha = _field(r, "commit_id", NULLABLE_STR, w)
        if at is None:
            if state != "PENDING":
                raise FetchError(f"{w}: state {state} without submitted_at")
            continue  # a pending review has no submission yet
        out.append({"channel": "review", "at": at, "t": _time(at, w), "body": body, "sha": sha})
    for c in snap["comments"]:
        w = "issue comment"
        user = _field(c, "user", NULLABLE_DICT, w)
        login = _field(user, "login", str, w) if user else ""
        at = _field(c, "created_at", str, w)
        body = _field(c, "body", NULLABLE_STR, w) or ""
        if _strip_bot(login) != bot:
            if words["trigger"] in body:
                triggers.append(_time(at, w))
            continue
        out.append({"channel": "comment", "at": at, "t": _time(at, w), "body": body, "sha": None})
    return out, triggers


def _attributed(item, marker_re, link_re):
    """(sha, conflicting) for one item: the assessed commit, or None."""
    if item["channel"] == "inline":
        return item["sha"], False  # the commit the comment was made on; its text is never read
    body = item["body"]
    structured = set()
    m = marker_re.search(body)
    if m:
        structured.add(m.group(1))
    if item["sha"]:
        structured.add(item["sha"].lower())
    links = {s.lower() for s in link_re.findall(body)}
    pieces = structured | links if structured else links
    if not pieces:
        return None, False
    longest = max(pieces, key=len)
    if all(longest.startswith(p) for p in pieces):
        return longest if not structured else max(structured, key=len), False
    return None, True


def classify(snap, cfg):
    """Return (exit_code or None, detail). None = nothing yet, keep polling."""
    watched, trigger, words = cfg["head"], cfg["trigger"], cfg["words"]
    for h in (snap["head"], snap["head_after"]):
        if h != watched:
            return EXIT_HEAD_MOVED, f"HEAD-MOVED watched={watched[:10]} now={h[:10]}"
    marker_re = re.compile(words["assessed_commit_marker"] + r"[^`]*`([0-9a-f]{7,40})")
    link_re = re.compile(r"https://github\.com/" + re.escape(cfg["repo"]) +
                         r"/blob/([0-9a-fA-F]{7,40})/[^\s)#]*#L\d+", re.I)
    items, triggers = _items(snap, words)
    wake, errors, quotas, old, conflicting = [], [], [], 0, 0
    answered_before, notices_before = [], []
    for it in items:
        body = it["body"]
        if re.search(words["status_comment_match"], body):
            continue
        if _opens_with(words["quota_notice_match"], body):
            kind, sha = "quota", None
        elif _opens_with(words["error_verdict_match"], body):
            kind, sha = "error", None
        else:
            sha, conflict = _attributed(it, marker_re, link_re)
            kind = "conflicting" if conflict else ("assessment" if sha else "ambiguous")
        if it["t"] <= trigger:
            if kind in ("quota", "error"):
                notices_before.append(it["t"])
            elif kind == "assessment" and _assesses(sha, watched):
                answered_before.append(it["t"])
            continue
        if kind == "quota":
            quotas.append(it["at"])
        elif kind == "error":
            errors.append(it["at"])
        elif kind == "conflicting":
            conflicting += 1
        elif kind == "assessment":
            if _assesses(sha, watched):
                wake.append(it)
            else:
                old += 1
    if wake:
        bound = max([cfg["head_committed_at"], *answered_before])
        prior = sorted(t for t in triggers if bound < t < trigger
                       and not any(t < n for n in notices_before))
        by = {k: sum(1 for w in wake if w["channel"] == k) for k in ("inline", "review", "comment")}
        dry = sum(1 for w in wake if w["channel"] != "inline"
                  and re.search(words["dry_verdict_match"], w["body"]))
        finding = sum(1 for w in wake if w["channel"] == "inline"
                      or re.search(words["body_finding_match"], w["body"]) or BLOB_RE.search(w["body"]))
        first = min(w["at"] for w in wake)
        outstanding = f"prior_outstanding_triggers={len(prior)}"
        if prior:
            outstanding += (f" earliest_outstanding_at={_iso(prior[0])} (this output may answer that "
                            "earlier trigger)")
        return EXIT_WAKE, (f"WAKE head={watched[:10]} items={len(wake)} inline={by['inline']} "
                           f"review={by['review']} comment={by['comment']} dry_text={dry} "
                           f"finding_text={finding} first_at={first} {outstanding} "
                           f"(classify with the review skill's Step 1)")
    if quotas:
        return EXIT_REVIEWER_QUOTA, f"REVIEWER-QUOTA at={quotas[0]} head={watched[:10]}"
    if errors:
        return EXIT_REVIEWER_ERROR, f"REVIEWER-ERROR at={errors[0]} head={watched[:10]}"
    return None, f"nothing yet (late items for other heads: {old}; conflicting: {conflicting})"


# ---------------------------------------------------------------- loop

def watch(cfg, gh, now=utcnow, sleep=time.sleep, log=None):
    """Run the poll loop. Returns (exit_code, line)."""
    deadline = cfg["trigger"] + dt.timedelta(seconds=cfg["deadline_seconds"])
    healthy, failures, failed_total, last_err = 0, 0, 0, ""
    while True:
        try:
            snap = fetch_snapshot(gh, cfg["repo"], cfg["pr"])
            code, line = classify(snap, cfg)
        except FetchError as e:
            failures += 1
            failed_total += 1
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
            where = (f"pr={cfg['pr']} head={cfg['head'][:10]} "
                     f"deadline={deadline.strftime('%Y-%m-%dT%H:%M:%SZ')} healthy_polls={healthy}")
            if failed_total:
                return EXIT_DEADLINE_INTERRUPTED, (
                    f"DEADLINE-INTERRUPTED {where} failed_polls={failed_total} (some polls failed and "
                    f"were retried; not healthy throughout, so no evidence by itself that the trigger "
                    f"dropped; last failure: {last_err})")
            return EXIT_DEADLINE, (f"DEADLINE {where} (probe healthy throughout; "
                                   f"trigger likely dropped)")
        sleep(min(cfg["interval"], remaining))


# ---------------------------------------------------------------- control

OLD = "0123456789abcdef0123456789abcdef01234567"
FIXTURE_HEAD = "fedcba9876543210fedcba9876543210fedcba98"  # the fixtures' head when --head did not resolve


def fixture_bodies(words, head, repo=None):
    """Real-shaped reviewer bodies (shapes measured on #869 and #295, and the overlay's `## reviewer` notes)."""
    short = head[:10]
    repo = repo or words["repo"]
    return {
        "dry": ("<!-- codex-review-receipt:x -->\n\nCodex Review: Didn't find any major issues. "
                f"More of your lovely PRs please.\n\n**Reviewed commit:** `{short}`\n\n"
                "<details> <summary>ℹ️ About Codex in GitHub</summary>\n<br/>\n\n"
                'Comment "@codex review".\n</details>'),
        "review_finding": (f"### 💡 Codex Review\n\nhttps://github.com/{repo}/blob/"
                           f"{head}/crates/x/src/lib.rs#L10-L12\n"
                           "![P1 Badge](https://img.shields.io/badge/P1-orange?style=flat) **Fix it**\n\n"
                           f"Reviewed commit: `{short}`"),
        "comment_finding": (f"## Review finding\n\nhttps://github.com/{repo}/blob/{head}/a.rs#L3\n"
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
    lists], "reviews": [...], "comments": [...], "commits": [...] (optional, default the head
    alone)}, or {"fail": (rc, stdout)} to make the poll's first call return (rc, stdout). A poll
    starts at a head read that does not follow the issue-comments read. Threads are served two per
    GraphQL page and REST lists two per page, so pagination is exercised.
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
            key = next(k for k in ("reviews", "comments", "commits") if args[3].endswith("/" + k))
            st["last"] = key
            if key == "commits":
                xs = s.get("commits", [{"sha": s["head"],
                                        "commit": {"committer": {"date": "2026-01-01T00:00:00Z"}}}])
            else:
                xs = s.get(key, [])
            pages = [xs[i:i + 2] for i in range(0, len(xs), 2)] or [[]]
            return 0, json.dumps(pages), ""
        return 1, "", f"unexpected gh call {args[:3]}"

    return gh


def fake_clock(start):
    st = {"t": start}

    def now():
        return st["t"]

    def sleep(s):
        st["t"] = st["t"] + dt.timedelta(seconds=s)

    return now, sleep


def _sharing_prefix(head):
    """A different full sha with the same first 8 digits."""
    return head[:8] + "".join("1" if ch == "0" else "0" for ch in head[8:])


def control(cfg, gh, resolve_error=None):
    results, ok = [], True
    trig = cfg["trigger"]
    # (a) the live fetch, through the same calls and checks the watch makes
    if resolve_error:
        results.append(f"live-fetch FAILED: {resolve_error}")
        ok = False
        cfg = dict(cfg, head=FIXTURE_HEAD, head_committed_at=trig - dt.timedelta(days=1))
    else:
        try:
            snap = fetch_snapshot(gh, cfg["repo"], cfg["pr"])
            live_ok = snap["head"] == cfg["head"] and snap["head_after"] == cfg["head"]
            code, _ = classify(snap, cfg)  # the record checks and timestamps the watch applies
            results.append(f"live-fetch {'ok' if live_ok else 'HEAD-MOVED'} (threads={snap['threads']} "
                           f"reviews={len(snap['reviews'])} comments={len(snap['comments'])} "
                           f"head={snap['head'][:10]} classify={'nothing-yet' if code is None else code})")
            ok &= live_ok
        except FetchError as e:
            results.append(f"live-fetch FAILED: {e}")
            ok = False
    # (b) the same loop with a broken fetch: must be the fetch-failure exit, never the deadline
    repo, pr, head = cfg["repo"], cfg["pr"], cfg["head"]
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
    fx = fixture_bodies(cfg["words"], head, repo)
    bot = cfg["words"]["bot_login"]
    before, after = _iso(trig - dt.timedelta(minutes=5)), _iso(trig + dt.timedelta(minutes=3))
    cases = {
        "current-head-dry": ([{"head": head, "comments": [
            {"user": {"login": bot}, "created_at": after, "body": fx["dry"]}]}], EXIT_WAKE),
        "previous-round-dry": ([{"head": head, "comments": [
            {"user": {"login": bot}, "created_at": before, "body": fx["dry"]}]}], EXIT_DEADLINE),
        "late-old-head-review": ([{"head": head, "reviews": [
            {"user": {"login": bot}, "state": "COMMENTED", "submitted_at": after, "commit_id": OLD,
             "body": fixture_bodies(cfg["words"], OLD, repo)["review_finding"]}]}], EXIT_DEADLINE),
        "moved-to-shared-prefix": ([{"head": head}, {"head": _sharing_prefix(head)}], EXIT_HEAD_MOVED),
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

def _seconds(value, what, allow_zero=False):
    if value is None:
        return None
    if not math.isfinite(value) or value < 0 or (value == 0 and not allow_zero):
        raise UsageError(f"{what} [{value}] must be finite and {'not negative' if allow_zero else 'positive'}")
    return value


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
    deadline_minutes = _seconds(a.deadline_minutes, "--deadline-minutes")
    cfg = {
        "pr": a.pr, "head": head, "trigger": trigger, "repo": repo, "words": words,
        "deadline_seconds": deadline_minutes * 60 if deadline_minutes is not None
        else words["deadline_seconds"],
        "interval": _seconds(a.interval, "--interval") or words["poll_seconds"],
        "fetch_retries": a.fetch_retries,
        "retry_delay": _seconds(a.retry_delay, "--retry-delay", allow_zero=True),
    }
    return cfg, a


def main(argv=None, gh=None, sleep=time.sleep):
    try:
        cfg, a = build_config(sys.argv[1:] if argv is None else argv)
    except UsageError as e:
        print(f"USAGE {e}")
        return EXIT_USAGE
    gh = gh or Gh(a.gh)
    attempts = 1 if a.control else cfg["fetch_retries"]
    resolve_error = None
    for i in range(attempts):
        try:
            cfg["head"], cfg["head_committed_at"] = resolve_head(gh, cfg["repo"], cfg["pr"], cfg["head"])
            resolve_error = None
            break
        except UsageError as e:
            print(f"USAGE {e}")
            return EXIT_USAGE
        except FetchError as e:
            resolve_error = f"resolving --head: {e}"
            if i + 1 < attempts:
                sleep(cfg["retry_delay"])
    if a.control:
        code, line = control(cfg, gh, resolve_error=resolve_error)
    elif resolve_error:
        code, line = EXIT_FETCH_FAILED, (f"FETCH-FAILED pr={cfg['pr']} after {attempts} attempts "
                                         f"(not a quiet round): {resolve_error}")
    else:
        log = (lambda m: print(m, file=sys.stderr, flush=True)) if a.verbose else None
        code, line = watch(cfg, gh, log=log)
    print(line, flush=True)
    return code


if __name__ == "__main__":
    sys.exit(main())
