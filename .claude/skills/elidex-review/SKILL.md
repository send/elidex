---
name: elidex-review
description: elidex project-specific pre-push design review (5-agent parallel). Checks Layering mandate / ECS-native lens (with component data-flow integrity) / pragmatic shortcut / spec citation / project-context beyond what generic /code-review covers. Run BEFORE `git push` — the final design gate, now carrying the bulk of the design review since the post-push non-Claude pass is a single-shot second opinion (/external-review, currently Codex), not a convergence loop.
user-invocable: true
---

# elidex-review — pre-push diff review

`/simplify` と `/code-review` **の上に重ねる** elidex 専門 design review (両方が先に走った前提で書かれている)。`/pre-push` gate の最終段 = design 最終 gate。post-push の 非-Claude reviewer は single-shot second opinion (`/external-review`、現 Codex/Plus) になったので、この gate と `/code-review` 段の tiered effort (high / xhigh / max) が design review の主担。「後続 loop が残りを拾う」前提で圧縮するのでなく、ここで取り切る。

- **Axis SSoT**: `./axes.md` (5 axis 定義、`elidex-plan-review` と共有)
- **Workflow SSoT**: `./workflow.md` (Step 1.5 / 1.6 rename-propagation sweep / 2 agent prompt template / 3 / 3.5 / 4 / 4.5 + anti-patterns)

