# VM P4 umbrella 5 — private names in classes

Written 2026-12-30 at a30be9f5e. File names are relative to `crates/script/elidex-js/src` unless they start with
`docs/` or `.claude/`. This is an umbrella plan: it fixes the design and the split, and each PR below gets its own
plan and its own review before any code. No cargo command was run for this memo: "read" below means the code was
read at a30be9f5e, and nothing is marked "run". What was not checked is listed in §9. Corrected 2026-12-30 after
the independent plan review and the rulings on it (§8).

**Goal.** `class A { #x = 1; m() { this.#x = 2; return this.#x } }` and every other use of a private name behave as
ECMA-262 says. The page-level reason: a script that assigns to a private field stops today at the TypeError
`assignment to a private name is not yet supported`, so the first PR is field read and write.

## §0. What happens today (read)

| Form | Today | Class |
|---|---|---|
| `#x = e` (instance field) | not defined; `e` never runs (`set_instance_elements` skips it) | silent wrong |
| `static #x = e` | `e` runs; the value is a public property `x` of the class (`emit_definition`) | silent wrong, and `C.x` leaks it |
| `#m(){}`, `get #m(){}`, `set #m(v){}`, static or not | a public property `m` on the prototype or the class (`compile_class`, `op_define_accessor` with flag bit 1) | silent wrong, and it can replace a public `m` |
| read `o.#x`, `o?.#x`, `f().#x` | `Op::GetPrivate` pops the object and pushes undefined, for any receiver, `null` too | silent wrong |
| call `o.#m()` | the read gives undefined, so the call throws "not a function" | loud, wrong reason |
| write `o.#x = v`, `+=`, `&&=` `||=` `??=`, `++` `--`, a destructuring target, a `for-in` / `for-of` head | TypeError where it runs (`unsupported_member_target`) | refused |
| `#x in o` | `Op::PrivateIn` pushes false; no TypeError when `o` is not an object | silent wrong |
| `delete o.#x` | true (`emit_delete` of `MemberRef`) | silent wrong; the spec makes it an early error |
| undeclared `#x`, `#x` outside a class, `#x` in ClassHeritage | accepted (`parser/grammar_tests/defects.rs` records it) | silent wrong; early error in the spec |
| `{ #a: 1 }`, `{ #a(){} }`, `#a in #a in o`, `super.#a`, `#1` | accepted; the object key becomes `a` (`constant_key`) | silent wrong; the grammar derives none of them |
| `#x in a < b` | parsed as `#x in (a < b)` (`parse_prefix` reads the right side at `Bp::RELATIONAL`) | silent wrong; the right side is a ShiftExpression (§13.10) |
| `m(x){ return [x, this.#x] }` | the atom of `#x` has no `#`, so it equals the atom of the parameter `x` | harmless until names are bindings; PR 1 changes the atom |
| duplicate `#x`, `#constructor` | SyntaxError (`check_private_name_dup`, `parse_class_member`) | correct |
| `get #a(){}` with `static set #a(v){}` | accepted | early error in the spec |
| two evaluations of one class text, nested classes | no identity at all: the ops carry the spelling | silent wrong |

No form works. The writes are the only ones that are refused; every read is a silent wrong value.

## §1. Decisions

| # | Decision | Basis |
|---|---|---|
| D1 | A Private Name is a heap cell, `ObjectKind::PrivateName` (NEW), made once per evaluation of the class | spec: §6.2.12 "globally unique", §15.7.14 step 6.a |
| D2 | **Carrier**: the name is the value of a binding in a scope of the class body. Functions reach it by the capture that every other binding uses | design principle: One issue, one way (§4.1) |
| D3 | **Storage**: one column in the VM, parallel to the object arena, indexed by `ObjectId`. No reflection path reads it | design principle: security by structure; cost (§4.2) |
| D4 | Fields are stored per name. Methods and accessors are stored as one brand per class and kind (instance, static) | spec: the Note of §15.7.14 allows it and says why fields cannot (§4.5) |
| D5 | **Initialization** uses the record and the op that public fields have: `InstanceElements`, `Op::InitializeFields`. No second start point | design principle: One issue, one way (§4.4) |
| D6 | An undeclared name is found by the parser, which passes the names of a class body outwards at its end | spec: §15.7.7; the parser reads every reference once, however deep it is and whether or not its code is compiled (§4.6) |
| D7 | Three PRs, cut by element kind and by error class, not by axis (§5) | §2: the three axes meet in one statement |
| D8 | Speed limits are set here and measured in each PR; a PR over a limit does not land (§4.8) | measurement, in the PR |

## §2. Coupled invariants

- **I1 identity.** One name per declared spelling per evaluation of the class (§15.7.14 step 6.a). An inner class's
  name hides an outer one of the same spelling (§9.2.1.2). ClassHeritage sees the outer names only (step 8.b).
- **I2 storage.** `[[PrivateElements]]` of any object, ordinary or exotic, extensible or frozen (§7.3.27 has no
  extensibility test). Never a property: no own key, no descriptor, no trap, no clone.
