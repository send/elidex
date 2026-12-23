"""Exercise the fixture guard with synthetic Cargo output, without a build."""

from pathlib import Path
import subprocess
import unittest


class FixtureBoundary(unittest.TestCase):
    def run_guard(self, features, path):
        command = r"""
cargo() {
    [[ "$1" == tree ]] || return 2
    if [[ " $* " == *" --depth 0 "* ]]; then
        printf '%s|\n' "$member"
    else
        printf '%s|%s|\n' "$member" "$features"
        printf 'elidex-ecs v0.1.0|fixtures|\n'
    fi
}
member="elidex-ecs v0.1.0 ($1)"
features="$2"
source "$3"
"""
        return subprocess.run(
            ["bash", "-c", command, "test", path, features,
             str(Path(__file__).with_name("check-fixture-boundary.sh"))],
            capture_output=True, text=True, check=False,
        )

    def test_member_identity_comes_from_cargo(self):
        for path in (r"D:\a\project name\crates\ecs", "/home/ci/project/crates/ecs"):
            with self.subTest(path=path):
                good = self.run_guard("default", path)
                self.assertEqual(good.returncode, 0, good.stderr)
                bad = self.run_guard("default,fixtures", path)
                self.assertNotEqual(bad.returncode, 0)
                self.assertIn("fixtures enabled outside", bad.stderr)
                missing = self.run_guard("", path)
                self.assertNotEqual(missing.returncode, 0)
                self.assertIn("missing workspace member", missing.stderr)


if __name__ == "__main__":
    unittest.main()
