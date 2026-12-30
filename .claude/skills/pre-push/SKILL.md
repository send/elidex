---
name: pre-push
description: Run the full elidex pre-push gate in one shot — cargo fmt → the local checks of CLAUDE.md "Push 前" → /simplify → /code-review → /elidex-review — so no stage gets skipped on a busy PR. Invoke BEFORE `git push` / `gh pr create`. Collapses the 5-stage gate into one decision so the heavy stages (/simplify, /code-review) aren't forgotten.
user-invocable: true
---

# pre-push — one-shot pre-push gate

The elidex pre-push gate is five stages run in a fixed order. The trap is reaching for `/elidex-review` alone and treating it as "the comprehensive one" — it explicitly layers *on top of* `/simplify` and `/code-review` and assumes they ran. This skill makes the whole gate one invocation so the decision surface is "did I run /pre-push?", not five independent "did I remember X?".

## Hard rules

- **No skipping.** Every stage must be invoked. The only exception is the whole-skill Skip-OK clause below (pure **inert** doc PR → don't invoke Stages 3–5; a plan PR whose memo passed plan-review and whose `.rs` changes are comment-only → Stages 3–4 skipped, Stage 5 Axis 4 only; a **review/enforcement-tooling edit is NOT inert** and runs the whole gate — see Skip-OK). Sub-skills have their own internal skip clauses that may fire *during* invocation (e.g. `/elidex-review`'s inert-doc skip, which itself excludes enforcement-tooling edits) — that's the sub-skill's concern, not a reason to skip invoking it from pre-push. Do not invent new per-stage skip conditions here. Record any skip in the landing memo.
- **No substitution.** `/elidex-review` does NOT replace `/simplify` + `/code-review`. Run all of them.
- **Committed input.** Stage 4 is handed a resolved `$BASE...HEAD` range (below) and `/elidex-review` reads that range and nothing else, so an uncommitted working tree is invisible to both — and invisibly so: the gate runs green over an empty or stale diff. **Commit the branch's work before Stage 4**, whether or not a stage produced edits.
- **Fix → re-verify.** If *any* stage produces code edits (a `/simplify` rewrite, a `/code-review` fix, an accepted review finding, etc.) → re-run Stage 1 (fmt) then Stage 2 (the local checks), then **commit** per the rule above. Stage 1 is needed because Stage 3 (`/simplify`) is the pipeline's only auto-apply stage and its output may not be formatted; `cargo fmt --check` in GitHub's CI will reject it otherwise. Later stages and the eventual push must see green, formatted, committed code. (This covers Stages 3/4/5 — no per-stage repeat below.)
- This skill stops **before** `git push` / `gh pr create`. Pushing is a separate authorized action — confirm per the usual remote/shared-state rules.
- **Codex driver**: Stages 3–5 go through the independent Codex session gate — `.claude/skills/drive/codex.md`.

## Stages (fixed order)

### Stage 1 — Format
```sh
cargo fmt --all
```

### Stage 2 — Verify
```sh
cargo test -p <crate> --all-features   # each changed crate
cargo clippy -p <crate> --all-targets --all-features -- -D warnings   # each changed crate
mise run trip-wires
```
The list and its exceptions (tools-only and docs-only changes) are CLAUDE.md "Push 前"; this block only spells the commands. The whole verification, rustdoc included, is GitHub's CI, and nothing merges before it is green.

To run everything locally, use `mise run ci`. It takes a machine-wide exclusive lock itself and waits its turn, printing the holder (`/drive` §8). It prints `ci-scope:` lines saying which gated tasks run and why; a `ci-scope: skipping` line is not a failure. `mise run ci-full` runs every task whatever changed. Do not run `mise run ci-run`, `ci-gated` or `ci-rust` (the unlocked graph) directly.

All of them must be green at the head that is pushed.