- **I3 initialization.** Brands before fields, fields in source order with the public ones, stop at the first
  throw (§7.3.33). Adding a name twice throws (§7.3.27 step 3, §7.3.28 step 4). Static: step 31 before step 32.
- **I4 references.** Every form that reads or writes through a member reference takes the private branch of
  GetValue / PutValue (§6.2.5.5 step 3.b, §6.2.5.6 step 3.b); a primitive base goes through ToObject first.
- **I5 collection.** Names, element values, method closures and the record are traced; a freed object's elements
  go with it; a reused `ObjectId` starts with none.
- **I6 early errors.** A script with an invalid private name does not run at all (§16.1.1, §16.2.1.1).
- **I7 speed.** Code without private names does not get slower; field access stays near public field access.

| Pair | Where they meet | How it holds |
|---|---|---|
| I1 × I2 | the key of an element | the key is the `ObjectId` of the name cell; it is not a `PropertyKey`, which has two variants, string and symbol |
| I1 × I3 | the instance initializer runs long after the class was evaluated | it is a closure made in the class body scope, so it captured the cells of that evaluation |
| I1 × I5 | a name must live as long as a closure or an element can use it | the cell is an object: binding cells and element keys are ordinary edges (§4.7) |
| I1 × I6 | "declared" must mean one thing at compile time and at run time | the parser accepts a reference only inside the body that declares it; the search of the compiler goes through the same bodies from the inside out |
| I1 × loop | a class in a loop is evaluated again in the same frame | `emit_scope_entry` emits `Op::FreshLocal` for the bindings, as for the class's own name |
| I2 × I3 | the base constructor may return any object | the column has a slot for every `ObjectId`, whatever its kind |
| I2 × I4 | `o.#x` with `o` a Proxy or a host wrapper | the element is on that very object; no trap and no forwarding (§7.3.26 reads `obj` itself) |
| I2 × I5 | a slot that outlives its object | `sweep_objects` clears the slot where it frees the object: one place frees |
| I2 × I7 | every object pays for the store | the column is empty until a first private element exists; from then on it has 8 bytes for every object index |
| I3 × I4 | a field initializer calls a private method of `this` | the brand is added before the initializer function is called |
| I3 × I5 | a collection runs between two fields | receiver and initializer are on the VM stack (`op_initialize_fields`); added elements are in the column |
| I3 × exceptions | the third of five fields throws | two are added and stay; the rest are not (spec: an object may have a proper subset of the fields) |
| I4 × I6 | the compiler meets a name it cannot resolve | it cannot: the analysis has already refused the script |
| I4 × I3 | `this.#x = 1` in a derived constructor before `super()` | reading `this` throws first; no private op runs |
| I7 × I4 | the name is loaded and then used: two instructions | limit and remedy in §4.8 |

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §6.2.12 | — | a name is unique and has a description | `Op::NewPrivateName` (NEW), `ObjectKind::PrivateName` (NEW) | ✓ | no |
| ECMA-262 §9.2.1.1 | 1–2 | new environment per evaluation, outer link | `ScopeKind::ClassBody` (NEW), `emit_scope_entry` | ✓ | no |
| ECMA-262 §9.2.1.2 | 1–5 | found here, else outward | `resolve_identifier` with the `#x` atom | ✓ | no |
| ECMA-262 §6.2.5.9 | 1–4 | reference with the resolved name | `MemberRef::Private` | ✓ | yes |
| ECMA-262 §6.2.5.5 | 3.a–3.b | ToObject, then PrivateGet | `Op::GetPrivate` | ✓ | yes |
| ECMA-262 §6.2.5.6 | 3.a–3.b | ToObject, then PrivateSet | `Op::SetPrivate` | ✓ | yes |
| ECMA-262 §7.3.26 | 1–2 | found, empty | `VmInner::private_element` (NEW) | ✓ | yes |
| ECMA-262 §7.3.27 | 1–5 | host test, present → TypeError, append | `Op::DefinePrivateField` (NEW) | ✓ | yes |
| ECMA-262 §7.3.28 | 1–6 | host test, present → TypeError, append | `Op::AddPrivateBrand` (NEW), `op_initialize_fields` | ✓ (PR 2) | yes |
| ECMA-262 §7.3.29 | — | host decides | `VmInner::can_add_private_element` (NEW), PR 1 | ✓ | yes |
| ECMA-262 §7.3.30 | 1–7 | empty, field, method, accessor with and without getter | `Op::GetPrivate`; PR 2: brand test, then the binding | ✓ | yes |
| ECMA-262 §7.3.31 | 1–6 | empty, method, field, accessor with and without setter | `Op::SetPrivate`; PR 2: brand test, then call or TypeError | ✓ | yes |
| ECMA-262 §7.3.32 | 1–7 | initializer or none; private or public name | the initializer function, `define_static_field` | ✓ | yes |
| ECMA-262 §7.3.33 | 1–5 | methods first, then fields in order | `op_initialize_fields` | ✓ | yes |
| ECMA-262 §10.2.8 | 2 | a private method is returned, not defined | `compile_class`, PR 2 | ✓ | no |
| ECMA-262 §10.2.9 | 3 | a private name names a function by its description | `compile_field_value`, `set_function_name` | ✓ | no |
| ECMA-262 §13.10.1 | 1–9 of `PrivateIdentifier in` | not an object → TypeError; found; not found | `Op::PrivateIn`; `parse_prefix` (precedence, PR 1) | ✓ | yes |
| ECMA-262 §13.3.9.2 | `?. #x`, `chain . #x` | private reference on the chain's value | `compile_optional_chain` through `MemberRef::emit_get` | ✓ | yes |
| ECMA-262 §13.5.1.1 | bullet 1, 2 | four private forms, and each in parentheses | parser, PR 3 | ✓ | no |
| ECMA-262 §15.4.5 | get 9, set 8 | private accessor halves | `compile_class`, PR 2 | ✓ | no |
| ECMA-262 §15.7.1 | ClassBody bullet 2; `#constructor` | duplicates; a getter and setter pair must agree in `static` | `check_private_name_dup`, PR 2 | ✓ | no |
| ECMA-262 §15.7.7 | all six listed productions | name in `names` or not | `resolve_private_references` (NEW, parser), PR 1 | ✓ | no |
| ECMA-262 §15.7.8 | — | the names a class body binds | `visit_class` (NEW pre-pass) | ✓ | no |
| ECMA-262 §15.7.10 | 1–4 | private name; initializer or none | `set_instance_elements`, `define_static_field` | ✓ (2.f home object: §6) | yes |
| ECMA-262 §15.7.13 | — | field, method, static block, empty | `compile_class` | ✓ | no |
| ECMA-262 §15.7.14 | 4–6, 8.b, 13, 26.c, 26.e, 29–33 | names made; heritage outside; elements inside; pairs combined; statics in order | `compile_class` | ✓ | yes |
| ECMA-262 §16.1.1 | AllPrivateIdentifiersValid bullet | invalid → SyntaxError | the end of the program in the parser | ✓ | no |
| ECMA-262 §16.2.1.1 | AllPrivateIdentifiersValid bullet | invalid → SyntaxError | the end of the program in the parser | ✓ | no |
| ECMA-262 §10.2.2 | 6.b | base constructor initializes | `Op::InitializeFields` before the parameters | ✓ | yes |
| ECMA-262 §13.3.7.1 | 12 | derived constructor initializes after `super()` | `Op::InitializeFields` after `Op::SuperCall` | ✓ | yes |
| ECMA-262 §20.2.1.1.1 | 28 | a dynamic function has no private environment | none here: `#11-vm-function-constructor-global` (§4.1) | ✓ | yes |
| ECMA-262 §12.7 | PrivateIdentifier | `#` and an IdentifierName: the first character is an IdentifierStart | `lex_private_identifier`, PR 1 | ✓ | no |
| ECMA-262 §13.4.2.1 | 1–6 | the reference is evaluated once; also §13.4.3.1, §13.4.4.1, §13.4.5.1 | `compile_update_expr`, PR 1 | ✓ | yes |
| WHATWG HTML §8.1.6.1 | 1–2 | WindowProxy or Location → TypeError | `VmInner::can_add_private_element` (NEW): fields PR 1, brands PR 2 | ✓ | yes |

