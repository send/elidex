# VM P4 Slice F — the `vm/host/structured_clone.rs` touch-time split (per-PR plan)

**Rev 2.2** (2026-12-12; Rev 2 + the PM's answers to Q1–Q6, PM 1765, + plan-review round 2's fixes, table below). Base `87e08848` (origin/main; merged into this branch at `6deb8935`); every `file:line` is
at that revision unless it names another. The file is unchanged since Rev 1's base `26af482b`
(`git diff --stat 26af482b 87e08848 -- <file>` → empty). Slot `#11-vm-structured-clone-file-split`; row **F** of
`docs/plans/2026-07-vm-p4-slice-plan.md` §5 (`git grep -n '^| \*\*F\*\* |' -- <that file>` → `:962`). A terminal
**prerequisite** row: a pure move has nothing to decompose. Plan, pre-implementation, for the mandatory
`/elidex-plan-review` (round 2).

**Supersedes** Rev 1 (option C, a `structured_clone/{mod,kinds,binding}.rs` directory module, `56066874`) and this
lane's earlier, never-landed plan `e7cd2811:docs/plans/2026-11-vm-p4-slice-f-structured-clone-split.md` (remote
branch `origin/vm-p4-slice-f-plan`; its deletion is a user item the PM raises, L-6). Rev 2 **adopts e7cd2811's layout** (driver decision, §1)
and ports its gates, re-measured at `87e08848`.

**Family placement.** Outside the VM-P4 family (`FAMILY` in `docs/plans/test_vm_p4_family_layout.py`; the
`2026-07-vm-p4-*.md` glob does not match); it links nothing. F's PR **does** edit family files: L-1, L-2 and L-5's `:332` cell (PM 1765 Q6; §6.1), each commit under L-7's checker. R-JS's A1–A6 owe nothing (§6.2).

Paths are relative to `crates/script/elidex-js/src/` unless they start with `crates/` or `docs/`.
`A` = `vm/host/structured_clone.rs`, `B` = `vm/host/structured_clone_binding.rs` (NEW).

## Rev 2 changes (plan-review round 1, all five axes)

