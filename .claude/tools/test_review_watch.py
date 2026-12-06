"""Tests for review_watch.py (runs in the `tools` job). Offline: every gh call is served by a
scripted stand-in with real-shaped API responses, and the clock is fake."""
import copy
import datetime as dt
import importlib.util
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "review_watch.py")


def load(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


rw = load(SCRIPT, "review_watch_under_test")
WORDS = rw.load_overlay(rw.DEFAULT_OVERLAY)  # the tracked overlay, not a copy of its words
BOT = WORDS["bot_login"]
BOT_BARE = BOT[:-len("[bot]")] if BOT.endswith("[bot]") else BOT
REPO = "send/elidex"
PR = 874
HEAD = "f97a540f" + "1" * 32
OTHER = "f97a540f" + "2" * 32  # shares HEAD's first 8 digits
TRIGGER = dt.datetime(2026, 12, 5, 10, 0, 0, tzinfo=dt.timezone.utc)

# The CLI tests run the real argparse and main() in a child process on a fixed UTC clock: the
# "trigger in the future" check compares against utcnow(), and on the host clock it decided some
# cases by the date the suite ran (a 2026-12-05T10:00Z trigger turned red at that hour). The child
# loads the script, replaces utcnow, and calls main() with the arguments; only the one-line
# `if __name__ == "__main__"` block is left to test_head_must_be_the_full_lower_case_head_ref_oid,
# whose cases are refused before any clock is read.
CLI_NOW = "2026-01-02T00:00:00+00:00"
CLI_BOOT = (
    "import sys, datetime, importlib.util as u\n"
    "s = u.spec_from_file_location('review_watch', sys.argv[1]); m = u.module_from_spec(s)\n"
    "s.loader.exec_module(m)\n"
    "now = datetime.datetime.fromisoformat(sys.argv[2])\n"
    "m.utcnow = lambda: now\n"
    "sys.exit(m.main(sys.argv[3:]))\n")


def run_cli(*args, fixed_clock=True):
    """(exit code, stdout lines) of the CLI on CLI_NOW; fixed_clock=False runs the file itself on the host clock.

    The child ignores the parent's Python settings (-I: no PYTHON* variables, no user site) and runs
    in UTF-8 mode (-X utf8), and its pipes are decoded as UTF-8: an inherited PYTHONIOENCODING
    would otherwise change the bytes the child writes but not how they are read here."""
    py = [sys.executable, "-I", "-X", "utf8"]
    cmd = [*py, "-c", CLI_BOOT, SCRIPT, CLI_NOW, *args] if fixed_clock else [*py, SCRIPT, *args]
    p = subprocess.run(cmd, capture_output=True, encoding="utf-8", timeout=60)
    return p.returncode, p.stdout.strip().splitlines()


def at(minutes):
    return rw._iso(TRIGGER + dt.timedelta(minutes=minutes))


def comment(minutes, body="x", user=BOT):
    return {"user": {"login": user}, "created_at": at(minutes), "body": body}


def review(minutes, user=BOT, state="COMMENTED"):
    return {"user": {"login": user}, "submitted_at": at(minutes), "commit_id": HEAD,
            "body": "x", "state": state}


def inline(minutes, login=BOT_BARE):
    return {"createdAt": at(minutes), "author": {"login": login}}


def noise(n=3):
    """Earlier activity by people, so every list spans several pages."""
    return [comment(-60 - i, "looks fine to me", user="someone") for i in range(n)]


def cfg(**kw):
    c = {"pr": PR, "head": HEAD, "trigger": TRIGGER, "after": TRIGGER, "repo": REPO, "words": WORDS,
         "deadline_seconds": WORDS["deadline_seconds"], "interval": WORDS["poll_seconds"],
         "fetch_retries": 3, "retry_delay": 30}
    c.update(kw)
    return c


def run(states, start_minutes=1, gh=None, **kw):
    now, sleep = rw.fake_clock(TRIGGER + dt.timedelta(minutes=start_minutes))
    g = gh or rw.scripted_gh(states, REPO, PR)
    code, line = rw.watch(cfg(**kw), g, now=now, sleep=sleep)
    return code, line, now()


def state(**kw):
    s = {"head": HEAD, "inline": [], "reviews": [], "comments": noise()}
    s.update(kw)
    return s


def overlay_value(key):
    """A `## reviewer` value as the global Step 1 reads it (the first backticked span)."""
    with open(rw.DEFAULT_OVERLAY, encoding="utf-8") as f:
        m = re.search(rf"^- `{key}`: `([^`]+)`", f.read(), re.M)
    return m.group(1)


class OverlayWords(unittest.TestCase):
    def test_tracked_overlay_carries_what_the_watch_reads(self):
        self.assertEqual(set(WORDS), {"bot_login", "status_comment_match", "repo", "poll_seconds", "deadline_seconds"})
        self.assertEqual(WORDS["repo"], "send/elidex")
        self.assertEqual(WORDS["deadline_seconds"], 45 * 60)
        self.assertEqual(WORDS["poll_seconds"], 300)

    def test_missing_bot_login_is_a_usage_error(self):
        with open(rw.DEFAULT_OVERLAY, encoding="utf-8") as f:
            text = f.read()
        cut = "\n".join(l for l in text.splitlines() if not l.startswith("- `bot_login`"))
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "project.md")
            with open(p, "w", encoding="utf-8") as f:
                f.write(cut)
            with self.assertRaises(rw.UsageError) as e:
                rw.load_overlay(p)
            self.assertIn("bot_login", str(e.exception))

    def test_missing_status_comment_match_is_a_usage_error(self):
        with open(rw.DEFAULT_OVERLAY, encoding="utf-8") as f:
            text = f.read()
        cut = "\n".join(l for l in text.splitlines() if not l.startswith("- `status_comment_match`"))
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "project.md")
            with open(p, "w", encoding="utf-8") as f:
                f.write(cut)
            with self.assertRaises(rw.UsageError) as e:
                rw.load_overlay(p)
            self.assertIn("status_comment_match", str(e.exception))


