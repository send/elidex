# E2: each native error has its own prototype (per-PR plan)

**Slot**: `#11-vm-native-error-prototypes`, which this PR closes. **Owner**: VM P4.
**Umbrella**: `docs/plans/2026-11-vm-native-error-program.md` (§0.2, §4, §6). E1 landed as #1295 and #1302.
**Base**: `a156f122d`. All figures and line numbers are from that commit. Paths start at
`crates/script/elidex-js/src/` unless they start with `crates/` or `docs/`. Spec numbers and titles are from webref.

## §0. Goal, scope, settled input

Today `Error`, `TypeError`, `ReferenceError`, `RangeError`, `SyntaxError` and `URIError` share one prototype object.
So `new RangeError() instanceof TypeError` is true, for errors that script makes and for errors that the VM throws.
`EvalError` does not exist. To hide the shared prototype, the VM defines an own `name` on every instance.
After this PR each class has its own prototype, every site that makes an error uses the prototype of its class, and
`name` is on the prototypes only.

Decided before this plan:

- One PR: prototypes, construction sites, constructors' [[Prototype]], the table of `error_intrinsic_prototype`.
- The own `name` of instances goes away at every place that defines it. `message` is an own property only when the
  argument is given; the prototypes have `message` `""`.
- No question of strictness or legacy semantics is involved. No new slot is minted.

**Not in this PR:**

- The attributes of `constructor` on the three `WebAssembly` error prototypes. The interface installer corrects them in
  its PR 4 (`docs/plans/2026-12-vm-interface-object-installer.md` §6, cell B11). §1.3 says how E2 leaves them alone.
- `cause` (`#11-vm-error-install-error-cause`), the step order of AggregateError
  (`#11-vm-aggregate-error-step-order`), `length` of the constructors (`#11-builtin-ctor-length-uniform`),
  SuppressedError (`#11-vm-explicit-resource-management`), and DOMException as a class (§1.7).
- P0 (`#11-vm-ordinary-object-construction-states-its-kind`) rewrites the object literals that E2 adds, later.

### §0.1 The code at the base

| Fact | Where |
|---|---|
| One prototype for six constructors; no `Error.prototype.constructor`; `AggregateError.prototype.constructor` is not writable and not configurable | `vm/globals_errors.rs` `register_error_constructors` |
| Every error constructor inherits from %Function.prototype% | `vm/shape_ops.rs` `create_native_function_keyed` |
| The kind of a `VmError` gives a name string, and the prototype is always `Error.prototype` | `vm/error.rs` `js_error_class`; `vm/ops.rs` `vm_error_to_thrown` |
| Ten constructors share the init step, which defines the own `name` | `vm/natives.rs` `error_ctor_impl` |
| No engine path throws an EvalError: the name occurs only in the clone's name table | `git grep -n EvalError a156f122d -- crates/script/elidex-js/src/vm ':!*tests*'` gives 3 lines, in `globals_errors.rs` and `deserialize.rs` |

The last row is what the umbrella §4 asks to measure. So `VmErrorKind` gets no EvalError variant.

## §1. Design

### §1.1 One enum for the classes, one array for the prototypes

`ErrorClass` (NEW, `vm/error.rs`): `Error`, `EvalError`, `RangeError`, `ReferenceError`, `SyntaxError`, `TypeError`,
`UriError`, `AggregateError`, and with the `engine` feature `WasmCompileError`, `WasmLinkError`, `WasmRuntimeError`.
It has `name()`, the text of the class, and a `COUNT`.
`VmInner::error_prototypes: [Option<ObjectId>; ErrorClass::COUNT]` (NEW) replaces five fields: `error_prototype`,
`aggregate_error_prototype` and the three `wasm_*_error_prototype`.
`error_prototype_of(&self, class: ErrorClass) -> Option<ObjectId>` (NEW) reads the array. Every site gets its
prototype from this function. The two fallbacks go (`.or(self.object_prototype)` in the throw path,
`.or(vm.error_prototype)` in `Promise.any`): no script runs before registration, so they are dead.

