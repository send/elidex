#!/usr/bin/env python3
"""Wake the caller when the external reviewer may have answered one trigger (`/drive` §5, PM 697 / PM 1463).

The watch only wakes. It makes no judgment about what it saw: not which trigger an item answers,
not whether a round is dry, has findings, failed or hit a quota, and not whether a trigger
dropped. On every exit the caller returns to the review skill in use on that PR
(`/external-review` or `/external-converge`), whose Step 1 re-reads every channel and decides.

USAGE
  python3 .claude/tools/review_watch.py --pr N --head SHA --trigger ISO [options]
  python3 .claude/tools/review_watch.py --control --pr N --head SHA --trigger ISO [options]

  Arguments are named, never positional: a swapped positional pair once made a watch compare the
  head against a timestamp and report a silent window that never was (#515 R13).

  --pr N                 the PR number
  --head SHA             the PR head the trigger asked about: the full 40-hex `headRefOid`, exactly as
                         `gh pr view N --json headRefOid` prints it (lower case). Anything else is a
                         usage error; every comparison is exact equality
  --trigger ISO          when the trigger comment was posted, ISO 8601 with a timezone (`Z` or an
                         offset); a timestamp without one, or more than 5 minutes ahead of now, is
                         refused
  --after ISO            only items strictly after this time wake; default: --trigger; earlier than
                         --trigger is a usage error. Re-arm with the same --trigger and `--after
                         <last_at>` of the previous WAKE when its Step 1 read finds the review still
                         running, so the items already seen do not wake it again. The deadline stays
                         counted from --trigger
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

WHEN IT WAKES
  (i)   any item by the reviewer bot created strictly after --after (default --trigger), on any of the three channels
        of `/external-review` Step 1: an inline review comment (GraphQL `reviewThreads`, every page),
        a formal review (`pulls/N/reviews`, by `submitted_at`; a pending review has none yet) or an
        issue comment (`issues/N/comments`). What the item says is never read, with one exception: an
        issue comment whose body matches the overlay's `status_comment_match` (Codex's status table,
        created on the push and edited in place, never into a verdict) is not an answer and is skipped;
  (ii)  the PR head (`pulls/N`, read before and after the channels) differs from --head;
  (iii) the deadline;
  (iv)  --fetch-retries consecutive failed polls.
  From the overlay it reads `## reviewer` `bot_login` and `status_comment_match` (the first backticked span after
  `- `<key>`: `), `## repo`, `## wakeup_poll` and `## wakeup_surface_threshold`, never copies of
  them. A missing value is a usage error.

  A poll fails when a gh call exits non-zero (a rate-limited API read included), when its output is
  not the expected shape, or when GraphQL returns `errors`. The expected shape: every key the watch
  reads is present with its type (null only where the API allows it: a deleted author, a pending
  review's `submitted_at`, the last page's `endCursor`); an empty object stands for nothing; every
  timestamp is ISO 8601; every page carries `totalCount` equal to the first page's, the cursor
  advances, the fetched count equals the total and every thread holds all its comments; a REST
  list has at least one page (an empty list is `[[]]`); the head is a full lower-case hex sha. A
  failed poll is never read as "nothing yet": it is retried after --retry-delay.

EXIT STATUS (the single statement of the exit codes)
  0  WAKE          a bot item created after --after, with the head unchanged; the line carries the
                   count per channel and the earliest and latest `created_at`, nothing else
  1  (crash)       an unexpected exception; never a verdict
  2  USAGE         bad arguments, or the overlay is unreadable or lacks a value
  3  HEAD-MOVED    the PR head is not --head
  6  FETCH-FAILED  --fetch-retries consecutive polls failed; the channels were not observed
  7  DEADLINE      the deadline passed with no bot item after the trigger and the head unchanged; the
                   line carries the number of healthy polls
  8  CONTROL-FAILED  (--control only) a control did not give its expected result
  Within one poll the precedence is: head moved, then wake.
  Exits 0 and 2-8 print exactly one line on stdout (line breaks inside any echoed value are escaped; with --verbose, the per-poll log goes to
  stderr). The exceptions: exit 1 prints a Python traceback on stderr and no status line, and
  --help prints the multi-line usage and exits 0.

--control (run it, with the arming arguments, before arming)
  Exercises the same fetch and the same loop the watch runs (memory
  feedback_a-monitor-needs-a-negative-control): (a) one live fetch with the given arguments must
  succeed, pass the same shape checks the watch applies and show the head at --head; (b) the same
  loop with gh made to fail, made to print malformed JSON and made to drop `totalCount` must end
  with the fetch-failure exit each time, never the deadline; (c) fixtures with the overlay's
  `bot_login`, on their own fixed timing: a bot item after the trigger must wake, items only before
  it, and a post-trigger status comment alone (a real widget body), must keep polling to the deadline, a receipt quoting the widget tag
  after its own opening must wake, and a moved head must be HEAD-MOVED. Prints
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
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_OVERLAY = os.path.join(HERE, "..", "skills", "external-converge", "project.md")

EXIT_WAKE = 0
EXIT_USAGE = 2
EXIT_HEAD_MOVED = 3
EXIT_FETCH_FAILED = 6
EXIT_DEADLINE = 7
EXIT_CONTROL_FAILED = 8

FULL_SHA_RE = re.compile(r"[0-9a-f]{40}")
# The one timestamp shape read anywhere (CLI flags and GitHub's fields). Checked before
# `fromisoformat`, which accepts more than this: Python 3.15 takes "10:00:00\n+00:00".
ISO_TIME_RE = re.compile(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})?",
                         re.ASCII)

# Codex's status table as GitHub serves it (#869 issue comment 7389262383, read 2026-12-05): the
# --control fixture for the overlay's `status_comment_match`, which must match it as served.
STATUS_WIDGET_SAMPLE = (
    "<!-- codex-pull-request-review-summary -->\n"
    "<!-- codex-review-state:v1 {\"code_review\":{\"commit_sha\":\"ea01f358c0849e82fdf678ca89b394329547f517\",\"has_any_findings\":false,\"has_unresolved_findings\":false,\"status\":\"completed\"},\"security_review\":{\"commit_sha\":null,\"has_any_findings\":null,\"has_unresolved_findings\":null,\"status\":null}} -->\n"
    "\n"
    "<details>\n"
    "<summary><strong>Codex Review Summary</strong>: ✅ Completed</summary>\n"
    "\n"
    "This comment shows the latest Codex review activity on this pull request.\n"
    "\n"
    "| Review | Status | Commit | Review trigger |\n"
    "| --- | --- | --- | --- |\n"
    "| 📝 **Code Review** | ✅ **Completed** <relative-time datetime=\"2026-12-03T19:12:02.190650Z\">2026-12-03T19:12:02.190650Z</relative-time> | `ea01f35` | Manual request |\n"
    "\n"
    "\n"
    "\n"
    "<details> <summary>ℹ️ About Codex in GitHub</summary>\n"
    "<br/>\n"
    "\n"
    "[Your team has set up Codex to review pull requests in this repo](https://chatgpt.com/codex/cloud/settings/general). Reviews are triggered when you\n"
    "- Open a pull request for review\n"
    "- Mark a draft as ready\n"
    "- Comment \"@codex review\" or \"@codex security review\".\n"
    "\n"
    "Codex reacts with 👀 while any review is running, comments if it has suggestions, and reacts with 👍 once all reviews finish with no findings.\n"
    "\n"
    "</details>\n"
    "\n"
    "</details>"
)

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
            nodes { createdAt author { login } }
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
    out, inside, seen = [], False, False
    for line in text.splitlines():
        if line.startswith("## "):
            if inside:
                break
            inside = line.strip() == "## " + heading
            seen = seen or inside
            continue
        if inside:
            out.append(line)
    if not seen:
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
    bot = None
    for line in _section(text, "reviewer"):
        m = re.match(r"^- `bot_login`: `([^`]+)`", line)
        if m:
            bot = m.group(1)
            break
    if not bot:
        raise UsageError(f"overlay {path} '## reviewer' lacks bot_login")
    status = None
    for line in _section(text, "reviewer"):
        m = re.match(r"^- `status_comment_match`: `([^`]+)`", line)
        if m:
            status = m.group(1)
            break
    if not status:
        raise UsageError(f"overlay {path} '## reviewer' lacks status_comment_match")
    try:
        re.compile(status)
    except re.error as e:
        raise UsageError(f"overlay status_comment_match [{status}] is not a regex: {e}")
    return {
        "bot_login": bot,
        "status_comment_match": status,
        "repo": _first_code_span(_section(text, "repo"), "repo"),
        "poll_seconds": _duration_seconds(
            _first_code_span(_section(text, "wakeup_poll"), "wakeup_poll"), "wakeup_poll"),
        "deadline_seconds": _duration_seconds(
            _first_code_span(_section(text, "wakeup_surface_threshold"), "wakeup_surface_threshold"),
            "wakeup_surface_threshold"),
    }


# ---------------------------------------------------------------- time

def parse_time(value, what):
    if not isinstance(value, str) or not value:
        raise ValueError(f"{what}: no timestamp")
    if not ISO_TIME_RE.fullmatch(value):
        raise ValueError(f"{what}: {value!r} is not an ISO 8601 time (YYYY-MM-DDTHH:MM:SS and Z or +HH:MM)")
    try:
        t = dt.datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError:
        raise ValueError(f"{what}: {value!r} is not an ISO 8601 time")
    if t.tzinfo is None:
        raise ValueError(f"{what}: {value!r} has no timezone")
    try:
        return t.astimezone(dt.timezone.utc)
    except (OverflowError, ValueError):
        raise ValueError(f"{what}: {value!r} is not representable in UTC")


def utcnow():
    return dt.datetime.now(dt.timezone.utc)


def _iso(t):
    """Whole seconds as before; a non-zero fraction is kept, so a printed time parses back to the same instant."""
    out = t.strftime("%Y-%m-%dT%H:%M:%S")
    if t.microsecond:
        out += f".{t.microsecond:06d}".rstrip("0")
    return out + "Z"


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


NULL = type(None)


def _field(record, key, types, what):
    """record[key], present and of `types` (bool is never an int; NULL only where the API allows it)."""
    if not isinstance(record, dict) or key not in record:
        raise FetchError(f"{what}: a record without `{key}`")
    value = record[key]
    types = types if isinstance(types, tuple) else (types,)
    if not isinstance(value, types) or isinstance(value, bool) and bool not in types:
        raise FetchError(f"{what}: `{key}` is {type(value).__name__}")
    return value


def _login(record, key, what):
    """The author's login; "" for a null (deleted) author. An empty or partial object is a failure."""
    author = _field(record, key, (dict, NULL), what)
    return "" if author is None else _field(author, "login", str, what)


