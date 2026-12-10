"""Reader and CI-wiring pins (R1-R9, N4-N8, ...) for scripts/python-suites.sh, and the
`ci-result` pins (C1-C5: the aggregate job "CI result" exists, `needs:` every other job, runs
`if: always()`, and its verdict step is not masked).

Reads `.github/workflows/ci.yml` through the text reader and `mise.toml` through the `tomllib`
reader in `python_suites_readers.py`; fixtures for them are below. N4-N8 are the pins of the
python-pin PR-1 plan (docs/plans/2026-10-python-pin-pr1-tests.md, 6.2): N4 replaces Q7,
N5 replaces R2, N7 / N8 restate Q4 / M1-M3 over parsed data.
"""

from __future__ import annotations

import tomllib
import unittest

from python_suites_fixtures import REPO
from python_suites_readers import (
    FILTER_FILE,
    GATES,
    UNGATED,
    ReaderError,
    Workflow,
    driver_step_index,
    e4_problems,
    gate_problems,
    job_key_problems,
    mise_problems,
    setup_problems,
    tools_problems,
    trigger_problems,
)

# Reader fixtures.

ON_OK = "on:\n  push:\n    branches: [main]\n  pull_request:\n    branches: [main]\n"
CHECK_JOB = (
    "  check:\n"
    "    needs: changes\n"
    "    if: needs.changes.outputs.rust == 'true' || github.event_name == 'push'\n"
    "    runs-on: ubuntu-latest\n"
    "    steps:\n"
    "      - run: cargo check\n"
)
TOOLS_HEAD = (
    "  tools:\n"
    "    runs-on: ubuntu-24.04\n"
)
TOOLS_SETUP = (
    "      - uses: actions/setup-python@v6\n"
    "        with:\n"
    "          python-version-file: .tool-versions\n"
)
TOOLS_STEPS = (
    "    steps:\n"
    "      - uses: actions/checkout@v6\n"
    + TOOLS_SETUP
    + "      - name: Run the Python suites\n"
    "        run: bash scripts/python-suites.sh\n"
)


def workflow(tools=None, on=ON_OK, after="", top=""):
    tools = TOOLS_HEAD + TOOLS_STEPS if tools is None else tools
    return "name: CI\n\n" + on + top + "\njobs:\n" + CHECK_JOB + "\n" + tools + after


def tools_with(extra_job_lines="", step=None):
    """The good tools job, with extra job-level lines and/or a replaced driver step."""
    steps = TOOLS_STEPS
    if step is not None:
        steps = steps.replace("      - name: Run the Python suites\n        run: bash scripts/python-suites.sh\n", step)
    return TOOLS_HEAD + extra_job_lines + steps


def mise_fixture(
    ci='depends = ["ci-gated", "trip-wires", "tools-test"]',
    tt='run = "bash scripts/python-suites.sh"',
    extra="",
    wrap='run = "bash scripts/ci-lock.sh mise run ci-run"',
    full='env = { ELIDEX_CI_SCOPE = "full" }\nrun = "bash scripts/ci-lock.sh mise run ci-run"',
    gated='run = "bash scripts/ci-scope.sh"',
    rust='depends = ["check"]\nwait_for = ["deny"]\nrun = "bash scripts/ci-sweep.sh"',
    minv='min_version = "2026.12.5"\n',
):
    """`wrap` is the body of `[tasks.ci]` (the lock wrapper), `ci` that of `[tasks.ci-run]`, `full` /
    `gated` / `rust` those of `[tasks.ci-full]` / `[tasks.ci-gated]` / `[tasks.ci-rust]`, `minv` the
    top-level `min_version` line."""
    return (
        minv
        + '[tasks.check]\nrun = "cargo check"\n\n[tasks.ci]\ndescription = "all"\n'
        + wrap
        + '\n\n[tasks.ci-full]\ndescription = "full"\n'
        + full
        + '\n\n[tasks.ci-run]\ndescription = "graph"\n'
        + ci
        + '\n\n[tasks.ci-gated]\ndescription = "gated"\n'
        + gated
        + '\n\n[tasks.ci-rust]\ndescription = "rust"\n'
        + rust
        + "\n\n[tasks.tools-test]\ndescription = \"suites\"\n"
        + tt
        + "\n"
        + extra
    )


