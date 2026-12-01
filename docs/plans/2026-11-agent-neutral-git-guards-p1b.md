# Plan — P1b: the merge wrapper

## §0 Status

**Pair (PM 908)**: this memo is the **P1b** slice of the P1 plan. The pairing rule — what the **P1a memo**,
`docs/plans/2026-11-agent-neutral-git-guards-p1a.md`, holds for both slices, how section numbers and ids work across
the memos — is stated once, in the P1a memo §0 ("Pair").

## §1 Goal and non-goals

The goal and non-goals: P1a memo §1. P1b's files:

| slice | file | what it does |
|---|---|---|
| P1b | `.claude/tools/agent/merge-pr` | `merge-pr [--dry-run] <PR>`: refuses unless run from the `main` worktree's copy, byte-identical to `origin/main`'s; PM go token, the review threads of §2 III step 8a, a dry Codex verdict on the head, `mergeStateStatus`, every CI check complete and green, no merge queue; then `gh pr merge --squash --match-head-commit`, then the existing post-merge sync and cleanup scripts. `--dry-run` runs every check and prints the merge command instead of running it |
| P1b | `.claude/tools/agent/test_merge_pr.py` | control + mutant tests for the wrapper |

**One merge wrapper (PM 1328).** `merge-pr` is the merge wrapper of both agents. A second one exists today: the global
`~/.codex/bin/pr-merge` (PM 1003, live since 2026-11-24), which Codex drivers use. It is retired at §7.2 B3, and from
then every driver, Claude or Codex, merges with `merge-pr` and a go token — CS's comment-only PRs included (PM 1332,
D44). What `pr-merge` checks and what changes for a Codex driver: §4.4.

## §2 Coupled invariants

The axes, the slice tags and the server layer: P1a memo §2. The P1b-owned items follow.

**III — merge decision order and TOCTOU** [P1b]. `merge-pr [--dry-run] <PR>` does, in this order, reading the PR
head `H` exactly once:
1. Usage: optionally `--dry-run`, then exactly one argument, all digits. Else exit 2 (the cleanup script needs a
   number, and a URL or branch argument would need a second resolution of the PR).
2. Invocation site (§4.4): the worktree holding the running file (`git -C "$(dirname "$0")" rev-parse
   --show-toplevel`) must be the worktree that has `refs/heads/main` checked out (`git worktree list
   --porcelain`). Else refuse, naming both. A PR worktree is never the site.
3. Self check: `git fetch origin main`, then the running file must be byte-identical to
   `git show origin/main:.claude/tools/agent/merge-pr`. Else refuse with the remedy
   `git -C <main worktree> merge --ff-only origin/main` (a PR must not be able to weaken its own merge gate;
   decided Q2). A failed fetch or a missing blob refuses too.
4. PM dir: `ELIDEX_PM_DIR` must be set and name an existing directory. Else refuse (decided Q1; who sets it: §4.4).
5. `gh pr view <PR> -R <repo> --json number,state,isDraft,baseRefName,headRefOid,mergeStateStatus,statusCheckRollup`
   → `H` (40 hex). `state` must be `OPEN`.
6. Merge queue: `gh api graphql` for `repository.mergeQueue(branch: <baseRefName>)`; non-null → refuse. Assumption
   (not re-fetched): `main` has no merge queue today; with one, `gh pr merge` would enqueue instead of merging, and
   the pin and step 13 would mean something else.
7. Go token: the file `$ELIDEX_PM_DIR/handoff/codex-lanes/go/<PR>-<H>` must exist, with `H` the full 40-hex sha
   (PLAN §6 decision 6; Claude drivers use it too). A token naming another sha of the same PR is reported by name
   ("go is for `<sha>`, head is `H`"). No prefix matching.
8. **Review threads, and Codex on `H`** (PM 893; PM 1328). Item a is about every reviewer and no head; items b–d
   are about Codex and `H`. The reviewer values — `bot_login`, `trigger`, `assessed_commit_marker`,
   `dry_verdict_match`, `error_verdict_match`, `status_comment_match`, `body_finding_match` — are read from
   `git show origin/main:.claude/skills/external-converge/project.md` § reviewer by the overlay rule of §4.4 (a
   missing or empty key refuses). All three channels are read in full (REST `--paginate --slurp` flattened with
   `add`; GraphQL `reviewThreads` page by page). **Every bot item is admitted** — each formal review and each issue
   comment by `bot_login`, whatever its body; nothing is filtered by the marker, because a findings comment can carry
   none (the "four issue-comment shapes" of `~/.claude/skills/external-review/SKILL.md`: a heading plus
   `/blob/<sha>/…#L` links, no marker). Passes only if all of:
   - a. **0 unresolved review threads, from every reviewer, on any head**: every thread with `isResolved == false`
     on any `reviewThreads` page counts, whoever opened it (the bot, a person, another bot), outdated or not. No
     author filter. Ground: PM 1328 takes the rule of `~/.codex/bin/pr-merge` (its header: "no unresolved review
     thread on the PR (all reviewers, paginated)"), so the one wrapper is not weaker than the one it replaces. For
     the bot's own threads the earlier ground still holds: the dry verdict covers two of the three channels — the
     overlay's `dry_verdict_match` bullet records `#494` R2, `dry_verdict: true` beside three unresolved threads
     carrying real findings. So a stale thread left by a non-Codex reviewer blocks the merge. The remedy is to
     answer it and resolve it; there is no flag (III5). Who resolves (driver decision; Security by structure —
     a resolution must not act as an override): the PR's driver resolves a thread only after answering it; a thread
     the user opened is left for the user, or for the PM on the user's word. This is the one statement of the
     thread rule; other sections refer to "step 8a". **The server enforces the same rule** since 2026-12-01: the
     `main-protection` ruleset's `pull_request` rule has `required_review_thread_resolution: true` (PM 1337, D45), so
     the setting makes GitHub refuse a merge into `main` with an unresolved thread whatever the merge path — `merge-pr`, a raw
     merge in any form or break-glass — and a thread opened after step 8a's one read (III3) too (its documented meaning;
     not observed here, D45). What the server does not stop: P1a memo IV5. Step 8a stays: it refuses early, by name, before step 12. How the setting
     shows in `mergeStateStatus` was not observed (no open PR had an unresolved thread on 2026-12-01).
   - b. `T` = `created_at` of the latest issue comment by an author other than the bot whose body **contains** the
     `trigger` text (literal containment, not equality and not a regex — the global resolver's rule; the bot's own
     boilerplate quotes the trigger, hence the author condition); none → the epoch.
   - c. **Each item's assessed sha, derived as the global resolver derives it**: the `assessed_commit_marker`
     followed by a backticked 7–40-hex sha; else the first `/blob/<sha>/` link in the body; else, for a formal
     review, its `commit_id`. **The body-finding test comes first**, as in the global resolver (its
     `has_body_finding` is computed for every item, and error / status excuse only a comment without one): an item
     whose body matches the body-finding detector of d is never set aside; only an item with no body finding that
     matches `error_verdict_match` or `status_comment_match` is set aside (neither verdict nor finding). The round =
     the items newer than `T` whose sha names `H` (compared on the shorter length, at least 7). **An item newer
     than `T` with no derivable sha is a finding item** (fail-safe, driver decision for round 2): it cannot be
     placed on a head, so it cannot be shown not to be about `H`. The global
     resolver drops such an item from the pass, which is safe for a loop that polls again but would be a fail-open
     for a merge. Remedy: read it, then a new trigger opens a new round.
   - d. The round holds at least one dry verdict (an issue comment matching `dry_verdict_match`) and **no finding
     item**: no item (review body or issue comment) matching the body-finding detector (the generic
     `/blob/<sha>/…#L<n>` pattern ∪ `body_finding_match`), no bot issue comment in the round that is neither dry,
     error nor status, and no item of c's no-sha kind. Dry vs findings is decided across every item, not by the
     latest one (#492).

   The review-summary comment's `Completed` row is **not** an assessment: "a status widget reading completed is not
   a verdict" (`~/.claude/skills/external-review/SKILL.md`, the reviewer-neutral rules; the overlay lists the row
   under `non_verdict_signals`). **This departs from the head guard's lexime #332 branch**, which counts that row
   so a merge after a post-review push (e.g. a merge from `main`) does not read as stale and train the operator
   onto `# merge-stale-ok`. Here every merged head needs its own trigger and dry verdict. Why: the canonical rule
   says the widget carries no verdict — it cannot report findings, and the overlay's `non_verdict_signals` names the
   `Completed` row with its canonical paragraph ("No comment and no review on head means not reviewed", `#525`, the
   `#524` auto-review that ended at `Completed` with no comment); the merge cannot be undone and nothing behind
   it reads the verdict; and `merge-pr` itself has no override to train onto (D30, D32). That last reason holds for `merge-pr`'s own path
   **only**: a raw merge, by either agent and before or after the `:36` approval (P1a memo §7.3), meets at most the
   head guard, which honours `# merge-stale-ok` (P1a memo IV5, the stated gap). The cost is one `@codex review` per merged
   head, which the overlay's "Never wait on auto-review — always fire one trigger" already makes the procedure.
