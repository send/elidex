# VM P4 umbrella 5, PR 1 — private fields

Written 2026-12-30 at 050b7d937. Umbrella: `docs/plans/2026-12-vm-class-private-names.md` (called U; its decisions D1–D8
are not argued again). File names are relative to `crates/script/elidex-js/src` unless they start with `docs/`,
`crates/` or `.claude/`. The code was read, no cargo command was run. What was not checked is in §9.

**Goal.** A page whose script assigns to a private field stops today at a TypeError; after this PR its script goes on,
and custom elements that keep their state in private fields work.

## §1. Scope

**In.** Private instance and static fields: declaration, read, call, every write form, `#x in o`, optional chains. The
name as a binding. The column that stores the elements. The host refusal for fields. The syntax rules that these forms
make reachable: undeclared names, `super.#a`, `#1`, the two operands of `#x in`.

**Outside.** Methods and accessors: PR 2, U §4.5; here each use throws. A getter and setter that differ in `static`:
accepted here, refused by PR 2. `delete o.#x` and `{ #a: 1 }`: PR 3, accepted here; `delete` keeps its result, the key
of `{ #a: 1 }` changes from `a` to `#a` (§4.1). A tagged template gives undefined today for every tag, without a call, and
does so for ``o.#f`…` `` too: the call belongs to row 4a of the slice plan. `Function(...)` and `eval`:
`#11-vm-function-constructor-global`; U §4.1 has the contract. The home object of an initializer: U §6.

**Before this PR.** A PR of its own puts a stack check into the recursive functions of the compiler (row W-9 of
`docs/plans/2026-11-vm-stack-safety-guard-pr1.md` §5.2). This PR is the first to compile the initializers of private
fields, so they rely on that check: an expression that does not fit is a `CompileError` of kind ResourceLimit.

**Landing.** This PR is pushed first and waits green. PR 2 is stacked on it, and both land on the same day, one
right after the other. Alone, this PR would make two programs throw that run to their end today:

- `class C { #m(){} has(o){ return #m in o } } new C().has({})`: false today and in the spec (§13.10.1 step 8).
- `class C { #m(){ return 1 } #x = this.#m() } new C()`: the initializer never runs today.

## §2. Coupled invariants

- **P1 name.** One cell per declared field and evaluation of the class. The cell is on the operand stack, in a binding
  or in an element key, and nowhere else. No op hands it to script and no text shows it.
- **P2 capture.** Every function that loads a name has recorded a reference to it, written in the source or not.
- **P3 stack.** Every private reference has two slots, `[obj name]`, in every form and also when the name is refused.
- **P4 store.** The column answers for a live object only. A freed object's slot is empty before its id is used again.
- **P5 order.** Heritage, then names, then the constructor's closure, then elements. §15.7.14 makes the names first
  (steps 4–6) and evaluates the heritage with the outer private environment (step 8). Making a name runs no script, and
  the heritage cannot see the new names, so no script can tell the two orders apart.
- **P6 refusal.** A name declared as a method or accessor throws where it runs, after the object was evaluated.
- **P7 syntax.** A script that fails §15.7.7 has no bytecode.

| Pair | Where they meet | How it holds |
|---|---|---|
| P1 × P2 | a field without initializer: `class C { #x }` | the initializer function loads the name although no `#x` is written in it; the visitor records it (§4.2) |
| P1 × P4 | an instance outlives its class | the key is a strong edge from the element to the cell |
| P1 × P5 | `class C extends (class { #x; … }) { #x; constructor(){ super(); this.#x } }` | the two bodies are two scopes; the closure is made after `Op::FreshLocal` and the new names |
| P2 × P7 | the parser accepts a name that the compiler does not find | both go through the enclosing class bodies from the inside out; a miss in the compiler is a `CompileError` |
| P3 × P6 | `o.#m += 1`, `o?.#m()` | the refused name is `Op::ThrowTypeError` and a placeholder push, so all code after it is balanced |
| P3 × generators | `this.#x = yield` | the two slots are part of the saved stack slice, which is traced |
| P4 × reentrancy | `o.#x++` with an object value whose `valueOf` adds or collects | the operands stay on the stack; the element is searched again for the store |
| P5 × P2 | a computed key that makes an arrow with `#x` | it runs in the class's frame after the names were made; the arrow captures them |
| P5 × P7 | `class C extends f(o => o.#x) { #x }` | the parser keeps the references of the heritage apart from those of the body, and the heritage is visited before the body scope exists: outer names only |
| P1 × P6 | `#constructor` | refused by the parser; the comparison uses the atom with `#` |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §12.7 | PrivateIdentifier | first character is an IdentifierStart; escape; empty | `lex_private_identifier` | ✓ | no |
| ECMA-262 §13.3.7 | SuperProperty | `super.#a` is not derived | `parse_suffix_loop` | ✓ | no |
| ECMA-262 §13.10 | `PrivateIdentifier in ShiftExpression` | precedence of both sides | `parse_prefix` | ✓ | no |
| ECMA-262 §15.7.7 | all six listed productions | bound, not bound | `resolve_private_references` (NEW) | ✓ | no |
| ECMA-262 §15.7.8 | — | names of fields, methods, accessor pairs | `bind_private_names` (NEW) | ✓ | no |
| ECMA-262 §16.1.1 | AllPrivateIdentifiersValid bullet | script | the end of the program in the parser | ✓ | no |
| ECMA-262 §16.2.1.1 | AllPrivateIdentifiersValid bullet | module | the end of the program in the parser | ✓ | no |
| ECMA-262 §15.7.14 | 4–6, 8.b, 12–13, 26, 30–32 | names, heritage, elements, statics | `compile_class` | ✓ | yes |
| ECMA-262 §9.2.1.2 | 1–5 | inner, outer | `resolve_identifier` | ✓ | no |
| ECMA-262 §6.2.5.5 | 3.a–3.b | primitive, object | `Op::GetPrivate`, `Op::GetPrivateRef` (NEW) | ✓ | yes |
| ECMA-262 §6.2.5.6 | 3.a–3.b | primitive, object | `Op::SetPrivate` | ✓ | yes |
| ECMA-262 §7.3.27 | 1–5 | host refusal, present, append | `Op::DefinePrivateField` (NEW) | ✓ | yes |
| ECMA-262 §7.3.30 | 1–3 | empty, field; 4–7 are PR 2 | `op_private_get` (NEW) | ✓ | yes |
| ECMA-262 §7.3.31 | 1–2, 4 | empty, field; 3 and 5 are PR 2 | `op_private_set` (NEW) | ✓ | yes |
| ECMA-262 §7.3.33 | 3–5 | private and public fields in source order; 1–2 are PR 2 | `set_instance_elements` | ✓ | yes |
| ECMA-262 §10.2.9 | 3 | an anonymous function gets `#x` | `op_set_function_name` | ✓ | no |
| ECMA-262 §13.4.2.1 | 1–7 | postfix, prefix, Number, BigInt; same for §13.4.3.1, §13.4.4.1, §13.4.5.1 | `compile_update_expr`, `Op::IncPrivate` (NEW), `Op::DecPrivate` (NEW) | ✓ | yes |
| ECMA-262 §13.15.2 | all productions | `=`, arithmetic, `&&=` `||=` `??=` | `compile_assign_ref` | ✓ | yes |
| ECMA-262 §13.3.9.2 | `?. #x`, `chain . #x` | nullish base, value, call | `compile_optional_chain` | ✓ | yes |
| ECMA-262 §13.10.1 | `PrivateIdentifier in` 1–9 | not an object, found, not found | `Op::PrivateIn` | ✓ | yes |
| WHATWG HTML §8.1.6.1 | 1–2 | WindowProxy, Location, others | `can_add_private_element` (NEW) | ✓ | yes |

