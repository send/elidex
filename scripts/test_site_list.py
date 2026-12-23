"""Tests of `scripts/site_list.py`, and of the tracked list against the rule."""

import os
import tempfile
import unittest
from unittest import mock

import site_list


def rows(language, category, count):
    return [(f"https://{category}{i}.{language}", category, language) for i in range(count)]


class TestTheTrackedList(unittest.TestCase):
    def test_it_is_what_the_rule_gives(self):
        with open(os.path.join(site_list.REPO, site_list.LIST), encoding="utf-8") as f:
            excluded, sites = site_list.read_list(f.read())
        self.assertEqual(len(set(sites)), site_list.SIZE)
        self.assertEqual(sites, site_list.pick(site_list.candidates(), excluded), "run site_list.py --write")


class TestTheRule(unittest.TestCase):
    def test_places_left_go_to_the_largest_remainders(self):
        self.assertEqual(site_list.shares({"a": 5, "b": 3, "c": 1}, 4), {"a": 2, "b": 1, "c": 1})

    def test_a_tie_for_the_last_place_is_an_error(self):
        with self.assertRaisesRegex(ValueError, "tie"):
            site_list.shares({"a": 1, "b": 1}, 1)

    def test_the_next_candidate_of_the_stratum_replaces_an_excluded_one(self):
        news, social = rows("ja", "news", 4), rows("en", "social", 4)
        mixed = [r for pair in zip(news, social) for r in pair]
        self.assertEqual(site_list.pick(mixed, [], 4), news[:2] + social[:2])
        self.assertEqual(site_list.pick(mixed, [news[0][0]], 4), news[1:3] + social[:2])

    def test_a_stratum_that_runs_short_is_an_error(self):
        news, social = rows("ja", "news", 2), rows("en", "social", 2)
        with self.assertRaisesRegex(ValueError, "0 candidates left for 1"):
            site_list.pick(news + social, [url for url, _, _ in news], 2)

    def test_an_excluded_site_has_to_be_a_candidate(self):
        with self.assertRaisesRegex(ValueError, "not a candidate"):
            site_list.pick(rows("ja", "news", 2), ["https://typo.example"], 1)


class TestTheFile(unittest.TestCase):
    def test_what_is_written_reads_back(self):
        sites = rows("ja", "news", 2)
        text = 'excluded = [\n  { url = "https://a.example", reason = "gone", date = 2026-12-23 },\n]\n'
        self.assertEqual(site_list.read_list(text + site_list.render(sites)), (["https://a.example"], sites))

    def test_a_selection_error_leaves_the_file_as_it_was(self):
        text = 'excluded = [{ url = "https://typo.example", reason = "gone", date = 2026-12-23 }]\n'
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "sites.toml")
            with open(path, "w", encoding="utf-8") as f:
                f.write(text)
            with mock.patch.object(site_list, "LIST", path), self.assertRaisesRegex(ValueError, "not a candidate"):
                site_list.main(["--write"])
            with open(path, encoding="utf-8") as f:
                self.assertEqual(f.read(), text)

    def test_an_exclusion_without_reason_or_date_is_refused(self):
        for entry in ('reason = " ", date = 2026-12-23', 'reason = "gone"', 'reason = "gone", date = "soon"'):
            with self.subTest(entry), self.assertRaises(ValueError):
                site_list.read_list('excluded = [{ url = "https://a.example", ' + entry + " }]")


if __name__ == "__main__":
    unittest.main()