def _time(value, what):
    try:
        return parse_time(value, what)
    except ValueError as e:
        raise FetchError(str(e))


def fetch_head(gh, repo, pr):
    data = _call_json(gh, ["api", f"repos/{repo}/pulls/{pr}"], "pull")
    sha = _field(_field(data, "head", dict, "pull"), "sha", str, "pull")
    if not FULL_SHA_RE.fullmatch(sha):
        raise FetchError(f"pull: head sha [{sha}] is not 40 lower-case hex")
    return sha


def fetch_inline(gh, repo, pr):
    """Every inline review comment, as (login, created_at); the thread count."""
    owner, name = repo.split("/", 1)
    out, after, page, total, fetched, cursors = [], None, 1, None, 0, set()
    while True:
        w = f"reviewThreads page {page}"
        args = ["api", "graphql", "-f", "query=" + THREADS_QUERY,
                "-F", f"owner={owner}", "-F", f"name={name}", "-F", f"pr={pr}"]
        if after is not None:
            args += ["-f", f"after={after}"]
        data = _call_json(gh, args, w)
        if isinstance(data, dict) and "errors" in data:  # present, whatever its value
            raise FetchError(f"{w}: GraphQL errors {json.dumps(data['errors'])[:200]}")
        rt = _field(data, "data", dict, w)
        for key in ("repository", "pullRequest", "reviewThreads"):
            rt = _field(rt, key, dict, w)
        tc = _field(rt, "totalCount", int, w)
        nodes = _field(rt, "nodes", list, w)
        info = _field(rt, "pageInfo", dict, w)
        has_next = _field(info, "hasNextPage", bool, w)
        cursor = _field(info, "endCursor", (str, NULL), w)
        if total is None:
            total = tc
        elif tc != total:
            raise FetchError(f"{w}: totalCount={tc}, page 1 said {total} "
                             "(the connection changed while it was read)")
        for th in nodes:
            cs = _field(th, "comments", dict, w)
            ctc = _field(cs, "totalCount", int, w)
            cnodes = _field(cs, "nodes", list, w)
            if len(cnodes) != ctc:
                raise FetchError(f"{w}: a thread holds {ctc} comments, {len(cnodes)} fetched")
            for c in cnodes:
                out.append((_login(c, "author", w), _field(c, "createdAt", str, w)))
        fetched += len(nodes)
        if not has_next:
            break
        if not cursor:
            raise FetchError(f"{w}: hasNextPage without endCursor")
        if cursor in cursors:
            raise FetchError(f"{w}: endCursor repeats an earlier page's (the cursor does not advance)")
        cursors.add(cursor)
        after, page = cursor, page + 1
    if fetched != total:
        raise FetchError(f"reviewThreads: totalCount={total} fetched={fetched}")
    return out, total


