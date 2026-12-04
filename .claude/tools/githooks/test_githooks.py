"""Control + mutant tests for the elidex pre-push and pre-commit hooks (docs/plans/2026-11-agent-neutral-git-guards-p1a.md
§4.6 and the P1a rows of §6 for II1-II9 and VI1-VI5). II9's admission and path launch (pins H1-H11 of
docs/plans/2026-12-python-pin-pr2a-prepush-ratchet-launch.md §6) are in test_githooks_admission.py. The shim, installer and isolation rows are in
test_githooks_install.py, the ratchet's `--rev` rows in test_ecs_mission_ratchet_rev.py; the shared fixtures and the
case model are in githooks_testlib.py. Hooks run with git's exec-path first on PATH (measured, memo §3.2), so a case that needs a
fake `git` runs the script directly.
"""
import importlib.util
import os
import unittest

_spec = importlib.util.spec_from_file_location("githooks_testlib", os.path.join(os.path.dirname(os.path.abspath(__file__)), "githooks_testlib.py"))
lib = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(lib)
BAD = lib.BAD
GOOD = lib.GOOD
UNPARSABLE = lib.UNPARSABLE
ALLOW = lib.ALLOW


class Base(lib.Base, unittest.TestCase):
    pass


EDITION_2018_ONLY = lib.EDITION_2018_ONLY
LINE = lib.LINE
RATCHET = lib.RATCHET
SCRIPTS = lib.SCRIPTS
TOP = lib.TOP
failed = lib.failed
ok = lib.ok
read = lib.read
describe = lib.describe
mutate = lib.mutate
H = lib.H
PIN_FILE, READER = lib.PIN_FILE, lib.READER


