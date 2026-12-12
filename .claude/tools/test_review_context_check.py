"""Tests for review_context_check.py (runs in the `tools` job). Offline: every repo is a temp git repo built here
(the "origin" is a local bare repo), and the PM's slot tool is a scripted stand-in. Kept: per check, a positive
control (the thing is listed) and a negative control (the near miss is not), and exit 2 when a check cannot run.
Tier (PM 1662/1665): (3) -- an AI-side review aid; a wrong answer cannot hide an engine defect (exit 2 sends the check back to the agent).
AI-guard: from <incidents: none — a token-cost aid, not a guard against a recorded mistake (PM 1771: each review agent re-did Axis 5's mechanical counts; d-1 of PM 1771 d / PM 1777)>; review on 2027-03-09.
"""
import importlib.util
import os
import subprocess
import sys
import tempfile
import textwrap
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("rcc_under_test", os.path.join(HERE, "review_context_check.py"))
R = importlib.util.module_from_spec(spec)
spec.loader.exec_module(R)

SLOT_TOOL = """\
import sys
print("# added slot IDs in x: 1 (open 1, closed 0, pointer 0, unhomed 0)")
print("#11-fake-slot\\topen\\tsrc/a.rs:1")
sys.exit(int(open(sys.argv[0] + ".exit").read()))
"""


def lines(n, tag="x"):
    return "".join(f"{tag}{i}\n" for i in range(n))


class Repo(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.origin = os.path.join(self.tmp.name, "origin.git")
        self.repo = os.path.join(self.tmp.name, "repo")
        subprocess.run(["git", "init", "-q", "--bare", "-b", "main", self.origin], check=True)
        subprocess.run(["git", "init", "-q", "-b", "main", self.repo], check=True)
        self.g("remote", "add", "origin", self.origin)
        self.put("src/big.rs", lines(1001))
        self.put("src/edge.rs", lines(1000))
        self.put("src/small.rs", lines(10))
        self.put("src/other.rs", lines(10))
        self.put("bin.dat", b"\0\1\2\3")
        self.commit("base")
        self.g("push", "-q", "origin", "main")
        self.g("fetch", "-q", "origin")
        self.g("checkout", "-q", "-b", "work")
        self.slot_tool = os.path.join(self.tmp.name, "slot.py")
        with open(self.slot_tool, "w") as f:
            f.write(SLOT_TOOL)
        self.set_slot_exit(0)

    def set_slot_exit(self, n):
        with open(self.slot_tool + ".exit", "w") as f:
            f.write(str(n))

    def g(self, *a):
        return subprocess.run(["git", "-C", self.repo, "-c", "user.name=t", "-c", "user.email=t@t", *a],
                              check=True, capture_output=True, text=True).stdout

    def put(self, path, data):
        p = os.path.join(self.repo, path)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "wb" if isinstance(data, bytes) else "w") as f:
            f.write(data)

    def commit(self, msg):
        self.g("add", "-A")
        self.g("commit", "-qm", msg)

    def run_tool(self, *extra):
        p = subprocess.run([sys.executable, os.path.join(HERE, "review_context_check.py"), "--repo", self.repo,
                            "--slot-tool", self.slot_tool, *extra], capture_output=True, text=True)
        return p.returncode, p.stdout