def fetch_rest_list(gh, path, what):
    pages = _call_json(gh, ["api", "--paginate", "--slurp", path], what)
    if not isinstance(pages, list) or not pages or not all(isinstance(p, list) for p in pages):
        raise FetchError(f"{what}: expected a non-empty list of pages (an empty list is [[]])")
    return [x for p in pages for x in p]


def fetch_reviews(gh, repo, pr):
    """Every submitted review, as (login, submitted_at); a pending review has no submission yet."""
    out = []
    for r in fetch_rest_list(gh, f"repos/{repo}/pulls/{pr}/reviews", "reviews"):
        login = _login(r, "user", "review")
        state = _field(r, "state", str, "review")
        at = _field(r, "submitted_at", (str, NULL), "review")
        if at is None:
            if state != "PENDING":
                raise FetchError(f"review: state {state} without submitted_at")
            continue
        out.append((login, at))
    return out


def fetch_comments(gh, repo, pr):
    return [(_login(c, "user", "issue comment"), _field(c, "created_at", str, "issue comment"),
             _field(c, "body", str, "issue comment"))
            for c in fetch_rest_list(gh, f"repos/{repo}/issues/{pr}/comments", "issue-comments")]


def fetch_snapshot(gh, repo, pr):
    head = fetch_head(gh, repo, pr)
    inline, threads = fetch_inline(gh, repo, pr)
    reviews = fetch_reviews(gh, repo, pr)
    comments = fetch_comments(gh, repo, pr)
    head_after = fetch_head(gh, repo, pr)
    return {"head": head, "head_after": head_after, "threads": threads,
            "inline": inline, "review": reviews, "comment": comments}