**Breadth**: 2 specs, 21 rows. **Split decision**: one PR. The rows meet in `this.#x = 2` (U §5). §7 names a seam for
the case that the PR grows.

### §3.1 User-input touch audit

Script chooses the receiver, the stored value, the object a base constructor returns, and how often a class is
evaluated. The receiver is any `JsValue`: each op body matches on `JsValue::Object` before it indexes the column. Script
cannot choose the name operand: it is always loaded from a binding of kind `PrivateName`, which no identifier can spell
because its atom starts with `#`. A name operand that is not a name cell is a `VmError::internal`.

## §4. Design

### §4.1 Lexer and parser

- **`lex_private_identifier`.** Skip `#`. If the next byte is an ASCII digit, push the error `A private name cannot
  start with a digit` and go on, so that the characters are consumed. Read the characters into a buffer **without** the
  `#`: `lex_identifier_chars` tests `buf.is_empty()` to know the first character. The empty check stays. Then intern `#`
  and the buffer together.
- **`WellKnownAtoms`** gets `private_constructor` (`#constructor`). `parse_class_member` compares with it. The two
  messages in `parser/function.rs` that write `#{name}` lose their literal `#`.
- **`parse_prefix`** takes `min_bp` (its one caller is `parse_expr_bp`). In the `PrivateIdentifier` arm, `in` is taken
  only if `min_bp <= Bp::RELATIONAL`; else the existing error. The right side is parsed at `Bp::SHIFT`. So `#x in this <
  2` is `(#x in this) < 2`, `a == #x in o` is valid, and `1 + #x in o`, `!#x in o`, `a < #x in o` and `#a in #a in o`
  are SyntaxErrors.
- **`parse_suffix_loop`**, arm `Dot`: if the object is `ExprKind::Super` and the property is a
  `MemberProp::PrivateIdentifier`, push the error `'super' has no private members`. `super?.` is refused already.
- **`yield` and `...` as operands.** So that `#x in yield o` and `#x in ...o` fail, `parse_prefix` reports a `yield` with `min_bp > Bp::ASSIGN` and has no `...` arm (each production that allows `...` reads it itself).
- **Undeclared names (§15.7.7).** The parser gets `private_references: Vec<(Atom, Span)>` (NEW). `note_private_reference`
  (NEW) adds an entry where `parse_member_prop` and `parse_prefix` read a private name as a reference; a declaration and
  a property key are not references. `parse_class_inner` remembers the length of the list **after** the heritage, and at
  the end of the body `resolve_private_references(mark, &names)` (NEW) removes the entries from there on that the body
  declares. Which names those are has one rule, `ClassMember::private_name` (NEW, `ast.rs`): `check_private_name_dup`
  and `bind_private_names` (§4.2) both ask it. The rest belongs to the class around it. What is left at the
  end of the program is one error each: kind `UnexpectedToken`, `Private name '#x' is not declared in an enclosing
  class`. The parser never goes back in the source, so it adds each reference once; it does so for a chain of any length
  and for code that is never compiled.
- Effect elsewhere: `constant_key` makes the key of `{ #a: 1 }` `#a` instead of `a`, until PR 3.

### §4.2 Scope analysis

