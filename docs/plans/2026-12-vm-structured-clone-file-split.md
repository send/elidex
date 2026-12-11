# VM P4 Slice F — the `vm/host/structured_clone.rs` touch-time split (per-PR plan)

**Rev 1** (2026-12-12). Base `26af482b` (origin/main). Slot `#11-vm-structured-clone-file-split`; row **F**
of `docs/plans/2026-07-vm-p4-slice-plan.md` §5 (`git grep -n '^| \*\*F\*\* |' -- docs/plans/2026-07-vm-p4-slice-plan.md`
→ `:962`). Kind: terminal **prerequisite** row (§5's prerequisite rule: one PR, acceptance bounded to what the
move buys at its own landing). Status: plan, pre-implementation, for `/elidex-plan-review` (mandatory, row F).
Code is not written; the layout below was dry-run in a scratch worktree at `26af482b` and is not committed.

**Family placement.** This memo is **outside** the VM-P4 family: the family is the nine memos pinned in
`FAMILY` of `docs/plans/test_vm_p4_family_layout.py`, matched by the `docs/plans/2026-07-vm-p4-*.md` glob in
CLAUDE.md, and this file matches neither. It links nothing; every family memo is named by a backticked path
(no edge), so the family population and `plan-memo-umbrella-check.py` are unchanged (no family file edited).

Settled inputs (cited, not re-decided): **PM 1415 / PM 1742** — F is the one split of this file; CI/tools'
prereq A (`e2bc7008`, never landed) is withdrawn and is one candidate input for F's seam. **PM (12-12)** —
WebCrypto PR-0b later touches `clone_crypto_key` and must land in one post-split file (§5). The NativeError
program's E1-pre **is** F (`docs/plans/2026-11-vm-native-error-program.md` §1.2); E1 cites by function,
"(after Slice F)".

Throughout, `F=crates/script/elidex-js/src/vm/host/structured_clone.rs` and `H=vm/host/structured_clone`
(the post-split directory; the three files under it are (NEW)).

## §1. Scope and the seam decision

**Scope.** Behaviour-preserving move of one file into a directory module. No logic, comment or test edit;
no file outside `$F` changes (the one external consumer path is kept by a re-export, §4).