# ---------------------------------------------------------------- decide

CHANNELS = ("inline", "review", "comment")


def _strip_bot(login):
    return re.sub(r"\[bot\]$", "", login)


def classify(snap, cfg):
    """Return (exit_code or None, detail). None = nothing yet, keep polling."""
    watched = cfg["head"]
    # every consumed timestamp is checked, the bot's or not, before anything is decided
    times = {k: [(login, _time(at, k), *rest) for login, at, *rest in snap[k]] for k in CHANNELS}
    for h in (snap["head"], snap["head_after"]):
        if h != watched:
            return EXIT_HEAD_MOVED, f"HEAD-MOVED pr={cfg['pr']} watched={watched} now={h}"
    bot = _strip_bot(cfg["words"]["bot_login"])
    status_re = re.compile(cfg["words"]["status_comment_match"])
    new = {k: [] for k in CHANNELS}
    for k in CHANNELS:
        for login, t, *rest in times[k]:
            if _strip_bot(login) != bot or t <= cfg["after"]:
                continue
            if rest and status_re.search(rest[0]):
                continue  # the status table, created on the push and edited in place: not an answer
            new[k].append(t)
    if any(new.values()):
        every = [t for ts in new.values() for t in ts]
        return EXIT_WAKE, (f"WAKE pr={cfg['pr']} head={watched} items={sum(map(len, new.values()))} "
                           + " ".join(f"{k}={len(new[k])}" for k in CHANNELS)
                           + f" first_at={_iso(min(every))} last_at={_iso(max(every))}")
    return None, "nothing yet"


# ---------------------------------------------------------------- loop

def watch(cfg, gh, now=utcnow, sleep=time.sleep, log=None):
    """Run the poll loop. Returns (exit_code, line)."""
    deadline = cfg["trigger"] + dt.timedelta(seconds=cfg["deadline_seconds"])
    healthy, failures = 0, 0
    while True:
        try:
            snap = fetch_snapshot(gh, cfg["repo"], cfg["pr"])
            code, line = classify(snap, cfg)
        except FetchError as e:
            failures += 1
            if log:
                log(f"poll failed ({failures}/{cfg['fetch_retries']}): {e}")
            if failures >= cfg["fetch_retries"]:
                return EXIT_FETCH_FAILED, (f"FETCH-FAILED pr={cfg['pr']} after {failures} attempts "
                                           f"(not a quiet round): {e}")
            sleep(cfg["retry_delay"])
            continue
        failures = 0
        healthy += 1
        if log:
            log(f"poll {healthy} ok: threads={snap['threads']} reviews={len(snap['review'])} "
                f"comments={len(snap['comment'])}: {line}")
        if code is not None:
            return code, line
        remaining = (deadline - now()).total_seconds()
        if remaining <= 0:
            return EXIT_DEADLINE, (f"DEADLINE pr={cfg['pr']} head={cfg['head']} "
                                   f"deadline={_iso(deadline)} healthy_polls={healthy}")
        sleep(min(cfg["interval"], remaining))


