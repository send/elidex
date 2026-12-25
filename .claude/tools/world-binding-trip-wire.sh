#!/usr/bin/env bash
# World-binding trip-wire — plan docs/plans/2026-12-vm-unbind-c1-world-binding.md
# §5 (slot #11-unbind-clears-held-object-state).
#
# A Vm is refused at a bind to a second `EcsDom` World: `HostData::bind` makes
# the one claim (`EcsDom::claim_binding`) against the `WorldBinding` that `Vm`
# holds. The types carry that rule; this wire holds the shape they rely on.
#
#   #1  the claim has one caller outside elidex-ecs: host_data's bind.rs.
#   #2  a `WorldBinding` is constructed (= could be reset) in two places outside
#       elidex-ecs: `Vm::new` and the in-file test of bind.rs. A renamed import
#       (`WorldBinding as`) or a type alias would hide the construction, so both
#       are rejected too.
#   #3  the `Vm` field is touched four times: declaration, `Vm::new`, the two
#       binds.
#   #4  the types' surface and the token's one writer: no `Default` / `Clone` /
#       `Copy` derive and no trait impl in the module, exactly `unbound` and
#       `claim_binding` public, `spawn_world_identity` defined and called once.
#   #5  the clippy `disallowed-methods` entries that keep entity handles with
#       their World are not switched off: the lint is named only by the control
#       test of those entries and the two places on main, and no `allow` /
#       `expect` of a whole group that contains it.
#
# Limits: the checks read one line at a time, so an attribute split over lines is
# not seen; an identifier assembled by a macro is not seen; `-A` on a command
# line is not seen. This wire supports the types; it does not replace them.
#
# Run from anywhere. Exits non-zero on any violation.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

MODULE="crates/core/elidex-ecs/src/dom/world_binding.rs"
BIND="crates/script/elidex-js/src/vm/host_data/engine_feature/bind.rs"
INIT="crates/script/elidex-js/src/vm/init.rs"
VM_MOD="crates/script/elidex-js/src/vm/mod.rs"
VM_API="crates/script/elidex-js/src/vm/vm_api.rs"

red()   { printf '\033[31m%s\033[0m\n' "$*"; }
green() { printf '\033[32m%s\033[0m\n' "$*"; }

fail=0

# Each pattern is defined once: the control and the scan both use it.
P_CLAIM='\bclaim_binding\b'
P_CONSTRUCT='\bWorldBinding\s*::'
P_RENAME='\bWorldBinding\s+as\b'
P_ALIAS='\btype\b[^=]*=.*\bWorldBinding\b'
P_FIELD='\bworld_binding\b'
P_DERIVE='derive\(.*\b(Default|Clone|Copy)\b'
P_IMPL='impl\b.*\bfor World(Binding|Token)'
P_PUB='pub fn|pub const fn'
P_WRITER='\bspawn_world_identity\b'
P_LINT='\bdisallowed_methods\b'
P_GROUP='\b(allow|expect)\s*\(.*\b(warnings|clippy::(all|style))\b'

scratch="$(mktemp -d)"
if [ -z "$scratch" ] || [ ! -d "$scratch" ]; then
  red "FAIL: could not create a scratch dir for the self-test — not trustworthy."
  exit 1
fi
trap 'rm -rf "$scratch"' EXIT

# control <pattern> <match|miss> <sample line>
control() {
  local rc=0 want=0
  printf '%s\n' "$3" > "$scratch/control.rs"
  ( cd "$scratch" && git grep --no-index -q -P -e "$1" -- control.rs ) || rc=$?
  [ "$2" = miss ] && want=1
  if [ "$rc" -ne "$want" ]; then
    red "FAIL: self-test — pattern '$1' should $2 '$3' (git grep exit $rc). The wire is not trustworthy."
    fail=1
  fi
}