9. `mergeStateStatus == CLEAN`. Anything else, including values not known today, refuses.
10. CI: every entry of `statusCheckRollup` is complete and green, and there is at least one entry. Both shapes are
    read: a `CheckRun` is green when `status == COMPLETED` and `conclusion` ∈ {`SUCCESS`, `NEUTRAL`, `SKIPPED`}; a
    `StatusContext` is green when `state == SUCCESS`. A pending, failed, cancelled or unrecognised entry, or an
    unknown `__typename`, refuses (decided Q3: CLAUDE.md Workflow "CI 全 pass を目視確認してから squash merge", made
    mechanical). ⚠ Unmeasured assumption: that pending or failed non-required checks also make `mergeStateStatus`
    `UNSTABLE`. Step 10 does not rely on it — §6 feeds `CLEAN` together with a pending check and expects a refusal.
11. `--dry-run`: print the step 12 command (with `H`) and "would merge", exit 0, stop here (decided Q4).
12. `gh pr merge <PR> -R <repo> --squash --match-head-commit <H> --delete-branch=false`. Never `--auto`, `--admin`,
    `-d`. `--match-head-commit` is the server-side pin: if the head moved after step 5, GitHub refuses the merge.
13. `gh pr view <PR> -R <repo> --json state,headRefOid` → `MERGED` and head `H`. Only then step 14. If step 12 exited
    non-zero but step 13 shows `MERGED` at `H` (a lost response after a server-side merge), step 14 runs and a
    warning is printed.
14. Run `~/.claude/hooks/post-merge-sync-main.sh`, then `~/.claude/hooks/post-merge-cleanup-branch.sh`, each once,
    with stdin `{"tool_input":{"command":"gh pr merge <PR>"},"cwd":"<caller's pwd -P>"}`, the caller's cwd as the
    process cwd, and `CLAUDE_PROJECT_DIR` passed through unchanged when the caller has it. Both scripts locate the
    main worktree with `git worktree list` from the process cwd; the cleanup script keeps the caller's own worktree
    using `.cwd`, `CLAUDE_PROJECT_DIR` and `lsof` — so a PR branch held by the live session that ran `merge-pr` is
    left in place. Print each script's `additionalContext`. A missing script prints a note; a script's non-zero exit
    prints a note; neither changes the exit code. The sync fast-forwards the worktree that holds the running
    `merge-pr`, which may rewrite that file: measured, git's fast-forward writes a new inode and a running `bash`
    keeps reading the old one (P1a memo §3.2); independently of that, the script's body is one function called on its last
    line (`main "$@"; exit $?`), so `bash` has parsed all of it before step 14 runs.

Exit codes: 0 merged, or `--dry-run` with every check passed; 1 refused at steps 2–10 (nothing merged); 2 usage;
3 step 12 failed and the PR is not merged.
- III1 [P1b]. TOCTOU between step 5 and step 12 on the head: closed by the pin. Every check (token, Codex, state,
  CI) is about the same `H`, and the server merges only `H`.
- III2 [P1b]. TOCTOU on `mergeStateStatus` between step 9 and step 12 (base moved, a check run flipped): **not**
  pinned by the server. If the base moved and the PR still merges cleanly, the squash includes a base nobody tested
  together with `H` — the same exposure as today's manual merge. Stated limit.
- III3 [P1b]. A new Codex item posted between step 8 and step 12 is about `H` or a later head; a later head is
  caught by the pin. A finding posted on `H` in that window is not seen (the same window as a manual merge). The
  same holds for step 8a: threads are not bound to a head, so the pin does not cover a thread opened, or
  re-opened, after the one `reviewThreads` read; the read is not repeated; the server's thread rule is set to refuse
  that merge instead (its documented effect, not observed here: step 8a, D45).
- III4 [P1b]. **Trust model of the go token**: it guards against accidents only. A session that can write
  `$ELIDEX_PM_DIR` can write its own token: an unsandboxed Claude session can, and so can today's Codex lanes, which
  run `-s danger-full-access` (PM 1159 / PM 1274; `ps` on 2026-12-01). Stated limit (D36).
- III5 [P1b]. **No override flag.** Break-glass is a raw merge run by the user from the commands and record line the
  PM prepares (who acts: P1a memo §7.4), recorded (§7.4); this also covers a broken
  `merge-pr` on `origin/main`, whose fix PR is merged that way.

**IV — coexistence with the Claude hooks** (the axis, IV1, IV2 and IV5: P1a memo §2).
- IV3 [P1b]. `merge-pr` is invisible to the Claude merge hooks: its invocation text (`… merge-pr 655`) does not match
  their trigger `gh[[:space:]]+pr[[:space:]]+merge`, and the `gh pr merge` it runs is a child process, not a tool
  call. So the Claude PreToolUse head / delete-branch guards (lines 36, 42) do not double-decide, and the PostToolUse
  sync / cleanup (lines 136, 142) do not run a second time.