class Wakes(unittest.TestCase):
    """Any bot item created after the trigger wakes; what it says is never read."""

    def test_issue_comment(self):
        code, line, _ = run([state(comments=noise() + [comment(3)])])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertIn("items=1 inline=0 review=0 comment=1", line)
        self.assertIn(f"first_at={at(3)}", line)

    def test_review(self):
        code, line, _ = run([state(reviews=[review(5)])])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertIn("review=1", line)

    def test_inline_bare_graphql_login(self):
        threads = [[inline(-40)], [inline(-35)], [inline(2), inline(4)]]
        code, line, _ = run([state(inline=threads)])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertIn("items=2 inline=2", line)
        self.assertIn(f"first_at={at(2)}", line)

    def test_any_body_wakes(self):
        # error, quota or an unattributed comment (the status table is skipped, StatusComment): Step 1 decides, not the watch
        for body in ("Codex Review: Something went wrong.", "You have reached your Codex usage limits",
                     "Codex is thinking about it."):
            with self.subTest(body=body):
                code, line, _ = run([state(comments=[comment(3, body)])])
                self.assertEqual(code, rw.EXIT_WAKE, line)

    def test_line_reports_counts_and_earliest_only(self):
        code, line, _ = run([state(inline=[[inline(7)]], reviews=[review(6)],
                                   comments=[comment(5), comment(9)])])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertEqual(line, f"WAKE pr={PR} head={HEAD} items=4 inline=1 review=1 comment=2 "
                               f"first_at={at(5)} last_at={at(9)}")

    def test_wakes_on_a_later_poll(self):
        states = [state(), state(), state(comments=noise() + [comment(12)])]
        code, line, t = run(states)
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertGreater(t, TRIGGER + dt.timedelta(minutes=10))