# ---------------------------------------------------------------- control

def scripted_gh(states, repo, pr):
    """A gh stand-in serving `states[i]` on the i-th poll (the last one repeats).

    Each state: {"head": sha, "head_after": sha (optional, default head), "inline": [thread comment
    lists], "reviews": [...], "comments": [...]}, or {"fail": (rc, stdout)} to make every call of
    the poll return (rc, stdout). A poll starts at a head read that does not follow the
    issue-comments read. Threads are served two per GraphQL page and REST lists two per page, so
    pagination is exercised.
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
            key = next(k for k in ("reviews", "comments") if args[3].endswith("/" + k))
            st["last"] = key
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


def _other_head(head):
    """A different full sha with the same first 8 digits."""
    return head[:8] + "".join("1" if ch == "0" else "0" for ch in head[8:])


CONTROL_TRIGGER = dt.datetime(2026, 1, 1, tzinfo=dt.timezone.utc)


def control(cfg, gh):
    results, ok = [], True
    repo, pr, head, trig = cfg["repo"], cfg["pr"], cfg["head"], cfg["trigger"]
    # (a) the live fetch, through the same calls and checks the watch makes
    try:
        snap = fetch_snapshot(gh, repo, pr)
        live_ok = snap["head"] == head and snap["head_after"] == head
        code, _ = classify(snap, cfg)  # the timestamp checks the watch applies
        results.append(f"live-fetch {'ok' if live_ok else 'HEAD-MOVED'} (threads={snap['threads']} "
                       f"reviews={len(snap['review'])} comments={len(snap['comment'])} "
                       f"head={snap['head']} now={'nothing-yet' if code is None else code})")
        ok &= live_ok
    except FetchError as e:
        results.append(f"live-fetch FAILED: {e}")
        ok = False
    # (b) and (c) run on their own fixed timing, independent of the operator's deadline
    # own fixed trigger: arithmetic on the operator's --trigger can leave the representable range
    ft = CONTROL_TRIGGER
    fixed = dict(cfg, deadline_seconds=600, interval=60, retry_delay=1, trigger=ft, after=ft)
    later = ft + dt.timedelta(seconds=fixed["deadline_seconds"] + 60)
    # (b) the same loop with a broken fetch: must be the fetch-failure exit, never the deadline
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
        code, _ = watch(fixed, g, now=now, sleep=sleep)
        good = code == EXIT_FETCH_FAILED
        ok &= good
        results.append(f"broken-fetch[{name}]={code}{'' if good else ' (expected 6)'}")
    # (c) fixtures with the overlay's bot_login
    bot = cfg["words"]["bot_login"]
    before, after = _iso(ft - dt.timedelta(minutes=5)), _iso(ft + dt.timedelta(minutes=3))
    cases = {
        "bot-item-after-trigger": ([{"head": head, "comments": [
            {"user": {"login": bot}, "created_at": after, "body": "x"}]}], EXIT_WAKE),
        "bot-items-before-trigger-only": ([{"head": head, "comments": [
            {"user": {"login": bot}, "created_at": before, "body": "x"}], "reviews": [
            {"user": {"login": bot}, "state": "COMMENTED", "submitted_at": before}]}], EXIT_DEADLINE),
        "status-comment-after-trigger-only": ([{"head": head, "comments": [
            {"user": {"login": bot}, "created_at": after,
             "body": STATUS_WIDGET_SAMPLE}]}], EXIT_DEADLINE),
        "receipt-quoting-the-widget-tag-after-trigger": ([{"head": head, "comments": [
            {"user": {"login": bot}, "created_at": after,
             "body": "<!-- codex-review-receipt:v1 -->\n\n> " + STATUS_WIDGET_SAMPLE.splitlines()[0]}]}],
            EXIT_WAKE),
        "head-moved": ([{"head": head}, {"head": _other_head(head)}], EXIT_HEAD_MOVED),
    }
    for name, (states, want) in cases.items():
        now, sleep = fake_clock(ft + dt.timedelta(minutes=1))
        code, _ = watch(fixed, scripted_gh(states, repo, pr), now=now, sleep=sleep)
        good = code == want
        ok &= good
        results.append(f"fixture[{name}]={code}{'' if good else f' (expected {want})'}")
    head_line = "CONTROL ok" if ok else "CONTROL-FAILED"
    return (EXIT_WAKE if ok else EXIT_CONTROL_FAILED), head_line + ": " + "; ".join(results)


# ---------------------------------------------------------------- main

def _seconds(value, what, allow_zero=False, slept=False):
    if value is None:
        return None
    if not math.isfinite(value) or value < 0 or (value == 0 and not allow_zero):
        raise UsageError(f"{what} [{value}] must be finite and {'not negative' if allow_zero else 'positive'}")
    if slept and value > threading.TIMEOUT_MAX:  # the longest wait the real sleep accepts
        raise UsageError(f"{what} [{value}] is longer than a sleep can wait ({threading.TIMEOUT_MAX})")
    return value


def build_config(argv):
    ap = argparse.ArgumentParser(prog="review_watch.py", add_help=True)
    ap.add_argument("--control", action="store_true")
    ap.add_argument("--pr", type=int, required=True)
    ap.add_argument("--head", required=True)
    ap.add_argument("--trigger", required=True)
    ap.add_argument("--after")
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
    if not FULL_SHA_RE.fullmatch(a.head):
        raise UsageError(f"--head {a.head!r} is not the full 40-hex headRefOid "
                         "(`gh pr view N --json headRefOid`)")
    try:
        trigger = parse_time(a.trigger, "--trigger")
    except ValueError as e:
        raise UsageError(str(e))
    if trigger > utcnow() + dt.timedelta(minutes=5):
        raise UsageError(f"--trigger {a.trigger} is in the future (now {_iso(utcnow())}); "
                         "pass the trigger comment's UTC time")
    after = trigger
    if a.after is not None:
        try:
            after = parse_time(a.after, "--after")
        except ValueError as e:
            raise UsageError(str(e))
        if after < trigger:
            raise UsageError(f"--after {a.after} is earlier than --trigger {a.trigger}")
    repo = a.repo or words["repo"]
    if not re.fullmatch(r"[^/\s]+/[^/\s]+", repo):
        raise UsageError(f"repo {repo!r} is not OWNER/NAME")
    if a.pr <= 0 or a.fetch_retries < 1:
        raise UsageError("--pr must be positive and --fetch-retries at least 1")
    deadline_minutes = _seconds(a.deadline_minutes, "--deadline-minutes")
    cfg = {
        "pr": a.pr, "head": a.head, "trigger": trigger, "after": after, "repo": repo, "words": words,
        "deadline_seconds": deadline_minutes * 60 if deadline_minutes is not None
        else words["deadline_seconds"],
        "interval": _seconds(a.interval, "--interval", slept=True) or words["poll_seconds"],
        "fetch_retries": a.fetch_retries,
        "retry_delay": _seconds(a.retry_delay, "--retry-delay", allow_zero=True, slept=True),
    }
    try:
        trigger + dt.timedelta(seconds=cfg["deadline_seconds"])
    except OverflowError:
        raise UsageError(f"--deadline-minutes [{a.deadline_minutes}] is out of range")
    return cfg, a


_LINE_BREAKS = re.compile("[\n\r\v\f\x1c\x1d\x1e\x85\u2028\u2029]")


def one_line(text):
    """`text` with every line break (any that str.splitlines splits on) escaped: one stdout line for any input."""
    return _LINE_BREAKS.sub(lambda m: m.group().encode("unicode_escape").decode("ascii"), text)


def main(argv=None, gh=None):
    try:
        cfg, a = build_config(sys.argv[1:] if argv is None else argv)
    except UsageError as e:
        print(one_line(f"USAGE {e}"))
        return EXIT_USAGE
    gh = gh or Gh(a.gh)
    if a.control:
        code, line = control(cfg, gh)
    else:
        log = (lambda m: print(m, file=sys.stderr, flush=True)) if a.verbose else None
        code, line = watch(cfg, gh, log=log)
    print(one_line(line), flush=True)
    return code


if __name__ == "__main__":
    sys.exit(main())