control "$P_CLAIM" match 'unsafe { &*dom }.claim_binding(binding);'
control "$P_CLAIM" match '.map(EcsDom::claim_binding)'
control "$P_CLAIM" miss 'fn claim_bindings()'
control "$P_CONSTRUCT" match 'world_binding: elidex_ecs::WorldBinding::unbound(),'
control "$P_CONSTRUCT" match 'WorldBinding ::unbound()'
control "$P_CONSTRUCT" miss 'binding: &mut elidex_ecs::WorldBinding,'
control "$P_RENAME" match 'use elidex_ecs::WorldBinding as Binding;'
control "$P_RENAME" miss 'use elidex_ecs::WorldBinding;'
control "$P_ALIAS" match 'type B = elidex_ecs::WorldBinding;'
control "$P_ALIAS" match 'pub(crate) type Pair<T> = (T, WorldBinding);'
control "$P_ALIAS" miss 'world_binding: elidex_ecs::WorldBinding,'
control "$P_FIELD" match 'hd.bind(&mut self.world_binding, session, dom, document)'
control "$P_FIELD" miss 'mod tests_world_binding;'
control "$P_DERIVE" match '#[derive(PartialEq, Clone)]'
control "$P_DERIVE" match '#[derive(Default)]'
control "$P_DERIVE" miss '#[derive(PartialEq, Eq)]'
control "$P_IMPL" match 'impl Default for WorldBinding {'
control "$P_IMPL" match 'impl std::fmt::Debug for WorldToken {'
control "$P_IMPL" miss 'impl WorldBinding {'
control "$P_PUB" match '    pub const fn unbound() -> Self {'
control "$P_PUB" match '    pub fn claim_binding(&self) {'
control "$P_PUB" miss 'pub(super) fn spawn_world_identity() {'
control "$P_WRITER" match 'let id = world_binding::spawn_world_identity(&mut world);'
control "$P_LINT" match '#[allow(clippy::disallowed_methods)]'
control "$P_LINT" miss 'disallowed-methods = ['
control "$P_GROUP" match '#![allow(warnings)]'
control "$P_GROUP" match '#[expect(dead_code, clippy::all)]'
control "$P_GROUP" match '#[cfg_attr(test, allow(clippy::style))]'
control "$P_GROUP" miss '#[allow(clippy::too_many_lines)]'

# scan <pattern> <pathspec>... — `path:line:content` hits, comment lines removed
# (the idiom of native-ctor-guard-trip-wire.sh). A git grep error is not an
# empty result.
scan() {
  local pattern="$1" out rc=0
  shift
  out="$(git grep -n -P -e "$pattern" -- "$@")" || rc=$?
  if [ "$rc" -gt 1 ]; then
    echo "git grep failed (exit $rc) for '$pattern'"
    return 0
  fi
  printf '%s\n' "$out" | sed -E '/^[^:]*:[0-9]+:[[:space:]]*\/\//d; /^$/d'
}

# expect <title> <hits> <path>=<lines>... — the hits are exactly these many lines
# of these files: a missing expected line fails as a surplus one does, so a moved
# path cannot read as clean.
expect() {
  local title="$1" hits="$2" got want
  shift 2
  got="$(printf '%s\n' "$hits" | sed '/^$/d' | cut -d: -f1 | LC_ALL=C sort | uniq -c \
    | awk '{ print $2 "=" $1 }')"
  want="$(if [ "$#" -gt 0 ]; then printf '%s\n' "$@" | LC_ALL=C sort; fi)"
  echo "trip-wire $title"
  if [ "$got" = "$want" ]; then
    green "OK"
  else
    red "FAIL: expected [$(echo $want)], found [$(echo $got)]"
    printf '%s\n' "$hits"
    fail=1
  fi
}

outside_ecs=(crates ':!crates/core/elidex-ecs')

expect "#1: claim callers" \
  "$(scan "$P_CLAIM" "${outside_ecs[@]}")" \
  "$BIND=1"
expect "#2: WorldBinding construction" \
  "$(scan "$P_CONSTRUCT" "${outside_ecs[@]}")" \
  "$INIT=1" "$BIND=1"
expect "#2: renamed WorldBinding import" \
  "$(scan "$P_RENAME" crates)"
expect "#2: type alias of WorldBinding" \
  "$(scan "$P_ALIAS" crates)"
expect "#3: the Vm field" \
  "$(scan "$P_FIELD" crates/script)" \
  "$VM_MOD=1" "$INIT=1" "$VM_API=2"
expect "#4: no Default/Clone/Copy derive" \
  "$(scan "$P_DERIVE" "$MODULE")"
expect "#4: no trait impl" \
  "$(scan "$P_IMPL" "$MODULE")"
public="$(scan "$P_PUB" "$MODULE")"
expect "#4: public functions" "$public" "$MODULE=2"
for name in 'pub const fn unbound(' 'pub fn claim_binding('; do
  if ! printf '%s\n' "$public" | grep -q -F "$name"; then
    red "FAIL: #4 expected '$name' among the public functions of $MODULE"
    fail=1
  fi
done
expect "#4: the token's one writer" \
  "$(scan "$P_WRITER" crates/core/elidex-ecs/src)" \
  "$MODULE=1" "crates/core/elidex-ecs/src/dom/mod.rs=1"
expect "#5: the lint is named where expected" \
  "$(scan "$P_LINT" crates Cargo.toml)" \
  "Cargo.toml=1" "$MODULE=4" "crates/net/elidex-net/src/connector.rs=1"
expect "#5: no allow/expect of a group" \
  "$(scan "$P_GROUP" crates)"

if [ "$fail" -ne 0 ]; then
  red ""; red "world-binding trip-wires FAILED"
  exit 1
fi
green ""; green "✓ all clear"
