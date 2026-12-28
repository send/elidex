# elidex review workflow — SSoT

Shared lifecycle for `elidex-review` (post-impl diff) and `elidex-plan-review` (pre-impl plan-memo).  Each skill's `SKILL.md` is a thin wrapper providing:

- Input collection (Step 1 — `git diff` vs plan-memo path)
- Per-skill variables (input type tag / dry-run file path / location identifier) consumed by the shared Step 2 prompt template below
- Recommendation phrasing specific to that gate (push gate vs implementation gate)
- Skill-specific extras (e.g., plan-review Step 5)

This file owns the rest: Step 1.5 methodology / Step 2 agent prompt template / Step 3 aggregation / Step 3.5 philosophy alignment / Step 4 confirmation / Step 4.5 fix-delta re-verification / anti-patterns.

## Step 1.5 — Mental dry-run (mandatory)

Axis 2 sub-check 2b (component data-flow integrity) detects gaps invisible to plain text scan.  Scenario simulation is the only detection vector.  **Skipping makes Step 2 Agent 2 ineffective for sub-check 2b.**

For each **new/changed test case** AND **new code path that reads ECS components** (refactor PR の new caller / new system query 等も対象 — test に限らない) in the input:

1. Mental-execute setup line by line.
2. At each line, identify ECS components / IDL properties / VM state being read.
3. For each read, identify the write-path that populates it (IDL setter / `setAttribute` / parser path / `MutationDispatcher` consumer / bulk-init hook).
4. Verify the write-path is wired by the change (or pre-existing).  If a step assumes state populated by an unwired mechanism, record:

   ```markdown
   ## <scenario identifier> dry-run

   - Read assumption: `<component>.<field>` after `<step>`
   - SoT mutation paths exercised by scenario: <list>
   - Write paths wired by change / existing impl: <list>
   - **Gap**: <description>
   ```

   `<scenario identifier>` は test の場合 `<file>:<test_name>` / non-test の場合 `<file>:<fn_name>` / plan-memo の場合 `plan §<section> §E-<N>` 等、scenario を一意に指す identifier を入れる。

5. Output to `<dry-run-file>` (the session-isolated `$RUN_DIR/dry-run.md`; each SKILL.md Step 1 resolves `$RUN_DIR` — see "Concurrency isolation" under Step 2).
6. Step 2 Agent 2 prompt receives `<dry-run-file>` path and incorporates gaps into Sub-check 2b findings.

## Step 1.6 — Rename / reframe propagation sweep (conditional, mechanical)

**Trigger**: the input **renames a symbol, moves/renames a file, renumbers a citation, or reframes terminology** (e.g. a framing change like "R-loop → single-pass", a §-number bump, an API rename). Skip if the change introduces no such token shift.

A token changed at the sites the author was looking at but left un-propagated to its siblings is a recurring miss — and one a single-pass external review (Codex) *will* catch, so catch it pre-push. PR #278 precedent: `elidex-review/SKILL.md` line 9 updated to "6 段 gate" but line 18 left at "5 段目" (+ omitted `/simplify`); a copied overlay left a stale `~/.claude/skills/copilot-review/SKILL.md` path that should have been `copilot-converge`. Memory: `feedback_mechanical-sweep-sibling-cite-scan-mandatory.md`.

Mechanical (no agent), before dispatching Step 2. For each renamed/reframed token:

