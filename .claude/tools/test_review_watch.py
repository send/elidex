"""Smoke test for review_watch.py (runs in the `tools` job; kept shape: docs/plans/2026-12-tooling-review.md §1 row G). Offline: every
gh call is served by a scripted stand-in with real-shaped API responses, and the clock is fake (#903). Kept: a bot item
after the trigger wakes; items only before it do not; a failed or malformed fetch is neither a wake nor a clean deadline.
Not kept: the per-shape fetch-failure matrix, the CLI argument cases, the status-widget and overlay-word cases.
Tier (PM 1662/1668 (4)): (2) -- the watch only wakes the driver; a wrong answer cannot hide an engine defect.
AI-guard: from <incidents: #880, #903, #515>; review on 2027-03-09.
"""
import datetime as dt
import importlib.util
import os
import unittest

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
TRIGGER = dt.datetime(2026, 12, 5, 10, 0, 0, tzinfo=dt.timezone.utc)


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


class Smoke(unittest.TestCase):
    def test_bot_comment_after_the_trigger_wakes(self):
        code, line, _ = run([state(comments=noise() + [comment(3)])])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertIn("items=1 inline=0 review=0 comment=1", line)

    def test_bot_review_after_the_trigger_wakes(self):
        code, line, _ = run([state(reviews=[review(5)])])
        self.assertEqual(code, rw.EXIT_WAKE, line)
        self.assertIn("items=1 inline=0 review=1 comment=0", line)

    def test_items_only_before_the_trigger_do_not_wake(self):
        s = state(reviews=[review(-20)], inline=[[inline(-20)]], comments=noise() + [comment(-19)])
        code, line, t = run([s])
        self.assertEqual(code, rw.EXIT_DEADLINE, line)
        self.assertGreaterEqual(t, TRIGGER + dt.timedelta(seconds=WORDS["deadline_seconds"]))

    def test_a_failed_fetch_is_not_a_quiet_round(self):
        for fail in ((1, ""), (0, "{not json")):  # gh exits non-zero; gh succeeds with a malformed body
            with self.subTest(fail=fail):
                code, line, _ = run([{"fail": fail}], start_minutes=60)
                self.assertEqual(code, rw.EXIT_FETCH_FAILED, line)
                self.assertIn("not a quiet round", line)


if __name__ == "__main__":
    unittest.main()
