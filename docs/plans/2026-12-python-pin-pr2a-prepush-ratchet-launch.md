# PR-2a plan — the pre-push hook launches the ratchet by path, admitted first (python-pin program, draft 7, 2026-12-05)

## §0 Status

**Lane**: CI/tools. **Program**: the Python interpreter pin, umbrella `docs/plans/2026-10-python-pin-umbrella.md`
("body"). **Slice**: PR-2a, the row of body §6 between PR-1's and PR-2's (PM 1439 Q2). **Sibling plan**:
`docs/plans/2026-10-python-pin-pr2-entry-point-guard.md` ("PR-2 plan"), which this PR precedes. Sections of the
PR-2 plan cited here (§0, §4.3, §4.5 (L6, L9), §7, §9 (SM2), §15, M-rows) are those of its draft 5, which lands after PR-2a (PM 1442 (c)):
branch `ci-python-pin-pr2-plan` at `132522db`; `main` holds an earlier draft until then.
**Hook plan of record**: `docs/plans/2026-11-agent-neutral-git-guards-p1a.md` ("P1a"; landed with #810), whose
II9, D5 and F table this plan amends. **Base**: `origin/main` at **`84d70d0e`** (#871, 2026-12-04); every file,
line and count below was read or measured there on 2026-12-04, by the command beside it or in §13, except §13
M1, re-measured at draft 1 (`b4e93693`) on 2026-12-05, and M6, measured at drafts 4, 5 and 6 on scratch scripts. Lines are cited with the text that finds them.
**Draft 2** applies the plan-review r1 dispositions F1–F8 (`elidex-pm-trial/handoff/ci-tools-python-pin/pr2a-plan-review/r1-b4e93693.md`).
Draft 3 (2026-12-05): plan-review r1 Step 4.5 re-review G1–G8.
Draft 4 (2026-12-05): plan-review r1 Step 4.5 H1–H5; H11's static half replaced by an xtrace check (layer change).
Draft 5 (2026-12-05): plan-review r1 Step 4.5 J1–J3
Draft 6 (2026-12-05): plan-review r1 Step 4.5 K1–K2 — multi-line text goes to files
Draft 7 (2026-12-05): plan-review r1 Step 4.5 L1–L5 — K2 withdrawn (the check never sees a rejecting push)

**Provenance.** This design was §4.6 of the PR-2 plan's draft 4 (`46e1edd1`). It is a memo of its own since
draft 5: `.claude/skills/elidex-plan-review/SKILL.md` Step 5, item 4 — a prerequisite PR carve-out gets a separate
plan memo and its own `/elidex-plan-review`, and the original plan is reviewed again after the prerequisite
merges. An advisory pre-review of draft 4 (Codex, `elidex-pm-trial/handoff/ci-tools-python-pin/prereview-46e1edd1.md`)
found four defects in this slice; §12 says where each is fixed.

**Order and preconditions.** PR-1 (#601, `aa17901f`) → **PR-2a** → PR-2. Before PR-2a's implementation starts:
(a) the umbrella's PR-2a row is on `main` — it travels with this memo, in the PR that lands this memo; (b) this
memo has passed its own `/elidex-plan-review`. PR-2's plan is reviewed after PR-2a has merged, against the landed
hook (the PR-2 plan §0).

**Edge-dense: yes**, by the rule's count: the launch meets I2 (admission), I5 (the refusal comes first), I7 (the
tests' children), and P1a's fail-direction rule F — four intersecting axes (§2). It is one narrowly scoped slice
under the approved umbrella; with its own plan-review it is a terminal unit
(`.claude/skills/elidex-plan-review/SKILL.md` *When to invoke*).

**No ECS surface** (a shell hook, its pins, a test's launch shape, two plan memos). **No spec surface** (§3).
**Needs no consent**: every file in the edit set is the CI/tools lane's (§7). **Measured digits** of PR-2a's own
runs go to the PR body.

---

## §1 What PR-2a holds

`.claude/tools/githooks/pre-push` reads the pinned commit's ratchet into a variable and runs it as
`python3 -I - --rev <sha>`, the text on stdin (P1a II9). Two things are wrong with that launch, one today and one
from PR-2:

- **Today**: the ratchet runs on whatever `python3` is first on `PATH`. That is a tracked launcher that admits any
  version, which body §1 does not allow ("one interpreter … admitted by every launcher").
- **From PR-2**: the ratchet carries the guard prelude, and a launch with no file is refused by it (the PR-2 plan
  §4.3). The hook reads exit 1 as "a finding" and **rejects every push** from a checkout with the hooks installed.

PR-2a makes the hook (1) materialise three blobs of the pinned commit at their tracked paths in a temporary
directory, (2) admit the interpreter by the driver's Step 1 protocol, with one outcome per row of §4.3, and
(3) launch the ratchet by path. It holds on `main` before PR-2: the reader and the pin file exist since PR-1.
PR-2 then adds the prelude to the ratchet and edits nothing in the hook, in its pins or in the `--rev` test.

---

## §2 Invariants and pairs

Body §2 defines I1–I7. PR-2a's share:

| pair | mechanism | held by |
|---|---|---|
| I2 × the hook (admission) | the hook runs the pinned commit's reader before the ratchet; only `admitted` leads to a launch | H1, H2 |
| I2 × the launch (one `PATH` search, one path) | `PATH` is searched once: `command -v python3` gives one absolute path `<py>`, and both the admission and the launch run that path; no absolute answer is O3 (§4.2 step 3). The hook pins a path, not an interpreter: a shim or symlink at `<py>` selects its target on each run (§10) | H11 (its dynamic half and its xtrace check); HM10–HM12 |
| I2 × I5 | the run that prints the refusal is the run whose status withholds admission; no launch follows a printed refusal | H2; HM2 |
| I2 × I7 | the tests' admission runs on refused versions reach the refusal's oracle, so they run under `isolated_mise_env` with a fake `mise` | the sentinel logs of H2, H7, H8 |
| I2 × F | a launch happens only on O1; each way of not admitting has its own direction (O2, O3 warn and pass; O4–O7 reject, §4.3) | H2–H6; HM2, HM4 |
| I5 × I7 | the refusal, the only step that may ask `mise`, runs in a test child only under the isolation | the sentinel logs of H2, H7, H8 |
| I5 × F | the refusal is shown before W, and its exit 1 is not read as a finding: O2 passes | H2 (the order); HM2 |
| I7 × F | the test children that reach the refusal are the refused-version children of the warn-and-pass direction — O2 (H2), X22i's pinned reader that refuses (H7), the refused version in a bare repository (H8) — and each is isolated. No reject-direction child reaches it: O4 exits on the pin file before the oracle (`main` of `scripts/python_pin.py`, the `PinFileError` branch), O5 and O6 run stub readers, O7 stops before the reader; O3's children never reach the reader's report | the sentinel logs of H2, H7, H8 |
| I1 × the hook (one spelling) | the hook parses no pin and spells no version: the reader reads `<tmp>/.tool-versions`; the hook reads the reader's exit status and last stderr line | H1; HM3 |
| I5 × the hook (refusal first, by name) | a version the pin refuses is reported by the reader's own refusal, shown before the hook's line | H2 |
| I7 × the hook's tests | every fixture child that can reach the refusal takes `isolated_mise_env` and a fake `mise` | the sentinel logs of H2, H7, H8 |
| F × the admission outcomes | each outcome has its own row and its own direction (§4.3); integrity errors reject | H2–H6; HM2, HM4 |
| P1a "only the pinned commit's content runs" × the reader | the reader and the pin come from the pinned commit, never from the worktree | H7; HM1 |
| P1a "a bare repository is judged too" × the remedy line | no step needs a worktree; the warning has a wording for a repository without one | H8; HM5 |
| the path launch × `--rev`'s inputs | `--rev` reads nothing relative to `__file__` and takes the repository from the cwd | H1; §13 M2 |
| the path launch × PR-2's prelude | the three blobs sit at their tracked depths, so the prelude finds `<tmp>/scripts/python_pin.py` | §13 M2 |
| the temporary copy × exits | removed on every exit, signals included | H9 |
| the `--rev` test × its own evidence | the signal case checks cleanup only after the child reached the target | H10; HM6 |

---

## §3 Spec coverage map

**No spec surface** — a shell hook, its unittest pins, a test's launch shape and two plan memos. External
references, none of which `webref` covers and none numbered as spec sections: git's hook interface
(`githooks(5)`, pre-push: stdin lines, a non-zero exit aborts the push) and CPython's command line (`-I`, `-S`,
a script path). As for the umbrella (body §3), PR-0, PR-1 and the PR-2 plan, `main`'s preflight exits 1 on this
declaration ("no markdown table follows it"); acceptance is that exit with exactly that hard fail, plus grep-pass
with both strict flags printing nothing (measured for this memo, §13 M5). A table is not written: its rows would
need `§<number>` cells these documents do not have.

---

## §4 Design

### §4.1 Lens — how the hook launches a guarded ratchet

Options: (a) admit in the hook and launch by path; (b) exempt stdin launches from the guard; (c) leave the
prelude fail-closed and drop the hook's ratchet.
- body I2 (every launcher admits only the pin) → (a); (b) leaves a tracked launcher that admits anything;
- fail-safe direction (I2 × I4) → (a) or (c); (b) makes "cannot locate itself" mean "admitted";
- security by structure (P1a: the hook executes only the pinned commit's content) → the reader and the pin must
  come from the pinned commit; a worktree `scripts/python_pin.py` that exits 0 would pass the ratchet → (a) with
  the three blobs materialised;
- one issue, one way → (a): every tracked launch of a tracked Python file is a path launch; one root rule.
Every line picks (a); none is split.

### §4.2 The steps

After the ref rules, for a non-empty set of pushed shas (an empty push runs nothing, II8), the hook:

1. **Fixes one commit.** `ELIDEX_GITHOOKS_COMMIT` when the shim set it; otherwise `refs/remotes/origin/main`
   resolved **once** to an object id (`git rev-parse --verify --quiet`, the direct-run fallback). All three blobs
   are read from that id, so a fetch that moves the ref between reads cannot mix two commits.
2. **Materialises.** A temporary directory (`mktemp -d`), removed by an `EXIT` trap; `HUP`, `INT` and `TERM` exit
   through it. Three blobs of the commit are written at their tracked paths: `.tool-versions`,
   `scripts/python_pin.py`, `.claude/tools/ecs_mission_ratchet.py`; and the empty file `<tmp>/admit.err` is
   created (`: >"$tmp/admit.err"`) for step 3's stderr, so a redirection there writes a file that already exists.
   The commit cannot be resolved, a blob cannot be read, or the directory or a file (`admit.err` included) cannot
   be written → outcome O7.
3. **Resolves `python3` once, then admits by Step 1's protocol.** `command -v python3` runs once; its answer
   `<py>` must be an absolute path (it begins with `/`). No answer, or an answer that is not absolute (a relative
   `PATH` entry gives `b/python3`, an empty or `.` entry `./python3`, an exported shell function `python3`), is
   outcome O3 with status 127 (the shell's not-found status), and the reader is not run; W names which of the two
   (§4.4). Otherwise
   `<py> -I -S <tmp>/scripts/python_pin.py` — the driver's form; the flags are the helper's `READER_LAUNCH`
   (NEW). The reader's stderr goes to the file `<tmp>/admit.err` by a redirection on that simple command
   (`2>&3`: fd 3 is the file step 2 created, opened once by a checked `exec 3>"$tmp/admit.err"`, a failed open
   being O7, and closed after) (amended 2026-12-05 by #883, gate-18fb7dc1), never through a command substitution,
   and the hook keeps the exit status; it classifies the pair (status, the last line of that file) by §4.3, which also names how each
   outcome reads the file. This step replaces today's `python3 -I -c ''` probe.
   `<py>` is the first word of the admission and of the launch (no prefix command), and the redirection stands on
   that simple command: one on an enclosing group or function call would also send bash's trace of the admission
   into the file, while H11's xtrace check reads it from the hook's stderr (§6; measured, §13 M6).
4. **Launches by path**, only on O1, with the same `<py>`: `<py> -I <tmp>/.claude/tools/ecs_mission_ratchet.py
   --rev <sha>` per distinct sha, its report on stderr; exit codes mapped as today (0 pass; 1, 2, 3 and anything
   else reject, the F table's II9 rows). `PATH` is not searched again: the launch runs the path step 3 admitted
   (§2, I2 × the launch). That pins a path, not an interpreter — a shim or a symlink at `<py>` selects its target
   on each run, so the interpreter can change between the two runs (§10). Under `-I` the script's directory is not on `sys.path`, as before. `--rev` reads nothing
   relative to `__file__` (the ratchet's docstring) and takes the repository from the cwd
   (`run_rev` → `_run_rev(rev, os.getcwd())`); measured in §13 M2.

**The hook's text, for H11's xtrace check.** The check reads bash's trace of the hook (§6), so the hook is written
under three constraints; with them a correct hook passes on bash 3.2 and 5.x alike, and each form they exclude
fails the check on both, with a message that names this paragraph (§13 M6):
- **On the pushes the check traces, multi-line text never lives in a shell variable — it goes to a file in
  `<tmp>` by redirection.** A variable holding a newline is traced as a word holding newlines: bash 5 prints it in
  `$'…'` form, which `shlex` does not read, and bash 3.2 across lines. The check refuses both, and so no traced
  word holds a newline or other control character. The xtrace check runs only on pushes that pass (H1's and
  H11's, §6 *The check's scope*), so P1a's `add`, which builds the variable `reasons` with a literal newline and
  runs only when a push is rejected, is outside it; `add` and `flush` stay P1a's. The pushes it traces have two
  such texts, and each is a file:
  - the blobs: step 2 writes each as `git cat-file blob <id>:<path> > <tmp>/<path>`, not `b=$(git cat-file …)`
    then `printf '%s\n' "$b" > …`;
  - the reader's stderr: step 3 redirects it to `<tmp>/admit.err`, not `err=$(… 2>&1 >/dev/null)`. On an admitted
    push that file holds the reader's warning lines (one per `MISE_PYTHON_*` other than `MISE_PYTHON_VERSION`,
    and `MISE_GITHUB_ATTESTATIONS`), if any, then `python-pin: admitted X.Y.Z` (`main` of `scripts/python_pin.py`,
    its `admitted` branch: `warning_lines`, then the admitted line); §4.3 reads its last line (a builtin `read`
    loop) (amended 2026-12-05 by #883, gate-18fb7dc1), one line, so a variable holding that holds no newline; the
    other outcomes' read forms are §4.3's.
- **The absolute-path test** of step 3 is `case $py in /*)` or `[[ $py == /* ]]`, which trace `<py>` itself; not
  `[ "${py#/}" != "$py" ]`, whose traced word `${py#/}` ends in `/python3` and is not `<py>`.
- **Only `<py>` ends in `/python3`.** No traced word other than `<py>` ends in `/python3` (a derived path, a
  message or a log line that does trips (b)).

### §4.3 The admission outcomes — one row each (pre-review 6)

The reader's contract (PR-1 plan §4.2 *The exit line*): exit 0 with last stderr line `python-pin: admitted X.Y.Z`;
every non-zero exit ends stderr with `python-pin: exit N`, N the status — 1 refused, 2 pin-file error, 3 an
uncaught exception. The hook reads that pair and nothing else.

| # | outcome | recognised by (status, last stderr line) | the hook | rule |
|---|---|---|---|---|
| O1 | admitted | 0, begins `python-pin: admitted ` | step 4 | — |
| O2 | version mismatch | 1, `python-pin: exit 1` | shows the reader's refusal, then the warning W (§4.4); **exit 0** | the lens below; a new row, not D5 |
| O3 | the interpreter cannot start, or did not reach the reader's report | step 3's resolution gave no answer or a non-absolute one (status 127, the reader not run); or non-zero, and the last line does not begin `python-pin: exit ` (a mise shim that exits 1 in a checkout mise does not trust; an interpreter that cannot compile or import the reader; a killed child) | shows what was captured, then W; **exit 0** | P1a D5 and its F row "interpreter cannot start", unchanged in substance |
| O4 | pin-file error | 2, `python-pin: exit 2` | **rejects**: "error: the pin file of `<commit>` is malformed or unreadable; refusing to push unjudged" | P1a F: "an error, not a state" — the file is the pinned commit's blob, not the worktree's |
| O5 | internal error in the reader | 3, `python-pin: exit 3` | **rejects**, with the traceback's last line | P1a F, the ratchet's exit-3 row: "an unjudged push is not a clean one" |
| O6 | a contradiction | anything else: 0 without the admitted line; an exit line whose N is not the status; N outside 1–3 | **rejects**: "error: the pin's reader answered outside its contract" | P1a F's rule: an unknown at a check with no backstop for its own integrity falls to reject |
| O7 | the copy cannot be made | step 1 or 2 failed | **rejects**: "error: cannot read `<commit>:<path>`; refusing to push unjudged" (today's `read` case) | P1a F row "`git show` of it fails" |

**How each outcome reads `<tmp>/admit.err`** (step 3's file), by shell builtins only — a `read` loop over the
file, `printf` to print — so no outcome depends on a `tail`, `head` or `cat` on `PATH`; a read whose redirection
fails is O7 (amended 2026-12-05 by #883, gate-18fb7dc1). One loop reads the file and keeps its last line and the
line before it; the classification reads the last line. O2 shows the reader's refusal by printing the whole file
to stderr (a second `read` loop, each line by `printf`), then W. O3 shows the file the same way (it may be empty: status 127, or a
child killed before it wrote). O5 shows the traceback's last line, which is the file's second-to-last line (the
line the loop kept before the last; empty when the file has one line): the reader's
exit-3 branch (`_guarded_main` in `scripts/python_pin.py`) prints the traceback (`traceback.print_exc()`) and
then its exit line. Each read gives one line, so no variable it fills holds a newline (§4.2 *The hook's text*).

O3 includes a pinned reader that this interpreter cannot compile or import: it ends before its exit line. That
is safe to pass with a warning because the pinned commit is `origin/main`'s, which passed the required
`CI result` check, where the `tools` job runs the reader on the pin; a reader that cannot compile or import here
fails on an interpreter that is not the pin's, the class of O2, and in both the ratchet does not run.

Only O3 is D5's case. O4–O7 are integrity errors between the hook and the commit it pinned; none of them says
anything about the machine's interpreter, and passing them would let a malformed pin file (O4), a reader that
runs and fails (O5) or answers outside its contract (O6), or a copy that cannot be made (O7) switch the ratchet
off.

**Lens for O2** (reject the push, or warn and pass). P1a decided neither: at #810 the hook admitted no version.
- P1a F's rule ("decide by where an unknown falls") and its two tool-availability rows — "interpreter cannot
  start" and "`rustfmt --version` fails", both **pass with a warning** because a CI job is the authority → pass:
  a `python3` that is not the pin is the same class, a tool this machine does not offer, and nothing is known or
  wrong about the pushed tree;
- P1a F's reject rows ("an error, not a state") → do not apply: a mismatch is a state, and the reader names it;
- P1a's recorded reason on the rustfmt row ("rejecting there would train operators onto the opt-out", #487) →
  pass;
- body I2 and decision 170 (never admitted silently; refused by name before anything runs) → met by both
  options once the ratchet does not run and the refusal is printed; they do not choose;
- security by structure → no boundary moves: the `tools` job runs the ratchet on the pin for every pull request,
  and `CI result` is required for the merge.
Every line that chooses picks **warn and pass**. It is recorded as its own row because D5's text is "an
interpreter that cannot start"; this plan's review is where the row is ratified (§8): it amends approved P1a,
and such an amendment is ratified in PR-2a's plan-review (PM 1442 (b)). The local coverage it gives up is §5's
row 2.

### §4.4 The warning W, and a repository with no worktree (pre-review 7)

One line on stderr, after the captured output, then exit 0:

```
elidex pre-push [ratchet]: warning: <cause>; the ECS-mission ratchet did not run (the CI tools job still runs it). <remedy>
```

- `<cause>`, O2: `python3 here is not the pin's version (the reader's lines above; the pin files they name are the hook's temporary copy of <commit>)`.
- `<cause>`, O3, three wordings by what step 3 saw:
  - no answer: `there is no python3 on PATH`;
  - an answer that is not absolute: `command -v python3 answered '<answer>', not an absolute path (a relative or empty PATH entry, or a shell function named python3)`;
  - the reader was run: `python3 (<py>) cannot start here, or did not reach the pin's reader (exit <status>)`.
- `<remedy>`, in a worktree: ``To run it at push: `mise install` in <worktree>, then push with mise's python3 first on PATH.``
- `<remedy>`, with no worktree: `This repository is bare: there is no worktree to install the pin for. Push from a worktree whose python3 is the pin's version.`

`<worktree>` is `git rev-parse --show-toplevel`. P1a supports a push **from** a bare repository (its F row "a bare
repository is judged too"; §4.5 "any worktree, or a bare repository"), and there that command exits 128 (§13 M3).
The lookup is advisory: **its failure selects the second remedy and decides nothing** — the exit status is 0 in
both, because the outcome (O2 or O3) is what decides. Steps 1–4 need no worktree: the blobs come from the object
store, the reader finds its pin beside itself in `<tmp>`, and `--rev` works from a bare cwd (P1a §4.5). So a bare
repository on the pin is judged as any other (O1).

The reader's refusal names `<tmp>` as the repository root and prints `mise -C <tmp> …` in its generic block:
those lines describe the hook's copy. W says so and carries the place the operator acts on. The PR-2 plan
states the same as its limit L9.

### §4.5 The `--rev` test's launch shape (pre-review 2)

`.claude/tools/test_ecs_mission_ratchet_rev.py` runs every case "in the hook's call shape", and it starts the
interpreter with the ratchet on stdin in **two** places: `RevRepo.run`, and `sc_rev_signals`, which starts its
own child (`subprocess.Popen`). Both are executable argv lists; the file's two hits for the text `-I - --rev` are
docstrings (§13 M1). Both change in PR-2a:

- **One helper** in the test file writes the launch tree — the ratchet text under test (the real module's, or a
  mutant's) at `.claude/tools/ecs_mission_ratchet.py`, with a pin file and the live reader at their tracked
  paths, through the pin helper's `pin_tree` — and returns the argv `python3 -I <tree>/…/ecs_mission_ratchet.py
  --rev <rev>`. `RevRepo.run` and `sc_rev_signals` both use it. The tree is built outside the directory the
  signal case watches.
- **The signal case proves it reached its target.** Today the case waits up to 30 s for `<sha>`'s tree to appear
  in its `TMPDIR`, then signals and checks that `TMPDIR` is empty. A child that ended early leaves it empty too,
  so a refused launch passes the case. After PR-2a the case returns false unless (i) the materialised tree was
  seen before the signal and (ii) the child was still running when the signal was sent (`poll()` is `None`).
  Only then is the emptiness of `TMPDIR` read as cleanup.

With the three files in the tree the shape is already the one PR-2's prelude needs (§13 M2), so PR-2 edits
nothing here.

---

## §5 Behaviour deltas and edge matrix

| # | input | today | after PR-2a |
|---|---|---|---|
| 1 | `git push`, hooks installed, `python3` on the pin | the ratchet runs from stdin | the ratchet runs by path from a temporary copy; same verdicts |
| 2 | the same, `python3` of another version | the ratchet runs on that interpreter and judges | the reader's refusal, the warning W, the push passes; the ratchet does not run |
| 3 | the same, `python3` cannot start, or none on `PATH` | warning, the push passes | W (O3), the push passes |
| 3a | the same, two `python3` that `PATH` could resolve differently within one run | the probe runs `python3` by name, and bash hashes the file it found; each later launch by name reuses that hashed path unless that file disappears | one search; the launch runs the admitted path, with no dependence on the shell's hash (what a shim or symlink at that path runs can still change, §10) |
| 4 | the pinned commit's pin file malformed, or its reader failing | not read | the push is rejected (O4, O5) |
| 5 | a push from a bare repository, not on the pin | the ratchet runs on that interpreter | W with the no-worktree remedy, the push passes |

Row 2 is a loss of local coverage for a machine whose `python3` is not the pin: it was judged on a wrong
interpreter, and is now not judged before CI. The loss follows from I2 (no launcher runs a version the pin does
not admit) and this plan's choice of warn and pass for O2 (§4.3, the lens for O2), ratified by this plan-review
(PM 1442 (b)); decision 170 narrows the guarantee to "never silent when the Python *version* differs" and does not choose
between the options (the same lens). W names the way back.

| # | case | expected | direction |
|---|---|---|---|
| X22a | O1: the reader admits | the ratchet launched by path with `-I`, once per distinct sha; verdict by its exit code | — |
| X22b | O2: the reader refuses the version | the refusal and W (O2 cause) on stderr; exit 0; no ratchet launch | warn and pass |
| X22c | O3: no `python3` on `PATH` (the resolution fails, the reader is not run); a non-absolute answer (a relative `PATH` entry; an exported function `python3`); a `python3` that exits 1 and prints nothing | W with the O3 wording of each (§4.4: no `python3`; the answer named; the status); exit 0; no ratchet launch | warn and pass (D5) |
| X22d | O4: the pinned commit's `.tool-versions` malformed (each of `RED_PIN_TEXTS`) | rejected, naming the pin file of the commit | reject |
| X22e | O5: a reader that raises | rejected | reject |
| X22f | O6: exit 0 with no admitted line; exit 1 with the line `python-pin: exit 2` | rejected | reject |
| X22g | O7: each of the three blobs unreadable; the ref unresolvable | rejected, naming the path | reject |
| X22h | a push from a bare repository: on the pin; on a refused version | judged (O1); W with the no-worktree remedy, exit 0 | — / warn and pass |
| X22i | a worktree reader that exits 0 while the pinned commit's refuses | the pinned one decides (O2) | security by structure |
| X22j | the ref moves between the reads (direct-run fallback) | all three blobs from the first id | — |
| X22k | every exit, and `TERM` during the ratchet | the temporary directory is gone | — |
| X22l | a second `python3` appears earlier on `PATH` while the reader runs | the launch is the admitted `<py>`; the second is never run; bash's trace of the run names `python3` only in `command -v python3` and as `<py>` | I2 × the launch |

---

## §6 Pins

**Files.** `.claude/tools/githooks/test_githooks.py` (the II9 cases), the githooks sandbox module
`.claude/tools/githooks/githooks_testlib.py` (child environments), `.claude/tools/test_ecs_mission_ratchet_rev.py`,
and `scripts/python_pin_testing.py`, which gains `READER_LAUNCH` (NEW) = `("-I", "-S")`. The sandbox's pinned
commit carries, beside the stub ratchet it carries today, a pin file and a copy of the live reader (`pin_tree`).
`python3` in a fixture child is the pin helper's fake (`write_fake_python3`): it runs the reader under a replaced
`sys.version_info`, logs its argv to `python3_argv.jsonl`, and for any other argument execs the real interpreter.
The fake that H1 and H11 need is the githooks sandbox module's (`githooks_testlib.py`, NEW there): a `python3`
in a directory of its own on the child's `PATH` that appends `[sys.argv[0]] + argv` to its own log, optionally
writes the second `python3` of H11 while it is running the reader, then execs the helper's fake: the link
`write_fake_python3` makes in a directory off `PATH`, exec'd by that link's path with that path as argv[0] and
the rest of the argv unchanged — `_FAKE_PYTHON3` finds `fake_python3.version` and its log through the directory
of `sys.argv[0]`. Its shebang is `sys.executable`, as `_wrapper` writes the helper's: `/usr/bin/env python3`
would search the child's `PATH`, where the first `python3` is this fake itself. The helper's `_FAKE_PYTHON3`,
`read_python3_argv` and the `python3_argv.jsonl` format stay as they are (the driver's suite reads them, `scripts/test_python_suites_driver.py`
at `H.read_python3_argv(b)`). Children that can reach the refusal (H2, H7, H8) take `isolated_mise_env` with a
fake `mise` and assert its sentinel log empty (I7); the sandbox module loads the helper through the one constant
`"scripts/python_pin_testing.py"`.

| pin | what it executes | red at the base? |
|---|---|---|
| **H1** admitted | a real `git push` with the fake on the pin: the logged argv are exactly `READER_LAUNCH` + `<tmp>/scripts/python_pin.py`, then `-I <tmp>/.claude/tools/ecs_mission_ratchet.py --rev <sha>` per distinct sha; the stub ratchet's log holds each sha once; the hook's text holds no version triple (X22a) | yes (the launch is stdin) |
| **H2** version mismatch | the fake on each of `refused_versions(pin)`: exit 0, the reader's exit line and W with the O2 cause on stderr, the exit line before W (its offset in stderr is the smaller), the stub's log empty, the sentinel log empty (X22b) | yes |
| **H3** cannot start | X22c, each form: exit 0, W with that form's O3 wording (§4.4), the stub's log empty. The no-answer, relative-entry and function forms run no fake `python3` (their logs empty); the third form's `python3` (exits 1, prints nothing) is run once, for the admission. "No `python3` on `PATH`" cannot keep `/usr/bin` (it holds `git` and `python3`): the child's `PATH` is a sandbox bin holding links to `git`, `sh`, `bash` (the direct-run wrapper execs `bash` by name) and the external commands the hook runs (`mktemp`, `mkdir`, `rm`; the test lists them beside the hook's text; no `tail`, `head` or `cat`, §4.3 (amended 2026-12-05 by #883, gate-18fb7dc1)), each linked to what the sandbox's `PATH` resolves it to. Controls: `shutil.which("python3", path=…)` is `None` there; the same bin with the H1 fake's directory added judges a push on the pin (O1). The relative-entry form puts `b` first on `PATH` with `b/python3` under the hook's cwd. The function form exports `BASH_FUNC_python3%%` and runs the hook as `bash <hook>` directly, not through `git push`: the T5 wrapper `direct` writes is `#!/bin/sh`, and where `/bin/sh` is dash (Linux CI) dash drops `BASH_FUNC_` names from the environment it passes on, so the hook's bash would see no function and the form would test nothing there (§13 M6) | yes (the text changes) |
| **H4** pin-file error | X22d: rejected; the message names the commit's pin file | yes |
| **H5** internal error / contradiction | X22e, X22f, with stub readers at the pinned commit | yes |
| **H6** the copy | X22g (a fake `git` fails the named call, P1a's own technique) and X22j | yes |
| **H7** provenance | X22i, under `isolated_mise_env` with a fake `mise`; the sentinel log empty | yes |
| **H8** bare source | X22h: a bare clone holding the commits, `git push` run inside it (not a worktree pushing to a bare remote, which exercises nothing here); the refused-version case under `isolated_mise_env`, the sentinel log empty | yes |
| **H9** cleanup | X22k: after each of H1–H8 and H11 no directory of the hook remains under the child's `TMPDIR` | yes |
| **H10** the `--rev` test | every `--rev` case runs through the one launch helper; the signal case is false when the child ends before the target (control: a ratchet text that exits at once) | yes |
| **H11** one `PATH` search | X22l, two halves on one push. **Dynamic**: the child's `PATH` puts an empty directory before the githooks fake's; when that fake runs the reader it writes a second fake `python3` (it logs and exits 1) into that directory. The push passes on the pin, the ratchet's launch is in the first fake's log, the second's log is empty. **Xtrace**: the same push runs the hook with bash's xtrace on, and the trace passes the check below. The halves see different things: bash's command hash can serve a by-name run from an earlier search, which the dynamic half cannot see and the trace shows as the word `python3`; a run inside a child process (`sh -c 'python3 …'`) is not in the hook's trace, and the dynamic half sees it (the second fake runs). The xtrace check also runs on H1's push | yes (the launch is stdin) |

**The check's scope.** The xtrace check runs only on pushes that pass: H11's push and H1's. A rejecting push is
never traced by it, so what only a rejection runs is not constrained by it — P1a's `add`, whose variable
`reasons` holds a literal newline, stays as it is (§4.2 *The hook's text*).

**H11's xtrace check, exactly.** The push's environment carries `BASH_ENV=<f>`, a file of three lines,
`unset BASH_XTRACEFD`, `PS4='+<nonce> '` and `set -x`, `<nonce>` a random hex string drawn per run. The first line
is there because bash 4.1 and later send the trace to the fd an inherited `BASH_XTRACEFD` names, and the check
would then see no trace at all (red on a correct hook; §13 M6). The hook's bash reads it before the
hook's first line, so xtrace is on from there; the hook's text, argv and T5 wrapper are unchanged. Why this form:
`BASH_XTRACEFD` exists from bash 4.1 only, and the hook runs on the first `bash` on `PATH`, which on macOS can be
`/bin/bash` 3.2 — so the trace shares the hook's stderr and the nonce tells it apart; `PS4` is not passed through
the environment, because bash 4.4 and later running as root do not inherit it (bash's `COMPAT`, item 55; a CI
container may run as root); `bash -x <hook>` would need a wrapper other than T5's and a `PS4` all the same.
- **Trace lines** are the stderr lines in which `re.search` finds `\++<nonce> ` (bash repeats `PS4`'s first
  character per level, so a command in `$(…)` shows `++`); the traced command is the text after the match. The
  match is not anchored: a child whose stderr ends without a newline glues bash's next trace line onto its own,
  and since the nonce is random per run, only bash's trace holds it. A trace line that holds a word in bash's
  `$'…'` form (a `$'` outside quotes) fails the check. Otherwise it is split by `shlex.split` (POSIX mode); while
  it does not split, the next stderr line is joined to it, if that line is not itself a trace line (bash 3.2
  traces a word holding a newline across lines). A split word holding a newline or other control character fails
  the check. Both failures print a message that names §4.2's hook-text constraint; together they fail the same
  hook text on bash 3.2 and 5.x. A trace line that still does not split and contains `python3` fails the check.
  A word `NAME=value` (an assignment as xtrace shows it) is read as its value.
- **(a)** exactly one traced command is the three words `command -v python3`;
- **(b)** in every other traced command, every word whose basename is `python3` is exactly `<py>`, the absolute
  path the test resolves before the push (`shutil.which("python3", path=<the child's PATH>)`, the githooks
  fake's); its message names §4.2's hook-text constraint;
- **(c)** the traced commands whose first word (after leading assignment words) is `<py>` equal, in order and
  word for word, the githooks fake's log entries (`[sys.argv[0]] + argv`), and the list is not empty. The
  admission at least is traced, so an empty or broken trace cannot pass (the negative control);
- **(d)** the trace holds the hook's final `exit 0`.

**Prefixes.** No list of prefix commands: (b) reads every word of a traced command, not only the first, so
`env python3`, `exec python3`, `command python3`, `nohup python3` or `X=1 python3` trip it on the word `python3`
wherever it stands. A prefix that runs the admitted path (`env "$py" …`) passes (b) and fails (c): the fake logs a
run that no traced command starts with `<py>`. §4.2 step 3 makes `<py>` the first word of both runs.

**Switching it off.** The hook's `set -u` does not touch xtrace. A `set +x`, `set +o xtrace` or a redirection of
the hook's own fd 2 hides what follows it: a `python3` run after it is in the fake's log and not in the trace, so
(c) fails; with nothing run after it, (d) fails. A redirection on an enclosing group or function call carries the
trace of the commands inside into the captured text — (c) fails, red, not a silent pass (§4.2 step 3; §13 M6).

**Mutant spellings** (each a one-line mutant of the hook's admission or launch, run through H11's push; each
killed, with the assertion that trips): HM10 and HM11, (b); `env python3`, `exec python3`, `command python3`,
(b); `"$(type -P python3)"`, (b) on the traced `type -P python3`; `p=python3; "$p"` and `p="python3"; "$p"`, (b)
on the assignment's value and on the run; `"${X:-python3}"`, `"python3"`, `\python3`, (b) — xtrace shows the
expanded word; `sh -c 'python3 …'`, the dynamic half on H11's push (the second fake runs), and (c) on H1's;
`set +x` before the launch, HM12. At the base the check fails: no `command -v python3`, two by-name runs.

**Mutants** (each killed by the control named). HM1 the hook reads the reader from the worktree → H7.
HM2 a refusal mapped to "finding" (reject) → H2. HM3 the hook compares a version itself → H1's text check, H2.
HM4 exit 2 or 3 sent down the warn-and-pass path → H4, H5; exit 0 accepted without the admitted line → H5.
HM5 a failed `--show-toplevel` rejects, or prints the worktree remedy with an empty path → H8.
HM6 the signal case signals without having seen the tree → H10's control. HM7 the three blobs read from the ref
by name, three times → H6 (X22j). HM8 the `EXIT` trap removed → H9. HM9 a third flag in the admission argv → H1. HM10 the launch searches `PATH` again (`python3` by name) → H11, both halves. HM11 `command -v python3` kept,
but the admission and the launch run `python3` by name: the admission's search fills bash's command hash before
the second fake exists and the launch reuses it, so the dynamic half sees nothing → H11's xtrace check (b).
HM12 `set +x` before the launch → H11's xtrace check (c), (d). The other spellings H11 kills are listed under
*H11's xtrace check*.
P1a's own mutation rows that quote the launch text are rewritten to the new text, one for one (§13 M1 lists them).

---

## §7 Scope

**Edit set.**
- `.claude/tools/githooks/pre-push` — the II9 block and the header comment (which names this plan beside P1a);
- `.claude/tools/githooks/test_githooks.py` (with H11's xtrace check), `.claude/tools/githooks/githooks_testlib.py`
  (the H1/H11 fake, §6);
- `.claude/tools/test_ecs_mission_ratchet_rev.py` — the launch helper, `RevRepo.run`, `sc_rev_signals`, the two
  docstrings;
- `.claude/tools/ecs_mission_ratchet.py` — its docstring's sentence about `<stdin>` only;
- `scripts/python_pin_testing.py` — `READER_LAUNCH` (NEW) only; `_FAKE_PYTHON3`, `read_python3_argv` and the
  `python3_argv.jsonl` format are not touched. PR-2 adds its other readers (N1, N17; the PR-2 plan §9 SM2);
- P1a's plan — §8's amendments, in place, each with the marker `(amended <landing date> by #<PR-2a>, python-pin
  PR-2a)`;
- this memo. The umbrella's row is in the PR that lands this memo, not in PR-2a's code PR.

**Not touched**: the ratchet's code, `shim.sh`, `install.sh`, the pre-commit hook, `scripts/python_pin.py`, the
driver, `ci.yml`.

**1000-line rule** (`wc -l` at the base): `pre-push` 89; `test_githooks.py` 493; `test_ecs_mission_ratchet_rev.py`
453; `ecs_mission_ratchet.py` 623. **P1a's plan is exactly 1000**: its amendments replace text within existing
lines and add none. The outcome table has one home, §4.3 here; P1a's rows point to it and do not copy it.

**The `tools` timeout** is not re-derived by PR-2a unless its own final-head run would pass `ci.yml`'s rule; the
re-derive is PR-2's (the PR-2 plan §7). The run's duration goes to the PR body.

---

## §8 P1a's ratified text, amended

P1a is landed, so each change below is an amendment of a ratified plan; this memo's plan-review is its review.

| site in P1a (found by its text) | today | amended to |
|---|---|---|
| §2 II9 ("into a variable (a failed read rejects, F) and only then runs it as") | the ratchet text on stdin | the three blobs at their tracked paths in a temporary directory, admission, then the path launch; "§4.2–§4.3 of the PR-2a plan" |
| the F table, row "II9 ratchet: interpreter cannot start (`python3 -I -c ''` fails)" | pass with a warning | "II9 ratchet: the admission step — one row per outcome in the PR-2a plan §4.3 (O1–O7); 'cannot start' (O3) passes with a warning as before" |
| the F table, row "shim: `--show-toplevel`" ("not called … pre-push needs none either"); a pre-push behaviour under a shim-scoped row, because the row already speaks for pre-push and P1a's 1000 lines leave no room for a row of its own | not called | "called by pre-push only to word the not-admitted warning; its failure selects the no-worktree wording and decides nothing" |
| §3's command-line row for `-I` (the `python3 -I -c ''` probe) | names the probe | names the reader launch and the path launch |
| §4.2's sentence "The ratchet is run as in II9, after `python3 -I -c ''` succeeds" | the probe | "after the admission step" |
| §4.5 step 1 ("`__file__`, which is `'<stdin>'` under `python3 -`") | stdin | the reason stays (nothing is read relative to `__file__`); the stdin clause is replaced by "the hook launches a temporary copy" |
| §4.6 *Tests*, the `--rev` test's bullet ("the hook's call shape") | stdin shape | the path shape |
| D5 | warn-and-pass on an interpreter that cannot start | unchanged in substance; gains "a version the pin refuses also passes with a warning, by its own row (PR-2a plan §4.3 O2)" |
| the pair row `F × T` (scope "both"; "a fake `python3` that cannot start cover the warn-and-pass paths") | one fake `python3`: cannot start | "the stub rustfmt and the fake `python3` of the PR-2a plan §6 (cannot start; a version the pin refuses) cover the warn-and-pass paths, fake `gh` errors and the admission's integrity rows (PR-2a plan §4.3 O4–O7) cover refusal" |
| §4.6 *Tests*, the `test_githooks.py` bullet ("a fake `python3` that exits 1 covers the interpreter-cannot-start path") | a fake that exits 1 | "the scratch `origin/main` also carries a pin file and the live reader (`pin_tree`), and the pin helper's fake `python3` (`write_fake_python3`) covers each admission outcome (the PR-2a plan §6)" |
| §11 *Provenance*, the command line "`python3 -c ''` (measured without `-I`; the hook runs" | names the probe as what the hook runs | "(measured without `-I`; the hook's start probe until the PR-2a plan's admission step, §4.2)" — the measurement stays a record |
| §6's control rows "II9 interpreter" and "II9 exit mapping" | the probe's fake | point to H1–H9 and H11 (its dynamic half and its xtrace check) |

**What of P1a still holds**, re-read at the base: II8 (an empty push runs nothing); the exit mapping of the
ratchet's own codes; "every verdict input comes from `<sha>`: the running copy only orchestrates" (§4.5) — the
running copy is now a file in `<tmp>` and still the pinned commit's; the shim's one resolved commit
(`ELIDEX_GITHOOKS_COMMIT`).

---

## §9 Coordination

| lane / program | overlap | handling |
|---|---|---|
| git guards (P1a / P1b, CI/tools) | the hook, its pins, P1a's plan; whether the hooks are installed anywhere is the PM's cut-over state | same lane; the PM is told at landing (§11 step 4) |
| python-pin PR-2 | `READER_LAUNCH`; the ratchet's prelude; limits L6 and L9 of its plan | PR-2 is reviewed against the landed PR-2a |
| every lane | delta 2: a push from a machine not on the pin is no longer judged locally | one sentence in the PM's landing note; no merge blocker arises |

---

## §10 Defer slots (0 of ≤ 3)

None. Two limits are stated ones:
- a `python3` of the pin's version from another source is admitted (decision 170; body §11 T1, T2);
- the hook pins a path, not an interpreter. `PATH` is searched once and the admission and the launch run the same
  `<py>` (§4.2 steps 3–4, r1 F3), but a mise or pyenv shim at `<py>` re-reads its configuration on each run and a
  symlink can be repointed, so another session's `mise use` or `pyenv global` between the admission and the
  launch can make the launch run another interpreter. Resolving `<py>` first (`realpath`) does not close it: a
  mise shim resolves to the `mise` binary. The backstop is the CI `tools` job, which runs the ratchet on the pin
  for every pull request under the required `CI result` check (r1 G1).

---

## §11 Landing checklist and DoD

1. **Preconditions.** The umbrella row's change goes to the PM before the plan-review
   (`.claude/skills/drive/SKILL.md`, the bullet "umbrella plan は plan-review の前に PM へ"). This memo passes
   `/elidex-plan-review`. The row and this memo are on `main`.
2. **Implementation**, then `mise run ci`, `/elidex-review` — PR-2a's own, as for any PR.
3. **A real push, both ways**, with PR-2a's hook run directly as the hook of a scratch clone (P1a's T5 form,
   so no installed hook and no shared ref is touched): on the pin → the ratchet's line and the push passes; with `/usr/bin/python3` (3.9.6)
   first on `PATH`, under I7's isolation → the refusal, W, the push passes. Both transcripts go to the PR body.
4. **Report to the PM**: the outcome table as landed; P1a's amended sites; that PR-2's plan can now be measured
   against `main` and reviewed.

**DoD.**
- [ ] H1–H11 green; HM1–HM12 killed, and every mutant spelling under §6 *H11's xtrace check* killed by the
      assertion named there; each control red at the base where §6 says so;
- [ ] no executable argv and no tracked text launches the ratchet from stdin: §13 M1's three commands, run at
      PR-2a's head (M1 records them at `b4e93693`; the revision argument is replaced), over the population M1
      names, print nothing (P1a's amended sites, §8, no longer quote any of the three texts);
- [ ] P1a's plan still 1000 lines or fewer, each amended site carrying its marker;
- [ ] the two transcripts of step 3 in the PR body;
- [ ] the umbrella row and this memo on `main` before the code PR's first commit.

---

## §12 Pre-review disposition (pointer)

The advisory pre-review of draft 4 at `46e1edd1` numbered ten findings. Those that land in this memo:

| # | finding (short) | fixed in |
|---|---|---|
| 1 | PR-2a needs its own memo and review | this memo; §0; the umbrella's row |
| 2 | the second stdin launch in the `--rev` test; the signal case passes on an early exit | §4.5; H10, HM6; §13 M1 |
| 6 | "anything else" folded integrity errors into warn-and-pass | §4.3 (O1–O7); X22a–X22g; HM2, HM4 |
| 7 | a bare source repository has no worktree to name | §4.4; X22h, H8, HM5; §13 M3 |

From its launch-trace table: the direct-run fallback resolves the ref once (§4.2 step 1; X22j, HM7). Findings 3,
4, 5, 8 and 9 are the PR-2 plan's (its §15); 10 is a false positive. The disposition table itself is the
driver's, in the pre-review file.

---

## §13 Measurements (2026-12-04, at `84d70d0e`; the pin's interpreter by its absolute install path)

No `mise run`, no cargo, no install, no network, no `mise` command at all. The interpreter was
`~/.local/share/mise/installs/python/3.15.2/bin/python3` by path, and macOS `/usr/bin/python3` (3.9.6) under
`env -i HOME=… PATH=/usr/bin:/bin` (no mise on `PATH`, so the refusal's oracle asked nothing). Prototypes lived
in the session's scratch directory: a `git archive` of the base with `scripts/python_pin.py` changed as the PR-2
plan §4.3 says and the PR-2 plan's draft-5 prelude inserted.

- **M1 — the launch sites** (re-measured at draft 1, `b4e93693`, 2026-12-05). **Population**: every tracked file
  except the python-pin plan memos, which describe the change and so quote its texts — each command ends with
  `-- . ':(exclude,glob)docs/plans/2026-1*-python-pin-*.md'`. Without the exclusion, this memo alone adds 3, 1
  and 5 hits. `git grep -c -F -e '-I - --rev' b4e93693 -- <population>` → `pre-push` 2, `test_githooks.py` 4,
  `test_ecs_mission_ratchet_rev.py` 2 (both docstrings), P1a's plan 3 (II9, the §3 `-I` row, the §4.6 `--rev`
  bullet). `git grep -c -F -e '"-I", "-"' b4e93693 -- <population>` → `test_ecs_mission_ratchet_rev.py` 2:
  `RevRepo.run` and the `subprocess.Popen` of `sc_rev_signals`. `git grep -c -F -e "python3 -I -c ''" b4e93693 --
  <population>` → `pre-push` 1, P1a's plan 4 (the F row, the §3 `-I` row, §4.2, §11 *Provenance*). Every P1a hit
  is a site of §8. The four hits in the githooks pin file are the mutation rows that quote the launch text (the
  `|| true` row, the pipe row, the `-I` row and the `>&2` row).
- **M2 — the path launch.** A temporary tree holding the three files (the prototype reader, the pin file, the
  ratchet **with** the draft-5 prelude), cwd the plan's worktree: `python3 -I -S <tmp>/scripts/python_pin.py` on
  the pin → `python-pin: admitted 3.15.2`, exit 0; on 3.9.6 → last line `python-pin: exit 1`. With the pin file
  replaced by `python 3.15` → last line `python-pin: exit 2`. `python3 -I <tmp>/.claude/tools/ecs_mission_ratchet.py
  --rev HEAD` on the pin → `ecs-mission-ratchet: ok (278 allowlisted, 0 new, 0 stale)`, exit 0; on 3.9.6 → the
  refusal, last line `python-pin: exit 1`. The ratchet's text on stdin with the prelude → refused (the PR-2 plan
  §14 M11).
- **M3 — a bare repository.** In a fresh `git init --bare`: `git rev-parse --show-toplevel` → "fatal: this
  operation must be run in a work tree", exit 128; `--is-bare-repository` → `true`.
- **M4 — sizes.** `wc -l` → P1a's plan 1000; `pre-push` 89; `test_githooks.py` 493;
  `test_ecs_mission_ratchet_rev.py` 453. The githooks tests name no pin helper today (`git grep -n -e
  python_pin_testing -e isolated_mise_env -- .claude/tools/githooks .claude/tools/test_ecs_mission_ratchet_rev.py`
  prints nothing; the same search finds both names in `scripts/`).
- **M5 — this memo.** A-iii §3's grep-pass recipe with both strict flags, on the pin by path → nothing, exit 0;
  `main`'s preflight → exit 1 with the one hard fail of §3.
- **M6 — the xtrace check and the function form** (draft 4, 2026-12-05, in the session's scratch directory, on
  `/bin/bash` 3.2.57 and Homebrew bash 5.3.20). A scratch script shaped like §4.2 steps 3–4 (`py=$(command -v
  python3)`, the admission as `err=$("$py" -I -S … 2>&1 >/dev/null)`, the launch `"$py" -I … --rev abc >&2`,
  `exit 0`), run as `bash <script>` with `BASH_ENV` as in §6 and a logging fake `python3` first on `PATH`, and a
  prototype of (a)–(d): the good form passes on both; each of `env python3`, `exec python3`, `command python3`,
  `"$(type -P python3)"`, `p=python3; "$p"`, `p="python3"; "$p"`, `"${X:-python3}"`, `"python3"`, `\python3`,
  HM11's two by-name runs, `sh -c 'python3 …'` and `set +x` fails on both. The admission's trace lands on the
  script's stderr under a redirection on the simple command and under the command substitution; under
  `{ …; } 2>file` it lands in the file and (c) fails. `env 'BASH_FUNC_python3%%=() { echo f; }' <bash> -c
  'command -v python3'` → `python3` on both; the same through `/bin/dash -c 'exec /bin/bash -c …'` → the mise
  shim's path (the function dropped; the reviewer's measurement, reproduced).
  **Draft 5** (2026-12-05, the same two shells, on a copy of the scratch files M6 used at draft 4: the check as §6 now reads,
  a fresh nonce per run, the `BASH_ENV` file of three lines). The good form, and the good form with `[[ $py == /*
  ]]`, pass on both. The three controls of §4.2's constraints:

  | control hook | bash 3.2.57 | bash 5.3.20 |
  |---|---|---|
  | blob via a variable (`b=$(cat <the reader>)`, then `printf '%s\n' "$b"`) | red: a word holding a control character (§4.2) | red: a `$'…'` word (§4.2) |
  | `[ "${py#/}" != "$py" ]` as the absolute-path test | red: (b), the word `${py#/}` ends in `/python3` (§4.2) | red: (b), the same |
  | a `$'…'` word (`m=$'line1\nline2'`) | red: a word holding a control character (§4.2) | red: a `$'…'` word (§4.2) |
  | `m=$'a\tb'` (a control character, no newline) | red: a word holding a control character (§4.2) | red: a `$'…'` word (§4.2) |
  | glued line: the launch's stderr ends without a newline | green with `re.search`; red with the anchored match, (d) | green with `re.search`; red with the anchored match, (d) |
  | inherited `BASH_XTRACEFD=7`, fd 7 open | green, with or without the `unset` (3.2 has no `BASH_XTRACEFD`) | green with the `unset`; without it red, (a), (c), (d), the trace in fd 7 |

  The draft-4 spellings above were rerun through this check on both shells: the good form and the redirection on
  the simple command pass, every other fails, as before.
  **Draft 6** (2026-12-05, the same two shells, `/bin/bash` 3.2.57 and Homebrew bash 5.3.20, on a fresh copy of the
  scratch files of draft 5; the fake `python3` gained two switches, off by default: with `MISE_PYTHON_COMPILE` set the
  admission writes the reader's warning line before `admitted`, and `STUB_RATCHET_EXIT=<n>` makes the launch exit
  `<n>`). The draft-6 good form: `<tmp>` from `mktemp -d` with the `EXIT` trap, `add` appending to
  `<tmp>/reasons` (K2, withdrawn at draft 7), the admission `"$py" -I -S … 2>"$tmp/admit.err" >/dev/null; rc=$?`, the last line by `tail -n 1`,
  the launch, the report `cat`ing `<tmp>/reasons` when it is not empty, `exit 0`.

  | control hook | bash 3.2.57 | bash 5.3.20 |
  |---|---|---|
  | the new good form | green | green |
  | the new good form, `MISE_PYTHON_COMPILE=1` (a warning line before `admitted`) | green | green |
  | the draft-5 good form (`err=$(… 2>&1 >/dev/null)`), `MISE_PYTHON_COMPILE=1` | red: a word holding a control character (§4.2), K1 | red: a `$'…'` word (§4.2), K1 |
  | scratch only: the new good form, `STUB_RATCHET_EXIT=1` (`add` runs; the script ends `exit 0` like the others, the line (d) reads) | green | green |
  | scratch only: the same, the report ending `exit 1` as `flush` does | red: (d) only | red: (d) only |
  | scratch only: P1a's `add` (the variable `reasons` with a literal newline), the ratchet rejecting | red: a word holding a control character (§4.2), K2 | red: a `$'…'` word (§4.2), K2 |

  The three rows marked "scratch only" trace a rejecting push, a shape the real check never sees (it runs only on
  pushes that pass, §6 *The check's scope*); they are why K2 was withdrawn at draft 7, not constraints on the hook.
  The kept part of the draft-6 good form is the admission's: its redirection to `<tmp>/admit.err` and `tail -n 1`.

  The earlier controls were rerun on both shells with the same verdicts: the draft-5 table above (its glued-line
  row on the draft-5 good form; on the new good form the glued trace line is `rc=0`, which no assertion reads, so
  the anchored match stays green there), the two draft-5 good forms, and the draft-4 spellings (the good form and
  the redirection on the simple command pass, every other fails).

**Not measured**: the hook itself (no prototype of the shell was run; steps 1–4 are designed from the measured
pieces; M6 ran a scratch script, not the hook, and not under `git push` or as root); a real `git push` from a bare repository; signals during the hook; whether any checkout has the hooks
installed (the PM's cut-over state); the helper's fake `python3` inside the githooks sandbox.