| Principle | Six more fields | One array and an enum |
|---|---|---|
| One issue, one way | Each site keeps a `match` from class to field | Chosen: class to prototype is an index, written once |
| Design discipline (existing form first) | `gc/tests.rs` `single_object_fields` finds a forgotten root by itself | `subclass_array_prototypes` is the same form; the array needs its own GC cell (§4.1 T-GC) |
| ECS-native, layering | silent: VM intrinsics, not entity state | silent |

T-GC gives the array the same root check, so the principles do not split in the end. `ErrorName` of
`crates/core/elidex-serialized-value` stays as it is: it is the closed set of HTML §2.7.4 step 18.2 and part of the
record format.

### §1.2 From a site to its class

| Site | Class |
|---|---|
| `vm_error_to_thrown` | `VmErrorKind::error_class()` (NEW), which replaces `js_error_class`; `None` gives `Error` |
| The eleven constructors, called or constructed | their own (§1.4) |
| `build_aggregate_error` (`Promise.any`) | `AggregateError` |
| `wasm_error_to_js_value` | from `WasmErrorKind`, the `match` that is there |
| The deserializer | `error_intrinsic_prototype(name)`: seven arms from `ErrorName` to `ErrorClass`. Its caller does not change |

`error_class()` maps `TypeError`, `ReferenceError`, `RangeError`, `SyntaxError` and `UriError` to their classes and
`ResourceLimit` to `RangeError`, as today. `Display` for `VmError` uses the same function through `name()`, and its
text does not change. `InternalError` has no class in any spec and stays an `Error` (VM-defined).

**`VmErrorKind::CompileError` gives `SyntaxError`** (decided by the driver). One path gives it to script.
`importScripts` compiles the imported source (`vm/host/worker_scope.rs`), and a parse error arrives as a plain `Error`.
The spec asks for a SyntaxError: ParseScript (ECMA-262 §16.1.5) returns SyntaxError objects, *create a classic script*
step 11.1 stores the first as the error to rethrow, and *run a classic script* steps 6 and 8.1 (HTML §8.1.4.4) rethrow
it when the script's muted errors is false. `importScripts` loads only same-origin scripts today, whose muted errors is
false; with muted errors true, step 8.2 throws a "NetworkError" DOMException instead.

So `error_class()` has one arm more, from `CompileError` to `SyntaxError`. It is the choice of a class at a construction
site, which is axis B. `Display` keeps its own arm for `CompileError`, so the text on the Rust side does not change.

### §1.3 One installer for the ten classes under Error

`install_error_class(class, steps, constructor_attrs) -> ObjectId` (NEW, `vm/globals_errors.rs`) makes one pair:

1. the prototype, an ordinary object. Its [[Prototype]] is %Error.prototype%, or %Object.prototype% for `Error`. It is
   stored in the array;
2. `name` and `message` on it, { W, ¬E, C };
3. the constructor (`create_constructable_function`) with `prototype` { ¬W, ¬E, ¬C }. Its [[Prototype]] is %Error%, or
   %Function.prototype% for `Error`;
4. `constructor` on the prototype with `constructor_attrs`.

It returns the constructor, and the caller publishes it: `register_error_constructors` on the global object from a
table of `(ErrorClass, NativeFn)` rows, `install_wasm_error_classes` on the namespace object from three rows. `Error`
also gets `toString` and `isError`. `install_wasm_error_class` is deleted.

- **%Error%** is read from the `constructor` of %Error.prototype%, with `data_without_getters_or_host`, whose documented
  use is initialization. This is safe only because no script has run. It needs no field and no GC root.
- **`constructor_attrs`** is `METHOD` ({ W, ¬E, C }) for the eight ECMAScript classes. The three Wasm rows pass
  `BUILTIN`, today's value. Installer PR 4 changes them to `METHOD` and drops the parameter. If PR 4 lands first, E2
  has no parameter.

### §1.4 The native functions