1. Grep the **old** form across the **whole repo** (not just changed files) — every surviving hit is a candidate un-propagated site.
2. Grep around the **new** form's neighbours (sibling files, same-cluster docs) for the stale variant.
3. Separate *historical* uses that must stay (incident descriptors, changelogs, "PR #X had N R-loop rounds") from *present-tense* claims that must propagate — only the latter are findings.
4. **Prose-substantive entries (not token swaps) → surface, never auto-apply.** If a swept site needs *prose rewriting* — an AO was removed/renamed, or the claim is no longer spec-accurate — rather than a mechanical §-number / token swap, flag it `prose-substantive`, surface the OLD + proposed NEW prose for review, and do NOT apply it inline (especially when the sweep is delegated to a sub-agent). Layered technical claims get the layering wrong while sounding authoritative — and a confident one-line rewrite of a subtly-layered spec docstring (TypedArray-vs-DataView endianness is one genuinely treacherous example: the repeated back-and-forth over this guardrail's *own* wording for it — across several review rounds — is itself the evidence that such claims must not be auto-applied) is exactly the prose to surface for human review (`feedback_r0-subagent-prose-claim-error-mode.md`, PR #231 R6).

Surviving present-tense stale sites → feed into Step 3 as `consistency`-category findings. (Plan-review's analogue is `grep_pass.py` — this step is the diff-review counterpart; both enforce the same sibling-scan mandate.)

## Step 2 — Agent invocation (5-agent parallel)

**同一 message 内 5 並列 Agent tool call** (sequential / inline self-review NG、§ "Anti-patterns" 参照)。

5 本とも `subagent_type: reviewer` で起動する (振り分け・途中停止・定義が無い環境での fallback は CLAUDE.md「サブエージェント振り分け」)。

Each SKILL.md supplies five variables before dispatching the agents (substitute the literal values into the prompt below):

| Variable | `elidex-review` (diff) | `elidex-plan-review` (plan) |
|---|---|---|
| `<INPUT_TAG>` | `[diff]` | `[plan]` |
| `<INPUT_PATH>` — what each agent reads | `$RUN_DIR/diff` (stat at `$RUN_DIR/stat`) | the plan-memo absolute path |
| `<INPUT_CONTEXT>` — one-line description for the agent prompt | the branch's own changes vs the resolved base, 3-dot `$BASE...HEAD` where `$BASE` = current `origin/main` | the plan-memo before implementation |
| `<DRYRUN_PATH>` — Agent 2 only | `$RUN_DIR/dry-run.md` | `$RUN_DIR/dry-run.md` |
| `<LOC_RULE>` — how each finding cites location | `file:line` | plan-memo §section identifiers (e.g. `plan-memo §C-3`) |

**Concurrency isolation (both skills)**: `$RUN_DIR` is a per-session scratch dir (`/tmp/<skill>.${CLAUDE_CODE_SESSION_ID:-$$}`) created + echoed by each SKILL.md Step 1, so `/elidex-review` (or `/elidex-plan-review`) running in **parallel sessions** never clobber each other's `diff` / `stat` / `dry-run.md` (fixed `/tmp/elidex-*.diff` paths silently cross-corrupted before — a later session's `git diff` overwrote an earlier session's, and the Step-1 stale-clear `rm` could delete another session's in-flight file). Substitute the resolved absolute literal into every agent prompt (agents Read the path; they do NOT recompute `$RUN_DIR` — like `${REPO_ROOT}`).

Shared prompt template (one Agent tool call per axis, all of the mode's agents in a single message):

```
Agent <N> — Axis <name> review.

Read ${REPO_ROOT}/.claude/skills/elidex-review/axes.md Axis <N> section.
(${REPO_ROOT} resolved in Step 1 via `git rev-parse --show-toplevel`; substitute the concrete absolute path before dispatching the agent.)

Apply Axis <N> Detect entries tagged <INPUT_TAG> or [both] to <INPUT_PATH> (<INPUT_CONTEXT>).

<Agent 2 only>: Also read <DRYRUN_PATH> and incorporate gaps into Sub-check 2b findings.

Output per axes.md Axis <N> "Output format", using <LOC_RULE> for the location field. Severity per axes.md common calibration. Acceptable exceptions per axis. Read whatever axes.md Axis <N> requires, including memory/ and repo-wide greps (this overrides the agent definition's diff-only read scope). Do NOT propose fixes (this overrides only the agent definition's fix-direction field; still mark uncertain findings as uncertain) — list raw suggestion only. Report total findings count by severity at end. If you must stop before finishing (turn limit), end with a checklist of (Detect entry × target file/§) pairs marked done / not done, with the total count, so a successor can resume from the not-done items.
```

Axis ↔ agent mapping (stable, both skills):

| Agent | Axis |
|-------|------|
| 1 | Axis 1 — Layering mandate |
| 2 | Axis 2 — ECS-native lens (+ dry-run) |
| 3 | Axis 3 — Pragmatic shortcut |
| 4 | Axis 4 — Spec citation |
| 5 | Axis 5 — Project-context |

Plan-drift mode uses its own three-agent mapping (`elidex-review/SKILL.md`); plan-review always uses this one. In `/elidex-review`, either mode drops Agent 1 when Step 1's Axis 1 trigger did not fire (`elidex-review/SKILL.md` "Skip OK"); the agent counts in Step 2, Step 3 and Anti-patterns are the counts before that.

## Step 3 — Aggregate

After the mode's agents return (five; three in plan-drift mode), emit the summary in this exact format:

```markdown
## <skill-name> summary

| Agent | CRIT | IMP | MIN | FP |
|---|---|---|---|---|
| 1 Layering mandate | N | N | N | N |
| 2 ECS-native lens | N | N | N | N |
| 3 Pragmatic shortcut | N | N | N | N |
| 4 Spec citation | N | N | N | N |
| 5 Project context | N | N | N | N |
| **Total** | N | N | N | N |

## Findings (severity 順)

[per-finding: `F<N>` ID + agent label + severity + file:line or §section + summary + agent's *raw* suggested fix]
```

**Axis not launched** (`/elidex-review` only): an axis whose trigger did not fire has `not fired (<the trigger's output>)` in place of its counts, e.g. `not fired (0 of 12 files)` for Axis 1. It is not `未完了`; the gate verdict is taken over the launched axes.

**未完了の軸**: agent が soft limit / maxTurns で途中停止した軸は、件数の代わりに行を `未完了 (M/N)` と書き、gate 判定をしない。軸ごとの状態は `$RUN_DIR/axis-<N>.md` に置き、報告ではなくこのファイルを正典とする (CLAUDE.md「サブエージェント振り分け」規則 2):
- **作業リスト (分母 N)**: 最初の agent が報告した (Detect entry × target) の全体リストで固定する。後継は同じリストの未済分だけを受け取り、リストを縮めない (項目を追加した場合は N を増やす)。
- **findings は累積**: 各 agent が報告した findings をこのファイルに追記し、後継には「既出 findings (重複報告しない)」として渡す。軸の件数は前任・後継の findings の和集合で数える — 後継の報告だけで行を埋めない。
- 全項目が済になった時点で、その軸の行を累積件数で埋める。全軸が件数で埋まってから gate 判定をする。

### Finding ID rule

- Sequential monotonic counter `F1, F2, …` across ALL findings regardless of severity / source agent.
- Severity-sorted display order (CRIT → IMP → MIN → FP).
- `FP` IDs leave gaps in the fix-tier set (Step 3.5 emits `Fix decision` blocks ONLY for `CRIT`/`IMP`/`MIN`).  Example: with F1=IMP, F2=FP, F3=MIN → fix-tier list is `{F1, F3}`, not `F1..F3` (the range expression contradicts the gap).
- Subsumption refs in Step 3.5 use these IDs (`Subsumption check: F1 + F5`).

⚠️ **Do NOT recommend fixes at Step 3.**  Agent suggestions are raw input only.  The philosophy-aligned fix proposal is composed in Step 3.5.  Treating the agent suggestion as canonical at Step 3 (smallest-patch bias) is exactly the behavior these skills exist to counteract.

## Step 3.5 — Philosophy alignment (mandatory before Step 4)

Agent suggestions skew polish-level (rename / const / doc / accept-as-is).  CLAUDE.md "ideal over pragmatic" demands structural-level fixes when available.

For each fix-tier finding, produce a user-visible decision record using these prompts:

1. **What does CLAUDE.md philosophy demand here?** — ideal over pragmatic / dead code 接続 or 削除 / 後方互換性 NG / TODO 先送り禁止 / lesson #276 ObjectKind uniformity.
2. **Symptom vs root?** — Symptom: rename / const / doc / accept-as-is / debug_assert.  Root: drop dead code / replace with existing abstraction / use ECS-native pattern / restructure caller / **carve out prerequisite PR**.  Default root unless concrete cost overrides.
3. **Subsumption check?** — Can one structural fix close multiple findings?  Look for cross-finding root cause before fixing each in isolation.
4. **Polish-domination smell?** — If your fix-option list is mostly polish with no structural option, **suspect the framing**.  Re-read through ECS-native + ideal-over-pragmatic lens.
5. **Fix-scope sibling sweep (when the fix adds a gate/invariant)?** — If the chosen fix introduces a *new gate / invariant / predicate*, `grep` for sibling **sites** expressing the same semantic class (esp. the adjacent fns you just read while making the fix) and **scope the `Proposed fix` / `Concrete action` to cover ALL of them**, so that when the fix is applied — *after Step 4 passes; **Auto-fix NG** still holds, no edits during Step 3.5* — it closes the whole class in one commit.  Distinct from the subsumption check (point 3 closes multiple *findings*): here you proactively fold in sibling *sites the reviewer hasn't flagged yet*, so it can't surface them one-per-round (`feedback_gate-fix-sweep-sibling-sites-one-pass.md`, #339 — a namespace gate added at one site over 3 rounds when one sweep would have closed it).  The fix-scope/code-level analogue of Step 1.6's citation sibling-scan.

Emit one block per fix-tier finding:

```
### Fix decision — F<N>: <one-line finding summary>

- **Demand (philosophy)**: <CLAUDE.md axis cited>
- **Agent suggestion**: <symptom-level | root-level> — <one-line excerpt>
- **Root-level alternative**: <structural fix OR "separate prerequisite PR" OR "none — agent suggestion already structural">
- **Subsumption check**: <other F<M> this fix resolves, OR "none">
- **Polish-domination smell**: <triggered? — if yes the alternative is the proposed fix>
- **Sibling-site sweep** (point 5): <if the fix adds a new gate/invariant/predicate: the sibling sites grepped + folded into Concrete action; ELSE "n/a — no new gate/invariant">
- **Proposed fix**: <chosen, one sentence>
- **Concrete action**: <skill-specific — code-edit OR plan-memo edit OR prerequisite PR carve-out; includes the swept sibling sites>
```

The aggregate of these blocks IS the philosophy-aligned fix proposal.  Step 4 references these IDs.

**Pattern source**: 2026-05-19 D-31 PR trial of /elidex-review.  F10 initially listed 3 polish options; user pushed back twice and full re-evaluation produced ~8 polish→structural reversals.  Memory (incident record): `feedback_review-fix-philosophy-first.md`.

### Disposition discipline + smell-word triggers (SSoT)

This is the **operative SSoT** for finding-disposition (git-tracked here; the `memory/feedback_*` files are point-in-time incident records that *cite* this section, not the reverse). Applies to every review-fix aggregation — `/elidex-review`, `/external-review`, `/external-converge`, coworker comments.

**Root failure to prevent** (#295, multi-round Codex): mis-categorizing "how to handle this finding / batch" as a *process / convergence* decision (judged by cost / time / fatigue) when it is a **design** decision (judged by merit). The category selects the lens; mis-categorizing silently routes to the pragmatic lens and skips Step 3.5.

- **Every finding disposition is a design decision**: real → **fully fix** (incl. real MINs); FP → **reject** with a one-line spec / prior-decision citation. There is **no third "edge / nice-to-have / diminishing-returns" bucket** — that bucket *is* the forbidden pragmatic scope-cut.
- **Loop-round count / fatigue / momentum are NOT inputs** to a disposition or a stop decision. In a plan re-check loop the pass count has one use, and it is neither of those: it decides who writes the next revision of a region and who decides it ("Loop end" under Step 4.5).
- **Smell-word hard trigger (canonical list)** — if any of these, or the *impulse*, surfaces in your own reasoning, STOP and re-run Step 3.5 before acting: **"diminishing returns / ultra-edge / good enough / もう十分 / 一旦 merge / 一旦止める / scope 削る / そこまでやる価値ない"**.  The smell is the signal to re-derive, never the conclusion.
- **Philosophy eval BEFORE surfacing to the user**: never present a pragmatic option as the *recommendation*; don't use `AskUserQuestion` to launder a pragmatic default (it is only for a genuinely user-owned question that *survives* this lens). A surfaced pragmatic option is labeled "deviation from the ideal default — needs your opt-in".
- **Valid defer** = genuine cross-PR scope boundary with an explicit slot (`feedback_defer-slot-eligibility-audit-at-create`), never "rare / annoying / edge".

Loop-specific convergence (stop = real-gap exhaustion, not round-count) → `memory/feedback_review-loop-convergence-merit-not-fatigue.md`, enforced as the `/external-converge` Step-4 **attestation gate** (the skill embeds the unskippable trip-wire; this section is the SSoT for the rules).

## Step 4 — Disposition gate (report + proceed; ask only a genuinely user-owned fork)

**Zero fix-tier short-circuit**: if CRIT/IMP/MIN all 0 (FP only or no findings), skip Step 3.5 block emission; report "0 fix-tier findings; FP <N> 件 reject" and exit.

**≥1 fix-tier**: reference the concrete fix-tier ID list (e.g. `F1, F3, F4` when F2 is FP — NOT `F1..F4`).  The Step 3.5 blocks ARE the decision record — when every block's disposition converged under the lens (real → fix / FP → reject-with-citation) and no block contains a genuinely user-owned fork, **proceed without asking**: report the block IDs, apply their Proposed fixes, and state the gate impact (push gate / impl gate / escalation if CRIT held).  収束後に聞くのは decision offload (`feedback_decide-via-philosophy-before-asking` — 7 再発、うち 3 回は本節の旧文言 "user decision drives" / "1+ IMP → user 判断" を ask の根拠にした)。

**Ask only when** a Step 3.5 block genuinely fails to converge — the fix requires a deviation opt-in from the ideal default, or a roadmap/scope/business tradeoff philosophy cannot decide, or options remain equally defensible after the full lens pass.  Then ask about THAT block only, with the lens analysis + recommendation attached (収束しなかった理由を添えて — hook の lens-attest はこの記録であって、収束を自認したまま聞く免罪符ではない)。

≥1 fix-tier without Step 3.5 block = gate violation, return to Step 3.5.  "Auto-fix NG" の射程は Anti-patterns 参照 — *unaligned* な編集の禁止であって、lens 収束済み disposition の実行を user 承認に回す license ではない。

## Step 4.5 — Fix-delta re-verification (classify every fix; re-check is conditional)

**The gate detects the *original* input; the *fix* it produces is itself unverified.**  A review proposes a fix (Step 3.5), the orchestrator applies it — and nothing independently re-screens the applied fix.  Self-applied re-checks fail here: the orchestrator is biased toward converging.  This is where manual push-back keeps landing (especially plan-stage, where a "fix" is a one-line *design decision* with the widest blast radius and the cheapest re-read).

**Classification is mandatory for every applied fix; the re-check/re-derivation it triggers is conditional** (clerical fixes classify-then-stop).  Two **orthogonal** triggers screen each fix.  Trigger A screens the *fix's mechanics*; Trigger B screens the *finding's framing* (a surface fix to a real design matter often looks clerical under A — B catches it).

### Trigger A — fix tier (mechanics of the fix)

Classify each applied fix (grey cases → resolve to the *higher* tier; a false-positive re-read is cheaper than a missed drift):

| Tier | Definition | Action |
|---|---|---|
| **clerical** | citation / wording / section-number / comment / cfg-gate / scope-doc — no behavior or design change | apply, no re-review |
| **design-affecting** | touches a **type / data structure / invariant / algorithm / control-flow / scope (defer・prereq) / premise** — localized | **focused re-check** |
| **structural** | changes the input *shape* — plan §section restructure / diff-wide restructure | **re-run all five axes from Step 1**, each agent scoped to the changed sections, the sections they reference or are referenced by, the prior findings, and a Step 1.5 dry-run of the changed scenarios; whole-input scope only when a slice boundary, an owner or the final form changes (the same changes that re-open the architect's structural review, `/architect` §4) |

**Focused re-check** (cheap, independent — precedent: wrapper-identity-seam "focused Axis 2 re-review = 0/0/0"): one *fresh* sub-agent per pass, which did not author the fix, covering every axis the applied fixes touch, over the changed hunks and the prior findings they answer — not one agent per axis.  Detect-only.  Question: *"is this fix clean on the axes it touches?"*  Zooms **in**. Each new finding carries `origin: fix` (text this revision added or changed), `carried` (a prior finding not closed), `outside` (unchanged text) or `input` (a PM / architect decision or a measurement folded in this revision).

### Trigger B — symptom-shaped finding (framing of the finding) ⚠ catches the surface-fix-to-design-matter case

A finding is **symptom-shaped** if it prescribes a *local mechanism* ("add a guard / null-check / sort / cast", "handle the empty case", "fix this message") rather than naming the *root defect*.  Responding to it literally produces a surface patch that **looks clerical under Trigger A and would skip** — yet the root may be a design matter elsewhere (the state shouldn't be reachable; a missing abstraction; an invariant that should hold by construction).

When a fix responds to a symptom-shaped finding, run a **root-cause re-derivation** *regardless of its Trigger-A tier* (this **overrides clerical-skip**):
- **Scope**: NOT the changed hunk — the **surrounding design** the symptom lives in (root causes usually sit *outside* the hunk; that's why the surface fix was reachable).  Zooms **out**.
- **Independence + adversarial brief**: a fresh sub-agent told *"the review framed this as `<finding>` and the applied fix was `<fix>`; ignore that framing — what is the root cause, and is this hunk even the right place to fix it, or should the invariant hold by construction upstream?"*
- **Detect-only**: a root-level alternative → surface as a new Step 3.5 Fix decision (disposition は fresh な Step 3.5 lens pass で — root-fix vs. accept-surface-with-explicit-justification; user に回すのは genuinely user-owned な時のみ).

> v1 heuristic (calibrate with use): when unsure whether a finding is symptom-shaped, run B.  Process can't fully kill the symptom-vs-root miss (root scope is context-dependent, the fixer is convergence-biased) — B reduces it via independence + zoom-out + anti-framing.

### Placement (blast-radius-weighted, NOT uniform)

- **plan-review**: re-check each design-affecting / symptom-shaped fix **immediately** — plan fixes *compound* (later plan decisions build on the corrected one).
- **elidex-review (diff) / external-review**: batch into **one cumulative pass at the end** (pre-push / pre-merge) — code fixes are more independent and the irreversible step is the natural gate.

When every fix is clerical under A **and** none answered a symptom-shaped finding under B, the **re-check/re-derivation is skipped** — classification itself is always done (that is how you established the fixes are clerical).

### Loop end (plan re-check loop)

When the loop ends is unchanged (`elidex-plan-review/SKILL.md` Step 5: a clean re-check). This section changes no
disposition and stops no review: Step 3.5 "Disposition discipline" governs both, and every pass still runs. A pass is
one review of the memo at one revision: the first review, then each re-check or structural re-run. The pass count
decides only who writes the next revision of a region and who decides it:

- **Same region, third pass.** When three consecutive passes each report a CRIT/IMP in the same region of the memo
  (the same §, table or rule, including text an earlier fix added there), stop patching that region. Answer the
  generator-layer question (`/external-converge` Step 4) in writing. Then one designer, one model tier up (a
  capability stop under `~/.claude/CLAUDE.md`「サブエージェント振り分け」rule 5), rewrites the region once from the loop's
  full finding list and the settled constraints. Re-check the rewritten region as a whole. A driver with no
  subagents reports to the PM at this point instead.
- **Still there after the rewrite.** Do not patch again. Ask the architect (`/drive` §2) to rule on the rule or design
  the region states: it is undecided. Tell the PM in one line. Other regions continue.
- **Waiting on a ruling.** While a finding in a region waits for an architect or PM answer, do not revise or re-check
  that region. Fold the answers already in hand into one revision, then run one pass.

## Anti-patterns (common to both skills)

- **All agents of the mode in one message**: five in full mode, three in plan-drift mode (`SKILL.md` "Plan-drift mode"); sequential = ~Nx slow.
- **Self-review ≠ multi-agent review**: 1 agent / inline self-evaluation skips parallel independent perspectives → single-perspective blind spot remains (2026-05-19 D-29 trial precedent: self-review missed Axis 2 sub-check 2b → 場当たり cascade).
- **Step 1.5 mental dry-run skip NG**: Sub-check 2b uniquely depends on it.
- **Auto-fix NG (正しい射程)**: (a) review agent 自身に編集させない、(b) agent の raw suggestion を Step 3.5 philosophy alignment 抜きで適用しない — の 2 点のみ。lens 収束済み disposition の実行まで user 承認に回す license ではない (Step 4)。
- **Step 3.5 user-visible mandatory**: blocks cannot live as internal reasoning — Step 4 references IDs.
- **Skip post-Step-3.5 re-review when root fix changes input shape NG**: root fix で input (plan-memo の §section 構造 / diff の大幅 restructure) が変わったら再 review 必須。D-29 plan-review trial precedent — F3 root fix accepted, plan structure shifted, no re-review → Sub-check 2b data-flow gap still missed (両 skill 適用、diff review でも root fix 適用後の diff 変化を再 scan)。The re-review keeps all five axes and the Step 1.5 dry-run; only its reading scope follows the structural-tier row in Step 4.5.
- **/code-review と相補、重複は避ける**: cover axis 異なる (`/code-review` の汎用観点 vs elidex 専門 axis = design/project-context)。重複指摘は context-aware な本 skill finding 優先。

History → `git log -- .claude/skills/`。Past-incident lessons (philosophy / calibration) は `memory/feedback_*.md` 参照。