**Breadth**: 2 specs, 34 rows (the table above, counted by the preflight). **Split decision**: split, into the three PRs
of §5.

### §3.1 User-input touch audit

Script decides: the receiver of every private op (any value), the object a base constructor returns, the value
stored, and how often a class is evaluated. Script never decides a name: no value that script can hold is a
Private Name, and the operand that carries one is loaded from a binding that no identifier can spell.
`Op::GetPrivate`, `Op::SetPrivate`, `Op::PrivateIn` and `Op::DefinePrivateField` (NEW) must each check that the
receiver is an object before they index the column, and treat a name operand that is not a `PrivateName` cell as an
internal error. Adjacent code that changes exposure: `op_define_accessor` loses its unchecked `write_own_property`
branch (PR 1), which today lets a private accessor overwrite a non-configurable public property.

## §4. Design

### §4.1 Identity: where a name lives (axis 1)

Today `lex_private_identifier` drops the `#`. PR 1 makes it keep the `#` in the atom, after it has checked the first
character, so the atom is the StringValue of the spec and the description of the name, and it can never equal an
identifier's atom. The comparison with `constructor` in `parse_class_member` and the `#` that `compile_field_value`
adds change with it. `visit_class` pushes one more scope,
`ScopeKind::ClassBody` (NEW), after it has visited ClassHeritage, and binds every name of §15.7.8 in it with
`BindingKind::PrivateName` (NEW) before it visits an element. A reference (`MemberProp::PrivateIdentifier`,
`ExprKind::PrivateIn`) is recorded with `record_reference`, as an identifier is, so the capture mark is right. So is
each name that a function reads without a reference in the source: the initializer function reads the name of every
private field it defines, also of a field without an initializer (PR 1), and in PR 2 every use of a method or accessor
reads the brand's and the closure's binding.
`compile_class` enters that scope with `in_scope`; `emit_scope_entry` emits `Op::FreshLocal` for each binding, then
the class emits, for each name, `Op::NewPrivateName` (NEW) (`[ -- name]`), `Op::SetLocal`, `Op::InitLocal` and
`Op::Pop` (`InitLocal` alone only ends the dead zone). From there on a use of `#x`
is `resolve_identifier` plus the ordinary load of a local or an upvalue. The heritage expression is evaluated before
the scope is entered, and the constructor's closure is made after the names, so that it captures the names of this
evaluation; today the closure comes first.