- `ScopeKind::ClassBody` (NEW). Strict, not a `var` boundary. `visit_class` pushes it with `class.span` as key, after
  the heritage was visited, for every class, and pops it before the class's Block scope.
- `BindingKind::PrivateName(PrivateKind)` (NEW), with `enum PrivateKind { Field, Method, Getter, Setter, Pair }` (NEW,
  `pub`, `Copy`). PR 2 adds `static`; nothing reads it here.
- `bind_private_names(prog, state, class)` (NEW) runs before any element is visited. It adds one binding per spelling. A
  getter and a setter become `Pair`; the parser has refused every other duplicate.
- `visit_private_reference(state, name)` (NEW): `record_reference`, if the name is bound from the current scope. Callers:
  the arms Member, the member parts of OptionalChain, and PrivateIn. It reports nothing: the parser has refused every
  undeclared name (§4.1).
- `binding_scope` becomes a free function over `&[Scope]`. `ScopeAnalysis::binding_scope` and the visitor both call it.
- **References that are not written.** The initializer function loads the name of each private field it defines, with or
  without an initializer. So `visit_instance_initializers` calls `record_reference(name)` inside its scope for each
  private instance field, and `visit_field_initializer` does so for a static private field. Without it
  `resolve_identifier` fails with "the scope analysis did not mark a captured binding". A static private field without
  an initializer is defined in place and needs none.
- `visit_instance_initializers` makes its scope if the class has any instance field.
- **Part not visited** (deeper than `MAX_NESTING_DEPTH`). `mark_unseen` has marked every binding of the outer functions,
  so a name resolves. If `compile_private_name` (§4.3) finds no binding after all, it returns a `CompileError`: script
  can reach neither a panic nor `Op::GetGlobal`.

**Every match on the two enums** (`git grep -n 'BindingKind::\|ScopeKind::'`, read one by one):

| Site | Change |
|---|---|
| `add_binding` conflict match (exhaustive) | new arm: no conflict |
| `emit_scope_entry` in `compiler/function.rs` (exhaustive) | with Let, Const, Class: `Op::FreshLocal` |
| `needs_tdz` in `compiler/resolve.rs` | none: false, because the names are made before any code can use them |
| `is_var_boundary` | none: false |
| `resolve.rs` (Param filters, scope kinds), `expr_function.rs`, `expr_assign.rs` (Const), `stmt_loop.rs` (Let), `expr.rs`, `expr_class_field.rs`, the `arguments` walk in `scope/visitor.rs` | none: each names other kinds or has `_` |
| `expr_class.rs` (`ScopeKind::Block` lookup) | a second lookup for `ScopeKind::ClassBody` |

### §4.3 Compiler

**Class (`compiler/expr_class.rs`).** Today the constructor's closure is made before the heritage is evaluated. It must
capture the new names, and the heritage must not see them, so the order changes to P5:

```text
in_scope(class Block scope):
  heritage expression; SetLocal super_slot; AssertConstructor     // leaves nothing on the stack
  in_scope(ClassBody scope):                                       // emit_scope_entry: FreshLocal per name
    for each binding of kind Field: NewPrivateName "#x"; SetLocal s; InitLocal s; Pop
    constructor closure; SetFunctionName if named_by_key_below; link to super_slot
    first walk; class name binding; set_instance_elements; second walk
```

Two `in_scope` calls, each entered once. Script cannot see the change: making a closure runs no script code. A class
without private names gets the same instructions as today; with `extends <expr>`, those of the heritage come first.

- `initializes_fields`: base class and any instance `Property` or `PrivateField`.
- First walk: `PrivateField` and `PrivateMethod` emit nothing. The body of a private method is not compiled.
- Second walk: a static `PrivateField` goes to `define_static_field`.
- Deleted: `emit_private_define_op`, bit 1 of the flags of `Op::DefineGetter` / `Op::DefineSetter`, the private branch
  of `op_define_accessor`, `private_store_has_no_lowering`, the private arms of `emit_definition` and
  `unsupported_member_target`.

**Fields (`compiler/expr_class_field.rs`).** `set_instance_elements` collects private and public fields into one list in
source order; a private one has no key slot. `define_field` for `Field::Private(name)`: `compile_private_name`, then the
value or `PushUndefined`, then `Op::DefinePrivateField`. `compile_field_value` loses the description constant and its
`PopUnder`: the name cell is just below the value, where `Op::SetFunctionName` looks (§4.4).

**The name.** `compile_private_name(fc, prog, analysis, func_scopes, name)` (NEW, in `compiler/expr_member.rs`), stack
`[ -- name]`: find the binding with `binding_scope`. `Field` → `compile_identifier_load`. Any other kind →
`emit_type_error("private methods are not supported yet")` and `PushUndefined`; the push is never executed and keeps the
stack effect. No binding → the `CompileError` of §4.2.

**References.** `MemberRef::Private` has no payload and `ref_slots` 2. `compile_member_key` calls
`compile_private_name`. `unsupported_member_target` loses its private arm **and** its last match admits the pair
`(false, MemberProp::PrivateIdentifier(_))`; without the second change every write would still throw there.

| Method or form | Code after `[obj name]` |
|---|---|
| `emit_get` | `Op::GetPrivate` |
| `emit_get_keep` (compound, logical) | `Op::GetPrivateRef`, the partner of `Op::GetElemRef`; `Dup2` does not exist and is not added |
| `emit_set` | value, `Op::SetPrivate` |
| `emit_delete` | `Pop; Pop; PushTrue`: today's result, until PR 3. A name of a method throws the refusal here; PR 2 gives true again |
| `o.#f()`, `o?.#f()` | the receiver is duplicated before the key as today: `[o o name]` → `Op::GetPrivate` → `[o f]`; the short branch pops only the tested base |
| destructuring target, `for` head | `compile_assign_ref`, as `Elem` |
| `#x in e` (`compiler/expr.rs`) | `e`, then `compile_private_name`, then `Op::PrivateIn` |