### Stage 3 — `/simplify`
Invoke the `simplify` skill. Quality-only pass — reuse / simplification / efficiency / altitude cleanups, read from the range and applied to the working tree. It does not hunt bugs (that's Stage 4); the two are complementary, not redundant. `/simplify` is the pipeline's only auto-apply stage (it mutates the working tree directly), so placing it here ensures both the re-verify (Stage 2 re-run) and the bug net (Stage 4) validate its output.

### Stage 4 — `/code-review`
Invoke the `code-review` skill **on the PR's whole diff**, **effort scaled to difficulty and size**. This is now the primary correctness net: the post-push non-Claude pass **defaults to single-shot** (`/external-review`, currently Codex) — a multi-round loop (`/external-converge`) is **opt-in for high-stakes PRs, not an implicit safety net** — so the depth for routine PRs must come from here.

- **Routine PR** → `/code-review high`. Broad coverage is the floor now — `low`/`medium` were calibrated for when a looping post-push reviewer was the routine backstop, which it no longer is (the post-push default is single-shot; `/external-converge` is opt-in, not automatic).
- **Sensitive-subsystem PR** (touches layout / inline / whitespace / parser, or a `vm/host/` layering path, at ordinary size and difficulty) → `/code-review xhigh`. The subsystem alone no longer buys the deepest pass — owner policy (2026-09-28): with current models `max` is reserved for the tier below, not measured to be unnecessary here.
- **Exceptional PR** — genuinely hard **or** genuinely large: this PR's own diff meets the edge-dense criteria (`CLAUDE.md` "Edge-dense work": ≥3 intersecting invariant axes, or no canonical algorithm) — judged on the diff, not inherited from an umbrella, so a narrowly-scoped per-PR slice is not exceptional just because its program is, or a diff too large to hold in one pass (many crates / thousands of changed lines) → `/code-review max`, the ceiling of this gate (`ultra`, the cloud pass, is not used).
- **Name the tier and the reason in one line on every run**, so an under-scoped choice is visible rather than silent. **Between tiers, pick the lower one.**
- ⚠ **Reaching the whole diff** (https://code.claude.com/docs/en/code-review.md): resolve `$BASE` (defined in `/elidex-review`'s SKILL.md) and pass the resolved range — e.g. `/code-review high origin/main...HEAD`; skill arguments are not shell-expanded, so a literal `$BASE` reaches it as text. With no target, `/code-review` reviews the commits ahead of the branch's upstream plus uncommitted changes — on a branch pushed once, the unpushed commits, not the PR.
- `/review` is an alias of `/code-review` since Claude Code v2.1.223 (same page), so the former Stage 5 is this stage.

Apply the fixes worth taking.

⚠ **Folding the old Stage 5 in here dropped a sample, and nothing here replaces it.** `/review` and `/code-review` are one command, so the fold lost no distinct reviewer — but the old Stage 5 also ran *after* Stage 4's fixes, so the diff was sampled twice, and this project has measured byte-identical re-runs producing findings the first pass missed (#515). What should stand in its place — a two-pass floor, where a re-run sits relative to the commit, how the loop terminates, whether the effort level carries across a model-issued re-invocation — is a gate design decision of its own and is open: `#11-pre-push-second-sample`.

### Stage 5 — `/elidex-review`
Invoke the `elidex-review` skill. The project-specific 5-axis design review (Layering / ECS-native / pragmatic / spec / project-context). This is the final design gate. The post-push non-Claude pass defaults to a single-shot second opinion (`/external-review`, currently Codex); `/external-converge` (multi-round to real-gap exhaustion) is opt-in for high-stakes PRs, not an implicit safety net — so this gate plus Stage 4's tiered effort carry the bulk of the design review. `/elidex-review` chooses full or plan-drift mode itself; that is not a pre-push skip.

## On completion

When Stages 1–5 are all green / addressed, the branch is push-ready. Surface the push / PR proposal to the user (do not push autonomously unless previously authorized).

## Skip-OK (whole skill)

- Pure inert doc / non-code PR — no `**/*.rs` change **and** no change to review/enforcement behavior — → skip Stages 3–5; note the skip in the landing memo. Stages 1–2 still run.
  - **EXCEPT a review/enforcement-tooling edit**, which is NOT inert → it runs the **whole gate (Stages 3–5)**, not this skip (no per-stage carve — that would violate the "No skipping" hard rule above). For *what counts* as such an edit (which paths, executable-vs-inert, why) → **`/elidex-review` "Skip OK" is the single source**; not restated here.
- **Plan PR** — the PR's substance is plan memos under `docs/plans/` that passed `/elidex-plan-review` at the head being pushed (no non-clerical memo edit since the last clean review, per `elidex-review/workflow.md` Step 4.5 Trigger A), and every `**/*.rs` change is comment-only (`git diff $BASE...HEAD -- '*.rs' | grep -E '^[+-][^+-]' | grep -vE '^[+-]\s*//'` prints nothing) → skip Stages 3–4; Stage 5 runs Axis 4 only, over the comment hunks, as one agent. Stages 1–2 still run. The review/enforcement-tooling carve-out above still applies (such an edit runs the whole gate).
  - Why: Stage 5 is the same five axes (`elidex-review/axes.md`) the memo already passed in `/elidex-plan-review`; Stage 4 has no code to find bugs in. The comment hunks can still carry spec claims, so Axis 4 stays.
- Otherwise: run the whole gate.

(The inert-doc clause isn't a *new* skip — `/simplify`, `/code-review`, and `/elidex-review` each independently treat *inert* doc-only as skip-OK and would return 0 findings; it hoists that to avoid three no-op invocations. The Plan PR clause *is* a skip of its own (PM 1771, user-approved 2026-12-12): it rests on the memo having passed the same five axes in `/elidex-plan-review`, so it lapses whenever that premise does. The carve-out — review/enforcement-tooling edits aren't inert — lives in `/elidex-review`'s "Skip OK"; this references it, doesn't restate it.)
