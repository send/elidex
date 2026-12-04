"""Tests for review_watch.py (runs in the `tools` job). Offline: every gh call is served by a
scripted stand-in with real-shaped API responses, and the clock is fake."""
import datetime as dt
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest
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
OLD = rw.OLD
TRIGGER = dt.datetime(2026, 12, 5, 10, 0, 0, tzinfo=dt.timezone.utc)
FX = rw.fixture_bodies(WORDS, HEAD)
FX_OLD = rw.fixture_bodies(WORDS, OLD)


def at(minutes):
    return rw._iso(TRIGGER + dt.timedelta(minutes=minutes))


def comment(minutes, body, user=BOT, updated=None):
    return {"user": {"login": user}, "created_at": at(minutes),
            "updated_at": updated or at(minutes), "body": body}


def review(minutes, body, commit=HEAD, user=BOT):
    return {"user": {"login": user}, "submitted_at": at(minutes), "commit_id": commit,
            "body": body, "state": "COMMENTED"}


def inline(minutes, original=HEAD, review_commit=None, login=BOT_BARE, body="Guard the error path."):
    return {"createdAt": at(minutes), "body": body, "author": {"login": login},
            "originalCommit": {"oid": original},
            "pullRequestReview": {"databaseId": 1, "commit": {"oid": review_commit or original}}}


def noise(n=3):
    """Earlier activity by people and the bot, so every list spans several pages."""
    return [comment(-60 - i, "looks fine to me", user="someone") for i in range(n)]


def cfg(**kw):
    c = {"pr": PR, "head": HEAD, "trigger": TRIGGER, "repo": REPO, "words": WORDS,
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


class OverlayWords(unittest.TestCase):
    def test_tracked_overlay_carries_every_key(self):
        for k in rw.REVIEWER_KEYS:
            self.assertTrue(WORDS[k], k)
        self.assertEqual(WORDS["repo"], "send/elidex")
        self.assertEqual(WORDS["deadline_seconds"], 45 * 60)
        self.assertEqual(WORDS["poll_seconds"], 300)

    def test_missing_key_is_a_usage_error(self):
        with open(rw.DEFAULT_OVERLAY, encoding="utf-8") as f:
            text = f.read()
        cut = "\n".join(l for l in text.splitlines() if not l.startswith("- `quota_notice_match`"))
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "project.md")
            with open(p, "w", encoding="utf-8") as f:
                f.write(cut)
            with self.assertRaises(rw.UsageError) as e:
                rw.load_overlay(p)
            self.assertIn("quota_notice_match", str(e.exception))


class Wakes(unittest.TestCase):
    def test_current_head_dry_after_trigger(self):
        code, line, _ = run([state(comments=noise() + [comment(3, FX["dry"])])])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertIn("dry_text=1", line)

    def test_first_dry_of_a_converge_round_wakes(self):
        # the previous round on this head had findings; the tool only wakes, it does not decide termination
        prior = [review(-30, FX["review_finding"]), comment(-29, FX["comment_finding"])]
        code, line, _ = run([state(reviews=prior, comments=noise() + [comment(-28, FX["dry"]),
                                                                       comment(4, FX["dry"])])])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertIn("items=1", line)

    def test_inline_only(self):
        threads = [[inline(-40, original=OLD)], [inline(-35)], [inline(2), inline(2)]]
        code, line, _ = run([state(inline=threads)])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertIn("inline=2 review=0 comment=0", line)

    def test_inline_outdated_comment_reads_original_commit(self):
        # an old-head inline comment created after the trigger: its `commit` would be the head, its
        # originalCommit is not, so it is late output for an older head
        code, line, _ = run([state(inline=[[inline(2, original=OLD)]])], deadline_seconds=600)
        self.assertEqual(code, rw.EXIT_DEADLINE, line)

    def test_inline_body_link_does_not_decide_the_commit(self):
        c = inline(2, original=OLD, body=f"See https://github.com/o/r/blob/{HEAD}/a.rs#L3")
        code, line, _ = run([state(inline=[[c]])], deadline_seconds=600)
        self.assertEqual(code, rw.EXIT_DEADLINE, line)

    def test_review_body_only(self):
        code, line, _ = run([state(reviews=[review(5, FX["review_finding"])])])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertIn("review=1", line)

    def test_issue_comment_only(self):
        code, line, _ = run([state(comments=noise() + [comment(6, FX["comment_finding"])])])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertIn("comment=1", line)

    def test_short_marker_sha_matches_full_head(self):
        body = f"Codex Review: Didn't find any major issues.\n\nReviewed commit: `{HEAD[:7]}`"
        code, _, _ = run([state(comments=[comment(1, body)])])
        self.assertEqual(code, rw.EXIT_WAKE)

    def test_wakes_on_a_later_poll(self):
        states = [state(), state(), state(comments=noise() + [comment(12, FX["dry"])])]
        code, line, t = run(states)
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertGreater(t, TRIGGER + dt.timedelta(minutes=10))