**Updates (`compile_update_expr`)** do not go through `compile_assign_ref`. Take the argument through `peel_paren` once
at the top. After `unsupported_member_target`, add a private branch before the `computed` test, whose `else` side is
`unreachable!` for anything but an identifier: object, `compile_private_name`, `Op::IncPrivate` or
`Op::DecPrivate` with the prefix flag. The peel makes `(x)++` and `(a[0])++` work as well: §13.4.2.1 evaluates the
operand, and parentheses keep a Reference. That is a part of `#11-vm-assignment-target-completeness`; the refusal for a
call target stays there. The alternative, to peel for private targets only, is a special case without a reason.

### §4.4 Ops and VM

| Op | Operand | Stack | Number |
|---|---|---|---|
| `Op::GetPrivate` | none (was u32) | `[obj name -- value]` | unchanged |
| `Op::SetPrivate` | none (was u32) | `[obj name value -- value]` | unchanged |
| `Op::PrivateIn` | none (was u32) | `[obj name -- bool]` | unchanged |
| `Op::NewPrivateName` (NEW) | u32 constant, the description | `[ -- name]` | 153 |
| `Op::DefinePrivateField` (NEW) | none | `[obj name value -- obj]` | 154 |
| `Op::GetPrivateRef` (NEW) | none | `[obj name -- obj name value]` | 155 |
| `Op::IncPrivate`, `Op::DecPrivate` (NEW) | u8 prefix flag | `[obj name -- numeric]` | 156, 157 |

They go after `HoldException`; `LAST_CORE` becomes `DecPrivate` and `LegacySetGlobalRef` 158. `operand_size` and
`reads_this_environment` (all: no) are exhaustive matches. The disassembler prints by operand size: check that the three
old ops left its constant list and `NewPrivateName` is in it.

**`ObjectKind::PrivateName { description: StringId }`** (NEW), prototype `None`. The exhaustive matches: `gc/trace.rs`
(the arm for kinds without references) and `vm/host/serialized_value/classify.rs` (beside `ThisEnvironment`).

**`vm/private_elements.rs`** (NEW) holds all of the rest:

```rust
pub(crate) struct PrivateElement { key: ObjectId, value: JsValue }
#[derive(Default)]
pub(crate) struct PrivateElements(Vec<PrivateElement>);   // find, find_mut, push
// VmInner: pub(crate) private_elements: Vec<Option<Box<PrivateElements>>>
```

- `private_element(&self, obj, name) -> Option<&PrivateElement>`, `#[inline]`: `get(obj)`, then a linear scan that
  compares `ObjectId`s. No load of the object or of the cell. The kind of the name operand is checked only when the scan
  misses: `op_define_private_field` checks it on every add, so a key that is found is a name cell.
- `op_private_get`, `op_private_set`, `op_private_get_ref`, `op_private_in`, `op_private_update(increment)`,
  `op_define_private_field`, `op_new_private_name` (all NEW). They read the operands in place and cut the stack at the
  end, so the operands are roots for as long as script can run. In `op_private_update`, ToNumeric can run script: get,
  `update_numeric`, then a new search for the store.
- `op_define_private_field`: `can_add_private_element(obj)`, then present → TypeError, then grow the column to
  `objects.len()` if it is shorter, push, and add `size_of::<PrivateElement>()` to `gc_bytes_since_last` (as
  `store_entry` in `vm/natives_collections/weak.rs` does). It starts no collection itself.
- `vm/dispatch.rs`: one arm each for `GetPrivate` and `SetPrivate`, one arm for the others, bodies out of line.

**`op_set_function_name`**: if the value below the function is a name cell, the name is its description. This test comes
before `to_property_key`, which would try to convert the cell.

**Host refusal.** `can_add_private_element(obj) -> Result<(), VmError>` (NEW) throws for exactly three objects:

| Object | Test |
|---|---|
| the global object of a Window (Window and WindowProxy are one object in this VM) | `global_object` and `GlobalScopeKind::Window` |
| a window of another document | `remote_window(id).is_some()` (`vm/host/restricted_window.rs`) |
| `Location` | `is_location(id)` (NEW, `vm/host/location.rs`), the comparison with `location_instance` that `require_location_receiver` makes today; that function calls it from now on |

A dedicated or service worker's global object is not a WindowProxy, and `WorkerLocation` does not implement `Location`:
both accept a field. Without the `engine` feature only the first row exists. `location_instance` is set once and never
cleared, so two calls for one object give the same answer (ECMA-262 §7.3.29).

**Messages.** All are TypeErrors and VM-defined. They may contain the description, which is source text, never the cell.

| Case | Message |
|---|---|
| read, call, update: no such element, or not an object | `Cannot read private field '#x' of a value that does not have it` |
| write: the same | `Cannot write private field '#x' of a value that does not have it` |
| `in`: right side is not an object | `The right side of 'in' after a private name is not an object` |
| field added twice | `Cannot add private field '#x' to the same object twice` |
| host refusal | `Cannot add a private member to a Window or Location object` |
| method or accessor name | `private methods are not supported yet` |

### §4.5 Collection

