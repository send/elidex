# VM P4 umbrella 5, PR 2 — private methods and accessors

Written 2026-12-30 at 03be36905. Umbrella: `docs/plans/2026-12-vm-class-private-names.md` (U). PR 1:
`docs/plans/2026-12-vm-class-private-names-pr1-fields.md` (called P1, as corrected in 2a62f631a; its invariants are
P1.1–P1.7 here). Their decisions are not argued again. File names are relative to `crates/script/elidex-js/src` unless
they start with `docs/` or `crates/`. The code was read, no cargo command was run. What was not checked is in §9.

**Goal.** Private methods, getters and setters, instance and static, behave as ECMA-262 says in every form of use. After
this PR nothing private is refused at run time. One kind stays incomplete for public methods too: an async generator,
whose objects are row 6a of the slice plan.

## §1. Scope
- **In.** The closures and where they live; the brand and where it is added; every use of a method or accessor name;
  function names; the host refusal for brands; the early error for a getter and setter that differ in `static` (this
  PR would give that form a new result, so it refuses it); the end of P1's refusal `private methods are not supported yet`.
- **Outside.** PR 3: `delete o.#m` (it gives true again here), `{ #a(){} }`. `super.x` inside a private method has the result it has inside a public one: U §6 names the owner of the
  home object. Tagged templates do not call their tag, and there is no Proxy and no Reflect: §8 has the receivers of
  those tests.
- **Landing.** Stacked on PR 1, landed right after it on the same day. The two programs of P1 §1 "Landing" are N1 and
  N2.
- **What this plan takes from P1.** A change of one of these changes this plan: (a) the scope kind `ClassBody`,
  `bind_private_names` and the five kinds of `PrivateKind`; (b) `visit_private_reference` as the one place that sees a
  use; (c) the order heritage, names, constructor's closure, elements; (d) `compile_private_name`, `compile_member_key`,
  `MemberRef::Private` with two slots, `unsupported_member_target` admitting private names, the private branch of
  `compile_update_expr` after `peel_paren`; (e) `Op::NewPrivateName`, `Op::PrivateIn` and the numbers 153–157; (f) the
  column with its add, charge, trace and sweep; (g) `can_add_private_element`. The PR before PR 1 puts a stack check
  into the compiler's recursive functions. This PR is the first to compile the bodies of private methods, and relies on
  that check in `compile_nested_function` and `compile_class`: code that does not fit is a `CompileError` of kind
  ResourceLimit.

## §2. Coupled invariants
- **Q1 brand.** One cell per evaluation of the class and placement (instance, static), made only if the class has such a
  method or accessor. An object has the element exactly when it has all of these methods.
- **Q2 closure.** One closure per method or accessor half and evaluation, in a binding of the class body scope.
- **Q3 lookup.** The brand and the closures of a use come from the scope that declares the **name**, not from the
  nearest scope that has a brand.
- **Q4 capture.** What a function loads is marked as captured, and nothing else is.
- **Q5 stack.** A reference is `[obj brand]` in every form, also where the use always throws.
- **Q6 order.** Instance brand, then fields. Static brand after the class name is bound, before static fields and
  blocks.
- **Q7 throw.** A write that must fail fails in PutValue: after the right side, and after the read of a compound form.

| Pair | Where they meet | How it holds |
|---|---|---|
| Q1 × Q3 | `class O { #m(){} f(){ return class { #n(){} g(o){ o.#m() } } } }` | both bodies have a brand; the search for `#m` gives the scope, and the brand is resolved from that scope |
| Q2 × Q3 | an inner `#a` with a getter only, an outer pair `#a` | the inner name wins; the kind of its binding says that it has no setter |
| Q1 × Q2 | a use runs in a computed key, before the closure of a later element exists | no object has the brand before the class is evaluated: the check throws first. The same holds for the constructor's closure, which captures the binding and not its value |
| Q2 × loop | a class is evaluated again in the same frame | `Op::FreshLocal` for the new bindings too |
| Q3 × Q4 | a mark by nearest name would mark the brand of the inner class | the visitor marks the binding it found (§4.2) |
| Q5 × Q7 | `o.#m = v`, `o.#g += v`, `o.#s++` | `Op::ThrowTypeError`, then pops or a placeholder that never run |
| Q6 × P1.4 | `#x = this.#m()` | the brand is in the column before the initializer's frame is pushed |
| Q6 × exceptions | the second field throws | the brand and the first field stay (§7.3.33 step 4.a) |
| Q1 × host | `new D(window)`, `D` with methods only | the refusal is in the add of the brand, not of the first field |

