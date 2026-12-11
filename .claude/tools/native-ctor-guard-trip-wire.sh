#!/usr/bin/env bash
# Layering trip-wire for crates/script/elidex-js (native ctor `new`-only
# discipline) — plan-memo m4-12-pr-vm-native-constructor-only-flag-plan.md
# §6 trip-wire bullet (Stage 3c deliverable).
#
# Post-PR the 66 per-ctor `if !ctx.is_construct() { ... }` guards (and the
# 27 callers of the now-deleted `vm/host/events.rs::check_construct`
# helper) collapse to a single dispatch-side gate at
# `vm/interpreter_call.rs::call_dispatch` driven by the
# `CallShape::ConstructorOnly` discriminant.  This wire catches any
# regression that re-introduces either historic form:
#
#   #1  `if !ctx.is_construct()` literal-guard reintroduction (whole-crate,
#       NOT vm/host/-scoped — Promise lives at vm/natives_promise.rs in
#       core VM per §5 F23 IMP 2026-05-30).
#   #2  `check_construct(ctx` helper call regression (helper itself was
#       deleted in Stage 3b).
#   #3  `let Some(... ) = ctx.new_target() else { TypeError 'Please use
#       the new operator' }` body-guard reintroduction (HTMLElement
#       pattern, migrated to ConstructorOnly per /code-review F1
#       2026-05-30 — same WebIDL §3.7.1 step 1.2 mandate, different
#       guard idiom).
#
#   #5  the this-environment record's handle has one way out (R-JS-1, plan
#       docs/plans/2026-11-vm-native-construct-r-js.md §1.3.1 / §4.1; the
#       record half): `ThisEnvId::object_id` is used by the collector
#       (`vm/gc/`) only.  Everything else holds the handle opaquely, so no
#       module can build an `ObjectId` from it and reach the record around
#       the accessors.  Word match on `object_id` outside `vm/gc/`, minus the
#       definition line and comments; fail-safe (another type's `object_id`
#       trips it too).  A standing positive control proves the pattern fires.
#       The rest of umbrella §4.6's wire #5 is not here yet: R-JS-2 adds the
#       `new_instance` / `pre_alloc_instance` → 0 check with its control
#       mutant (plan §1.2 R-JS-2 row, §4.2), and R-JS-3 extends it (§1.2
#       R-JS-3 row, §4.3).
#
# Doc-comment mentions (//, ///, //!) describing the historic pattern in
# `vm/interpreter_call.rs::call_dispatch` (dispatch-gate doc), `vm/shape_ops.rs:291`
# (`create_constructor_only_function` doc), and `vm/host/wasm/module.rs:47`
# (D-16 site narrative) are excluded — they describe what the gate
# replaced, they don't re-introduce it.
#
# Run from the workspace root.  Exits non-zero on any violation.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SRC="$ROOT/crates/script/elidex-js/src"

# Strip grep output lines whose content (after the `path:line:` prefix
# the -n flag produces) starts with `//` — those are comments /
# docstrings and don't count as a guard re-introduction.  Identical
# idiom to the sibling wasm-runtime / wasm-vm trip-wires.
strip_comments() { sed -E '/^[^:]*:[0-9]+:[[:space:]]*\/\//d'; }

red()   { printf '\033[31m%s\033[0m\n' "$*"; }
green() { printf '\033[32m%s\033[0m\n' "$*"; }

fail=0

echo "trip-wire #1: per-ctor 'if !ctx.is_construct()' literal-guard reintroduction"
# Word-boundary the predicate with `\(\)` so a future sibling method like
# `is_constructable()` / `is_constructor()` used in similar position does
# not false-positive trip the wire.
literal_hits=$(grep -rEn 'if !ctx\.is_construct\(\)' "$SRC" 2>/dev/null | strip_comments || true)
if [ -n "$literal_hits" ]; then
  red "FAIL (per-ctor literal guard returned — should be unified at vm/interpreter_call.rs::call_dispatch via CallShape::ConstructorOnly)"
  echo "$literal_hits"
  fail=1
else
  green "OK"
fi

echo "trip-wire #2: 'check_construct(ctx' helper re-introduction"
helper_hits=$(grep -rEn 'check_construct\(ctx' "$SRC" 2>/dev/null | strip_comments || true)
if [ -n "$helper_hits" ]; then
  red "FAIL (check_construct helper re-introduced — was deleted in Stage 3b; route through CallShape::ConstructorOnly instead)"
  echo "$helper_hits"
  fail=1
else
  green "OK"
fi

echo "trip-wire #3: 'let Some(... ) = ctx.new_target() else' body-guard re-introduction"
# HTMLElement-class bare-call guard idiom — same WebIDL §3.7.1 step 1.2
# mandate as #1 but spelled via Option destructuring instead of
# `is_construct()`.  Post-/code-review F1 (2026-05-30) the sole site
# (`vm/host/custom_elements/html_element.rs`) routes through
# `CallShape::ConstructorOnly`.
new_target_hits=$(grep -rEn 'let Some\(.*\) *= *ctx\.new_target\(\) *else' "$SRC" 2>/dev/null | strip_comments || true)
if [ -n "$new_target_hits" ]; then
  red "FAIL (per-ctor 'let Some = ctx.new_target() else' guard returned — should be unified at vm/interpreter_call.rs::call_dispatch via CallShape::ConstructorOnly + .expect() on the body's NewTarget read)"
  echo "$new_target_hits"
  fail=1
