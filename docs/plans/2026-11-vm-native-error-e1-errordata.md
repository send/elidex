# PR-E1 — `[[ErrorData]]` on every error object, one way to recognise an error (per-PR plan-memo)

**Slot**: `#11-vm-native-error-prototypes` (axis C). E1 also closes
`#11-error-object-builtintag-dual-representation` (axis C as seen from Object.prototype.toString alone).
**Owner**: VM P4. **Umbrella**: `docs/plans/2026-11-vm-native-error-program.md`; E2 gets its own plan and its
own `/elidex-plan-review`. **Baseline**: origin/main `b79835d35` (Rev 7). Code is cited **by symbol**, not by
line; §6 holds the command that finds each one. Paths are relative to `crates/script/elidex-js/src/` unless
they start with `crates/` or `docs/`. Spec numbers come from `.claude/tools/webref` output only (§3, §6).

**Rev 1-5** (2026-11-05). Rulings still in force: PM 365 (the clone's prototype by serialized name is E1's; the
JSON reviver walk is a separate unit, E0), PM 370 (the receiver promotion is fail-safe; the receiver-admission
class stays with its slot; the step-18.1 / 18.2 name read belongs to the by-name axis), PM 374 (no cell on the
double-`super()` path; `serialized_error_name` lives in core), PM 385 (E0 is an external unit).