- IV4 [P1b]. The PostToolUse entries carry `"if": "Bash(gh *)"` (`settings.json:137`, `:143`), so they run only for a
  command Claude Code's matcher reads as a `gh` command. If one command line both calls `merge-pr` and holds such a
  `gh pr merge <N>` command, the scripts run a second time after the wrapper's run. Sync is silent on that run
  **only if the first run fast-forwarded** local `main` (it exits when local `main` already equals `origin/main`,
  sync line 35); if the first run refused (a dirty tree), the second prints the same note again. Cleanup is silent
  **only if the first run removed the worktree**: it then finds no worktree holding the branch, `branch -D` fails silently, and it prints
  nothing (cleanup lines 59–62, 116–120); if the first run left the worktree in place (a live session holds it), the
  second run prints the same note again. Harmless either way.
- Codex runs the same PreToolUse scripts, among them the head and delete-branch guards, from `~/.codex/hooks.json`;
  its PostToolUse entries are Orca's own and none is a post-merge script. So IV3 holds for a Codex driver too, and
  IV4's double run cannot happen there.

**V — cut-over order** (the axis, V1, V2 and V5: P1a memo §2).
- V3 [P1b]. Raw `gh pr merge` is denied or adapted (Claude side, `:36`) before the PostToolUse merge entries
  (`:136`, `:142`) change; the reverse order leaves raw merges without sync / cleanup. Both are P1a memo §7.3 items.
- V4 [P1b]. The post-merge scripts stay in `~/.claude/hooks/` whatever happens to their PostToolUse entries:
  `merge-pr` calls them.

**F — fail direction per check** (the rule and the P1a rows: P1a memo §2).

| slice | check | an unknown (tool missing, API error, unrecognised value) falls to | why |
|---|---|---|---|
| P1b | merge-pr: every `gh` / `jq` / fetch failure, a wrong invocation site, a running file that differs from `origin/main`'s, a reviewer key missing in the overlay, no dry Codex verdict on `H` after the last trigger, an unresolved review thread (step 8a), a merge queue, a `mergeStateStatus` other than `CLEAN`, a check not complete and green, `ELIDEX_PM_DIR` unset or missing, a token for another sha | **refuse** | the wrapper *is* the merge, which cannot be undone. The current head guard fails open (its header, lines 14–16) because it sits in front of a merge a human still decides; here nothing is behind it except the server's thread rule (D45) |
| P1b | merge-pr: post-merge script missing or failing | note, exit 0 | the merge already happened |

### Pair intersections

The pairs without III: P1a memo §2.