本 SKILL.md = thin lifecycle wrapper for input = `git diff $BASE...HEAD` (3-dot / merge-base vs the freshened base — `origin/main` after a best-effort fetch, falling back to local `main`; the branch's own changes, matching the GitHub PR diff)。

## When to invoke

- **Pre-push 必須段**: `/pre-push` gate の最終段 = 最終 design gate (段の一覧と順序は `/pre-push` の SKILL.md が正)
- generic `/code-review` だけでは elidex-specific design 原則違反は漏れる (Layering mandate / ideal-over-pragmatic 等)

## Skip OK

**Default = run the full review** (5-agent cost ~5 min + audit trail). Skipping (this pre-push pass OR the `/external-converge` TERMINAL fix-delta pass) is justified **only when you can honestly fill a per-axis expected-yield=0 table** (`feedback_terminal-elidex-review-skip-justification.md`, #231) — state, per axis, why this change cannot plausibly trip it. **When in doubt, run it.**

The decision is a **per-PR judgment per axis ("could this change plausibly trip this axis?"), NOT a pre-baked lookup of skippable shapes**. The triggers below are framed **fail-safe — "the axis FIRES (→ run, don't skip) when…"**, deliberately non-exhaustive: an incomplete trigger list only makes you over-run (safe), never wrongly-skip. **An axis is yield-0 only when none of its triggers fire AND you cannot otherwise see this PR tripping it. When in doubt, run it.**

| Axis | Fires (→ run, not skip) when… (non-exhaustive) |
|---|---|
| 1 Layering | a `vm/host/` change, OR a core-vs-compat VM change (`crates/script/elidex-js/src/vm/` outside `host/` — e.g. a sloppy-mode / Annex-B slot in core VM) |
| 2 ECS-native | any ECS component / code-logic change |
| 3 Pragmatic | a stub / scope-cut / edge-dense bundling |
| 4 Spec citation | a spec citation added / renumbered / edited, OR a **new citation-required surface** (native / DomApiHandler / engine-indep algorithm that should carry a spec citation, even if one wasn't added) — and an external silent-zero round does NOT prove webref §/AO lookups ran |
| 5 Project-context | a defer-ledger / slot / roadmap change, or a past-lesson re-introduction |

**The one non-obvious case**: an edit that changes *review/enforcement behavior itself* — a detect entry, workflow step, gate, skip rule, axis definition, or the gate tooling (`.claude/skills/**`, `.claude/tools/**` e.g. `webref`, `.claude/hooks/**`) — **cannot honestly show yield 0** (it alters how the gates behave despite touching no Rust), so it is never skippable — run the **full** `/pre-push` gate, not a per-stage subset. This matters most for executable gate code (`.py` / `.sh` / `webref`): `mise run ci` runs the trip-wires and the Python suites (`tools-test`), and the cargo tasks only when the change hits `.github/ci-paths.yml` (a `ci-scope:` line says which ran); these check only what the gate code's own tests assert, so the correctness/quality stages remain its only *review* coverage. Genuinely skippable = pure inert doc/comment text (typo / wording / formatting) tripping none of the rows above.

## Workflow

### Step 1 — Collect diff + resolve repo root

```bash
# Session-isolated scratch dir. Concurrent /elidex-review runs in PARALLEL
# SESSIONS must not clobber each other's diff/stat/dry-run, so key the dir on the
# session id (distinct per session, stable across this session's Bash calls). The
# `rm -rf` clears same-session prior-PR residue (the Write "Read first" guard
# otherwise trips agents on a stale dry-run) WITHOUT touching other sessions.
RUN_DIR="/tmp/elidex-review.${CLAUDE_CODE_SESSION_ID:-$$}"
rm -rf "$RUN_DIR" && mkdir -p "$RUN_DIR"

# Resolve $BASE against CURRENT remote main (the GitHub PR diff's base), not a
# possibly-stale local main. Best-effort fetch — warn on failure rather than
# silently using a stale ref.
git fetch --quiet origin main 2>/dev/null \
  || echo "⚠ could not fetch origin/main (offline?) — base may be stale; using last-known refs." >&2
if git rev-parse --verify --quiet origin/main >/dev/null; then BASE=origin/main
elif git rev-parse --verify --quiet main >/dev/null; then BASE=main
else echo "no origin/main or local main to diff against — fetch the base branch first" >&2; exit 1; fi

# 3-dot `$BASE...HEAD` = merge-base..HEAD (the branch's own commits, matching
# the GitHub PR diff). Avoids the 2-dot phantom-deletion failure mode when the
# base has advanced past the branch's fork point.
git diff "$BASE"...HEAD > "$RUN_DIR/diff"
git diff "$BASE"...HEAD --stat > "$RUN_DIR/stat"
wc -l "$RUN_DIR/diff"
echo "RUN_DIR=$RUN_DIR"   # Step 1.5 dry-run + Step 2 agents read $RUN_DIR/{diff,stat,dry-run.md} — substitute this concrete path

# Staleness preflight: warn if $BASE has advanced past merge-base (review still
# correct, but semantic drift against newer base code is invisible). Non-blocking.
if ! git merge-base --is-ancestor "$BASE" HEAD; then
  behind=$(git rev-list --count "HEAD..$BASE")
  echo "⚠ branch is ${behind} commit(s) behind ${BASE} — consider 'git rebase ${BASE}' before pushing." >&2
fi

# Resolve repo root for Step 2 agent prompts (axes.md absolute path placeholder)
REPO_ROOT=$(git rev-parse --show-toplevel)
test -f "$REPO_ROOT/.claude/skills/elidex-review/axes.md" || { echo "axes.md missing at $REPO_ROOT/.claude/skills/elidex-review/axes.md" >&2; exit 1; }
```

Diff size > 5000 行なら user 確認 (5-agent token cost 過大)。

### Step 1.5 — Mental dry-run

`workflow.md` § "Step 1.5" を適用、output を `$RUN_DIR/dry-run.md` (Step 1 で echo した session-isolated concrete path) に。**対象は test 限定ではない** — workflow.md 通り「新規/変更 test case AND new code path that reads ECS components」両方 (refactor PR の new caller / new system query 等 non-test も含む) を simulate、Sub-check 2b coverage を担保。Step 2 Agent 2 prompt に hand off。

### Step 1.6 — Rename / reframe propagation sweep (conditional)

`workflow.md` § "Step 1.6" を適用。diff が symbol rename / file move / citation renumber / terminology reframe を含む時のみ — old-form を repo 全体 grep + sibling 近傍 scan して un-propagated site を Step 3 findings に。token shift が無ければ skip。

### Step 2 — Launch 5 agents in parallel

`workflow.md` § "Step 2" の prompt template + variable table を使う。本 skill の変数:

| Variable | Value |
|---|---|
| `<INPUT_TAG>` | `[diff]` |
| `<INPUT_PATH>` | `$RUN_DIR/diff` (stat at `$RUN_DIR/stat`) — the session-isolated path from Step 1 |
| `<INPUT_CONTEXT>` | the branch's own changes vs the resolved base, 3-dot `$BASE...HEAD` where `$BASE` = current `origin/main` |
| `<DRYRUN_PATH>` | `$RUN_DIR/dry-run.md` |
| `<LOC_RULE>` | `file:line` |

`$RUN_DIR` = the concrete session-isolated path echoed by Step 1 — substitute the resolved literal into each agent prompt (agents Read the absolute path; they do NOT recompute `$RUN_DIR`), exactly like `${REPO_ROOT}`.

### Step 3 / 3.5 / 4 / 4.5

`workflow.md` § "Step 3" / "Step 3.5" / "Step 4" / "Step 4.5" 参照。

Diff-stage 特記事項のみ: Step 4.5 (fix-delta re-verification) の placement は **push 直前に cumulative 一括** (workflow.md "Placement" 節参照、code fix は plan fix より独立なので即時でなく batch)。

## Recommendation phrasing (skill-specific)

- **CRIT**: fix BEFORE push (post-push の single-pass external review (Codex) でほぼ確実に flag される。loop が無くなった分、ここで取り切る重要度が上がっている)
- **IMP**: push 前 fix 推奨 (single-pass external review (Codex) で flag される可能性が高い)
- **MIN**: judgment (defer 可、landing memo で justify)
- **FP**: reject — report に one-line citation を添えて (user 承認不要)

**Pre-push gate**: 0 CRIT + 0 IMP → push / 1+ CRIT → push 前 fix mandatory / 1+ IMP → Step 3.5 disposition に従う (real → fix; defer は explicit-slot 条件を満たす時のみ)。gate 判定は report — lens 収束済みなら user 承認は不要 (workflow.md Step 4)。