- `trace_work_list` gets `&[Option<Box<PrivateElements>>]`. In the loop, after the object's prototype and storage, it
  marks the keys and values of that object's slot through a helper in `vm/private_elements.rs`. It must be in the loop:
  a value can lead to an object that has elements.
- `sweep_objects` gets the column as `&mut` and clears the slot where it frees the object. An empty column costs one
  length test per freed object.
- The column has 8 bytes per object index once one element exists, also for objects without elements. That growth is not
  charged to `gc_bytes_since_last`: it is bounded by the arena, whose objects are charged.
- Wrappers of nodes are strong roots and `Vm::unbind` keeps them, so their elements live as long as the entity.

## §5. Speed

Method and limits: U §4.8. Release builds of the merge base and of this head, alternately 11 times each on one machine
under the build lock; medians of milliseconds and of instructions (`/usr/bin/time -l`). The bench driver is a temporary
example that binds a small document, runs a file twice and prints the time of the second run. It is not committed. S1–S5
run on both builds (L1, ≤ 1.02). S6–S9 run on this head only, against the public loop named (L2, L3). S10 runs on both
builds: marking and sweeping look at the column for every object, so a collection without private elements may take at
most 1.05 times as long.

```js
// S1 public field read
class A$ { a=1; b=2; c=3; d=4; sum(n){ let t=0; for (let i=0;i<n;i++) t+=this.d; return t } } new A$().sum(2e7);
// S2 public field write
class A$ { a=1; b=2; c=3; d=4; put(n){ for (let i=0;i<n;i++) this.d=i } } new A$().put(2e7);
// S3 property read and write on a plain object
const o$={a:1,b:2}; let t$=0; for (let i=0;i<2e7;i++) { o$.a=i; t$+=o$.b }
// S4 calls of a method and of a function
class A$ { f(x){ return x } } const a$=new A$(); function g$(x){ return x } for (let i=0;i<5e6;i++) { a$.f(i); g$(i) }
// S5 new with public fields only
class A$ { a=1; b=2; c=3; d=4; e=5; f=6; g=7; h=8 } for (let i=0;i<1e6;i++) new A$();
// S6 private field read, against S1: <= 1.5
class A$ { #a=1; #b=2; #c=3; #d=4; sum(n){ let t=0; for (let i=0;i<n;i++) t+=this.#d; return t } } new A$().sum(2e7);
// S7 private field write, against S2: <= 1.5
class A$ { #a=1; #b=2; #c=3; #d=4; put(n){ for (let i=0;i<n;i++) this.#d=i } } new A$().put(2e7);
// S8 new with 8 private fields, against S5: <= 1.5
class A$ { #a=1; #b=2; #c=3; #d=4; #e=5; #f=6; #g=7; #h=8 } for (let i=0;i<1e6;i++) new A$();
// S9 the last of 16 private fields, against S1: <= 2.0
class A$ { #a=1; #b=2; #c=3; #d=4; #e=5; #f=6; #g=7; #h=8; #i=9; #j=10; #k=11; #l=12; #m=13; #n=14; #o=15; #p=16;
  sum(n){ let t=0; for (let i=0;i<n;i++) t+=this.#p; return t } } new A$().sum(2e7);
// S10 collections with many live objects and none with a private element, both builds: <= 1.05
const k$=[]; for (let i=0;i<3e5;i++) k$.push({a:{b:i}}); for (let i=0;i<5e6;i++) ({a:i});
```

The driver replaces `$` by the number of the run, because it runs a file twice. It writes `n` smaller if a run takes more
than two seconds, the same for both sides. What a private read costs
more than a public one: a second instruction (`Op::GetUpvalue` for the name) and the scan. What it saves: the shape
test. If S6, S7 or S9 fails, the remedy is the one of U §4.8, in this PR: an index hint per site, valid when the element
at that index has the key. If S8 fails, first reserve room for the element count at the first add. L2 and L3 are kept or
changed, with the numbers, after the first measurement; the PR does not land over a limit.

## §6. Tests

New files: `vm/tests/tests_class_private_host.rs` (T1–T9), `vm/tests/tests_class_private_fields.rs` (T10–T46),
`vm/tests/tests_class_private_gc.rs` (T47–T54). Compared with the test262 feature groups `class-fields-private`,
`class-static-fields-private`, `class-fields-private-in` and `optional-chaining`; the repository has no runner for them.
Each invisibility test reads the element back from the same object, because the absence alone is green today. In the
table, `X` is `class X extends HTMLElement { #s = 1; get(){ return this.#s } set(v){ this.#s = v } }`.