class DoesNotWake(unittest.TestCase):
    def test_late_old_head_review_keeps_polling(self):
        states = [state(reviews=[review(2, FX_OLD["review_finding"], commit=OLD)]),
                  state(reviews=[review(2, FX_OLD["review_finding"], commit=OLD)],
                        comments=noise() + [comment(3, FX_OLD["dry"])])]
        code, line, t = run(states)
        self.assertEqual(code, rw.EXIT_DEADLINE, line)
        self.assertGreaterEqual(t, TRIGGER + dt.timedelta(seconds=WORDS["deadline_seconds"]))

    def test_late_old_head_then_current_head_wakes(self):
        states = [state(reviews=[review(2, FX_OLD["review_finding"], commit=OLD)]),
                  state(reviews=[review(2, FX_OLD["review_finding"], commit=OLD)],
                        comments=noise() + [comment(9, FX["dry"])])]
        code, line, _ = run(states)
        self.assertEqual(code, rw.EXIT_WAKE, line)

    def test_previous_round_item_on_same_head_is_ignored(self):
        s = state(reviews=[review(-20, FX["review_finding"])],
                  inline=[[inline(-20)]], comments=noise() + [comment(-19, FX["dry"])])
        code, line, _ = run([s])
        self.assertEqual(code, rw.EXIT_DEADLINE, line)

    def test_item_at_the_trigger_second_is_not_after_it(self):
        code, _, _ = run([state(comments=[comment(0, FX["dry"])])])
        self.assertEqual(code, rw.EXIT_DEADLINE)

    def test_status_widget_edited_after_trigger_is_ignored(self):
        widget = comment(-5, FX["status"], updated=at(3))
        code, line, _ = run([state(comments=noise() + [widget])])
        self.assertEqual(code, rw.EXIT_DEADLINE, line)

    def test_status_widget_created_after_trigger_is_ignored(self):
        body = FX["status"] + "\n\nReviewed commit: `" + HEAD[:10] + "`"
        code, line, _ = run([state(comments=[comment(3, body)])])
        self.assertEqual(code, rw.EXIT_DEADLINE, line)

    def test_other_authors_are_ignored(self):
        code, _, _ = run([state(comments=[comment(3, FX["dry"], user="someone")],
                                reviews=[review(3, FX["review_finding"], user="someone")],
                                inline=[[inline(3, login="someone")]])])
        self.assertEqual(code, rw.EXIT_DEADLINE)

    def test_shaless_unclassified_comment_is_pending(self):
        code, _, _ = run([state(comments=[comment(3, "Codex is thinking about it.")])])
        self.assertEqual(code, rw.EXIT_DEADLINE)

    def test_error_behind_a_receipt_tag_is_an_error(self):
        body = "<!-- codex-review-receipt:x -->\n\n" + FX["error"]
        code, _, _ = run([state(comments=[comment(3, body)])])
        self.assertEqual(code, rw.EXIT_REVIEWER_ERROR)

    def test_quoted_error_phrase_is_not_an_error(self):
        body = ("Note: earlier it said " + "Codex Review: Something went wrong" +
                f"\n\nReviewed commit: `{OLD[:10]}`")
        code, _, _ = run([state(comments=[comment(3, body)])])
        self.assertEqual(code, rw.EXIT_DEADLINE)