The six native functions of the plain classes and the three of Wasm become one, which also serves EvalError:
`native_error_constructor::<CLASS>` (NEW form), with `const CLASS: usize` given as `ErrorClass::TypeError as usize`. It
takes its receiver from `error_receiver` with the prototype of `CLASS`, then sets `message`.
`NativeContext` holds no active function, so the body cannot learn its class at run time. That field would belong to
the native-construct program (`docs/plans/2026-11-vm-native-construct-contract.md`), whose R-NAT replaces
`error_receiver` and needs the const parameter as `intrinsicDefaultProto`.
`AggregateError` keeps its own body, because its arguments differ. `error_ctor_impl` loses its `error_name` parameter
and defines `message` only.

### §1.5 The own `name` goes away

Four places define it: `error_ctor_impl` (also for the Wasm constructors), `vm_error_to_thrown`,
`build_aggregate_error`, and the deserializer's `define_error_name`, which is deleted with its call. The Wasm bridge
defines none. The table lists every reader of an error's `name` in Rust. It comes from
`git grep -nP 'well_known\.name\b' a156f122d -- crates/script/elidex-js/src/vm ':!*tests*'`, less the lines about other
objects.

| Reader | How it reads | After E2 |
|---|---|---|
| Text of an uncaught exception, `exception_text` → `name_message_text` (`vm/error.rs`) | data property, own **or inherited**, no getter | the prototype's `name` |
| `Error.prototype.toString` (`vm/natives.rs`) | Get | the prototype's `name` |
| Console, and the unhandled-rejection line (`vm/natives.rs`, `vm/natives_promise.rs`) | `to_display_string`, so through `toString` | the same |
| Structured clone and IndexedDB storage, the serializer's `error` step | Get (HTML §2.7.4 step 18.1) | the same class name |
| IndexedDB key path | the record, where an Error has no own `name` | unchanged |

Nothing in `vm/host/wasm/` reads it. No reader asks for an own property, so none has to change.
The result is the same **while script leaves the prototypes alone**. When script writes `TypeError.prototype.name`, the
first four readers now see the new value (§1.6). `Display` for a `VmError` is another text: it comes from the kind, not
from an object, and does not change.

### §1.6 What a page sees

| Change | Spec |
|---|---|
| `instanceof` tells the classes apart; `EvalError` exists | ECMA-262 §20.5.6.2.1, §20.5.5.1 |
| `e.constructor` is the class, where it was `Object` | §20.5.3.1, §20.5.6.3.1 |
| `Object.getPrototypeOf(TypeError) === Error`, so `TypeError.isError` is found by inheritance | §20.5.6.2 |
| `Object.getOwnPropertyNames(new TypeError('m'))` is `message` | §20.5.6.1.1 step 3 |
| `class M extends Error {}` with a `name` on `M.prototype`: `e.name` finds it. Today the own `name` hides it | the same |
| `this.name = 'M'` in a constructor makes an **enumerable** own property, so `Object.keys` and `JSON.stringify` show it. Today it writes to the hidden one | the same, and §10.1.9.1 OrdinarySet |
| After `TypeError.prototype.name = 'X'`, `throw new TypeError('m')` prints `Uncaught X: m`, and `String(e)` is `X: m`. Today both say `TypeError: m` | §20.5.3.4 for `String(e)`; the printed text is VM-defined |
| A clone has no own `name` | HTML §2.7.7 step 22 |
| `throw Object.create(TypeError.prototype)` prints `Uncaught TypeError` | VM-defined text |
| A parse error in `importScripts` is a SyntaxError | §1.2 |

### §1.7 DOMException

Its shape is not in scope, because it is already right: its prototype inherits from %Error.prototype% (Web IDL
§3.14.1), its `name` is an accessor on that prototype, and its constructor inherits from %Function.prototype% as an
interface object without a parent. `instanceof Error` stays true. `instanceof SyntaxError` and every other native class
becomes false; today it is true. The code edit is one read of the array in `vm/host/dom_exception.rs`.
The host sites that throw an ECMAScript SyntaxError where a spec asks for a DOMException stay with
`#11-host-syntaxerror-domexception`.

### §1.8 A `prototype` that is replaced or is not an object