## §3. Spec coverage map
| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §6.2.5.5 | 3.a–3.b | primitive, object | `Op::CheckPrivateBrand` (NEW), `Op::CheckPrivateBrandRef` (NEW) | ✓ | yes |
| ECMA-262 §6.2.5.6 | 3.a–3.b | primitive, object | `Op::SetPrivateAccessor` (NEW) | ✓ | yes |
| ECMA-262 §7.3.28 | 1–6 | host refusal, present, append | `add_private_brand` (NEW) | ✓ | yes |
| ECMA-262 §7.3.30 | 1–7 | empty, method, accessor with and without getter; fields are PR 1 | `MemberRef::emit_get`, `MemberRef::emit_get_keep` | ✓ | yes |
| ECMA-262 §7.3.31 | 1–6 | empty, method, accessor with and without setter; fields are PR 1 | `MemberRef::emit_set` | ✓ | yes |
| ECMA-262 §7.3.33 | 1–5 | brand, then fields; one of them missing | `op_initialize_fields` | ✓ | yes |
| ECMA-262 §9.2.1.2 | 1–5 | inner, outer | `resolve_private` (NEW) | ✓ | no |
| ECMA-262 §10.2.2 | 6.b–6.c | base constructor; abrupt | `Op::InitializeFields` | ✓ | yes |
| ECMA-262 §10.2.8 | 2 | a private method defines no property | `compile_class` | ✓ | no |
| ECMA-262 §10.2.9 | 3, 5 | `#m`, `get #a`, `set #a` | `ClassMemberKind::PrivateMethod` | ✓ | no |
| ECMA-262 §13.3.7.1 | 12 | after `super()`, also in an arrow | `Op::InitializeFields` | ✓ | yes |
| ECMA-262 §13.3.9.2 | `?. #x`, `chain . #x` | nullish base, value, call | `compile_optional_chain` | ✓ | yes |
| ECMA-262 §13.4.2.1 | 1–7 | postfix, prefix, Number, BigInt; same for §13.4.3.1, §13.4.4.1, §13.4.5.1 | `compile_update_expr` | ✓ | yes |
| ECMA-262 §13.10.1 | `PrivateIdentifier in` 1–9 | not an object, found, not found | `Op::PrivateIn` with the brand | ✓ | yes |
| ECMA-262 §13.15.2 | all productions | `=`, arithmetic, `&&=` `\|\|=` `??=` | `compile_assign_ref` | ✓ | yes |
| ECMA-262 §15.4.5 | all six productions | method, get, set, generator, async, async generator | `compile_nested_function` | ✓ (home object: U §6) | no |
| ECMA-262 §15.7.1 | ClassBody bullet 2 | getter and setter both static or both not | `check_private_name_dup` | ✓ | no |
| ECMA-262 §15.7.8 | — | one name for a getter and setter pair | `bind_private_names` | ✓ | no |
| ECMA-262 §15.7.14 | 6.a, 22–23, 26, 28–32 | names, instance and static lists, pair, record, static add | `compile_class` | ✓ | yes |
| WHATWG HTML §8.1.6.1 | 1–2 | WindowProxy, Location, others | `can_add_private_element` | ✓ | yes |

**Breadth**: 2 specs, 20 rows. **Split decision**: one PR: a brand without uses changes nothing a script can see, and a
use needs the brand.

### §3.1 User-input touch audit
Script chooses the receiver, the written value, the object that a base constructor returns and how often a class is
evaluated. Each new op matches on `JsValue::Object` before it indexes the column. Script never supplies a brand or an
accessor closure: their bindings start with `#` or contain a space. A wrong operand of these is a `VmError::internal`.

## §4. Design
### §4.1 The bindings
```rust
pub enum PrivateKind { Field, Method, Getter, Setter, Pair { setter: Atom } }   // Pair gets the payload
pub enum BindingKind { …, PrivateName { kind: PrivateKind, is_static: bool },
                       PrivateBrand,     // (NEW) a name cell
                       PrivateSetter }   // (NEW) the setter's closure of a Pair
impl PrivateKind { fn closures(self, name: Atom) -> [Option<Atom>; 2] }          // (NEW) [read, write]
//  Field: [None, None]   Method, Getter: [name, None]   Setter: [None, name]   Pair { setter }: [name, setter]
fn private_key(atoms, name, kind, is_static) -> Atom   // (NEW) Field: name; else the brand of the placement
```

