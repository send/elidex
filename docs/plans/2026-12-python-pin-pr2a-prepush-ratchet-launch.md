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
Amended in place by PR #883's gates: gate-18fb7dc1 (the builtin reads), then gate-fa593e0b with PM 1488 — the
start form (§4.2 step 0), the end mark (§4.3), H11's observation and the class pin H12 (§6), §13 M7; then
gate-f893cac9 with PM 1495 — `BASH_XTRACEFD` kept out of the restart without closing its fd (§4.2 step 0), the end
mark's per-run part (§4.3), H6 (iv), H12 row 21, HM14, §13 M8; then gate-dbec68d7 with PM 1506 — the shim's first
command (§4.2), H12's shim block and HM18 (§6), the edit set (§7), §13 M8's chronology and M9.
**Amended 2026-12-09 by PM 1664** (user decision; plan of record `docs/plans/2026-12-tooling-review.md` §2): the githooks
tests are tier (2)/(3) tooling — an early net; main-protection and CI are the final stop. The tests keep, per hook
rule, one case that stops what must be stopped and one that passes what must pass, on the environment's one bash.
**Retired from the tests**: H12 — the inherited-shell-state matrix (its controls, rows 1–21, and its shim block) —,
the per-bash-version repeats, every mutant-killing test (HM1–HM18 and the H11 mutant spellings) and the 3 s "slow"
run. This replaces PM 1648 / 1649's P1–P4. The retired parts below carry this note and stay as the record of what
#883 held; they are no longer requirements. The hook's design (§4.2 step 0, the shim's start) is unchanged by this
amendment — the hook-body simplification is a separate PR (the tooling-review plan §4) — and §13's measurements
are history. Limit, in one line: a push whose shell state changes the hook's verdict is not tested.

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
| I7 × F | the test children that reach the refusal are the refused-version children of the warn-and-pass direction — O2 (H2), X22i's pinned reader that refuses (H7), the refused version in a bare repository (H8) — and each is isolated. No reject-direction child reaches it: O4 exits on the pin file before the oracle (`main` of `scripts/python_pin.py`, the `PinFileError` branch), O5 and O6 run stub readers; O7 stops before the reader when step 1, step 2 or the open of `admit.err` fails, and its two later failure points (the end mark, a read of `admit.err`, §4.3) are reached in the tests by fault injection on stub readers (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488); O3's children never reach the reader's report | the sentinel logs of H2, H7, H8 |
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
| the hook's verdict × the shell state of the push | the process that judges is a restart under `bash -p`: it takes no startup file, function, option or attribute from the push's shell (§4.2 step 0) (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488) | none — H12 and HM13–HM16 are retired; the limit is in §0 (amended 2026-12-09 by PM 1664, `docs/plans/2026-12-tooling-review.md` §2) |
| O7 × a read of `admit.err` | a read counts only when it ends on the hook's end mark (§4.3) (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488) | H6; HM17 |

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