| # | Name | Script | Expected, and why |
|---|---|---|---|
| T1 | created_element_has_its_private_fields | `define('x-a', X)`; `new X().get()`, `document.createElement('x-a').get()` | 1, 1 (HTML §3.2.3; ECMA-262 §13.3.7.1 step 12) |
| T2 | parsed_then_upgraded_element | `<x-a>` in `innerHTML`, then `define`; `connectedCallback(){ seen = this.#s }` | `el.get()` 1, `seen` 1, same wrapper (HTML §4.13.5 step 11.3) |
| T3 | private_state_in_an_event_listener | constructor adds `click` listener `() => this.#s++`; two `dispatchEvent` | `get()` 3 (§13.4.2.1) |
| T4 | private_state_survives_turns_and_collection | set to an object, drop all references, `unbind`, collect, bind, query the element | the same object |
| T5 | throwing_initializer_fails_the_upgrade | `#a = 1; #b = (() => { throw 1 })(); static read(o){ return [#a in o, #b in o] }`; define | state Failed; `[true,false]` (§7.3.33 step 4) |
| T6 | failed_element_is_not_upgraded_again | T5, then `customElements.upgrade(el)` and re-insertion; count constructor runs | 1 run, no TypeError (HTML §4.13.5 step 1) |
| T7 | window_and_location_refuse_a_field | `class B { constructor(o){ return o } } class D extends B { #x = 1; static has(o){ return #x in o } }`; `new D(window)`, `new D(location)` | TypeError each; `D.has` false (HTML §8.1.6.1) |
| T8 | remote_window_refuses_a_field | T7 with `parent` and routes as in `tests_post_message.rs` | TypeError; `D.has(parent)` false |
| T9 | worker_scope_accepts_a_field | T7 in `Vm::new_worker` with `self`, `self.location` | no throw; `D.has` true |
| T10 | read_write_basic | `class A { #x = 1; m(){ this.#x = 2; return this.#x } } new A().m()` | 2 |
| T11 | parameter_with_the_same_letters | `class A { #x = 1; m(x){ return [x, this.#x].join() } } new A().m(5)` | `5,1` (§12.7) |
| T12 | field_without_initializer | `class A { #x; m(){ return this.#x } has(){ return #x in this } }` | undefined, true (§7.3.32 step 4) |
| T13 | every_write_form | table: `=`, 12 arithmetic forms, `&&=` `||=` `??=` taken and not taken; receiver `f().#x` with a counter | spec value, receiver evaluated once (§13.15.2) |
| T14 | updates | `o.#x++`, `++o.#x`, `--`, each also `(o.#x)++`, a BigInt, an object with `valueOf`; receiver `f()` | postfix gives the old numeric value, prefix the new; one evaluation of `f` |
| T15 | parenthesized_public_updates | `var x=1; (x)++; x`, `var a=[1]; (a[0])++; a[0]` | 2, 2 (§13.4.2.1) |
| T16 | destructuring_and_loop_heads | `[this.#x] = [7]`, `({a: this.#x} = {a: 8})`, `({...this.#x} = o)`, `for (this.#x of [1,2]);`, `for (this.#x in {k:1});` | 7, 8, a copy, 2, `k` (§13.15.5.2, §14.7.5.7) |
| T17 | calls | `#f = function(){ return this }`; `o.#f() === o`, `o?.#f() === o`, `new o.#C()` | true; `this` is `o` (§13.3.6.1) |
| T18 | optional_chains | `n?.#x` with `n` null; `o?.#x`, `o?.a.#x`, `o.#f?.()`, `n?.#f().z` | undefined; values; undefined (§13.3.9.2) |
| T19 | missing_element_throws | read, write, `+=`, `++`, call on `{}`, `null`, `undefined`, `1`, `''`, `Object.create(instance)` | TypeError, the messages of §4.4 (§7.3.30 step 2) |
| T20 | write_evaluates_the_right_side_first | `({}).#x = (log.push('r'), 1)` inside the class | `r` logged, then TypeError (§13.15.2, §7.3.31 step 2) |
| T21 | in_operator | `#x in o` for an instance, `{}`, `Object.create(instance)`; `1`, `null` | true, false, false; TypeError (§13.10.1 step 4) |
| T22 | in_operator_precedence | `#x in this < 2`, `false == #x in {}`, `#x in o in {true:1}` | true, true, true (§13.10) |
| T23 | two_evaluations_two_names | `f = () => class { #x = 1; static read(o){ return o.#x } }`; `A.read(new B())` | TypeError; `A.read(new A())` 1 (§15.7.14 step 6) |
| T24 | class_in_a_loop | three classes from one loop body, all pairs | only the same index reads (§6.2.12) |
| T25 | inner_class_hides | inner and outer `#x`; the inner reads its own, and the outer's through an outer method | both values (§9.2.1.2) |
| T26 | inner_functions | an arrow, a nested function, a generator, an async function and a static block in a class read `#x` | the values |
| T27 | computed_key_captures | `let read; class C { [(read = o => o.#x, 'k')](){} #x = 4 } read(new C())` | 4 (§15.7.14 steps 13, 26) |
| T27a | computed_key_uses_the_name_at_once | `let seen; class C { [(seen = #x in {}, 'k')](){} #x = 4 }` | `seen` is false: the name exists when the key is evaluated. The disassembly of T45 has all of `NewPrivateName` before the constructor's `Closure` |
| T28 | heritage_and_constructor | class with `#x`, whose method makes `class I extends (r = o => o.#x, B) { #x = 2; constructor(){ super(); this.v = this.#x } }` | `v` 2; `r(outer)` the outer value; `r(new I())` TypeError (§15.7.14 step 8) |
| T29 | invisible | `Object.keys`, `Object.getOwnPropertyNames`, `Object.getOwnPropertySymbols`, `JSON.stringify`, spread, `Object.assign`, `for-in`, `'#x' in o`, `'x' in o`, `structuredClone` | absent; then the field is read |
| T30 | frozen_and_other_objects | `Object.freeze(this)`, then `this.#x = 2`; a field added to an array, a function, a frozen object | works (§7.3.27) |
| T31 | order_with_public_fields | `a = log(1); #b = log(2); [k] = log(3); #c = log(4)` | 1,2,3,4 after the key (§7.3.33 step 4) |
| T32 | throw_in_the_middle | the third of five throws; `#n in o` for each | two true, three false |
| T33 | same_object_twice | `new D(o); new D(o)` with `D` of T7 | second: TypeError; the value of the first stays (§7.3.27 step 3) |
| T34 | derived_classes | explicit and default constructor; `super()` in an arrow; `this.#x` before `super()` | 1, 1, 1; ReferenceError |
| T35 | initializer_reads_an_earlier_field | `#a = 1; #b = this.#a + 1`; and the reverse order | 2; TypeError |
| T36 | static_fields | `static #x = 1; static #y; static { v = C.#x }`; a subclass as receiver | 1; undefined; TypeError (§15.7.14 step 32) |
| T37 | names_of_functions | `#f = () => {}`, `static #g = function(){}`, `#h = class {}`; `.name` | `#f`, `#g`, `#h` (§10.2.9 step 3) |
| T38 | undeclared_names | table of the six productions of §15.7.7, each in code that never runs; a sibling class; after the class; a name of an inner class; the heritage; a computed key; in a module; at the left end of a chain that is longer than `MAX_NESTING_DEPTH`, in a method, in a private method and in a tag of a template | SyntaxError when compiled (§16.1.1, §16.2.1.1) |
| T38a | the_parser_and_the_scopes_agree | for each source of T38 and T39 and each kind of member: the names that the parser accepts in a body, and the bindings of its ClassBody scope | equal; no accepted source ends in the `CompileError` of §4.2 |
| T39 | declared_names_are_accepted | the same table with a declaration, also in a nested class and declared after the use | compiles |
| T40 | refused_methods | each of read, call, write, update, `in`, destructuring for `#m`, `get #a`, `set #a`, static or not | TypeError `private methods are not supported yet`; the receiver was evaluated; code that is not reached does not throw |
| T41 | no_public_property | `class C { #m(){} get #a(){ return 1 } static #s = 1 }` | `m`, `a`, `s`, `#m` are neither on `C` nor on its prototype |
| T42 | kept_for_pr_3 | `delete o.#x` is true and the field stays; `({#a:1})` has the key `#a` | `delete`: today's result; the key is `a` today and `#a` from here on; the comment names PR 3 |
| T43 | lexer | `#1`, `#`, `# x`, `#\u0031`, `#\u{61}` equals `#a`, `#ab`; the atom is `#ab` | errors for the first four (§12.7) |
| T44 | deep_nesting | a private reference below the nesting limit, of a declared name; `#x = this.#x.a.a…`, a long chain, on a thread with a small stack | the value; ResourceLimit for the chain, no panic, and the VM goes on (undeclared names: T38) |
| T45 | name_never_leaves | text of every message of §4.4; the disassembly of a class; Debug of the cell's `JsValue`; `op_set_function_name` | only `#x` or an id; no `StringId` of the value; internal error for a wrong operand |
| T46 | stack_balance | each form of T13–T18 and `delete o.#x` in the harness of `tests_member_reference.rs`, taken and short path | balanced |
| T47 | name_kept_by_an_element | `D` of T7 adds its field to a plain `o`; record the key's id in Rust; drop the classes and every function that names `#x`, keep only `o`; collect | the cell with that id is alive and the element is unchanged. A closure that reads the field would keep the name itself |
| T48 | reused_id_is_clean | free an instance, collect, allocate until its id is used again | the slot is empty; `in` false |
| T49 | value_only_reachable_through_a_field | `this.#x = {}`; collect | the object is alive |
| T50 | chain_of_private_values | a → `#n` → b → `#n` → c; collect | all alive (the marking is in the loop) |
| T51 | dropped_class_is_freed | cycle of class, closure, name, `static #self = C`; collect | all slots are free |
| T52 | generator_suspended_on_a_write | `*g(){ this.#x = yield }`, drop the instance's other references, collect, resume; the same with `await` in an async method, and with a receiver that only the saved stack holds (`new G().#x = yield` in a static method) | written, no crash |
| T53 | collect_while_constructing | `arm_gc_at_alloc` at each allocation of evaluation and `new` | same result |
| T54 | elements_are_charged | read `gc_bytes_since_last` around one add | grows by the size of the element |