| Binding in the class body scope | Value | Atom |
|---|---|---|
| `PrivateName`, kind `Field` | the name cell (P1) | `#x` |
| `PrivateName`, kind `Method`, `Getter`, `Setter`, `Pair` | the one closure of the name; for a `Pair` the getter's, and the setter's is in `PrivateSetter` | `#x`; `set #x` |
| `PrivateBrand`, at most two | a name cell | `instance brand`, `static brand` |

- The brand atoms are `WellKnownAtoms::instance_brand` (NEW) and `static_brand` (NEW). No identifier has a space.
- `ClassMemberKind::PrivateMethod` gets `function_name: Atom` (NEW): `#m`, `get #a` or `set #a`. The parser interns it,
  because the analysis cannot. It is the function's name (§4.3) and the atom of a `PrivateSetter`. `Function::name`
  stays `None`: it means a name that the source binds.
- `bind_private_names` adds a `PrivateSetter` for each `Pair` and each brand that has a member.
- The halves of a `Pair` agree in `static`: `check_private_name_dup` refuses the others (§15.7.1), so `is_static` is
  that of the name. It keeps the `static` of the first half of each name and compares; the message is that of a
  duplicate.
- The two exhaustive matches: `add_binding` (no conflict), `emit_scope_entry` (`Op::FreshLocal`). The others are as in
  P1 §4.2.

- `closures` and `private_key` are the one rule for what a use loads. The visitor and the compiler both ask them.

### §4.2 References
`visit_private_reference` finds the binding as in P1. Then it marks what the use loads: `private_key`, and for a member
reference also both `closures`. `#x in o` loads the key only, so the caller passes which of the two it is.

It marks **at once**, with `mark_private_captured(scope, atom)` (NEW): if the scope belongs to another function than the
current scope, set `captured` on that binding. All names of a class are bound before an element is visited, so this is
possible. P1's `record_reference` keeps an atom and searches again from the use: that finds the brand of an inner class
(Q1 × Q3). Fields and P1's two unwritten references use the new call as well, so there is one way. No function loads a
brand or a closure that is not written in it: the record and the class get their brands in the frame that evaluates the
class. In the part of a script that is not visited, `mark_unseen` marks every binding, so a name resolves; the
parser has refused the undeclared ones (P1 §4.1).

### §4.3 The class (`compiler/expr_class.rs`)
```text
in_scope(ClassBody scope):                                    // FreshLocal per binding, the new kinds too
  for each PrivateName of kind Field, and each PrivateBrand:  NewPrivateName; SetLocal s; InitLocal s; Pop
  constructor closure …                                       // as P1
  first walk, at a PrivateMethod:                             // [ctor]
    compile_nested_function(…, FunctionCreation::Method); child.name = function_name
    Closure; SetLocal s; InitLocal s; Pop                     // [ctor]; s: `#x`, or `set #x` for the setter of a Pair
  class name binding (step 28)
  GetLocal instance_brand; SetInstanceBrand                   // step 29, only with an instance brand
  set_instance_elements (step 30)
  GetLocal static_brand; AddPrivateBrand                      // step 31, only with a static brand; [ctor]
  second walk (step 32)