class PrePushRefRules(Base):
    """II1-II8: the script under test as the hook, real pushes into a local bare remote."""

    def pushed(self, text):
        sc = self.scratch()
        sc.direct("pre-push", text)
        return sc

    def test_ii3_new_ref(self):
        def new_branch(t):
            return self.pushed(t).push("wtb")

        def zero64(t):
            sc = self.pushed(t)
            return sc.run_hook(sc.under_test("pre-push", t), zeros=64)

        self.row(SCRIPTS["pre-push"], {"new branch": (new_branch, None), "64-zero line": (zero64, None)}, [
            ("is_zero() { case \"$1\" in '' | *[!0]*) return 1 ;; *) return 0 ;; esac; }",
             "is_zero() { [ \"$1\" = %s ]; }" % ("0" * 40), "64-zero line"),
        ])

    def test_ii5_fast_forward(self):
        def ff(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            sc.commit(sc.wt, "c")
            return sc.push("wtb")

        def forced(t):
            sc = self.pushed(t)
            rc, err = sc.force_back("wtb")
            return rc, err, failed(("the remote branch was moved back", sc.remote_sha("refs/heads/wtb") != sc.git(sc.wt, "rev-parse", "HEAD")))

        def unknown_remote(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            other = os.path.join(sc.root, "other")
            sc.sb.run(["git", "clone", "-q", "-b", "wtb", sc.remote, other], sc.root, repo=False)
            sc.commit(other, "elsewhere")
            sc.git(other, "push", "-q", "origin", "wtb")
            sc.commit(sc.wt, "here")
            return sc.push("+wtb")

        self.row(SCRIPTS["pre-push"], {"ff": (ff, None), "forced": (forced, "[fast-forward]"),
                              "unknown remote": (unknown_remote, "not in this repository")}, [
            ('|| ff_rc=$?', "|| true", ("forced", "unknown remote")),
            ("      *) add fast-forward", "      *) ;; x) add fast-forward", "unknown remote"),
        ])

    def test_ii4_delete(self):
        def delete(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            rc, err = sc.push("--delete", "wtb")
            return rc, err, failed(("the remote branch is gone", sc.remote_sha("refs/heads/wtb")))

        self.row(SCRIPTS["pre-push"], {"delete current": (delete, "[delete]")}, [
            ('[ -n "$lref$lsha$rref$rsha" ] || return 0',
             '[ -n "$lref$lsha$rref$rsha" ] && [ "$lref" != "(delete)" ] || return 0', "delete current"),
        ])

    def test_ii2_branch(self):
        def current(t):
            return self.pushed(t).push("refs/heads/wtb")

        def head_other(t):
            return self.pushed(t).push("HEAD:other")

        def other_local(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "branch", "side")
            return sc.push("side")

        self.row(SCRIPTS["pre-push"], {"current": (current, None), "HEAD:other": (head_other, "[branch]"),
                              "other local branch": (other_local, "[branch]")}, [
            ('is_branch "$rref" && [', 'is_branch "$rref" && [ "$lref" = HEAD ] && [', "other local branch"),
        ])

    def test_ii2_same_name_tag(self):
        def tagged(push_arg):
            def case(t):
                sc = self.pushed(t)
                sc.git(sc.wt, "tag", "wtb")
                return sc.push(push_arg)
            return case

        self.row(SCRIPTS["pre-push"], {"HEAD": (tagged("HEAD"), None), "HEAD:other": (tagged("HEAD:other"), "[branch]")}, [
            ("head_ref=$(git symbolic-ref -q HEAD)", "head_ref=refs/heads/$(git symbolic-ref --short -q HEAD)", "HEAD"),
        ])

    def test_ii2_detached(self):
        def detached(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "checkout", "-q", "--detach")
            sc.commit(sc.wt, "d")
            return sc.push("HEAD:refs/heads/x")

        def detached_force(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "checkout", "-q", "--detach")
            return sc.force_back("HEAD:refs/heads/x")

        self.row(SCRIPTS["pre-push"], {"detached push": (detached, None), "detached force": (detached_force, "[fast-forward]")}, [
            ('if [ -n "$head_ref" ] && is_branch', "if true && is_branch", "detached push"),
            ('elif is_zero "$rsha"; then', 'elif is_zero "$rsha" || [ -z "$head_ref" ]; then', "detached force"),
        ])

    def test_ii1_main(self):
        def domain(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "checkout", "-q", "-b", "domain")
            return sc.push("domain")

        def from_main(t):
            sc = self.pushed(t)
            sc.commit(sc.repo, "on main")
            return sc.push("main", cwd=sc.repo)

        def from_detached(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "checkout", "-q", "--detach", "origin/main")
            sc.commit(sc.wt, "d")
            return sc.push("HEAD:refs/heads/main")

        self.row(SCRIPTS["pre-push"], {"domain": (domain, None), "from main": (from_main, "[main]"),
                              "from detached": (from_detached, "[main]")}, [
            ('if [ "$rref" = "$main_ref" ]; then', "if false; then", ("from main", "from detached")),
            ('if [ "$rref" = "$main_ref" ]; then', 'if case "$rref" in *main) true ;; *) false ;; esac; then', "domain"),
        ])

    def test_ii6_several_refs(self):
        def good_and_bad(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            before = sc.remote_sha("refs/heads/wtb")
            sc.commit(sc.wt, "c")
            rc, err = sc.push("wtb", "HEAD:other")
            return rc, err, failed(("a ref changed on the remote", sc.remote_sha("refs/heads/wtb") == before),
                                   ("the bad ref was created", sc.remote_sha("refs/heads/other") is None))

        self.row(SCRIPTS["pre-push"], {"one good one bad": (good_and_bad, "[branch]")}, [
            ("while IFS=' ' read -r", "cat | while IFS=' ' read -r", "one good one bad"),
        ])

    def test_ii7_tags(self):
        def new_tags(t):
            sc = self.pushed(t)
            sc.git(sc.wt, "tag", "t1")
            sc.git(sc.wt, "tag", "-a", "t2", "-m", "annotated")
            return sc.push("t1", "t2")

        def tag_back(t):
            sc = self.pushed(t)
            sc.commit(sc.wt, "c")
            sc.git(sc.wt, "tag", "t")
            self.assertEqual(sc.push("t")[0], 0)
            sc.git(sc.wt, "tag", "-f", "t", "HEAD~1")
            return sc.push("+refs/tags/t")

        self.row(SCRIPTS["pre-push"], {"new tags": (new_tags, None), "tag moved back": (tag_back, "[fast-forward]")}, [
            ('elif is_zero "$rsha"; then', 'elif is_zero "$rsha" || case "$rref" in refs/tags/*) true ;; *) false ;; esac; then',
             "tag moved back"),
        ])

    def test_ii8_empty_push(self):
        def up_to_date(t):
            sc = self.pushed(t)
            self.assertEqual(sc.push("wtb")[0], 0)
            self.assertEqual(len(sc.calls()), 1)
            rc, err = sc.push("wtb")
            return rc, err, failed(("the ratchet ran on an empty push", not sc.calls()))

        self.row(SCRIPTS["pre-push"], {"up to date": (up_to_date, None)}, [
            ('[ -n "$shas" ] || exit 0', '[ -n "$shas" ] || shas=$(git rev-parse HEAD)', "up to date"),
        ])


    def test_head_unreadable(self):
        def broken_head(t):
            sc = self.pushed(t)
            return sc.run_hook(sc.under_test("pre-push", t), env=sc.fake_git("symbolic-ref"))

        self.row(SCRIPTS["pre-push"], {"HEAD unreadable": (broken_head, "[head]")}, [("*) add head", "*) ;; x) add head", "HEAD unreadable")])


class PrePushRatchet(Base):
    """II9 with the stub ratchet on the scratch's origin/main."""

    def setup_two(self, t, files=None):
        sc = self.scratch(files)
        sc.direct("pre-push", t)
        c1 = sc.commit(sc.wt, "c1", rev=True)
        sc.commit(sc.wt, "c2")
        return sc, c1

    def test_ii9_ratchet(self):
        def recorded(t):
            sc, c1 = self.setup_two(t)
            sc.git(sc.wt, "tag", "tt", "HEAD~1")
            rc, err = sc.push("HEAD~1:refs/heads/wtb", "tt")
            calls = sc.calls()
            return rc, err, failed(("ratchet calls %r, not just --rev of the line" % calls, calls == ["--rev " + c1]))

        def finding(t):
            return self.setup_two(t)[0].push("wtb", env={"STUB_RATCHET_EXIT": "1"})

        self.row(SCRIPTS["pre-push"], {"exit 0, --rev of the line": (recorded, None), "exit 1": (finding, "finding")}, [
            ('--rev "$s" >&2; rc=$?', '--rev "$s" >&2 || true; rc=$?', "exit 1"),
            ('--rev "$s"', '--rev "$(git rev-parse HEAD)"', "exit 0, --rev of the line"),
        ])

    def test_ii9_exit_mapping(self):
        def stub_exit(code):
            return lambda t: self.setup_two(t)[0].push("wtb", env={"STUB_RATCHET_EXIT": code})

        self.row(SCRIPTS["pre-push"], {"exit 0": (stub_exit("0"), None), "exit 2": (stub_exit("2"), "usage"),
                              "exit 3": (stub_exit("3"), "error: the ratchet could not judge")}, [
            ("    0) ;;", "    0 | 2 | 3) ;;", "exit 2"),
            ("    0) ;;", "    0 | 2 | 3) ;;", "exit 3"),
        ])

    def test_ii9_interpreter_and_read(self):
        def no_python(t):
            sc = self.setup_two(t)[0]
            rc, err = sc.push("wtb", env=sc.fake("python3", "#!/bin/sh\nexit 1\n"))
            return rc, err, failed(("no python3 warning", "cannot start here" in err), ("the ratchet ran", not sc.calls()))

        def no_ratchet_on_main(t):
            return self.setup_two(t, {RATCHET: None})[0].push("wtb")

        def read_fails(t):
            sc = self.setup_two(t)[0]
            return sc.run_hook(sc.under_test("pre-push", t), env=sc.fake_git("cat-file"))

        self.row(SCRIPTS["pre-push"], {"python3 cannot start": (no_python, None),
                              "no ratchet on origin/main": (no_ratchet_on_main, "cannot read"),
                              "read fails": (read_fails, "cannot read")}, [
            ('$remedy" >&2', '$remedy" >&2; exit 1', "python3 cannot start"),
            ('copy_failed() { add ratchet "error: $1; refusing to push unjudged"; flush; }', "copy_failed() { exit 0; }",
             ("no ratchet on origin/main", "read fails")),
            ('>"$tmp/$p" || copy_failed "cannot read $commit:$p"', '>"$tmp/$p" || true', ("no ratchet on origin/main", "read fails")),
        ])

    def test_ii9_real_ratchet_real_call_shape(self):  # #1 / #11 / #14: the hook's own call, the real ratchet
        real = read(os.path.join(TOP, RATCHET))

        def case(finding):
            def run(t):
                sc = self.scratch({RATCHET: real, ALLOW: "# header\n"})
                sc.commit(sc.wt, "c", {"a.md": LINE + "\n" if finding else "ok\n"})
                sc.write(sc.wt, {"random.py": "raise SystemExit(0)\n", "shutil.py": "raise SystemExit(0)\n"})  # untracked, in the hook's cwd
                # ... and on PYTHONPATH: the path launch puts the script's directory, not the cwd, first on sys.path without -I
                rc, err = sc.run_hook(sc.under_test("pre-push", t), env={"PYTHONPATH": sc.wt})
                return rc, err, failed(("the ratchet's report is not on stderr", not finding or "new untagged browser mention" in err))
            return run

        self.row(SCRIPTS["pre-push"], {"clean": (case(False), None), "finding": (case(True), "finding")}, [
            ('"$py" -I "$tmp/.claude', '"$py" "$tmp/.claude', "finding"), ('--rev "$s" >&2;', '--rev "$s";', "finding")])

    def test_q3_ratchet_read_from_the_pinned_commit(self):  # PM 1202 Q3
        def case(pin):
            def run(t):
                sc = self.scratch()
                sc.direct("pre-push", t)
                x = sc.commit(sc.wt, "x", {RATCHET: "import sys\nsys.exit(1)\n"}, rev=True)
                return sc.push("wtb", env={"ELIDEX_GITHOOKS_COMMIT": x} if pin else None)
            return run

        self.row(SCRIPTS["pre-push"], {"unset: origin/main's ratchet": (case(False), None), "pinned: that commit's ratchet": (case(True), "finding")}, [
            ("commit=${ELIDEX_GITHOOKS_COMMIT:-}", "commit=", "pinned: that commit's ratchet")])



class PreCommit(Base):
    """VI1-VI5, D7, D10: the script under test as the hook, real commits in the main worktree
    (a plain commit there hands the hook the relative GIT_INDEX_FILE)."""

    def repo(self, t):
        sc = self.scratch()
        sc.direct("pre-commit", t)
        return sc

    def staged(self, t, files, after=None, env=None):
        sc = self.repo(t)
        sc.write(sc.repo, files)
        sc.git(sc.repo, "add", "-A")
        if after:
            sc.write(sc.repo, after)
        return sc.commit_rc(cwd=sc.repo, env=env)

    def test_vi1_index(self):
        cases = {"blob formatted, file not": (lambda t: self.staged(t, {"b.rs": GOOD}, {"b.rs": BAD}), None),
                 "blob not formatted, file is": (lambda t: self.staged(t, {"b.rs": BAD}, {"b.rs": GOOD}), "b.rs")}
        self.row(SCRIPTS["pre-commit"], cases, [
            ('git show ":0:$f" >"$tmp/blob"', 'cat "$top/$f" >"$tmp/blob"', tuple(cases))])

    def test_vi1_temp_index(self):
        def pathspec(t):
            sc = self.repo(t)
            sc.write(sc.repo, {"b.rs": BAD})
            sc.git(sc.repo, "add", "b.rs")
            sc.write(sc.repo, {"src/a.rs": "fn other() {}\n"})
            return sc.commit_rc("src/a.rs", cwd=sc.repo)

        def all_flag(t):
            sc = self.repo(t)
            sc.write(sc.repo, {"src/a.rs": BAD})
            return sc.commit_rc("-a", cwd=sc.repo)

        old = '''case "${GIT_INDEX_FILE-}" in '' | /*) ;; *) GIT_INDEX_FILE="$PWD/$GIT_INDEX_FILE"; export GIT_INDEX_FILE ;; esac'''
        self.row(SCRIPTS["pre-commit"], {"commit <path>": (pathspec, None), "commit -a": (all_flag, "src/a.rs")}, [
            (old, "unset GIT_INDEX_FILE", ("commit <path>", "commit -a"))])

    def test_d7_stdin_check(self):
        self.row(SCRIPTS["pre-commit"], {"unformatted blob": (lambda t: self.staged(t, {"b.rs": BAD}), "b.rs")}, [
            ('elif ! cmp -s "$tmp/blob" "$tmp/out"; then',
             'elif ! rustfmt --check --config-path "$tmp/cfg" <"$tmp/blob" >/dev/null 2>&1; then', "unformatted blob")])

    def test_vi2_acmr(self):
        lines = "".join("fn f%d() {}\n" % i for i in range(12))

        def delete(t):
            sc = self.repo(t)
            sc.write(sc.repo, {"old.rs": BAD})
            sc.git(sc.repo, "add", "old.rs")
            sc.commit(sc.repo, "unformatted", None, "--no-verify")
            sc.git(sc.repo, "rm", "-q", "old.rs")
            return sc.commit_rc(cwd=sc.repo)

        def rename(t):
            sc = self.repo(t)
            sc.commit(sc.repo, "c", {"c.rs": lines})
            sc.git(sc.repo, "mv", "c.rs", "d.rs")
            sc.write(sc.repo, {"d.rs": lines.replace("fn f11() {}", "fn f11(){}")})
            sc.git(sc.repo, "add", "d.rs")
            self.assertIn("R", sc.git(sc.repo, "diff", "--cached", "--name-status"))
            return sc.commit_rc(cwd=sc.repo)

        self.row(SCRIPTS["pre-commit"], {"delete unformatted": (delete, None), "rename + bad": (rename, "d.rs")}, [
            ("--diff-filter=ACMRT", "--diff-filter=ACM", "rename + bad")])

    def test_c9_stage_looking_name(self):  # `:1:x.rs` would be stage 1 of x.rs
        cases = {"1:x.rs formatted": (lambda t: self.staged(t, {"1:x.rs": GOOD}), None), "1:x.rs unformatted": (lambda t: self.staged(t, {"1:x.rs": BAD}), "1:x.rs")}
        self.row(SCRIPTS["pre-commit"], cases, [('git show ":0:$f"', 'git show ":$f"', "1:x.rs formatted")])

    def test_vi2_entry_modes(self):  # PM 1202 Q2: a staged .rs entry that is not a regular file is rejected, named with its mode
        def link(sc, path, target="x.rs\n"):
            if os.path.lexists(os.path.join(sc.repo, path)):
                os.remove(os.path.join(sc.repo, path))
            os.symlink(target, os.path.join(sc.repo, path))
            sc.git(sc.repo, "add", path)

        def new_link(t):
            sc = self.repo(t)
            link(sc, "l.rs")
            return sc.commit_rc(cwd=sc.repo)

        def file_to_link(t):
            sc = self.repo(t)
            link(sc, "src/a.rs")
            return sc.commit_rc(cwd=sc.repo)

        def link_to_bad_file(t):
            sc = self.repo(t)
            link(sc, "l.rs")
            sc.commit(sc.repo, "link", None, "--no-verify")
            os.remove(os.path.join(sc.repo, "l.rs"))
            return self.staged_on(sc, {"l.rs": BAD})

        def link_opt_out(t):  # VI3's opt-out skips formatting only, not the mode rule
            sc = self.repo(t)
            link(sc, "l.rs")
            return sc.commit_rc(cwd=sc.repo, env={"ELIDEX_FMT_OK": sc.git(sc.repo, "write-tree")})

        self.row(SCRIPTS["pre-commit"], {"new symlink": (new_link, "l.rs (staged mode 120000"), "file to symlink": (file_to_link, "src/a.rs (staged mode 120000"),
                                "symlink to unformatted file": (link_to_bad_file, "l.rs"),
                                "symlink under opt-out": (link_opt_out, "l.rs (staged mode 120000")}, [
            ("100644 | 100755) printf", "*) printf", ("new symlink", "file to symlink", "symlink under opt-out")),
            ("--diff-filter=ACMRT", "--diff-filter=ACMR", "symlink to unformatted file"),
            (': >"$tmp/names" # the opt-out', 'exit 0 #', "symlink under opt-out")])

    def staged_on(self, sc, files):
        sc.write(sc.repo, files)
        sc.git(sc.repo, "add", "-A")
        return sc.commit_rc(cwd=sc.repo)

    def test_vi3_opt_out(self):
        def opt(value):
            def case(t):
                sc = self.repo(t)
                sc.write(sc.repo, {"b.rs": BAD})
                sc.git(sc.repo, "add", "b.rs")
                tree = sc.git(sc.repo, "write-tree")
                if value == "stale":
                    sc.write(sc.repo, {"b.rs": BAD + "fn g(){}\n"})
                    sc.git(sc.repo, "add", "b.rs")
                rc, err = sc.commit_rc(cwd=sc.repo, env={"ELIDEX_FMT_OK": tree if value != "1" else "1"})
                return rc, err, failed(("no 'is skipped' notice", value != "tree" or "is skipped" in err),
                                       ("a matching opt-out also prints the mismatch note", value != "tree" or "is not the staged tree" not in err))
            return case

        self.row(SCRIPTS["pre-commit"], {"staged tree": (opt("tree"), None), "ELIDEX_FMT_OK=1": (opt("1"), "b.rs"),
                                "tree before re-stage": (opt("stale"), "b.rs")}, [
            ('[ "$ELIDEX_FMT_OK" = "$tree" ]', "true", ("ELIDEX_FMT_OK=1", "tree before re-stage")),
            ("tree=$(git write-tree)", "tree=$(git rev-parse 'HEAD^{tree}')", "staged tree"),
            ('  else\n    echo "elidex pre-commit: note: ELIDEX_FMT_OK=$ELIDEX_FMT_OK is not', '  fi; if true; then\n    echo "elidex pre-commit: note: ELIDEX_FMT_OK=$ELIDEX_FMT_OK is not', "staged tree"),
        ])

    def test_vi4_config(self):
        def async_fn(t):
            sc = self.repo(t)
            sc.write(sc.repo, {"b.rs": "async fn f() {}\n"})
            sc.git(sc.repo, "add", "b.rs")
            os.remove(os.path.join(sc.repo, ".rustfmt.toml"))
            return sc.commit_rc(cwd=sc.repo)

        def edition_2018(t):
            return self.staged(t, {".rustfmt.toml": 'edition = "2018"\n', "b.rs": EDITION_2018_ONLY})

        def no_config(t):
            sc = self.repo(t)
            sc.write(sc.repo, {"b.rs": GOOD})
            sc.git(sc.repo, "add", "b.rs")
            sc.git(sc.repo, "rm", "-q", "--cached", ".rustfmt.toml")
            return sc.commit_rc(cwd=sc.repo)

        self.row(SCRIPTS["pre-commit"], {"staged 2021 + async fn": (async_fn, None), "staged 2018": (edition_2018, None),
                                "config removed from the index": (no_config, "no staged .rustfmt.toml")}, [
            ('--config-path "$tmp/cfg"', '--config-path "$top"', "staged 2021 + async fn"),
            ('--config-path "$tmp/cfg"', '--edition 2021 --config-path "$tmp/cfg"', "staged 2018"),
        ])

    def test_vi5_conflicted_merge(self):
        def merge(t):
            sc = self.repo(t)
            sc.git(sc.repo, "checkout", "-q", "-b", "side")
            sc.commit(sc.repo, "side", {"src/a.rs": "fn main() {\n    side();\n}\n"})
            sc.git(sc.repo, "checkout", "-q", "main")
            sc.commit(sc.repo, "mainline", {"src/a.rs": "fn main() {\n    mainline();\n}\n"})
            self.assertNotEqual(sc.run(["git", "merge", "-q", "side"], cwd=sc.repo)[0], 0)
            sc.write(sc.repo, {"src/a.rs": BAD})
            sc.git(sc.repo, "add", "src/a.rs")
            return sc.run(["git", "commit", "-q", "--no-edit"], cwd=sc.repo)

        self.row(SCRIPTS["pre-commit"], {"conflict resolved unformatted": (merge, "src/a.rs")}, [
            ('[ -s "$tmp/names" ] || [ -n "$bad" ] || exit 0', '[ -s "$tmp/names" ] && ! git rev-parse -q --verify MERGE_HEAD >/dev/null || exit 0',
             "conflict resolved unformatted")])

    def test_d10_rustfmt_env(self):
        def broken(t):
            rc, err = self.staged(t, {"b.rs": BAD}, env={"STUB_RUSTFMT_BROKEN": "1"})
            return rc, err, failed(("no 'rustfmt cannot start' notice", "rustfmt cannot start" in err))

        self.row(SCRIPTS["pre-commit"], {"rustfmt cannot start": (broken, None),
                                "unparsable blob": (lambda t: self.staged(t, {"b.rs": UNPARSABLE}), "cannot parse it: error: this file contains an unclosed delimiter")}, [
            ('2>"$tmp/err"; then', '2>"$tmp/err"; then exit 0;', "unparsable blob"),
            ("""grep -m1 '^error' "$tmp/err" || grep -v '^[[:space:]]*$' "$tmp/err" | tail -n 1""", 'tail -n 1 "$tmp/err"', "unparsable blob")])


if __name__ == "__main__":
    unittest.main()