**Existing tests that change.** Each states today's behaviour.

| File | Change |
|---|---|
| `vm/tests/tests_member_compound_assign.rs` | `private_name_assign_is_rejected_not_a_panic_and_not_silent` and the row that follows it: values instead of throws; the `for` heads near line 376; `update_expressions_share_the_assignment_admissibility_gate`: drop `this.#x`, `(x)++`, `(a[0])++` |
| `vm/tests/tests_destructuring_refusal.rs` | drop three private rows near line 94 |
| `vm/tests/tests_assignment_targets.rs` | `a_head_with_no_store_yet_throws_when_it_is_assigned`: drop the private row |
| `vm/tests/tests_member_reference.rs` | `private_member_forms` and the chain rows use undeclared names: move them into a class; new disassembly for `delete this.#x` |
| `vm/tests/tests_class_instance_fields.rs` | P1 near line 513 turns green |
| `vm/tests/tests_platform_object_census/event_target.rs` | near line 48: `y.id()` is 7 |
| `vm/tests/tests_operand_stack.rs` | `#p in v` needs a declaring class |
| `vm/tests/tests_class_static_elements.rs` | near line 245: comments only |
| `scope/tests.rs` | `computed_class_key_is_visited_in_the_class_scope`: the parent is ClassBody, its parent the Block that binds `C` |
| `compiler/resolve.rs` | `the_marked_bindings_are_the_captured_ones`: remove the exception for private fields, add sources with them; no private method until PR 2 |
| `lexer/tests.rs`, `parser/function_tests.rs` | sources with an undeclared name get a declaration; atoms with `#`; one comment |
| `compiler/bytecode_pins/*.txt` | the three entries with `extends <expr>`: the heritage comes before the constructor's `Closure` (§4.3) |