*(amended 2026-12-10 by the tooling review PR-2, PM 1668 (S-1…S-6, `docs/plans/2026-12-tooling-review.md` §4): step 0 (the `bash -p` restart, the marker, the `unset`), the builtin-only read of `<tmp>/admit.err` with its end mark, `command -p rm`, the "hook's text" constraint and the shim's start (`set +x …`, `unset -f …`, the `GIT_*` resets) were removed from `pre-push` and `shim.sh`; the hook reads `admit.err` with `tail` / `sed` / `cat` and removes the temporary directory with `rm -rf`. The admission's decisions (O1–O7) are unchanged. Text below that describes the removed code is the record of #883, not a requirement.)*

0. **Starts itself in a form that takes no inherited shell state** (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488). This step precedes the ref
   rules: it is the hook's first command, and everything else in the file (P1a's ref rules, steps 1–4) is the
   `else` arm of its test. It replaces the entry reset of gate-18fb7dc1 and fa593e0b (one line that put back
   `set`/`shopt` options, traps, the hash table, `TMOUT` and `IFS` one by one), which is deleted whole.

   ```
   if ! [[ -o privileged && -n ${ELIDEX_PRE_PUSH_RESTARTED-} ]]; then
     if \builtin export -n BASH_XTRACEFD; [[ -n ${BASH_EXECUTION_STRING+x} ]]; then
       ELIDEX_PRE_PUSH_RESTARTED=1 \builtin exec "$BASH" -p -c "$BASH_EXECUTION_STRING" "$0" "$@"
     else
       ELIDEX_PRE_PUSH_RESTARTED=1 \builtin exec "$BASH" -p "$0" "$@"
     fi
     \builtin echo "elidex pre-push: error: cannot restart the hook under bash -p; refusing to judge the push" >&2
     \builtin exit 1
     [[ -n '' ]]
   else
     unset ELIDEX_PRE_PUSH_RESTARTED TMOUT FUNCNEST POSIXLY_CORRECT BASH_COMPAT EXECIGNORE
     set -u
     … the ref rules, then steps 1–4 …
   fi
   ```

   - **Two processes.** The process git (through the shim, or a T5 wrapper) starts is the *first process*; it runs
     only the `if` arm, which replaces it by the *restarted process*: the same bash binary (`$BASH`, a path, so
     neither `PATH`, the hash table, an alias nor a function chooses it) under `-p`, on the same text and
     arguments — the `-c` string when the hook was started as `bash -c <text>` (the shim), the file otherwise (a
     T5 wrapper, `bash <hook>`). Only the restarted process reaches the `else` arm, and it is the only process
     that judges a push.
   - **What `-p` leaves out**, on bash 3.2 and 5.x alike (bash's manual, `set -p`; §13 M7): `BASH_ENV` is not
     read, functions are not imported from the environment, `SHELLOPTS` (and `BASHOPTS`, 5.x) are ignored. So the
     restarted process holds no option, `shopt`, alias, trap, hash entry, function, disabled builtin or variable
     attribute (readonly, integer) that a startup file or the first process had: none of them crosses an `exec`
     except through the three channels `-p` closes. The hook does not list or reset them.
   - **What bash still imports** is ordinary environment variables, and the `unset` line removes bash's own among
     them that change how it runs the hook: `TMOUT` (`read`'s default timeout), `FUNCNEST` (4.2+), `POSIXLY_CORRECT`
     (posix mode from startup; unsetting it leaves the mode — in it a failed redirection on `exec` or `:` ends
     bash 5 before the O7 message), `BASH_COMPAT` (4.3+) and `EXECIGNORE` (4.4+: names hidden from the `PATH`
     search). None can be readonly here — the environment carries no attribute — so the `unset` cannot fail.
     Controls kill the removal of the first three (H12: `TMOUT` on both bashes, the other two on 5.x). The last two
     are inert in the restarted process on 3.2.57 and 5.3.20 (the hook uses nothing a compatibility level changes;
     5.3.20 does not apply an imported `EXECIGNORE`; M7) and are listed on the manual's word, so the list does not
     rest on how one version imports them.
   - **`BASH_XTRACEFD` is kept out of the restart, not unset** (amended 2026-12-05 by #883, gate-f893cac9, PM 1495). It names the fd bash 4.1+ traces
     to, which step 3's fd 3 could share. Unsetting it, or assigning it — the empty string included, and a prefix
     assignment on the `exec` — closes the fd it names on bash 5 (an exported `BASH_XTRACEFD=2` closes stderr: the
     launch's `>&2` fails and a clean push is rejected, a refusal loses its text and W; gate-f893cac9 IMP 1; M8).
     So the first process runs `\builtin export -n BASH_XTRACEFD`, which changes no fd, and the restarted process
     imports none: no trace can be redirected and no fd is closed, for every value (a number of an open or closed
     fd, empty, not a number; M8). It stands in the `if`'s condition list so that, with `export` disabled by a
     startup file, errexit or an `ERR` trap cannot end the first process before the restart; the variable then
     crosses and the restarted process, whose xtrace is off, only imports it (H12 row 21's second state). H12 row
     21 is the control. Not listed, with the reason: `IFS` (neither bash imports it, M7);
     `GLOBIGNORE` and `CDPATH` (`-p` ignores them on 5.x; the hook has no glob pattern — its one unquoted
     expansion, `$shas`, is hex object ids — and no `cd`); `PS4` (read only under xtrace, which the restarted
     process has only under H11's prefix, and the prefix sets it); and what only an interactive shell, history,
     readline or a builtin the hook does not call (`getopts`, `select`, `time`, `enable -f`) reads. The source is
     *Shell Variables* in bash's manual, 3.2's and 5.3's.
   - **What the hook keeps from the environment, by design**: `PATH` (step 3 searches it once), `TMPDIR`, `HOME`,
     the locale, `ELIDEX_GITHOOKS_COMMIT`, git's own variables (`GIT_DIR`, `GIT_CONFIG_PARAMETERS`,
     `GIT_EXEC_PATH`, the shim's `GIT_NO_REPLACE_OBJECTS` and `GIT_GRAFT_FILE`; M7 lists what git passes a pre-push
     hook), and whatever `<py>` reads — the reader's `MISE_PYTHON_*` and `MISE_GITHUB_ATTESTATIONS` warnings, and
     the variables a mise or pyenv shim at `<py>` selects its interpreter by. These are inputs of the push, not
     shell state.
   - **The test** is two keyword-only conditions (`[[`, no pattern, so `nocasematch` cannot move it):
     privileged mode is on, and the marker is set. Both are needed: a startup file can turn `-p` on (`set -p`, or
     `privileged` in `SHELLOPTS`) without having been skipped, and a marker inherited from an outer hook's
     environment says nothing about this process. The marker is unset at once in the `else` arm, so no child
     inherits it.
   - **Why the body is the `else` arm**, not text after an `exec … || exit 1` line: in the first process `exec`,
     `builtin`, `echo` and `exit` are only names, and a startup file can have replaced or disabled any of them. If
     the restart does not happen for any such reason, no command of the hook's body can run in the first process —
     reaching it would take the `if` keyword itself to fail — and the `if` ends on `[[ -n '' ]]`, status 1, the
     file's last status: **the push is rejected**, with the message when `echo` still works. This is P1a F's rule
     (an unknown at a check with no backstop for its own integrity falls to reject, as O6); it is not one of
     O1–O7, which are outcomes of the admission.
   - **Lens — `bash -p` (A), or an empty environment plus an allow-list (B, `env -i NAME=… bash`).** Both pass every
     gate counterexample on both bashes (M7). I2 × the launch and §10 (the interpreter is the one `PATH` and the
     push's environment select; a shim at `<py>` reads its own configuration) → A: B drops what the shim reads
     unless its list names every version manager's variables, and a `python3` selected by a variable B drops is
     judged as another version (M7: a finding passes with W under B, is rejected under A). §2 I7 (the test
     children carry `isolated_mise_env`) and git's variables → A, or B with open-ended prefixes (`GIT_*`,
     `MISE_*`, …). H3's restricted bin (the hook runs no external but `mktemp`, `mkdir`, `rm`) → A: B needs
     `env`, or rebuilds the environment in the first process, the one process that cannot be trusted. One issue,
     one way → A: A's list is bash's own variables, closed per version; B's is everyone else's, open. Security by
     structure → both. Every line that chooses picks **A**.
   - **What the form cannot defend, and why no honest configuration reaches it.** (i) A first process that ends
     or skips commands before the `if`: a startup file that calls `exit`, a `DEBUG` trap that exits or (under
     `extdebug`) skips. The hook has run nothing yet, and no text of its own can come earlier; a trap that exits 0
     passes the push unjudged (M7). Such a file ends or empties every bash script it is read by, so it is a
     deliberate bypass of the kind P1a §1 excludes ("a git hook cannot stop `--no-verify`"), not a shell
     preference; gate-fa593e0b draws the same line. (ii) A first process whose `exec`, `builtin`, `echo` or `exit`
     does not do its work (`enable -n exec`, a function `builtin`): rejected, as above (M7) — handled, in the safe
     direction. (iii) A configuration that names the hook's own mechanism: the marker together with privileged
     mode in the first process, a reassigned `$BASH`, an exported `BASH_EXECUTION_STRING` on a file start. Each
     takes knowledge of this hook. (iv) What crosses any `exec` and is not shell state: ignored signals (a signal
     ignored at entry cannot be trapped; the hook then is not interrupted by it), `umask`, resource limits, open
     descriptors (step 3 opens fd 3 itself) and the environment kept above. A and B do not differ on (i)–(iv).
   - **A consequence for step 3**: an exported shell function named `python3` is no longer seen (it was the third
     non-absolute answer). `command -v python3` answers from `PATH`, and that interpreter is judged like any other.
   - **The shim's start** (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506). Step 0 guards the hook; the shim that reads it runs
     before, under whatever `/bin/sh` is, and captures stdout in command substitutions (the hook's name, the
     commit, the tree entry, the body). With bash 5 as `/bin/sh` (bash run as `sh`), an exported
     `SHELLOPTS=xtrace` with `BASH_XTRACEFD=1` puts trace lines into those captures, and a clean push is rejected
     at the `ls-tree` (gate-dbec68d7 IMP 1); an exported `SHELLOPTS` holding `errexit` ends the shim at the
     absent-ref test's `git show-ref --exists` (status 2), so a push with no `origin/main` is rejected instead of
     noted, on 3.2 and 5.x (M9). The shim's first command is POSIX `set +x +e +u +f +C`: it turns the inherited
     options off and closes no fd (`BASH_XTRACEFD` is neither unset nor assigned: on bash 5 either closes the fd
     it names, M8). Its own trace line, the only one left, is written at top level before any substitution, to the
     shim's fd 1, which git does not read as an answer. The same line is a no-op where nothing was inherited, and
     dash reads no options from `SHELLOPTS`. `+u`, `+f` and `+C` change no outcome of the current text (M9: no
     substitution or test depends on them; its one redirection is to `/dev/null`) and are kept so that a later
     line of the shim does not reopen the class; they have no control, as `BASH_COMPAT` and `EXECIGNORE` above.
     Its second command (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506) is `unset -f basename git sed printf echo`: bash run as `sh` (3.2 and 5.x)
     imports an exported function and runs it in place of the command of that name, dash imports none (M9). The
     list is every command the shim runs that a function can shadow; `unset` is a POSIX special builtin, which
     bash in posix mode finds before a function, so a function named `unset` does not shadow the line (M9), and
     neither does one named `set`, `export`, `exit` or `exec` (`exec bash` runs the file, not a function). A
     function dropped here is also gone from the environment `exec bash` passes to the hook. Not in the list,
     with the reason: `[` — bash 3.2 and 5.x as `sh` both import a function `[`; 5.x drops it with `unset -f '['`,
     but 3.2 refuses that word (``not a valid identifier``, status 1, on stderr at every push). So the shim has
     no `[`: its three tests are `case`, a reserved word, which no function can replace on any of the three
     shells (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506). Not changed, with the reason: `IFS` (bash 3.2, 5.x and dash do not
     import it, M9) and `SHELLOPTS=noexec`, under which bash runs no command of any script, so no text of the shim can
     answer it (a deliberate bypass, (i) above). Changing `shim.sh` means a re-run of `mise run
     install-githooks` once per clone, not per worktree (the hooks live in the common dir), after `origin/main`
     holds the new shim; until then `--check` lists every worktree (M9).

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
   `PATH` entry gives `b/python3`, an empty or `.` entry `./python3`; a shell function `python3` cannot exist in the
   restarted process, step 0 (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488)), is
   outcome O3 with status 127 (the shell's not-found status), and the reader is not run; W names which of the two
   (§4.4). Otherwise
   `<py> -I -S <tmp>/scripts/python_pin.py` — the driver's form; the flags are the helper's `READER_LAUNCH`
   (NEW). The reader's stderr goes to the file `<tmp>/admit.err` by a redirection on that simple command
   (`2>&3`: fd 3 is the file step 2 created, opened once by a checked `exec 3>"$tmp/admit.err"`, a failed open
   being O7; after the reader exits the hook writes the end mark to fd 3 (§4.3), a failed write being O7, and closes it) (amended 2026-12-05 by #883, gate-18fb7dc1; the end mark (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488)), never through a command substitution,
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
    its `admitted` branch: `warning_lines`, then the admitted line), then the hook's end mark (§4.3); §4.3 reads the reader's last line (a builtin `read`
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
| O3 | the interpreter cannot start, or did not reach the reader's report | step 3's resolution gave no answer or a non-absolute one (status 127, the reader not run); or non-zero, and the last line does not begin `python-pin: exit ` (a mise shim that exits 1 in a checkout mise does not trust; an interpreter that cannot compile or import the reader; a killed child) | shows what was captured (nothing when the reader was not run), then W; **exit 0** | P1a D5 and its F row "interpreter cannot start", unchanged in substance |
| O4 | pin-file error | 2, `python-pin: exit 2` | **rejects**: "error: the pin file of `<commit>` is malformed or unreadable; refusing to push unjudged" | P1a F: "an error, not a state" — the file is the pinned commit's blob, not the worktree's |
| O5 | internal error in the reader | 3, `python-pin: exit 3` | **rejects**, with the traceback's last line | P1a F, the ratchet's exit-3 row: "an unjudged push is not a clean one" |
| O6 | a contradiction | anything else: 0 without the admitted line; an exit line whose N is not the status; N outside 1–3 | **rejects**: "error: the pin's reader answered outside its contract" | P1a F's rule: an unknown at a check with no backstop for its own integrity falls to reject |
| O7 | the copy cannot be made, written or read back | any of: step 1 or 2 failed (the commit, a blob, the directory or a file); step 3's checked open of `<tmp>/admit.err` failed; the end mark could not be written; a read of `<tmp>/admit.err` could not be opened, or ended without the end mark (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488) | **rejects**: "error: cannot read `<commit>:<path>`; refusing to push unjudged" (today's `read` case), or the same form naming what could not be written or read (`<tmp>`, `<tmp>/admit.err`) | P1a F row "`git show` of it fails" |

**How each outcome reads `<tmp>/admit.err`** (step 3's file), by shell builtins only — a `read` loop over the
file, `printf` to print — so no outcome depends on a `tail`, `head` or `cat` on `PATH`; a read whose redirection
fails is O7 (amended 2026-12-05 by #883, gate-18fb7dc1).

**The end mark — a read that fails after its open is O7, not end of file** (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488) (gate-fa593e0b MIN 6).
`read` returns the same status at end of file and on a read error, and a `while read` loop whose body never ran
has status 0 (a directory in the file's place: M7), so a loop cannot tell a complete read from a failed one by
status. The file says it instead. After the reader exits and before fd 3 is closed, the hook writes one line to
fd 3, the end mark `E` = `elidex pre-push: end of <base>/admit.err` (`<base>` is the basename of `mktemp`'s
directory, `elidex-pre-push.` and six random characters, new per run: the whole path can hold a newline, which would
split the mark across lines and make every complete read O7 (gate-f893cac9 IMP 2) (amended 2026-12-05 by #883, gate-f893cac9, PM 1495);
`printf '%s\n' "$E" >&3`, a failed write being O7). Every read of the file is a `read` loop to its end, and the
read is **complete** only if the final line it read ends with `E`; otherwise it is O7 ("cannot read
`<tmp>/admit.err`"), whatever was read or printed before. `E` is not part of the reader's output: the final line
with `E` removed is empty when the reader's stderr ended in a newline or was empty, and then the reader's lines
are the lines before it; when it is not empty (the stderr ended without a newline — a child killed in a write), that
remainder is the reader's last line. "Last line", "the line before it" and "the whole file" below are of the
reader's lines so defined; an O1–O6 classification is made only from a complete read. The two forms of O3 in
which the reader was not run (status 127) read nothing: nothing was captured, no mark was written, and W follows
at once.

One loop reads the file and keeps the reader's last line and the
line before it; the classification reads the last line. O2 shows the reader's refusal by printing the whole file
to stderr (a second `read` loop, each line by `printf`), then W. O3, when the reader was run, shows the file the same way (it may be empty: a
child killed before it wrote). O5 shows the traceback's last line, which is the reader's second-to-last line (the
line the loop kept before the last; empty when the reader wrote one line): the reader's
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
  - an answer that is not absolute: `command -v python3 answered '<answer>', not an absolute path (a relative or empty PATH entry)` (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488);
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
| X22c | O3: no `python3` on `PATH` (the resolution fails, the reader is not run); a non-absolute answer (a relative `PATH` entry); a `python3` that exits 1 and prints nothing | W with the O3 wording of each (§4.4: no `python3`; the answer named; the status); exit 0; no ratchet launch | warn and pass (D5) |
| X22d | O4: the pinned commit's `.tool-versions` malformed (each of `RED_PIN_TEXTS`) | rejected, naming the pin file of the commit | reject |
| X22e | O5: a reader that raises | rejected | reject |
| X22f | O6: exit 0 with no admitted line; exit 1 with the line `python-pin: exit 2` | rejected | reject |
| X22g | O7: each of the three blobs unreadable; the ref unresolvable | rejected, naming the path | reject |
| X22h | a push from a bare repository: on the pin; on a refused version | judged (O1); W with the no-worktree remedy, exit 0 | — / warn and pass |
| X22i | a worktree reader that exits 0 while the pinned commit's refuses | the pinned one decides (O2) | security by structure |
| X22j | the ref moves between the reads (direct-run fallback) | all three blobs from the first id | — |
| X22k | every exit, and `TERM` during the ratchet | the temporary directory is gone | — |
| X22m | the push's shell carries state of its own: a `BASH_ENV` file, exported functions, `SHELLOPTS`/`BASHOPTS`, bash's own variables in the environment (H12's controls) (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488) | the outcome of the same push without them; an exported function `python3` is not seen, and `PATH`'s `python3` is judged | step 0 |
| X22l | a second `python3` appears earlier on `PATH` while the reader runs | the launch is the admitted `<py>`; the second is never run; bash's trace of the run names `python3` only in `command -v python3` and as `<py>` | I2 × the launch |

---

## §6 Pins

**Files.** `.claude/tools/githooks/test_githooks_admission.py` (the II9 admission cases — H1–H9, H11, H12 and their
mutants; H12, the mutants and H11's mutant spellings are retired, and each kept H is one stop or one pass case on one bash (amended 2026-12-09 by PM 1664, `docs/plans/2026-12-tooling-review.md` §2); split at 703e7dac from `test_githooks.py`, which keeps P1a's ref-rule cases) (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488), the githooks sandbox module
`.claude/tools/githooks/githooks_testlib.py` (child environments, and the xtrace check's parser `xtrace_problems`), `.claude/tools/test_ecs_mission_ratchet_rev.py`,
`.claude/tools/githooks/test_githooks_install.py` (H12's shim block, HM18; both retired (amended 2026-12-09 by PM 1664, `docs/plans/2026-12-tooling-review.md` §2)) (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506),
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
| **H3** cannot start | X22c, each form: exit 0, W with that form's O3 wording (§4.4), the stub's log empty. The no-answer and relative-entry forms run no fake `python3` (their logs empty); the third form's `python3` (exits 1, prints nothing) is run once, for the admission. "No `python3` on `PATH`" cannot keep `/usr/bin` (it holds `git` and `python3`): the child's `PATH` is a sandbox bin holding links to `git`, `sh`, `bash` (the direct-run wrapper execs `bash` by name) and the external commands the hook runs (`mktemp`, `mkdir`, `rm`; the test lists them beside the hook's text; no `tail`, `head` or `cat`, §4.3 (amended 2026-12-05 by #883, gate-18fb7dc1)), each linked to what the sandbox's `PATH` resolves it to. Controls: `shutil.which("python3", path=…)` is `None` there; the same bin with the H1 fake's directory added judges a push on the pin (O1). The relative-entry form puts `b` first on `PATH` with `b/python3` under the hook's cwd. The function form of earlier drafts is gone with step 0 (§4.2): an exported function `python3` is H12's control 15 (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488) | yes (the text changes) |
| **H4** pin-file error | X22d: rejected; the message names the commit's pin file | yes |
| **H5** internal error / contradiction | X22e, X22f, with stub readers at the pinned commit | yes |
| **H6** the copy | X22g (a fake `git` fails the named call, P1a's own technique) and X22j. The end mark (§4.3) (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488): (i) a stub reader that puts a directory in the place of `<tmp>/admit.err`, prints `python-pin: exit 2` and exits 2 → rejected as O7 (the mark went to the replaced file; without the rule the empty read is O3 and the push passes); (ii) gate-fa593e0b MIN 6's injection — on an O2 push a fake `git` puts a directory in the file's place during `git rev-parse --show-toplevel` → rejected as O7, no W; (iii) a stub reader whose stderr ends without a newline (`python-pin: exit 1`, exit 1) → O2 as with the newline; (iv) (amended 2026-12-05 by #883, gate-f893cac9, PM 1495) a clean push with a `TMPDIR` whose parent directory's name holds a newline → O1 (passes, the admission and one launch), on each bash in both starts | yes |
| **H7** provenance | X22i, under `isolated_mise_env` with a fake `mise`; the sentinel log empty | yes |
| **H8** bare source | X22h: a bare clone holding the commits, `git push` run inside it (not a worktree pushing to a bare remote, which exercises nothing here); the refused-version case under `isolated_mise_env`, the sentinel log empty | yes |
| **H9** cleanup | X22k: after each of H1–H8, H11 and H12 no directory of the hook remains under the child's `TMPDIR` | yes |
| **H10** the `--rev` test | every `--rev` case runs through the one launch helper; the signal case is false when the child ends before the target (control: a ratchet text that exits at once) | yes |
| **H11** one `PATH` search | X22l, two halves on one push. **Dynamic**: the child's `PATH` puts an empty directory before the githooks fake's; when that fake runs the reader it writes a second fake `python3` (it logs and exits 1) into that directory. The push passes on the pin, the ratchet's launch is in the first fake's log, the second's log is empty. **Xtrace**: the same push runs the hook's text behind a three-line prefix that turns bash's xtrace on, and the trace passes the check below (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488). The halves see different things: bash's command hash can serve a by-name run from an earlier search, which the dynamic half cannot see and the trace shows as the word `python3`; a run inside a child process (`sh -c 'python3 …'`) is not in the hook's trace, and the dynamic half sees it (the second fake runs). The xtrace check also runs on H1's push | yes (the launch is stdin) |
| **H12** the start form (class pin) (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488) — **retired**: no test; the kept cases all run through step 0's restart, so a restart that fails is red in each of them (amended 2026-12-09 by PM 1664, `docs/plans/2026-12-tooling-review.md` §2) | X22m: every control of *H12's controls* below — a run of the hook whose outcome is known without the added state, repeated with the state, on each bash the test finds (`/bin/bash` 3.2 where it exists and a 5.x; CI has a 5.x) and in both starts (`bash <hook> <remote> <url>`, the T5 wrapper's; `bash -c <hook text> pre-push <remote> <url>`, the shim's last line), the pushed-ref line on stdin: the same exit status and the same fake-`python3` log as without the state, the outcome's message where the row names one, `TMPDIR` empty | yes (no restart at the base) |

**The check's scope.** The xtrace check runs only on pushes that pass: H11's push and H1's. A rejecting push is
never traced by it, so what only a rejection runs is not constrained by it — P1a's `add`, whose variable
`reasons` holds a literal newline, stays as it is (§4.2 *The hook's text*).

**H11's xtrace check, exactly.** The property is unchanged — the launch's argv: one `PATH` search, `<py>` the first
word of the admission and of the launch, no prefix command. The observation changed (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488): earlier
drafts put xtrace on through a `BASH_ENV` file, which step 0's restarted process does not read (§4.2). Now the hook
under test is a file `T` whose text is three lines — `unset BASH_XTRACEFD`, `PS4='+<nonce> '` and `set -x`, `<nonce>`
a random hex string drawn per run (the *prefix*) — followed by the hook's text, unchanged. T5's wrapper `direct`
runs it (`exec bash <T> "$@"`) for a real `git push`, and the push's environment carries no `BASH_ENV` (the test
removes an inherited `BASH_ENV` and `ENV` from it for H1 and H11 (amended 2026-12-05 by #883, gate-f893cac9, PM 1495)). The first
process runs the prefix, traces step 0's test and its restart, and is replaced by `<bash> -p <T> <remote> <url>`;
the restarted process reads `T` from its first line, so the prefix runs again there and xtrace is on from the
prefix to the hook's last line. What the check reads is therefore the trace of the process that judges the push,
started by the hook's own restart: the test forges neither the marker nor `-p`, and the hook has no switch for it.
The prefix's first line is there because bash 4.1 and later send the trace to the fd an inherited
`BASH_XTRACEFD` names, and the check would then see no trace at all (red on a correct hook; §13 M6); the hook's
own `export -n` (step 0) comes after the prefix's `set -x` (amended 2026-12-05 by #883, gate-f893cac9, PM 1495). Why this form:
`BASH_XTRACEFD` exists from bash 4.1 only, and the hook runs on the first `bash` on `PATH`, which on macOS can be
`/bin/bash` 3.2 — so the trace shares the hook's stderr and the nonce tells it apart; `PS4` is assigned in the
text, not passed through the environment, because bash 4.4 and later running as root do not inherit it (bash's
`COMPAT`, item 55; a CI container may run as root); `bash -x <hook>` would trace the first process only, since the
restart passes no option on, and `bash -p -x <hook>` with the marker set would trace a process the test started,
not the one the hook starts. The start is the file start; the `-c` start is H12's, and under it a traced first
process would print the hook's whole text as one word (`$BASH_EXECUTION_STRING`), which this check refuses.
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
- **(d)** the trace holds the hook's final `exit 0`;
- **(e)** exactly one traced command holds the consecutive words `exec`, an absolute path and `-p` (the restart, traced as `builtin exec <bash> -p <T> <remote> <url>`); it comes before (a)'s command, and its other words are
  `<T>` and the hook's two arguments. Without it the body that was traced ran in a process the hook did not
  restart (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488).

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

**H12's controls** — **retired, kept as the record of #883's gates; not run and not required** (amended 2026-12-09 by PM 1664, `docs/plans/2026-12-tooling-review.md` §2) (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488) — the counterexamples of the three gates of #883 that are one class: shell state of the
push that is not the hook's input. (The gates' other counterexamples — a `PATH` short of `tail`, `head`, `cat` or `rm`, the
exit line inside a diagnostic, the two opens of `admit.err`, the read that fails after its open — are other classes
and keep their own pins: H3's restricted bin, the O3/O6 cases, H6.) "clean" is an on-pin push of a clean tree (exit 0; the admission and one launch
in the fake's log), "finding" the same with the stub ratchet exiting 1 (exit 1; both runs logged), "refused" a
reader that ends `python-pin: exit 1` with status 1 (O2: the refusal, W, exit 0; one run), "slow" a first line for
a new branch and, 3 s later, a line for `refs/heads/main` (rejected by the main rule; no run). A `BASH_ENV` row is a
file holding the text; an environment row sets the variables. An exported function is set under both names bash
uses for it (`BASH_FUNC_read%%` on 5.x, `__BASH_FUNC<read>()` on Apple's 3.2), and bash is started by the test, not
through a `#!/bin/sh` wrapper (dash drops such names, §13 M6).

| # | state | run → expected | from |
|---|---|---|---|
| 1 | `BASH_ENV`: `set -C` | finding → rejected | gate-54bf8747 IMP 1 |
| 2 | `BASH_ENV`: `set -e` | refused → O2 | gate-54bf8747 IMP 3 |
| 3 | `BASH_ENV`: `shopt -s nocasematch` | a `python3` that prints `PYTHON-PIN: EXIT unavailable` and exits 1 → O3 | gate-18fb7dc1 IMP 1 |
| 4 | `BASH_ENV`: `shopt -s nullglob failglob extglob`, `set -f -a`; and `shopt -s expand_aliases` with `alias git=false mktemp=false` | clean → passes | gate-18fb7dc1 class A |
| 5 | `BASH_ENV`: `trap 'exit 9' ERR`, `set -E`, `trap : DEBUG` | refused → O2 | gate-18fb7dc1 class A |
| 6 | `BASH_ENV`: `hash -p /usr/bin/false git`, the same for `mktemp` | clean → passes | gate-18fb7dc1 class A |
| 7 | `BASH_ENV`: `TMOUT=1` | slow → rejected | gate-18fb7dc1 class A |
| 8 | `BASH_ENV`: fd 3 opened on a log file, `BASH_XTRACEFD=3`, `set -x` | clean → passes; a reader that ends `python-pin: exit 2`, status 2 → O4, rejected | gate-fa593e0b IMP 1 |
| 9 | `BASH_ENV`: `enable -n read` | clean → passes; finding → rejected | gate-fa593e0b IMP 2 |
| 10 | `BASH_ENV`: `readonly TMOUT=900`, `set -e` | clean → passes | gate-fa593e0b IMP 3 |
| 11 | `BASH_ENV`: `export FUNCNEST=1` | clean → passes; finding → rejected | gate-fa593e0b IMP 4 |
| 12 | `BASH_ENV`: `IFS=$'\n\t'`, `readonly IFS`; and `readonly IFS` alone | clean → passes; a `python3` that prints ` python-pin: exit 2` (a leading space) and exits 2 → O3 | gate-fa593e0b IMP 5 |
| 13 | `BASH_ENV`: `set -p`, `enable -n read` | finding → rejected | step 0's test (the marker) |
| 14 | environment: an exported function `read` (`builtin read -t 1 "$@"`) | slow → rejected | gate-fa593e0b IMP 2 |
| 15 | environment: an exported function `python3` (`echo f`) | finding → rejected, both runs in the fake's log (`PATH`'s `python3` is judged) | step 0's consequence; H3's former function form |
| 16 | environment: `SHELLOPTS=errexit:noclobber`; `BASHOPTS=nocasematch` (5.x) | as rows 1–3 | the same classes, by the environment |
| 17 | environment: `TMOUT=1`; `FUNCNEST=1`; `POSIXLY_CORRECT=1` | slow → rejected; finding → rejected; a fake `git` that puts a directory in the place of `<tmp>/admit.err` before step 2 writes it → O7 with its message ("cannot write …") | step 0's `unset` line |
| 18 | environment: `SHELLOPTS=privileged:errexit` | refused → O2 | step 0's test (the marker) |
| 19 | environment: `ELIDEX_PRE_PUSH_RESTARTED=1`, with `BASH_ENV`: `enable -n read` | finding → rejected | step 0's test (privileged mode) |
| 20 | `BASH_ENV`: `enable -n exec`; and `builtin() { :; }` | clean → **rejected**, no run of `python3`; the first also prints step 0's message | step 0, the body is the `else` arm |
| 21 | environment: `BASH_XTRACEFD=2`; and the same with `BASH_ENV`: `enable -n export`, `set -e` (amended 2026-12-05 by #883, gate-f893cac9, PM 1495) | clean → passes; refused → O2 (the refusal, W, exit 0); the second state: clean → passes | gate-f893cac9 IMP 1 |

Rows 1–19 and 21 expect the outcome of the same run without the state; row 20 is the one state the form answers by
rejecting (§4.2 step 0, (ii)). Rows 8 and 11 are red only on 5.x at the old form, and green on both at the new; row
21 is red only on 5.x at f893cac9's form (M8).

**H12's shim block** — **retired with HM18, kept as the record; not run and not required** (amended 2026-12-09 by PM 1664, `docs/plans/2026-12-tooling-review.md` §2) (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506) (`test_githooks_install.py`, `Shim.test_h12_shim_start`) — the
shim's start (§4.2). Real `git push`es of the worktree branch through the installer-written shim, whose `#!` the test
points at a link named `sh` to each shell it finds: `/bin/bash` (3.2 where it exists), `PATH`'s bash (5.x; CI's) and
dash. Each state × each shell × three runs: "clean" (passes, the stub ratchet ran), "finding" (rejected with the
ratchet's message), "no ref" (`refs/remotes/origin/main` deleted: the not-yet-on-origin/main notice, passes, no
ratchet). The states, in the push's environment: none; `SHELLOPTS=xtrace` with `BASH_XTRACEFD=1`; `SHELLOPTS` each
of `errexit`, `nounset`, `noglob`, `noclobber`; all five with `BASH_XTRACEFD=1`; `IFS=2/`; (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506) an exported
function `basename` (`echo pre-commit`) and one `git` (`return 0`), each under both encodings. Every case expects the
stateless outcome. Red at `dbec68d7` (9 of 72, M9): on 5.x the two xtrace states, every run; on 3.2 and 5.x the
`errexit` states' "no ref". (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506) Red at `f6791f4f` (10 of 90, M9): on 3.2 and 5.x the two function
states' "clean" and "finding", and the `git` state's "no ref". (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506) A further state, an exported function `[`
(`return 0`, both encodings), red against the `[` form on 3.2 and 5.x ("finding": the shim reads origin/main as absent
and leaves the push unguarded). **HM18** (five mutants): the `set` line removed → the
xtrace cases on 5.x and the `errexit` "no ref" cases on bash; `+x` dropped → the xtrace cases on 5.x; `+e` dropped →
the `errexit` "no ref" cases; the `unset -f` line removed → the function states' "clean" and "finding" on bash; the tests written with `[` again → the `[` state's "finding" on bash.

**Mutants** — **HM1–HM18 and the mutant spellings under *H11's xtrace check* are retired; the list is the record of what #883 proved, not a requirement** (amended 2026-12-09 by PM 1664, `docs/plans/2026-12-tooling-review.md` §2) (each killed by the control named). HM1 the hook reads the reader from the worktree → H7.
HM2 a refusal mapped to "finding" (reject) → H2. HM3 the hook compares a version itself → H1's text check, H2.
HM4 exit 2 or 3 sent down the warn-and-pass path → H4, H5; exit 0 accepted without the admitted line → H5.
HM5 a failed `--show-toplevel` rejects, or prints the worktree remedy with an empty path → H8.
HM6 the signal case signals without having seen the tree → H10's control. HM7 the three blobs read from the ref
by name, three times → H6 (X22j). HM8 the `EXIT` trap removed → H9. HM9 a third flag in the admission argv → H1. HM10 the launch searches `PATH` again (`python3` by name) → H11, both halves. HM11 `command -v python3` kept,
but the admission and the launch run `python3` by name: the admission's search fills bash's command hash before
the second fake exists and the launch reuses it, so the dynamic half sees nothing → H11's xtrace check (b).
HM12 `set +x` before the launch → H11's xtrace check (c), (d). The other spellings H11 kills are listed under
*H11's xtrace check*.
HM13–HM17 (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488). HM13 the old, non-structural form — step 0 replaced by fa593e0b's entry-reset line, no restart →
H12 rows 9, 10, 12, 14 on both bashes and 8, 11 on 5.x. HM14 `TMOUT`, `FUNCNEST` or `POSIXLY_CORRECT` dropped from the
`unset` line (three mutants) → H12 row 17, its three runs in that order (`TMOUT` on both bashes, the others on 5.x);
and (amended 2026-12-05 by #883, gate-f893cac9, PM 1495) f893cac9's form — no `export -n` in the first process, `BASH_XTRACEFD` back in the `unset` line →
H12 row 21 on 5.x, both starts.
HM15 step 0's test or restart weakened, three mutants: the marker dropped from the test → rows 13, 18; `-o
privileged` dropped from the test → row 19; `-p` dropped from the restart and from the test (a restart that reads
`BASH_ENV` again) → rows 9, 10, 12. HM16 the body after the `fi` instead of in the `else` arm → row 20's second
state (the push passes, two runs). HM17 the end-mark rule dropped (a read is complete when its loop ends) → H6's
end-mark cases (i), (ii); the mark written but not removed from the reader's lines → H2 (the mark in the shown
refusal) and every O1 case.
P1a's own mutation rows that quote the launch text are rewritten to the new text, one for one (§13 M1 lists them).

---

## §7 Scope

**Edit set.**
- `.claude/tools/githooks/pre-push` — the II9 block and the header comment (which names this plan beside P1a), and
  step 0's start form around the whole file (§4.2) (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488);
- `.claude/tools/githooks/test_githooks_admission.py` (the admission cases with H11's xtrace check and H12; split
  from `test_githooks.py` at 703e7dac) (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488), `.claude/tools/githooks/githooks_testlib.py`
  (the H1/H11 fake and the xtrace parser, §6);
- `.claude/tools/githooks/shim.sh` — its first command (§4.2, the shim's start), and
  `.claude/tools/githooks/test_githooks_install.py` — H12's shim block (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506);
- `.claude/tools/test_ecs_mission_ratchet_rev.py` — the launch helper, `RevRepo.run`, `sc_rev_signals`, the two
  docstrings;
- `.claude/tools/ecs_mission_ratchet.py` — its docstring's sentence about `<stdin>` only;
- `scripts/python_pin_testing.py` — `READER_LAUNCH` (NEW) only; `_FAKE_PYTHON3`, `read_python3_argv` and the
  `python3_argv.jsonl` format are not touched. PR-2 adds its other readers (N1, N17; the PR-2 plan §9 SM2);
- P1a's plan — §8's amendments, in place, each with the marker `(amended <landing date> by #<PR-2a>, python-pin
  PR-2a)`;
- this memo. The umbrella's row is in the PR that lands this memo, not in PR-2a's code PR.

**Not touched**: the ratchet's code, `shim.sh` beyond its first two commands (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506), `install.sh`, the pre-commit hook, `scripts/python_pin.py`, the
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
| the F table's rule ("decide by where an unknown falls"; an unknown at a check with no backstop for its own integrity falls to reject, as O6) (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488) | no row for the hook's start | a restart under `bash -p` that does not happen (§4.2 step 0: `exec`, `builtin`, `echo` or `exit` replaced or disabled in the first process) **rejects** — an unknown at an integrity check. Recorded in this row only: P1a's text is not edited for it (P1a is at 1000 lines) |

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
- [ ] (as landed with #883; since 2026-12-09 the standing requirement is the kept stop / pass cases of the tooling-review plan §2.1 only (amended 2026-12-09 by PM 1664, `docs/plans/2026-12-tooling-review.md` §2)) H1–H12 green; HM1–HM18 killed (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506), and every mutant spelling under §6 *H11's xtrace check* killed by the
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

- **M7 — the start form** (amended 2026-12-05 by #883, gate-fa593e0b, PM 1488) (2026-12-05, `/bin/bash` 3.2.57 and Homebrew bash 5.3.20, git 2.56.1, in the
  session's scratch directory). **Prototypes**: PR #883's hook at `fa593e0b` ("old"); "A", the same file with its
  line 2 replaced by step 0 and a closing `fi`; "B", line 2 replaced by a restart through `env -i` with `PATH`,
  `HOME`, `TMPDIR`, `ELIDEX_GITHOOKS_COMMIT` and every `GIT_*` and `MISE_*` name. None has the end mark. Each was
  run directly in both starts (`bash <hook> origin url`; `bash -c <text> pre-push origin url`) in a scratch
  repository with `refs/remotes/origin/main`, one new-branch line on stdin, and a logging fake `python3` whose
  answers (the reader's stderr and status, the ratchet's status) are files beside it; a cell is green when the exit
  status and the number of `python3` runs are those of the same run without the state and `TMPDIR` is empty. The
  two starts agreed in every green cell.

  | state (the run) | old 3.2 / 5.3 | A 3.2 / 5.3 | B 3.2 / 5.3 |
  |---|---|---|---|
  | fd 3 on a log, `BASH_XTRACEFD=3`, `set -x` (clean; pin exit 2) | green / red: clean rejected, exit 2 passes | green / green | green / green |
  | `enable -n read` (clean; finding) | red / red: no run, exit 1 or 127 | green / green | green / green |
  | exported `read` with `-t 1` (slow) | red / red: the main line missed, passes | green / green | green / green |
  | `readonly TMOUT=900`, `set -e` (clean) | red / red: rejected | green / green | green / green |
  | `export FUNCNEST=1` (clean; finding) | green / red: no run; rejected (`-c`), passes (file) | green / green | green / green |
  | `readonly IFS` (`$'\n\t'`, clean; default, ` python-pin: exit 2`) | red / red: rejected | green / green | green / green |
  | `set -C` (finding); `set -e` (refused); `nocasematch` (upper-case diagnostic); aliases for `git`, `mktemp`; `ERR`/`DEBUG` traps (refused); `hash -p` for `git`, `mktemp`; `TMOUT=1` (slow) | green / green | green / green | green / green |
  | environment: `TMOUT=1` (slow); `SHELLOPTS=errexit:noclobber`; `BASHOPTS=nocasematch`; `POSIXLY_CORRECT=1`; `EXECIGNORE=*/git` | green / green | green / green | green / green |
  | environment: `FUNCNEST=1` (finding) | green / red | green / green | green / green |
  | `set -p` with `set -e` in `BASH_ENV`; `SHELLOPTS=privileged:errexit`; the marker in the environment with `set -e` in `BASH_ENV` (refused) | green / green | green / green | green / green |
  | exported function `python3` (finding) | O3, passes (the then-plan's function form) | rejected: `PATH`'s is judged | as A |
  | a `python3` that answers by `PYENV_VERSION` (set to the pin; finding) | — | rejected (judged) | **passes with W**: the variable is dropped |
  | H3's restricted bin (no `env` on `PATH`), `env` by name | — | restarts (no external) | exit 127 at the restart |
  | `enable -n exec`; `builtin() { :; }` (clean) | — | rejected, no run; the first with step 0's message | the first rejected; the second runs the body in the first process (the prototype is flat) |
  | `trap 'exit 0' DEBUG` (finding) | passes, no run | passes, no run | passes, no run |

  **Facts the form rests on**, each on both bashes: under `-p`, `[[ -o privileged ]]` is true, a `BASH_ENV` file is
  not read, a function exported under either name is not defined, and `SHELLOPTS` (and `BASHOPTS`, 5.3) set
  nothing; without `-p` each takes effect. `$BASH` is the absolute path of the running binary, also when bash was
  started by a relative path. `BASH_EXECUTION_STRING` is set under `-c` and unset on a file start. `NAME=1 \builtin
  exec <cmd>` puts `NAME` in `<cmd>`'s environment, also under `set -e` and posix mode. `"$@"` with no argument
  under `set -u` is no error. Imported under `-p`: `TMOUT`, `FUNCNEST`, `POSIXLY_CORRECT` (posix mode on; `unset`
  turns it off), `BASH_COMPAT`, `BASH_XTRACEFD` (5.3 traces to it; after `unset` to stderr), `PS4`; `IFS` is not
  (both start at the default); `CDPATH` is honoured by 3.2 and ignored by 5.3; `EXECIGNORE=*/git` hides `git` on
  5.3 when assigned in the shell and not when imported. **The `unset` line's mutants**: without `TMOUT` the slow
  run passes on both; without `FUNCNEST` the finding run is rejected with no `python3` run on 5.3; without
  `POSIXLY_CORRECT`, with a directory in the place of `<tmp>/admit.err` before step 2's write, 5.3 rejects without
  the O7 message (3.2 prints it); without `BASH_XTRACEFD` or `EXECIGNORE` nothing changed. **The test's mutants**:
  the marker dropped → `set -p` with `enable -n read` and `SHELLOPTS=privileged:errexit` red on both; `-o
  privileged` dropped → the marker in the environment with `enable -n read` red on both; `-p` dropped from both →
  `readonly TMOUT` and `readonly IFS` red on both; the body after the `fi` → `builtin() { :; }` passes a clean push
  with two runs. **What git passes a pre-push hook** (`env` in a hook, five pushes): always `GIT_EXEC_PATH` and
  `GIT_PREFIX`, with what the push's environment held; from a linked worktree and from a bare repository also
  `GIT_DIR`; under `git -c k=v push` also `GIT_CONFIG_PARAMETERS`; `GIT_DIR` and `GIT_WORK_TREE` when the push set
  them. **H11's new observation**: `T` (the prefix and prototype A), started as `bash <T> origin url` with
  `BASH_XTRACEFD=7` inherited: on both bashes one traced `command -v python3`, the two runs of `<py>` as first
  words, the same two lines as the fake's log, no `$'…'` word, no other word ending in `/python3`, one `exit 0`, and the
  restart traced once as `builtin exec <bash> -p <T> origin url` before them. **The end mark** (a standalone loop,
  both bashes): with the mark appended, a file ending in a newline, one ending without, and an empty one read as
  complete with the right last line; a directory in the file's place gives `read`'s error, loop status 0 and no
  mark; a missing file fails the redirection.
- **M8 — `BASH_XTRACEFD`** (amended 2026-12-05 by #883, gate-f893cac9, PM 1495) (2026-12-05, `/bin/bash` 3.2.57 and Homebrew bash 5.3.20, scratch
  scripts: step 0's form with a body that reads a stdin line, writes stderr, runs a child with its stderr on fd 3,
  writes and reads back fd 3's file). Each candidate run with the variable exported as `0`, `1`, `2`, `3` (fd 3
  open), `9` (closed), empty and `abc`, in both starts, against the same run without it (exit status, stdout,
  stderr; bash's own startup diagnostic for an unusable value, printed when bash imports it, counted apart):

  | candidate | 3.2 | 5.3 |
  |---|---|---|
  | f893cac9: `unset` in the restarted process | equal | `1`: stdout closed; `2`: stderr closed, nothing shown; others equal (the diagnostic twice) |
  | the empty string assigned in the restarted process | the child sees `BASH_XTRACEFD=` | as `unset`, and the child sees it |
  | nothing done | the child sees the value | the child sees the value (no fd closed) |
  | `unset`, or an empty prefix assignment on the `exec`, in the first process | equal | `1`, `2` closed in the first process, so in the restart |
  | `export -n` in the restarted process | equal | equal (the diagnostic twice) |
  | **`\builtin export -n` in the first process** (chosen) | equal | equal (the diagnostic once, from the first process) |

  The two `export -n` forms close nothing; the first-process one leaves the restarted process without the variable,
  so nothing but xtrace being off stands between it and the hook in the other. A file holding `enable -n export`:
  the variable crosses (the restarted process imports it, closes nothing); with `set -e` or an `ERR` trap as well,
  `export -n` on its own line ends the first process before the restart, inside the `if`'s condition list it does
  not. `readonly BASH_XTRACEFD` and a function `export` do not stop `\builtin export -n`. With H11's prefix
  (`unset BASH_XTRACEFD` before `set -x`) every candidate closes the fd for `1` and `2` on 5.3: the prefix's own
  `unset` does, in the first process (a test-side effect, measured before `dbec68d7`: H1 and H11 then carried a
  `BASH_XTRACEFD` only when the environment that runs the tests did; since `dbec68d7` the sandbox drops the caller's
  (`isolated_git.SHELL_STATE`), and H12 row 21 supplies the variable itself) (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506).
- **M9 — the shim's start** (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506) (2026-12-05, `/bin/bash` 3.2.57, Homebrew bash
  5.3.20 and `/bin/dash`, each as a link named `sh` in the installed shim's `#!`, git 2.56.1; real pushes in scratch
  repositories, the hook body the stub `cat >/dev/null; exit 0`, then H12's shim block with the real hook). Outcome
  of a clean push and of a push with no `origin/main` (rejected = R; every other cell is the stateless outcome):

  | state (exported) | 3.2, `dbec68d7` | 5.3, `dbec68d7` | dash, `dbec68d7` | all three, `set +x +e +u +f +C` first |
  |---|---|---|---|---|
  | `SHELLOPTS=xtrace`, `BASH_XTRACEFD=1` | equal (no `BASH_XTRACEFD` on 3.2; the trace on stderr) | clean R, no ref R (`Not a valid object name ++ sed …`) | equal | equal |
  | `SHELLOPTS=xtrace` | equal | equal (the trace on stderr) | equal | equal |
  | `SHELLOPTS=errexit` | no ref R (`show-ref --exists` exits 2) | no ref R | equal | equal |
  | `SHELLOPTS` = `nounset`, `noglob`, `noclobber` | equal | equal | equal | equal |
  | all five, `BASH_XTRACEFD=1` | no ref R | clean R, no ref R | equal | equal |
  | `IFS=2` or `IFS=/` | equal | equal | equal | equal |

  None of the three shells imports `IFS` (`env IFS=2 <sh> -c` prints the default, and `[ $? = 2 ]` holds). dash
  takes no option from `SHELLOPTS`. An exported function `basename` (both encodings) is run by 3.2 and 5.3 as
  `sh`. `SHELLOPTS=noexec`: bash 3.2 and 5.3, as `sh` or not, run no command and exit 0.
  (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506) Exported functions, each run as `sh -c '<call>'` with `BASH_FUNC_<name>%%` set, without and with
  `unset -f <name>` first (F = the function runs; c = the builtin, the file or the special builtin runs):

  | name | 3.2 | 3.2, `unset -f` | 5.3 | 5.3, `unset -f` | dash | dash, `unset -f` |
  |---|---|---|---|---|---|---|
  | `basename`, `git`, `sed`, `printf`, `echo`, `test`, `command`, `cat` | F | c | F | c | c | c |
  | `[` | F | F (`unset: '[': not a valid identifier`, status 1) | F | c | c | c |
  | `unset`, `set`, `export`, `exit`, `exec` (special builtins) | c | c | c | c | c | c |
  | `bash` (run by `exec bash`) | c | c | c | c | c | c |

  A function named `unset` does not shadow the special builtin in posix mode on 3.2 or 5.3, so the shim's
  `unset -f` line runs as written. `__BASH_FUNC<git>()` is not imported by this `/bin/bash` 3.2.57 as `sh`
  (`BASH_FUNC_git%%` is). A `BASH_FUNC_git%%` crosses `exec bash` to the hook's bash under 3.2 and 5.3 as
  `sh` without the line and not with it; dash passes neither encoding on. `unset -f` of names with no
  function: status 0, nothing on stderr, all three. H12's shim block at `f6791f4f`: 10 of 90 cases red, as §6
  lists; with the `unset -f` line, 90 of 90 green. The `[` that `unset -f` cannot drop on 3.2 is gone from the shim: its tests are `case` (§4.2) (amended 2026-12-05 by #883, gate-dbec68d7, PM 1506).
  H12's shim block at `dbec68d7`: 9 of 72 cases red, as §6 lists; with the line, 72 of 72 green. The installer
  (`dbec68d7`'s `install.sh`, a scratch clone with a second worktree): the old shim installed, `--check` passes; once
  `origin/main` holds the new shim and is fetched, `--check` lists both worktrees (exit 1, `cmp` against
  `origin/main`'s `shim.sh`); one install from the second worktree rewrites the common dir's hooks, and `--check`
  passes for both.

**Not measured**: the hook itself (no prototype of the shell was run; steps 1–4 are designed from the measured
pieces; M6 ran a scratch script, not the hook, and not under `git push` or as root); a real `git push` from a bare repository; signals during the hook; whether any checkout has the hooks
installed (the PM's cut-over state); the helper's fake `python3` inside the githooks sandbox. For M7: the
prototypes are not the hook PR-2a will hold (no end mark; H12 and the new H11 exist only as these scratch runs); no
run went through `git push`, the installed shim or a T5 wrapper; not as root, not on Linux or under dash; no bash
between 3.2.57 and 5.3.20 (for 4.x and 5.0–5.2 the `unset` list rests on the manual).