class Big(Repo):
    def sec(self, out):
        return out.split("## 1000-line files")[1].split("## TODO")[0]

    def test_crossed_and_debt_listed_small_and_binary_not(self):
        self.put("src/big.rs", lines(1001) + lines(60, "y"))  # already >1000, +60 added
        self.put("src/small.rs", lines(1005))                 # crosses 1000
        self.put("src/other.rs", lines(30))                   # grows, stays small
        self.put("bin.dat", b"\0\1\2\3\4")
        self.commit("grow")
        code, out = self.run_tool()
        self.assertEqual(code, 0, out)
        sec = self.sec(out)
        self.assertIn("`src/big.rs`: before 1001 / after 1061 / added 60", sec)
        self.assertIn("`src/small.rs`: before 10 / after 1005 / added 995", sec)
        self.assertNotIn("other.rs", sec)
        self.assertNotIn("bin.dat", sec)
        self.assertIn("Examined 3 changed", sec)
        self.assertIn("crossed >1000 lines (<=1000 at the merge-base): 1", sec)
        self.assertIn("and >50 lines added: 1", sec)

    def test_exactly_1000_is_not_big_and_50_added_is_not_substantive(self):
        self.put("src/big.rs", lines(1001) + lines(50, "y"))  # +50 is not >50
        self.put("src/edge.rs", lines(1000))                  # unchanged at exactly 1000
        self.put("src/small.rs", lines(1000))                 # reaches exactly 1000: not >1000
        self.commit("edge")
        _, out = self.run_tool()
        sec = self.sec(out)
        self.assertIn("crossed >1000 lines (<=1000 at the merge-base): 0", sec)
        self.assertIn("and >50 lines added: 0", sec)

    def test_edge_file_crossing_to_1001_is_crossed(self):
        self.put("src/edge.rs", lines(1001))
        self.commit("edge+1")
        _, out = self.run_tool()
        self.assertIn("`src/edge.rs`: before 1000 / after 1001 / added 1", self.sec(out))

    def test_added_counts_added_not_net(self):
        self.put("src/big.rs", lines(40, "z") + lines(961, "x"))  # 1001 -> 1001: 40 replaced; net 0
        self.put("src/edge.rs", lines(1000) + "")
        self.commit("churn")
        _, out = self.run_tool()
        self.assertIn("already >1000", self.sec(out))
        self.assertNotIn("src/big.rs", self.sec(out))  # 40 added <= 50
        self.put("src/big.rs", lines(70, "w") + lines(931, "x"))  # net 0, 70 added
        self.commit("churn2")
        _, out = self.run_tool()
        self.assertIn("`src/big.rs`: before 1001 / after 1001 / added", self.sec(out))

    def test_rename_uses_old_path_at_merge_base(self):
        self.g("mv", "src/big.rs", "src/big2.rs")
        self.commit("rename only")
        _, out = self.run_tool()
        sec = self.sec(out)
        self.assertIn("crossed >1000 lines (<=1000 at the merge-base): 0", sec)
        self.assertIn("and >50 lines added: 0", sec)

    def test_same_named_tag_does_not_shadow_branch(self):
        self.g("tag", "other", "origin/main")  # a tag at BASE named like the branch
        self.g("checkout", "-q", "-b", "other", "origin/main")
        self.put("src/small.rs", lines(12))
        self.commit("branch other")
        self.g("checkout", "-q", "work")
        self.put("src/small.rs", lines(11))
        self.commit("mine")
        code, out = self.run_tool()
        self.assertEqual(code, 0, out)
        self.assertIn("local `other`: `src/small.rs`", out.split("## Branches")[1])


class Todo(Repo):
    def test_receivers(self):
        self.put("src/a.rs", textwrap.dedent("""\
            fn a() {
                // TODO: bare todo
                let x = 1;
                // FIXME handled by #11-some-slot
                let y = 2;
                // TODO later
                // see docs/plans/p.md:42
                let q = 0;
                let z = todo!();
                unimplemented!(); // #11-other-slot
                let w = 3;
                // TODOS are not a marker, nor is todo_list
                // TODO see #11-def-*
            }
            """))
        self.commit("todos")
        code, out = self.run_tool()
        sec = out.split("## TODO")[1].split("## Slot IDs")[0]
        self.assertIn("`src/a.rs:2`", sec)       # positive: no receiver
        a_sec = sec.split("(b)")[0]
        self.assertNotIn("`src/a.rs:4`", a_sec)    # negative: same-line slot (group b)
        self.assertNotIn("`src/a.rs:6`", a_sec)    # negative: adjacent comment line has path:line
        self.assertIn("`src/a.rs:9`", sec)       # todo! with no receiver (line above is code)
        self.assertNotIn("`src/a.rs:10`", a_sec)   # negative: same-line slot
        self.assertNotIn("`src/a.rs:12`", sec)   # negative: not a marker word
        self.assertIn("`src/a.rs:13`", a_sec)      # a `#11-family-*` glob is not a slot receiver
        self.assertIn("(a) 3 added line(s)", sec)
        self.assertIn("(b) 3 added line(s)", sec)
        self.assertIn("Scanned 14 added lines in 1 files", sec)

    def test_preexisting_todo_not_listed(self):
        self.put("src/a.rs", "// TODO old\n")
        self.commit("old")
        self.g("push", "-q", "origin", "work:main")
        self.g("fetch", "-q", "origin")
        self.put("src/a.rs", "// TODO old\nfn f() {}\n")
        self.commit("touch")
        _, out = self.run_tool()
        self.assertIn("(a) 0 added line(s)", out)
        self.assertIn("(b) 0 added line(s)", out)

    def test_memo_pointer_is_checked_against_head(self):
        self.put("docs/plans/real.md", lines(10))
        self.put("src/p.rs", "// TODO: later; receiver docs/no-such-memo.md:123\n"
                             "// TODO: ok; receiver docs/plans/real.md:5\n"
                             "// TODO: short; receiver docs/plans/real.md:99\n"
                             "let a = 1;\n"
                             "// TODO: nothing\n")
        self.commit("pointers")
        _, out = self.run_tool()
        sec = out.split("## TODO")[1].split("## Slot IDs")[0]
        a_sec, b_sec = sec.split("(b)")
        self.assertIn("`src/p.rs:1`", b_sec)
        self.assertIn("`docs/no-such-memo.md:123`: MISSING", b_sec)  # valid syntax, nonexistent file
        self.assertIn("`docs/plans/real.md:5`: OK", b_sec)
        self.assertIn("`docs/plans/real.md:99`: SHORT", b_sec)
        self.assertIn("`src/p.rs:5`", a_sec)                          # no receiver stays in (a)
        self.assertNotIn("`src/p.rs:1`", a_sec)
        self.assertNotIn("`src/p.rs:5`", b_sec)

    def test_u2028_in_earlier_line_does_not_shift_receiver_lookup(self):
        self.put("src/u.rs", "// \u2028 sep\n// #11-some-slot\nlet a = 1;\n// TODO bare\n")
        self.commit("u2028")
        _, out = self.run_tool()
        sec = out.split("## TODO")[1].split("## Slot IDs")[0]
        self.assertIn("`src/u.rs:4`", sec)  # the slot on line 2 is not adjacent to line 4


