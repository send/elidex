"""Check the tracked Rust files with the Python suites' pinned interpreter."""

import unittest

import dom_write_check


class TestDomWrites(unittest.TestCase):
    def test_external_writes_match_the_reviewed_inventory(self):
        dom_write_check.main()


if __name__ == "__main__":
    unittest.main()