E2 does not meet it. The `prototype` of every error constructor is { ¬W, ¬E, ¬C }, and so is that of a class. An error
constructor gets as newTarget only itself or a class that extends it, so `new_receiver` (`vm/ops.rs`) always finds an
object. Its fallback to %Object.prototype% is wrong for GetPrototypeFromConstructor (§10.1.14 step 6), and can be
reached here only with `Reflect.construct`, which does not exist. It stays with
`#11-vm-get-prototype-from-constructor-fallback`. T-PROTO-FIXED (§4.1) pins the premise.

## §2. Coupled invariants, and the split verdict

**P**: each of the eleven classes has its own prototype. **S**: each construction site uses the prototype of its class.
**C**: the clone's prototype comes from the serialized name. **N**: no instance has an own `name` that script did not
set. **K**: a constructor's [[Prototype]] is %Error%. **G**: the collector keeps every prototype in the array.

| Pair | Intersection |
|---|---|
| P × S | P alone makes `instanceof` false for every error the VM throws. Same commit |
| P × C | P with the old table breaks `structuredClone(new RangeError()) instanceof RangeError`. Same commit |
| P × N | N alone makes every `name` `"Error"`. N needs P and S |
| S × N | With N, a wrong prototype gives a wrong `name` as well, so tests on `name` also check the class |
| C × N | `define_error_name` goes; the clone's `name` comes from the prototype that C chooses |
| P × K | One installer step links both; K needs %Error% to exist first, so `Error` is the first row |
| P × G | An array element is not seen by the field check, so T-GC reads the array |
| The other pairs | No shared mechanism: no construction site reads a constructor's [[Prototype]], and no root changes |

**Split verdict** (umbrella §0.2): one PR. P, S, C and N cannot land apart. K has no site in common with S, but it is
one line of the installer that P writes; alone it would edit the same function twice.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §20.5.1.1 Error ( message [ , options ] ) | 1-3 | call and construct; `message` given or not | `native_error_constructor`; step 4 is `#11-vm-error-install-error-cause` | ✓ | yes |
| ECMA-262 §20.5.3.1 Error.prototype.constructor | — | — | `install_error_class` | ✓ | no |
| ECMA-262 §20.5.5.1 EvalError | — | constructor and prototype; no engine path throws one | a row of the table | ✓ | no |
| ECMA-262 §20.5.6.1.1 NativeError ( message [ , options ] ) | 1-3 | six classes; call and construct | `native_error_constructor` | ✓ | yes |
| ECMA-262 §20.5.6.2 Properties of the NativeError Constructors | — | [[Prototype]]; `prototype` { ¬W, ¬E, ¬C } | `install_error_class` | ✓ | no |
| ECMA-262 §20.5.6.3 Properties of the NativeError Prototype Objects | — | [[Prototype]], `constructor`, `message`, `name` | `install_error_class` | ✓ | no |
| ECMA-262 §20.5.7.1.1 AggregateError ( errors, message [ , options ] ) | 1-3 | call and construct | `native_aggregate_error_constructor` | ✓ | yes |
| ECMA-262 §20.5.7.2 Properties of the AggregateError Constructor | — | [[Prototype]] | `install_error_class` | ✓ | no |
| ECMA-262 §20.5.7.3 Properties of the AggregateError Prototype Object | — | attributes of `constructor` | `install_error_class` | ✓ | no |
| ECMA-262 §27.5.4.3.1 PerformPromiseAny ( iteratorRecord, ctor, resultCapability, promiseResolve ) | 5.b.ii.1, 5.e.vii.1 | input empty; last input rejects | `build_aggregate_error` | ✓ | yes |
| ECMA-262 §5.2.4.2 Throw | — | one class for each `VmErrorKind` | `vm_error_to_thrown` | ✓ | yes |
| ECMA-262 §10.1.14 GetPrototypeFromConstructor ( ctor, intrinsicDefaultProto ) | 3, 6 | not met (§1.8) | none | ✓ (no touch) | no |
| WHATWG HTML §2.7.7 StructuredDeserialize ( serialized, targetRealm [ , memory ] ) | 22.1-22.7 | seven names | `error_intrinsic_prototype` | ✓ | yes |
| WHATWG HTML §8.1.4.4 Calling scripts | run a classic script, 6 and 8.1 | parse error, rethrow | `error_class` | ✓ | yes |
| WebAssembly JavaScript Interface §5.10 Error Objects | 2.1 | three classes | `install_error_class`, `wasm_error_to_js_value` | ✓, but for the attributes of `constructor` | yes |