class Slots(Repo):
    def setUp(self):
        super().setUp()
        self.put("src/a.rs", "// #11-fake-slot\n")
        self.commit("slot")

    def test_tool_output_included(self):
        code, out = self.run_tool()
        self.assertEqual(code, 0, out)
        self.assertIn("#11-fake-slot\topen\tsrc/a.rs:1", out)

    def test_unhomed_exit_1_is_still_checked(self):
        self.set_slot_exit(1)
        code, out = self.run_tool()
        self.assertEqual(code, 0, out)

    def test_missing_tool_is_unchecked_exit_2(self):
        os.remove(self.slot_tool)
        code, out = self.run_tool()
        self.assertEqual(code, 2)
        self.assertIn("UNCHECKED: slot tool not readable", out)
        self.assertIn("- slot IDs", out.split("## Unchecked")[1])

    def test_unset_flag_is_unchecked_exit_2_and_env_is_ignored(self):
        env = {**os.environ, "ELIDEX_SLOT_TOOL": self.slot_tool}  # no environment fallback: only --slot-tool counts
        p = subprocess.run([sys.executable, os.path.join(HERE, "review_context_check.py"), "--repo", self.repo],
                           capture_output=True, text=True, env=env)
        self.assertEqual(p.returncode, 2)
        self.assertIn("UNCHECKED: slot tool not set: pass --slot-tool", p.stdout)

    def test_tool_ledger_error_is_unchecked_exit_2(self):
        self.set_slot_exit(2)
        code, out = self.run_tool()
        self.assertEqual(code, 2)
        self.assertIn("UNCHECKED: slot tool exit 2", out)