# The two Codex status-table comments exactly as GitHub serves them now, after all their edits
# (read 2026-12-05: #869 comment 7389262383, created 19:10:27Z, updated 19:12:03Z; #876 comment
# 7421048525, created 2026-12-04T18:52:45Z, updated 18:54:17Z). Each was created on the push and
# edited in place to "Completed"; the verdict arrived as a separate comment (7389303672 at
# 19:12:00Z; 7421085655 at 18:54:15Z).
STATUS_869 = (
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

STATUS_876 = (
    "<!-- codex-pull-request-review-summary -->\n"
    "<!-- codex-review-state:v1 {\"code_review\":{\"commit_sha\":\"aa3eb224a3aa2e4bbe9ccf27c07e11784818dede\",\"has_any_findings\":false,\"has_unresolved_findings\":false,\"status\":\"completed\"},\"security_review\":{\"commit_sha\":null,\"has_any_findings\":null,\"has_unresolved_findings\":null,\"status\":null}} -->\n"
    "\n"
    "<details>\n"
    "<summary><strong>Codex Review Summary</strong>: ✅ Completed</summary>\n"
    "\n"
    "This comment shows the latest Codex review activity on this pull request.\n"
    "\n"
    "| Review | Status | Commit | Review trigger |\n"
    "| --- | --- | --- | --- |\n"
    "| 📝 **Code Review** | ✅ **Completed** <relative-time datetime=\"2026-12-04T18:54:16.791784Z\">2026-12-04T18:54:16.791784Z</relative-time> | `aa3eb22` | Manual request |\n"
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


class StatusComment(unittest.TestCase):
    """Wake condition (i) skips the bot's status table (PM 1466) and nothing else."""

    ERR = overlay_value("error_verdict_match")

    def test_the_real_status_bodies_match_the_overlay_word_and_carry_no_verdict(self):
        for body in (STATUS_869, STATUS_876):
            self.assertRegex(body, WORDS["status_comment_match"])
            for text in ("Didn't find any major issues", "shields.io/badge/P", "Something went wrong"):
                self.assertNotIn(text, body)
            self.assertIsNone(re.search(r"/blob/[0-9a-f]+/[^ ]*#L", body))
            self.assertIsNone(re.search(self.ERR, body))

    def test_the_control_fixture_is_the_real_widget_body(self):
        self.assertEqual(rw.STATUS_WIDGET_SAMPLE, STATUS_869)

    def test_the_overlay_word_is_anchored_to_the_opening_tag(self):
        self.assertTrue(WORDS["status_comment_match"].startswith(r"\A"), WORDS["status_comment_match"])

    def test_a_receipt_quoting_the_tag_still_wakes(self):
        quoting = DRY_869 + "\n> <!-- codex-pull-request-review-summary -->\n"
        for body in (quoting, "Note: <!-- codex-pull-request-review-summary -->\n" + STATUS_869):
            with self.subTest(body=body[:40]):
                code, line, _ = run([state(comments=noise() + [comment(1, body)])])
                self.assertEqual(code, rw.EXIT_WAKE, line)

    def test_a_widget_with_error_text_appended_is_still_skipped_because_it_opens_with_the_tag(self):
        # stated, not wished: the rule is the opening tag; what follows it is never read
        body = STATUS_869 + "\n\nCodex Review: Something went wrong."
        code, line, _ = run([state(comments=noise() + [comment(1, body)])])
        self.assertEqual(code, rw.EXIT_DEADLINE, line)

    def test_leading_whitespace_before_the_tag_is_still_the_widget(self):
        code, line, _ = run([state(comments=noise() + [comment(1, "\n  " + STATUS_869)])])
        self.assertEqual(code, rw.EXIT_DEADLINE, line)

    @unittest.skipUnless(shutil.which("jq"), "jq not installed")
    def test_jq_semantics_as_global_step_1_applies_it(self):
        # unanchored `test`: the real widgets match, the real dry receipt and a quoting receipt do not
        for body, want in ((STATUS_869, True), (STATUS_876, True), (DRY_869, False),
                           (DRY_869 + "\n> <!-- codex-pull-request-review-summary -->\n", False)):
            with self.subTest(body=body[:40]):
                p = subprocess.run(["jq", "-n", "--arg", "b", body, "--arg", "re", WORDS["status_comment_match"],
                                    "$b|test($re)"], capture_output=True, text=True, timeout=30)
                self.assertEqual(p.stdout.strip(), "true" if want else "false", p.stderr)

    def test_a_status_comment_after_the_trigger_does_not_wake(self):
        for body in (STATUS_869, STATUS_876):
            with self.subTest(body=body[:60]):
                code, line, _ = run([state(comments=noise() + [comment(1, body)])])
                self.assertEqual(code, rw.EXIT_DEADLINE, line)

    def test_a_separate_verdict_after_the_status_comment_still_wakes(self):
        verdict = ("<!-- codex-review-receipt:v1 -->\n\nCodex Review: Didn't find any major issues. "
                   "More of your lovely PRs please.")
        code, line, _ = run([state(comments=noise() + [comment(1, STATUS_869), comment(2, verdict)])])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertIn("items=1 inline=0 review=0 comment=1", line)
        self.assertIn(f"first_at={at(2)}", line)

    def test_someone_elses_status_looking_comment_is_not_the_bots_either_way(self):
        code, line, _ = run([state(comments=[comment(1, STATUS_869, user="someone")])])
        self.assertEqual(code, rw.EXIT_DEADLINE, line)


class After(unittest.TestCase):
    """--after raises the floor above which an item wakes; the deadline stays on the trigger."""

    def test_default_is_the_trigger(self):
        code, line, _ = run([state(comments=noise() + [comment(3)])])
        self.assertEqual(code, rw.EXIT_WAKE, line)

    def test_items_at_or_before_after_do_not_wake(self):
        code, line, _ = run([state(comments=noise() + [comment(2), comment(3)])], after=TRIGGER + dt.timedelta(minutes=3))
        self.assertEqual(code, rw.EXIT_DEADLINE, line)

    def test_an_item_after_it_wakes_and_last_at_is_the_latest_item(self):
        code, line, _ = run([state(comments=noise() + [comment(2), comment(4), comment(6)])],
                            after=TRIGGER + dt.timedelta(minutes=3))
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertIn(f"comment=2 first_at={at(4)} last_at={at(6)}", line)

    def test_the_deadline_is_counted_from_the_trigger_not_from_after(self):
        _, line, t = run([state()], after=TRIGGER + dt.timedelta(minutes=30))
        self.assertTrue(line.startswith("DEADLINE"), line)
        self.assertIn(f"deadline={at(WORDS['deadline_seconds'] // 60)}", line)

    def test_rearm_with_last_at_does_not_wake_again_on_the_same_items(self):
        s = state(comments=noise() + [comment(2)])
        code, line, _ = run([s])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        last = re.search(r"last_at=(\S+)", line).group(1)
        code, line, _ = run([s], after=rw.parse_time(last, "last_at"))
        self.assertEqual(code, rw.EXIT_DEADLINE, line)

    def test_rearm_with_a_fractional_last_at_does_not_wake_again(self):
        item = {"user": {"login": BOT}, "created_at": "2026-12-05T10:03:00.450Z", "body": "x"}
        s = state(comments=noise() + [item])
        code, line, _ = run([s])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        last = re.search(r"last_at=(\S+)", line).group(1)
        self.assertEqual(last, "2026-12-05T10:03:00.45Z")
        code, line, _ = run([s], after=rw.parse_time(last, "last_at"))
        self.assertEqual(code, rw.EXIT_DEADLINE, line)

    def test_whole_second_output_is_unchanged(self):
        self.assertEqual(rw._iso(TRIGGER), "2026-12-05T10:00:00Z")


class DoesNotWake(unittest.TestCase):
    def test_items_before_the_trigger(self):
        s = state(reviews=[review(-20)], inline=[[inline(-20)]], comments=noise() + [comment(-19)])
        code, line, t = run([s])
        self.assertEqual(code, rw.EXIT_DEADLINE, line)
        self.assertGreaterEqual(t, TRIGGER + dt.timedelta(seconds=WORDS["deadline_seconds"]))

    def test_item_at_the_trigger_second_is_not_after_it(self):
        code, _, _ = run([state(comments=[comment(0)])])
        self.assertEqual(code, rw.EXIT_DEADLINE)

    def test_other_authors(self):
        code, _, _ = run([state(comments=[comment(3, user="someone")],
                                reviews=[review(3, user="someone")],
                                inline=[[inline(3, login="someone")]])])
        self.assertEqual(code, rw.EXIT_DEADLINE)

    def test_deleted_author_is_not_the_bot(self):
        c = dict(comment(3), user=None)
        code, _, _ = run([state(comments=[c])])
        self.assertEqual(code, rw.EXIT_DEADLINE)

    def test_pending_review_is_not_yet_submitted(self):
        r = dict(review(3, state="PENDING"), submitted_at=None)
        code, line, _ = run([state(reviews=[r])], deadline_seconds=600)
        self.assertEqual(code, rw.EXIT_DEADLINE, line)

    def test_deadline_reports_healthy_polls(self):
        code, line, t = run([state()])
        self.assertEqual(code, rw.EXIT_DEADLINE)
        self.assertRegex(line, r"healthy_polls=[1-9]\d*$")
        self.assertNotIn("dropped", line)


class HeadMoved(unittest.TestCase):
    def test_head_moved(self):
        code, line, _ = run([state(), state(head=OTHER)])
        self.assertEqual(code, rw.EXIT_HEAD_MOVED, line)

    def test_head_moved_during_the_poll_beats_a_wake(self):
        code, line, _ = run([state(head_after=OTHER, comments=[comment(3)])])
        self.assertEqual(code, rw.EXIT_HEAD_MOVED, line)


class FetchFailures(unittest.TestCase):
    """A failed observation is never 'nothing yet', not even after the deadline."""

    def assert_fetch_failed(self, states=None, gh=None):
        code, line, _ = run(states or [], start_minutes=60, gh=gh)
        self.assertEqual(code, rw.EXIT_FETCH_FAILED, line)
        self.assertIn("not a quiet round", line)

    def graphql_patched(self, st, fn):
        base = rw.scripted_gh([st], REPO, PR)

        def gh(args):
            rc, out, err = base(args)
            if args[:2] == ["api", "graphql"]:
                d = json.loads(out)
                fn(d, args)
                out = json.dumps(d)
            return rc, out, err
        return gh

    def test_gh_nonzero(self):
        self.assert_fetch_failed([{"fail": (1, "")}])

    def test_malformed_json(self):
        self.assert_fetch_failed([{"fail": (0, "{not json")}])

    def test_rate_limited_graphql_with_rc_zero(self):
        base = rw.scripted_gh([state()], REPO, PR)

        def gh(args):
            if args[:2] == ["api", "graphql"]:
                return 0, json.dumps({"data": None, "errors": [{"type": "RATE_LIMITED",
                                                                 "message": "API rate limit exceeded"}]}), ""
            return base(args)
        self.assert_fetch_failed(gh=gh)

    def test_graphql_errors_beside_data(self):
        def fn(d, args):
            d["errors"] = [{"type": "RATE_LIMITED", "message": "API rate limit exceeded"}]
        self.assert_fetch_failed(gh=self.graphql_patched(state(), fn))

    def test_graphql_errors_of_any_value(self):
        for value in ({}, False, "", [], 0, None):
            with self.subTest(errors=value):
                def fn(d, args, value=value):
                    d["errors"] = value
                self.assert_fetch_failed(gh=self.graphql_patched(state(), fn))

    def test_invalid_timestamp_is_checked_before_the_head_comparison(self):
        bad = dict(comment(-3, user="someone"), created_at="yesterday")
        self.assert_fetch_failed([state(head=OTHER, comments=[bad])])

    def test_unrepresentable_timestamp_is_a_fetch_failure_not_a_crash(self):
        bad = dict(comment(-3, user="someone"), created_at="0001-01-01T00:00:00+01:00")
        self.assert_fetch_failed([state(comments=[bad])])

    def test_truncated_thread_comments(self):
        def fn(d, args):
            d["data"]["repository"]["pullRequest"]["reviewThreads"]["nodes"][0]["comments"]["totalCount"] = 101
        self.assert_fetch_failed(gh=self.graphql_patched(state(inline=[[inline(-5)]]), fn))

    def test_total_count_disagrees_with_fetched(self):
        def fn(d, args):
            d["data"]["repository"]["pullRequest"]["reviewThreads"]["totalCount"] = 150
        self.assert_fetch_failed(gh=self.graphql_patched(state(inline=[[inline(-5)]]), fn))

    def test_total_shrinks_between_pages(self):
        def fn(d, args):
            if "after=2" in args:
                d["data"]["repository"]["pullRequest"]["reviewThreads"]["totalCount"] = 2
        st = state(inline=[[inline(-9)], [inline(-8)], [inline(2)]])
        self.assert_fetch_failed(gh=self.graphql_patched(st, fn))

    def test_total_grows_on_the_final_page(self):
        def fn(d, args):
            if "after=2" in args:
                d["data"]["repository"]["pullRequest"]["reviewThreads"]["totalCount"] = 4
        st = state(inline=[[inline(-9)], [inline(-8)], [inline(2)]])
        self.assert_fetch_failed(gh=self.graphql_patched(st, fn))

    def test_repeated_cursor(self):
        base = rw.scripted_gh([state(inline=[[inline(-9)], [inline(-8)], [inline(-7)]])], REPO, PR)
        calls = {"n": 0}

        def gh(args):
            if args[:2] == ["api", "graphql"]:
                calls["n"] += 1
                if calls["n"] > 20:
                    raise AssertionError("the GraphQL loop does not advance")
                return base([a for a in args if not a.startswith("after=")])  # always page 1
            return base(args)
        self.assert_fetch_failed(gh=gh)

    def test_rest_list_with_no_pages(self):
        base = rw.scripted_gh([state()], REPO, PR)
        self.assert_fetch_failed(gh=lambda a: (0, "[]", "") if a[:3] == ["api", "--paginate", "--slurp"]
                                 else base(a))

    def test_rest_page_not_a_list(self):
        base = rw.scripted_gh([state()], REPO, PR)
        self.assert_fetch_failed(gh=lambda a: (0, json.dumps({"message": "Bad credentials"}), "")
                                 if a[:3] == ["api", "--paginate", "--slurp"] else base(a))

    def test_malformed_timestamp_of_anyone(self):
        self.assert_fetch_failed([state(comments=[dict(comment(-3, user="someone"), created_at="yesterday")])])

    def test_submitted_review_with_null_submitted_at(self):
        self.assert_fetch_failed([state(reviews=[dict(review(3), submitted_at=None)])])

    def test_one_transient_failure_is_retried(self):
        code, line, _ = run([{"fail": (1, "")}, state(comments=[comment(3)])])
        self.assertEqual(code, rw.EXIT_WAKE, line)

    def test_failure_then_healthy_empty_at_deadline_is_the_deadline(self):
        code, line, _ = run([{"fail": (1, "")}, state()], start_minutes=60)
        self.assertEqual(code, rw.EXIT_DEADLINE, line)


# Each consumed field, three ways: the key missing, the value an empty object, the value of the
# wrong type. (path within the record or response, a wrong-typed value)
PULL_FIELDS = [(("head",), "x"), (("head", "sha"), 1)]
GRAPHQL_FIELDS = [
    (("data",), []),
    (("data", "repository"), "x"),
    (("data", "repository", "pullRequest"), 1),
    (("data", "repository", "pullRequest", "reviewThreads"), []),
    (("data", "repository", "pullRequest", "reviewThreads", "totalCount"), True),
    (("data", "repository", "pullRequest", "reviewThreads", "nodes"), {"a": 1}),
    (("data", "repository", "pullRequest", "reviewThreads", "pageInfo"), "x"),
    (("data", "repository", "pullRequest", "reviewThreads", "pageInfo", "hasNextPage"), "false"),
    (("data", "repository", "pullRequest", "reviewThreads", "pageInfo", "endCursor"), 7),
    (("data", "repository", "pullRequest", "reviewThreads", "nodes", 0, "comments"), "x"),
    (("data", "repository", "pullRequest", "reviewThreads", "nodes", 0, "comments", "totalCount"), "1"),
    (("data", "repository", "pullRequest", "reviewThreads", "nodes", 0, "comments", "nodes"), "x"),
    (("data", "repository", "pullRequest", "reviewThreads", "nodes", 0, "comments", "nodes", 0,
      "createdAt"), 1),
    (("data", "repository", "pullRequest", "reviewThreads", "nodes", 0, "comments", "nodes", 0,
      "author"), "x"),
    (("data", "repository", "pullRequest", "reviewThreads", "nodes", 0, "comments", "nodes", 0,
      "author", "login"), 1),
]
REVIEW_FIELDS = [(("user",), "x"), (("user", "login"), 1), (("state",), 1), (("submitted_at",), 1)]
COMMENT_FIELDS = [(("user",), "x"), (("user", "login"), None), (("created_at",), 1)]


def mutate(obj, path, how, wrong):
    obj = copy.deepcopy(obj)
    parent = obj
    for k in path[:-1]:
        parent = parent[k]
    if how == "missing":
        del parent[path[-1]]
    elif how == "empty-object":
        parent[path[-1]] = {}
    else:
        parent[path[-1]] = wrong
    return obj


class Shapes(unittest.TestCase):
    """Any unexpected input shape is a failed poll (exit 6 after the retries), never healthy-empty."""

    HOWS = ("missing", "empty-object", "wrong-type")

    def assert_fails(self, gh, what):
        code, line, _ = run([], start_minutes=60, gh=gh)
        self.assertEqual(code, rw.EXIT_FETCH_FAILED, f"{what}: {line}")

    def test_pull_fields(self):
        base = rw.scripted_gh([state()], REPO, PR)
        good = {"head": {"sha": HEAD}}
        for path, wrong in PULL_FIELDS:
            for how in self.HOWS:
                with self.subTest(path=path, how=how):
                    bad = json.dumps(mutate(good, path, how, wrong))
                    self.assert_fails(lambda a, bad=bad: (0, bad, "") if a[:2] == ["api", f"repos/{REPO}/pulls/{PR}"]
                                      else base(a), (path, how))

    def test_graphql_fields(self):
        # one thread with one bot comment before the trigger: healthy-empty if the shape were ignored
        base = rw.scripted_gh([state(inline=[[inline(-5)]])], REPO, PR)
        for path, wrong in GRAPHQL_FIELDS:
            for how in self.HOWS:
                with self.subTest(path=path, how=how):
                    def gh(args, path=path, how=how, wrong=wrong):
                        rc, out, err = base(args)
                        if args[:2] == ["api", "graphql"]:
                            out = json.dumps(mutate(json.loads(out), path, how, wrong))
                        return rc, out, err
                    self.assert_fails(gh, (path, how))

    def _rest(self, key, record, fields):
        for path, wrong in fields:
            for how in self.HOWS:
                with self.subTest(channel=key, path=path, how=how):
                    st = state(**{key: [mutate(record, path, how, wrong)]})
                    self.assert_fails(rw.scripted_gh([st], REPO, PR), (key, path, how))

    def test_review_fields(self):
        self._rest("reviews", review(-5), REVIEW_FIELDS)

    def test_comment_fields(self):
        self._rest("comments", comment(-5, user="someone"), COMMENT_FIELDS)

    def test_empty_records(self):
        for key in ("reviews", "comments"):
            with self.subTest(channel=key):
                self.assert_fails(rw.scripted_gh([state(**{key: [{}]})], REPO, PR), key)
        with self.subTest(channel="inline"):
            self.assert_fails(rw.scripted_gh([state(inline=[[{}]])], REPO, PR), "inline")
        with self.subTest(channel="thread"):
            base = rw.scripted_gh([state(inline=[[inline(-5)]])], REPO, PR)

            def gh(args):
                rc, out, err = base(args)
                if args[:2] == ["api", "graphql"]:
                    d = json.loads(out)
                    d["data"]["repository"]["pullRequest"]["reviewThreads"]["nodes"] = [{}]
                    out = json.dumps(d)
                return rc, out, err
            self.assert_fails(gh, "thread")


class Control(unittest.TestCase):
    def test_control_passes_with_a_healthy_fetch(self):
        code, line = rw.control(cfg(), rw.scripted_gh([state()], REPO, PR))
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertTrue(line.startswith("CONTROL ok"), line)
        self.assertEqual(line.count("=6"), 3, line)
        for part in ("fixture[bot-item-after-trigger]=0", "fixture[bot-items-before-trigger-only]=7",
                     "fixture[status-comment-after-trigger-only]=7", "fixture[head-moved]=3",
                     "fixture[receipt-quoting-the-widget-tag-after-trigger]=0"):
            self.assertIn(part, line)

    def test_control_timing_is_independent_of_the_deadline(self):
        for minutes in (1, 4, 10_000):
            with self.subTest(minutes=minutes):
                code, line = rw.control(cfg(deadline_seconds=minutes * 60),
                                        rw.scripted_gh([state()], REPO, PR))
                self.assertEqual(code, rw.EXIT_WAKE, line)

    def test_control_fails_when_live_fetch_fails(self):
        code, line = rw.control(cfg(), rw.scripted_gh([{"fail": (1, "")}], REPO, PR))
        self.assertEqual(code, rw.EXIT_CONTROL_FAILED, line)
        self.assertIn("live-fetch FAILED", line)

    def test_control_fails_when_head_already_moved(self):
        code, line = rw.control(cfg(), rw.scripted_gh([state(head=OTHER)], REPO, PR))
        self.assertEqual(code, rw.EXIT_CONTROL_FAILED, line)

    def test_control_validates_shapes_as_the_watch_does(self):
        bad = dict(comment(-3, user="someone"), user={})
        code, line = rw.control(cfg(), rw.scripted_gh([state(comments=[bad])], REPO, PR))
        self.assertEqual(code, rw.EXIT_CONTROL_FAILED, line)
        self.assertIn("live-fetch FAILED", line)

    def test_control_catches_a_probe_that_swallows_failures(self):
        real = rw.fetch_snapshot

        def swallowing(gh, repo, pr):
            try:
                return real(gh, repo, pr)
            except rw.FetchError:
                return {"head": HEAD, "head_after": HEAD, "threads": 0,
                        "inline": [], "review": [], "comment": []}
        with mock.patch.object(rw, "fetch_snapshot", swallowing):
            code, line = rw.control(cfg(), rw.scripted_gh([state()], REPO, PR))
        self.assertEqual(code, rw.EXIT_CONTROL_FAILED, line)
        self.assertIn("broken-fetch[gh-fails]=7 (expected 6)", line)

    def test_control_end_to_end(self):
        out = io.StringIO()
        # The same fixed clock as the CLI tests: build_config refuses a trigger later than utcnow().
        clock = dt.datetime.fromisoformat(CLI_NOW)
        with redirect_stdout(out), mock.patch.object(rw, "utcnow", lambda: clock):
            code = rw.main(["--control", "--pr", str(PR), "--head", HEAD,
                            "--trigger", "2026-01-01T00:00:00Z"], gh=rw.scripted_gh([state()], REPO, PR))
        self.assertEqual(code, rw.EXIT_WAKE, out.getvalue())
        self.assertTrue(out.getvalue().startswith("CONTROL ok"), out.getvalue())


class Cli(unittest.TestCase):
    # Every CLI run starts from a gh that cannot reach GitHub: a case that slips past its usage
    # check then fails fast as a fetch failure instead of reading a live PR (argparse keeps the
    # last value, so a test that names its own --gh still overrides this).
    OFFLINE = ("--gh", "/nonexistent/gh", "--fetch-retries", "1", "--retry-delay", "0")

    def cli(self, *args, fixed_clock=True):
        return run_cli(*self.OFFLINE, *args, fixed_clock=fixed_clock)

    def test_head_must_be_the_full_lower_case_head_ref_oid(self):
        # The file itself (its __main__ block) on the host clock: the head is refused before any time is read.
        for head in (HEAD[:7], HEAD[:39], HEAD.upper(), HEAD + "0", " " + HEAD, HEAD[:20] + "\n" + HEAD[20:],
                     "2026-12-05T10:00:00Z"):
            with self.subTest(head=head):
                code, out = self.cli("--pr", "874", "--head", head, "--trigger", "2026-12-05T10:00:00Z",
                                     fixed_clock=False)
                self.assertEqual(code, rw.EXIT_USAGE, out)
                self.assertEqual(len(out), 1, out)
                self.assertIn("headRefOid", out[0])

    def test_trigger_without_timezone_is_refused(self):
        code, out = self.cli("--pr", "874", "--head", HEAD, "--trigger", "2026-12-05T10:00:00")
        self.assertEqual((code, len(out)), (rw.EXIT_USAGE, 1), out)
        self.assertIn("--trigger: '2026-12-05T10:00:00' has no timezone", out[0])

    def test_after_before_the_trigger_is_usage(self):
        code, out = self.cli("--pr", "874", "--head", HEAD, "--trigger", "2026-01-01T10:00:00Z",
                             "--after", "2026-01-01T09:59:59Z")
        self.assertEqual((code, len(out)), (rw.EXIT_USAGE, 1), out)
        self.assertIn("--after", out[0])

    def test_after_without_timezone_or_garbage_is_usage(self):
        for after, said in (("2026-12-05T10:00:00", "has no timezone"), ("soon", "is not an ISO 8601 time"),
                            ("0001-01-01T00:00:00+01:00", "is not representable in UTC")):
            with self.subTest(after=after):
                code, out = self.cli("--pr", "874", "--head", HEAD, "--trigger", "2026-01-01T10:00:00Z",
                                     "--after", after)
                self.assertEqual((code, len(out)), (rw.EXIT_USAGE, 1), out)
                self.assertIn(f"--after: {after!r} {said}", out[0])

    def test_after_equal_to_or_after_the_trigger_is_accepted(self):
        for after in ("2026-01-01T00:00:00Z", "2026-01-01T00:00:01Z"):
            with self.subTest(after=after):
                code, out = self.cli("--pr", "874", "--head", HEAD, "--trigger", "2026-01-01T00:00:00Z",
                                     "--after", after, "--gh", "/nonexistent/gh", "--fetch-retries", "1",
                                     "--retry-delay", "0")
                self.assertEqual(code, rw.EXIT_FETCH_FAILED, out)

    def test_every_echoed_value_stays_on_one_line(self):
        # Past dates only: a future trigger is refused for being in the future, which would hide
        # whether the shape check refused it (a 2026-12-05T10:00Z trigger went red at that hour).
        for extra in (("--trigger", "2026-01-01T10:00:00\nZ"), ("--trigger", "2026-01-01T10:00:00\n+00:00"),
                      ("--trigger", "2026\r12\u20285"),
                      ("--trigger", "2026-01-01T10:00:00Z", "--after", "x\ny")):
            with self.subTest(extra=extra):
                args = ["--pr", "874", "--head", HEAD]
                if "--trigger" not in extra[:1]:
                    args += ["--trigger", "2026-01-01T10:00:00Z"]
                code, out = self.cli(*args, *extra)
                self.assertEqual((code, len(out)), (rw.EXIT_USAGE, 1), out)
                self.assertIn(f"{extra[-2]}: {extra[-1]!r} is not an ISO 8601 time", out[0])

    def test_times_fromisoformat_takes_but_the_shape_refuses(self):
        for value in ("2026-01-01T10:00:00\n+00:00", "2026-01-01 10:00:00Z", "2026-01-01T10:00Z",
                      "20260101T100000Z", "2026-01-01T10:00:00+0000", "２０２６-01-01T10:00:00Z"):
            with self.subTest(value=value):
                with self.assertRaises(ValueError):
                    rw.parse_time(value, "t")
        for value in ("2026-01-01T10:00:00Z", "2026-01-01T10:00:00.5+09:00"):
            with self.subTest(value=value):
                rw.parse_time(value, "t")

    def test_unrepresentable_trigger_is_usage_not_a_crash(self):
        code, out = self.cli("--pr", "874", "--head", HEAD, "--trigger", "0001-01-01T00:00:00+01:00")
        self.assertEqual((code, len(out)), (rw.EXIT_USAGE, 1), out)
        self.assertIn("--trigger: '0001-01-01T00:00:00+01:00' is not representable in UTC", out[0])

    def test_trigger_in_the_future_is_refused(self):
        code, out = self.cli("--pr", "874", "--head", HEAD, "--trigger", "2999-01-01T00:00:00Z")
        self.assertEqual(code, rw.EXIT_USAGE)
        self.assertIn("in the future", out[-1])

    def test_missing_gh_is_a_fetch_failure_not_a_deadline(self):
        code, out = self.cli("--pr", "874", "--head", HEAD, "--trigger", "2026-01-01T00:00:00Z",
                             "--gh", "/nonexistent/gh", "--fetch-retries", "2", "--retry-delay", "0")
        self.assertEqual(code, rw.EXIT_FETCH_FAILED)
        self.assertEqual(len(out), 1)
        self.assertTrue(out[0].startswith("FETCH-FAILED"), out)

    def test_control_with_missing_gh_fails(self):
        code, out = self.cli("--control", "--pr", "874", "--head", HEAD, "--trigger", "2026-01-01T00:00:00Z",
                             "--gh", "/nonexistent/gh")
        self.assertEqual(code, rw.EXIT_CONTROL_FAILED)
        self.assertIn("live-fetch FAILED", out[-1])
        self.assertIn("broken-fetch[gh-fails]=6", out[-1])

    def test_control_with_the_earliest_trigger_does_not_crash(self):
        code, out = self.cli("--control", "--pr", "874", "--head", HEAD, "--trigger", "0001-01-01T00:00:00Z",
                             "--gh", "/nonexistent/gh")
        self.assertEqual(code, rw.EXIT_CONTROL_FAILED, out)
        self.assertTrue(out[-1].startswith("CONTROL-FAILED"), out)


class TimingArguments(unittest.TestCase):
    """Cadence and deadline are finite, positive and representable; the retry delay finite, not negative."""

    def cli(self, *extra):
        return run_cli("--pr", "874", "--head", HEAD, "--trigger", "2026-01-01T00:00:00Z", "--gh",
                       "/nonexistent/gh", "--fetch-retries", "1", "--retry-delay", "0", *extra)

    def test_bad_values_are_usage(self):
        for extra in (("--interval", "-1"), ("--interval", "0"), ("--interval", "inf"),
                      ("--deadline-minutes", "nan"), ("--deadline-minutes", "0"),
                      ("--deadline-minutes", "1e308"),
                      ("--retry-delay", "-1"), ("--retry-delay", "inf"),
                      ("--retry-delay", "1e308"), ("--interval", "1e308")):
            with self.subTest(extra=extra):
                code, out = self.cli(*extra)
                self.assertEqual(code, rw.EXIT_USAGE, out)
                self.assertEqual(len(out), 1, out)

    def test_zero_overlay_poll_is_usage(self):
        with open(rw.DEFAULT_OVERLAY, encoding="utf-8") as f:
            text = f.read()
        text = text.replace("`300s` — poll cadence", "`0s` — poll cadence")
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "project.md")
            with open(p, "w", encoding="utf-8") as f:
                f.write(text)
            with self.assertRaises(rw.UsageError):
                rw.load_overlay(p)


# The two real receipts the overlay's error entry tells apart (read 2026-12-05, bodies as served):
# #295 issuecomment-4637992837 (2026-06-06T08:39:30Z, usage limit) and #506 issuecomment-5381892589
# (ordinary retryable error).
QUOTA_SAMPLE = (
    "You have reached your Codex usage limits for code reviews. You can see your limits in the [Codex usage dashboard](https://chatgpt.com/codex/cloud/settings/usage).\n"
    "To continue using code reviews, you can upgrade your account or add credits to your account and enable them for code reviews in your [settings](https://chatgpt.com/codex/cloud/settings/code-review)."
)
ERROR_SAMPLE = (
    "Codex Review: Something went wrong. Try again later by commenting “@codex review”.\n"
    "\n"
    "```\n"
    "An unknown error occurred\n"
    "```\n"
    "\n"
    "<details> <summary>ℹ️ About Codex in GitHub</summary>\n"
    "<br/>\n"
    "\n"
    "[Your team has set up Codex to review pull requests in this repo](https://chatgpt.com/codex/cloud/settings/general). Reviews are triggered when you\n"
    "- Open a pull request for review\n"
    "- Mark a draft as ready\n"
    "- Comment \"@codex review\".\n"
    "\n"
    "If Codex has suggestions, it will comment; otherwise it will react with 👍.\n"
    "\n"
    "\n"
    "\n"
    "\n"
    "Codex can also answer questions or update the PR. Try commenting \"@codex address that feedback\".\n"
    "            \n"
    "</details>"
)
QUOTED_FINDING = ("## Review finding\n\nhttps://github.com/send/elidex/blob/" + HEAD + "/a.rs#L3\n"
                  "Please preserve the diagnostic:\nYou have reached your Codex usage limits\n")
DRY_869 = ("<!-- codex-review-receipt:v1 -->\n\nCodex Review: Didn't find any major issues. More of your "
           "lovely PRs please.\n\n**Reviewed commit:** `ea01f358c0`\n")
ERROR_CASES = [(QUOTA_SAMPLE, True), ("<!-- codex-review-receipt:v1 -->\n\n" + QUOTA_SAMPLE, True),
               (QUOTED_FINDING, False), ("Note: " + QUOTA_SAMPLE, False), (ERROR_SAMPLE, True),
               (DRY_869, False)]


class QuotaWordInTheOverlay(unittest.TestCase):
    """Step 1 applies `error_verdict_match` with jq `test`, unanchored; the quota alternative anchors
    itself at the start of the body (PM 1463 (d)). The watch does not read either word."""

    ERR = overlay_value("error_verdict_match")
    QUOTA = overlay_value("quota_notice_match")

    def test_quota_is_the_anchored_alternative_of_the_error_word(self):
        alts = self.ERR.split("|")
        self.assertEqual(len(alts), 2, self.ERR)
        self.assertTrue(alts[1].startswith(r"\A"), alts[1])
        self.assertTrue(alts[1].endswith(self.QUOTA), alts[1])

    def test_the_error_entry_tells_the_driver_to_read_the_receipt_against_the_quota_word(self):
        with open(rw.DEFAULT_OVERLAY, encoding="utf-8") as f:
            entry = next(l for l in f if l.startswith("- `error_verdict_match`"))
        for part in ("rv_b.json", "ic_all.json", "quota_notice_match", "do not re-post", "usual re-post"):
            self.assertIn(part, entry)

    def action(self, body, applies):
        """The driver's action under the clause: error counted, then the receipt read against the quota word."""
        if not applies(self.ERR, body):
            return "no error"
        return "wait for the reset" if applies(self.QUOTA, body) else "re-post"

    def test_the_real_receipts_give_opposite_actions_python(self):
        applies = lambda word, body: re.search(word, body) is not None
        self.assertEqual(self.action(QUOTA_SAMPLE, applies), "wait for the reset")
        self.assertEqual(self.action(ERROR_SAMPLE, applies), "re-post")

    @unittest.skipUnless(shutil.which("jq"), "jq not installed")
    def test_the_real_receipts_give_opposite_actions_jq(self):
        def applies(word, body):
            p = subprocess.run(["jq", "-n", "--arg", "b", body, "--arg", "re", word, "$b|test($re)"],
                               capture_output=True, text=True, timeout=30)
            return p.stdout.strip() == "true"
        self.assertEqual(self.action(QUOTA_SAMPLE, applies), "wait for the reset")
        self.assertEqual(self.action(ERROR_SAMPLE, applies), "re-post")

    def test_python_semantics(self):
        for body, want in ERROR_CASES:
            with self.subTest(body=body[:40]):
                self.assertEqual(re.search(self.ERR, body) is not None, want)

    @unittest.skipUnless(shutil.which("jq"), "jq not installed")
    def test_jq_semantics(self):
        for body, want in ERROR_CASES:
            with self.subTest(body=body[:40]):
                p = subprocess.run(["jq", "-n", "--arg", "b", body, "--arg", "re", self.ERR,
                                    "$b|test($re)"], capture_output=True, text=True, timeout=30)
                self.assertEqual(p.stdout.strip(), "true" if want else "false", p.stderr)


class ExitTable(unittest.TestCase):
    """The header's EXIT STATUS table is the one statement of the exit codes, with its exceptions."""

    def test_every_exit_code_is_in_the_table_and_the_exceptions_are_stated(self):
        doc = rw.__doc__
        table = doc[doc.index("EXIT STATUS"):doc.index("--control (run it")]
        for name in dir(rw):
            if name.startswith("EXIT_"):
                code = getattr(rw, name)
                label = name[len("EXIT_"):].replace("_", "-")
                self.assertRegex(table, rf"\n  {code}  {label}\b", name)
        self.assertNotRegex(table, r"unused|REVIEWER-")
        self.assertIn("--help", table)
        self.assertIn("1  (crash)", table)


if __name__ == "__main__":
    unittest.main()