class Diagnostics(unittest.TestCase):
    def test_shaless_error_after_trigger(self):
        code, line, _ = run([state(comments=noise() + [comment(2, FX["error"])])])
        self.assertEqual(code, rw.EXIT_REVIEWER_ERROR, line)

    def test_error_before_trigger_is_ignored(self):
        code, _, _ = run([state(comments=[comment(-2, FX["error"])])])
        self.assertEqual(code, rw.EXIT_DEADLINE)

    def test_quota_notice_after_trigger(self):
        code, line, _ = run([state(comments=noise() + [comment(1, FX["quota"])])])
        self.assertEqual(code, rw.EXIT_REVIEWER_QUOTA, line)

    def test_quota_sample_matches_the_overlay_word(self):
        sample = ("You have reached your Codex usage limits for code reviews. You can see your limits in the "
                  "[Codex usage dashboard](https://chatgpt.com/codex/cloud/settings/usage).\n"
                  "To continue using code reviews, you can upgrade your account or add credits to your "
                  "account and enable them for code reviews in your "
                  "[settings](https://chatgpt.com/codex/cloud/settings/code-review).")
        self.assertTrue(rw._opens_with(WORDS["quota_notice_match"], sample))

    def test_head_moved(self):
        states = [state(), state(head=OLD)]
        code, line, _ = run(states)
        self.assertEqual(code, rw.EXIT_HEAD_MOVED, line)

    def test_head_moved_during_the_poll_beats_a_wake(self):
        code, line, _ = run([state(head_after=OLD, comments=[comment(3, FX["dry"])])])
        self.assertEqual(code, rw.EXIT_HEAD_MOVED, line)

    def test_deadline_reports_healthy_polls(self):
        code, line, t = run([state()])
        self.assertEqual(code, rw.EXIT_DEADLINE)
        self.assertRegex(line, r"healthy_polls=\d+")
        self.assertNotIn("healthy_polls=0", line)
        self.assertGreaterEqual(t, TRIGGER + dt.timedelta(seconds=WORDS["deadline_seconds"]))


class FetchFailures(unittest.TestCase):
    """A failed observation is never 'nothing yet', not even after the deadline."""

    def assert_fetch_failed(self, states=None, gh=None):
        code, line, _ = run(states or [], start_minutes=60, gh=gh)
        self.assertEqual(code, rw.EXIT_FETCH_FAILED, line)
        self.assertIn("not a quiet round", line)

    def test_gh_nonzero(self):
        self.assert_fetch_failed([{"fail": (1, "")}])

    def test_rate_limited_graphql_with_rc_zero(self):
        base = rw.scripted_gh([state()], REPO, PR)

        def gh(args):
            if args[:2] == ["api", "graphql"]:
                return 0, json.dumps({"data": None, "errors": [{"type": "RATE_LIMITED",
                                                                 "message": "API rate limit exceeded"}]}), ""
            return base(args)
        self.assert_fetch_failed(gh=gh)

    def test_malformed_json(self):
        self.assert_fetch_failed([{"fail": (0, "{not json")}])

    def test_missing_total_count(self):
        base = rw.scripted_gh([state()], REPO, PR)

        def gh(args):
            rc, out, err = base(args)
            if args[:2] == ["api", "graphql"]:
                d = json.loads(out)
                del d["data"]["repository"]["pullRequest"]["reviewThreads"]["totalCount"]
                out = json.dumps(d)
            return rc, out, err
        self.assert_fetch_failed(gh=gh)

    def test_truncated_thread_comments(self):
        base = rw.scripted_gh([state(inline=[[inline(-5)]])], REPO, PR)

        def gh(args):
            rc, out, err = base(args)
            if args[:2] == ["api", "graphql"]:
                d = json.loads(out)
                d["data"]["repository"]["pullRequest"]["reviewThreads"]["nodes"][0]["comments"]["totalCount"] = 101
                out = json.dumps(d)
            return rc, out, err
        self.assert_fetch_failed(gh=gh)

    def test_rest_page_not_a_list(self):
        base = rw.scripted_gh([state()], REPO, PR)

        def gh(args):
            if args[:3] == ["api", "--paginate", "--slurp"]:
                return 0, json.dumps({"message": "Bad credentials"}), ""
            return base(args)
        self.assert_fetch_failed(gh=gh)

    def test_graphql_errors_beside_data(self):
        base = rw.scripted_gh([state()], REPO, PR)

        def gh(args):
            rc, out, err = base(args)
            if args[:2] == ["api", "graphql"]:
                d = json.loads(out)
                d["errors"] = [{"type": "RATE_LIMITED", "message": "API rate limit exceeded"}]
                out = json.dumps(d)
            return rc, out, err
        self.assert_fetch_failed(gh=gh)

    def test_total_count_disagrees_with_fetched(self):
        base = rw.scripted_gh([state(inline=[[inline(-5)]])], REPO, PR)

        def gh(args):
            rc, out, err = base(args)
            if args[:2] == ["api", "graphql"]:
                d = json.loads(out)
                d["data"]["repository"]["pullRequest"]["reviewThreads"]["totalCount"] = 150
                out = json.dumps(d)
            return rc, out, err
        self.assert_fetch_failed(gh=gh)

    def test_one_transient_failure_is_retried(self):
        states = [{"fail": (1, "")}, state(comments=[comment(3, FX["dry"])])]
        code, line, _ = run(states)
        self.assertEqual(code, rw.EXIT_WAKE, line)