```

- The closure is made at its element (step 26) and touches neither the class nor its prototype.
- The name is given at compile time, as the constructor's is: it depends on no value (§10.2.9 steps 3 and 5).
- `FunctionCreation::Method` is the producer of public methods: no `[[Construct]]`, and the later owner of the home
  object covers both. An own `prototype` is there as on public methods today (N24).
- `initializes_fields` becomes: a base class with an instance `Property`, `PrivateField` or `PrivateMethod`. A derived
  class always runs `Op::InitializeFields` after `super()`.

### §4.4 The uses (`compiler/expr_member.rs`)
`resolve_private(fc, prog, analysis, func_scopes, name)` (NEW) finds the declaring scope and the kind. Each binding it
needs goes through `resolve_identifier` with **the declaring scope** as the start, not `fc.current_scope_idx`; the
result is a `Local` or an `Upvalue`, anything else is the `CompileError` of P1. `emit_load_at(fc, location)` (NEW) emits
`Op::GetLocal` or `Op::GetUpvalue`. `compile_private_name` uses both and pushes the name cell of a field or the brand;
its refusal and the message go away. `compile_member_key` also resolves the closures and returns:

```rust
MemberRef::Private(PrivateRef)
enum PrivateRef {                                              // (NEW), Copy
    Field, Method { name: Atom, closure: VarLocation },
    Accessor { name: Atom, getter: Option<VarLocation>, setter: Option<VarLocation> },
}
```

The closures are resolved here, not in `emit_get` / `emit_set`: those keep their parameters, and what is captured is
what §4.2 marked. The price: a function that only reads a pair captures one upvalue more than it needs.

`B` is `CheckPrivateBrand`, `R` is `CheckPrivateBrandRef`; "load" is `emit_load_at`; "call" is `Op::CallMethod` with
0 arguments and a new slot of `alloc_call_ic_slot`, as `compile_arguments` emits it; code after a throw never runs and
keeps the stack effect. The throws need no brand check: §7.3.30 steps 2 and 5, and §7.3.31 steps 2, 3 and 5.b, are all
TypeErrors.

| Method, stack | Method | Accessor with the half | Accessor without it |
|---|---|---|---|
| `emit_get`, `[obj brand -- v]` | `B; Pop; load closure` | `B; load getter; call` | throw; `Pop` |
| `emit_get_keep`, `[obj brand -- obj brand v]` | `R; Pop; load closure` | `R; load getter; call` | throw; `PushUndefined` |
| `emit_set`, `[obj brand v -- v]` | throw; `PopUnder 2` | `load setter; SetPrivateAccessor` | throw; `PopUnder 2` |
| `emit_delete`, `[obj brand -- true]` | `Pop; Pop; PushTrue` | the same | the same |

| Form | How |
|---|---|
| `o.#m()`, `o?.#m()`; `#m in e` | as P1: `[o o brand]` → `[o m]`, then `Op::CallMethod`; `e; compile_private_name; PrivateIn`: the brand is the key of an element |
| `=`, compound, logical, patterns, loop heads | `compile_assign_ref`, unchanged. `o.#m ??= v` ends at the read and does not throw |
| `++`, `--`, prefix | for a field P1's ops, else `emit_get_keep; IncrementNumeric; emit_set` (`Op::DecrementNumeric` for `--`) |
| `++`, `--`, postfix | for a field P1's ops, else `emit_get_keep; ToNumeric; SetLocal t; IncrementNumeric; emit_set; Pop; GetLocal t` |

`t` is a hidden local (`reserve_slot`): the old value cannot lie between the reference and the new value. For a method
or a getter alone, ToNumeric runs and then the store throws, as §13.4.2.1 steps 3 and 6 say.

### §4.5 Ops and VM
| Op | Operand | Stack | Number | Spec |
|---|---|---|---|---|
| `Op::SetInstanceBrand` (NEW) | none | `[ctor brand -- ctor]` | 158 | §15.7.14 step 29 |
| `Op::AddPrivateBrand` (NEW) | none | `[obj brand -- obj]` | 159 | §15.7.14 step 31, §7.3.28 |
| `Op::CheckPrivateBrand` (NEW) | u32 constant, the name | `[obj brand -- obj]` | 160 | §7.3.30 steps 1–2 |
| `Op::CheckPrivateBrandRef` (NEW) | u32 constant, the name | `[obj brand -- obj brand obj]` | 161 | the same, for a read before a write |
| `Op::SetPrivateAccessor` (NEW) | u32 constant, the name | `[obj brand value setter -- value]` | 162 | §7.3.31 steps 1–2, 5.d |