else
  green "OK"
fi

echo "trip-wire #4: per-ctor 'Illegal constructor' body-throw re-introduction"
# #11-vm-native-illegal-constructor-shape: the 16 WebIDL interface objects
# that declare no constructor operation (Crypto / FileList / AbortSignal / …)
# collapsed their per-body `Err(VmError::type_error("Illegal constructor"))` /
# `"Failed to construct '{X}': Illegal constructor"` throws to a single
# both-mode gate driven by `CallShape::IllegalConstructor` (thrown via the
# `VmError::illegal_constructor` SoT at `VmInner::admit_construct` (`vm/construct_admission.rs`) +
# `vm/interpreter_call.rs::call_dispatch`).  This wire catches any regression
# that re-introduces a literal "Illegal constructor" TypeError in a ctor
# body.  Excludes: (a) the `VmError::illegal_constructor` SoT definition in
# `vm/error.rs` (the canonical builder), (b) doc-comments, (c) the
# %TypedArray% carve-out whose ECMA message is "...not directly
# constructable" (different string, not matched here), (d) the
# `custom_elements/html_element.rs` HTMLElement carve-out — a *conditional*
# throw gated on `new.target == html_element_ctor` (direct `new
# HTMLElement()` only; CE-subclass `super()` proceeds), so it is
# `ConstructorOnly` with an in-body conditional, NOT an unconditional
# IllegalConstructor (plan §3.3 DR-4), (e) `tests/` assertion strings.
illegal_hits=$(grep -rEn 'type_error\(.*Illegal constructor|: Illegal constructor"' "$SRC" 2>/dev/null \
  | strip_comments \
  | grep -v 'vm/error\.rs:' \
  | grep -v 'vm/host/custom_elements/html_element\.rs:' \
  | grep -v '/tests/' || true)
if [ -n "$illegal_hits" ]; then
  red "FAIL (per-ctor 'Illegal constructor' body-throw returned — should be unified via CallShape::IllegalConstructor + VmError::illegal_constructor SoT)"
  echo "$illegal_hits"
  fail=1
else
  green "OK"
fi

echo "trip-wire #5: this-environment handle's one way out (ThisEnvId::object_id outside vm/gc/)"
# Standing positive control (the `ban_control` precedent in
# layout-box-reader-trip-wire.sh): the scan's pattern + flags, run against
# sample lines of each reference shape, must hit — a wire that cannot fire is
# not green.  Scratch dir + relative pathspec (`--no-index` refuses a path
# outside the enclosing repo).
# The scan's pattern + flags, defined once: the control and the scan both use
# this array, so a change to it is exercised by the self-test.
objid_grep_args=(-n -w object_id)
objid_control() { # $1 = sample line that MUST match
  local dir rc
  if ! dir="$(mktemp -d)" || [ -z "$dir" ] || [ ! -d "$dir" ]; then
    red "FAIL: wire #5 self-test could not create a scratch dir — not trustworthy."
    return 1
  fi
  printf '%s\n' "$1" > "$dir/control.rs"
  ( cd "$dir" && git grep --no-index "${objid_grep_args[@]}" -- control.rs ) >/dev/null 2>&1
  rc=$?
  rm -rf "$dir"
  if [ "$rc" -ne 0 ]; then
    red "FAIL: wire #5 self-test — the object_id pattern missed the sample '$1'. The wire cannot fire."
    return 1
  fi
  return 0
}
# Every call is an operand of `||` so `set -e` does not abort before the diagnostic.
objid_ok=0
objid_control 'h.object_id()' || objid_ok=1
objid_control '.map(ThisEnvId::object_id)' || objid_ok=1
objid_control 'ThisEnvId::object_id(&h)' || objid_ok=1
if [ "$objid_ok" -ne 0 ]; then
  fail=1
else
  objid_scan=$(cd "$ROOT" && git grep "${objid_grep_args[@]}" -- crates/script/elidex-js/src ':!crates/script/elidex-js/src/vm/gc/' 2>/dev/null \
    | strip_comments || true)
  objid_def='^crates/script/elidex-js/src/vm/frame\.rs:[0-9]+:.*fn object_id\('
  objid_hits=$(printf '%s\n' "$objid_scan" | grep -v -E "$objid_def" | grep -v '^$' || true)
  # In-tree positive control: the scan must see the definition it exempts.
  # Without it, a moved or mistyped pathspec scans nothing and reads as OK.
  if ! printf '%s\n' "$objid_scan" | grep -q -E "$objid_def"; then
    red "FAIL: wire #5 scanned no definition of ThisEnvId::object_id in vm/frame.rs — the scan's population is empty or moved; fix the pathspec."
    fail=1
  elif [ -n "$objid_hits" ]; then
    red "FAIL (ThisEnvId::object_id used outside vm/gc/ — the handle's one way out is the collector; read the record through the this-environment accessors, plan §1.3.1)"
    echo "$objid_hits"
    fail=1
  else
    green "OK"
  fi
fi

if [ "$fail" -ne 0 ]; then
  red ""; red "elidex-js native-ctor-guard discipline trip-wires FAILED"
  exit 1
fi
green ""; green "✓ all clear"