class Control(unittest.TestCase):
    def test_control_passes_with_a_healthy_fetch(self):
        code, line = rw.control(cfg(), rw.scripted_gh([state()], REPO, PR))
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertTrue(line.startswith("CONTROL ok"), line)
        self.assertEqual(line.count("=6"), 3, line)

    def test_control_fails_when_live_fetch_fails(self):
        code, line = rw.control(cfg(), rw.scripted_gh([{"fail": (1, "")}], REPO, PR))
        self.assertEqual(code, rw.EXIT_CONTROL_FAILED, line)
        self.assertIn("live-fetch FAILED", line)

    def test_control_fails_when_head_already_moved(self):
        code, line = rw.control(cfg(), rw.scripted_gh([state(head=OLD)], REPO, PR))
        self.assertEqual(code, rw.EXIT_CONTROL_FAILED, line)

    def test_control_catches_a_probe_that_swallows_failures(self):
        real = rw.fetch_snapshot

        def swallowing(gh, repo, pr):
            try:
                return real(gh, repo, pr)
            except rw.FetchError:
                return {"head": HEAD, "head_after": HEAD, "inline": [], "threads": 0,
                        "reviews": [], "comments": []}
        with mock.patch.object(rw, "fetch_snapshot", swallowing):
            code, line = rw.control(cfg(), rw.scripted_gh([state()], REPO, PR))
        self.assertEqual(code, rw.EXIT_CONTROL_FAILED, line)
        self.assertIn("broken-fetch[gh-fails]=7 (expected 6)", line)

    def test_control_fails_when_overlay_words_drift(self):
        drifted = dict(WORDS, dry_verdict_match="x", assessed_commit_marker="Assessed at:")
        code, line = rw.control(cfg(words=drifted), rw.scripted_gh([state()], REPO, PR))
        self.assertEqual(code, rw.EXIT_CONTROL_FAILED, line)
        self.assertIn("fixture[current-head-dry]=7 (expected 0)", line)


class Cli(unittest.TestCase):
    def cli(self, *args):
        p = subprocess.run([sys.executable, SCRIPT, *args], capture_output=True, text=True, timeout=60)
        return p.returncode, p.stdout.strip().splitlines()

    def test_trigger_without_timezone_is_refused(self):
        code, out = self.cli("--pr", "874", "--head", HEAD, "--trigger", "2026-12-05T10:00:00")
        self.assertEqual(code, rw.EXIT_USAGE)
        self.assertIn("no timezone", out[-1])

    def test_trigger_in_the_future_is_refused(self):
        code, out = self.cli("--pr", "874", "--head", HEAD, "--trigger", "2999-01-01T00:00:00Z")
        self.assertEqual(code, rw.EXIT_USAGE)
        self.assertIn("in the future", out[-1])

    def test_swapped_head_and_trigger_are_refused(self):
        code, _ = self.cli("--pr", "874", "--head", "2026-12-05T10:00:00Z", "--trigger", HEAD)
        self.assertEqual(code, rw.EXIT_USAGE)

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


if __name__ == "__main__":
    unittest.main()