Attributes that a clause does not name are { W, ¬E, C } (ECMA-262 §18). The own `name` of a built-in function is the
exception in the same section: { ¬W, ¬E, C }. `create_native_function_keyed` gives every constructor that today.
Breadth: 3 specs, 15 rows, one PR by the measure of `preflight.py`.

### §3.1 User-input touch audit

The constructors take `message` from script. `ToString` runs script; its order and rooting do not change. The
deserializer takes the name from a record, as a closed enum. The throw path takes only message text from script.

## §4. Tests

### §4.1 Cells

New file `vm/tests/tests_error_prototypes.rs` (NEW), because `tests_error_data.rs` and `tests_promise.rs` are at 928
and 943 lines. "Red" is the expected result at the base; the implementation runs it and records it in the PR body.

| Cell | Asserts | Base |
|---|---|---|
| T-SHAPE | In a window, a dedicated worker and a service worker, for `Error`, the six classes and AggregateError: the prototypes are pairwise distinct; the parent of each prototype and constructor; own `constructor`, `name`, `message` with value and attributes; the attributes of `prototype`; the constructor's own `name`, its value and { ¬W, ¬E, C } (green at the base); the prototypes tag `[object Object]` | red |
| T-WASM-SHAPE | The three Wasm classes, in the same three realms: the parent of constructor and prototype, `name`, `message`; `prototype.constructor` is own and is the same constructor; the constructor's own `name` as in T-SHAPE; the property on `WebAssembly` is { W, ¬E, C }. The attributes of `prototype.constructor` are installer PR 4's and are not asserted | red (constructor's parent) |
| T-MAKE | For each of the eleven classes, with and without `new`: the prototype is the class's; own names are `message` when given (plus `errors` for AggregateError), and no `message` when it is absent or `undefined`. For AggregateError these are `AggregateError([])` and `AggregateError([], undefined)` | red |
| T-AGG-NOARG | `AggregateError()`, with and without `new`, throws an error with %TypeError.prototype% (§20.5.7.1.1 step 5, GetIterator of `undefined`) | red (the prototype) |
| T-THROW | One script for each class: `null.x`, an undeclared name, `new Array(-1)`, `JSON.parse('{')`, `decodeURIComponent('%')`. The caught error's prototype is the class's and its only own name is `message` | red |
| T-THROW-KIND | Unit: `vm_error_to_thrown` for each `VmErrorKind`, through an exhaustive `match` so that a new kind does not compile without a row. `ResourceLimit` gives RangeError, `InternalError` gives Error, `CompileError` gives SyntaxError | red |
| T-ANY | `Promise.any([])` and `Promise.any([Promise.reject(1)])`: %AggregateError.prototype%, own names `message` and `errors` | red |
| T-WASM-BRIDGE | A compile error, a link error and a trap: the prototype of each class, own name `message` | green, stays |
| T-SUBCLASS | `class X extends RangeError`: instance, prototype and static chains; `new X().name` is `'RangeError'`; with a `name` on `X.prototype`, that one, also in `String(e)`; `this.name = 'X'` is own and enumerable | red |
| T-NAME-CHANGED | After `TypeError.prototype.name = 'X'`: the text of an uncaught `new TypeError('m')` is `Uncaught X: m`, `String(e)` is `X: m`, and an uncaught RangeError and the `Display` text of `VmError::type_error('m')` keep theirs | red |
| T-CLONE | For `Error` and the six: the clone has the class's prototype and no own `name`. A TypeError whose `name` is set to `'RangeError'` clones on %RangeError.prototype%. AggregateError and the Wasm classes clone on %Error.prototype%. One row in a worker realm | red |
| T-DOMEX | `new DOMException('m', 'SyntaxError')`: `instanceof Error`, and of none of the six; `Object.getPrototypeOf(DOMException) === Function.prototype` | red (the six) |
| T-PROTO-FIXED | Assigning or redefining `prototype` on `TypeError` and on a class that extends it throws a TypeError, and `new` still gives the old prototype | green, stays |
| T-IMPORT | `importScripts` of a source that does not parse throws an error with %SyntaxError.prototype% | red |
| T-GC | `gc/tests.rs`: after all globals are deleted and a collection, every element of `error_prototypes` is alive, in the three realms of that test | new |

### §4.2 Existing tests that change

**The population: tests that depend on an error's own `name`.** One search for each way to see or lose an own property:
`git grep -hP '<pattern>' a156f122d -- crates | wc -l`. The hits in a test function that makes, catches or names an
error (251 functions, found with a script) were read one by one; the others were skimmed. "On an error" counts lines,
DOMExceptions included. None is outside `elidex-js`. The search does reach the other crates: `getOwnPropertyDescriptors?\b`
has 3 lines in `elidex-shell`.

| Pattern | Lines | On an error |
|---|---|---|
| `getOwnPropertyNames` | 69 | 4 |
| `getOwnPropertyDescriptors?\b` | 354 | 11 |
| `hasOwnProperty` / `Object\.hasOwn\b` / `propertyIsEnumerable` / `Reflect\.ownKeys` | 105 / 11 / 24 / 1 | 2 / 0 / 0 / 0 |
| `Object\.(keys\|values\|entries)\b` | 187 | 13 |
| `JSON\.stringify` | 192 | 2 |
| `\bfor ?\(((const\|let\|var) )?\w+ in\b` | 122 | 1 |
| `Object\.assign` / `\{ ?\.\.\.\w` | 52 / 46 | 2 / 1 |
| `setPrototypeOf` | 94 | 4 |
| `delete [\w.]+\.name\b` | 11 | 4 |
| `\.name ?= ?[^=>]` | 68 | 10 |
| `defineProperty\([\w.]+, ?'name'\|(acc\|hid)\([^;]*'name'` | 21 | 15 |

(`\|` is `|` in the command.) Lines on an error that are not in the next table keep their result: they look at
enumerable properties, at `message`, `cause` or `errors`, or set the `name` that they read.

| Test | Change and reason |
|---|---|
| `tests_promise.rs` `promise_any_aggregate_error_has_own_name_matching_ctor_path` | It pins the deviation. T-ANY replaces it |
| `tests_promise.rs` `error_constructors_callable_without_new`, `error_instance_name_and_message_are_non_enumerable`, `vm_thrown_type_error_inherits_from_error_prototype` | Assert the class instead of `Error`; comments that describe an own `name` or the shared prototype go |
| `tests_string_complement.rs` `new_error_undefined_skips_message_property` (moved first, §5) | The own names of `new Error(undefined)` are `''`, not `'name'`; the comment names §20.5.1.1 step 3 |
| `tests_indexeddb_value.rs` `an_error_object_is_stored`, case `reprototyped` | `true TypeError true` becomes `true Error true`. On the prototype `{}` the error has no `name` any more, so HTML §2.7.4 steps 18.1-18.2 store `Error` |
| `tests_error_data.rs` T-PROMO-UPGRADE, row `el.name` | `'TypeError'` becomes `'undefined'`: the constructor writes nothing on the element. This is the new value that the umbrella §4 asks for. `tagName` still kills E1's M18 |
| `tests_error_data.rs` T-ENUM | `name` leaves the list of own names |
| `tests_error_data.rs` T-NAME-UNIT | The result stays. Its comment says that script cannot see the chosen name; it can now, in T-CLONE |
| `tests_error_data.rs` T-CLONE-NAME-GET; `tests_serialize_changes.rs` row "inherited name among the six" and `INHERITED` | The `delete e.name` that uncovered the inherited name goes |
| `tests_serialize_changes.rs`, rows "enumerable own name" and "frozen own name" | `own w-c` becomes `not own`, and the comment on the constructors' `name` goes |
| `tests_exception_text.rs` `text_of_an_object_created_on_an_error_prototype` | `Uncaught TypeError` |
| `tests_exception_text.rs` `error_instance_reads_name_and_message` | The results stay. The comment that the constructors set an own `name` goes |
| `tests_dom_exception.rs`, `tests_websocket/ctor.rs` | The comments that say `instanceof SyntaxError` cannot be tested go, and the assertion comes |
| `tests_global_object_record.rs` `BUILTINS`, `tests_platform_object_census/recipes.rs` | `EvalError` is a new global |
| `tests_callframe_construct_mode.rs`, `tests_gc_host_objects.rs`, `gc/tests.rs` | Read the array instead of a field |

### §4.3 The tests that compare with `instanceof`

These comparisons are true for every native error today.

```sh
N='(EvalError|RangeError|ReferenceError|SyntaxError|TypeError|URIError)\b'
git grep -hP "^(?!\s*//).*instanceof $N" a156f122d -- crates | wc -l   # 404 lines
git grep -lP "^(?!\s*//).*instanceof $N" a156f122d -- crates | wc -l   # 111 test files or modules
```

By class, comment lines included (`git grep -nP 'instanceof RangeError\b' a156f122d -- crates | wc -l`, and so on):
TypeError 353, RangeError 38, ReferenceError 13, SyntaxError 3, EvalError 0, URIError 0. Two effects follow.

1. *On the correct head some may turn red, because the VM throws another class than the test says.* The shared
   prototype hid that. Read the spec step for each. If the VM is right, correct the test. If the VM is wrong, do not
   bend the test. E2 corrects the VM only when that is one line; every other site is listed, with its step, for the PM.
2. *Under the PM's mutation (the throw path uses `Error.prototype`) they turn red if the VM made the error.*
   Three read by hand:

| Test | Prediction |
|---|---|
| `tests_array_buffer.rs` `ctor_negative_length_throws_range_error` | red: `new ArrayBuffer(-1)` throws through `vm_error_to_thrown` |
| `tests_text_encoding.rs` `text_decoder_invalid_label_throws_range_error` | red: the same path from a host constructor |
| `tests_class_machinery.rs` `class_ctor_uncaught_throw_propagates_out_of_new` | green: script made the RangeError itself |

So the prediction is red in nearly all of these files. The implementation runs the mutation and records the number of
red tests and the names of those that stay green.

**Tests that would hide a wrong class after E2** ask only for `instanceof Error` (25 lines, the first command with
`Error\b`), or only whether something was thrown (not counted). `error_constructors_callable_without_new` hides it for
`TypeError()` and `RangeError()`, and §4.2 corrects it. `rl_identity_predicates` also reads `name`, so it does not hide
it. T-THROW-KIND checks every kind, so no class depends on such a test.

### §4.4 Mutants

| Mutant (final head only, one build at a time) | Killed by |
|---|---|
| M1 The throw path uses `Error.prototype` for every kind (the PM's) | T-THROW, T-THROW-KIND, and the tests of §4.3 |
| M2 One wrong class in the throw path: `RangeError` gives `TypeError` | T-THROW, T-THROW-KIND |
| M3a-g Each arm of `error_class()` gives `Error`: Type, Reference, Range, ResourceLimit, Syntax, Uri, CompileError | T-THROW-KIND, one row each |
| M4a-f Each arm of `error_intrinsic_prototype` but `Error` gives `Error` | T-CLONE, one row each |
| M5 The `Error` arm of the same table gives `TypeError` | T-CLONE |
| M6 The constructors' [[Prototype]] stays %Function.prototype%: for the ECMAScript rows, and for the Wasm rows | T-SHAPE; T-WASM-SHAPE |
| M7 The own `name` stays: in `error_ctor_impl`; in the throw path; in `build_aggregate_error`; in the deserializer | T-MAKE; T-THROW; T-ANY; T-CLONE |
| M8 A row of the table has the function of another class | T-MAKE, the rows without `new` |
| M9 `Error.prototype` is used by `AggregateError([])` without `new`; by `build_aggregate_error` | T-MAKE; T-ANY |
| M10 Two arms of `wasm_error_to_js_value` exchanged | T-WASM-BRIDGE |
| M11 `message` is defined when the argument is `undefined` | T-MAKE |
| M12 `constructor` with `BUILTIN` on the ECMAScript prototypes | T-SHAPE |
| M13 No `constructor` on the prototype: of an ECMAScript class; of a Wasm class | T-SHAPE; T-WASM-SHAPE |
| M14 `error_prototypes` is not in the GC roots | T-GC |
| M15 E1's M17: `serialized_error_name` gives `Error` for every value. Script can see it now | T-CLONE |

### §4.5 What the implementation measures

- The red run of each cell at the base, the counts of §4.3, and the checks of CLAUDE.md "Push 前". No speed bound: no
  hot path changes, and making an error does one property definition less.
- The two greps that must be empty at the end, outside `docs/`: `git grep -n 'vm-native-error-prototypes' -- crates`
  (8 lines at the base) and `git grep -nw 'define_error_name' -- crates` (2 lines).

## §5. The PR

Commits:

1. A pure move that splits `vm/tests/tests_string_complement.rs` (1039 lines; about 770 after it). Its seams, from its
   own banners and test names: "Global URI encoding/decoding" (12 tests) goes to `tests_uri.rs` (NEW); "BoundFunction
   [[Construct]]" and the other `bind_*` tests (10) go to `tests_bound_function.rs` (NEW); the four error tests
   ("SyntaxError / URIError constructors", `new_error_undefined_…`, `error_to_string_…`) go to
   `tests_error_prototypes.rs`, which this commit makes.
2. `ErrorClass`, the array and `error_class()`. No behaviour change: the native errors' slots hold `Error.prototype`,
   and the arm for `CompileError` waits for commit 3.
3. Everything else in the code, with the tests. §2 says why it cannot be split.
4. The plans: this slot closed in the umbrella, and the lines of §5.1. The umbrella's §5 obligation to add a pointer row
   **NE** to the VM P4 slice plan and slot ledger is removed; the PM withdrew it, because E2 closes the slot.

**Sizes.** `vm/mod.rs` (2799 lines) and `vm/gc/collect.rs` (1588) are over 1000. Both shrink: five fields and five roots
go, and one of each comes. The first edit is inside one struct declaration and the second in a flat list of roots, whose
split `docs/plans/2026-07-vm-p4-touch-time-split-record.md` assigns. So only the test file is split first.

**Estimate.** Code: about 190 lines added and 330 removed. Tests: about 420 added and 100 removed, and
about 270 moved by commit 1. Not measured.

### §5.1 Neighbours

| Neighbour | Meeting point |
|---|---|
| Interface installer, PR 1 to PR 4 | PR 1 records `WebAssembly` and the prototypes; if it lands first, E2 updates its record files. PR 4: §1.3 |
| R-JS-3 | Turns T-PROMO-UPGRADE to the spec outcome. The value of `el.name` is already the spec's after E2 |
| `#11-wasm-limits-range-error` | After E2 its tests can use `instanceof` |

Statements in other plans that are true until E2 lands, and that commit 4 corrects: the umbrella §1 (row E2) and §4;
`docs/plans/2026-12-serialized-value-and-idb-storage.md` §4.8 and its row of this slot in §7.2; the installer's §3 row
for ECMA-262 §20.5.6.2, its sentence on %Error% and its row of this slot; and
`docs/plans/2026-11-vm-native-construct-contract.md`: `:150`, `:154`, `:165` and `:699` list `EvalError` as absent and the
prototypes as open; `:310-311` and `:531` name `error_entry`, which becomes `native_error_constructor`; `:96` and `:511`
count five NativeErrors, which are six, so their total of 28 constructors is 29. Its `:769` is E1's own count of ten and stays.