class Branches(Repo):
    def other_branch(self, name, path, base="origin/main"):
        self.g("checkout", "-q", "-b", name, base)
        self.put(path, "changed\n")
        self.commit(name)
        self.g("push", "-q", "origin", name)
        self.g("checkout", "-q", "work")
        self.g("branch", "-q", "-D", name)

    def test_overlap_listed_disjoint_and_self_excluded(self):
        self.other_branch("same-file", "src/small.rs")
        self.other_branch("elsewhere", "docs/x.md")
        self.put("src/small.rs", lines(11))
        self.commit("mine")
        self.g("push", "-q", "origin", "work")  # own remote branch touches the file too
        self.g("fetch", "-q", "origin")
        code, out = self.run_tool()
        self.assertEqual(code, 0, out)
        sec = out.split("## Branches")[1]
        self.assertIn("remote `origin/same-file`: `src/small.rs`", sec)
        self.assertIn("Examined 0 local and 2 remote branch(es)", sec)
        self.assertNotIn("elsewhere", sec)
        self.assertNotIn("origin/work", sec)
        self.assertNotIn("origin/main`", sec)

    def test_local_branch_listed_and_dedup_against_upstream(self):
        self.g("branch", "-q", "unpushed", "origin/main")
        self.g("checkout", "-q", "unpushed")
        self.put("src/small.rs", lines(12))
        self.commit("local only")
        self.g("checkout", "-q", "work")
        self.other_branch("same-file", "src/small.rs")
        self.g("branch", "-q", "--track", "same-file", "origin/same-file")  # local == its upstream
        self.put("src/small.rs", lines(11))
        self.commit("mine")
        code, out = self.run_tool()
        self.assertEqual(code, 0, out)
        sec = out.split("## Branches")[1]
        self.assertIn("local `unpushed`: `src/small.rs`", sec)
        self.assertIn("remote `origin/same-file`", sec)
        self.assertNotIn("local `same-file`", sec)
        self.assertIn("Examined 1 local and 1 remote", sec)

    def test_unrelated_history_branch_is_unchecked(self):
        self.put("src/small.rs", lines(11))
        self.commit("mine")
        self.g("checkout", "-q", "--orphan", "orph")
        self.g("rm", "-rqf", ".")
        self.put("src/small.rs", "o\n")
        self.commit("orph")
        self.g("push", "-q", "origin", "orph")
        self.g("checkout", "-q", "work")
        self.g("fetch", "-q", "origin")
        code, out = self.run_tool()
        self.assertEqual(code, 2)
        self.assertIn("`remote origin/orph`", out.split("UNCHECKED")[1])


class Failure(Repo):
    def test_bad_base_is_exit_2_never_clean(self):
        code, out = self.run_tool("--base", "origin/nope")
        self.assertEqual(code, 2)
        self.assertIn("## Unchecked", out)

    def test_clean_run_exit_0(self):
        self.put("src/other.rs", lines(11))
        self.commit("small")
        code, out = self.run_tool()
        self.assertEqual(code, 0, out)
        self.assertNotIn("UNCHECKED", out)


class Adversarial(Repo):
    """The -U0 parser (twin of slot_homing_check.parse_added) and the touched/overlap and exception contracts."""

    def test_noprefix_space_unicode_and_plusplus_content(self):
        self.g("config", "diff.noprefix", "true")
        self.put("sp ace.rs", "// TODO bare\n")
        self.put("caf\u00e9.rs", "// TODO bare\n")
        self.put("pp.rs", "++ b/zz\n// TODO bare\n--- a/zz\n")
        self.commit("adv")
        adds = R.added_lines(self.repo, "origin/main")
        self.assertIn(("sp ace.rs", 1, "// TODO bare"), adds)
        self.assertIn(("caf\u00e9.rs", 1, "// TODO bare"), adds)
        self.assertIn(("pp.rs", 1, "++ b/zz"), adds)
        self.assertIn(("pp.rs", 2, "// TODO bare"), adds)
        code, out = self.run_tool()
        sec = out.split("## TODO")[1].split("## Slot IDs")[0]
        for want in ("`sp ace.rs:1`", "`caf\u00e9.rs:1`", "`pp.rs:2`"):
            self.assertIn(want, sec)

    def test_unparsable_header_raises(self):
        with self.assertRaises(ValueError):
            R.parse_added('diff --git a/x b/x\n--- a/x\n+++ "b/q\\tz"\n@@ -0,0 +1 @@\n+TODO lost\n')

    def test_delete_vs_edit_branch_overlap_listed(self):
        self.g("checkout", "-q", "-b", "editor", "origin/main")
        self.put("src/small.rs", lines(12))
        self.commit("edit")
        self.g("push", "-q", "origin", "editor")
        self.g("checkout", "-q", "work")
        self.g("branch", "-q", "-D", "editor")
        self.g("rm", "-q", "src/small.rs")
        self.commit("delete")
        self.g("fetch", "-q", "origin")
        code, out = self.run_tool()
        self.assertEqual(code, 0, out)
        self.assertIn("`origin/editor`: `src/small.rs`", out.split("## Branches")[1])

    def test_injected_exception_is_unchecked_exit_2(self):
        import contextlib
        import io
        orig = R.check_todos
        R.check_todos = lambda *a: 1 / 0
        self.addCleanup(setattr, R, "check_todos", orig)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = R.main(["--repo", self.repo, "--slot-tool", self.slot_tool])
        self.assertEqual(code, 2)
        self.assertIn("UNCHECKED: ZeroDivisionError", buf.getvalue())
        self.assertIn("- TODO receivers", buf.getvalue())


if __name__ == "__main__":
    unittest.main()