`LAST_CORE` becomes `SetPrivateAccessor` and `LegacySetGlobalRef` 163. `operand_size` and `reads_this_environment` (all:
no) are exhaustive; the disassembler's constant list gets the three with a u32. **Reused unchanged**:
`Op::NewPrivateName` (a brand is a name cell; its description is the atom's text), `Op::PrivateIn`, `Op::CallMethod`,
`Op::InitializeFields`, `Op::PopUnder`. The field ops of P1 are not used for brands: each means a field.

- `SetInstanceElements` keeps its operands, so a class without private methods gets the same instructions as after PR 1.
  The two ops are the two spec steps.
- `op_set_private_accessor` (NEW) reads all four operands in place, checks the brand, calls the setter with
  `VmInner::call`, as a public setter is called, then cuts the stack and pushes the value. So the operands are roots
  while the setter runs. The setter's result is dropped (§7.3.31 step 5.d).
- **The record (`vm/instance_elements.rs`).** `#[derive(Default)] struct InstanceElements { brand: Option<ObjectId>,
  initializer: Option<ObjectId>, computed_keys }`. Each of the two ops creates the record if it is missing and writes
  its own part. `op_initialize_fields`: no record → push undefined, as today. Else copy `brand` and `initializer`, get
  the receiver, add the brand if there is one, then: no initializer → push undefined; else push its frame as today. An
  error of the add is thrown by the dispatch arm in the constructor's frame, like a refused push (§10.2.2 step 6.c).
- **Collection.** `gc/trace.rs` marks `brand` and `initializer` of the record if present. The column's trace marks keys,
  so an object keeps the brand; the closures are values of captured bindings.
- **The add.** `add_private_brand(obj, brand)` (NEW, `vm/private_elements.rs`): `can_add_private_element`, present →
  TypeError, append with the value undefined. The append, with the growth of the column and the charge, is P1's code
  taken out of `op_define_private_field` into a function that both call. The column cannot tell a brand from a field,
  and nothing asks: the compiler never gives a brand to a field op.
- **Messages**, all TypeErrors, VM-defined, the name taken from the constant.

| Case | Message |
|---|---|
| brand check fails | `Cannot access private method or accessor '#m' of a value that does not have it` |
| write to a method | `Cannot write to private method '#m'` |
| write to a getter alone; read of a setter alone | `Private accessor '#a' has no setter`; `Private accessor '#a' has no getter` |
| brand added twice; host refusal, fields too | `Cannot add the private methods of a class to the same object twice`; `Cannot add a private member to a Window or Location object` (as P1) |
| right side of `in` | `The right side of 'in' after a private name is not an object` (as P1) |

## §5. Speed
Method: U §4.8, driver: P1 §5. The driver replaces `$` by the number of the run. **L1, ≤ 1.02**: B1–B9 on this head
against the head of PR 1, and B1–B5 also against the merge base of PR 1, so that two small losses on one day are seen.
The limits of the table are set without a measurement. One changes only with the numbers in the PR text; a PR over a
limit does not land.

```js
/* B1 public field read */ class A$ { a=1; b=2; c=3; d=4; sum(n){ let t=0; for (let i=0;i<n;i++) t+=this.d; return t } } new A$().sum(2e7);
/* B2 public field write */ class A$ { a=1; b=2; c=3; d=4; put(n){ for (let i=0;i<n;i++) this.d=i } } new A$().put(2e7);
/* B3 plain object */ const o$={a:1,b:2}; let t$=0; for (let i=0;i<2e7;i++) { o$.a=i; t$+=o$.b }
/* B4 public method and function calls */ class A$ { f(x){ return x } } const a$=new A$(); function g$(x){ return x } for (let i=0;i<5e6;i++) { a$.f(i); g$(i) }
/* B5 new, public fields only */ class A$ { a=1; b=2; c=3; d=4; e=5; f=6; g=7; h=8 } for (let i=0;i<1e6;i++) new A$();
/* B6 new, derived, one public field */ class P$ {} class A$ extends P$ { a=1 } for (let i=0;i<1e6;i++) new A$();
/* B7 private field read */ class A$ { #a=1; #b=2; #c=3; #d=4; sum(n){ let t=0; for (let i=0;i<n;i++) t+=this.#d; return t } } new A$().sum(2e7);
/* B8 private field write */ class A$ { #a=1; #b=2; #c=3; #d=4; put(n){ for (let i=0;i<n;i++) this.#d=i } } new A$().put(2e7);
/* B9 new, 8 private fields */ class A$ { #a=1; #b=2; #c=3; #d=4; #e=5; #f=6; #g=7; #h=8 } for (let i=0;i<1e6;i++) new A$();
/* N-a new, one public field */ class A$ { a=1 } for (let i=0;i<1e6;i++) new A$();
/* N-b new, 8 private methods */ class A$ { #a(){} #b(){} #c(){} #d(){} #e(){} #f(){} #g(){} #h(){} } for (let i=0;i<1e6;i++) new A$();
/* N-c new, 1 private method */ class A$ { #a(){} } for (let i=0;i<1e6;i++) new A$();
/* C-a public method */ class A$ { f(x){ return x } run(n){ for (let i=0;i<n;i++) this.f(i) } } new A$().run(1e7);
/* C-b private method */ class A$ { #f(x){ return x } run(n){ for (let i=0;i<n;i++) this.#f(i) } } new A$().run(1e7);
/* G-a public accessor */ class A$ { v=0; get p(){ return this.v } set p(x){ this.v=x } run(n){ for (let i=0;i<n;i++) this.p=this.p+1 } } new A$().run(5e6);
/* G-b private accessor */ class A$ { v=0; get #p(){ return this.v } set #p(x){ this.v=x } run(n){ for (let i=0;i<n;i++) this.#p=this.#p+1 } } new A$().run(5e6);
/* F-a field read beside a brand */ class A$ { #m(){} #a=1; #b=2; #c=3; #d=4; sum(n){ let t=0; for (let i=0;i<n;i++) t+=this.#d; return t } } new A$().sum(2e7);
```

| Limit (NEW, this head only) | Reason | Remedy, in this PR |
|---|---|---|
| N-b ≤ 1.5 × N-a | U's L3 ratio. N-a calls an initializer; N-b allocates the element list instead | the record keeps the number of elements; the first add reserves exactly that |
| N-b ≤ 1.05 × N-c | the reason for D4 of U: the cost does not depend on the number of methods | none: over it is a defect |
| C-b ≤ 1.25 × C-a, G-b ≤ 1.25 × G-a | three cheap instructions and one scan more than a cached property read, beside a whole call | an op with the effect `[obj brand -- ]` in place of `CheckPrivateBrand; Pop`, for C-b |
| F-a ≤ 1.5 × B1 | U's L2: the brand is the first element, so a field scan is one longer | the index hint of U §4.8 |

## §6. Tests
`vm/tests/tests_class_private_methods.rs` (NEW): N1–N27. N28–N29 go to P1's `tests_class_private_host.rs`, N30–N32 to
P1's `tests_class_private_gc.rs`. Compared with the test262 groups `class-methods-private` and
`class-static-methods-private`; there is no runner. `C` has `#m(){ return 1 }`, a getter `#g`, a setter `#s`, a pair
`#a` over a public field `v`, and a public method per use. Every row that throws also runs a form that succeeds on the
same object (for a write: the read of the same name; for a setter alone: a write).

| # | Name | Script | Expected, and why |
|---|---|---|---|
| N1 | method_name_in_a_plain_object | `class C { #m(){} has(o){ return #m in o } } new C().has({})` | false; of itself true (§13.10.1 steps 8–9) |
| N2 | method_called_in_an_initializer | `class C { #m(){ return 1 } #x = this.#m(); get(){ return this.#x } } new C().get()` | 1 (§7.3.33 steps 2, 4); same with a public field |
| N3 | one_closure_for_all_instances | `c.#m === c.#m`, `c.#m === d.#m`; the same of two evaluations of the class | true, true; false (§7.3.28 Note; §15.7.14 step 26) |
| N4 | call_and_receiver | `o.#m(1, ...[2])`; `const f = o.#m; f()` | `this` is `o`; undefined (§13.3.6.1) |
| N5 | getter_setter_pair | `o.#a`, `o.#a = 5`, value of the assignment, a setter that returns 9 | the getter's value; 5 (§7.3.31 step 5.d, §13.15.2 step 1.f) |
| N6 | write_to_a_method_or_getter | `o.#m = (log.push('r'), 1)`, `o.#g = …`; `o.#m += r()`, `o.#g -= r()` | `r`, then TypeError; for a compound form the read comes before `r`; `o.#m()` and `o.#g` work after it (§7.3.31 steps 3, 5.b; §13.15.2 step 9) |
| N7 | read_of_a_setter_alone | `o.#s`; `o.#s += r()` | TypeError, `r` does not run (§7.3.30 step 5); `o.#s = 1` works |
| N8 | compound_order | `f().#a += r()` with logs; `this.#a = yield` in a generator, `this.#a = await p` | `f`, get, `r`, set; one time each (§13.15.2); the setter gets the sent value, also with a collection while the function is suspended |
| N9 | logical_forms | `o.#m ??= r()`, `o.#m \|\|= r()`, `o.#m &&= r()`; on `#a` taken and not taken; `o.#s ??= r()` | the method, twice, without `r`; `r` then TypeError; spec values; TypeError without `r` |
| N10 | updates | `o.#a++`, `++o.#a`, `--`, `(o.#a)++`; the getter gives `'5'`, a BigInt; receiver `f()`; a setter that runs the same `o.#a++` once more | postfix 5, setter gets 6; one get, one set, one `f`; each run returns its own old value (§13.4.2.1) |
| N11 | update_of_a_method_or_getter | `o.#m++` with `o.#m.valueOf` that logs; `o.#g++` | one log, one get, then TypeError (steps 3, 6) |
| N12 | targets | `[this.#a] = [7]`, `({a: this.#a} = {a: 8})`, `[...this.#a] = [1]`, `for (this.#a of [1,2]);`, `for (this.#a in {k:1});`; the same on `#m` | the setter gets each value; TypeError (§13.15.5.2, §14.7.5.7) |
| N13 | in_operator | `#m`, `#g`, `#s`, `#a` `in` an instance, a subclass instance, `{}`, `Object.create(instance)`; `1` | true, true, false, false; TypeError (§13.10.1) |
| N14 | optional_chains | `n?.#m()`, `n?.#a`, `o?.#m()`, `o?.c.#a`, `o.#m?.()`, `o.#g?.z` | undefined twice; values (§13.3.9.2) |
| N15 | missing_brand | each read, call, write, update and pattern form of N4–N12 on `{}`, `null`, `1`, `Object.create(instance)`, an instance of a second evaluation | TypeError, no accessor runs (§7.3.30 step 2, §7.3.31 step 2) |
| N16 | inner_class_with_its_own_brand | `class O { #m(){ return 'o' } f(){ return class { #n(){ return 'i' } g(o){ return o.#m() + this.#n() } } } }`; also a static `#n`, and through an arrow; an outer pair `#a` and an inner `get #a` | `oi` (§9.2.1.2); the inner write of `#a` throws, the outer one works |
| N17 | class_in_a_loop | three classes from one loop body, all pairs | only the same index has the brand and its own closure |
| N18 | computed_keys_before_the_closures | `class C { [(t = o => o.#m(), log(#m in {}), 'k')](){} #m(){ return 1 } }` | false while it is evaluated; `t({})` TypeError; `t(new C())` 1 |
| N19 | static_members | static method, getter, setter, pair; used in a static field, a static block and by a method; `#m in C` | values; true (§15.7.14 step 31 before 32) |
| N20 | static_and_instance_brands | `class B extends A {}`; `A.read(B)`, `A.read(new A())`, `A.read(A)`; `B.read()` with `this.#s()` in it; `#i(){}` and `static #t(){}`: `#i in A`, `#t in new A()` | TypeError, TypeError, the value; TypeError; false, false, and true on the right object |
| N21 | same_object_twice | `class B { constructor(o){ return o } } class D extends B { #m(){} x = log(); static has(o){ return #m in o } }`; `new D(o)` twice; also without `x`; `o` also an array, a function, a frozen object | the first works on each; the second throws TypeError and logs nothing: the brand comes first; `has(o)` true (§7.3.28 step 4) |
| N22 | initializer_throws | `#m(){ return 1 } #x = 1; y = (keep = this, fail())` | `keep.#m()` is 1 and `#x in keep` true (§7.3.33) |
| N23 | constructors | base and derived, written and default, `super()` in an arrow, methods only; `this.#m()` before `super()`; a derived constructor that returns another object after `super()` | the method works; ReferenceError; the `this` of `super()` has the brand, the returned object has not (§13.3.7.1 step 12, §10.2.2 step 12) |
| N24 | function_objects | `name`, `length`, `toString()`, `new o.#m()`; generator, async; an async generator is only compiled: its name, its captures and its two flags; names of accessors read from the compiled functions | `#m`; the count; the text of the member; TypeError; they run; `get #a`, `set #a` (§10.2.9, §20.2.3.5). Not asserted: an own `prototype`, which public methods have as well (`#11-vm-non-constructor-own-prototype`) |
| N25 | nothing_leaks | `Object.getOwnPropertyNames` and `Object.getOwnPropertySymbols` of the instance, the class and the prototype; `super.x` in a private and in a public method | no `m`, `#m` or brand; the two give the same result |
| N26 | delete_is_kept_for_pr_3 | `delete o.#m` | true and the method stays; the comment names PR 3 |
| N26a | halves_that_differ_in_static | `class C { get #a(){} static set #a(v){} }`, and the other three: which half is static × which comes first; both static; both not | SyntaxError four times; accepted twice (§15.7.1). The row of `parser/grammar_tests/defects.rs` goes |
| N27 | names_below_the_scope_walk | the body of a private method has a private reference in the part that the scope walk does not visit, declared as a method, an accessor, a field | the values; no panic (undeclared names: P1 T38, which has a private method too) |
| N28 | custom_element_with_private_methods | `connectedCallback(){ this.#go() }`; made by the parser and upgraded, by `createElement`, by `new` | `#go` runs with the element (HTML §4.13.5) |
| N29 | host_refusal | N21 without `x`, with `window`, `location`, a window of another document; in `Vm::new_worker` with `self`, `self.location` | TypeError and `has` false, for `{}` true; in a worker no throw and `has` true (HTML §8.1.6.1) |
| N30 | what_keeps_the_brand | (a) a class whose methods nobody uses: collect, `new`; (b) `D` of N21 adds its brand to a plain `o`: record the key's id in Rust, drop the classes and every function that names `#m`, keep only `o`, collect | (a) the cell in the record is alive and is the element's key; (b) the cell with that id is alive. A closure that uses `#m` would keep it itself |
| N31 | accessor_that_collects | `f().#a = {}`, `f().#a += 1`, `f().#a++` where nothing else holds the receiver and the accessor collects | the accessor's `this` and the value of the expression are alive |
| N32 | dropped_class_and_collections | methods that name each other and a static brand: drop, collect; `arm_gc_at_alloc` at each allocation of the evaluation and of `new` | all slots are free; same result |

**Existing tests that change.**

| Test | Change |
|---|---|
| P1 T40; T46; T45 | T40 `refused_methods` is deleted: N4–N15 replace it; T46 gets each cell of the first table of §4.4, taken and short path; T45 gets the messages of §4.5 and the new ops |
| `compiler/resolve.rs`, `the_marked_bindings_are_the_captured_ones` | add: a method, a getter read, a pair, `#m in o`, a static method, N16, a field; the equality stays |
| `vm/tests/tests_class_fields_gc.rs` | two reads of `initializer` get `.expect` |
| P1 T38a, `the_parser_and_the_scopes_agree` | counts the `PrivateName` bindings only, since a method adds a brand and a setter; the rule under test (the parser and the scopes declare the same one name) stays |
| `scope/private_name_tests.rs` | the new shape of the bindings, with each `PrivateBrand` and `PrivateSetter` written out; the rule under test (one binding per spelling, and what marks it) stays |

**Mutations.** Each must turn the named test red.

| Mutation | Test |
|---|---|
| resolve the brand from the scope of the use, in the compiler / in the visitor; no `Op::FreshLocal` for a closure or a brand | N16 / the marked-bindings test; N17 |
| one brand for instance and static / the instance brand after the fields / the static brand after the second walk | N20 / N2, N21 / N19 |
| no present check / no host refusal / a refusal in workers too | N21 / N29 / N29 |
| `initializes_fields` without `PrivateMethod` / no brand check in `SetPrivateAccessor` / its result is the setter's | N23 / N15 / N5 |
| a write to a method throws before the right side / the store of `??=` throws without being reached / the old value of `++` is kept unconverted | N6 / N9 / N10 |
| no trace of the record's brand / `SetPrivateAccessor` pushes undefined instead of the value | N30 / N5, N31 |

## §7. Files and lines
| Files | Lines |
|---|---|
| `ast.rs`, `atom.rs`, `parser/function.rs`; `scope/mod.rs`, `scope/visitor.rs` | 3, 4, 18; 60, 35 |
| `compiler/`: `expr_class.rs`, `expr_class_field.rs`, `expr_function.rs`, `expr_member.rs`, `expr_ops.rs`, `function.rs` | 55, 5, 2, 110, 28, 2 |
| `bytecode/`: `opcode.rs`, `opcode_numbers.rs`, `disasm.rs` | 30, 7, 3 |
| `vm/`: `private_elements.rs`, `instance_elements.rs`, `dispatch.rs`, `gc/trace.rs` | 75, 40, 14, 4 |
| **Sum without tests**; tests: methods 430, host 60, GC 110, changes in existing tests 50 | **495**; 650 |

U's first estimate was 360 and 480, without the update path and the closure bindings. **Over 1,000 lines**: only `vm/dispatch.rs`,
arms only (U §5). `scope/visitor.rs` reaches about 943 after both PRs; past 1,000 the class visitors move to their own
file first (U §5). **Commits**: (1) parser and scope, (2) ops, record, GC, (3) compiler and tests, (4) documents.

## §8. Documents and comments due in this PR
- `docs/plans/2026-07-vm-p4-slice-plan.md`: row 2ab (brands before fields: done) and the home-object paragraphs (the
  child of umbrella 3 covers private methods through `FunctionCreation::Method`). Then the family checker.
- The same plan, the tests that PR 1 gives to its rows, now with a private method and an accessor too: 4a, `o.#m` as a
  tag is called with `o`; 10b, a Proxy of an instance has no brand, can get its own, and no trap runs; 10a,
  `Reflect.ownKeys` shows nothing. Row 6a: `async *#g(){}` gives a generator whose `next` gives a promise (§15.6.2,
  §27.9.1.2).
- `docs/plans/2026-12-vm-destructuring-assignment.md` §3 and its table: a private setter works as a target.
- Slots: the private part of `#11-step9-class-extras` closes; its `super` part stays. `#11-vm-class-private-fields` stays
  open for PR 3, which it receives: `delete` of a private member, and a private name as the key of an object literal.
- U §4.1, contract for direct eval: a name used only in the string needs its brand and closures captured too.
- Comments: `InstanceElements`, `op_initialize_fields`, `Op::InitializeFields`, `FunctionCreation::ClassConstructor`,
  `visit_private_reference`, `compile_private_name`, and those that name a private method's missing store.

## §9. Not checked
- Nothing was compiled, run or measured; the names from P1 are from its text, and the limits of §5 are expectations. The
  names of the test262 groups are from memory.