| Who needs the name | How it gets there |
|---|---|
| method, accessor, static block, field initializer | it is a function made in the class body scope: an upvalue |
| arrow or function nested in those | the same capture chain, one level more |
| computed key of an element | evaluated in the frame that evaluates the class: a local (step 13 precedes step 26) |
| ClassHeritage | visited in the outer class scope: sees outer names only (step 8.b) |
| inner class with the same spelling | its own scope is nearer: it hides the outer binding (§9.2.1.2) |
| a second evaluation of the class | `Op::FreshLocal` detached the cells of the first; its closures keep them |
| direct eval | core has none (`FrameKind` in `vm/frame.rs`); contract for its owner, `#11-vm-function-constructor-global`: it sees the names where it is called, and a name used only inside the string is captured too, and for a method or accessor that means its brand and the bindings of its functions; strict code can observe both, so this is core and not compat (§19.2.1.1, §19.2.1.4). Its parser starts with the names that are visible at the call as the declared ones |
| `new Function(...)`, indirect eval | both always fail today (`native_function_constructor` throws; no `eval`). Contract for the same owner: the text is analysed alone and sees no outer name, so an undeclared one is a SyntaxError (§20.2.1.1.1 step 28) |

| Carrier | Verdict | Why |
|---|---|---|
| **A. binding in a class body scope** | chosen | one way to reach per-evaluation state from an inner function; nothing new on a frame or a function object; a class without private names compiles to the same instructions (with `extends <expr>`, those of the heritage move before the constructor's closure); re-evaluation is solved by the op that solves it for `let` |
| B. a PrivateEnvironment record on each function object and frame, ops carry (depth, index) | rejected | a second capture path beside upvalues: every closure and every call copies one more handle, used or not (against I7); a later direct eval must thread it by hand |
| C. names on the constructor's record, reached through the frame's home class | rejected | arrows, nested functions and static blocks have no home class; the heritage rule of step 8.b needs a second lookup rule |

The spec keeps PrivateEnvironment apart from LexicalEnvironment; what it requires is which name a spelling means at
each point. A gives the same answer at every point of the first table; that table is the argument, and each of its
rows is a test in PR 1.

### §4.2 Storage: where an element lives (axis 2)

```rust
// vm/private_elements.rs (NEW)
pub(crate) struct PrivateElement { key: ObjectId, value: JsValue }   // key: a PrivateName cell
// VmInner: one slot per object index, grown on first use; empty for a VM that never adds one
pub(crate) private_elements: Vec<Option<Box<Vec<PrivateElement>>>>,
```

A field's `value` is its value. A brand's `value` is undefined and never read (§4.5). Lookup is
`VmInner::private_element` (NEW): the slot of the object, then a scan by key. Adding appends (source order).

| Store | Verdict | Why |
|---|---|---|
| **column parallel to the object arena** | chosen | invisible by structure: own keys, `in`, spread, `Object.assign`, structured clone, `freeze`, Proxy traps and descriptors read `PropertyStorage` and nothing else; no cost to an object without elements; freed with the object at the one place that frees |
| a field on `Object` | rejected | every object grows by a pointer, used or not; the struct literal is written at 320 places (verified 2026-12-30: `/usr/bin/grep -rnE '\bObject \{$' crates/script/elidex-js/src` gives 328 lines; 7 are function signatures and 1 is the type) |
| a third `PropertyKey` variant in shapes and dictionaries | rejected | invisibility would depend on a filter at every place that walks properties; "not a property by accident" becomes a review rule |
| a weak map per name | rejected | a hash on the hot path and an ephemeron pass in the collector, for the same result |

The side-store rule of `CLAUDE.md` is about state of an ECS entity, and this is an internal slot of a VM object, so the
rule does not apply (architect, 2026-12-30). The column has no lifetime of its own: it is swept with the arena. Shapes
and inline caches are untouched: a private element is in no shape, so it can neither invalidate nor be served by a
`PropertyIC`.

### §4.3 The reference forms (axis 1 × axis 2)

`MemberRef::Private` holds two operands, `[object name]`, like `MemberRef::Elem`. Its three methods get bodies and
`unsupported_member_target` loses its private arm. Assignment, compound and logical assignment, destructuring targets
and loop heads go through `compile_assign_ref`, so they work together. An update (`++`, `--`) has a path of its own,
`compile_update_expr`: PR 1 gives it a private branch that evaluates the reference once, also in parentheses.

| Op | Stack | Spec |
|---|---|---|
| `Op::GetPrivate` | `[obj name -- value]` | §6.2.5.5 3.a–3.b, §7.3.30: a base that is not an object, or has no such element → TypeError |
| `Op::SetPrivate` | `[obj name value -- value]` | §6.2.5.6 3.a–3.b, §7.3.31: same, else replace the value |
| `Op::PrivateIn` | `[obj name -- bool]` | §13.10.1: not an object → TypeError |
| `Op::DefinePrivateField` (NEW) | `[obj name value -- obj]` | §7.3.27: host refusal or present → TypeError, else append |
| `Op::GetPrivateRef` (NEW) | `[obj name -- obj name value]` | the read of a compound or logical assignment, as `Op::GetElemRef` |
| `Op::IncPrivate`, `Op::DecPrivate` (NEW) | `[obj name -- numeric]` | §13.4.2.1–§13.4.5.1, prefix flag as `Op::IncElem` |

A primitive base always throws: the wrapper ToObject makes is new, so it has no element. The messages are
VM-defined. `delete o.#x` keeps its present result, true, until PR 3 makes it the early error; the reference has two
stack slots from PR 1 on, so `emit_delete` pops two.

### §4.4 Initialization (axis 3)

One record and one op, as today. `set_instance_elements` collects the private instance fields into the same ordered list
as the public ones, so the one initializer function defines both kinds in source order (§7.3.33 step 4); a private field
is `PushThis; load name; value; DefinePrivateField; Pop`. `visit_instance_initializers` makes the scope when the class
has any instance field. `initializes_fields` in `compile_class` becomes "has an instance field or an instance private
method" (base classes only, as today). `define_static_field` emits `Op::DefinePrivateField` for `Field::Private`, in
place or in its function, with the class as receiver (§15.7.14 step 32). The `initializer` of `InstanceElements` becomes
optional and the record gains `brand: Option<ObjectId>` in PR 2; `op_initialize_fields` adds the brand, then calls the
initializer. Both start points (`Op::InitializeFields` in a base constructor, before the parameters and after the
`arguments` object, and after `Op::SuperCall` / `Op::SuperCallSpread`) stay where they are. A second initialization of
one object (a base constructor that returns the same object twice) throws at the first private element, as the spec
does.

### §4.5 Brands: methods and accessors (PR 2)

The kind of a name is fixed by its declaration, so the compiler knows it at every use: the binding carries it,
`BindingKind::PrivateName(PrivateKind)` (NEW: field, method, getter, setter, pair; PR 2 adds static or not).
An object has all of a class's instance methods and accessors or none of them: §7.3.33 step 2 adds them in one run
and the first add throws exactly when every add would (§7.3.28 steps 2–4). So the class has two more bindings, the
instance brand and the static brand (each a `PrivateName` cell, spelled so that no source can name them), and each
method or accessor half is a closure held in a binding of the class body scope, made once per evaluation (§7.3.28
Note: the value is shared).

| Use | Lowering |
|---|---|
| `o.#m`, `o.#m()` | `Op::CheckPrivateBrand` (NEW) (`[obj brand -- obj]`, TypeError if absent), then load the method's binding |
| `o.#a` (getter) | brand check, then call the getter with `o`; no getter → TypeError (§7.3.30 step 5) |
| `o.#a = v` (setter) | operands, brand check, call the setter; no setter → TypeError (§7.3.31 step 5.b) |
| `o.#m = v` | operands, then TypeError (§7.3.31 steps 2–3) |
| `#m in o` | `Op::PrivateIn` with the brand |
| instance add | `op_initialize_fields`, before the initializer (§7.3.33 steps 1–2) |
| static add | `Op::AddPrivateBrand` (NEW) on the class, after `Op::SetInstanceElements`, before the second walk (§15.7.14 step 31) |

The uniform alternative (one element per method on every instance) was rejected: every `new` would append as many
entries as the class has methods, and every use would test the kind at run time. Script cannot tell the two apart.
The public definition of private members (`emit_private_define_op`, flag bit 1 of `Op::DefineGetter` /
`Op::DefineSetter`, the `Field::Private` arm of `emit_definition`) is deleted in PR 1, not kept beside the new path.

### §4.6 Early errors

| Rule | Exists | PR |
|---|---|---|
| §15.7.7 undeclared name; name in ClassHeritage of the class that declares it; name outside any class | no | 1 (D6) |
| §15.7.1 duplicate names; `#constructor` | yes | — |
| §15.7.1 getter and setter of one name differ in `static` | no | 2 |
| `super.#a` with a declared name (§13.3.7 has no such SuperProperty); `#1` (§12.7) | no | 1 |
| `#a in #a in o`, `a << #a in o`: `#a in` is a RelationalExpression and its right side a ShiftExpression (§13.10) | no | 1 |
| §13.5.1.1 `delete` of `o.#x`, `f().#x`, `o?.#x`, `o?.a.#x`, each also in parentheses | no | 3 |
| `#x` as an object literal or pattern key (the grammar derives neither) | no | 3 |

The rule for the last column: a check or a refusal belongs to the PR that makes its form reachable for the first time.
PR 3 keeps only forms whose result after PR 1 and PR 2 is the one they have today.

### §4.7 Collection

`trace_work_list` marks, for each marked object, the keys and values of its slot. A name is reachable from the
binding cells of the class's closures and from every element keyed by it; a method closure from its binding; the
brand from `InstanceElements`, traced with the constructor. `sweep_objects` clears the slot of an object it frees,
so a reused id has no elements. An element whose name nothing else reaches stays until its object dies: a strong
edge, chosen over an ephemeron pass because an instance reaches its names through its prototype's constructor in
every ordinary case (basis: design principle, the simpler correct form; the cost is memory only).

An element on a DOM wrapper lives as long as the wrapper, as its own properties do; there is no new rule. The primary
wrapper of a node is a strong root, `Vm::unbind` keeps it (`is_primary` in `vm/lifecycle.rs`), and the sweep never
drops it (`RetainPredicate::NeverSweep`). It goes when the entity goes (`HostData::remove_wrapper`) or with the VM.

### §4.8 Speed

Method, for every PR: release builds of the merge base and of the head, the file benches run alternately 11 times
each on one machine under the build lock, medians of time and of instruction count, both in the PR text.

| # | Limit | Applies to |
|---|---|---|
| L1 | ≤ 1.02 × base | every existing work loop of the lane's file benches, a new loop of public field reads and writes on a class without private names, and a loop of `new` on that class |
| L2 | ≤ 1.5 × the same loop on a public field with a warm cache | read loop and write loop on a 4-field class; ≤ 2.0 for the last field of a 16-field class |
| L3 | ≤ 1.5 × the same class with public fields | `new C()` with 8 fields |

L1 comes from the task; L2 and L3 are set here without a measurement and are confirmed or changed, with reasons, in the
PR 1 plan. L1 is expected to hold, not free of cost: the object trace and sweep each get a length test per object,
`op_initialize_fields` and the trace of the record change in PR 2 for public fields too, and every added op changes the
dispatch match. So L1 is measured, `new` with public fields only included. If L2 fails, the remedy is fixed now: a
per-site index hint that is valid when the element at that index has the key, added in the same PR; a PR over a limit
does not land and does not ship a cache that hides a miss.

## §5. PR split

The axes cannot be cut apart: `this.#x = 2` needs the name (I1), the store (I2) and the field to exist already
(I3: §7.3.31 step 2 throws otherwise). A PR with two of the three changes nothing a script can see. The cut is by
kind of element and by class of error. Each PR is terminal and has its own plan with its own edge table.

| PR | Scope | Still refuses, loudly | Lines (prod / tests) | Plan / push |
|---|---|---|---|---|
| **1 fields** | D1–D3, §4.1–§4.4, §4.7, `PrivateKind` of §4.5; the host refusal for fields (§6.1); the rows of §4.6 marked 1; instance and static fields; read, write, compound, logical, update, call of a field's value, optional chain, `#x in o`, destructuring target, loop head; §15.7.7 | every use of a name declared as a method or accessor: TypeError where it runs ("private methods are not supported yet"), and such members are no longer defined as public properties | 870 / 950 | pushed first, then waits green for PR 2 |
| **2 brands (methods, accessors)** | §4.5, instance and static; function names (`#m`, `get #m`); the host refusal for brands | nothing private at run time | 495 / 650 | stacked on PR 1; both land on the same day |
| **3 remaining early errors** | §4.6 rows marked 3 | — | 150 / 200 | 2027-02-02 / 2027-02-08 |

**PR 1 and PR 2 are reviewed apart and land one right after the other, on the same day.** PR 1 alone would make two
programs throw that run to their end today:

- `class C { #m(){} has(o){ return #m in o } } new C().has({})` gives false today, which is also the spec's value.
- `class C { #m(){ return 1 } #x = this.#m() } new C()` makes an object today, because the initializer never runs.

A class with methods does not keep the old lowering until then: one op would have two meanings.

After PR 2, what stays silently wrong until PR 3 was already so: `delete o.#x` is true and `{ #a: 1 }` is accepted. PR 1
records both with a test that names PR 3. A getter and setter pair that differs in `static` is refused from PR 2 on:
the brands would give that form a new result.

**Files over 1,000 lines.** `vm/dispatch.rs` (1,047): arms only; it is the flat op table, not split, as the two
class plans of 2026-12 decided. `vm/mod.rs` (2,756): one field and one `mod` line; its seam, the prototype fields,
belongs to `docs/plans/2026-12-vm-interface-object-installer.md`, so no split comes first. `vm/gc/collect.rs`
(1,603): the argument lists of its calls to `sweep_objects` and `trace_work_list`; no split first for two lines.
`vm/gc/trace.rs` (983) gets one call; the marking code lives in `vm/private_elements.rs` (NEW). `scope/visitor.rs`
(828) grows by about 80 lines and stays under the limit; if the PR 1 plan finds more, the class visitors move to
their own file first, as a separate PR.

**Files of PR 1** (complete list with lines: the PR 1 plan, `docs/plans/2026-12-vm-class-private-names-pr1-fields.md`):
`lexer/ident.rs`, `parser/function.rs` (messages, `#constructor`), `scope/mod.rs`,
`scope/visitor.rs`, `compiler/expr_class.rs`, `compiler/expr_class_field.rs`, `compiler/expr_member.rs`,
`compiler/expr_assign.rs`, `compiler/expr.rs`, `compiler/function.rs`, `bytecode/opcode.rs`,
`bytecode/opcode_numbers.rs`, `bytecode/disasm.rs`, `vm/private_elements.rs` (NEW), `vm/instance_elements.rs`,
`vm/object_kind.rs`, `vm/dispatch.rs`, `vm/mod.rs`, `vm/gc/trace.rs`, `vm/gc/sweep.rs`, `vm/gc/collect.rs`,
`parser/grammar_tests/defects.rs`, `vm/tests/tests_class_private_fields.rs` (NEW),
`vm/tests/tests_class_private_gc.rs` (NEW).

## §6. Ownership with other plans

Nothing below is edited now. The PR named in the last column corrects the text when it lands.

| Text | What it says | Correction | By |
|---|---|---|---|
| `docs/plans/2026-07-vm-p4-slice-plan.md`, row 5 | private names are one umbrella with un-named children; cites the stub at `vm/dispatch.rs:1011-1026` | point to this memo; children are PR 1–3 | PR 1 |
| same, row 2ab | the private half waits for "whichever lands second" | fields: PR 1; brands before fields: PR 2 | PR 1, PR 2 |
| same, row 0ba | owns `delete this.#x` and `({ #x: 1 })` | both move to PR 3 here: the witnesses need a declared name, and the concept has one owner. If 0ba's child has started them, PR 3 drops them instead | PR 3 |
| same, row 2b | the static block's `privateEnv` argument has no carrier | the block is a function in the class body scope; no work left there for private names | PR 1 |
| same, row 3 and the home-object paragraphs (near lines 800–840) | the home object of a private method, accessor and field initializer goes to "whichever lands second" | the owner stays the child of umbrella 3 that puts `[[HomeObject]]` on the closure. In PR 2 a private method is built through `FunctionCreation::Method`, the producer public methods use, so that child covers them with no second producer. `super.x` inside a private member keeps today's refusal | PR 2 |
| `docs/plans/2026-12-vm-class-instance-fields.md` §4.5 "private", test P1 | names are passed as arguments; a list of private methods on the record | names are captured; the record gets a brand; P1 turns green | PR 1 |
| `docs/plans/2026-12-vm-class-name-and-static-elements.md` §2 item 3 | `static #x` stays a named property | ends | PR 1 |
| `docs/plans/2026-12-vm-destructuring-assignment.md` §3 and its test table | `this.#p` as a target stays unsupported | works for fields (PR 1) and setters (PR 2) | PR 1, PR 2 |
| comments: `unsupported_member_target`, `Field::Private`, `emit_definition`, `op_define_accessor`, `parser/function_tests.rs` (`private_method_span_is_the_source_text`) | "until private names are implemented" | deleted with the code they explain | PR 1, PR 2 |
| slots named in code comments: `#11-vm-class-private-fields`, `#11-vm-private-name-early-errors`, the private part of `#11-step9-class-extras` | — | closed by PR 3, PR 1 (its text is §15.7.7 only), PR 2 | — |
| `#11-vm-function-constructor-global` | owns `Function` and `eval`; `docs/plans/2026-12-vm-legacy-semantics.md` says `#11-eval-direct-vs-indirect-flag` was dropped and owns nothing | receives the contract of the two last rows of the first table of §4.1 | with this plan |

### §6.1 Custom elements and the host

- **Upgrade.** Upgrading runs the constructor on a wrapper that exists (HTML §4.13.5, upgrade an element), so
  `class X extends HTMLElement { #s = … }` puts its elements on that wrapper, after `super()`. The state is "failed"
  while the constructor runs and after it throws, so the element is not upgraded a second time, and elements added
  before a throw stay on it. A constructor that calls `new X()` before `super()`, or `super()` twice, gets
  the TypeError of the HTML element constructor (§3.2.3 there, the "already constructed marker"), before any name is
  added again. So the TypeError for adding a name twice does not
  meet a conforming upgrade.
- **Host refusal.** PR 1 is the first to add an element to an instance, so
  `class D extends B { #x }` with a `B` that returns `location` would succeed. Each PR that enables an addition brings
  the refusal: fields PR 1, brands PR 2. `VmInner::can_add_private_element` (NEW) uses the tests that exist: the global
  object of a VM whose `global_scope_kind` is Window, `VmInner::remote_window`, and the field `location_instance`. A
  worker's global object is not a WindowProxy and a `WorkerLocation` does not implement `Location`, so both accept a
  private element (HTML §8.1.6.1 step 1).

## §7. Acceptance tests (each PR plan expands its rows)

**PR 1.** First, because it is the most common form on real pages: a custom element class with private fields, made by
the parser and then upgraded, made by `createElement`, and made by `new`; its fields read in `connectedCallback`, in an
event listener, and in a later turn after a forced collection while script holds no reference to the element; an
initializer that throws during an upgrade leaves the state "failed" and the fields added so far, and a second upgrade
does not run. Every row of §0 for fields, with the spec's value. Identity: a factory that returns two classes from one
text, `A.read(new B())` throws TypeError; a class in a loop, three times; an inner class with the same spelling reads
its own and the outer's through an outer method; an arrow and a nested function inside a method; a computed key `[(read
= o => o.#x, "k")]` whose function is called after an instance exists (no instance can exist while the key is
evaluated); a class whose heritage reads an outer `#x` while its constructor uses its own `#x`. Storage: `#x` is absent
from `Object.keys`, `Reflect.ownKeys`, `getOwnPropertySymbols`, `JSON.stringify`, spread, `for-in`, `structuredClone`;
`Object.freeze(o)` then `o.#x = 2` works; a field added to an object from a base constructor that is an array, a
function, a Proxy (no trap runs) and a frozen object. A name never gets out: no instruction hands its cell to script,
and each place that turns a value into text (error messages, the disassembler, debug output) treats the cell as an
internal error or prints a fixed word, never a value of the script. Initialization: order log with public and private
fields mixed; an initializer that throws leaves the earlier fields; the same object initialized twice throws TypeError;
`static #x` read in a later static block; `class A extends B { #x = 1 }` with explicit and default constructors;
`super()` in an arrow. References: each write form of §0; `null.#x`, `(1).#x` throw TypeError; `#x in 1` throws. Early
errors: the `defects.rs` rows flip to SyntaxError, each from a script that is parsed alone (dynamic code: §4.1). Host:
adding a field to the global object, a window of another document and `location` throws TypeError and leaves no element;
in a worker, `self` and `self.location` accept one. Refusals: each use of a private method or accessor throws the PR 1
TypeError; `o.m` is undefined for `#m`. GC (Rust): a name survives a collection while only an instance holds it; a freed
and reused id has no elements; class, name and closures of a dropped cyclic class are all freed; an object that only a
private value holds survives; so does the receiver of `this.#x = yield` in a suspended generator. Each invisibility test
also reads the element back from the same object, because the absence alone is green today. Tests that state the old
behaviour change: `tests_member_compound_assign.rs`, `tests_destructuring_refusal.rs`, `tests_member_reference.rs`,
`tests_class_instance_fields.rs`.