| ID | Disposition | Where |
|---|---|---|
| driver decision | layout = e7cd2811: the algorithm keeps `A`, the binding moves to `B`, the one caller is re-pointed, no re-export | §1 |
| R1-A1-IMP | fixed: no landing file is named for new `[Serializable]` kinds; that is the layering derivation's | §1 lens, §7 |
| R1-A1-MIN, R1-A5-IMP2 | fixed: the layering-seam trigger fired at this review; the derivation is separate; orderings stated | §2.3, Q2–Q3 |
| R1-A3-IMP, R1-A3-MIN | fixed: each deferral measured; receivers proposed (two new slots) | §7, Q4–Q5 |
| R1-A3-MIN2 | fixed: Rev 1's cohesion argument removed. Its "File/FileList Unclonable on spec grounds" is contradicted by the File API IDL; recorded as a defect | §1, §7 S2 |
| R1-A4-MIN1 | fixed: Web IDL §3.2.21 steps 1–4 (conversion) and §3.2.21.1 (step 4's iteration), two rows | §3 |
| R1-A4-MIN2 | fixed: rows for Web Cryptography API §13.5 and ECMA-262 §7.4.9 / §7.4.10 / §7.4.11 | §3 |
| R1-A5-IMP1 | measured: A1–A6 all applied at `ff3ec52b` (#661); no residual | §6.2 |
| R1-A5-IMP3 | fixed: Pc's live-path cells and slot-ledger `:326` / `:329` listed as re-point candidates | §6.1 L-2 |
| R1-A5-IMP4 | fixed: supersession recorded; branch retirement listed | header, L-6 |
| R1-A5-MIN | fixed: landing list (Listed, not made) | §6.1 |
| Rev 1 §6 candidates | rechecked: all three dropped (each names `A` and an item that stays in it) | §6.3 |

**Round 2 (Rev 2.2)**: R2-A4-IMP (§7.4.11 precedence is VM-defined, a defect against step 5) and R2-A4-IMP (FileList
is File API §5) fixed in §3 / §7; R2-A4-MINs (Web IDL §3.6 / §3.2.17 rows, §3.2.21 branches, §13.5 VM-defined, no
§2.9 in `A`) fixed in §2.1 / §3 / §7; R2-A3-MINs (S2 Trigger, S1's three missed sites, receivers) fixed in §7;
R2-A5-MINs (L-2 owner, design-invariants `:157`) fixed in §6.1 L-2 / L-2b; R2-A5-IMPs routed as Q7 / Q8 (§8);
R2-A1-MIN: S1's narrowing of `clone_value` to `pub(super)` holds for `A`'s current home and is re-done by the
layering derivation's child if that child moves `A` (S1 does not pre-decide the home); R2-A1-MIN: `B`'s
`sequence<object>` conversion stays hand-rolled rather than on `vm/webidl_sequence.rs` for the reasons slot-ledger
`:326` / `:329` own (dense-Array fast path, early-exit drain); R2-A2-MIN was the review's dry-run note, corrected.

## §1. Scope and the seam

**Scope.** Behaviour-preserving move of the `// Global registration` banner and the WebIDL binding layer from `A`
into the new sibling `B`, plus the wiring edits of §1.1. No logic, comment or test edit.

**At `87e08848`** (`wc -l A` → **1043**; banners by `git grep -n '^// [A-Z]' -- A`):

| Lines | Banner | Items |
|---|---|---|
| `:1`-`:54` | module doc; `#![cfg(feature = "engine")]` `:43`; `use` block (`value` import `:49`-`:52`) | — |
| `:57` / `:81` / `:198` | entry point / recursive worker / classification | `clone_value` `:71` (`pub(crate)`), `clone_recursive` `:84`, `alloc_memoized_wrapper` `:185`, `classify` `:226` |
| `:457` | per-kind clone helpers | `clone_ordinary` `:463` … `clone_crypto_key` `:775` … `clone_data_view` |
| `:872` | error helper | `data_clone_error` `:875`-`:880`; `:881` blank |
| `:883` | Global registration | `impl VmInner` `:886` → `register_structured_clone_global` `:891` (`pub(in crate::vm)`); `native_structured_clone` `:910` (`pub(super)`); `validate_transfer` `:931`; `ensure_empty_transfer_list` `:964`-`:1043` (`pub(super)`) |

Premises, re-run at `87e08848`: `:55`-`:880` names no binding item; the binding half's one algorithm item is
`clone_value` (`:928`); `NativeContext` is used only by the binding half; the one consumer of a binding item by
module path is `vm/host/pending_tasks.rs:661`; `vm/globals.rs:920` calls `register_structured_clone_global` as an
inherent method (path-independent). Consumers by `git grep -n -w <name> -- crates` (control: the same form returns
`vm/globals.rs:920`); `native_structured_clone` → hits in `A` only.

**Decision (driver; settled).** Lens, one line per principle (rank: design principle; no spec step is touched):
- 後方互換性は維持しない (no shim): **e7cd** — Rev 1's `pub(super) use binding::ensure_empty_transfer_list;` kept
  a second path to one item; e7cd edits the one caller.
- Layering not prejudged (`#11-vm-structured-clone-layering-seam`): **e7cd** — whatever home the derivation finds,
  its child moves one file, `A`. Rev 1's per-kind file also pre-announced a home for new kinds (R1-A1-IMP).
- 1000-line touch-time split: **both** — `A` is 879 lines after F; the rule fires again on a later touch of a
  >1000 file, as that touch's prereq, which is not a deferral by F.
- Consumer stability: **e7cd** — `clone_value`'s callers (`pending_tasks.rs:53`, `indexeddb/value.rs:382`),
  `structured_serialize.rs:6`'s intra-doc link `` [`super::structured_clone`] `` and NativeError E1's five
  functions (`clone_recursive`, `classify`, `clone_ordinary`, `clone_error`, `is_error_like_proto`) keep their file.
- WebCrypto PR-0b fit: **both** — `clone_crypto_key` stays whole in `A` (§5).
- Neutral: 至上命題 / ECS-native / Side-store→component, Core/compat, Plugin-first, ScriptSession boundary,
  Concurrency, Security — no runtime path, component or side-store changes.

Row F's "the two halves compile as separate modules" is met literally (`structured_clone`,
`structured_clone_binding`). A directory module is rejected (e7cd2811 §1.2): it renames `A` and loses the
consumer stability above. `_binding` over `_global`: the file also holds the `StructuredSerializeOptions` read and
the `sequence<object>` conversion `postMessage` shares; the suffix-sibling shape follows `abort_statics.rs`.

### §1.1 Edits outside the move (complete)

| File | Edit | Lines |
|---|---|---|
| `A` | `NativeContext` leaves the `value` import; rustfmt joins `:50`-`:51` into one line | −2 / +1 |
| `A` | `:881`-`:1043` removed (moved) | −163 |
| `B` (NEW) | 7 `//!` lines, blank, `#![cfg(feature = "engine")]`, blank, 3 `use`, blank; then base `:882`-`:1043` | +176 |
| `vm/host/mod.rs` | `#[cfg(feature = "engine")]` + `pub(super) mod structured_clone_binding;` after `:334` | +2 |
| `vm/host/pending_tasks.rs:661` | `super::structured_clone::ensure_empty_transfer_list(` → `super::structured_clone_binding::ensure_empty_transfer_list(` | −1 / +1 |

No re-export and **no visibility change**: `clone_value` is `pub(crate)`, `ensure_empty_transfer_list`'s
`pub(super)` reaches `vm::host` where its consumer is, and `native_structured_clone` / `validate_transfer` are used
only inside `B`. `B`'s header has no `§` and none of G-4's pattern words.

**Line map**: `A:1`-`:49` same; `A:50`-`:51` → `A:50`; `A:52`-`:880` → `A:51`-`:879` (−1); `A:881`-`:1043` →
`B:14`-`:176` (−867; `B:14` is the header's trailing blank standing in for `:881`). In `B`:
`register_structured_clone_global` `:24`, `native_structured_clone` `:43`, `validate_transfer` `:64`,
`ensure_empty_transfer_list` `:97`, the dense-Array read (base `:975`) `:108`, the `iter_close` (base `:1030`) `:163`.

### §1.2 Recipe (from the repository root at the base, then `cargo fmt --all -- --check`)

```bash
set -euo pipefail
H=crates/script/elidex-js/src/vm/host; A=$H/structured_clone.rs; B=$H/structured_clone_binding.rs
test "$(wc -l < "$A")" -eq 1043 && test "$(sed -n 883p "$A")" = "// Global registration"
{ cat <<'HDR'
//! `structuredClone` global installation and its WebIDL binding layer
//! (the argument checks, the `options` dictionary read, and the
//! transfer-list conversion that `window.postMessage` shares).
//!
//! The clone algorithm itself is [`super::structured_clone`]; this module
//! only receives `structuredClone`'s arguments and hands `value` to
//! [`super::structured_clone::clone_value`].

#![cfg(feature = "engine")]

use super::super::value::{JsValue, NativeContext, ObjectKind, PropertyKey, VmError};
use super::super::VmInner;
use super::structured_clone::clone_value;

HDR
sed -n '882,1043p' "$A"; } > "$B"
python3 - "$A" "$H/mod.rs" "$H/pending_tasks.rs" <<'PY'
import sys
a, mod, pt = sys.argv[1:4]
lines = open(a, encoding="utf-8").read().split("\n")[:880]
assert lines[49:51] == ["    JsValue, NativeContext, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage,",
                        "    PropertyValue, VmError,"], lines[49:51]
lines[49:51] = ["    JsValue, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage, PropertyValue, VmError,"]
open(a, "w", encoding="utf-8").write("\n".join(lines) + "\n")
m = '#[cfg(feature = "engine")]\npub(super) mod structured_clone;\n'
for p, old, new in [(mod, m, m + '#[cfg(feature = "engine")]\npub(super) mod structured_clone_binding;\n'),
                    (pt, "    super::structured_clone::ensure_empty_transfer_list(\n",
                     "    super::structured_clone_binding::ensure_empty_transfer_list(\n")]:
    s = open(p, encoding="utf-8").read(); assert s.count(old) == 1, p
    open(p, "w", encoding="utf-8").write(s.replace(old, new))
PY
```

The dry-run (§2.2) ran the same edits with one python block per file; this is that recipe condensed.

## §2. Acceptance

`$b` = the base, or the PR's merge-base if main has moved `A` (`git log --oneline 87e08848..origin/main -- <A>`;
if so, re-derive §1.1's lines first). `$h` = the PR head.

### §2.1 Gates

**G-1 line conservation with an exact residue** (row F: hunk- and line-conserving, hunk count in the PR body):

```bash
set -euo pipefail; b=$1; h=$2; t=$(mktemp -d)
git diff --no-color --no-renames -U0 "$b" "$h" -- crates/ > "$t/d"
grep -E '^-' "$t/d" | grep -vE '^--- (a/|/dev/null)' | cut -c2- | LC_ALL=C sort > "$t/rm"
grep -E '^\+' "$t/d" | grep -vE '^\+\+\+ (b/|/dev/null)' | cut -c2- | LC_ALL=C sort > "$t/add"
echo "removed=$(wc -l < "$t/rm") added=$(wc -l < "$t/add") hunks=$(grep -c '^@@' "$t/d")"
echo "moved=$(LC_ALL=C comm -12 "$t/rm" "$t/add" | wc -l)"
echo "--- removed, not re-added:"; LC_ALL=C comm -23 "$t/rm" "$t/add"
echo "--- added, not moved:"; LC_ALL=C comm -13 "$t/rm" "$t/add"; rm -rf "$t"
```

Expected (the dry-run's output): `removed=166 added=180 hunks=5`, `moved=163`. Removed-not-re-added = 3 (the two
old `value`-import lines, the old call-path line). Added-not-moved = 17 (the joined import, the new call path,
`mod.rs`'s 2 lines, `B`'s 14-line header less the blank pairing with base `:881`). Hunks: `mod.rs` 1,
`pending_tasks.rs` 1, `A` 2 (`@@ -50,2 +50 @@`, `@@ -881,163 +879,0 @@`), `B` 1. Any other line is an edit made
while moving.

**G-2 the binding block is the base block** (pins the seam):
`diff <(git show $b:$A | sed -n 881,1043p) <(git show $h:$B | sed -n 14,176p)` → no output.

**G-3 the algorithm half is the base half less the import join**:
`diff <(git show $b:$A | sed -n '1,49p;52,880p') <(git show $h:$A | sed -n '1,49p;51,879p')` → no output;
`wc -l` → 879 (`A`), 176 (`B`).

**G-4 declared green guard** (row F: zero content delta on the §2.7.5-vs-§2.7.7 classification comments), with
`P='§2\.[79]|Serializ|Deserializ'`:
`diff <(git show $b:$A | grep -E "$P" | LC_ALL=C sort) <(git show $h:$A $h:$B | grep -E "$P" | LC_ALL=C sort)` →
no output (39 lines at the base; the 15 `§2.7.x` tags split 14 in `A`, 1 in `B`; `A` holds no `§2.9` tag (`/usr/bin/grep -c '§2\.9'` → 0, control `§2\.7` → 15; HTML has no §2.9) — base `:899`).

**G-5 behaviour**: `cargo clippy -p elidex-js --all-features --all-targets -- -D warnings`;
`RUSTDOCFLAGS='-D warnings' cargo doc -p elidex-js --no-deps --all-features`, with and without
`--document-private-items`; `cargo test -p elidex-js --all-features`; then `mise run ci`.

**Why the anchored gates** (e7cd2811 §2.2, its P-2): a multiset check cannot see where the seam is — e7cd2811's
mutant M2 (the `// Error helper` banner and `data_clone_error` moved into `B` too) conserved every line with equal
counts and the same residue; only G-2/G-3 and moved = 163 reject it. Controls re-run here: G-2 against a block
starting at base `:872` (M2's seam) → exit 1; G-2 with one word inserted into a moved comment (M1) → exit 1.

### §2.2 Dry-run (scratch worktree at `87e08848`, committed there only as `b87fabe6`, not pushed, removed after)

`rustc 1.99.1 (58cf8f9c3 2026-10-13)` (`RUSTUP_TOOLCHAIN` unset; version printed in the same command):
`cargo fmt --all -- --check` → exit 0 (the recipe output is rustfmt-stable); G-1 → the expected output above;
G-2 / G-3 / G-4 → exit 0; clippy (G-5's form) → exit 0; rustdoc `-D warnings` → exit 0 with and without
`--document-private-items` (`B`'s header links resolve); `cargo test -p elidex-js --all-features --lib --
structured_clone post_message` → 111 passed, 0 failed, 6804 filtered out (**filtered**, not the full suite, which is G-5's at implementation).
No test file is touched and `A` has no in-file test module (`git grep -c 'cfg(test)' -- <A>` → exit 1; control
`git grep -l 'cfg(test)' -- crates/script/elidex-js/src/vm/host` lists `cors.rs`), so the test list is unchanged.
If `respond_with_survives_gc_in_listener` times out, re-run it alone first (e7cd2811 §4.1: a load-dependent
wall-clock timeout, not a move effect).

### §2.3 `#11-vm-structured-clone-layering-seam`: this review fires the trigger; the derivation is separate

The slot's Trigger (`docs/plans/2026-07-vm-p4-slot-ledger.md:332`) is "Slice **F**'s mandatory
`/elidex-plan-review` — the first forum with both halves in front of it", and "the occasion fires its
*derivation*, never a PR that would carry the work"; the PM ledger pointer row
(`/Users/kazuaki/.claude/projects/-Users-kazuaki-repos-send-sh-elidex/memory/project_open-defer-slots.md:1362`)
agrees.

- **Disposition**: fired at this plan-review (round 1, 2026-12-12); recorded at the review's close (L-5). F's
  landing does not wait on the derivation.
- **The derivation is its own umbrella artifact.** Its outputs can include re-homing `A`, a warrant at the root
  `CLAUDE.md` § *Layering mandate*, and a rule over the 128-file class the slot measures — layering changes, and
  edge-dense work (≥3 axes, no canonical algorithm) needing its own umbrella and `/elidex-plan-review`. **PM 1765
  Q2**: owner VM P4; its own umbrella memo, after F lands and by 2027-01-30; being a boundary decision, it also takes
  the architect's structure review.
- **Orderings this review sets: none.** No child exists, so none is ordered before NativeError E1
  (`docs/plans/2026-11-vm-native-error-program.md` §1.2 `:180`-`:206`, PM 374) or WebCrypto PR-0b. The review hands
  the derivation the two halves as separate files, the algorithm at its old path.
- **PM 1765 Q3**: **E1 waits for the derivation's ordering output** (PM 374): the derivation may move the
  clone-algorithm half that E1 edits; E1's "adds no algorithm under `vm/host/`" (`docs/plans/2026-11-vm-native-error-e1-errordata.md:174`)
  does not answer that reason. **PR-0b waits only for F's landing** (PM 374's edge names E1 only).

## §3. Spec coverage map

No spec step changes branch; each touch is on one side of the seam, and the one crossing is HTML §2.7.11's call
`clone_value(ctx.vm, value)`. Numbers from `webref heading html 2.7`, `dfn html StructuredSerializeOptions`
(§9.4.4), `heading webidl 3.6` / `3.2.17`, `dfn html "window post message steps"` (§9.3.3), `heading webidl 3.2.21` / `3.2.21.1`,
`body webidl js-sequence` (steps 1–4), `heading webcrypto 13.5`, `aoid ecma262 IteratorStep` / `IteratorStepValue`
/ `IteratorClose`; re-verified by `webref coverage-map`.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §2.7.11 Structured cloning API | method steps 1–3 | StructuredSerializeWithTransfer → StructuredDeserializeWithTransfer → return | `native_structured_clone` → `B` (moved) | ✓ (move only) | yes |
| Web IDL §3.6 Overload resolution algorithm | step 5 (S empty → TypeError) | missing `value` → TypeError (the message text is VM-defined) | `native_structured_clone` → `B` (moved) | ✓ | yes |
| WHATWG HTML §9.4.4 Message ports | `StructuredSerializeOptions` definition | — (the dictionary's members only) | `validate_transfer` → `B` (moved) | ✓ | yes |
| Web IDL §3.2.17 Dictionary types | steps 1, 4.1.2.1 / 4.1.5, 4.1.3.1, 4.1.4 | undefined/null → defaults; Object → `? Get(jsDict, "transfer")`; other → TypeError | `validate_transfer` → `B` (moved) | ✓ | yes |
| WHATWG HTML §2.7.8 StructuredSerializeWithTransfer ( value, transferList ) | 2 | engine restriction: non-empty list → DataCloneError | `ensure_empty_transfer_list` → `B` (moved) | ✓ | yes |
| Web IDL §3.2.21 Sequences — sequence<T> | 1–4 | non-Object → TypeError, except that the moved code accepts `null` as an empty list (base `:970`, `JsValue::Undefined \| JsValue::Null => Ok(())`; §3.2.17 step 4.1.4 converts every member value that is not undefined, so `structuredClone(1, {transfer: null})` and `postMessage`'s `null` transfer should throw) — a defect against step 1, slot S3 (§7); `@@iterator` undefined or not callable (GetMethod) → TypeError; step 4 → §3.2.21.1; the dense-Array read (base `:971`-`:981`) skips step 2's GetMethod — a deviation, slot `#11-webidl-sequence-dense-array-fast-path` | `ensure_empty_transfer_list` → `B` (moved) | ✓ | yes |
| Web IDL §3.2.21.1 Creating a sequence from an iterable | step 4's iteration | step 1 GetIteratorFromMethod: non-Object iterator → TypeError; first `next()`; the `iter_close` on the non-empty branch is Pc's removal site (base `:1030` → `B:163`) | `ensure_empty_transfer_list` → `B` (moved) | ✓ | yes |
| ECMA-262 §7.4.9 IteratorStep ( iteratorRecord ) | abrupt `next()` | propagated without a close (comment cite) | `ensure_empty_transfer_list` → `B` (moved) | ✓ | yes |
| ECMA-262 §7.4.10 IteratorStepValue ( iteratorRecord ) | as §7.4.9 | same | `ensure_empty_transfer_list` → `B` (moved) | ✓ | yes |
| ECMA-262 §7.4.11 IteratorClose ( iteratorRecord, completion ) | VM-defined, not a §7.4.11 step | the VM closes as if the completion were normal, then throws DataCloneError, so a `.return()` throw wins; step 5 ("If completion is a throw completion, return ? completion") would keep the throw — a defect against the spec, and §3.2.21.1 has no IteratorClose step; Pc deletes the call. The moved comment (base `:1024`-`:1029`) carried the same attribution; S1 corrects its text, and Pc deletes it with the call (§7) | `ensure_empty_transfer_list` → `B` (moved) | ✓ | yes |
| WHATWG HTML §9.3.3 Posting messages | transfer argument | same conversion via the shared helper | `vm/host/pending_tasks.rs:661` (call path only) | ✓ | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | cited steps | per-kind arms | `clone_recursive`, `classify`, per-kind helpers — stay in `A` (−1) | ✓ | yes |
| WHATWG HTML §2.7.5 StructuredSerialize ( value ) | fused entry | — | `clone_value` — stays in `A` | ✓ | yes |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | fused output side | per-kind arms | per-kind helpers — stay in `A` | ✓ | yes |
| Web Cryptography API §13.5 Serialization and deserialization steps | serialize + deserialize | the steps have no failure branch; missing side-store entry → DataCloneError is VM-defined | `clone_crypto_key` — stays in `A` (§5) | ✓ | yes |

**Breadth**: K=4 (html, webidl, ecma262, webcrypto), M=15; the tool says SPLIT-RECOMMENDED (K≥4). It does not
apply: no step is touched (every row is a moved or unmoved site, byte-identical by G-2/G-3), and a one-file move
cannot be split further. User-input exposure: unchanged.

## §4. Sizes and the 1000-line verdict

After F: `A` 879, `B` 176, `vm/host/mod.rs` 379 (377 + 2), `vm/host/pending_tasks.rs` 727 — all < 1000. Where an
~879-line WHATWG algorithm belongs is layering, not size (§2.3).

## §5. Fit for WebCrypto PR-0b

PR-0b (X35 in `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/architect/dependency-order.md`, whose v36 adds
the edge **F → PR-0b**; umbrella `docs/plans/2026-12-webcrypto-in-parallel-umbrella.md`) moves `CryptoKey` state
from unbind-clear to the document lifetime. Its touch here is inside `clone_crypto_key` (base `:758`-`:789`, after F
`A:757`-`:788`): the docstring's unbind clause (base `:772`-`:774`) and possibly the read
`vm.crypto_key_states.get(&src).cloned()` (base `:783`, after F `A:782`). F does not move that function, so PR-0b
edits one file at its old path; the `CryptoKey` arms of `classify` and `clone_recursive` only dispatch.

## §6. Landing obligations and doc cites

### §6.1 Landing obligations — L-1, L-2, L-2b, L-5's `:332` cell and L-8 are **made in F's PR** (repo files, PM 1765 Q6 / Q8); the rest is **Listed, not made** (the PM applies)

- **L-1. Row F** (slice plan `:962`), old → new: "`register_structured_clone_global` `:922`" → "`:925` at
  `658cc302`" (`:922` is a docstring line: `git show 658cc302:<A> | sed -n 922p`; e7cd2811 P-1); "so a reflow, a
  comment rewrite or a seam drawn elsewhere fails it" → "so a reflow or a comment rewrite fails it, and the anchored
  block identities and the exact moved count reject a seam drawn elsewhere (Slice F plan G-2/G-3)"; "`wc -l` →
  **1077** at `658cc302` and unchanged today" → "… at `658cc302`, **1043** at `87e08848`; after F 879 / 176"; and
  the post-split paths `vm/host/structured_clone.rs` (algorithm) / `vm/host/structured_clone_binding.rs`
  (binding), citing this memo by backticked path.
- **L-2. Re-points of live paths F would make vacuous** (made in F's PR, PM 1765 Q6; family files, L-7):
  - Row **Pc** (`:938`) `Primary module(s)`: "`vm/host/structured_clone.rs`" → "`vm/host/structured_clone.rs`,
    `vm/host/structured_clone_binding.rs`" (Pc retags comments in both and removes the `iter_close` in `B`).
  - Row Pc's removal list: after "or `vm/host/structured_clone.rs:1064`, each of which `git grep -n 'iter_close'
    658cc302 -- <that file>` returns today" append "(after Slice F the site is `vm/host/structured_clone_binding.rs`
    `ensure_empty_transfer_list`, and the green check greps that file)". Without it Pc's zero-hit check on
    `structured_clone.rs` passes vacuously after F.
  - Slot ledger `:326` (`#11-webidl-sequence-dense-array-fast-path`) "Sites at HEAD: … `vm/host/structured_clone.rs:1009`"
    → "… `vm/host/structured_clone_binding.rs` (`ensure_empty_transfer_list`'s dense-Array read)"; its
    `658cc302` red-probe list is pinned and stays.
  - Slot ledger `:329` (`#11-vm-webidl-sequence-early-exit-drain`), both "`vm/host/structured_clone.rs:1064`" →
    "`vm/host/structured_clone_binding.rs` (`ensure_empty_transfer_list`'s `iter_close`)" (unpinned; already
    drifted to `:1030` independent of F).
- **L-2b. Design invariants** (`docs/plans/2026-07-vm-p4-design-invariants.md:156`-`:163`, made in F's PR): the
  paragraph instructs Pa's and Pc's memos and places the `iter_close` (`:1062` / `:1064` at `658cc302`) "inside
  `ensure_empty_transfer_list`" under the `vm/host/structured_clone.rs` path; append "(after Slice F:
  `vm/host/structured_clone_binding.rs`)" beside that function name (R2-A5-MIN; the path is on `:157`, the name on
  `:163`, so §6.3's single-line search missed it).
- **L-3. Ledgers at landing.** Close `#11-vm-structured-clone-file-split` (PM ledger pointer row `:1361`; the repo
  slot ledger has **no row** for it — `:156` / `:180`-`:181` record it as new and unregistered, and row F `:962`
  still carries the bold **new** marker; who records registration + closure + row F landed there, and in which PR,
  is answered (§8 Q7): S1's PR, not F's — S1 item (e)); row F landed (squash sha); edges **F → E1** (PM 374) and **F → PR-0b** (dependency-order v36)
  satisfied on F's side (E1 also waits for the derivation's ordering, §2.3).
- **L-4. E1.** No E1 memo edit: E1 cites by function "(after Slice F)"; its five functions and `clone_value` stay
  in `A` byte-identical (G-3).
- **L-5. Layering trigger** (at this review's close): slot ledger `:332` Trigger cell and PM ledger `:1362` marked
  *fired at Slice F's plan-review (2026-12-12)*; the derivation opened per Q2. The `:332` cell is a repo family
  file, so F's PR makes it (the PM cannot apply repo files); the PM ledger `:1362` is the PM's.
- **L-6. Retire `origin/vm-p4-slice-f-plan`** (`e7cd2811`, never landed). A user item (PM 1765 Q1): done 2026-12-12 —
  the user deleted the remote branch, the driver the local one; nothing is owed at landing.
- **L-7.** Each commit that edits a family memo (L-1, L-2, L-2b, L-5's `:332`) runs
  `python3 .claude/tools/plan-memo-umbrella-check.py docs/plans/2026-07-vm-p4-es-language-completeness.md` (exit 0)
  and cites this memo by backticked path, never by a relative link.
- **L-8. E1's order** (made in F's PR, PM 1765 Q8): rewrite the order clause in
  `docs/plans/2026-11-vm-native-error-program.md:188`-`:189` ("E1 comes after F's plan-review and after any
  `#11-vm-structured-clone-layering-seam` child that review orders before F's consumers") and in
  `docs/plans/2026-11-vm-native-error-e1-errordata.md:40`-`:41` ("after F's plan-review and any layering-seam child
  that review orders first") to "after the layering-seam derivation's ordering output (PM 1765 Q3)". Neither file is
  in the VM-P4 family glob, so L-7 does not apply; the PM ledger `:1361` is the PMO's.

### §6.2 R-JS's repo-ledger landing edits A1–A6 (PM request): all applied, no residual

The items (old → new text) are §A of `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/pending-at-landing/r-js-plan.md`,
which the R-JS memo's §9 "Listed, not made" names (`docs/plans/2026-11-vm-native-construct-r-js.md:891`-`:897`).
Each was checked on `docs/plans/2026-07-vm-p4-slot-ledger.md` with `/usr/bin/grep -c -F`: at `87e08848` new text
→ 1 and old text → 0; across `ff3ec52b^` → `ff3ec52b` the new text goes 0 → 1 (#661, PM 907).

| Item | Row (line at `87e08848`) | Evidence (new-text fragment) | Result |
|---|---|---|---|
| A1.1–A1.8 | `#11-vm-derived-constructor-this-binding` `:293` | e.g. "The status on the function's this-environment record is"; "[C11] steps 2-6.a, 6.c and 9-17"; "`construct_synchronous`'s callers one construct entry" (all 8: new 1, old 0) | applied at `ff3ec52b` |
| A2 | `#11-vm-declarative-environment-and-capture-representation` `:312` | "this representation's first record kind" | applied |
| A3 | `#11-vm-arrow-lexical-new-target` `:286` | "this-environment record N adds" | applied |
| A4 | `#11-vm-arrow-lexical-super` `:287` | "this-environment record S adds its fields to" | applied |
| A5 | `#11-vm-construct-isconstructor-check` `:333` | "R-JS-3 deletes it, its callers call" | applied |
| A6 | `#11-step9-class-extras` `:321` | "R-JS-3 places the two", after "are stated above this table." | applied |

F's PR therefore carries no R-JS ledger delta (its family-file edits are §6.1's L-1 / L-2 / L-2b / L-5, not R-JS's). Not owed now: that list's §C (R-JS-2's G4-2;
R-JS-3's retirement and C2 re-points), which lands with those children.

### §6.3 Census of `structured_clone.rs` cites, and Rev 1's candidates

`git grep -c 'structured_clone\.rs' -- docs .claude ':!<this memo>'` → 72 lines in 25 files (`.claude` 0). `A`
keeps its path, so a cite turns false only where it places a **binding** item or line in `A` without a pin.
`git grep -n -E 'structured_clone\.rs[`]*:(8[89][0-9]|9[0-9]{2}|1[0-9]{3})' -- docs` plus a search for the four
binding names beside the path find L-2's sites unpinned; the rest are pinned (`2026-07-vm-p4-slice-1a-1b-call-spread-detail.md`
`:105` `:117` `:120` `:160` at `658cc302`; stack-safety `-p0.md:559`, `-p0a2b.md:163` at their bases) or say their
PR re-derives after F (`2026-11-vm-stack-safety-guard-pr1.md` §5.5). Rev 1's three candidates are dropped: the
WebCrypto umbrella `:238` (`structured_clone.rs:772`'s `.cloned()`, true at its stated base
`61a8f960`: `git show 61a8f960:<A> | sed -n 772p`), and R-JS `:908` (`classify`) name `A` and an item that stays in it. The third, design-invariants `:157`, was
re-checked in round 2: its paragraph runs to `:163` and places `ensure_empty_transfer_list` (a binding item), so it
moved to §6.1 L-2b.

## §7. Out of scope, and receivers for what the moved code defers

F edits no comment (G-2/G-3), so each pre-existing claim goes to a receiver (CLAUDE.md TODO 先送り禁止):

- **Where new `[Serializable]` kinds land** (`#11-wasm-module-serializable`, R-JS `:906`-`:909`, names no file):
  the layering derivation's (R1-A1-IMP). F names no landing file.
- **Pc's retag** of the §2.7.x comments in `A` / `B`: row Pc (`:938`); G-4 holds them fixed.
- **S1 (registered, PM 1765 Q4)** `#11-vm-structured-clone-retained-claims` — **Defect** (comments that misstate
  the tree). Owner VM P4; Re-eval-date 2027-01-31; Trigger: F's landing (item a is created by F). Measured items:
  (a) `A:1`-`:3` describe `structuredClone(value, options?)`, which after F lives in `B`;
  (b) the module doc's "Deferred types" (`:32`-`:41`): "Date … VM not yet implemented" and "TypedArray / DataView
  — PR5-typed-array" are false (`classify` `:233`, `:367`-`:368`); Map / Set are unimplemented
  (`git grep -n '"Map"\|"Set"' -- crates/script/elidex-js/src` → 0; control `"Promise"` → `vm/globals_async.rs:41`),
  receiver `#11-vm-map-set-collections` (PM ledger `:328`);
  (c) retired-numbering pointers with no slot — "§Deferred #10–#15", "PR5d", "Phase 3" (`:9`, `:34`-`:41`, base
  `:903` `:922` `:956` `:1027`) and "defer to a future PR if cross-Worker File transfer surfaces" (`:390`-`:391`),
  each re-pointed to a live slot (Map / Set above; File / FileList S2; OffscreenCanvas
  `#11-offscreen-canvas-worker-transfer`, PM ledger `:1188`; cross-realm / worker clone "§Deferred #15 / PR5d"
  (`:5`-`:9`) → candidate `#11-history-state-structured-serialize-fidelity`, PM ledger `:149` / `:1110`, which absorbed
  `#11-worker-structured-serialize`) or, for ImageData / ImageBitmap "#13" (`:37`) and MessagePort transfer "#14"
  (`:38`-`:41`), to a slot S1's PR registers only after a ledger check finds none; also measured: "(Phase 2 does not
  support transferables)" (`:1003`-`:1004`), the user-visible "Transferable objects are not yet supported." (~`:1035`),
  "when the GC safety token refactor lands (see `project_gc_safety_token.md`)" (`:28`-`:30`, a memory file, not a
  slot). The IteratorClose comment (`:1024`-`:1029`, §3): S1 corrects its text to VM-defined; Pc deletes it with the
  `iter_close` it describes (row Pc's removal; L-2);
  (d) two visibilities wider than their consumers: `clone_value` `pub(crate)`, all of whose consumers are under
  `vm::host` (`pending_tasks.rs:53` / `:581`, `indexeddb/value.rs:382`, `B`), so `pub(super)` suffices; and
  `native_structured_clone` `pub(super)`, used only in its own file (`git grep -n -w` above). Not a defect against
  the spec; held in S1 so that the narrowing has an owner;
  (e) F's ledger close (Q7): S1's PR records F's registration and closure in the slot ledger, drops row F's
  **new** marker (`:962`) and records F's squash sha. Fixed by its own small PR right after F (PM 1765 Q4); not
  bundled with Pc, and F stays a pure move.
- **S2 (registered, PM 1765 Q5)** `#11-file-filelist-serializable` — **Defect** (against the spec): File API §4
  `File` and §5 `FileList` are `[Serializable]` (each section's serialization steps) (`webref idl FileAPI File` / `FileList` →
  `[Exposed=(Window,Worker), Serializable]`), but `classify` maps `ObjectKind::File` / `FileList` to `Unclonable`
  (`:392`-`:393`) under a comment (`:387`-`:391`) saying they "do not implement structured clone per spec", so
  `structuredClone(file)` throws `DataCloneError`. Owner VM P4 (as `#11-wasm-module-serializable`); Re-eval-date
  2027-01-31; Trigger: the layering derivation's output naming the clone algorithm's home (§2.3); landing file per the layering derivation. Ledger audit: `/usr/bin/grep -n -i 'filelist\|serializ'`
  on the PM ledger finds no such slot (controls: `#11-file-api` closed `:963`; `#11-filelist-indexed-exotic` `:835`).

- **S3 (registered, Q9)** `#11-webidl-sequence-null-transfer` — **Defect** (against the spec): Web IDL §3.2.21
  step 1 throws a TypeError for every non-Object, `null` included, and §3.2.17 step 4.1.4 hands a `null` member to
  it; `ensure_empty_transfer_list` (base `:970`) returns `Ok(())` for `null`, so `structuredClone(1, {transfer: null})`
  returns 1 and `postMessage`'s `null` transfer (via `pending_tasks.rs:661`) is accepted. Not Pc's (Pc removes the
  `IteratorClose`, not a conversion branch) and not S1's (S1 is comments and visibility). Owner VM P4; Re-eval-date 2027-01-15 (PM 1818); Trigger: F's
  landing (the site is then `B`); a red test on both entry points comes first. Registered by the PM (Q9).

## §8. PM answers (PM 1765, 2026-12-12), and round-2 questions

Round 2 (R2-A5-IMP), **answered as proposed** (PM 1765 補正, 2026-12-12):

- **Q7.** The repo-side close of `#11-vm-structured-clone-file-split` (L-3) needs a vehicle: the slot has no repo
  ledger row and row F keeps the **new** marker, and "row F landed (squash sha)" needs a sha only known after the
  merge. Proposal: S1's PR (the small PR right after F, Q4) records F's registration-and-closure in the slot ledger,
  drops row F's **new** marker and records the squash sha; F's PR itself does not. **Answer**: as proposed.
- **Q8.** E1's order is stated three times in a form that, with this review ordering no child, lets E1 start after
  F's plan-review — contrary to Q3: `docs/plans/2026-11-vm-native-error-program.md:188`-`:189`,
  `docs/plans/2026-11-vm-native-error-e1-errordata.md:40`-`:41`, and the PM ledger `:1361`. Proposal: F's PR rewrites the two
  repo texts to "after the layering-seam derivation's ordering output (PM 1765 Q3)"; the PM ledger line is the PM's.
  **Answer**: as proposed — F's PR rewrites the two repo texts; the PMO fixes the PM ledger `:1361`.

Step 4.5 (round 2 fix-delta re-check, 2026-12-13), **answered as proposed**:

- **Q9.** Register S3 (§7) for the `null` transfer acceptance (name proposed `#11-webidl-sequence-null-transfer`)?
  F stays a pure move either way. **Answer**: registered as proposed; not a facet of
  `#11-webidl-sequence-dense-array-fast-path` (a different entry: the type check, not the iterator steps).

Answered (PM 1765):


- **Q1.** Supersession of Rev 1 / e7cd2811 accepted; deleting `origin/vm-p4-slice-f-plan` is a user item (L-6).
- **Q2.** Derivation: VM P4, its own umbrella memo after F lands, by 2027-01-30, plus the architect's structure review (§2.3).
- **Q3.** E1 waits for the derivation's ordering; PR-0b waits only for F's landing (§2.3).
- **Q4.** S1 registered; its own small PR right after F, not with Pc (§7).
- **Q5.** S2 registered (§7).
- **Q6.** L-1 / L-2 go in F's PR, with the umbrella checker run (exit 0) (§6.1, L-7).