| slice | pair | intersection |
|---|---|---|
| — | I × III | `merge-pr` is not a git hook; its analogue of I5 (a PR weakening the copy that merges it) is closed by step 2 (site) and step 3 (`origin/main`'s bytes) |
| P1b | III × IV | IV3: the wrapper's command text is outside the Claude merge hooks' trigger; IV4: the only double run is harmless |
| P1b | III × V | the go token protocol starts when the PM starts writing tokens (§7.2 step B3, for every lane: D44); until then `merge-pr` refuses every PR and Codex drivers merge with `pr-merge` |
| — | III × VI | none: `merge-pr` makes no local commit (the squash is server-side) |
| P1b | III × F | every step before step 12 fails closed; after step 12 nothing refuses, because a merge cannot be refused afterwards |
| P1b | III × T | the fake `gh` serves recorded response shapes (the head review on page 2 as in #487; a `Completed` summary row as in lexime #332, which must now refuse; a finding and a dry verdict seconds apart as in #492; a marker-less findings comment as in #506 R88; both rollup shapes, the `StatusContext` one built from the GraphQL reference, §4.6) and acts as the server for `--match-head-commit`: it refuses when its head moved |

## §3. Spec coverage map

The sources, the other rows, the breadth, §3.1 and §3.2: P1a memo §3. The gh and GitHub GraphQL rows:

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| gh §FLAGS (gh pr merge) | `--match-head-commit SHA` | head must match | `merge-pr` step 12 | ✓ | yes (PR number) |
| gh §FLAGS (gh pr merge) | `--squash`, `--delete-branch=false` | no `--auto`, `--admin`, `-d` | `merge-pr` step 12 argv | ✓ | yes |
| gh §FLAGS (gh api) | `--paginate --slurp` | pages as an array of arrays | `merge-pr` step 8 | ✓ | no |
| GitHub GraphQL §OBJECTS (PullRequest) | `mergeStateStatus` | `CLEAN` only | `merge-pr` step 9 | allow-list, so completeness of the enum is not relied on | no |
| GitHub GraphQL §OBJECTS (PullRequest) | `headRefOid`, `state`, `isDraft`, `baseRefName` | `OPEN` before, `MERGED` after | `merge-pr` steps 5, 13 | ✓ | no |
| GitHub GraphQL §OBJECTS (PullRequest) | `statusCheckRollup` | `CheckRun` (`status`, `conclusion`) and `StatusContext` (`state`); green = `COMPLETED` + `SUCCESS` / `NEUTRAL` / `SKIPPED`, or `SUCCESS`; at least one entry | `merge-pr` step 10 | allow-list, so the enums' completeness is not relied on; an unknown `__typename` refuses | no |
| GitHub GraphQL §OBJECTS (PullRequestReviewThread) | `isResolved` | unresolved thread count (step 8a) | `merge-pr` step 8a | ✓ (no author field is read) | no |
| GitHub GraphQL §OBJECTS (PullRequest), `reviewThreads` connection; gh §FLAGS (gh api) `--paginate` | `first` / `after` with `PageInfo` (`hasNextPage`, `endCursor`); for GraphQL, `--paginate` needs the query to accept `$endCursor: String` and select `pageInfo{ hasNextPage, endCursor }` (`gh api --help`, gh 2.106.0) | read until `hasNextPage` is false | `merge-pr` step 8a | ✓ | no |
| GitHub GraphQL §OBJECTS (Repository) | `mergeQueue(branch:)` | null when the branch has no merge queue | `merge-pr` step 6 | assumption: `main` has none today | no |

## §4 What each file does

### §4.4 merge-pr [P1b]

As §2 III, steps 1–14. The repository for `-R` is `gh repo view --json nameWithOwner` in the caller's cwd, read once.
The script's body is one function, called on the last line (`main "$@"; exit $?`), so a rewrite of the file during
step 14's sync cannot change what runs (§2 III step 14).

**The overlay rule (step 8), stated once.** The § reviewer section of `origin/main`'s
`.claude/skills/external-converge/project.md` is the lines from `## reviewer` to the next `## ` heading. A key's
bullet is a line starting `` - `<key>`: ``; its value is the **first backtick span after that colon** on the same
line (a key with no such bullet, two bullets, or an empty span refuses). How each value is used — the global
resolver's use, written once in the script:

| key | used as |
|---|---|
| `bot_login` | literal; every REST read compares it whole; the one read of review authors that does not use it is step 8a's `reviewThreads` read (no author filter) |
| `trigger` | literal containment in an issue comment's body (step 8b) |
| `assessed_commit_marker` | regex prefix, followed by `` [^`]*`([0-9a-f]{7,40}) `` (step 8c) |
| `dry_verdict_match`, `error_verdict_match`, `status_comment_match` | regex searched in the body (jq `test`); error / status set an item aside only when the body-finding test (next row) does not match it (step 8c) |
| `body_finding_match` | regex, OR-ed with the always-on generic `/blob/[0-9a-f]{7,40}/[^)[:space:]]*#L[0-9]+` |

**Where the values are canonical.** `external-review/project.md` § reviewer also writes `bot_login`, `trigger`,
`assessed_commit_marker` and `dry_verdict_match`; it defers to `external-converge/project.md` for the trigger
policy, for how to read the dry verdict, and for the values of the other keys. `merge-pr` reads
`external-converge/project.md` only — the file that declares itself canonical — and `test_merge_pr.py` asserts that
the four values written in both files are equal, so the second copy cannot drift silently.

**Codex drivers' invocation form.** The Codex execpolicy matches an argv prefix (`prefix_rule(pattern=[…])` in
`~/.codex/rules/default.rules`), which a `$(…)` in the command cannot satisfy. So a Codex driver runs the literal
form `bash /Users/kazuaki/repos/send.sh/elidex/.claude/tools/agent/merge-pr <PR>` with `ELIDEX_PM_DIR` from its
launch environment, and §7.2 B1's allow rule names exactly `["bash",
"/Users/kazuaki/repos/send.sh/elidex/.claude/tools/agent/merge-pr"]`. The on-the-line form
`ELIDEX_PM_DIR=… bash …` starts with another token, so it is not that argv and Codex drivers do not use it. B1
also adds a forbidden rule for `["gh", "pr", "merge"]`, so the plain typed `gh pr merge` is refused without a prompt
and `merge-pr` is the one documented, tokened Codex merge procedure. Neither rule is a gate: other raw forms match no
rule and run (§7.2 B1 lists the measured ones; the gap: P1a memo IV5). If the `main` worktree ever moves, step 2 refuses the old path (it is no longer the `main`
worktree) and the rule is updated with the move (§9).

**Invocation site and how it is found** (step 2). The running copy is the one in the worktree that has `main`
checked out — today `/Users/kazuaki/repos/send.sh/elidex` — run from the caller's own cwd:

```sh
ELIDEX_PM_DIR=<pm dir> bash "$(git worktree list --porcelain | awk '/^worktree /{w=substr($0,10)} /^branch refs\/heads\/main$/{print w; exit}')/.claude/tools/agent/merge-pr" <PR>
```

Not a `mise` task: `mise run` resolves the task in the caller's checkout, which for a driver is its PR worktree —
the site step 2 refuses. The caller's cwd stays the driver's own worktree on purpose: step 14 hands it to the
cleanup script, which keeps the worktree of the live session (item D15 of PM 893).
**Who keeps the site current**: every merge through `merge-pr` ends with `post-merge-sync-main.sh` (step 14), which
fast-forwards that worktree to `origin/main`; if it is behind anyway (a merge made elsewhere, a dirty tree the sync
refused), step 3 refuses with the `merge --ff-only` remedy. Step 3 is the reconciliation: the site check says
*which* copy runs, the self check says that copy is `origin/main`'s.
**Who sets `ELIDEX_PM_DIR`**: the PM. For a Claude driver it is in the kickoff brief: a Claude Bash call does not
keep exports, so Claude drivers write it on the invocation line as above. For a Codex driver it is in the launch
environment of the lane's terminal, set by the PM's restart command (the `codex --no-daemon resume <session id> -s
danger-full-access …` command of PM 1274, run with `ELIDEX_PM_DIR=<pm dir>` in its environment; §7.2 B3). A kickoff
message does not reach a resumed session's environment. The E2E cases set it on their own lines (§7.5: `$S/pm` for
M1–M4, the real PM dir for M6; M7 runs under the PM's kickoff; M8 under the restarted lane's environment).

Because of step 3, a PR that changes `merge-pr` is merged with `origin/main`'s copy; P1b itself, before which
`origin/main` has no copy, is merged by hand — the last merge made before `merge-pr` exists on `origin/main`.

**The wrapper this one replaces (PM 1328).** `~/.codex/bin/pr-merge [--dry-run] <PR> <40-hex head>` (PM 1003) is a
global, untracked script with no test and no self check. It refuses unless: the PR is open, not a draft, `CLEAN`,
with its head equal to the argument; every rollup entry is `SUCCESS`, `SKIPPED` or `NEUTRAL`, at least one; the
latest Codex comment's `"code_review":{…}` state names the head, `completed`, with no findings; no Codex review on
the head carries findings; no review thread is unresolved (the rule step 8a takes). Then it merges with `--squash
--match-head-commit` and runs the cleanup script only, from the `main` worktree. Until B3 it is the documented Codex merge procedure, and the Codex-head logic
exists three times: there, here, and in the global `gh-pr-merge-head-guard.sh`. From B3 it exists in `merge-pr` and
the head guard only, and the head guard's copy stays until the P1a memo §7.3 `:36` approval (IV5). What changes for
a Codex driver at B3: no head argument (step 5 reads `H` once); a go token for every merge (step 7); the verdict is
a dry verdict comment after the last trigger, read across all three channels, and a `completed` state alone is not
one (step 8); the sync script runs too (step 14); the cleanup script runs from the caller's cwd and gets it as `.cwd`,
where `pr-merge` used the `main` worktree for both (step 14), and the caller's own PR worktree is left in place
(§7.5 M7); the script must be
`origin/main`'s (steps 2–3). The thread rule is the same (step 8a).

### §4.6 Tests

The P1a files, `isolated_git.py`, the mutant harness and the `timeout-minutes` rule: P1a memo §4.6.

- `test_merge_pr.py` [P1b]: a fake `gh` on `PATH` serving fixture responses by argv and recording every argv; a fake
  `HOME` with stub post-merge scripts that record their stdin, cwd and `CLAUDE_PROJECT_DIR`; a temp PM dir for
  tokens; a scratch repository whose `origin` is a local bare repository holding the script and the overlay file on
  `main`, with `main` checked out in its main worktree, so steps 2–3 run locally. The scratch `origin`'s overlay is
  the **tracked** `.claude/skills/external-converge/project.md` of the test's own checkout, committed into the scratch
  `main` at test time (not a copy kept in the test), and one test runs the §4.4 overlay rule on that tracked file
  and asserts every key yields a non-empty value of its kind (a literal, or a regex that compiles), and that the
  four keys written in both overlays are equal (§4.4) — so an edit that breaks the format is red in CI. Fixture
  sources: the recorded Codex shapes named in the III × T row; the `StatusContext` entry is built from the GitHub
  GraphQL reference (`StatusContext`: `__typename`, `context`, `state`), because no rollup recorded in this
  repository holds one — the PR names the reference page and its fetch date in the fixture file.

## §5 Decisions and their ground

The rung: P1a memo §5. The P1b rows:

| # | slice | decision | rung |
|---|---|---|---|
| D13 | P1b | merge-pr order of §2 III; `H` read once | drive skill §6 steps 2–4 (`merge at head <sha>`, re-check head and `mergeStateStatus`, `--match-head-commit`); PM scope |
| D14 | P1b | no Codex assessment → refuse (the current hook allows) | principle: unknown falls to refuse where nothing is behind; incident #367 |
| D15 | P1b | every `gh` / `jq` error → refuse | as D14 |
| D16 | P1b | `mergeStateStatus` allow-list `CLEAN` | as D14 (an enum value added later refuses) |
| D17 | P1b | `--delete-branch=false` written out | incident lexime #354 (`gh-pr-merge-delete-branch-worktree-guard.sh` header) |
| D18 | P1b | post-merge: the existing scripts, once, with the JSON, the caller's cwd and its `CLAUDE_PROJECT_DIR` | PM scope; PM 893 (D15); the scripts' own interface (sync lines 18–28, cleanup lines 32–47, 70–79) |
| D19 | P1b | the Codex-head logic lives once, in `merge-pr`; the global head guard's copy goes with the P1a memo §7.3 `:36` approval, the copy in `~/.codex/bin/pr-merge` at B3 (D43) | One issue, one way |
| D22 | P1b | `ELIDEX_PM_DIR` required; unset or missing → refuse (Q1); set by the PM (§4.4: the kickoff for Claude, the restart's environment for Codex) | principle: the merge is irreversible, so an unknown falls to refuse; PM 893 (D14) |
| D23 | P1b | `merge-pr` refuses unless byte-identical to `origin/main`'s copy, after a fetch (Q2) | Security by structure: a PR must not be able to weaken its own merge gate |
| D24 | P1b | every CI check complete and green, both rollup shapes, besides `CLEAN` (Q3) | CLAUDE.md Workflow "CI 全 pass を目視確認してから squash merge", made mechanical; PM 893 (C7) |
| D25 | P1b | `--dry-run` runs every check and prints the merge command (Q4) | the PM's E2E needs the good path on a real PR without an irreversible act |
| D30 | P1b | Codex: dry verdict on `H` after the last trigger, no finding in any channel, the threads of step 8a; the `Completed` row is not an assessment; every bot item admitted, its sha derived as the global resolver (marker → first `/blob/<sha>/` → `commit_id`), a round item with no sha is a finding; the trigger by literal containment from a non-bot author | PM 893 (C7); canonical rule in the global external-review SKILL; #492 (latest item does not win), #494 R2 (threads), #525 (`Completed`); round 2 A5-1 (driver decision: no-sha item = finding); PM 1328 (threads of every reviewer, `pr-merge`'s rule) |
| D31 | P1b | reviewer values read from `origin/main`'s `external-converge/project.md` § reviewer, not copied into the script | One issue, one way (the overlay is their canonical site) |
| D32 | P1b | no override flag; break-glass = a raw merge and its post-merge sync / cleanup, run by the user from the commands and record line the PM prepares (who acts: P1a memo §7.4); recorded (§7.4) | PM 893 (C8); round 2 A3 / A2 MIN; PM 916 (the actor is the user, one rule with the push / commit kind; the ground is that decision — `gh-pr-merge-head-guard` does not stop a Claude session's raw merge, P1a memo §7.4) |
| D34 | P1b | invocation site = the `main` worktree's copy, run from the caller's cwd | PM 893 (D13); step 2 refuses a PR worktree |
| D35 | P1b | Dependabot PRs get a `@codex review` from the CI/tools lane, which runs them (`/pm` §4: "Dependabot の PR も CI/tools lane が実行する (PM 240)"), then `merge-pr` | PM 893 (E29); no Dependabot exemption, no break-glass for them; round 2 A5 MIN (the lane, not the PM) |
| D36 | P1b | the go token's trust model is accidents only; its possible writers include the `danger-full-access` Codex lanes | PM 893 (E28); stated limit III4; the lanes' mode: PM 1159 / PM 1274 (plan-review R1 of the PM 1328 delta) |
| D37 | P1b | a merge queue on the base refuses | PM 893 (E24): main has none today |
| D42 | P1b | the go token path stays `$ELIDEX_PM_DIR/handoff/codex-lanes/go/<PR>-<H>` | PLAN §6 decision 6 fixes `$PMD/handoff/codex-lanes/go/<PR>-<sha>` (ratified, PM 873); round 2 Axis 1 MIN answered by it |
| D43 | P1b | one merge wrapper for both agents, the tracked `merge-pr`; `~/.codex/bin/pr-merge` and its allow rules are retired at B3, so PM 1003 (`pr-merge` as the documented Codex merge procedure) is superseded at B3; B1 adds a Codex forbidden rule for `gh pr merge` (§7.2 B1) | PM 1328; the forbidden rule: driver decision, plan-review R1 of this delta (an accident guard for the plain typed form, not a gate: the lanes run unsandboxed and no client rule matches every raw form, P1a memo IV5; One issue, one way: one documented Codex merge procedure). One issue, one way: one Codex-verdict rule, not three copies. Security by structure: tracked, self-checked (steps 2–3), tested (§6), and a `completed` state is not a verdict (#524 / #525). Ideal over pragmatic |
| D44 | P1b | from B3, CS's comment-only PRs need a go token like every other PR: the PM writes one per CS PR after reading CS's codex.md §3 checklist report. This changes PM 996's flow (CS merged with no per-PR go) at B3; until B3 CS self-merges with `pr-merge` as today. No lane exemption in `merge-pr` | PM 1332 (user, 2026-12-01; the option the user saw: 「(A1) [推奨] CS の PR にも PM が token を書く」; the reply: 「全て推奨で問題ないです」). Reading CS's §3 checklist report before writing the token is the PM's own verification procedure, not user scope (PM 1343). One gate for every merge; a lane-policy class inside the wrapper would be a second policy in it (One issue, one way) |
| D45 | P1b | the server enforces step 8a's thread rule: `main-protection` (ruleset 13294991) `pull_request` `required_review_thread_resolution: true`, set 2026-12-01 as a settings change of its own, not tied to P1b's merge; step 8a stays as the early, named refusal | PM 1337 (user, 2026-12-01). Security by structure: one server-side rule covers every merge path and the III3 window (what it stops and does not: P1a memo IV5); Ideal over pragmatic. Applied by the CI/tools lane: the ruleset JSON before the change is at `$PMD/backup/ruleset-13294991-2026-12-01.json`; a GET after the PUT differed from it only in this field (and `updated_at`). Its effect on a PR with an unresolved thread was not observed (none was open) |

## §6 Control / mutant table

The row shape: P1a memo §6. The P1b rows:

| slice | decision | control (passes) | bad input (rejected) | mutant the test kills |
|---|---|---|---|---|
| P1b | step 1 usage | — | `merge-pr abc`, `merge-pr` → exit 2, fake `gh` saw no `pr merge` | accept any argument |
| P1b | step 2 site | the copy in the scratch repository's `main` worktree | the same bytes run from a linked worktree's checkout → exit 1, names both | drop the site check |
| P1b | step 3 self check | running copy equals `origin/main`'s blob | running copy differs by one byte; `origin/main` has no copy; the fetch fails | drop the comparison; compare against the working-tree file instead of `origin/main` |
| P1b | step 4 PM dir | `ELIDEX_PM_DIR` set to an existing dir | unset; set to a missing dir | default to a path; test only "set" |
| P1b | step 6 merge queue | `mergeQueue` null | `mergeQueue` non-null → exit 1 | skip the query |
| P1b | step 7 token | token `<PR>-<H>` present | none; token for an older sha; token named with a 7-char sha | glob `<PR>-*`; prefix compare |
| P1b | step 8 | dry verdict comment on `H` after the last trigger, 0 unresolved threads; the same with the head review only on page 2 (#487 shape); the trigger inside a longer human comment ("fixed X. @codex review") counts | only a `Completed` summary row on `H` (lexime #332 shape); dry verdict + one unresolved Codex thread; dry verdict older than the last trigger; a finding comment and a dry verdict seconds apart (#492); a marker-less findings comment (heading + `/blob/<H>/…#L` link) beside a dry verdict (#506 R88 shape); a findings comment on `H` (heading + `/blob/<H>/…#L12` link) that quotes `Codex Review: Something went wrong`, beside a dry verdict; a bot comment newer than the trigger with no marker and no blob link that is neither error nor status; a bot comment quoting the trigger is not a trigger (the dry verdict before the human trigger stays stale); verdict on an older sha; overlay key missing; `gh api` exits non-zero | accept the summary row; ignore threads; latest item wins (the #492 case passes); filter comments by the marker (the #506 case passes); set error / status items aside before the body-finding test (the quoting findings comment is set aside and the merge proceeds); drop items with no sha (the no-sha case passes); trigger by equality (the longer-comment control fails); trigger from any author (the bot's quote resets `T`); drop the trigger cut-off; drop `--paginate` (fake serves page 1 only without it); empty assessment → allow |
| P1b | step 8a threads (PM 1328) | every thread resolved, among them one opened by a person and one by another bot; the same with resolved threads filling page 1 and page 2 | dry verdict + one unresolved thread whose first comment is by a non-bot user → exit 1; one unresolved thread by a bot other than `bot_login`; an unresolved outdated thread; the only unresolved thread on page 2 | narrow the count back to threads authored by `bot_login` (the non-bot case passes); skip outdated threads; read only the first `reviewThreads` page |
| P1b | §4.4 overlay rule | the tracked `external-converge/project.md` yields every key, each value of its kind; the four keys shared with `external-review/project.md` are equal | a fixture overlay with a key's bullet missing, doubled, or with an empty span → exit 1, names the key | take the line's first backtick span (it is the key's own name); accept the last of two bullets |
| P1b | step 9 state | `CLEAN` | `UNSTABLE`, `BLOCKED`, `DIRTY`, `BEHIND`, `DRAFT`, `UNKNOWN`, `HAS_HOOKS`, `FOO` | deny-list `DIRTY\|BLOCKED` |
| P1b | step 10 CI | `CheckRun` entries `COMPLETED` + `SUCCESS` / `NEUTRAL` / `SKIPPED`; a `StatusContext` `SUCCESS` | `CLEAN` with a pending `CheckRun`; a `FAILURE`; a `StatusContext` `PENDING`; empty rollup; unrecognised conclusion; unknown `__typename` | check only failed entries (pending passes); read only `conclusion` (the `StatusContext` cases pass); allow an empty rollup |
| P1b | step 11 dry run | `--dry-run` with every check passing prints the step 12 argv, exit 0, fake `gh` saw no `pr merge`, no post-merge run | `--dry-run` with a failing check → exit 1 | `--dry-run` handled before the checks (prints "would merge" with a failing check) |
| P1b | step 12 argv | merge argv exactly `pr merge <PR> -R <repo> --squash --match-head-commit <H> --delete-branch=false` | — | drop `--match-head-commit` |
| P1b | III1 TOCTOU | — | fake moves the head between view and merge → fake refuses the pinned merge → exit 3, no post-merge run | drop `--match-head-commit` (fake then merges) |
| P1b | step 13 lost response | merge exits non-zero, then view says `MERGED` at `H` → post-merge runs, warning | merge exits non-zero, view says `OPEN` → exit 3 | run post-merge whenever step 12 ran |
| P1b | step 14 post-merge | sync then cleanup, once each; recorded stdin's command matches `gh[[:space:]]+pr[[:space:]]+merge[[:space:]]+[0-9]+` (cleanup's own trigger), `.cwd` is the caller's `pwd -P`, `CLAUDE_PROJECT_DIR` arrives unchanged | — | command text `gh pr merge` without the number; scripts run in `$HOME` instead of the caller's cwd; `env -u CLAUDE_PROJECT_DIR` |
| P1b | step 14 missing | scripts absent → exit 0 with a note | — | exit non-zero when a script is absent |
| P1b | IV3 | `merge-pr 655` (the documented invocation) does not match the PostToolUse trigger | — | (pin on the usage string; a rename that adds `gh pr merge` to it fails) |

## §7 Cut-over (PM / user, after each merge) and the E2E cases

Where each E2E case runs (M1–M8 included) and the unsafe orders: P1a memo §7 and §7.5.

### §7.2 P1b cut-over

The rows are in the order they are done: B0, B2, then B1 and B3 together. B1 is never applied alone: it removes
the `pr-merge` rule, and without B3's tokens `merge-pr` refuses every PR, so the one documented Codex procedure would
refuse every merge with no hold of B3 (1) telling the lanes not to fall back on a raw one.

| step | action | state after it | safe because |
|---|---|---|---|
| B0 | P1b merges (by hand, through the Claude hooks as today — the last merge made before `merge-pr` exists on `origin/main`). Its PR edits nothing in `.claude/skills/drive/codex.md` or `.claude/skills/pm/SKILL.md`. The "P1b 着地まで" clauses an earlier form of this row rewrote are not on `main`: #737 (203a42a9, PM 1003) replaced them with the `pr-merge` text, and PM 1132 withdrew the B0 sentence. What `main` says today stays true until B3, so it stays: codex.md's provenance line (its last sentence: "merge は P1b の `merge-pr` / go token でなく、global の `~/.codex/bin/pr-merge` (PM 1003)"), its merge row ("merge は `~/.codex/bin/pr-merge <PR> <40-hex head>` だけ"), its §3 ("CS は comment だけの PR を自分で検証して merge する") and the `/pm` §4 line ("…driver が `~/.codex/bin/pr-merge` で merge する") | `merge-pr` on `origin/main`; Codex drivers merge with `pr-merge`, Claude drivers raw, as before | nothing calls `merge-pr` yet |
| B2 | E2E M1–M6 (§7.5): the PM's E2E (Q4), run with the §4.4 `$(…)` form, which uses no Codex rule | unchanged | M1–M6 stop before step 12 |
| B1 | global, PM / user, **in the same sitting as B3** (below). The user is shown the diff of `~/.codex/rules/default.rules` with every caller of what it changes (the list in B3 (2)) and approves it. The five `pr-merge` lines go (every line `grep -n pr-merge` finds in that file, found by content because its line numbers move — PM 1331 deleted an earlier line on 2026-12-01: the comment "# pr-merge (user OK 11-24, PM 1003) …", the prefix rule `["/Users/kazuaki/.codex/bin/pr-merge"]` and three exact one-off rules for #717 / #718). Two rules are added: the allow rule, exactly the argv prefix `["bash", "/Users/kazuaki/repos/send.sh/elidex/.claude/tools/agent/merge-pr"]`, the literal form of §4.4 (a `prefix_rule` cannot match the `$(…)` form); and `prefix_rule(pattern=["gh", "pr", "merge"], decision="forbidden")` (D43). **Blast radius, shown to the user with the diff** (a global change is stated as global, with every project it reaches): `~/.codex/rules` is read by every Codex session of every repository, so the forbidden rule forbids `gh pr merge` there too — among them a live Codex session of another project (cwd under `~/orca/workspaces/shoutx/`, run with `--dangerously-bypass-approvals-and-sandbox`; `ps` on 2026-12-01). The file's existing one-off allow of `gh pr merge 1 --repo send/setup-shoutx …` stops working, and no later one-off allow for any repository can win over the forbidden rule (a forbidden match wins). The user decides that effect here. Before it is applied, the new file is checked with `codex execpolicy check --rules <file> <argv…>` (codex.md, the `git` / `gh` row): the §4.4 literal form is allowed; `gh pr merge <N> -R send/elidex …` is forbidden; the `pr-merge` form matches no rule. Measured on a copy of the live file with these changes (2026-12-01, codex-cli 0.172.0; the lanes' processes run 0.171.0): the literal form → allow; `gh pr merge 816 -R send/elidex --squash` and `gh pr merge --help` → forbidden; the setup-shoutx one-off → forbidden (both rules match, the forbidden one wins); and **these raw forms → no rule matched**, so on an unsandboxed lane they run without a prompt: `gh pr -R send/elidex merge 816` (gh accepts the flag before the subcommand), `gh api -X PUT repos/send/elidex/pulls/816/merge`, `env gh pr merge 816`, `/opt/homebrew/bin/gh pr merge 816` and `/bin/zsh -lc "gh pr merge 816"`. No rule may allow a `gh pr merge` on send/elidex (PM 877 / 878) | the Codex rules allow the §4.4 literal `merge-pr` form, refuse the plain typed `gh pr merge` without a prompt, and name no `pr-merge`; the raw forms they do not match stay open (P1a memo IV5) | B1 claims no gate: the lanes run `-s danger-full-access` (PM 1159 / PM 1274) and `~/.codex/config.toml` sets no `approval_policy`, so a command no rule matches runs without a prompt. The forbidden rule is an accident guard for the plain typed form; what stops a raw merge is the server (P1a memo IV5, the stated gap). **Which unmatched forms the head guard meets**: Codex runs `gh-pr-merge-head-guard.sh` as a PreToolUse hook (`~/.codex/hooks.json`); its trigger `gh[[:space:]]+pr[[:space:]]+merge([[:space:]]|$)` matches the `env`, absolute-path and `-lc` forms above, as it matches the plain one, and does not match the `-R`-first form or `gh api …/merge`. Where it matches, it is the same fail-open guard as on a Claude driver's raw path. Whether the runtime splits a `-lc` script into its commands for the rules was not measured. B3 follows in the same sitting, so the rules never allow two wrapper paths and never allow one whose file or token protocol is missing |
| B3 | **the switch, one sitting with B1** (PM 1328). **When** (owner: the PM): after P1b has landed (B0) and B2 has passed, the PM schedules the sitting; it starts only when the doc PR of (4) is green and has a dry Codex verdict on its head. What bounds the hold of (1): each lane's idle wait in (3), M8, the merge of (4) and the re-read of (5); M8's deadline is before (4), while the doc PR is still open. In this order. (1) The PM tells every Codex lane to hold merges (L1 waits for a go anyway; CS self-merges, so it is told), and that `pr-merge` is going: a failed merge call is reported to the PM, never replaced by a raw `gh pr merge`. (2) B1's rule diff is applied and `~/.codex/bin/pr-merge` is removed — one diff, shown to the user first with every caller of what it changes: the `default.rules` lines of B1; codex.md's provenance line, merge row and §3 first line, and its two sandbox texts — the `SendMessage` row's 「lane driver の sandbox の設定 (workspace-write + add-dir) のまま届くかは」 and the `git` / `gh` row's 「workspace-write の sandbox は `.git` を書けず …」 through 「… network の無い sandbox の中で失敗する」, which name the execpolicy allow rules and a mode the lanes left at PM 1274; the `/pm` §4 line; and the live checklist item of `$ELIDEX_PM_DIR/handoff/codex-lanes/cs/ssot.md` ("… before merging with pr-merge"), a PM file the PM edits in this sitting. PM 1003 is superseded here (D43). (3) The PM writes the doc PR's go token (M8 expects it written), from then writes one for every merge, and restarts each Codex session once its lane is idle (PM 1159: a running task is not stopped for a restart), closing the old terminal's orchestration task explicitly (PM 1274), with `ELIDEX_PM_DIR` in the restart command's environment (§4.4). The restart is needed for the rules (codex.md merge row: "allow rule は session 起動時に読まれる") and, separately, for the environment, which a process reads only at its start. Each restarted lane then runs §7.5 M8. (4) The first merge after the switch is the doc PR, which the CI/tools lane cut and had reviewed beforehand (the ground: PM 1328 for codex.md lines 8 / 28 and `/pm` SKILL.md:234; PM 1332 for codex.md §3, CS's flow; for codex.md's two sandbox texts (:16 / :27), the plan-review driver decision (Step 4.5 re-check, item 7)). With its token written in (3), it is merged with `merge-pr` (M7). It edits, by quoting what is there: codex.md's provenance line, whose last sentence is "merge は P1b の `merge-pr` / go token でなく、global の `~/.codex/bin/pr-merge` (PM 1003)", and its merge row (`/drive` §6 の 3・4), to the §4.4 literal form and the go token; codex.md's two sandbox texts of (2) to the current mode, no sandbox (`-s danger-full-access`, PM 1274), where a form no rule matches runs without a prompt instead of failing; codex.md §3's first line to PM 1332's flow — CS sends its §3 checklist line to the PM, the PM writes the token, CS runs `merge-pr` (D44); and the whole `/pm` §4 line that begins "Codex driver の PR (PM 996 / 1003、…)", both its sentences: L1's driver merges with `merge-pr` after the PM's `merge at head <sha>` and token, and CS as D44 says. (5) After that PR is on `main`, each lane re-reads codex.md; then the hold of (1) ends | one wrapper for both agents; `pr-merge` gone; a raw merge still possible for either agent, in the plain form for Claude drivers and in B1's unmatched forms for both; behind them, the server (P1a memo IV5, the stated gap) | at no point do two Codex wrapper paths exist: the old rule and file go in the same diff that adds the new rules. Between (2) and the landing the one documented path refuses every PR without a token, and the hold of (1) covers that window. A session older than its restart that still calls `pr-merge` gets no file (the shell's exit 127). The codex.md rule "exit 1 は PM に上げ、`gh pr merge` に戻らない" is about the script's exit 1 and does not name this case, so the hold message of (1) says it. A raw form the head guard's trigger matches keeps that guard, for both agents; the others have the server only (B1) |

**For the PM, the token's writer**: the file name is `<PR>-<H>` with `H` the **full 40-hex** head sha
(`gh pr view <PR> --json headRefOid -q .headRefOid`), under `$ELIDEX_PM_DIR/handoff/codex-lanes/go/`. A 7-character
or any other prefix is refused (step 7). The file's content is not read.

### §7.4 Break-glass

What both kinds share (who acts, and the unverified `! <command>` premise) and the push / commit kind: P1a memo
§7.4.

**Merge (P1b, D32).** There is no override in `merge-pr`. When a merge must happen that `merge-pr` refuses —
including a broken `merge-pr` on `origin/main`, whose fix PR is merged this way — the user runs it (who acts: P1a
memo §7.4). The PM prepares the commands, all run from one cwd in this order:
`gh pr merge <N> -R send/elidex --squash --match-head-commit <H> --delete-branch=false`, then step 14's two scripts
with its stdin,
`printf '{"tool_input":{"command":"gh pr merge <N>"},"cwd":"%s"}' "$(pwd -P)" | ~/.claude/hooks/post-merge-sync-main.sh`,
then the same into `post-merge-cleanup-branch.sh`; and the record line. **The post-merge sync and cleanup are in
those commands**, so the break-glass does not depend on whether a PostToolUse entry (`:136`, `:142`) runs them for
this merge: for a command in the user's own terminal none does, and for a `! <command>` it is unverified — the P1a
memo §7.4 check covers the unfiltered bypass guard only, and these entries carry `"if": "Bash(gh *)"`
(`settings.json:137`, `:143`). If one did run them, the second run is harmless (IV4).

### §7.5 E2E cases

The setup, E1–E19 and E24: P1a memo §7.5.

`$S/pm` is an empty directory made for M1–M4 (`mkdir -p $S/pm/handoff/codex-lanes/go`) and removed with `$S`.

| # | slice | command (the §4.4 invocation from a worktree of the shared repository, against a real open PR, unless stated) | expected |
|---|---|---|---|
| M1 | P1b | `merge-pr <open PR>` with no token (`ELIDEX_PM_DIR=$S/pm`) | exit 1, "no go token"; PR still open |
| M2 | P1b | token for an older sha of that PR (in `$S/pm`) | exit 1, names both shas |
| M3 | P1b | token for head (in `$S/pm`), no dry Codex verdict on head after the last trigger | exit 1, names the Codex condition |
| M4 | P1b | token for head (in `$S/pm`), `mergeStateStatus` not `CLEAN`, or a check pending | exit 1, names the state or the check |
| M5 | P1b | a copy of `merge-pr` saved under `$S` and run from there | exit 1, invocation site |
| M6 | P1b | `merge-pr --dry-run <PR>` on a PR the PM has approved (`ELIDEX_PM_DIR` = the real PM dir, token written) | exit 0, prints the `gh pr merge … --match-head-commit <H> --delete-branch=false` command; the PR is still open |
| M7 | P1b | the first real merge the PM approves after B3, run by the driver from its own PR worktree (cwd = the worktree its live session holds) | merged; sync and cleanup notes printed once; the PR's worktree is **left in place** and the cleanup note says so; no PostToolUse notes in the Claude transcript for that command |
| M8 | P1b | in each Codex lane after its B3 restart, before B3 (4): (a) the lane runs `gh pr merge --help`, a check that the new rules are loaded (it matches the forbidden prefix in the check CLI; with the old rules it only prints help, which is harmless); (b) the literal form `bash /Users/kazuaki/repos/send.sh/elidex/.claude/tools/agent/merge-pr --dry-run <PR>` from its own cwd, with `ELIDEX_PM_DIR` from its launch environment, on the doc PR of B3 (4) (token written in B3 (3); M6's shape), which checks the environment, the site and the token | (a) refused by execpolicy as forbidden. (a) can end two other ways: the runtime may wrap the command in `-lc` and not split it (B1's unmeasured limit), so it prints help even with the new rules loaded; and the Codex head guard fires on the `gh pr merge` text and resolves the current branch's PR, so it can deny (a) by itself — a deny by the head guard is not evidence the rules loaded. (b) exit 0 and the printed command, as M6; the PR is still open. If (a) or (b) fails, the hold of B3 (1) stays, the PM is told, and nothing is merged |

M1–M6 and M8 stop before step 12 of §2 III, so they are safe on a real open PR. The head-moves race (III1) is not
reproducible by hand; it is covered by the test with the fake server.

## §8 Decided (formerly open questions)

Q0, Q5 and the round records: P1a memo §8.

- **Q1** `ELIDEX_PM_DIR` is required; unset or a missing directory refuses (§2 III step 4). Ground: the merge is
  irreversible, so an unknown falls to refuse.
- **Q2** `merge-pr` refuses unless the running file is byte-identical to `origin/main`'s copy, after a fetch (step
  3). Ground: Security by structure — a PR must not be able to weaken its own merge gate.
- **Q3** Every CI check must be complete and green, besides `mergeStateStatus == CLEAN` (step 10). Ground: CLAUDE.md
  Workflow "CI 全 pass を目視確認してから squash merge", made mechanical. Unmeasured assumption kept: that pending
  or failed non-required checks give `UNSTABLE`; step 10 does not rely on it and §6 tests `CLEAN` + pending.
- **Q4** `--dry-run` runs every check and prints the merge command without running it (step 11); the PM's E2E uses
  it on a real PR (§7.5 M6). Ground: the good path needs a check that is not an irreversible act.
- **PM 1328** One merge wrapper, `merge-pr`; `~/.codex/bin/pr-merge` (PM 1003) is retired at B3 (D43, §4.4,
  §7.2). Step 8a takes `pr-merge`'s thread rule (D30).
- **PM 1332** (user, 2026-12-01) CS's comment-only PRs need a PM-written go token from B3: the PM writes one per
  CS PR, after reading CS's codex.md §3 checklist report (where that step comes from: D44). The other form considered, a token exemption for
  that class inside `merge-pr`, kept PM 996's flow but put a second policy in the one wrapper; it was not taken.

## §9 Layering and what is not touched

Layering and what is not touched: P1a memo §9. The two cross-boundary dependencies, which P1b owns:

- **Tracked → global.** `merge-pr` (tracked) runs `~/.claude/hooks/post-merge-sync-main.sh` and
  `post-merge-cleanup-branch.sh` (global) with a hand-built PostToolUse payload (step 14: `.tool_input.command`,
  `.cwd`, the process cwd, `CLAUDE_PROJECT_DIR`). The contract is that interface (sync lines 18–28, cleanup lines
  32–47 and 70–79); its owner is the owner of `~/.claude/hooks` (PM / user, through the dotfiles session if those
  files are dotfiles-managed), who keeps it or changes `merge-pr` with it. `test_merge_pr.py` pins the payload
  `merge-pr` sends; a missing or failing script is a note, never a refusal (F).
- **Global → tracked** (from B3). The Codex allow rule in `~/.codex/rules/default.rules` (global) names the
  tracked file by its path in the `main` worktree, `["bash",
  "/Users/kazuaki/repos/send.sh/elidex/.claude/tools/agent/merge-pr"]`, and the Codex lanes' launch environment
  (global, the PM's restart command) carries `ELIDEX_PM_DIR`. From B3 that rule carries the one documented Codex merge procedure
  (B1), so a PR that renames or moves `merge-pr`, or a move of the `main` worktree, leaves Codex with no working one: the rule
  still matches, and `bash` finds no file. The contract is that path and that variable; its owner is the PM / user,
  who own `~/.codex` and the restart, and who keep it or change the rule with the path. A PR that renames or moves
  `merge-pr` names the rule change in its landing list; from its merge the PM holds Codex merges until the user has
  approved and applied the new rule (a global change: the diff and every caller, as in B1) and the lanes are restarted
  (driver decision, plan-review R1).