class TestReaderPins(unittest.TestCase):
    def assertReaderRed(self, fn, text, lineno=None):
        with self.assertRaises(ReaderError) as cm:
            fn(text)
        if lineno is not None:
            self.assertEqual(cm.exception.lineno, lineno, str(cm.exception))
        return cm.exception

    @staticmethod
    def line_of(text, needle):
        for n, l in enumerate(text.splitlines(), 1):
            if needle in l:
                return n
        raise AssertionError(needle)

    def tools_job(self, text):
        job = Workflow(text).job("tools")
        assert job is not None
        return job

    def setup(self, text):
        job = self.tools_job(text)
        return setup_problems(job, driver_step_index(job))

    # Live files.

    def test_Q4_live_mise_toml(self):
        self.assertEqual(mise_problems((REPO / "mise.toml").read_text(encoding="utf-8")), [])
        # Red leg: a wrong `run` string is refused, with the reader's own text.
        self.assertEqual(
            mise_problems(mise_fixture(tt='run = "true"')),
            ["[tasks.tools-test].run is not the string 'bash scripts/python-suites.sh'"],
        )

    def test_Q6_Q7_Q8_live_ci_yml(self):
        text = (REPO / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        self.assertEqual(tools_problems(text), [])

    def test_Q6_driver_step_required(self):
        empty = TOOLS_HEAD + "    steps:\n      - uses: actions/checkout@v6\n"
        self.assertIn("no run: step executes the driver", tools_problems(workflow(empty)))
        self.assertEqual(tools_problems(workflow()), [])

    def test_N4_one_setup_step_reads_only_the_pin_file(self):
        good = workflow()
        self.assertEqual(self.setup(good), [])
        setup = TOOLS_SETUP
        driver = "      - name: Run the Python suites\n        run: bash scripts/python-suites.sh\n"

        def with_steps(steps):
            return workflow(TOOLS_HEAD + "    steps:\n" + steps)

        checkout = "      - uses: actions/checkout@v6\n"
        file_key = "          python-version-file: .tool-versions\n"
        # Each variant is red, with its own message (E20).
        one_key = ["the actions/setup-python `with` is not exactly the one key python-version-file"]
        self.assertEqual(self.setup(good.replace(file_key, file_key + "          python-version: '3.12'\n")), one_key)
        self.assertEqual(self.setup(good.replace(file_key, "          python-version: '3.15.2'\n")), one_key)
        self.assertEqual(self.setup(good.replace(file_key, file_key + "          check-latest: true\n")), one_key)
        not_file = ["python-version-file is not exactly the scalar .tool-versions"]
        self.assertEqual(self.setup(good.replace(".tool-versions\n", ".python-version\n", 1)), not_file)
        self.assertEqual(self.setup(good.replace(".tool-versions\n", "./.tool-versions\n", 1)), not_file)
        self.assertEqual(self.setup(good.replace(".tool-versions\n", "${{ matrix.python-version }}\n", 1)), not_file)
        # Quoting a scalar changes nothing about its value.
        self.assertEqual(self.setup(good.replace(".tool-versions\n", "'.tool-versions'\n", 1)), [])
        # A block scalar is another spelling.
        self.assertEqual(self.setup(good.replace(file_key, "          python-version-file: |\n            .tool-versions\n")), not_file)
        keys = self.setup(good.replace("      - uses: actions/setup-python@v6\n", "      - uses: actions/setup-python@v6\n        if: always()\n"))
        self.assertEqual(len(keys), 1, keys)
        self.assertIn("keys outside", keys[0])
        second = "2 actions/setup-python steps: exactly one is allowed (a second is a second spelling of the interpreter)"
        before = with_steps(checkout + setup + setup + driver)
        after = with_steps(checkout + setup + driver + setup)
        self.assertEqual(self.setup(before), [second])
        self.assertEqual(self.setup(after), [second])
        self.assertEqual(self.setup(with_steps(checkout + driver + setup)), ["the actions/setup-python step does not precede the driver step"])
        self.assertEqual(self.setup(with_steps(checkout + driver)), ["no actions/setup-python step in the job"])
        self.assertEqual(self.setup(good.replace("ubuntu-24.04", "ubuntu-latest")), ["runs-on is not exactly ubuntu-24.04"])
        # F13: the count is case-insensitive on owner/repo.
        shouting = "      - uses: Actions/Setup-Python@v7\n        with:\n          python-version-file: .tool-versions\n"
        self.assertEqual(self.setup(with_steps(checkout + setup + shouting + driver)), [second])
        # F13: every step before the driver is scanned for what could change the pin or the interpreter.
        def pre(step):
            return self.setup(with_steps(checkout + step + setup + driver))

        def run(cmd):
            return "      - run: %s\n" % cmd

        self.assertEqual(pre(run("echo hi")), [])
        for cmd, marker in (
            ("echo 'python 3.12.0' > .tool-versions", ".tool-versions"),
            ("echo /opt/bin >> $GITHUB_PATH", "GITHUB_PATH"),
            ("echo X=1 >> \"$GITHUB_ENV\"", "GITHUB_ENV"),
        ):
            got = pre(run(cmd))
            self.assertEqual(len(got), 1, got)
            self.assertIn("naming " + marker, got[0])
        late = self.setup(with_steps(checkout + setup + run("echo > .tool-versions") + driver))
        self.assertEqual(len(late), 1, late)
        got = pre("      - uses: some/other-action@v1\n")
        self.assertEqual(len(got), 1, got)
        self.assertIn("only checkout and setup-python may precede", got[0])
        self.assertEqual(pre("      - uses: Actions/Checkout@v6\n"), [])
        # Through the whole job reader too (the reader is wired into tools_problems).
        for text in (before, after, with_steps(checkout + run("echo > .tool-versions") + setup + driver), good.replace("ubuntu-24.04", "ubuntu-latest")):
            self.assertTrue(tools_problems(text), text)
        self.assertEqual(tools_problems(good), [])

    def test_Q8_present_ungated_and_trigger(self):
        self.assertEqual(job_key_problems(self.tools_job(workflow())), [])
        # Negative control on the fixture copy of `check`'s gating: the allowlist refuses it.
        refused = " ".join(job_key_problems(Workflow(workflow()).job("check")))
        self.assertIn("'needs'", refused)
        self.assertIn("'if'", refused)
        self.assertIn("tools job absent or empty", tools_problems(workflow(tools="")))
        gated_new_output = workflow(tools_with("    needs: changes\n    if: needs.changes.outputs.tools == 'true'\n"))
        problems = tools_problems(gated_new_output)
        self.assertIn("job key 'if' is not in the tools-job allowlist", problems)
        self.assertIn("job key 'needs' is not in the tools-job allowlist", problems)
        # Both triggers are read: green when each is exactly `branches: [main]`.
        self.assertEqual(trigger_problems(Workflow(workflow()).on()), [])
        ok = "    branches: [main]\n"
        bad_keys = ("    branches: [main]\n    paths: ['crates/**']\n", "    branches: [main]\n    paths-ignore: ['docs/**']\n")
        bad_branches = ("    branches: [main, dev]\n", "    branches: [dev]\n")
        for trig, other in (("pull_request", "push"), ("push", "pull_request")):
            cases = [(bad, "%s keys are not exactly branches" % trig) for bad in bad_keys]
            cases += [(bad, "%s branches is not exactly [main]" % trig) for bad in bad_branches]
            for bad, want in cases:
                on = "on:\n  %s:\n%s  %s:\n%s" % (trig, bad, other, ok)
                self.assertEqual(trigger_problems(Workflow(workflow(on=on)).on()), [want], on)
            lone = "on:\n  %s:\n%s" % (trig, ok)
            self.assertEqual(trigger_problems(Workflow(workflow(on=lone)).on()), ["on: has no %s mapping" % other], lone)

    # R-rows.

    def test_R1_keys_recognised_in_any_quoting(self):
        for line, key in (('    "needs": changes\n', "needs"), ("    'if': x\n", "if")):
            self.assertEqual(
                job_key_problems(self.tools_job(workflow(tools_with(line)))),
                ["job key %r is not in the tools-job allowlist" % key],
                line,
            )

    def test_R1_keys_differing_only_in_quoting_are_duplicates(self):
        dup_job = workflow(after='\n  "tools":\n    runs-on: ubuntu-24.04\n')
        self.assertReaderRed(Workflow, dup_job, self.line_of(dup_job, '"tools":'))
        dup_on = workflow(on=ON_OK + '  "pull_request":\n    branches: [main]\n')
        self.assertReaderRed(lambda t: Workflow(t).on(), dup_on, self.line_of(dup_on, '"pull_request":'))
        dup_key = workflow(tools_with("    timeout-minutes: 5\n    \"timeout-minutes\": 6\n"))
        self.assertReaderRed(self.tools_job, dup_key, self.line_of(dup_key, '"timeout-minutes":'))

    def test_N5_modelled_values_read_correctly(self):
        self.assertEqual(list(Workflow(workflow()).on()["pull_request"]["branches"]), ["main"])
        job = self.tools_job(workflow())
        self.assertEqual(str(job["steps"][1]["with"]["python-version-file"]), ".tool-versions")
        self.assertEqual(list(job["steps"][1]["with"]), ["python-version-file"])

    def test_N6_strategy_is_a_job_key_red(self):
        planted = "    strategy:\n      matrix:\n        python-version: ['3.15.2']\n"
        job = self.tools_job(workflow(tools_with(planted)))
        self.assertEqual(job_key_problems(job), ["job key 'strategy' is not in the tools-job allowlist"])
        self.assertIn("job key 'strategy' is not in the tools-job allowlist", tools_problems(workflow(tools_with(planted))))

    def test_R3_value_position_constructs_are_red(self):
        for line in ("    env: {a: 1}\n", "    timeout-minutes: &x 10\n", "    runs-on: *x\n"):
            text = workflow(tools_with(line).replace("    runs-on: ubuntu-24.04\n", "", 1 if "runs-on" in line else 0))
            self.assertReaderRed(self.tools_job, text, self.line_of(text, line.strip()))

    def test_R4_key_position_constructs_are_red(self):
        for line in ("    &a needs: x\n", "    !!str needs: x\n", "    ? needs\n"):
            text = workflow(tools_with(line))
            self.assertReaderRed(self.tools_job, text, self.line_of(text, line.strip()))

    def test_R5_merge_keys_are_red(self):
        for line in ("    <<: *x\n", "    <<: {needs: changes}\n"):
            text = workflow(tools_with(line))
            self.assertReaderRed(self.tools_job, text, self.line_of(text, line.strip()))

    def test_R6_multi_line_flow_sequence_is_red(self):
        on = "on:\n  pull_request:\n    branches: [main,\n      dev]\n"
        text = workflow(on=on)
        self.assertReaderRed(lambda t: Workflow(t).on(), text, self.line_of(text, "[main,"))

    def test_R7_comments_are_neither_values_nor_keys(self):
        trailing_comment = self.tools_job(workflow(tools_with("    needs: changes # x\n")))
        self.assertEqual(job_key_problems(trailing_comment), ["job key 'needs' is not in the tools-job allowlist"])
        self.assertEqual(str(trailing_comment["needs"]), "changes")
        self.assertEqual(job_key_problems(self.tools_job(workflow(tools_with("    # needs: changes\n")))), [])
        hdr = workflow(tools_with().replace("  tools:\n", "  tools: # c\n"))
        self.assertEqual(tools_problems(hdr), [])
        trailing = workflow(tools_with().replace("run: bash scripts/python-suites.sh\n", "run: bash scripts/python-suites.sh # c\n"))
        self.assertIsNotNone(driver_step_index(self.tools_job(trailing)))

    def test_R8_block_scalars(self):
        for header in ("|", ">", "|-", ">-", "|+"):
            step = (
                "      - name: Run the Python suites\n"
                "        run: bash scripts/python-suites.sh\n"
                "      - name: listing\n"
                "        run: %s\n"
                "          ls *.py\n"
                "          needs: x\n" % header
            )
            job = self.tools_job(workflow(tools_with(step=step)))
            self.assertEqual(job_key_problems(job), [], header)
            self.assertIn("needs: x", str(job["steps"][3]["run"]))
            self.assertEqual(tools_problems(workflow(tools_with(step=step))), [], header)
        bad = workflow(tools_with(step="      - run: |9x\n          ls\n"))
        self.assertReaderRed(self.tools_job, bad, self.line_of(bad, "|9x"))

    def test_R9_region_bounded_by_the_next_job(self):
        bare = TOOLS_HEAD + "    steps:\n      - uses: actions/checkout@v6\n"
        nxt = (
            "  other:\n"
            "    needs: tools\n"
            "    steps:\n"
            "      - uses: actions/setup-python@v6\n"
            "        with:\n"
            "          python-version-file: .tool-versions\n"
            "      - run: bash scripts/python-suites.sh\n"
        )
        job = self.tools_job(workflow(bare, after=nxt))
        self.assertEqual(job_key_problems(job), [])
        self.assertIsNone(driver_step_index(job))
        self.assertTrue(setup_problems(job, driver_step_index(job)))
        commented = workflow(TOOLS_HEAD + "  # a two-space comment inside tools\n" + TOOLS_STEPS)
        self.assertEqual(tools_problems(commented), [])

    # D1.

    def test_D1_driver_is_the_command_and_unmasked(self):
        def credited(step=None, job_lines=""):
            return driver_step_index(self.tools_job(workflow(tools_with(job_lines, step=step)))) is not None

        for run in ("bash scripts/python-suites.sh", "scripts/python-suites.sh", "mise run tools-test"):
            self.assertTrue(credited("      - run: %s\n" % run), run)
        for run in (
            "echo scripts/python-suites.sh",
            "bash scripts/python-suites.sh || true",
            "bash scripts/python-suites.sh; true",
        ):
            self.assertFalse(credited("      - run: %s\n" % run), run)
        self.assertFalse(credited("      - env:\n          DRIVER: scripts/python-suites.sh\n"))
        self.assertFalse(credited("      - run: bash scripts/python-suites.sh\n        continue-on-error: true\n"))
        self.assertFalse(credited(job_lines="    continue-on-error: true\n"))
        # The driver step's keys are an allowlist too: any key outside it refuses the credit.
        drv = "      - run: bash scripts/python-suites.sh\n"
        for key in (
            "env:\n          PYTHONPATH: x",
            "env:\n          BASH_ENV: x",
            "shell: sh",
            "if: always()",
            "working-directory: x",
            "some-future-key: x",
        ):
            self.assertFalse(credited(drv + "        %s\n" % key), key)
        for key in ("name: x", "id: x", "timeout-minutes: 5"):
            self.assertTrue(credited(drv + "        %s\n" % key), key)
        # The job's keys are an allowlist: any key outside it refuses the credit, named or not.
        for lines in (
            "    defaults:\n      run:\n        shell: sh\n",
            "    env:\n      PYTHONPATH: x\n",
            "    needs: changes\n",
            "    if: always()\n",
            "    some-future-key: x\n",
        ):
            self.assertFalse(credited(job_lines=lines), lines)
            self.assertTrue(job_key_problems(self.tools_job(workflow(tools_with(lines)))), lines)

    def test_D1_workflow_keys_and_env_are_allowlists(self):
        # The real ci.yml is green (its workflow-level env is CARGO_*).
        live = (REPO / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        self.assertEqual(tools_problems(live), [])
        self.assertTrue(Workflow(live).env())
        for key in ("BASH_ENV", "ENV", "SHELLOPTS", "BASHOPTS", "PATH", "PYTHONPATH", "PYTHONSTARTUP", "HTTP_PROXY", "http_proxy"):
            text = workflow(top="\nenv:\n  CARGO_TERM_COLOR: always\n  %s: x\n" % key)
            self.assertIn("workflow env key %r is not in the allowlist" % key, tools_problems(text), key)
        # Allowed keys alone are green; a workflow key outside the allowlist is red.
        self.assertEqual(tools_problems(workflow(top="\nenv:\n  CARGO_TERM_COLOR: always\n")), [])
        for top in ("\ndefaults:\n  run:\n    shell: sh\n", "\nsome-future-key: x\n"):
            self.assertReaderRed(tools_problems, workflow(top=top))

    # N7 / N8: `mise.toml` over parsed data.

    def test_N7_mise_toml_asserted_over_parsed_data(self):
        self.assertEqual(mise_problems(mise_fixture()), [])
        outside = "[tasks.tools-test] has key %r outside ['description', 'run']"
        # A denylist of two keys, or a text grep, would pass these.
        for line, key in (
            ('sources = ["scripts/**"]', "sources"),
            ('outputs = ["x"]', "outputs"),
            ('env = { X = "1" }', "env"),
            ('dir = "scripts"', "dir"),
            ('some_future_key = "x"', "some_future_key"),
        ):
            tt = 'run = "bash scripts/python-suites.sh"\n' + line
            self.assertEqual(mise_problems(mise_fixture(tt=tt)), [outside % key], line)
        want_deps = '[tasks.ci-run].depends is not a list of strings containing "tools-test", "trip-wires", "ci-gated"'
        for ci in (
            'depends = ["check"]',
            "depends = { a = 1 }",
            'depends = "tools-test"',
            'depends = [1, "tools-test"]',
            'depends = ["trip-wires", "tools-test"]',  # the gated half's entry is required too
            'depends = ["ci-gated", "tools-test"]',  # and trip-wires
            'depends = ["ci-gated", "trip-wires"]',  # and tools-test
        ):
            self.assertEqual(mise_problems(mise_fixture(ci=ci)), [want_deps], ci)
        # (f) a key outside the allowlist of the graph task.
        self.assertEqual(
            mise_problems(mise_fixture(ci='depends = ["ci-gated", "trip-wires", "tools-test"]\nsome_future_key = 1')),
            ["[tasks.ci-run] has key 'some_future_key' outside ['depends', 'description', 'hide']"],
        )
        # (e) tools-test in depends_post instead of depends is red twice: the key is outside the allowlist (the
        # sweep is no longer a task after the graph), and `depends` lacks it.
        self.assertEqual(
            mise_problems(mise_fixture(ci='depends = ["check"]\ndepends_post = ["tools-test"]')),
            ["[tasks.ci-run] has key 'depends_post' outside ['depends', 'description', 'hide']", want_deps],
        )
        # Green: with and without `hide`; red: a `depends_post` (an unconditional sweep would come back).
        for ci in ('depends = ["ci-gated", "trip-wires", "tools-test"]', 'hide = true\ndepends = ["ci-gated", "trip-wires", "tools-test", "extra"]'):
            self.assertEqual(mise_problems(mise_fixture(ci=ci)), [], ci)
        for post in ('["ci-sweep"]', '"ci-sweep"', "[]"):
            self.assertEqual(
                mise_problems(mise_fixture(ci='depends = ["ci-gated", "trip-wires", "tools-test"]\ndepends_post = ' + post)),
                ["[tasks.ci-run] has key 'depends_post' outside ['depends', 'description', 'hide']"],
                post,
            )
        # The wrapper: `[tasks.ci]` runs exactly the lock launcher on `mise run ci-run`, nothing else.
        want_ci_run = ["[tasks.ci].run is not the string 'bash scripts/ci-lock.sh mise run ci-run'"]
        for wrap in (
            'run = "bash scripts/ci-lock.sh mise run lint"',  # (b) names another task
            'run = "mise run ci-run"',  # (b) skips the wrapper
            'run = "bash scripts/ci-lock.sh --lock-file /tmp/x mise run ci-run"',  # (b) another lock path
            'run = ["bash scripts/ci-lock.sh mise run ci-run"]',  # (b) an array
            "",
        ):
            self.assertEqual(mise_problems(mise_fixture(wrap=wrap)), want_ci_run, wrap)
        # (a) the old shape: `ci` is the graph itself, with no `run` (it would run outside the lock).
        old = 'depends = ["check", "tools-test"]\ndepends_post = ["ci-sweep"]'
        self.assertEqual(
            mise_problems(mise_fixture(wrap=old)),
            [
                "[tasks.ci] has key 'depends' outside ['description', 'run']",
                "[tasks.ci] has key 'depends_post' outside ['description', 'run']",
            ]
            + want_ci_run,
        )
        # (d) both a `run` and `depends` on `ci`.
        both = 'run = "bash scripts/ci-lock.sh mise run ci-run"\ndepends = ["tools-test"]'
        self.assertEqual(
            mise_problems(mise_fixture(wrap=both)),
            ["[tasks.ci] has key 'depends' outside ['description', 'run']"],
        )
        # (c) no `[tasks.ci-run]`.
        no_graph = mise_fixture().replace("[tasks.ci-run]", "[tasks.not-the-graph]")
        self.assertIn("[tasks.ci-run] is not a table", mise_problems(no_graph))
        want_run = ["[tasks.tools-test].run is not the string 'bash scripts/python-suites.sh'"]
        for tt in ('run = "true"', 'run = ["bash scripts/python-suites.sh"]', 'run = "bash scripts/python-suites.sh --x"', ""):
            self.assertEqual(mise_problems(mise_fixture(tt=tt)), want_run, tt)
        array = mise_fixture().replace("[tasks.tools-test]", "[[tasks.tools-test]]")
        self.assertEqual(mise_problems(array), ["[tasks.tools-test] is not a table"])
        gone = mise_fixture().replace("[tasks.tools-test]", "[tasks.other]")
        self.assertEqual(mise_problems(gone), ["[tasks.tools-test] is not a table"])
        self.assertEqual(mise_problems("min_version = \"2026.12.5\"\n[settings]\nx = 1\n"), ["[tasks] is not a table"])
        # A syntax error is one problem, naming tomllib's own message.
        broken = mise_fixture(tt="run =")
        with self.assertRaises(tomllib.TOMLDecodeError) as cm:
            tomllib.loads(broken)
        self.assertEqual(mise_problems(broken), ["mise.toml does not parse: %s" % cm.exception])

    def test_N7_ci_full_is_ci_with_one_env_entry(self):
        want_run = "[tasks.ci-full].run is not the string 'bash scripts/ci-lock.sh mise run ci-run'"
        want_env = "[tasks.ci-full].env is not exactly {'ELIDEX_CI_SCOPE': 'full'}"
        ok_run = 'run = "bash scripts/ci-lock.sh mise run ci-run"'
        for full, want in (
            (ok_run, [want_env]),  # no env: it would run scoped
            ('env = { ELIDEX_CI_SCOPE = "none" }\n' + ok_run, [want_env]),
            ('env = { ELIDEX_CI_SCOPE = "full", X = "1" }\n' + ok_run, [want_env]),
            ('env = { ELIDEX_CI_SCOPE = true }\n' + ok_run, [want_env]),
            ('env = { ELIDEX_CI_SCOPE = "full" }\nrun = "bash scripts/ci-lock.sh mise run ci-run-full"', [want_run]),  # a second graph
            ('env = { ELIDEX_CI_SCOPE = "full" }\nrun = "mise run ci-run"', [want_run]),
            ('env = { ELIDEX_CI_SCOPE = "full" }\n' + ok_run + '\ndepends = ["lint"]', ["[tasks.ci-full] has key 'depends' outside ['description', 'env', 'run']"]),
            ('env = { ELIDEX_CI_SCOPE = "full" }', [want_run]),
        ):
            self.assertEqual(mise_problems(mise_fixture(full=full)), want, full)
        self.assertEqual(mise_problems(mise_fixture().replace("[tasks.ci-full]", "[tasks.not-full]")), ["[tasks.ci-full] is not a table"])

    def test_N7_ci_gated_runs_the_launcher_alone(self):
        want = ["[tasks.ci-gated].run is not the string 'bash scripts/ci-scope.sh'"]
        for gated in (
            'run = "bash scripts/ci-scope.sh --print"',  # an argument (the entry takes none)
            'run = "bash scripts/ci_scope.py"',
            'run = "mise run ci-rust"',  # skips the decision
            'run = ["bash scripts/ci-scope.sh"]',
            "",
        ):
            self.assertEqual(mise_problems(mise_fixture(gated=gated)), want, gated)
        self.assertEqual(
            mise_problems(mise_fixture(gated='run = "bash scripts/ci-scope.sh"\ndepends = ["lint"]')),
            ["[tasks.ci-gated] has key 'depends' outside ['description', 'hide', 'run']"],
        )
        self.assertEqual(mise_problems(mise_fixture(gated='hide = true\nrun = "bash scripts/ci-scope.sh"')), [])
        self.assertEqual(mise_problems(mise_fixture().replace("[tasks.ci-gated]", "[tasks.not-gated]")), ["[tasks.ci-gated] is not a table"])

    def test_N7_ci_rust_sweeps_after_its_checks_and_deny(self):
        good = 'depends = ["check"]\nwait_for = ["deny"]\nrun = "bash scripts/ci-sweep.sh"'
        self.assertEqual(mise_problems(mise_fixture(rust=good)), [])
        self.assertEqual(mise_problems(mise_fixture(rust="hide = true\n" + good)), [])
        want_run = "[tasks.ci-rust].run is not the string 'bash scripts/ci-sweep.sh'"
        want_wait = "[tasks.ci-rust].wait_for is not exactly ['deny']"
        want_deps = "[tasks.ci-rust].depends is not a non-empty list of strings"
        for rust, want in (
            ('depends = ["check"]\nwait_for = ["deny"]\nrun = "bash scripts/ci-sweep.sh --x"', [want_run]),
            ('depends = ["check"]\nwait_for = ["deny"]\nrun = "mise run ci-sweep"', [want_run]),
            ('depends = ["check"]\nrun = "bash scripts/ci-sweep.sh"', [want_wait]),
            ('depends = ["check"]\nwait_for = ["lint"]\nrun = "bash scripts/ci-sweep.sh"', [want_wait]),
            ('depends = ["check"]\nwait_for = ["deny", "lint"]\nrun = "bash scripts/ci-sweep.sh"', [want_wait]),
            ('wait_for = ["deny"]\nrun = "bash scripts/ci-sweep.sh"', [want_deps]),
            ('depends = []\nwait_for = ["deny"]\nrun = "bash scripts/ci-sweep.sh"', [want_deps]),
            ('depends = [1]\nwait_for = ["deny"]\nrun = "bash scripts/ci-sweep.sh"', [want_deps]),
            (good + '\ndepends_post = ["x"]', ["[tasks.ci-rust] has key 'depends_post' outside ['depends', 'description', 'hide', 'run', 'wait_for']"]),
        ):
            self.assertEqual(mise_problems(mise_fixture(rust=rust)), want, rust)
        self.assertEqual(mise_problems(mise_fixture().replace("[tasks.ci-rust]", "[tasks.not-rust]")), ["[tasks.ci-rust] is not a table"])

    def test_N9_min_version_is_the_measured_release(self):
        want = ["mise.toml `min_version` is not the string '2026.12.5' (a table form or another value is red)"]
        for minv in ("", 'min_version = "2026.12.4"\n', 'min_version = "2026.12.6"\n', 'min_version = { hard = "2026.12.5" }\n', "min_version = 1\n"):
            self.assertEqual(mise_problems(mise_fixture(minv=minv)), want, minv)
        self.assertEqual(mise_problems(mise_fixture(minv='min_version = "2026.12.5"\n')), [])
        self.assertEqual(mise_problems((REPO / "mise.toml").read_text(encoding="utf-8")), [])

    def test_N8_the_reader_is_the_parser(self):
        live = (REPO / "mise.toml").read_text(encoding="utf-8")
        # Text that looks like a section inside a multi-line string creates no section.
        body = '\n[tasks.other]\nrun = """\n[ -d target ] || mkdir -p target\n[tasks.tools-test]\nrun = "x"\n"""\n'
        self.assertEqual(mise_problems(live + body), [])
        lit = "\n[tasks.other]\nrun = \'\'\'\n[tasks.tools-test.env]\n\'\'\'\n"
        self.assertEqual(mise_problems(live + lit), [])
        env = "[tasks.tools-test] has key 'env' outside ['description', 'run']"
        # A subtable, in any quoting, is the unknown key `env`.
        for header in ("[tasks.tools-test.env]", '[tasks."tools-test".env]', "[tasks.'tools-test'.env]"):
            self.assertEqual(mise_problems(mise_fixture(extra="\n%s\nX = \"1\"\n" % header)), [env], header)
        # So is the dotted-key spelling, an inline table, and an escaped key spelling `tasks`.
        base = (
            'min_version = "2026.12.5"\n'
            'T.ci.run = "bash scripts/ci-lock.sh mise run ci-run"\n'
            'T.ci-full.run = "bash scripts/ci-lock.sh mise run ci-run"\n'
            'T.ci-full.env.ELIDEX_CI_SCOPE = "full"\n'
            'T.ci-run.depends = ["ci-gated", "trip-wires", "tools-test"]\n'
            'T.ci-gated.run = "bash scripts/ci-scope.sh"\n'
            'T.ci-rust.run = "bash scripts/ci-sweep.sh"\n'
            'T.ci-rust.wait_for = ["deny"]\n'
            'T.ci-rust.depends = ["check"]\n'
            'T.tools-test.run = "bash scripts/python-suites.sh"\n'
            'T."tools-test".env.X = "1"\n'
        )
        for tasks in ("tasks", '"tasks"', "'tasks'", '"task\\u0073"'):
            text = base.replace("T.", tasks + ".")
            self.assertEqual(mise_problems(text), [env], text)
        # A quoted graph-task name is the same key.
        quoted = mise_fixture().replace("[tasks.ci-run]", '[tasks."ci-run"]')
        self.assertEqual(mise_problems(quoted), [])
        inline = (
            'min_version = "2026.12.5"\n'
            'tasks = { ci = { run = "bash scripts/ci-lock.sh mise run ci-run" }, '
            'ci-full = { run = "bash scripts/ci-lock.sh mise run ci-run", env = { ELIDEX_CI_SCOPE = "full" } }, '
            'ci-run = { depends = ["ci-gated", "trip-wires", "tools-test"] }, '
            'ci-gated = { run = "bash scripts/ci-scope.sh" }, '
            'ci-rust = { run = "bash scripts/ci-sweep.sh", wait_for = ["deny"], depends = ["check"] }, '
            'tools-test = { run = "bash scripts/python-suites.sh", env = { X = "1" } } }\n'
        )
        self.assertEqual(mise_problems(inline), [env])
        # A quoted part is one key, dots included: this is not a subtable of tools-test.
        self.assertEqual(mise_problems(mise_fixture(extra='\n[tasks."tools-test.env"]\nX = "1"\n')), [])
        # The same table defined twice does not parse.
        dup = mise_fixture(extra='\n[tasks.tools-test]\nrun = "true"\n')
        self.assertTrue(mise_problems(dup)[0].startswith("mise.toml does not parse:"), dup)


# The aggregate job "CI result" (`ci-result`): a required-status-check rule can name it, and it
# passes when every job it `needs:` passed or was skipped. A job missing from `needs:` is never
# read, so its failure would leave "CI result" green; `if: always()` keeps it from being skipped
# (rather than failed) when a needed job fails; the verdict step must not be masked.

AGGREGATE = "ci-result"
VERDICT = """echo "$NEEDS" | jq -e 'all(.[]; .result == "success" or .result == "skipped")' > /dev/null"""


def ci_result_problems(text):
    """The defects of the aggregate job in a workflow text, as strings."""
    wf = Workflow(text)
    job = wf.job(AGGREGATE)
    if job is None:
        return ["no %r job" % AGGREGATE]
    problems = []
    needs = job.get("needs")
    listed = [needs] if isinstance(needs, str) else list(needs or [])
    others = set(wf.jobs) - {AGGREGATE}
    missing = sorted(others - set(listed))
    unknown = sorted(set(listed) - others)
    if missing:
        problems.append("needs: is missing %s" % ", ".join(missing))
    if unknown:
        problems.append("needs: names no such job %s" % ", ".join(unknown))
    cond = str(job.get("if", "")).strip()
    if cond.startswith("${{") and cond.endswith("}}"):
        cond = cond[3:-2].strip()
    if cond != "always()":
        problems.append("if: is not always() (got %r)" % cond)
    steps = list(job.get("steps") or [])
    if "continue-on-error" in job or any("continue-on-error" in st for st in steps):
        problems.append("continue-on-error masks the verdict")
    # The reader keeps a block scalar's indentation; compare the last non-blank line, stripped.
    last = [[ln.strip() for ln in str(st["run"]).splitlines() if ln.strip()][-1:] for st in steps if "run" in st]
    if [VERDICT] not in last:
        problems.append("no step ends with the unmasked verdict line")
    return problems


AGG_STEP = "    steps:\n      - run: |\n          echo x\n          %s\n"


def agg_job(name, extra="", verdict=VERDICT):
    return "  %s:\n    runs-on: ubuntu-latest\n%s" % (name, extra) + AGG_STEP % verdict


def agg_workflow(*jobs):
    return "name: CI\n\n" + ON_OK + "\njobs:\n" + "".join(jobs)


AGG_OK = agg_job(AGGREGATE, "    if: always()\n    needs: [a, b]\n")


class TestCiResultPins(unittest.TestCase):
    def test_C1_live_ci_yml(self):
        text = (REPO / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        self.assertEqual(ci_result_problems(text), [])
        self.assertEqual(ci_result_problems(agg_workflow(agg_job("a"), agg_job("b"), AGG_OK)), [])

    def test_C2_needs_is_every_other_job(self):
        # The defect the pin exists for: a job added without adding it to needs:.
        extra = agg_workflow(agg_job("a"), agg_job("b"), agg_job("c"), AGG_OK)
        self.assertEqual(ci_result_problems(extra), ["needs: is missing c"])
        stray = agg_workflow(agg_job("a"), agg_job(AGGREGATE, "    if: always()\n    needs: [a, b]\n"))
        self.assertEqual(ci_result_problems(stray), ["needs: names no such job b"])

    def test_C3_if_always(self):
        bare = agg_workflow(agg_job("a"), agg_job("b"), agg_job(AGGREGATE, "    needs: [a, b]\n"))
        self.assertEqual(ci_result_problems(bare), ["if: is not always() (got '')"])
        wrapped = agg_job(AGGREGATE, "    if: ${{ always() }}\n    needs: [a, b]\n")
        self.assertEqual(ci_result_problems(agg_workflow(agg_job("a"), agg_job("b"), wrapped)), [])

    def test_C4_verdict_unmasked(self):
        masked = agg_job(AGGREGATE, "    if: always()\n    needs: [a, b]\n", VERDICT + " || true")
        self.assertEqual(ci_result_problems(agg_workflow(agg_job("a"), agg_job("b"), masked)),
                         ["no step ends with the unmasked verdict line"])
        coe = agg_job(AGGREGATE, "    if: always()\n    continue-on-error: true\n    needs: [a, b]\n")
        self.assertEqual(ci_result_problems(agg_workflow(agg_job("a"), agg_job("b"), coe)),
                         ["continue-on-error masks the verdict"])

    def test_C5_absent_aggregate(self):
        self.assertEqual(ci_result_problems(agg_workflow(agg_job("a"))), ["no 'ci-result' job"])


# The path filter (`.github/ci-paths.yml`): the `changes` job's shape (G1), the classification of every
# job (G2), the filter file's keys (G3), and the record of dorny's real run (E4). Plan of record:
# docs/plans/2026-12-scoped-local-ci-pr-a-filter-file-complement.md, 4.5 and 5.3.
#
# E4 -- what a `DORNY_E4_RUN` measures and how to redo it. `changes` pins dorny/paths-filter by commit
# SHA because the local matcher (`scripts/ci_paths.py`) was checked against that implementation, once,
# by a probe run: a PR that changes the SHA (Dependabot's included) redoes the probe and replaces the
# record below, and until it does G1 (b) is red. To redo it, on that PR's branch add one commit and
# push it:
#   1. `.github/ci-paths.yml`: one key per `E4_PROBES` entry (the key is the probe's name, the entry its
#      pattern) plus `E4_INFO_PROBE` (its `name` and `pattern`);
#   2. `.github/workflows/ci.yml`, `changes` job, after the dorny step: one `run: echo` step printing
#      `${{ steps.filter.outputs.<name> }}` for each of those keys;
#   3. four files, so the true probes have something to hit: `ci-paths-probe/plain.txt`,
#      `.ci-paths-probe/name.txt`, `scripts/.ci-paths-probe/.dot`, and the one named by
#      `E4_INFO_PROBE["file"]` (a name containing a line feed under `e4-newline-probe/`; if a local
#      hook or tool refuses that name, leave it out and record `info_newline` as None).
# Read each probe's output from the run's log, then revert that commit (a new commit; the branch is
# already pushed) and write the record: the run
# id, the date, the SHA in the log line "Download action repository 'dorny/paths-filter@<sha>'", the
# eight observed values and the information row. If `observed` differs from `E4_EXPECTED`, the new
# dorny disagrees with the local matcher: reject the bump, or change `scripts/ci_paths.py` and its
# S-records to the new behaviour -- never edit `E4_EXPECTED` to match. The probe commit never lands (the probe's names
# are not tracked on main, which `scripts/test_ci_paths_complement.py` P0b pins).
#
# `E4_EXPECTED` does not depend on the PR's change set, because dorny on `pull_request` matches the PR's
# changed-file list from the API, not the tracked tree: the premise is that the redo PR's own change set
# touches no path a true probe matches, apart from the probe commit's own additions. P0b guarantees it
# for paths tracked on the PR's base, by induction (no matching path can be tracked on main, so none
# can later be modified or deleted); the redo PR's own other commits must add no matching path either
# (a Dependabot PR changes only ci.yml). A
# false probe names a path that the commit does not add; one the PR touched would show up as a mismatch
# at the redo; the boundary probes are checked against a near name the commit does add. Only literals here
# (P0b reads this file with `ast`, it does not import it).
E4_EXPECTED = {
    "probe-plain": True,
    "probe-dotdir": True,
    "probe-dotleaf": True,
    "probe-exact-hit": True,
    "probe-none": False,
    "probe-none-dir": False,
    "probe-boundary": False,
    "probe-exact-prefix": False,
}
E4_PROBES = {
    "probe-plain": "ci-paths-probe/**",
    "probe-dotdir": ".ci-paths-probe/**",
    "probe-dotleaf": "scripts/.ci-paths-probe/**",
    "probe-exact-hit": ".ci-paths-probe/name.txt",
    "probe-none": "zz-no-such-path",
    "probe-none-dir": "zz-no-such-path/**",
    "probe-boundary": "ci-paths-prob/**",
    "probe-exact-prefix": ".ci-paths-probe/name.tx",
}
E4_INFO_PROBE = {
    "name": "probe-info-newline",
    "pattern": "e4-newline-probe/**",
    "file": "e4-newline-probe/a\nb",
}
# Recorded from the probe commit 61837701 of PR #930 (run 48501871506, job "Detect changes" 148997884048);
# the probe commit was reverted in the next commit and never lands.
DORNY_E4_RUN = {
    "sha": "ceb8a2b8f2d89434be7ff52d3de7ec3738c5cc9d",
    "tag": "v4.0.3",
    "run_id": 48501871506,
    "date": "2026-12-10",
    "log_sha": "ceb8a2b8f2d89434be7ff52d3de7ec3738c5cc9d",
    "observed": {
        "probe-plain": True,
        "probe-dotdir": True,
        "probe-dotleaf": True,
        "probe-exact-hit": True,
        "probe-none": False,
        "probe-none-dir": False,
        "probe-boundary": False,
        "probe-exact-prefix": False,
    },
    "info_newline": False,
}

LIVE_FILTER = FILTER_FILE
GOOD_SHA = "ceb8a2b8f2d89434be7ff52d3de7ec3738c5cc9d"
GOOD_FILTER = "# c\nrust:\n  - 'crates/**'\n  - 'Cargo.toml'\nconfig:\n  - 'deny.toml'\n  - 'crates/**'\n"
GOOD_RECORD = {
    "sha": GOOD_SHA,
    "tag": "v4.0.3",
    "run_id": 1234,
    "date": "2026-12-10",
    "log_sha": GOOD_SHA,
    "observed": dict(E4_EXPECTED),
    "info_newline": False,
}


def gate_job(name, output):
    return (
        "  %s:\n    needs: changes\n    if: needs.changes.outputs.%s == 'true' || github.event_name == 'push'\n"
        "    runs-on: ubuntu-latest\n    steps:\n      - run: x\n" % (name, output)
    )


def plain_job(name):
    return "  %s:\n    runs-on: ubuntu-latest\n    steps:\n      - run: x\n" % name


CHANGES_OK = (
    "  changes:\n    runs-on: ubuntu-latest\n    outputs:\n"
    "      rust: ${{ steps.filter.outputs.rust }}\n      config: ${{ steps.filter.outputs.config }}\n"
    "    steps:\n      - uses: actions/checkout@v6\n\n"
    "      - uses: dorny/paths-filter@" + GOOD_SHA + " # v4.0.3\n        id: filter\n        with:\n"
    "          filters: .github/ci-paths.yml\n"
)


def filter_workflow(changes=CHANGES_OK, gated=None, ungated=("trip-wires", "tools"), extra=""):
    gated = gated if gated is not None else [("check", "rust"), ("feature-profiles", "rust"), ("deny", "config")]
    jobs = changes + "".join(gate_job(n, o) for n, o in gated) + "".join(plain_job(n) for n in ungated) + plain_job("ci-result") + extra
    return "name: CI\n\n" + ON_OK + "\njobs:\n" + jobs


class TestPathFilterPins(unittest.TestCase):
    def problems(self, text, filter_text=GOOD_FILTER):
        return gate_problems(text, filter_text)

    def assertOne(self, text, needle, filter_text=GOOD_FILTER):
        got = self.problems(text, filter_text)
        self.assertEqual(len(got), 1, got)
        self.assertIn(needle, got[0])

    def test_green_fixture_and_the_classification_constants(self):
        self.assertEqual(self.problems(filter_workflow()), [])
        self.assertEqual(GATES, {"check": "rust", "feature-profiles": "rust", "deny": "config"})
        self.assertEqual(UNGATED, ("trip-wires", "tools"))

    def test_G1_G2_G3_live(self):
        ci = (REPO / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        flt = (REPO / LIVE_FILTER).read_text(encoding="utf-8")
        self.assertEqual(gate_problems(ci, flt), [])

    def test_G1b_live_record_matches_ci_yml(self):
        # The live comparison of ci.yml's dorny SHA with the record of the real run (`DORNY_E4_RUN`).
        ci = (REPO / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        self.assertEqual(e4_problems(ci, DORNY_E4_RUN, E4_EXPECTED), [])

    def test_E4_constants_are_consistent(self):
        self.assertEqual(set(E4_PROBES), set(E4_EXPECTED))
        self.assertEqual(len(E4_EXPECTED), 8)
        self.assertEqual(sorted(set(E4_EXPECTED.values())), [False, True])
        self.assertTrue(E4_INFO_PROBE["file"].startswith(E4_INFO_PROBE["pattern"][:-2]))

    # ---- G1 ----

    def test_G1a_step_list(self):
        three = CHANGES_OK + "      - run: echo probe\n"
        self.assertOne(filter_workflow(three), "not exactly two steps")
        no_checkout = CHANGES_OK.replace("actions/checkout@v6", "actions/cache@v4")
        self.assertOne(filter_workflow(no_checkout), "step 1")
        coe = CHANGES_OK + "        continue-on-error: true\n"
        self.assertOne(filter_workflow(coe), "step 2 keys")
        with_on_checkout = CHANGES_OK.replace("      - uses: actions/checkout@v6\n", "      - uses: actions/checkout@v6\n        with:\n          fetch-depth: 0\n")
        self.assertOne(filter_workflow(with_on_checkout), "step 1")
        after = CHANGES_OK.replace("      - uses: actions/checkout@v6\n\n", "").replace("    steps:\n", "    steps:\n      - id: filter\n        uses: dorny/paths-filter@" + GOOD_SHA + "\n        with:\n          filters: .github/ci-paths.yml\n      - uses: actions/checkout@v6\n")
        self.assertTrue(self.problems(filter_workflow(after)))
        zero = CHANGES_OK.split("    steps:\n")[0] + "    steps:\n      - uses: actions/checkout@v6\n"
        self.assertOne(filter_workflow(zero), "not exactly two steps")

    def test_G1b_uses_form_and_record(self):
        for bad in ("dorny/paths-filter@v4", "dorny/paths-filter@" + GOOD_SHA[:7], "dorny/paths-filter@" + GOOD_SHA.upper(),
                    "dorny/paths-filter@" + GOOD_SHA + "0", "other/paths-filter@" + GOOD_SHA):
            self.assertOne(filter_workflow(CHANGES_OK.replace("dorny/paths-filter@" + GOOD_SHA, bad)), "step 2", )
        ci = filter_workflow()
        self.assertEqual(e4_problems(ci, GOOD_RECORD, E4_EXPECTED), [])
        # known hit: a one-digit change of the SHA (a Dependabot bump) with the record untouched
        bumped = filter_workflow(CHANGES_OK.replace(GOOD_SHA, GOOD_SHA[:-1] + "1"))
        self.assertEqual(self.problems(bumped), [])  # the shape is fine ...
        got = e4_problems(bumped, GOOD_RECORD, E4_EXPECTED)  # ... the record is what goes red
        self.assertEqual(len(got), 1, got)
        self.assertIn("run E4 again", got[0])
        # the record's own shape
        for key, value in (("log_sha", "0" * 40), ("run_id", 0), ("run_id", True), ("run_id", "1"), ("date", "10/12/2026"), ("date", ""),
                           ("tag", ""), ("info_newline", "yes"), ("observed", {**E4_EXPECTED, "probe-none": True}),
                           ("observed", {k: v for k, v in E4_EXPECTED.items() if k != "probe-plain"}),
                           ("observed", {**{k: int(v) for k, v in E4_EXPECTED.items()}})):
            rec = dict(GOOD_RECORD, **{key: value})
            self.assertTrue(e4_problems(ci, rec, E4_EXPECTED), (key, value))
        for rec in ({k: v for k, v in GOOD_RECORD.items() if k != "tag"}, dict(GOOD_RECORD, extra=1), None):
            self.assertTrue(e4_problems(ci, rec, E4_EXPECTED))
        for ok in (True, False, None):
            self.assertEqual(e4_problems(ci, dict(GOOD_RECORD, info_newline=ok), E4_EXPECTED), [])

    def test_G1c_with(self):
        for extra in ("          predicate-quantifier: every\n", "          token: ''\n", "          base: main\n", "          ref: main\n"):
            self.assertOne(filter_workflow(CHANGES_OK + extra), "`with` keys")
        self.assertOne(filter_workflow(CHANGES_OK.replace("filters: .github/ci-paths.yml", "filters: .github/other.yml")), "filters")
        inline = CHANGES_OK.replace("filters: .github/ci-paths.yml\n", "filters: |\n            rust:\n              - 'crates/**'\n")
        self.assertOne(filter_workflow(inline), "filters")
        quoted = CHANGES_OK.replace("filters: .github/ci-paths.yml", "filters: '.github/ci-paths.yml'")
        self.assertOne(filter_workflow(quoted), "filters")  # a stricter choice of the pin (the single plain form), not something dorny requires
        self.assertOne(filter_workflow(CHANGES_OK.replace("id: filter", "id: other")), "`id`")

    def test_G1_changes_job_level_keys(self):
        for extra in ("    if: false\n", "    continue-on-error: true\n", "    needs: check\n"):
            self.assertOne(filter_workflow(CHANGES_OK.replace("    runs-on:", extra + "    runs-on:")), "job-level key")
        self.assertEqual(self.problems(filter_workflow(CHANGES_OK.replace("    runs-on:", "    name: Detect changes\n    runs-on:"))), [])

    def test_G1d_outputs(self):
        self.assertOne(filter_workflow(CHANGES_OK.replace("      config: ${{ steps.filter.outputs.config }}\n", "")), "outputs")
        self.assertOne(filter_workflow(CHANGES_OK.replace("      config:", "      other: ${{ steps.filter.outputs.other }}\n      config:")), "outputs")
        self.assertOne(filter_workflow(CHANGES_OK.replace("outputs.config }}", "outputs.rust }}")), "outputs")

    # ---- G2 ----

    def test_G2_gate_expressions(self):
        base = "needs.changes.outputs.rust == 'true' || github.event_name == 'push'"
        for bad in ("needs.changes.outputs.rust != 'true' || github.event_name == 'push'",
                    "needs.changes.outputs.rust == 'true' && github.event_name == 'push'",
                    "needs.changes.outputs.rust == 'true'",
                    "needs.changes.outputs.config == 'true' || github.event_name == 'push'"):
            text = filter_workflow().replace(base, bad, 1)
            self.assertOne(text, "job check: `if`")
        self.assertOne(filter_workflow().replace("    needs: changes\n    if: needs.changes.outputs.rust", "    needs: [changes, tools]\n    if: needs.changes.outputs.rust", 1), "`needs`")

    def test_G2_needs_must_be_exactly_changes(self):
        gated = "    needs: changes\n    if: needs.changes.outputs.rust"
        # names another job, or has no `needs` at all
        self.assertOne(filter_workflow().replace(gated, "    needs: tools\n    if: needs.changes.outputs.rust", 1), "`needs`")
        self.assertOne(filter_workflow().replace(gated, "    if: needs.changes.outputs.rust", 1), "`needs`")

    def test_G2_classification(self):
        self.assertOne(filter_workflow(gated=[("check", "rust"), ("feature-profiles", "rust"), ("deny", "config"), ("new-gated", "rust")]), "'new-gated' is not classified")
        self.assertOne(filter_workflow(extra=plain_job("new-job")), "'new-job' is not classified")
        self.assertOne(filter_workflow(gated=[("check", "rust"), ("deny", "config")]), "'feature-profiles' is absent")
        ungated_if = filter_workflow().replace("  tools:\n    runs-on", "  tools:\n    if: always()\n    runs-on")
        self.assertOne(ungated_if, "ungated but has `if`")
        ungated_needs = filter_workflow().replace("  trip-wires:\n    runs-on", "  trip-wires:\n    needs: changes\n    runs-on")
        self.assertOne(ungated_needs, "ungated but has `needs`")

    # ---- G3 ----

    def test_G3_filter_keys(self):
        self.assertOne(filter_workflow(), "differ", "rust:\n  - 'a'\n")
        self.assertOne(filter_workflow(), "differ", GOOD_FILTER + "extra:\n  - 'a'\n")
        self.assertOne(filter_workflow(), LIVE_FILTER, "rust:\n  - 'a'\nconfig: ['b']\nx: &y 1\n")


if __name__ == "__main__":
    unittest.main()