**`parser/grammar_tests/defects.rs`.**

| Rows | In this PR |
|---|---|
| `super.#a`; `delete this.a.#b` without a declaration; the seven rows of the last group (undeclared and misplaced names) | SyntaxError: remove; the group and its slot `#11-vm-private-name-early-errors` are done |
| `{#a: 1}`; `{#a(){}}`; the three `delete` rows with a declared `#x` | stay, for PR 3 |
| `get #a` with `static set #a` | stays, for PR 2 |
| add to the refused table in `parser/grammar_tests/expressions.rs` | `super.#a` with a declared `#a`; `1 + #a in o`, `!#a in o`, `a < #a in o` with a declared `#a`; `this.#1` |

**Mutations.** Each must turn the named test red.

| Mutation | Test |
|---|---|
| key the store by spelling | T23 |
| bind the names in the class's Block scope | T28 |
| no `Op::FreshLocal` for a name | T24 |
| make the names, or only store them, after the first element | T27a |
| closure of the constructor before the names | T27a (disassembly) |
| private fields before, or after, all public ones | T31 |
| no present check | T33 |
| no host refusal, or one that also hits workers | T7, T9 |
| no clear in the sweep | T48 |
| no trace of keys / of values / outside the loop | T47 / T49 / T50 |
| a missing element reads as undefined | T19 |
| the parser counts the heritage as part of the body / drops what a body does not declare | T38 |
| no unwritten reference for a field without initializer | T12 |
| right side of `#x in` at `Bp::RELATIONAL` | T22 |
| `emit_delete` pops one | T42, T46 |

## §7. Files and lines

| File | Lines |
|---|---|
| `ast.rs`, `lexer/ident.rs`, `atom.rs`, `parser/function.rs`, `parser/expr.rs`, `parser/primary.rs`, `parser/mod.rs` | 8, 20, 3, 18, 15, 11, 18 |
| `scope/mod.rs`, `scope/visitor.rs` | 50, 65 |
| `compiler/expr_class.rs`, `compiler/expr_class_field.rs`, `compiler/expr_member.rs` | 80, 60, 75 |
| `compiler/expr_assign.rs`, `compiler/expr_ops.rs`, `compiler/expr.rs`, `compiler/function.rs`, `compiler/resolve.rs` | 20, 35, 12, 3, 5 |
| `bytecode/opcode.rs`, `bytecode/opcode_numbers.rs`, `bytecode/disasm.rs` | 45, 8, 5 |
| `vm/private_elements.rs` (NEW) | 230 |
| `vm/dispatch.rs`, `vm/dispatch_objects.rs`, `vm/instance_elements.rs`, `vm/object_kind.rs`, `vm/mod.rs`, `vm/init.rs` | 25, 30, 4, 8, 8, 1 |
| `vm/gc/trace.rs`, `vm/gc/sweep.rs`, `vm/gc/collect.rs` | 8, 8, 4 |
| `vm/host/location.rs`, `vm/host/serialized_value/classify.rs` | 8, 2 |
| **Sum without tests** | **892** |
| Tests: host 180, fields 480, GC 170, changes in existing tests 120 | 950 |

**Files over 1,000 lines**: U §5. `vm/object_kind.rs` (1,655) gets one variant and its comment. The enum is one type and
cannot be cut; the payload types around it could move, but this PR touches none of them, so no split comes first.
`tests_custom_elements.rs` has 1,034, so T1–T6 are in a new file.

**Seam if the PR grows past 900.** First a PR with `lexer/`, `atom.rs`, `parser/`, `scope/` and the two `in_scope` calls
of `compile_class` (about 230 lines, T38, T39, T43, and T11 and T22 as tests of bindings and of the parsed tree; their
values are tested in the rest): all early errors, no run-time change for a valid script.
It stands alone and ends `#11-vm-private-name-early-errors`. The rest cannot be cut (U §5). The plan is not to cut.

**Commits**: (1) lexer and parser, (2) scope, (3) ops, storage, GC, (4) compiler, deletions, tests, (5) documents.

## §8. Documents and comments due in this PR

U §6 has the list; the rows marked PR 1 are: `docs/plans/2026-07-vm-p4-slice-plan.md` rows 5, 2ab (fields), 2b;
`docs/plans/2026-12-vm-class-instance-fields.md` §4.5 and P1; `docs/plans/2026-12-vm-class-name-and-static-elements.md`
§2 item 3; `docs/plans/2026-12-vm-destructuring-assignment.md` §3 and its table. The slice plan also receives three
tests this PR cannot write: row 4a, a private member as the tag calls it with the object as `this` (§13.3.11.1,
§13.3.6.2); row 10b, a Proxy of an instance has none of its private elements, can get its own, and no trap runs; row
10a, `Reflect.ownKeys` does not show them. After an edit of the slice plan run the VM P4 family checker (`CLAUDE.md`,
Workflow). Comments: the docs of `Field::Private`, `emit_definition`, `set_instance_elements`,
`visit_instance_initializers` ("a private field's initializer is visited for its early errors"),
`op_initialize_fields` ("public"), `compile_update_expr`, `Op::DefineGetter` (bit 1). No slot name appears in a
message.

## §9. Not checked

- Nothing was compiled, run or measured. The line numbers "near" are from reading.
- The cost of the scan against a warm inline cache is an expectation, not a number.
- The names of the test262 feature groups are from memory; there is no copy in the repository.
- Whether `trace_work_list` needs a lint allowance for one more argument.