**Measurements at `26af482b`** (`wc -l $F` → **1043**; row F's figures are from `658cc302` at **1077**):
`grep -n '^// [A-Z]' $F` → the file's own banners: `:57` Public entry point, `:81` Recursive worker,
`:198` Classification, `:457` Per-kind clone helpers, `:872` Error helper, `:883` Global registration (each
banner is a 3-line block starting one line earlier). In-file test module: none
(`git grep -c 'cfg(test)' -- $F` → no output, exit 1; control `git grep -l 'cfg(test)' -- crates/script/elidex-js/src/vm/host`
lists `cors.rs`).

| Candidate seam | Cut at `26af482b` | Resulting sizes |
|---|---|---|
| **R** — row F: clone algorithm vs `// Global registration` + WebIDL binding | `:882` (row's `:916` at `658cc302`) | algorithm `:1`-`:881` = **881**; binding `:882`-`:1043` = **162** |
| **A** — prereq A (`e2bc7008`, parent `5c63b69f` where `$F` was 1032): per-kind helpers out | `:456`-`:869` | measured at `e2bc7008`: `mod.rs` 617 / `kinds.rs` 442; at `26af482b` the moved block is 414 lines, leaving ~630 incl. binding |
| **C** — both seams: directory module of three | `:456`-`:869` and `:882`-`:1043` | dry-run (§2): `mod.rs` **467**, `kinds.rs` **433**, `binding.rs` **166** |

Prereq A also measured three defects against row F's acceptance (`git show e2bc7008:$H/kinds.rs`): a new
4-line `//!` header in `kinds.rs` (a content line, not a move); the two `PropertyStorage::shaped(...)` lines
re-pathed by depth and reflowed 1 → 3 lines; and the bare `` [`alloc_memoized_wrapper`] `` doc link kept in
`kinds.rs`, which the dry-run shows fails rustdoc (§3.1 (d)).

**Decision: C.** Lens, one line per CLAUDE.md principle (rank: design principle; no spec step is touched):
- 至上命題 / ECS-native first / Side-store→component: neutral — no component, side-store or query changes.
- Core/compat, Plugin-first, ScriptSession boundary, Concurrency, Security: neutral — no runtime path changes.
- Ideal over pragmatic: **C** — R alone leaves an 881-line algorithm half one feature away from a second split.
- 設計優先 / One issue, one way: **C** — PM 1742 makes F *the* split; R or A alone each leaves the other banner
  seam for a later touch-time split of the same unit, a second decision surface.
- 1000-line touch-time split (cohesion, not count): **C** — both cuts are real cohesion seams the file already
  marks: binding (HTML §2.7.11 API + WebIDL transfer-list conversion, shared with `postMessage`) vs algorithm;
  and, inside the algorithm, the dispatch (memo, recursion, `classify`) vs the flat per-kind family, where every
  new `[Serializable]` kind lands (`#11-wasm-module-serializable`, deferred Date/Map/Set/File/ImageData in the
  module doc). A alone is rejected: it leaves the binding fused with the algorithm, the separation row F exists for.
- TODO 先送り禁止 / Phase design: **C** — no second split deferred.
- 後方互換性は維持しない: neutral — the re-export in §4 is the module's single path, not a legacy shim.
- Layering mandate: not F's (§7); C neither moves the algorithm nor endorses `vm/host/` as its home.

Every line selects C or is neutral, so this is decided, not asked. **Reading of row F's acceptance**: the
"two halves" are the binding half (`binding.rs`) and the algorithm half (`mod.rs` + `kinds.rs`); each compiles
as a separate module. That the algorithm half is itself two modules is the PM's to record against row F (Q1, §8).

## §2. Module layout (dry-run at `26af482b`)

`git mv $F $H/mod.rs`, then move the two blocks out verbatim. Sizes from `wc -l` on the dry-run.

| File | Holds (base lines) | Items | Lines |
|---|---|---|---|
| `$H/mod.rs` (NEW, by rename) | `:1`-`:455` + `:871`-`:880` | module doc, `#![cfg(feature = "engine")]`, `clone_value`, `clone_recursive`, `alloc_memoized_wrapper`, `CloneKind`, `classify`, `data_clone_error`; `mod binding; mod kinds;` | 467 |
| `$H/kinds.rs` (NEW) | `:456`-`:869` | `clone_ordinary`, `clone_array`, `clone_regexp`, `clone_error`, `is_error_like_proto`, `alloc_wrapper`, `clone_array_buffer`, `clone_blob`, `clone_crypto_key`, `clone_typed_array`, `clone_data_view` | 433 (414 moved + 11 header + 8 reflow) |
| `$H/binding.rs` (NEW) | `:882`-`:1043` | `impl VmInner { register_structured_clone_global }`, `native_structured_clone`, `validate_transfer`, `ensure_empty_transfer_list` | 166 (162 moved + 4 header) |

The two separator blanks `:870` and `:881` are dropped (the moved blocks start with their own banners).
`data_clone_error` stays in `mod.rs` because both `clone_recursive` and `kinds.rs` call it; `binding.rs`
does not. The `#![cfg(feature = "engine")]` inner attribute stays on `mod.rs` only — it gates the children.
Tests do not move: they live in `vm/tests/tests_structured_clone.rs` (595 lines) and 11 other files under
`vm/tests/` that call `structuredClone` from JS (`git grep -l 'structuredClone' -- crates/script/elidex-js/src/vm/tests | wc -l`
→ 12); no test names a Rust path into the module (`grep -n 'structured_clone::\|host::structured_clone' …/tests_structured_clone.rs` →
`:2` and `:190`, both prose).

Exact header text (every line here is in §3.1's class (a)):

```rust
// mod.rs — replaces base :46 and :48-:54 (HashMap and `use super::super::VmInner;` lines are kept)
use super::super::value::{JsValue, ObjectId, ObjectKind, VmError};

mod binding;
mod kinds;
pub(super) use binding::ensure_empty_transfer_list;
use kinds::{
    alloc_wrapper, clone_array, clone_array_buffer, clone_blob, clone_crypto_key, clone_data_view,
    clone_error, clone_ordinary, clone_regexp, clone_typed_array, is_error_like_proto,
};
// kinds.rs — prepended (11 lines incl. trailing blank)
use std::collections::HashMap;
use std::sync::Arc;

use super::super::super::shape::{self, PropertyAttrs};
use super::super::super::value::{
    JsValue, Object, ObjectId, ObjectKind, PropertyKey, PropertyStorage, PropertyValue, VmError,
};
use super::super::super::VmInner;
use super::super::blob::BlobData;
use super::{clone_recursive, data_clone_error};
// binding.rs — prepended (4 lines incl. trailing blank)
use super::super::super::value::{JsValue, NativeContext, ObjectKind, PropertyKey, VmError};
use super::super::super::VmInner;
use super::clone_value;
```

## §3. Acceptance

Row F's, restated for this layout: (1) behaviour-preserving; (2) the existing suite passes unchanged
(`cargo test -p elidex-js --all-features`, then `mise run ci`); (3) the halves compile as separate modules;
(4) the diff is hunk- and line-conserving; (5) declared green guard — zero content delta on the
§2.7.5-vs-§2.7.7 classification comments (Pc's retag owns them). Plus, from the dry-run: (6)
`cargo clippy -p elidex-js --all-features --all-targets -- -D warnings` and
`RUSTDOCFLAGS='-D warnings' cargo doc -p elidex-js --no-deps --document-private-items --all-features` pass
(the CI feature-profile job runs the latter form, `.github/workflows/ci.yml` comment above that job).

### §3.1 Allowed non-move lines (exhaustive)

Every other line of `mod.rs` + `kinds.rs` + `binding.rs` is byte-identical to a base line. Counts are
multiset differences, base minus post ("gone") and post minus base ("came"):

- **(a) imports** — `use` / `pub(super) use` / `mod` lines, their continuation lines and `};`, and the header
  blanks, exactly §2's block. gone **5**, came **20**.
- **(b) visibility** — the signature line of 13 named functions: the 11 `kinds.rs` functions `fn` →
  `pub(super) fn` (base `:463 :510 :572 :630 :689 :696 :712 :744 :775 :801 :840`); `ensure_empty_transfer_list`
  `pub(super)` → `pub(in crate::vm::host)` (`:964`); `native_structured_clone` `pub(super)` → private (`:910`).
  gone **13**, came **13**. Plus rustfmt's **reflow** of two of them, `alloc_wrapper` (`:696`) and `clone_blob`
  (`:744`), whose one-line signatures pass 100 columns with the prefix and become 5 lines each with the
  parameter list unchanged: came **8**.
- **(c) paths** — 8 body lines in `kinds.rs`, one module level deeper: 6 where a relative path gains one
  `super::` (`:579` `dispatch_helpers`, `:720 :733 :734` `array_buffer`, `:753` `blob`, `:822`
  `typed_array_methods`), and 2 (`:830`, `:863`) where `super::super::value::PropertyStorage::shaped(super::super::shape::ROOT_SHAPE)`
  becomes `PropertyStorage::shaped(shape::ROOT_SHAPE)` — the names `kinds.rs` imports, the form its 6 other
  `shaped(` lines already use; depth+1 would pass 100 columns and reflow. gone **8**, came **8**.
- **(d) one rustdoc path** — `:709` `` [`alloc_memoized_wrapper`] `` → `` [`super::alloc_memoized_wrapper`] `` (NEW).
  Measured: without it the rustdoc command in (6) fails, "unresolved link to `alloc_memoized_wrapper`"
  (control run on the dry-run; with the edit, exit 0). gone **1**, came **1**.

Totals: gone 27, came 50; 1043 − 27 + 50 = 1066 = 467 + 433 + 166. No line containing `§2.7` is in any class.

**Moved-out = moved-in.** Base `:456`-`:869` (414) and `:882`-`:1043` (162) = **576** lines out; the bodies
of `kinds.rs` and `binding.rs` hold **576** line images (a reflowed signature is one image), of which 554 are
byte-identical and 22 are in (b)-(d). **Hunks**: `git diff -M40% -U0 <base> <head>` → **7** (`mod.rs` 5:
`-46`, `-48,5`, `-54`, `-456,415`, `-881,163`; one per new file). Rename detection needs `-M40%`: `mod.rs`
keeps 49 % of the base (default `-M` = 50 % reports delete + add). The PR body records the hunk count and the
output below.

### §3.2 The check (run on the PR head, from the repo root)

```sh
python3 - 26af482b <<'PY'
import collections, re, subprocess, sys
base, P = sys.argv[1], "crates/script/elidex-js/src/vm/host/structured_clone"
old = subprocess.run(["git", "show", f"{base}:{P}.rs"], capture_output=True, text=True, check=True).stdout.splitlines()
new = [l for f in ("mod.rs", "kinds.rs", "binding.rs") for l in open(f"{P}/{f}").read().splitlines()]
co, cn = collections.Counter(old), collections.Counter(new)
SIG = r"^(pub(\(in [\w:]+\)|\(super\)) )?fn (clone_\w+|alloc_wrapper|is_error_like_proto|ensure_empty_transfer_list|native_structured_clone)\("
CLASSES = [("doc", r"^/// \[`(super::)?alloc_memoized_wrapper`\]"), ("vis", SIG),
           ("reflow", r"^    (vm|src|kind|proto|memo): .+,$|^\) -> ObjectId \{$"),
           ("path", r"^(?!use ).*(super::|PropertyStorage::shaped\()"),
           ("use", r"^((pub\(super\) )?use |mod \w+;$|\};$|$|    \w+(, \w+)*,?$)")]
def tally(c):
    t = collections.Counter()
    for line in c.elements():
        k = next((k for k, rx in CLASSES if re.search(rx, line)), "UNCLASSIFIED")
        t[k] += 1
        if k == "UNCLASSIFIED": print("  unclassified:", repr(line))
    return dict(t)
g, c = tally(co - cn), tally(cn - co)
print("old", len(old), "new", len(new), "gone", g, "came", c)
ok = g == {"use": 5, "vis": 13, "path": 8, "doc": 1} and c == {"use": 20, "vis": 13, "reflow": 8, "path": 8, "doc": 1}
guard = collections.Counter(l for l in old if "§2.7" in l) == collections.Counter(l for l in new if "§2.7" in l)
print("classes", "PASS" if ok else "FAIL", "| §2.7 guard", "PASS" if guard else "FAIL")
sys.exit(0 if ok and guard else 1)
PY
git diff -M40% -U0 26af482b HEAD -- crates/script/elidex-js/src/vm/host | grep -c '^@@'   # expect 7
```

Dry-run result: `classes PASS | §2.7 guard PASS` (15 `§2.7` lines on each side), exit 0. Control: changing
one moved comment (`Deep-copy a Blob.` → `!`) prints two `unclassified` lines and exits 1. The class regexes
are a backstop, not a proof — a line edited *within* a class keeps the counts — so the reviewer also reads
the 27/50 lines (`git diff -M40% -U0`), which is short enough to read whole.

### §3.3 Spec coverage map

No spec step is touched; every row is moved verbatim (`webref heading html 2.7`, `webref heading webidl 3.2.21`).

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §2.7.4 StructuredSerializeInternal | all cited steps | per-kind arms | `classify`, `clone_recursive` (mod.rs); per-kind helpers (kinds.rs) — moved, unedited | ✓ (move only) | yes (clone input) |
| WHATWG HTML §2.7.5 StructuredSerialize | fused entry | — | `clone_value` (mod.rs) — unedited | ✓ | yes |
| WHATWG HTML §2.7.7 StructuredDeserialize | fused output side | per-kind arms | kinds.rs — moved, unedited | ✓ | yes |
| WHATWG HTML §2.7.11 Structured cloning API | binding | missing arg / `transfer` | `native_structured_clone`, `validate_transfer` (binding.rs) — moved | ✓ | yes |
| Web IDL §3.2.21.1 Creating a sequence from an iterable | transfer-list conversion | dense Array / iterable | `ensure_empty_transfer_list` (binding.rs) — moved; also reached from `postMessage` | ✓ | yes |

**Breadth**: K=2 (html, webidl), M=5 → single PR. User-input exposure: unchanged (no line of logic edited).

## §4. Visibility and external consumers

Consumers by `git grep -n -w <name> -- crates`, base `26af482b`, excluding `$F` (control: the same form
returns `vm/globals.rs:920` for `register_structured_clone_global`). Rule: no wider than the consumers need.

| Item (post-split home) | Base | After | Consumers outside its file |
|---|---|---|---|
| `clone_value` (`mod.rs`) | `pub(crate)` | unchanged | `vm/host/pending_tasks.rs:53` (`use`), `:581`; `vm/host/indexeddb/value.rs:382`; `binding.rs` (base `:928`) |
| `ensure_empty_transfer_list` (`binding.rs`) | `pub(super)` | `pub(in crate::vm::host)` + `pub(super) use binding::ensure_empty_transfer_list;` in `mod.rs` | `vm/host/pending_tasks.rs:661` via `super::structured_clone::ensure_empty_transfer_list` — path unchanged |
| `native_structured_clone` (`binding.rs`) | `pub(super)` | private | none (0 hits); its one use is `register_structured_clone_global` in the same file |
| `register_structured_clone_global` (`binding.rs`, inherent `impl VmInner`) | `pub(in crate::vm)` | unchanged | `vm/globals.rs:920` |
| `validate_transfer` (`binding.rs`) | private | unchanged | none — `vm/host/pending_tasks.rs:506`/`:660` is that file's own private `validate_transfer`, not this one |
| the 11 per-kind helpers (`kinds.rs`) | private | `pub(super)` | `mod.rs` only (`clone_recursive`, `alloc_memoized_wrapper`); the only outside hit, `alloc_wrapper` at `vm/tests/tests_structured_clone.rs:189`, is a comment |
| `clone_recursive`, `data_clone_error`, `alloc_memoized_wrapper`, `CloneKind`, `classify` (`mod.rs`) | private | unchanged | none outside; `kinds.rs` reaches the first two by `use super::{…}` — a child module sees its parent's private items |

Why the re-export and not a re-pointed caller: `pending_tasks.rs` keeps the module's one path and the child
module stays private (re-pointing would need `pub(super) mod binding`, exposing the layout). Why
`pub(in crate::vm::host)` and not `pub(super)`: measured on the dry-run, `pub(super)` on the item fails E0364
("is private, and cannot be re-exported") and E0603 at `pending_tasks.rs:661`. `clone_value`'s
`pub(crate)` is wider than its consumers (all under `vm::host`) but is a base line F does not move; narrowing
it is not a move.

## §5. Fit for WebCrypto PR-0b

PR-0b (X35 in `/Users/kazuaki/repos/send.sh/elidex-pm-trial/handoff/architect/dependency-order.md`, v36 edge
**F → PR-0b**; PR-0 split into 0a / 0b per PM 1718; umbrella `docs/plans/2026-12-webcrypto-in-parallel-umbrella.md`
on main names PR-0 only) moves the `CryptoKey` state from unbind-clear to the document lifetime. Its touch here
is `clone_crypto_key`: the docstring's unbind clause (base `:772`-`:774`, "lost its side-store entry (e.g.
retained across `Vm::unbind`) is a `DataCloneError`") and possibly the read at `:783`
(`vm.crypto_key_states.get(&src).cloned()`; the umbrella's `:238` cites it as `:772` at its base `61a8f960`).
Both are inside `clone_crypto_key`, base `:758`-`:789`, which moves whole to **`kinds.rs`** (dry-run `:322`-`:353`).
The `CryptoKey` arms of `classify` and `clone_recursive` (`mod.rs`) only dispatch and need no edit for a lifetime
change, so PR-0b edits one post-split file and crosses no seam. `kinds.rs` is the right home on cohesion, not
convenience: the helper is the CryptoKey kind's serialize + deserialize steps, the per-kind family. Under seam R
it would sit in the 881-line algorithm file — also one file, but the one C exists to keep from growing.

## §6. Doc cites of `structured_clone.rs` — landing list (Listed, not made)

`git grep -n 'structured_clone\.rs' -- docs .claude` → **90** occurrences in **25** files (`.claude` 0). F's PR
is code-only plus this memo: it edits no other doc, because no cite becomes *false* at F's landing in a way its
own owner has not already provided for. Reason classes: **(P)** pinned to a sha or "at HEAD `<sha>`" — a true
historical locator; **(D)** the doc already says its PR re-derives after F; **(R)** record of landed work, or a
bare line number already drifted at `26af482b` independent of F; **(N)** names F / an ordering, no location.

| File (lines) | Class |
|---|---|
| `2026-07-vm-p4-slice-plan.md` (`:938` Pc ×11, `:962` row F ×3, `:983`), `2026-07-vm-p4-slot-ledger.md` (`:310 :326 :329 :332`), `2026-07-vm-p4-slice-1a-1b-call-spread-detail.md` (`:105 :117 :120 :160`), `2026-07-vm-p4-touch-time-split-record.md` (`:98 :101`), `2026-07-vm-p4-slice-0a-landing-record.md` (`:66 :78`), `2026-07-vm-p4-design-invariants.md` (`:143`) | P / N (family; PM-owned) |
| `2026-11-vm-native-error-e1-errordata.md` (10), `2026-11-vm-native-error-program.md` (`:53 :85`) | D (E1 §1.8 / `:790`-`:805` cite by function and search `crates/` on E1's base) / P (`f9cf8c40`) |
| `2026-11-vm-stack-safety-guard-pr1.md` (15), `2026-11-vm-stack-safety-guard.md` (`:264 :285`), `-p0.md` (`:559`), `-p0a2b.md` (`:163`) | D (PR-1 §5.5 `:547`-`:549`: "makes its W-6 probe and `clone_regexp` change in the post-split files and re-derives the `:88` / `:585` anchors") / P (`47b6c934`, `ce603c74`) |
| `2026-11-vm-native-construct-r-js.md` (`:2` ×2, `:775`) | N / P (`:775` is "1032 at `29f47113`", R-JS-1's touch, landed #952) |
| `2026-06-s5-2-…` (5), `2026-06-web-api-compat-a2-…` (1), `2026-07-s5-5-…` (2), `2026-07-s5-5c-…` (4), `2026-07-s5-6-…` (1), `2026-07-vm-date-builtin.md` (2), `2026-07-vm-wrapper-coercion-override.md` (1), `2026-11-abort-signal-any-flattening.md` (1), `2026-11-html-fragment-serializer-*.md` (2, P `c0578223`), `2026-11-vm-native-construct-contract.md` (1) | R (wrapper-coercion: P `bfc6e068`) |

Re-point candidates for the PM — unpinned, in a live plan, naming the file as where a symbol is *now*:

1. `docs/plans/2026-12-webcrypto-in-parallel-umbrella.md:238` (CI/tools): `` `crates/script/elidex-js/src/vm/host/structured_clone.rs:772` の `.cloned()` ``
   → `` `vm/host/structured_clone/kinds.rs` の `clone_crypto_key` の `.cloned()` ``.
2. `docs/plans/2026-11-vm-native-construct-r-js.md:908` (VM P4; the `#11-wasm-module-serializable` slot text, and
   its copy in the PM ledger if it carries the path): `` (`vm/host/structured_clone.rs` `classify`, ``
   → `` (`vm/host/structured_clone/mod.rs` `classify`, ``.
3. `docs/plans/2026-07-vm-p4-design-invariants.md:157` (family, PM): `` **`vm/host/structured_clone.rs`** ``
   → `` **`vm/host/structured_clone/`** `` — path only; its `:63-64` docstring cite is already drifted at
   `26af482b` and is Pc's retag population, not F's.

## §7. Out of scope

- **Layering** — whether the algorithm belongs under `vm/host/` is `#11-vm-structured-clone-layering-seam`
  (`docs/plans/2026-07-vm-p4-slot-ledger.md` `:332`, an umbrella whose derivation this plan-review triggers);
  F may not re-decide it. C makes no claim that `vm/host/` is the home.
- **Pc's retag** of the §2.7.x classification comments — row **Pc** (`:938`); F's guard holds them fixed.
- **`#11-wasm-module-serializable`** (WebAssembly `Module` `[Serializable]`) — its own slot; lands in `kinds.rs`
  plus a `classify` arm after F.
- Narrowing `clone_value`'s `pub(crate)`; the stale prose in the module doc; any comment edit.

## §8. Facts to measure at implementation, and open questions

1. Re-run §3.2 against the PR head (base unchanged at `26af482b` unless main moves `$F`: `git log --oneline 26af482b..origin/main -- $F`; if it moves, re-measure §1/§3.1 line numbers and counts on the new base and record them in the PR).
2. `cargo fmt --all` then `rustfmt --check` leaves exactly the two reflows of §3.1 (b) (dry-run: rustfmt 1.99.1 toolchain, `rustc 1.99.1`).
3. `cargo test -p elidex-js --all-features` and `mise run ci` green. The dry-run ran clippy (all targets) and rustdoc (6) green, and `cargo test -p elidex-js --all-features --lib -- structured_clone post_message` → 111 passed, 0 failed (filtered, not the full suite).
4. The default-feature profile (`engine` off) still compiles: the children are gated through `mod.rs`'s inner `cfg`.
5. **Q1 (PM)**: record against row F that its "two halves" are realised as binding (`binding.rs`) vs algorithm
   (`mod.rs` + `kinds.rs`), i.e. F draws the row's seam and the per-kind banner seam (§1). F edits no family file.
6. **Q2 (PM)**: apply or decline §6's three re-point candidates (owners named there).