**PR 2.** `c.#m === c.#m` and equal across instances; `#m in o`; a method called in a field initializer; brand added
twice throws; getter only, setter only, pair; write to a method throws; static forms; `name` of each; a brand is refused
on the three host objects, for a class with methods only; each write to a method that throws is paired with a read of it
that succeeds, because PR 1 refuses both; `A.staticRead(B)` on a subclass throws (the static brand is on `A` only).

**PR 3.** One test per row of §4.6 marked 3, each `delete` form also in parentheses.

**test262.** The repository has no test262 runner, so each PR plan names the feature groups its rows were compared with:
`class-fields-private`, `class-static-fields-private`, `class-fields-private-in`, `optional-chaining` (PR 1);
`class-methods-private`, `class-static-methods-private` (PR 2).

**Mutations PR 1 must kill**: key the store by spelling; bind the names in the outer class scope; skip
`Op::FreshLocal`; mint the names after the first element; define private fields before or after all public ones;
drop the present-check in `Op::DefinePrivateField`; skip the sweep of the slot; skip the trace of keys; treat a
missing element as undefined.

## §8. Structure review

PASS (architect, 2026-12-30, r1 at `5987f7ff8`). Answers to the five questions this section had:

1. D3, the column: accepted. It is not a case of the side-store rule.
2. D4, brands: accepted.
3. D2, a non-script object kind on the operand stack: accepted, with the test of §7 that no value leaves, text included.
4. `delete o.#x` and `{ #x: 1 }`: PR 3 of this plan.
5. L2 and L3 are measured and decided again in the PR 1 plan. L1 stays.

The independent plan review (2026-12-30, at `5987f7ff8`) asked for changes. The architect ruled on the four that touch
the split (added to the same record): dynamic code goes to its owner; PR 1 and PR 2 land together; the host refusal
belongs to the PR that enables the addition; `super.#a` and `#1` are PR 1. The others are corrections of detail in the
sections above.

## §9. Not checked

- Nothing was run. §0 is from reading the compiler and the three op arms; the exact messages and the "not a
  function" path of `o.#m()` are read, not observed.
- Whether `Object`'s size has room for a field without growing (it would weaken, not reverse, the reason of §4.2).
- The slice plan's rows were read in part (rows 5 and the lines quoted in §6); its other claims were not re-derived.
- Where the spec states the early error for a private name in a dynamic function body: only step 28 of
  §20.2.1.1.1 was read.