**Rev 6** (2026-12-24; PM 3203 / 3204) — design-affecting. Both prereqs landed (#1018, #1281); the exception
text needs no error predicate (§1.9); errors join `Ordinary` in five fast paths (§1.4); two PRs, E1a and E1b.

**Rev 7** (2026-12-24; review of Rev 6, the driver's D1 and D2, PM 3273) — design-affecting. The clone's
own-property rule is replaced (§1.6: four names, then the plain object's walk), with the summary table, cells
and mutants that follow from it; E1 lands before R-NAT; R-JS is named as what ends the receiver paths (§1.2);
§1.7 lists what E1b corrects in the native construct umbrella and R-JS's memo. The re-check of `0399fa7c9`
(CRIT 0 / IMP 2 / MIN 8) changed statements, cells and mutants, not the design.

**Rev 7.1** (2026-12-25, PM 3315): message converted, only a string own name copied.

## Summary for the PM (Rev 7)

### (i) Every observable change against main

"Probed" = release binary of main `ab4b09851`, whose clone, error-constructor, exception-text and IndexedDB
code is the baseline's (`git diff --stat ab4b09851 b79835d35` over those files is empty); scripts
`scratchpad/e1r6/p1b.js` and `scratchpad/e1r7/{a,b,c,d,e,f,g}.js`, every row as expected. "Read" = derived
from the code, not run. A **plain** error below is one whose immediate prototype is `Error.prototype` or
`AggregateError.prototype`, or any engine-thrown one: what main's `clone_error` takes today.

| # | Observable | Before (main) | After | Why |
|---|---|---|---|---|
| 1 | `Object.prototype.toString.call(new TypeError('x'))`, and of every constructed error, subclass instance, `Promise.any` rejection, Wasm error, and the re-prototyped DOMException subclass instance of §1.2 (c) (rows 2 and 10 cover it too) | `"[object Object]"` (probed) | `"[object Error]"` | ECMA-262 §20.1.3.6 step 8. Thrown errors already answer this |
| 2 | clone of a subclass instance, a `WebAssembly.*Error`, or a constructed error whose prototype was replaced | a plain object with the enumerable string-keyed properties; hidden `name`, `message`, `cause`, `errors` lost; own keys in source order (probed) | an error on the intrinsic its name selects, with those four first, where they are data properties (attributes kept; `message` converted with ToString, `name` only where it is a String), then the other enumerable properties by the same walk; so a getter that deletes `cause` midway no longer loses it. Getters inside a hidden `cause` / `errors` now run (N1). A hidden or Symbol-keyed function under another name is ignored, as today (probed) | HTML §2.7.4 step 18, §2.7.7 step 22 |
| 2a | an enumerable accessor named `name`, `message`, `cause` or `errors` on a row-2 error | its value is copied, and a throwing one throws (probed) | not copied, no throw; only `name` is called (row 6) | for `message`, §2.7.4 steps 18.3-18.4 (an accessor gives undefined); the other three follow the same rule (VM-defined) |
| 3 | clone of a thrown error whose prototype was replaced | keeps the replaced prototype (probed) | an error on the intrinsic its name selects | §2.7.7 step 22 |
| 4 | clone of an object that is not an error and whose immediate prototype is `Error.prototype` or `AggregateError.prototype`: `Object.create(Error.prototype)`; `E.prototype` of `class E extends TypeError`; `AggregateError.prototype`; `{a: 1}` or a DOMException re-prototyped | an object on that prototype, `instanceof Error` true; hidden data copied, enumerable accessors ignored; a hidden function throws `DataCloneError`, so `E.prototype` and `AggregateError.prototype` do (their `constructor`) (all probed) | a plain object on `Object.prototype`; its enumerable string keys are read by Get, hidden properties are not copied, so a hidden function no longer throws | no `[[ErrorData]]`: §2.7.4 steps 25 and 28.4 |
| 5 | `structuredClone(new AggregateError([], 'm')) instanceof AggregateError` | `true` (probed) | `false`; still `instanceof Error`, `message` and `errors` kept | §2.7.4 step 18.2 keeps seven names; "AggregateError" is not one (accepted, PM 3273) |
| 6 | a `name` getter, own or inherited, on any cloned error, that main does not call (main calls only an own enumerable one of a row-2 error) | not called (probed) | called once; its value is not copied | §2.7.4 step 18.1 `? Get(value, "name")` |
| 7 | a plain error's own property that is hidden under another name, or Symbol-keyed | data copied; a function there throws `DataCloneError` (both probed) | not copied, no throw. **Data that main kept is lost** | what the clone of a plain object does; the spec requires none of it (step 18.7). Accepted by the driver |
| 8 | a plain error's own enumerable properties of other names | an accessor and `stack` are ignored; attributes are kept; own keys in source order (probed) | an accessor's value is copied (its getter runs); a script-set `stack` is copied; default attributes; the four names come first, with their attributes kept | as row 7 |
| 9 | a getter that runs during the clone and writes a later enumerable property of a plain error | the clone has the old value (probed: `1`) | the new value (`2`) | no snapshot of values |
| 9a | the clone's `message` and own `name` where the source's is not a String, on any error, a plain one included | cloned as the value it is; a function or a Symbol throws `DataCloneError` | `message` is the string ToString gives (a function, a hidden one too, no longer throws; a Symbol message or a throwing `toString` throws that TypeError or value); a non-String `name` is not copied and does not throw | §2.7.4 steps 18.3-18.4; `name` is VM-defined |
| 10 | IndexedDB `add` / `put` / `IDBCursor.update` of a value holding a subclass instance, a Wasm error or a re-prototyped constructed error | stored as a plain object without an error | `DataCloneError` | what a plain `new Error` gets today; the page's data was corrupted silently (accepted, PM 3273). Storing errors is `#11-idb-structured-clone-storage`'s |
| 11 | the same three methods, of a value holding a row-4 object | `DataCloneError` | stored as the plain object it is | follows row 4. No new storable type |
| 12 | exception text for a thrown non-error object with a readable `name` or `message` (`throw {message: 'x'}`) | the `Debug` form of the `VmError` (read) | `Uncaught Error: x` | the line names what was thrown; no script runs in either case (§1.9) |
| 13 | exception text for an error whose `name` and `message` are both `""` | `Uncaught ` and nothing after it (read) | the `Debug` form | an empty line says nothing |
| 14 | exception text for any other error, a DOMException, a primitive, the two pre-class patterns of §1.9 | as today | unchanged | — |

**Every call that newly throws** (main's side probed; N1-N4 reach `structuredClone`, `postMessage` and
IndexedDB):

- **N1** a value whose clone throws, in a hidden own `cause` or `errors` of a row-2 error: it
  is uncloneable (a function, a Symbol), or a getter inside it throws. `new A([f])` and
  `new A([{ get g() { throw 1; } }])` for `class A extends AggregateError`, or a `cause` defined hidden (the
  clone is a plain object today; an assigned one throws today already, and the constructors make none until
  SD-1). A plain error throws today for both. A `message` that is a Symbol, or whose `toString` throws,
  throws on any error, as step 18.4 requires (row 9a).
- **N2** a `name` getter of row 6 that throws.
- **N3** an enumerable accessor that throws or gives a value whose clone throws: of any name but the four on a
  plain error, of any name on a row-4 object.
- **N4** on the same objects, an own `stack` set to such a value.
- **N5** row 10.

N3, N4 and rows 7-8 are accepted by the driver: they are what the clone of a plain object does, and the spec
requires none of it.

Unchanged and held by cells: for-in, `Object.keys` / `values` / `entries`, spread, `Object.assign`,
`Object.getOwnPropertyNames`, `JSON.stringify`, `Object.defineProperty` and class fields on an error
(T-ENUM, T-DEFINE; probed today: a thrown error, already `ObjectKind::Error`, and a constructed one give
identical results on all of them); `instanceof`, `name`, `message` of every error; JSON.parse revivers (E0's
walk does not test the kind; `parse_reviver_visits_each_non_array_kind`).

**Speed.** Measured on the same binary, 200 000 iterations, 3 runs, on an error with eight added properties
(`scratchpad/e1r6/b_*.js`). Today a thrown error takes the general path that a constructed error would move
to if E1 only changed the kind:

| Operation | constructed (`Ordinary` path) | thrown (general path) |
|---|---|---|
| `{...e}` | 117-126 ms | 195-242 ms |
| `Object.assign({}, e)` | 196-251 ms | 267-280 ms |
| `Object.keys(e)` | 52-54 ms | 56-57 ms |
| `for (k in e)` | 118-133 ms | 117-118 ms |
| `Object.defineProperty(e, …)` | 133-160 ms | 131-137 ms |
| `new TypeError('m')` | 57-64 ms | — |
| `try { null.x } catch` | — | 68-78 ms |

So spread would be about 1.7 times slower without §1.4. With §1.4 a constructed error stays on the path it is
on today and a thrown error moves onto it. Error construction gains one kind write; a clone of an error gains
one `Get` and four own-property lookups. **What E1b measures** (§4.3): the same twelve scripts on release
builds of E1b's base and head; the constructed rows within run-to-run noise of base, the thrown rows of spread
and `Object.assign` not slower.

### (ii) The split: two PRs

| PR | Content | Rough size | Files over 1000 lines |
|---|---|---|---|
| **E1a** | the uncaught-exception text without an error predicate (§1.9): `vm/error.rs`, `vm/tests/tests_exception_text.rs` | source −30 / +15, tests +50 | none |
| **E1b** | C1, C2, the clone's prototype by name and its own-property rule, the payload-free kind, the plain-store group (§1.1-§1.8), the native construct umbrella's corrections (§1.7) | source about +190 / −160 lines across the source files §1.7 lists, tests +600 (one new file) | `vm/object_kind.rs` (1702): one variant respelled, the file shrinks by two lines, no arm grows (§1.7) |

Why two: E1a has its own observable surface (the diagnostic text), shares no function with E1b, and reverts
alone; by §2's criterion it is its own axis. Why not three: inside E1b the axes depend on each other (§2), and
the payload and the group are not axes. Either order is safe in code. E1's closing statement, "no site
recognises an error by its prototype", needs both, so the order is E1a → E1b and E1b's DoD runs the greps
(§4.3). Gates: the PM reads E1a's diff; E1b gets one code gate (PM 3273).

**Order against R-NAT (PM 3273, replacing PM 675's "E1 after R-NAT" for E1b only).** E1 lands first. The
conditions, and where each is met: the receiver step is one function, `error_receiver`, which R-NAT replaces
(§1.2); E1b's PR adds it to that umbrella's list of what is replaced and corrects the umbrella's other E1 lines
(§1.7); only an `Ordinary` receiver is promoted (§1.2).

## §0. Scope, premises, decisions

**The defect.** An error object made by a constructor (`new TypeError('x')`, `TypeError('x')`,
`new AggregateError([])`, `class E extends TypeError`, `new WebAssembly.CompileError()`), by `Promise.any`, or
by the Wasm bridge is an `ObjectKind::Ordinary`. Only the engine throw path (`vm_error_to_thrown`) makes an
`ObjectKind::Error`. So the VM has two representations of one thing, and each site that asks "is this an
error" answers by one or the other: Object.prototype.toString by the kind, structured clone and IndexedDB by
prototype identity (two different predicates), the uncaught-exception text by the kind or the prototype chain.

### §0.1 Scope

**In scope — one invariant, stated from both sides, and what keeps it free of side effects:**

- **Creation (C1)**: every object that the spec creates with an `[[ErrorData]]` slot is an
  `ObjectKind::Error`, and nothing else is. Error instances have the slot (ECMA-262 §20.5.4 Properties of
  Error Instances: "have an [[ErrorData]] internal slot whose value is undefined"); `Error.prototype` does not
  (§20.5.3: "is not an Error instance and does not have an [[ErrorData]] internal slot"), and neither do the
  NativeError, AggregateError and Wasm prototypes. Census: §1.1.
- **Recognition (C2)**: every site that decides "is this an error" keys on that kind. HTML's
  structured-serialize Error branch keys on the slot by name (§2.7.4 StructuredSerializeInternal step 18), as
  does Object.prototype.toString (§20.1.3.6 step 8). Census: §1.3. After E1 no site compares a prototype to
  decide it.
- **The kind's payload**: `ObjectKind::Error { name: StringId }` becomes payload-free (§1.2).
- **The clone's prototype (PM 365) and own properties (D1)**: `clone_error` picks the prototype from the
  serialized name (HTML §2.7.4 steps 18.1-18.2, §2.7.7 StructuredDeserialize steps 22.1-22.7), never from the
  source, and copies four named properties plus what a plain object's clone copies (§1.6).
- **The plain-store group (Rev 6)**: the five sites that take a fast path for `ObjectKind::Ordinary` take it
  for an error too, through one predicate (§1.4).
- **The uncaught-exception text (Rev 6, PR-E1a)**: formatted without asking whether the value is an error
  (§1.9).

**Not in scope** (each with an owner in §5): own NativeError prototypes, `EvalError`, the constructors'
`[[Prototype]]`, every other site that chooses a prototype, the per-name values of
`error_intrinsic_prototype`'s table, and the own `.name` that every elidex error constructor and the throw
path define on the instance (the spec defines `name` on the prototypes only, §20.5.3.3 / §20.5.6.3.3): all
**E2**. `InstallErrorCause`, `Error.isError`, AggregateError's step order, DOMException's `[[ErrorData]]` and
its serialization, the rest of HTML step 18 / step 22, and where the clone algorithm lives
(`#11-vm-structured-clone-layering-seam` stays open and is VM P4's, PM 3203).

### §0.2 Premises re-measured at `b79835d35`

| Premise | State | Evidence |
|---|---|---|
| The six plain error constructors share one `.prototype` | holds (`register_error_constructors`) | read |
| Constructed errors are `Ordinary`; toString is `"[object Object]"` for `new Error`, `new TypeError`, `TypeError('x')`, `new RangeError`, `new AggregateError`, a subclass instance | holds | probed (`p1b.js` row `tags`) |
| Thrown errors are `ObjectKind::Error { name }`; toString `"[object Error]"` | holds | probed |
| `do_new` pre-allocates an `Ordinary` (`new_receiver`), and `ensure_instance_or_alloc` returns `this` in construct mode; `super()` passes the derived frame's receiver (`dispatch_super_inner` → `construct_synchronous`) | holds | read |
| Recognisers by prototype: `is_error_like_proto` (structured clone, immediate prototype), `is_error_like` in `vm/host/indexeddb/value.rs` (chain walk), `is_error_like` in `vm/error.rs` (kind or chain walk) | holds; the third is new since Rev 5 | §1.3's command |
| `structuredClone(Object.create(Error.prototype))` is `instanceof Error`; a subclass instance clones as a plain object | holds | probed (`fake`, `sub`) |
| Both prereqs landed | Slice F: `vm/host/structured_clone.rs` (911 lines) + `vm/host/structured_clone_binding.rs` (#1018). E0: #1281, `internalize` branches on `array_len()` only | `git log`, read |

### §0.3 Premise notes

- **P-1 — three predicates, not one.** Structured clone compares the immediate prototype, IndexedDB walks the
  chain, the exception text accepts the kind or walks the chain. Three answers to one question.
- **P-2 — the creation census is wider than the constructors.** The three `WebAssembly.*Error` constructors
  share `error_ctor_impl`; the Wasm bridge (`wasm_error_to_js_value`) and `Promise.any`
  (`build_aggregate_error`) allocate errors themselves. Wasm JS API §5.10 Error Objects step 2.1 creates each
  class as "a new object, implementing the NativeError Object Structure"; PerformPromiseAny (ECMA-262
  §27.5.4.3.1) steps 5.b.ii.1 and 5.e.vii.1 reject with "a newly created AggregateError object". All three
  are in E1 (§1.1; OD-3).
- **P-3 — the precedent for a slot-bearing built-in.** Map / Set allocate their own object
  (`alloc_keyed_collection`); other ES-core built-ins reuse the `do_new` receiver (§1.2). Which shape is
  canonical is the native construct umbrella's decision, not E1's.
- **P-4 — AggregateError is correct only as a prototype object.** Its constructor's `[[Prototype]]` is
  `Function.prototype`, not %Error% (§20.5.7.2), as for the three Wasm constructors; `Error.prototype` has no
  `constructor` (§20.5.3.1). Axes A / B, so E2.
- **P-5 — the JSON reviver walk** visits every non-array object since E0 (#1281), so E1's kind change does not
  reach it. Kept green by E0's own cell.
- **P-6 — routing every `[[ErrorData]]` object to `clone_error` needs the by-name rule.** `clone_error` keeps
  the source prototype, so without §1.6 a subclass instance's clone would be `instanceof` the subclass, where
  §2.7.7 step 22 chooses by name. Decided by PM 365: the by-name rule is E1's.
- **P-7 — `ObjectKind::Ordinary` is a fast-path test in five places** (§1.4). An error that stops being
  `Ordinary` would leave all five.
- **P-8 — the clone's plain-object walk does not snapshot values.** `clone_properties` snapshots keys, then
  re-checks ownership and reads each key at its turn (#1142), as §2.7.4 step 28.4.1 does (§1.6).

### §0.4 Decisions

- **OD-1 / OD-2** — closed: the clone's prototype by serialized name (PM 365, §1.6); E0 landed as #1281.
- **OD-3 (Wasm in E1)** — include. Leaving the Wasm paths `Ordinary` keeps a second representation for
  objects that have the slot.
- **D-1 / D-2 / D-3 (Rev 6)** — no display predicate for the exception text, one formatting rule (§1.9); one
  predicate for the plain-store group, `has_plain_own_properties`, at all five sites (§1.4); E1a and E1b.
- **D-4 (Rev 7, the driver's D1)** — the clone's own properties: four names, then one walk shared with plain
  objects (§1.6). Rung: HTML §2.7.4 step 18.7 leaves it open, then "one issue, one way".

## §1. Design

**Layering.** Structured clone, the IndexedDB value check and the Wasm error bridge are algorithms over the VM
object graph with no engine-independent counterpart to route through; whether the clone algorithm belongs
under `vm/host/` is `#11-vm-structured-clone-layering-seam`'s, open. E1 changes how they classify and
allocate, adds no algorithm under `vm/host/` (step 18.2's comparison lives in core; the error's own-property
copy shrinks onto the walk already there, §1.6), and adds no API between layers (the condition of PM 3203's
order).

**ECS.** E1 reads and writes no ECS component: `ObjectKind`, prototypes and properties are VM heap state. One
cell depends on ECS-backed state without touching it: T-PROMO-UPGRADE reaches `error_entry` with an element
wrapper, an `ObjectKind::HostObject` whose identity is the per-VM `wrapper_store` and whose upgrade is driven
by the element's `CustomElementState` component. The fail-safe guard (§1.2) leaves that wrapper's kind alone.

### §1.1 Creation census

Found by concept (who allocates an error instance): every use of an error prototype outside tests and every
`ObjectKind::Error` write (§6). Eight creators (verified 2026-12-24 by §6's `error_prototype` command; the
remaining hits are registration, GC roots, comments and the three recognisers of §1.3).

| Creator | Site | Kind today | E1b |
|---|---|---|---|
| `Error`, `TypeError`, `ReferenceError`, `RangeError`, `SyntaxError`, `URIError` — construct and call mode | `error_entry` → `ensure_instance_or_alloc` | `Ordinary` | `error_receiver` (NEW) |
| `class E extends TypeError` — `super(...)` reaches the native with the derived frame's receiver | `dispatch_super_inner` → `construct_synchronous` → `error_entry` | `Ordinary`, `E.prototype` kept | same path, promoted in place, prototype untouched |
| `AggregateError` — construct and call mode | `native_aggregate_error_constructor` | `Ordinary` | `error_receiver` (NEW) |
| `WebAssembly.CompileError` / `LinkError` / `RuntimeError` | the three `native_wasm_*_error_constructor` | `Ordinary` | `error_receiver` (NEW) |
| engine throw — `VmError` → JS value | `vm_error_to_thrown` | `Error { name }` | `create_error_object` (NEW); payload dropped |
| `Promise.any` rejection | `build_aggregate_error` | `Ordinary` | `create_error_object` (NEW) |
| Wasm bridge | `wasm_error_to_js_value` | `Ordinary` | `create_error_object` (NEW) |
| structured clone of an error | `clone_error` | copies the source kind, on the source prototype | always `create_error_object` (NEW) on `error_intrinsic_prototype(name)` (§1.6) |

**Not creators** (checked): `Error.prototype`, `AggregateError.prototype` and the Wasm prototypes are ordinary
per spec; DOMException is a platform object (§1.5).

### §1.2 Mechanism — how `[[ErrorData]]` reaches a pre-allocated receiver

`do_new` allocates the receiver `Ordinary` from `ctor.prototype` before the native body runs, and a native
constructor with a slot promotes that receiver's kind in place, leaving its prototype alone (so a subclass
keeps newTarget.prototype). `git grep -n '\.kind = ObjectKind::'` outside tests has 42 hits (verified
2026-12-24): four named helpers in `vm/inner.rs` (`promote_to_string_wrapper`, `promote_to_number_wrapper`,
`promote_to_date`, `promote_to_boolean_wrapper`), `promote_to_array` in `vm/array_length.rs`, and inline
writes in the WebIDL constructors and the Promise constructor. E1 uses the named-helper spelling, beside
`create_date` / `promote_to_date`.

- `promote_to_error` (NEW, `vm/inner.rs`): sets `ObjectKind::Error` **only if the receiver's kind is
  `Ordinary`**; any other kind is left as it is. Fail-safe (PM 370): an unknown receiver falls to "not
  promoted", today's behaviour, never to "kind overwritten". Three receivers that are not a fresh object of
  `do_new`'s reach an error constructor, each until R-JS (its child R-JS-3, native construct umbrella §4.2),
  after which a native only ever receives a fresh `Ordinary`:
  - **(a) custom-element upgrade.** After `Object.setPrototypeOf(X, TypeError)`, `invoke_upgrade`'s
    `construct_synchronous` call reaches `error_entry` through `super()` with the element's `HostObject`
    wrapper as the receiver. Overwriting that kind would orphan the element's identity. E1 keeps base
    behaviour (probed, `q2.js`: the upgrade does not throw, `el.tagName` works, `el.name === 'TypeError'`),
    which is a known deviation: in HTML §4.13.5 *upgrade an element*, step 11.3 constructs C, whose `super()`
    reaches %TypeError% and creates a fresh object, so step 11.4's SameValue test fails with a TypeError and
    the element is not upgraded; `el.name` is `undefined`. T-PROMO-UPGRADE pins the base value. R-JS is the PR
    that turns the cell to the spec outcome and retires M18; the class is
    `#11-vm-native-ctor-receiver-promotion-admission`'s, which R-NAT closes.
  - **(b) a second `super()`** in `class E extends TypeError`. The receiver is already initialised, and
    `error_ctor_impl` defines `name` / `message` with the define-new `define_shaped_property`: a
    `debug_assert` in `shape_add_transition` in debug builds (read), duplicate own keys in release (probed,
    `q1.js`: `Object.getOwnPropertyNames` has four entries). The spec answer is a ReferenceError at SuperCall
    step 9 BindThisValue (§13.3.7.1). E1 does not change it (on the second call the receiver is already
    `Error`, so the guard leaves it alone) and pins no cell (it would panic in debug builds). Owner:
    `#11-vm-derived-constructor-this-binding`, closed by R-JS.
  - **(c) a DOMException, then an error constructor**: `class D extends DOMException` calls `super()`, then
    `Object.setPrototypeOf(D, TypeError)`, then `super()` again. The receiver is an `Ordinary` with a
    `dom_exception_states` row (probed, `c.js`), so the guard does promote it: it tags `"[object Error]"` and
    clones as an error, where main tags `"[object Object]"` and clones a plain object (probed; summary row 1).
    The spec answer is (b)'s ReferenceError. No cell; R-JS ends it.
- `create_error_object` (NEW, `vm/inner.rs`, beside `create_date`): allocates an `ObjectKind::Error` on a
  given prototype — the four engine creators of §1.1.
- `error_receiver(ctx, this, prototype) -> ObjectId` (NEW, `vm/natives.rs`): `ensure_instance_or_alloc`, then
  `promote_to_error`. The one receiver step of all ten constructors, and so the one body R-NAT's helper
  replaces. `error_ctor_impl` stays the init step its docstring says it is. In call mode the fresh object
  gets the prototype the caller passed, which is "If NewTarget is undefined, let newTarget be the
  active function object" (§20.5.1.1 step 1, §20.5.6.1.1 step 1, §20.5.7.1.1 step 1) as far as E1 can follow
  it; which prototype that is per constructor is E2's.

**Order against the spec.** OrdinaryCreateFromConstructor (§10.1.13) with « [[ErrorData]] » is step 2 of each
constructor, before step 3's `? ToString(message)`; `error_receiver` runs before `error_ctor_impl`.
AggregateError's receiver comes after its iterator walk today; that order is SD-3 (§5), unchanged.

**The payload.** No site reads `name` for behaviour: the throw path writes it, `clone_error` copies it, and
every other site matches `{ .. }` (§1.3's table). The spec slot carries no value (§20.5.4). A payload on
constructed errors would be a second source of truth beside the `name` property, which is what
`Error.prototype.toString` (§20.5.3.4) and HTML step 18.1 read. **The variant becomes payload-free
`ObjectKind::Error`**, its sites respelled.

### §1.3 Recognition census

Every site that names `ObjectKind::Error`, and every site that compares against an error prototype to decide
"is this an error" (`git grep -n -P 'ObjectKind::Error\b' b79835d35 -- crates/` → 14 lines in 8 files, verified
2026-12-24, control: the same expression with `Date` finds 8 files; `git grep -n -i -P
'error_like|is_error\b|isError' b79835d35 -- crates/` outside tests). No crate outside `elidex-js` matches a
kind.

| Site | Today | E1 | Same behaviour for an error after E1? |
|---|---|---|---|
| Object.prototype.toString — `native_object_prototype_to_string`'s arm (§20.1.3.6 step 8) | the kind | respelled | now true for every constructed error (summary row 1) |
| structured clone — `classify`'s `Error` arm | the kind → `CloneKind::Error` | respelled | yes; now reached by constructed errors too |
| structured clone — the `CloneKind::Ordinary if is_error_like_proto` guard in `clone_recursive`, and `is_error_like_proto` | an `Ordinary` whose immediate prototype is `error_prototype` / `aggregate_error_prototype` | **deleted** | a real error arrives by the kind arm; a forged one becomes a plain object (rows 2-4) |
| structured clone — `clone_error`'s `match` on the source kind | copies `Error { name }` or `Ordinary` | always `create_error_object`; the `Ordinary` arm goes | §1.6 |
| IndexedDB — `reject_non_json_storable`'s `Error` arm | the kind → reject | respelled, kept | yes |
| IndexedDB — the `Kind::Ordinary` branch's `is_error_like` chain walk, and `is_error_like` | an `Ordinary` whose chain reaches either prototype | **deleted** (dead after E1: M12) | rows 10-11 |
| uncaught-exception text — `is_error_like` in `vm/error.rs`, called by `error_like_text` | the kind, or a chain that reaches `Error.prototype` | **deleted by E1a**; no predicate replaces it, and the caller is renamed `name_message_text` | §1.9 |
| GC — `trace`'s no-edge arm | shared with `Ordinary` | respelled | yes |
| `vm_error_to_thrown` | writes the kind | `create_error_object` | — |

The remaining `error_prototype` uses are allocations (§1.1), registration (`register_error_constructors`,
`install_wasm_error_classes`, DOMException's prototype) and GC roots. `Error.prototype.toString`
(`native_error_to_string`) checks only "is an Object", as §20.5.3.4 step 2 does. The `is_error` local in
`vm/host/indexeddb/request.rs` is unrelated. `Error.isError` does not exist (SD-2).

**HTML structured serialize.** §2.7.4 step 18 is the Error branch, keyed on "has an [[ErrorData]] internal
slot and value is not a platform object". A value without the slot that is not a platform object, not an
Array, not callable, not exotic and has no internal slot beyond [[Prototype]], [[Extensible]] and
[[PrivateElements]] falls to step 25 (the ordinary object): steps 19 and 22-24 are tested first and none
applies. So `Object.create(Error.prototype)` is an ordinary object, and a subclass instance, a re-prototyped
error and the Wasm errors are errors.

### §1.4 Every site that treats `ObjectKind::Ordinary` specially

`git grep -n 'ObjectKind::Ordinary' b79835d35 -- crates/ ':!crates/script/elidex-js/src/vm/tests' |
/usr/bin/grep -v 'kind: ObjectKind::Ordinary'` → 16 lines (verified 2026-12-24); the excluded form is
allocation, 169 lines. No file imports the variants by glob or alias (`git grep -n -P
'\buse\b.*ObjectKind::|ObjectKind as '` → no output; control: the first half with `PropertyValue::` finds the
import in `vm/shape_ops.rs`), so a site can tell `Ordinary` from
`Error` only by naming one of them, and this table with §1.3's is the whole population.

| Site | What `Ordinary` selects | An `Error` today (thrown) | Decision |
|---|---|---|---|
| `get` of `OwnKey` (`vm/array_index.rs`) | read the checked slot directly (`resolve_slot`, which calls a getter through `call_getter` since #1283) | general `get_element` by key: same value, second lookup | **group** |
| `ordered` of `OwnSnapshot` (`vm/array_index.rs`) | `KeySource::Ordinary`: `next_value` reads the slot directly | `KeySource::Exotic`: goes through `OwnKey`'s `get` | **group** |
| `enumerable_strings` of `OwnSnapshot` (`vm/array_index.rs`) | attributes read from the shape, no descriptor copy | per-key descriptor | **group** |
| `define_exotic` (`vm/exotic_define.rs`, #1275) | early `Definition::Ordinary` | falls through the window, typed-array, legacy and String-index tests, none of which matches an error, to the same `Definition::Ordinary` | **group** |
| `define_own_property_or_throw` (`vm/shape_ops.rs`, #1275) | skips `define_exotic` and the descriptor conversion | calls `define_exotic`, same result | **group** |
| `classify`, `clone_error` (`vm/host/structured_clone.rs`) | plain-object clone / the kind copy | own arm | §1.3 |
| `reject_non_json_storable` (`vm/host/indexeddb/value.rs`) | walk as a JSON container | own arm (reject) | §1.3; no change |
| `trace` (`vm/gc/trace.rs`) | no GC edge | same arm | no change |
| `plain_array_chain` (`vm/ops_element.rs`) | tests the kind of `Object.prototype` itself | not a receiver test | not affected: `Object.prototype` is never an error |
| six comments (`vm/globals_fundamentals.rs`, `vm/host/dom_exception.rs`, `vm/host/dom_rect.rs`, `vm/host/wasm/namespace.rs`, two in `vm/host/structured_clone.rs`) | — | — | the guard comment goes with the guard (§1.8); the rest describe other objects |

In tests, one assertion names the kind (`object_alloc_and_access` in `vm/tests/tests_core_eval.rs`, on an
object it allocates itself): not affected.

**The group.** The five "group" sites ask one question: are this object's own properties exactly its
`storage`, with the ordinary internal methods (ECMA-262 §10.1)? §20.5.4 says error instances "are ordinary
objects", and the VM stores nothing of an error outside `storage`. So:

- `has_plain_own_properties` (NEW), a method of `ObjectKind` (in `vm/ops_property.rs` beside
  `has_virtual_names`, the existing kind predicate about own properties; not in `vm/object_kind.rs`, which is
  over 1000 lines): `matches!(self, Self::Ordinary | Self::Error)`. Its docstring states the question above
  and that the membership is VM-defined: it lists the kinds whose fast path has been checked, not every kind
  the question is true of.
- The five sites call it in place of `matches!(…, ObjectKind::Ordinary)`. `Array` keeps its own arm where it
  has one. One definition, five callers: a later kind joins by one edit.
- Results do not change, by reading (each fast path is the general path minus tests that cannot match an
  error) and by the probe (a thrown and a constructed error agree today on for-in, `Object.keys` / `values`
  / `entries`, spread, `Object.assign`, `getOwnPropertyNames`, `JSON.stringify`, `Object.defineProperty`).
  T-ENUM and T-DEFINE hold the results; T-GROUP-UNIT holds the membership; §4.3 measures the speed.
- Other slot-only kinds (Date, RegExp, the Number and Boolean wrappers, Promise, the collections) also answer
  the question with yes and stay on the general path. Adding them is a speed-only change outside E1; a
  candidate for the PM, no slot is minted here.

**Kind-agnostic consumers** (no change): property storage and inline caches (keyed on shapes), `JSON.stringify`
(branches on Array, Date and the wrappers), the JSON shortcut behind worker `postMessage` and `history.state`
(`vm/host/structured_serialize.rs`), JSON.parse's `internalize` (P-5).

**Consumers of `clone_value`**: `native_structured_clone`, IndexedDB's `clone_for_storage` and
`native_window_post_message`. `check_pending_transfer` (a non-empty transfer list) calls `clone_recursive`
directly for its getters and errors, and discards the graph. All four see §1.3 and §1.6 identically, through
`clone_recursive` (§6's command).

### §1.5 DOMException and the Wasm errors

- **Wasm errors have `[[ErrorData]]`** (P-2). After E1 their toString is `"[object Error]"`, structured clone
  routes them to `clone_error` (prototype %Error.prototype%: their names are not among step 18.2's seven),
  and IndexedDB rejects them like every other error.
- **DOMException**: that its *instances* have `[[ErrorData]]` is a reading of Web IDL §3.14.1 DOMException
  custom bindings, whose sentence "It also has [[ErrorData]] and [[Stack]] slots, like all built-in
  exceptions" has the interface prototype object as its literal subject. HTML step 18's "and value is not a
  platform object" exists for this case: a DOMException serializes by its own [Serializable] steps (Web IDL
  §4.4), never by step 18. **E1 does not change DOMException's recognition** (§1.2 (c) aside): it stays
  `Ordinary` with its state in `dom_exception_states`, so no E1 classifier sees it as an error, which is what
  step 18 requires. A predicate that admits a platform object is `#11-vm-error-iserror`'s (its only consumer,
  SD-2); DOMException's clone is `#11-domexception-serializable`'s (SD-4).

### §1.6 The clone: prototype by serialized name (PM 365), own properties by D1

HTML decides the clone's prototype from the serialized name and from nothing else:

- StructuredSerializeInternal (§2.7.4) step 18.1 `Let name be ? Get(value, "name")`; step 18.2 "If name is
  not one of "Error", "EvalError", "RangeError", "ReferenceError", "SyntaxError", "TypeError", or "URIError",
  then set name to "Error"".
- StructuredDeserialize (§2.7.7) step 22: 22.1 prototype = %Error.prototype%; 22.2-22.7 one step per
  remaining name; 22.9 `OrdinaryObjectCreate(prototype, « [[ErrorData]], [[Stack]] »)`.

**The design.**

- `ErrorName` (NEW, `vm/globals_errors.rs`): a closed enum of the seven names, the seven intrinsics steps
  22.1-22.7 can name. No existing type has this set (`VmErrorKind` has no `Error` / `EvalError` and carries
  non-error variants).
- `serialized_error_name(vm, name: JsValue) -> ErrorName` (NEW, `vm/globals_errors.rs`): step 18.2. A
  `JsValue::String` whose content is one of the seven gives that name; any other string and any non-String
  give the `Error` variant (step 18.2 compares the value, it does not `ToString` it). In core, so E1 adds no
  algorithm to the host clone file.
- `error_intrinsic_prototype(name: ErrorName) -> Option<ObjectId>` (NEW, a `VmInner` method in
  `vm/globals_errors.rs`): an exhaustive `match`, one arm per name. **In E1 every arm returns
  `self.error_prototype`**, which is what %TypeError.prototype% and its siblings are in elidex until E2. E2
  changes the arms' values and nothing else. **Realm**: %Error.prototype% is read as targetRealm's; a
  `VmInner` field is the existing form for every intrinsic (one realm per `VmInner`), and this is one more
  site of the B1 multi-realm rewrite, not a new shape.
- `clone_error(vm, src, memo)`, in this order:
  1. push `src` on the VM stack: the file's rule for a value held across a call. Nothing can collect there
     today (`gc_enabled` is off inside a native, the script it re-enters included, and `call_dispatch` roots
     `this`), so removing the push is an equivalent mutant (M26);
  2. `name = vm.get_property_value(src, "name")?` — `Get` (§7.3.2): a getter runs, its abrupt completion
     propagates out of the clone;
  3. `serialized_error_name(vm, name)`;
  4. if `src` has an own data property `message`, push its value and apply `ToString` to it (steps 18.3-18.4),
     keeping the attributes read before; an accessor or no `message` gives none. This precedes `dest`, and the
     push keeps the value alive while `toString` runs page code;
  5. `create_error_object(vm.error_intrinsic_prototype(name))` (step 22.9);
  6. `remember(vm, memo, src, new_id)` — **before any child is visited** (CS acceptance condition; today's
     order);
  7. **(a)** for each of `name`, `message`, `cause`, `errors`, in that order: `message` is step 4's string with
     the source's attributes; the other three are taken if `src` has them now as an own data property, enumerable
     or not, and defined with the source's attributes. `name` is copied only where its value is a String (any
     other value is left out and does not throw); `cause` and `errors` are cloned recursively. An accessor under
     one of the four is not copied;
  8. **(b)** `clone_enumerable_properties(vm, src, new_id, memo, skip)` (NEW, private): what `clone_properties`
     does after its own `remember` (snapshot the enumerable string keys, then for each re-check ownership, Get,
     clone, CreateDataProperty), moved into a function that both call. `skip` is the list of names left out of
     the snapshot: the four here, none for a plain object or an Array. One implementation.

  The `src_proto` parameter and its two arguments in `clone_recursive` go, and so does today's snapshot of
  `(key, value, attributes)`. The name read precedes the memo entry, as step 18.1 precedes step 27
  (`Set memory[value]`): the getter's result is compared, never cloned, so no cycle can pass through it; step 4's result is a string, so none passes
  through `message` either. Because
  (b) skips the four, each is defined at most once, whatever a getter does to the source in between.
- **What of this is VM-defined.** Step 18 requires the name and the message. Step 18.7 says user agents
  "should attach" any interesting accompanying data and does not say which. So `cause`, `errors`, their
  attributes, the String-only rule for `name`, all of (b), and the dropping of hidden properties of other names and of Symbol keys are
  VM-defined, and `clone_error`'s docstring says so. (a) is the set the error constructors define; (b) is what
  the page would get if the error were a plain object, so a subclass, Wasm or re-prototyped error loses no
  enumerable property by moving to `clone_error`, accessors under the four names aside (row 2a). `stack` is
  not filtered: the VM defines none (probed), and one that a script sets is an ordinary property.
- **The gap to the spec that stays** → `#11-structured-clone-error-record-fidelity`: an accompanying value
  whose clone throws makes the whole clone throw (N1, N3, N4); the clone's `message` keeps the source's
  attributes where steps 22.10-22.11 make it writable, non-enumerable and configurable; [[Stack]] (step 18.5);
  and the clone's own string `name` (a cloned AggregateError has an own `name` `"AggregateError"` on %Error.prototype%).
- **Nothing is stale.** The walk reads per key (P-8), so an error's `name` getter that writes a later property
  of the containing object gives `2` (probed with an ordinary getter in its place), §2.7.4 step 28.4.1's answer;
  with (b), a getter that writes a later property of the error itself gives `2` too (`1` on main).

**IndexedDB.** `clone_for_storage` clones through `clone_value`, then `reject_non_json_storable` walks the
clone. After E1 every `[[ErrorData]]` object's clone is `ObjectKind::Error` and is rejected by the kind arm;
the chain walk is dead (M12) and deleted. No storable type is added: the only value that newly stores is the
plain-object clone of a row-4 object (summary row 11). The storage format does not change. The message stays
`reject_unstorable`'s, which already says that storing the type is deferred; its docstring gains "VM-defined",
and no second message is added (D2). An error whose copied property is uncloneable fails earlier, in
`clone_value`, with that function's message ("Function could not be cloned.").

### §1.7 Touch-time line counts and in-flight overlap

Sizes at `b79835d35` (`wc -l`), the files over 850 lines: `vm/natives.rs` 872, `vm/ops.rs` 936,
`vm/shape_ops.rs` 946, `vm/gc/trace.rs` 924, `vm/host/structured_clone.rs` 911 (E1b shrinks it). The others
E1 touches are below 700: `vm/inner.rs`, `vm/globals_errors.rs`, `vm/natives_promise_combinator.rs`,
`vm/host/wasm/errors.rs`, `vm/host/indexeddb/value.rs`, `vm/natives_symbol.rs`, `vm/array_index.rs`,
`vm/exotic_define.rs`, `vm/ops_property.rs`, `vm/error.rs` (E1a), and the test files of §4.1. None passes 1000
with E1's change (the largest growth is `vm/natives.rs`, about +15).

- **`vm/object_kind.rs` (1702)** is the one file over 1000 that E1 touches. Its split is assigned to
  umbrellas 6, 7 and 10 (`docs/plans/2026-07-vm-p4-touch-time-split-record.md`, the `object_kind.rs` entry).
  E1b's edit respells one variant, shrinks the file by two lines and grows no arm, so it does not pre-empt
  that verdict; the new predicate goes to `vm/ops_property.rs` for the same reason.
- **`vm/tests/tests_custom_elements.rs` (1034)** is not touched: T-PROMO-UPGRADE's harness is in the new file.

**In flight** (re-derive cites on whichever lands second; none shares a decision with E1 except the first):

- **R-JS, then R-NAT** (native construct umbrella). R-JS (children 2 and 3 not landed) ends §1.2's three
  receiver paths; R-NAT replaces `error_receiver`'s body.
- **CS's errors-constructor PR** (PM 3203): expected in `vm/natives.rs` / `vm/globals_errors.rs`. Its content
  is not known to this memo (§7).
- **The `super` umbrella** (`docs/plans/2026-12-vm-super-properties.md` on its plan branch): E1 edits neither
  `vm/dispatch_class.rs` nor `construct_synchronous`.

**What E1b's PR corrects in `docs/plans/2026-11-vm-native-construct-contract.md`** (not edited before then):
§1.2, the `ensure_instance_or_alloc` / `promote_to_*` row ("14 calls", "6 calls": E1b leaves 10 and 7); §4.2's
DoD, R-JS flips T-PROMO-UPGRADE and retires M18; §4.3 "Deleted", add `error_receiver` and correct the count of
`.kind =` lines (43 after E1b by §6's command); §4.6, add `error_receiver` to wire #5's zero list; §4.7 (no
receiver-admission gate, "landed or planned to be deleted"), §5.1's admission row ("a guard that is no longer
written") and §5.4 ("no guard is written"), the exception PM 3273 gave: one kind test, in one function
(`promote_to_error`), until R-JS / R-NAT; §5.2, the rows of the two E1 slots; §5.4, the Re-eval note that has
E1 follow R-NAT and Slice F; §6, E1 lands before R-NAT, M18 is retired by R-JS with T-PROMO-UPGRADE's flip
instead of withdrawn, the kind is `ObjectKind::Error` without `{ name }`, and "Today's text" becomes the
landed code; §9.1 steps 11 and 15 and §9.2, E1 does not wait for R-NAT. In
`docs/plans/2026-11-vm-native-construct-r-js.md`: R-JS-3's cells (§4.3) name T-PROMO-UPGRADE's flip and M18's
retirement.

### §1.8 Comments E1 rewrites (stale invariants)

- `vm/host/indexeddb/value.rs`: the comments of the `ObjectKind::Ordinary` arm ("UNLESS it is error-like") and
  of the `Kind::Ordinary` branch (constructed errors "allocate `Ordinary`") go with the chain walk;
  `reject_unstorable`'s docstring gains "VM-defined" (§1.6).
- `build_aggregate_error`'s docstring ("The shape kind remains `Ordinary` …"): rewritten.
- `vm/host/structured_clone.rs`: the guard comment in `clone_recursive` (deleted with the arm);
  `clone_error`'s docstring (the payload and source-prototype sentence, the "a defect, slot
  `#11-vm-native-error-prototypes`" sentence, which E1 fixes, and "`stack` … is deliberately dropped"), its
  kind-copy comment and its "§20.5.1.1 replicates" comment; the module header's "error snapshots".
  `error_subclass_proto_preserved`'s "verify the drop of non-standard `stack`" (it verifies no such thing).
- Three docstrings cite `Get` as §7.3.1; it is §7.3.2: `get_property_value` in `vm/shape_ops.rs` and in
  `vm/native_context.rs`, and the "`HasProperty` + `Get`" one in `vm/native_context.rs`.
- `tests_object_constructor.rs`'s "NB: `new Error('e')` tags "[object Object]"" comment, with its assertion
  (§4.1).
- E1a: `exception_text`'s and `error_like_text`'s docstrings ("A thrown Error-like object"), and the module
  comment of `tests_exception_text.rs`.

### §1.9 The uncaught-exception text needs no error predicate (PR-E1a)

`exception_text` builds the text of an uncaught exception, running no script: the line `report_exception`
prints, the error `ElidexJsEngine::eval` returns, and the timer drain's line and result. Today a thrown object
gets the `Error.prototype.toString` form only if `is_error_like` accepts it (the kind, or a chain that reaches
`Error.prototype`); any other object prints as the `Debug` form of the `VmError`.

**Spec.** HTML §8.1.4.6 *extract error information* step 3 sets the message to "implementation-defined values
derived from exception": the text is VM-defined, and no clause ties it to `[[ErrorData]]`. The algorithm the
text imitates, `Error.prototype.toString` (ECMA-262 §20.5.3.4), is generic: step 2 requires only an Object.

**The two candidate programs** (texts read from `error_like_text` / `data_property_text`, not run: the probe
binary prints its own panic text, not this line):

| Program | Main | Kind only | Rule below |
|---|---|---|---|
| `throw Object.create(TypeError.prototype)` | `Uncaught Error` (`name` is the shared prototype's data property; `message` is `""`) | `VmError { kind: ThrowValue(Object(ObjectId(…))), … }` | `Uncaught Error` |
| `function MyErr(m){ this.message = m; } MyErr.prototype = Object.create(Error.prototype); MyErr.prototype.name = 'MyErr'; throw new MyErr('x')` | `Uncaught MyErr: x` | the `Debug` form | `Uncaught MyErr: x` |

Kind only makes both worse, and the second is worth protecting: it is how code written before class syntax
defines its own exceptions, the thrown object has no `[[ErrorData]]` by the spec, and this text is all the
engine reports when a page script dies. A separate display predicate would be a second recogniser.

**Decision (D-1): neither. Format every thrown object by one rule and ask no "is this an error".**

1. A DOMException's text comes from `dom_exception_states`, as today (a state lookup, not a prototype test).
2. Otherwise read `name` and `message` with `data_property_text` (data properties holding a primitive, own or
   inherited; no getter, no `ToString` of an object).
3. Neither is readable → the `Debug` form, as today.
4. Otherwise `Error.prototype.toString` steps 4 and 6-9: an unreadable `name` is `"Error"`, an unreadable
   `message` is empty, an empty part is dropped. If nothing is left (`throw {name: ''}`), the `Debug` form.

Reasons, in rank order: the spec leaves the text open and the algorithm imitated has no error test; "one
issue, one way": `[[ErrorData]]` keeps exactly one recognition, because this site stops being a recogniser; and
the rule is smaller than what it replaces (`is_error_like` and its chain walk are deleted; `error_like_text`,
which no longer asks "error-like", is renamed `name_message_text`). What changes: a thrown non-error with a
readable `name` or `message` prints it instead of the `Debug` form (`throw {message: 'x'}` → `Uncaught Error:
x`, `throw Math.max` → `Uncaught max`). `throw function f(){}` stays the `Debug` form: an ordinary function has
no `name` in this VM (probed; `#11-vm-ordinary-function-name-length`).

## §2. Edge density, derived from the cell bodies

Criterion: an axis is evidenced only by a failure that occurs while the others pass. Base evidence is from
the probes; the "fails alone" column is derived from the §4.1 cell bodies, and the post-implementation mutant
run records the measured result.

**Coupled invariants** (each one the design satisfies, then each pair's meeting point):

- **C1, creation** — every `[[ErrorData]]` creator makes the kind. Mutants M1-M7, M9, M19.
- **C2, recognition** — every classifier keys on the kind. Mutants M8, M10, M11.
- **B-clone, the clone's prototype by serialized name** — including the step-18.1 / 18.2 name read (PM 370).
  Mutants M13, M15, M16, M17.
- **Own properties of the clone (D1)** — four names, then the plain object's walk without them. Mutants
  M22-M24, M27-M31.
- **Memo order** — the clone's memo entry exists before any child of the error is visited, and after the
  name read. Mutants M20, M25.
- **Receiver admission** — an axis that E1 pins and does not take (PM 370). Mutant M18.
- **Text (E1a)** — the uncaught-exception line depends on no error test. Mutants MT1-MT4. Shares no site with
  the others; that is why it is its own PR.
- **Not axes**: the payload removal (no site reads the value) and the plain-store group (result-equivalent
  by construction; M21 is killed at unit level only).

| Pair | Where they meet | Separated by |
|---|---|---|
| C1 × C2 | no shared site; only through the kind value | M1 (T-TAG fails, T-CLONE-FAKE passes) vs M8 (the reverse) |
| C1 × B-clone | one call in `clone_error`: `create_error_object` on `error_intrinsic_prototype(name)` | M9 (T-CLONE-KIND fails, prototype rows pass) vs M13 (the reverse) |
| C1 × receiver admission | `promote_to_error`: it makes the kind, and tests `Ordinary` | M1 (T-TAG fails, T-PROMO-UPGRADE passes) vs M18 (the reverse) |
| C2 × B-clone | no shared site (`clone_recursive`'s guard and IndexedDB's branch vs inside `clone_error`) | M8 vs M13 |
| B-clone × memo order | `clone_error`'s steps 2 and 6: the `Get` runs script before the memo entry exists | M15 (T-CLONE-NAME-GET fails, T-CLONE-MEMO passes) vs M20 (the reverse) |
| C1 × own properties | a subclass, Wasm or re-prototyped error moves from the plain walk to `clone_error`, so what it keeps and what throws is now (a) + (b)'s | M1 (T-TAG fails; T-CLONE-OWN's subclass rows but 8 pass) vs M22 (the reverse) |
| own properties × B-clone, × memo order | `clone_error`'s steps 2, 4, 7, 8: `name` is read by Get for the prototype and as a data property for the copy; (a) and (b) recurse after the memo entry | M13 / M20 vs M23 / M24 |
| C1 × memo order | a constructed error now reaches `clone_error`, so its cycles depend on `remember` there instead of in `clone_properties` | M1 (T-TAG fails; T-CLONE-MEMO's identity rows pass through the plain walk) vs M20, M25 |
| C1 × the group | `promote_to_error` moves an object out of `Ordinary`; the predicate keeps it on the fast paths | T-ENUM / T-DEFINE (results), T-GROUP-UNIT (membership) |
| C2 × IndexedDB's storable set | the kind arm is the only rejection left | M10 (the `err:` row) vs M8 (T-IDB-FAKE) |
| receiver admission × C2, × B-clone, × own properties, × memo order; C2 × own properties | no shared site | M18 vs M8 / M13 / M22 / M20 |
| text × every other | no shared site (E1a) | MT1-MT4 fail only `tests_exception_text.rs` cells |

**E1b is a terminal unit** of four taken axes plus the memo order: PM 365 placed B-clone beside C, D1 the own
properties; it is a plan-reviewed slice under an approved umbrella; and the axes depend on each other. **C1
needs both clone rules**: once the kind is made, `classify`'s arm routes subclass and Wasm instances to
`clone_error`, which today keeps the source prototype (P-6) and copies hidden and Symbol-keyed values, so a
function there would newly throw. **C2 needs C1** (alone it makes every constructed error unclonable as an
error, a regression of `error_subclass_proto_preserved`). **Re-slice trigger**: the mutant run finds a mutant
that fails alone and breaks an invariant none of these owns, other than receiver admission.

## §3. Spec coverage map

Numbers from `.claude/tools/webref` `aoid` / `heading` / `dfn`, step text from `body` (§6 lists the commands,
re-run on 2026-12-24). The preflight counts K = 5 specs and recommends a split; the three extra specs are not
extra subsystems (IndexedDB consumes HTML's algorithm, the Wasm JS API row says which objects the ECMA-262
creation rows cover, the Web IDL row touches nothing), and the split actually taken is §2's, by measured axes.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §20.5.1.1 Error ( message [ , options ] ) | 1-2 | NewTarget undefined → active function; OrdinaryCreateFromConstructor with « [[ErrorData]] » | `error_entry` → `error_receiver` (NEW) | ✓ both modes | yes — any newTarget, any message |
| ECMA-262 §20.5.6.1.1 NativeError ( message [ , options ] ) | 1-2 | same, ×5 (EvalError absent: E2) | the five native constructors → `error_entry` | ✓ the five that exist | yes |
| ECMA-262 §20.5.7.1.1 AggregateError ( errors, message [ , options ] ) | 1-2 | same | `native_aggregate_error_constructor` → `error_receiver` (NEW) | ✓ | yes |
| ECMA-262 §10.1.13 OrdinaryCreateFromConstructor ( ctor, intrinsicDefaultProto [ , internalSlotsList ] ) | 2, 3-5 | the slot list « [[ErrorData]] » on the object whose prototype came from newTarget (subclass included) | `new_receiver` (step 2) + `promote_to_error` (NEW; steps 3-5) | ✓ construct, call, super | yes — `class E extends TypeError` |
| ECMA-262 §5.2.4.2 Throw | — | "throw a TypeError exception" creates an [[ErrorData]] object | `vm_error_to_thrown` → `create_error_object` (NEW) | ✓ every `VmErrorKind` | yes — any operation that throws |
| ECMA-262 §20.5.4 Properties of Error Instances | — | instances are ordinary objects with [[ErrorData]] (value undefined); the prototypes have none (§20.5.3) | the payload-free variant; `has_plain_own_properties` (NEW) | ✓ | no |
| ECMA-262 §27.5.4.3.1 PerformPromiseAny ( iteratorRecord, ctor, resultCapability, promiseResolve ) | 5.b.ii.1, 5.e.vii.1 | "a newly created AggregateError object" | `build_aggregate_error` → `create_error_object` (NEW) | ✓ both rejection points share the builder | yes — every input rejects |
| ECMA-262 §20.1.3.6 Object.prototype.toString ( ) | 8 | [[ErrorData]] → "Error" (steps 15-16's tag override unchanged) | `native_object_prototype_to_string` | ✓ | yes |
| ECMA-262 §20.5.3.4 Error.prototype.toString ( ) | 2, 4, 6-9 | generic over any Object; the default name; empty parts dropped — imitated without script by the report text (E1a) | `exception_text`, `name_message_text` (`error_like_text`, renamed by E1a) | ✓ readable / unreadable × name / message | yes — any thrown value |
| ECMA-262 §7.3.25 CopyDataProperties ( target, source, excludedItems ) | — | spread of an error: own enumerable keys, each by Get | `OwnSnapshot`'s `ordered` / `next_value_excluding`, through the predicate | ✓ constructed, subclass, thrown, clone | yes |
| ECMA-262 §7.3.23 EnumerableOwnProperties ( obj, kind ) | — | `Object.keys` / `values` / `entries` of an error | `OwnSnapshot`'s `enumerable_strings`, through the predicate | ✓ | yes |
| ECMA-262 §10.1.6.1 OrdinaryDefineOwnProperty ( obj, propertyKey, propertyDesc ) | — | an error is an ordinary object: no exotic definition step applies | `define_exotic`, `define_own_property_or_throw`, through the predicate | ✓ data, accessor, refusal, class field | yes |
| WHATWG HTML §2.7.4 StructuredSerializeInternal ( value, forStorage [ , memory ] ) | 18, 18.1-18.4, 18.7, 25, 27, 28.4.1 | [[ErrorData]] and not a platform object → Error record; otherwise step 25. 18.1 `? Get(value, "name")`; 18.2 any value outside the seven names → "Error". 27: the memory entry, after the name read. 28.4.1: a plain object's values are read per key. 18.7: which accompanying data is attached is VM-defined (18.3-18.4: an accessor `message` gives none, a data one its `ToString`; 18.5-18.6: `#11-structured-clone-error-record-fidelity`) | `clone_recursive` guard deleted, `classify`, `clone_error`, calling `serialized_error_name` (NEW) and `clone_enumerable_properties` (NEW, shared with `clone_properties`) | ✓ forged, subclass, re-prototyped, Wasm, AggregateError, thrown; own property hidden / Symbol-keyed / accessor / enumerable data; the seven names, another string, a non-String, a getter, a throwing getter; cycle, duplicate | yes — `structuredClone(x)`, the source's `name` |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 22.1-22.7, 22.9 | prototype by serialized name; OrdinaryObjectCreate(prototype, « [[ErrorData]], [[Stack]] ») | `clone_error` → `error_intrinsic_prototype` (NEW; every arm `error_prototype` until E2) → `create_error_object` (NEW) | ✓ seven arms, exhaustive `match` | yes |
| WHATWG HTML §2.7.6 StructuredSerializeForStorage ( value ) | — | IndexedDB serializes through the same algorithm; v1 then rejects every Error record | `reject_non_json_storable`: the kind arm kept, the chain walk deleted | ✓ | yes — `store.add(x)`, `cursor.update(x)` |
| WHATWG HTML §8.1.4.6 Runtime script errors | extract error information 3 | the message is implementation-defined: the text format is VM-defined | `exception_text` (E1a) | ✓ | yes |
| IndexedDB §5.11 Clone a value | 3-4 | StructuredSerializeForStorage then StructuredDeserialize — one classifier, structured clone's | `clone_for_storage` → `clone_value` | ✓ | yes |
| Wasm JS API §5.10 Error Objects | 2.1 | each class implements the NativeError Object Structure → instances have [[ErrorData]] | the three Wasm constructors; `wasm_error_to_js_value` | ✓ three classes, both paths | yes |
| Web IDL §3.14.1 DOMException custom bindings | — | that DOMException instances have [[ErrorData]] is a reading (§1.5); a platform object, never step 18 — unchanged by E1 | none | ✓ (no touch) | yes |

### §3.1 User-input audit

Every input is script-controlled: the constructor's newTarget, the message, the value handed to
`structuredClone`, `postMessage`, `IDBObjectStore.add` / `put` and `IDBCursor.update` (any object, any
prototype), the inputs `Promise.any` aggregates, and any thrown value. After E1 the error / not-error decision
depends only on how the object was created, never on a prototype the script can choose. Script that E1 newly
runs: in `clone_error`, a `name` getter, a `message`'s `toString`, enumerable accessors of other names and getters inside a hidden
`cause` / `errors` (§1.6 steps 2, 4, 8 and 7), which may throw, change the graph being cloned or drop the last
reference to the error; steps 1 and 6 are what holds then. The report text keeps running none.

## §4. Tests

### §4.0 The two variants PM 374 asked to probe first — done on the release binary

- **(i)** `this.message = …` before `super()` in `class E extends TypeError`: ReferenceError (`q1.js`). Closed.
- **(ii)** `customElements.upgrade(el)` with `X` re-prototyped to `TypeError` and own `name` / `message`
  expandos on `el` (`q3.js`): in release `name` is duplicated, as on path (b); in debug `shape_add_transition`'s
  `debug_assert` should panic (not run). Reported with Rev 6; §1.2's owners fix it; no cell sets an expando.

### §4.1 Cells

E1b: new file `vm/tests/tests_error_data.rs` (NEW), `#![cfg(feature = "engine")]`, registered in
`vm/tests/mod.rs`; helpers `eval_bool`, `eval_string`, `eval_global_string` from `vm/tests/helpers.rs`. The
IDB cells go in `vm/tests/tests_indexeddb_value.rs` on its `with_vm` harness. T-PROMO-UPGRADE needs a bound
document: a local harness of the shape of `tests_custom_elements.rs`'s `build_doc` / `run`, written in the new
file. E1a: `vm/tests/tests_exception_text.rs`. Base values marked *probed* are from §0.2's binary; the rest
are read.

| Cell | Asserts | Base | Mutants it kills |
|---|---|---|---|
| T-TAG | `Object.prototype.toString.call(x)` is `"[object Error]"` for `new Error('x')`, the five NativeErrors with `new`, `Error('x')`, `TypeError('x')`, `new AggregateError([], 'x')`, `AggregateError([])`, `new (class E extends TypeError {})('x')`, `new (class F extends Error {})()` | red (*probed* for six) | M1, M2 (call rows), M3 (subclass rows), M4, M11 |
| T-TAG-CTL | `Object.create(Error.prototype)`, `Error.prototype`, `TypeError.prototype`, `AggregateError.prototype` → `"[object Object]"`; a caught `null.x` → `"[object Error]"`; `e[Symbol.toStringTag] = 'X'` → `"[object X]"` | green (*probed*: forged, thrown) | an over-reaching promotion; M19 |
| T-SUB-PROTO | `class E extends TypeError {}; e = new E('m')` → `Object.getPrototypeOf(e) === E.prototype && e instanceof TypeError && e.message === 'm'` | green | a promotion that re-allocates or resets the prototype |
| T-ANY | the rejection of `Promise.any([Promise.reject(1)])` tags `"[object Error]"` | red | M6 |
| T-WASM | the three `new WebAssembly.*Error('m')` and the error caught from compiling an invalid module tag `"[object Error]"` | red | M5, M7, M3 |
| T-ENUM | for each of: a constructed `ReferenceError`, a subclass instance, a caught engine error, a clone of an error — after `e.a = 1; e[2] = 'two'; e.b = 2`, a non-enumerable `hid` and an enumerable accessor `acc`: for-in, `Object.keys`, `Object.values`, `Object.entries`, `{...e}`, `Object.assign({}, e)` see `2, a, b, acc` in that order with the accessor read once; `Object.getOwnPropertyNames` adds `name`, `message`, `hid`; `JSON.stringify(e)`; and the four objects agree pairwise | green (*probed*: constructed = thrown); stays green | a fast path that is wrong for an error; a promotion that disturbs `storage` |
| T-DEFINE | on a constructed and on a caught error: `Object.defineProperty` of a data property, of an accessor, a redefinition of a non-configurable one (TypeError), an index key; `class E extends Error { f = 1 }` → `new E().f === 1`, enumerable | green; stays green | the two definition sites of §1.4 |
| T-GROUP-UNIT | unit level: `has_plain_own_properties()` is true for `ObjectKind::Ordinary` and `ObjectKind::Error`, false for an Array, a String wrapper and an Arguments object | new | M21 |
| T-CLONE-KIND | `c = structuredClone(new TypeError('m'))` → `"[object Error]"`, `c instanceof TypeError`, `c.name === 'TypeError'`, `c.message === 'm'` | red on the toString half | M9, M1 |
| T-CLONE-FAKE | `c = structuredClone(Object.create(Error.prototype))` → not `instanceof Error`, prototype `Object.prototype`, `"[object Object]"`; with an enumerable own `k`, `c.k` is copied; the same for `E.prototype` (`class E extends TypeError {}`), whose hidden `constructor` does not throw | red (*probed*; `E.prototype`: `DataCloneError`) | M8 |
| T-CLONE-THROWN | a caught `null.x` cloned → `instanceof TypeError`, `name === 'TypeError'`, `"[object Error]"` | green (*probed*) | M19 |
| T-CLONE-SUB | `class E extends TypeError {}; c = structuredClone(new E('m'))` → `"[object Error]"`, `instanceof TypeError`, `message === 'm'`, prototype `TypeError.prototype`, not `instanceof E` | red (*probed*: `{}`) | M1, M3, M13, M23 |
| T-CLONE-REPROTO | a real error with a replaced prototype: `e = new TypeError('m'); Object.setPrototypeOf(e, { marker: 1 })` → the clone is `"[object Error]"`, prototype `Error.prototype`, `message === 'm'`, `marker === undefined`; the same with `null`; the same for a caught engine error | red (*probed* for the constructed row: `{}`) | M1, M13 |
| T-CLONE-WASM | `c = structuredClone(new WebAssembly.CompileError('m'))` → not `instanceof WebAssembly.CompileError`, prototype `Error.prototype`, `"[object Error]"`; likewise `LinkError`, `RuntimeError` | red on prototype and toString | M5, M13 |
| T-CLONE-AGG | `c = structuredClone(new AggregateError([], 'm'))` → not `instanceof AggregateError`, prototype `Error.prototype`, `message === 'm'`, `"[object Error]"` | red (*probed*: `instanceof` true) | M4, M13 |
| T-CLONE-OWN | on a plain error and on a subclass instance, each: (1) a hidden function `h` and a Symbol-keyed function → the clone succeeds and has neither; (2) hidden data `h` and Symbol-keyed data → not on the clone (VM-defined); (3) an enumerable accessor `k` → `c.k` is its value, as a data property, getter called once; (4) `e.code = 42; e[2] = 'two'` → copied, and `Object.keys(c)` is exactly `2, code` (`name`, `message` stay hidden); (5) an enumerable accessor that throws a sentinel → that sentinel; (6) `e.p = { get g() { e.z = 2; return 1; } }; e.z = 1` → `c.z === 2`; (7) `e.stack = 'x'` → `c.stack === 'x'`, and `e.stack = f` → `DataCloneError`; (8) `e.k = 1; e.cause = 2` → `Object.keys(c)` is `cause, k` | plain: red for all but 4; subclass: green for all but 8 (all *probed*) | M22, M24, M27, M29, M30 |
| T-CLONE-ACC | on a plain error and on a subclass instance: an enumerable accessor `message` that counts its calls → the clone has no own `message` and the count is 0; the same for `cause` and `errors`; for `name`, no own `name` and the count is 1 | plain: green (`message` *probed*) but for the `name` count; subclass: red (*probed*: the value is copied) | M28 |
| T-CLONE-CAUSE | on a subclass instance: `cause` assigned `{ n: 1 }`, and defined hidden → `c.cause.n === 1`, `c.cause !== e.cause`, enumerability kept; `class A extends AggregateError {}`, `c = structuredClone(new A([{ n: 1 }], 'm'))` → `c.errors[0].n === 1`, `c.message === 'm'`; a hidden function `cause` and `new A([f])` → `DataCloneError`, a getter that throws a sentinel inside a hidden `cause` or inside `new A([…])`'s element → that sentinel (N1), the same on a plain error; `e.cause = { get g() { e.errors = 2; return 1; } }; e.errors = 1` → `c.errors === 2` on both | subclass: red for the hidden and `errors` rows (*probed*: lost, no throw), green for the assigned and the last; plain: green but for the last (*probed*: `1`) | M1, M3, M23, M31 |
| T-CLONE-MEMO | for a constructed error, a subclass instance and a caught error: `e.cause = e`, and the same defined hidden → `c.cause === c`; `o = { e }; e.o = o` → `c.e.o === c`; `structuredClone([e, e])` → `c[0] === c[1]`; `structuredClone({ a: e, b: { e } })` → `c.a === c.b.e` | green (*probed*: cycle, duplicate) but for the subclass instance's hidden `cause` (red, *probed*: lost) | M1 (the hidden-`cause` rows), M20 (the `cause` rows only), M25 |
| T-CLONE-MSG | on a plain error and on a subclass instance, `message` hidden and own: a function → its source text; an object with `toString` → that string; `undefined` → `"undefined"`; attributes kept; a Symbol → TypeError, not a DOMException; a throwing `toString` → its value; the order is the `name` getter, `toString` once, the `cause` getter; a function `name` → no throw, no own `name`, prototype `Error.prototype`; a Number `name` → no own `name`; no `message` → none | red | M32, M33, M34, M35 |
| T-CLONE-MSG-GC | a `message` whose `toString` deletes the only script reference to the error and collects → the clone has the string, `cause` and another property | red | M32 |
| T-CLONE-NAME-GET | a `name` getter on a `TypeError`, enumerable or not, or inherited from a subclass's prototype, runs exactly once during `structuredClone`; a getter that throws a sentinel makes the clone throw that sentinel | red (*probed*: 0 calls) | M15 |
| T-CLONE-NAME-NONSTRING | `e.name = Object.create({ toString() { throw 1; } })` → the clone does not throw and its prototype is `Error.prototype` | green | M16 |
| T-CLONE-NAME-STALE | `e = new Error('m'); o = { e, k: 1 }; Object.defineProperty(e, 'name', { get() { o.k = 2; return 'Error'; } })` → `structuredClone(o).k === 2` (§2.7.4 step 28.4.1) | red (base: the getter does not run, `1`) | M15; a value-snapshotting plain walk |
| T-IDB-FAKE | `store.add({ wrapped: Object.create(Error.prototype) }, 1)` does not throw, and the value read back has a plain `wrapped` object | red (base: `DataCloneError`) | M8 |
| T-IDB-SUB | `store.add` of a value holding a subclass instance, a re-prototyped constructed error, a `WebAssembly.CompileError`, an `AggregateError`, a caught engine error → `DataCloneError` each | red for the first three (base: stored as `{}`) | M1, M3, M5, M10 |
| T-IDB-MSG | `store.add` of an error with a hidden function `message` → the `DataCloneError` of the storable check ("an Error is not yet storable") | red (the clone step throws) | M32 |
| T-PROMO-UPGRADE | path (a) of §1.2: `el = document.createElement('x-e'); class X extends HTMLElement {}; customElements.define('x-e', X); Object.setPrototypeOf(X, TypeError); customElements.upgrade(el)`; then `el.tagName === 'X-E'` (a brand-checked accessor: the row M18's kill rests on) and `el.name === 'TypeError'`. **Pins a known deviation**: the spec answer is `undefined` (§4.13.5 steps 11.3-11.4). The cell's comment names R-JS as the PR that flips it, and the spec answer; E2's own-`.name` decision also changes the `el.name` row | green (*probed*, `q2.js`) | M18 |
| T-NAME-UNIT | unit level, `serialized_error_name`: each of the seven strings → its own variant; `"AggregateError"`, `"CompileError"` → the `Error` variant; `undefined`, a Number → the `Error` variant | new | M17 |
| T-TEXT-PRECLASS (E1a) | §1.9's second program → `Uncaught MyErr: x`; the same with `MyErr.prototype = new Error()` and an own `name` | green (read) | MT2 |
| T-TEXT-CREATE (E1a) | `throw Object.create(TypeError.prototype)` → `Uncaught Error` | green (read) | MT2 |
| T-TEXT-PLAIN (E1a) | `throw { name: 'n', message: 'm' }` → `Uncaught n: m`; `throw { message: 'plain', toString() { hit++; } }` → `Uncaught Error: plain` with `hit === 0`; `throw Math.max` → `Uncaught max`; `throw class { static name = 'N' }` → `Uncaught N`; `throw {}`, `throw [1]`, `throw { name: '' }` and an `Error` with both parts `''` → the `Debug` form | red for the first four and the last (base: the `Debug` form; `Uncaught ` for the last) | MT1, MT3, MT4 |

**Existing tests that change or must stay green:**

- `generic_object_prototype_tostring_builtin_tags` (`tests_object_constructor.rs`): its `new Error('e')`
  assertion pins the defect; E1b flips it to `"[object Error]"` and replaces the comment with the §20.1.3.6
  step 8 cite.
- `accessors_and_to_string_are_never_called` (`tests_exception_text.rs`): its last assertion ("A non-Error
  object takes the Debug form") becomes T-TEXT-PLAIN's second row; its both-accessors row and its zero-call
  count stay. `error_instance_reads_name_and_message`, `dom_exception_reads_engine_state` and the primitive
  cells stay green unchanged.
- `add_value_with_cloneable_non_json_type_throws_data_clone_error` (`tests_indexeddb_events.rs`): every row
  stays (no storable type is added); its `err: new Error('x')` row is rejected by the kind arm afterwards.
- Green, stay green: `error_subclass_proto_preserved`, `clone_error_breaks_cycles_via_memo`,
  `clone_error_recurses_into_cause_value` (`tests_structured_clone.rs`);
  `parse_reviver_visits_each_non_array_kind` (`tests_json.rs`);
  `promise_any_aggregate_error_has_own_name_matching_ctor_path` (`tests_promise.rs`); the Wasm `instanceof`
  cells (`tests_wasm.rs`, `tests_wasm_compile.rs`).

### §4.2 Mutants

Run on the final head of each PR only, one build at a time, each recorded as killed-by-cell. A mutant no cell
kills is a missing cell, added before the PR leaves review.

- **M1** `error_receiver` without `promote_to_error`. **M2** promotion only in construct mode. **M3**
  promotion keyed on the receiver's prototype being `error_prototype` / `aggregate_error_prototype` →
  the subclass rows, T-WASM, T-IDB-SUB (a prototype replaced after construction does not matter to it).
- **M4** the AggregateError constructor bypasses `error_receiver`. **M5** the three Wasm constructors do.
- **M6** `build_aggregate_error` allocates `Ordinary`. **M7** `wasm_error_to_js_value` does.
- **M8** `clone_recursive` keeps the `is_error_like_proto` guard → T-CLONE-FAKE, T-IDB-FAKE.
- **M9** `clone_error` allocates `Ordinary` → T-CLONE-KIND.
- **M10** IndexedDB's `ObjectKind::Error` arm removed → T-IDB-SUB and the existing `err:` row.
- **M11** toString's `ObjectKind::Error` arm removed → T-TAG, T-TAG-CTL's thrown row.
- **M12 — equivalent, no cell.** Keeping IndexedDB's chain walk. After E1 it cannot fire: the walk runs on
  the clone, a clone of an `[[ErrorData]]` object is always `ObjectKind::Error` (caught by the arm before
  it), and every `Ordinary` clone is allocated on `Object.prototype` by `clone_properties`. Dead code, so it
  is deleted; the PR body states this argument instead of a kill.
- **M13** `clone_error` allocates on the source's prototype → the prototype rows of T-CLONE-SUB,
  T-CLONE-REPROTO, T-CLONE-WASM, T-CLONE-AGG.
- **M15** `clone_error` reads `name` as an own data property (no `Get`) → T-CLONE-NAME-GET,
  T-CLONE-NAME-STALE.
- **M16** `serialized_error_name` applies `ToString` to a non-String → T-CLONE-NAME-NONSTRING.
- **M17** `serialized_error_name` returns the `Error` variant for every value → T-NAME-UNIT. No script-level
  E1 cell can see it (every table arm returns `error_prototype` until E2); E2 observes the table's values.
- **M18** `promote_to_error` promotes every receiver kind → T-PROMO-UPGRADE (the wrapper's brand-checked
  `tagName` throws). R-JS retires it with that cell's flip.
- **M19** `vm_error_to_thrown` allocates `Ordinary` → T-TAG-CTL's thrown row, T-CLONE-THROWN.
- **M20** `clone_error` calls `remember` after the own-property copy → T-CLONE-MEMO's `cause` rows (the
  self-cycle recurses to the stack guard; the other rows pass). **M25** `clone_error` never calls `remember`
  → its duplicate rows.
- **M21** `has_plain_own_properties` omits `Error` → T-GROUP-UNIT. Result-equivalent at script level by
  design, so the unit cell and §4.3's measurement are what hold it. A single site that keeps
  `matches!(…, ObjectKind::Ordinary)` is equivalent in the same way and is held by §4.3's grep.
- **M22** (a) and (b) replaced by main's copy of every own data property → T-CLONE-OWN 1, 2, 3, 6, 7, 8.
  **M23** (a) dropped → T-CLONE-SUB, T-CLONE-CAUSE. **M24** (b) dropped → T-CLONE-OWN 3, 4. **M27** (a)
  defines with default attributes → T-CLONE-OWN 4. **M28** (b) does not skip the four names → T-CLONE-ACC.
  **M29** (b) runs before (a) → T-CLONE-OWN 8. **M30** (b) skips `stack` → T-CLONE-OWN 7. **M31** (a) reads
  the four values before it clones the first → T-CLONE-CAUSE's last row.
- **M26 — equivalent, no cell.** `clone_error` without the push of `src` (§1.6 step 1).
- **MT1** (E1a) the text keeps a kind-or-chain gate → T-TEXT-PLAIN. **MT2** a kind-only gate →
  T-TEXT-PRECLASS, T-TEXT-CREATE. **MT3** the both-unreadable fallback removed → T-TEXT-PLAIN's `{}` row and
  the existing both-accessors row. **MT4** an empty joined text is printed → its `{ name: '' }` row.
- **M32** `message` cloned as the value it is (no ToString) → T-CLONE-MSG, T-CLONE-MSG-GC, T-IDB-MSG. **M33** a
  non-String own `name` is copied → T-CLONE-MSG's `name` rows. **M34** ToString applied to an accessor
  `message`'s getter result → T-CLONE-ACC. **M35** ToString runs after `cause` is cloned → T-CLONE-MSG's order
  rows.

The payload removal has no mutant: the compiler checks every pattern site, and no site reads the value.

### §4.3 Measurements and greps in the DoD

- **Speed (E1b)**: the twelve scripts of the summary's table, release builds of E1b's base and head on one
  machine, three runs each, the table in the PR body. Pass: every constructed-error row within the base's own
  run-to-run spread; the thrown-error rows of spread and `Object.assign` not slower than base. One build at a
  time, under the PM's cargo slot.
- **No recogniser by prototype remains (E1b, after E1a)**, two commands under `crates/script/elidex-js/src`
  outside tests. `git grep -n -i 'error_like'` → no output (control: at `b79835d35` it prints the three
  predicates, their callers and the text function). `git grep -l -P
  '\b(error_prototype|aggregate_error_prototype)\b'` → the 15 files of `b79835d35` minus `vm/error.rs`,
  `vm/host/indexeddb/value.rs` and `vm/host/structured_clone.rs`; the twelve that stay hold fields,
  registration, GC roots, comments and prototypes passed to an allocation, and none compares.
- **The group is one predicate (E1b)**: `git grep -n 'ObjectKind::Ordinary'` on `vm/array_index.rs`,
  `vm/exotic_define.rs` and `vm/shape_ops.rs`, minus allocations → no output (control: five lines at
  `b79835d35`).
- Each PR: `cargo test -p elidex-js --all-features`, both clippy runs, `mise run trip-wires`, `mise run doc`;
  every red-at-base cell's red run recorded in the PR body. Coverage is engine-independent VM tests; no WPT
  subset is claimed.

## §5. Non-goals, hand-offs, sibling defects

- **E2** (umbrella §4): own NativeError prototypes and EvalError, the prototype each remaining construction
  site chooses, the per-name values of `error_intrinsic_prototype`, the constructors' `[[Prototype]]` (P-4),
  `Error.prototype.constructor`, and the instance-level own `.name`.
- **Clone fidelity**, the gap §1.6 lists (HTML §2.7.4 steps 18.5-18.7, §2.7.7 steps 22.8, 22.10-22.13) →
  `#11-structured-clone-error-record-fidelity`.
- **Where the clone algorithm lives** → `#11-vm-structured-clone-layering-seam`, open, VM P4's (PM 3203). A
  later move takes over E1's landed code together with the acceptance cells T-CLONE-SUB, T-CLONE-REPROTO,
  T-CLONE-FAKE, T-CLONE-OWN, T-CLONE-ACC, T-CLONE-CAUSE, T-CLONE-MEMO, T-CLONE-MSG, T-CLONE-MSG-GC, T-IDB-FAKE,
  T-IDB-SUB and T-IDB-MSG (PM 3203).
- **IndexedDB storage of errors** → `#11-idb-structured-clone-storage`. **DOMException's `[[ErrorData]]`** →
  `#11-vm-error-iserror` (§1.5).
- **Receiver admission of the in-place promotions** → `#11-vm-native-ctor-receiver-promotion-admission`; the
  double-`super()` path → `#11-vm-derived-constructor-this-binding`. R-JS ends all three paths and closes the
  second slot; R-NAT closes the first. The admission slot's trigger names "a PR touching any promote site":
  E1b adds one, so it is re-evaluated at E1b's landing (umbrella §5).
- **The upgrade's SameValue failure** throws a "NotSupportedError" DOMException where HTML §4.13.5 step 11.4
  says TypeError: R-JS's (PM 805; native construct umbrella §4.2), not
  `#11-ce-upgrade-returned-object-typeerror`'s, which keeps the state after a failed upgrade.
- **The remaining direct reporters and the `ErrorEvent`** of *report an exception* →
  `#11-html-report-an-exception`. E1a changes only the text.
- **SD-1 — `InstallErrorCause` missing** (ECMA-262 §20.5.9.1): `error_ctor_impl` ignores `options`.
  Silent-wrong. `#11-vm-error-install-error-cause`.
- **SD-2 — `Error.isError` missing** (§20.5.2.1). Loud. After E1 its body is the kind check plus the
  DOMException answer. `#11-vm-error-iserror`.
- **SD-3 — AggregateError's step order**: elidex walks the `errors` iterable before ToString(message), where
  §20.5.7.1.1 does step 3 (message) before step 5 (IteratorToList). Silent-wrong.
  `#11-vm-aggregate-error-step-order`; this bullet is the slot's detail.
- **SD-4 — DOMException structured clone**: `[Serializable]` (Web IDL §4.4), but `classify` sends its
  `Ordinary` to `clone_properties`. Silent-wrong; unchanged by E1. `#11-domexception-serializable` (DOM).
- **SD-5 — `do_new`'s GetPrototypeFromConstructor fallback** (§10.1.14): `new_receiver` falls back to
  `Object.prototype`, not to the constructor's intrinsic default. Engine-wide; E2 meets it.
  `#11-vm-get-prototype-from-constructor-fallback`.
- **SuppressedError** (§20.5.8) is not implemented; when it lands it is a §1.1 creator, through
  `error_receiver`. The obligation is on `#11-vm-explicit-resource-management`'s charter.
- **Ledger edits for the PM**: `#11-vm-structured-clone-layering-seam` ("E1 waits on that ordering" is
  replaced by PM 3203); `#11-structured-clone-error-record-fidelity` (its text becomes §1.6's gap; the
  "snapshot staleness" and "copies every own property" go at E1b's landing);
  `#11-vm-json-internalize-non-array-objects` (landed as #1281).

## §6. Re-derivation

Run at `b79835d35`. Each command is the one that produced the cite; this memo carries no line numbers.

```sh
B=b79835d35; S=crates/script/elidex-js/src; T=':!crates/script/elidex-js/src/vm/tests'
git grep -n -P 'ObjectKind::Error\b' $B -- crates/
git grep -c -P 'ObjectKind::Date\b' $B -- crates/                                  # control for the line above
git grep -n 'ObjectKind::Ordinary' $B -- crates/ "$T" | /usr/bin/grep -v 'kind: ObjectKind::Ordinary'
git grep -n -P '\buse\b.*ObjectKind::|ObjectKind as ' $B -- $S                      # no output; control: the next line
git grep -n -P '\buse\b.*PropertyValue::' $B -- $S
git grep -n -P '\b(error_prototype|aggregate_error_prototype|wasm_\w*error\w*_prototype\w*)\b' $B -- crates/ "$T"
git grep -n -i -P 'error_like|is_error\b|isError' $B -- crates/ "$T"
git grep -n '\.kind = ObjectKind::' $B -- $S "$T"
git grep -n -P '\b(clone_value|clone_recursive|check_pending_transfer|exception_text)\(' $B -- $S "$T"
git grep -n -P 'gc_enabled = (false|saved_gc)' $B -- $S/vm/interpreter_call.rs
git grep -l -P '\b(error_prototype|aggregate_error_prototype)\b' $B -- $S "$T"
git grep -n -P '(ensure_instance_or_alloc|promote_to_\w+)\(' $B -- $S "$T"
git grep -n -P 'fn (error_ctor_impl|error_entry|native_aggregate_error_constructor|native_wasm_\w+|native_error_to_string)\(' $B -- $S/vm/natives.rs
git grep -n -P 'fn (ensure_instance_or_alloc|promote_to\w*|create_date)\(' $B -- $S
git grep -n -P 'fn (vm_error_to_thrown|new_receiver|do_new)\(' $B -- $S/vm/ops.rs
git grep -n -P 'fn (dispatch_super_inner|construct_synchronous)\(' $B -- $S/vm/dispatch_class.rs
git grep -n -P 'fn (clone_value|remember|clone_recursive|classify|clone_properties|clone_error|is_error_like_proto)\(|CloneKind::Ordinary if' $B -- $S/vm/host/structured_clone.rs
git grep -n -P 'fn (reject_non_json_storable|is_error_like|clone_for_storage)\(' $B -- $S/vm/host/indexeddb/value.rs
git grep -n -P 'fn (report_exception|exception_text|error_like_text|is_error_like|data_property_text|dom_exception_text)\(' $B -- $S/vm/error.rs
git grep -n -P 'fn (get|ordered|enumerable_strings|capture|next_value_excluding)\(' $B -- $S/vm/array_index.rs
git grep -n -P 'fn (define_exotic|define_own_property_or_throw|get_property_value|define_shaped_property)\(' $B -- $S/vm
git grep -n -P 'fn (has_virtual_names|plain_array_chain)\(' $B -- $S/vm
git grep -n -P 'fn (build_aggregate_error|wasm_error_to_js_value|alloc_keyed_collection|internalize)\(' $B -- $S
git grep -n -P 'fn (invoke_upgrade|native_ce_upgrade)\(|step 11\.4|ce-upgrade-returned-object-typeerror' $B -- $S/vm/host/custom_elements
git grep -n 'shape_add_transition called for existing key' $B -- $S/vm/shape_ops.rs
git grep -n 'NB: `new Error' $B -- $S/vm/tests/tests_object_constructor.rs
git grep -n 'A non-Error object takes the Debug form' $B -- $S/vm/tests/tests_exception_text.rs
git grep -n 'Get` (§7.3.1)' $B -- $S/vm/shape_ops.rs $S/vm/native_context.rs
git grep -n 'object_kind.rs' $B -- docs/plans/2026-07-vm-p4-touch-time-split-record.md
for f in vm/natives.rs vm/ops.rs vm/inner.rs vm/object_kind.rs vm/gc/trace.rs vm/host/structured_clone.rs vm/array_index.rs vm/shape_ops.rs vm/ops_property.rs vm/error.rs; do git show $B:$S/$f | wc -l; done
W=.claude/tools/webref
$W heading ecma262 20.5;  $W heading ecma262 5.2.4.2;  $W heading ecma262 20.1.3.6
for a in Get OrdinaryCreateFromConstructor PerformPromiseAny CopyDataProperties EnumerableOwnProperties OrdinaryDefineOwnProperty GetPrototypeFromConstructor InstallErrorCause; do $W aoid ecma262 $a; done
$W body ecma262 sec-error-message;  $W body ecma262 sec-nativeerror;  $W body ecma262 sec-aggregate-error
$W body ecma262 sec-error.prototype.tostring;  $W body ecma262 sec-object.prototype.tostring
$W body ecma262 PerformPromiseAny;  $W body ecma262 sec-super-keyword-runtime-semantics-evaluation
$W heading html 2.7.4;  $W heading html 2.7.6;  $W heading html 2.7.7;  $W heading html 4.13.5;  $W heading html 8.1.4.6
$W body html structuredserializeinternal;  $W body html structureddeserialize
$W body html concept-upgrade-an-element;  $W body html extract-error
$W body webidl js-DOMException-specialness;  $W heading webidl 4.4
$W body wasm-js-api-2 error-objects;  $W body IndexedDB-3 clone
```

Probes (session scratchpad, directory `e1r6/`, run on the release binary of main `ab4b09851`): `p1b.js`
(thirteen behaviour rows, all as §0.2 states), `q1.js` / `q2.js` / `q3.js` (§4.0, T-PROMO-UPGRADE's base),
`b_*.js` (the speed table). Directory `e1r7/`: `a.js`-`e.js` (21, 29, 15, 8 and 8 checks of main's side of D1,
prefixed by `pre.js`, run by `run.py`; all true). Every value not marked *probed* is read from the code, not
run.

## §7. Not verified in this revision

- The uncaught-exception texts of §1.9 and the T-TEXT rows are read from the code; the probe binary does not
  print that line.
- Debug-build behaviour (the `debug_assert` on path (b) and on §4.0 (ii)): no build was made.
- The content of CS's errors-constructor PR (§1.7) and whether it touches `error_ctor_impl`.
- The "after" column of every row: nothing of E1 is implemented.
