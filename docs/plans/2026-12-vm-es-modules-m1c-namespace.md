# VM ES modules, PRs M1c-1 to M1c-3 — the namespace object and `import.meta`

Written 2027-01-01. Umbrella: `docs/plans/2026-12-vm-es-modules.md` (called U; its decisions are not argued again). The
code was read with all of M1b in it (`docs/plans/2026-12-vm-es-modules-m1b-records.md`, called B). File names are
relative to `crates/script/elidex-js/src` unless they start with `docs/`, `crates/`, `scripts/` or `.claude/`. No cargo
command was run. What was not checked is in §9.

**Goal.** `import * as ns`, `export * as ns` and an import that resolves to a namespace link and give the object of
ECMA-262 §10.4.6. Every property path of the VM asks that object's own internal methods, and asks them in one file.
`import.meta` is one object per module, with the properties that the host names. The refusal of B goes away.

## §1. Scope
**Three PRs.** M1c-1 goes before M1c-2. M1c-3 needs neither and can land at any time after M1b.

| | M1c-1: one seam | M1c-2: the namespace | M1c-3: `import.meta` |
|---|---|---|---|
| In | a file that answers for an object whose names are not in its storage; every caller goes through it. Before it, a pure move out of `vm/coerce.rs` (§7) | the kind; GetExportedNames, GetModuleNamespace; the eleven internal methods; Link of the three forms; `Object.seal` and its three partners; the global object's inherited names | the op, `import_meta_properties`, the object in the record |
| Axes | kinds × paths | internal methods × paths, × bindings without a value, × roots | host call × roots |
| Right alone because | no answer changes. The existing tests and S1 to S3 say so | a namespace has every method when a program can first get one | a module without a loader gets an empty object, as the default of the host hook says |
| Lines without tests | 150, and 155 moved | 613 | 114 |

U first had one PR of 600 lines with three axes. The rule on edge-dense work in `CLAUDE.md` asks for a cut where there
is a clean one, and there are two. `import.meta` shares only the record with the namespace. The seam is a change of
form: a reviewer checks it against today's answers, and checks M1c-2 against the specification. M1c-2 still has three
axes. They cannot be parted: a method without a path has no test, and a namespace that answers on some paths only is
wrong on the others. The matrix is in §4.2 and §4.5, with a test for each cell.

**Outside, with the receiver.**
- `import.meta.url` and `import.meta.resolve`: M2a. The function object of `resolve` needs the access to the VM that M2a
  gives to the loader. M2a adds what it needs to `ImportMetaValue` (NEW, §4.8).
- `import()` and its namespace result: M3. It calls `get_module_namespace` (NEW).
- A namespace of a module that is no Source Text Module Record: M6a.
- [[Set]] with a receiver that is not the target object. Two callers can ask for it: `Reflect.set`
  (`#11-vm-proxy-reflect`) and a write to a `super` property (`#11-step9-class-extras`). The VM has neither: there is no
  `Reflect`, and the ops of `super` properties are stubs. `write_data_to_receiver` writes a data property that the
  receiver has in place, without [[GetOwnProperty]] of the receiver. The one that comes first adds that question.
- `Proxy`: row 10b of the slice plan. It gets an arm in the seam (§4.1).

## §2. Coupled invariants
- **N1 one place.** An object whose string keys are not in its storage is asked through `vm/virtual_own.rs` (NEW). No
  other file has an arm for the namespace, except those of §4.3 (kind, trace, clone).
- **N2 fixed names.** The list of names and targets is made once and does not change. Only values change.
- **N3 no value kept.** The namespace holds no export value. Each read goes to the slot of the target.
- **N4 no value yet.** What reads a value throws a ReferenceError for a slot without one. What asks for a name only does
  not: [[HasProperty]], [[Delete]], [[OwnPropertyKeys]], [[Set]].
- **N5 one object.** A record has at most one namespace and one `import.meta`.
- **N6 no recursion.** Neither the walk over stars nor a namespace that names a namespace is on the native stack.
- **N7 roots.** The record marks its two objects. The namespace marks its record.
- **N8 no borrow over the host.** While the loader names the properties of `import.meta`, core holds no reference into
  the VM.
- **N9 no cache.** No inline cache answers for a namespace, as the receiver or as a prototype.
- **N10 a question makes nothing.** A question to a namespace about its own names allocates nothing on the collected
  heap when it succeeds. This holds for each function of the seam. So a [[Get]] of an export starts no collection.

M1c-1 has N1 and N9. M1c-2 has N1 to N7, N9 and N10. M1c-3 has N5, N7 and N8.

| Pair | Where they meet | How it holds |
|---|---|---|
| N1 × N4 | `in` walks the prototypes with the walk of a read, which would read the value | the walk has a second form that asks for presence (§4.2) |
| N1 × N9 | a cached read of an inherited property | the seam's answer has no position in a storage, and `ic_get_found` caches only a position |
| N1 × N3 | `ns.x` two times with a write between them | the seam has no copy; `get_module_var` reads the slot each time |
| N2 × N3 | a target is an own slot of a module | a slot number does not change after Link |
| N2 × N5 | a module is asked for its namespace while Link of a circle is under way | names and targets depend on the loaded graph only, not on the status (B §4.6). So the first list is the right one |
| N2 × N4 | a target module has no environment yet, or never gets one | the list has the target all the same; the read throws a ReferenceError (§10.4.6.8 step 11) |
| N3 × N7 | a value is reachable through the namespace only | namespace → record → loaded modules → their slots |
| N4 × N9 | a slot gets its value after the first read threw | nothing was cached |
| N5 × N7 | Link fails after a namespace was made | the record keeps it; a second Link finds the same object |
| N5 × N6 | two modules export each other's namespace | a target `Namespace` (NEW) is a module id, so neither object needs the other to be made first (§4.4) |
| N5 × N10 | a read of a namespace inside a namespace needs its object | the object is made together with the outer one. A namespace that exists has the namespaces of all its targets in their records |
| N6 × N10 | making one namespace makes others | a loop over a list of modules, not a call in a call |
| N6 × N7 | several namespaces are made in one loop, and a collection starts there | all of them are on `vm.stack` until the records have them |
| N4 × N10 | a slot without a value | the function returns a `VmError`, which is no object. The `Error` object is made where any thrown error becomes a value (§4.5) |
| N5 × N8 | the loader is asked while the record has no object yet | the loader has no access to the VM in M1c, so the hook cannot come back to the same `import.meta`. The access that M2a adds must run no module code; its plan says how |
| N7 × N8 | the loader gives a value, and core allocates after it | the loader keeps the value as a root, as `LoadFailure::Value` says for its own; the new object is on `vm.stack` |

The pairs that are not in the table do not meet: N1 × N2, N1 × N5, N1 × N6, N1 × N7 and N1 × N8 (the seam keeps
nothing); N2 × N6; N2 × N7 (names are strings, and the VM frees no string); N2, N3, N4, N6 and N9 with N8 (the hook
knows no binding); N2 × N9; N3 × N5; N3 × N6; N3 × N9 (this is N1 × N9); N4 × N5; N4 × N6; N4 × N7 (a slot without a
value has no edge); N5 × N9; N6 × N9; N7 × N9; N10 with N1, N2, N3, N7, N8 and N9 (it adds no edge, name or cache, and
M1c-3 is no question to a namespace).

## §3. Spec coverage map
| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §10.4.6.1 | 1 | — | the field `prototype`, set once (M1c-2) | ✓ | yes |
| ECMA-262 §10.4.6.2 | 1 | null: true; an object: false | `native_object_set_prototype_of`, no change (M1c-2) | ✓ | yes |
| ECMA-262 §10.4.6.3 | 1 | — | the field `extensible`, set once (M1c-2) | ✓ | yes |
| ECMA-262 §10.4.6.4 | 1 | — | `prevent_extensions` (M1c-2) | ✓ | yes |
| ECMA-262 §10.4.6.5 | 1–5 | Symbol; not exported; no value yet; value | seam `own_property` (M1c-2) | ✓ | yes |
| ECMA-262 §10.4.6.6 | 1–9 | Symbol; not exported; no value yet; each field that refuses (4–7); value the same or not (8); no field (9) | seam `define` (M1c-2) | ✓ | yes |
| ECMA-262 §10.4.6.7 | 1–4 | Symbol; exported, with and without a value; not exported | seam `has` (M1c-2) | ✓ | yes |
| ECMA-262 §10.4.6.8 | 1–12 | Symbol; not exported; a namespace (9); no environment (11); no value (12); value | seam `get`, `get_element` (M1c-2) | ✓ | yes |
| ECMA-262 §10.4.6.9 | 1 | every key, Symbol too; the namespace is the target or a prototype | seam `set`, `refuses_inherited_set`, `index_for_set` (M1c-2) | ✓ | yes |
| ECMA-262 §10.4.6.10 | 1–4 | Symbol; exported; not exported | seam `delete` (M1c-2) | ✓ | yes |
| ECMA-262 §10.4.6.11 | 1–3 | exports, then symbols | seam `keys` (M1c-2) | ✓ | yes |
| ECMA-262 §10.4.6.12 | 1–10 | — | `get_module_namespace` (M1c-2) | ✓ | yes |
| ECMA-262 §28.3.1 | — | `"Module"`, all three attributes false | `get_module_namespace` (M1c-2) | ✓ | no |
| ECMA-262 §16.2.1.13 | 1–4 | made before; null or ambiguous name left out (3.c.ii) | `get_module_namespace` (M1c-2) | ✓ | yes |
| ECMA-262 §16.2.1.7.2.1 | 1–9 | a circle of stars (3); `default` of a star (8.d.i); a name found twice (8.d.i.1) | `exported_names` (M1c-2) | ✓ | yes |
| ECMA-262 §16.2.1.7.3.1 | 1, 7 | 7.b; 7.c.iv; an indirect export that is a namespace (1) | `initialize_module_environment` (M1c-2). The rest is B's | ✓ | yes |
| ECMA-262 §7.3.15 | 1–6 | sealed; frozen; a refused define; no value yet | `Object.seal`, `Object.freeze` (M1c-2) | ✓ | yes |
| ECMA-262 §7.3.16 | 1–6 | sealed; frozen; no value yet | `Object.isSealed`, `Object.isFrozen` (M1c-2) | ✓ | yes |
| ECMA-262 §10.1.9.2 | 1.b | the parent is a namespace: its [[Set]] answers false | `find_inherited_property`, `array_index::lookup` (M1c-2) | ✗ (receiver ≠ target: §1) | yes |
| ECMA-262 §9.1.1.2.1 | 2, 3 | the global object inherits from a namespace | `resolve_global_binding` (M1c-2). 4–7 are LegacySemantics' (`with`) | ✗ (`with`) | yes |
| ECMA-262 §9.1.1.2.5 | 2–4 | the same | `set_global_binding` (M1c-2) | ✓ | yes |
| ECMA-262 §9.1.1.2.6 | 2–4 | the same | `get_global_binding` (M1c-2) | ✓ | yes |
| ECMA-262 §13.3.12.1 | ImportMeta 1–6 | first read; later read | `Op::ImportMeta` (M1c-3) | ✓ | yes |
| ECMA-262 §13.3.12.1.1 | the default | no loader; a loader without the method; a list | `ModuleLoader::import_meta_properties` (M1c-3) | ✓ | no |
| ECMA-262 §13.3.12.1.2 | the default | does nothing. HTML gives no other | no hook (M1c-3) | ✓ | no |
| Web IDL §3.9.7 | visibility 5 | a prototype of a collection is a namespace with that name | `key_on_prototype_chain` (M1c-2) | ✓ | yes |
| WHATWG HTML §2.7.4 | 23 | a namespace: DataCloneError | `classify` (M1c-2) | ✓ | yes |

**Breadth.** Three specifications, 27 rows: 24 in M1c-2, three in M1c-3. M1c-1 changes no answer and has none.

**Split decision.** Three PRs, §1. The 24 rows of M1c-2 are one object: twelve are the sections of §10.4.6.

### §3.1 User-input touch audit
The input is the shape of the graph, the export names, the keys that code asks for, and property descriptors. *Depth*:
the walk over stars is a loop with its own stack (§4.4). *Keys*: a key reaches the seam as a `PropertyKey`, or as a
value that is not converted yet (`get_element`). The seam converts a Number and leaves an object alone, so the script
of a conversion runs once, at the place where it runs today. *Ids*: a slot and a module id in a target come from
`resolve_export`. *Names*: an export name can be any well-formed string (§16.2.3), such as `"0"`, `"a b"` or
`"__proto__"`. The list has string ids and no parsed form. *Descriptors*: they are converted before `define_exotic`, so
no script runs inside the nine steps. *Host*: a name and a value from the loader (§4.8).

## §4. Design
### §4.1 The seam (M1c-1)
**Decision: one file replaces the scattered questions.** `has_virtual_names` stays the one predicate and gets the kind.
What it guards today is asked at each path in another form: `virtual_name`, `try_host_property`,
`legacy_own::supports` with one of eight functions, a closure of `array_index.rs`. A core arm beside each of these would
be a second way. So the questions move into `vm/virtual_own.rs`, one function for each question that a path asks:

| Function | Internal method | Without an answer |
|---|---|---|
| `get(vm, holder, key: PropertyKey) -> Result<Option<JsValue>, VmError>` | [[Get]] of an own name | `None`: look in the storage |
| `get_element(vm, id, key: JsValue) -> Option<Result<JsValue, VmError>>` | the same, for a key that is not converted | `None` |
| `has(vm, holder, key: PropertyKey) -> Result<bool, VmError>` | [[HasProperty]], own names only | `false` |
| `owns_name(vm, id, name: StringId) -> Result<bool, VmError>` | the question of Web IDL §3.9.7 step 5, without visibility | `false` |
| `own_property(vm, id, key: OwnKey) -> Result<Option<Property>, VmError>` | [[GetOwnProperty]] | `None` |
| `keys(vm, id) -> Result<Option<Vec<OwnKey>>, VmError>` | [[OwnPropertyKeys]] | `None` |
| `delete(vm, id, key: PropertyKey) -> Result<Option<bool>, VmError>` | [[Delete]] | `None` |
| `define(vm, id, key: PropertyKey, desc: &Descriptor) -> Result<Definition, VmError>` | [[DefineOwnProperty]] | `Definition::Ordinary` |
| `set(vm, id, key: PropertyKey, value, same_receiver: bool) -> Result<SetOutcome, VmError>` | [[Set]] with the object as target | `Ordinary` |
| `refuses_inherited_set(vm, holder) -> bool` | [[Set]] with the object as a prototype, named key | `false` |
| `index_for_set(vm, holder, index: usize) -> Result<Option<bool>, VmError>` | the same, index key: whether the property is writable | `None` |

`SetOutcome` (NEW) has `Ordinary`, `Done` and `Refused`. A function begins with a `match` on the kind. In M1c-1 the arms
are the host kinds: the functions of `host/legacy_own.rs` with their bodies as they are, and the restricted window in
`get`, `get_element`, `own_property`, `owns_name` and `keys`. `has` is `get(..)?.is_some()` for a host kind, as `in`
does today. `define` makes the value that `legacy_own::try_define` takes, as `define_exotic` does today. `set` maps the
`bool` of `legacy_own::try_set_index` to `Done` and `Ordinary`. Three things come with M1c-2, which has their first
callers: `has`, `Refused` and `refuses_inherited_set`.

**The restricted window.** Its arms are the only callers of `window_property` and `window_keys`. Today
`descriptor::own_property`, `array_index::own_property`, `native_object_get_own_property_symbols` and
`OwnSnapshot::ordered` call them, each with its own descriptor. The arms give what these give:
- `own_property`: { value, W: false, E: false, C: true }, and the SecurityError for a name that is not allowed
  (HTML §7.2.3.5 step 7, §7.2.1.3.2 step 2). An enumeration asks for the names of `keys` only, so it never meets the
  error.
- `owns_name`: whether the name is allowed, and no error. The visibility walk of a collection asks it. Web IDL §3.9.7
  step 5.1 asks whether an object "has an own property" and has no step for an error; that the answer is "no" is
  VM-defined. That answer is the same for every name that is not allowed, whether the window has the name or not, so it
  tells nothing about the other origin.
- `keys`: `window_keys` (HTML §7.2.1.3.7).

Both answers to a name that is not allowed stay as they are, and S2 fixes each. Whether an access is allowed at all
(`check_window_write`, the denial in `array_index::walk`, the refusals of the integrity natives) stays outside.

**An answer without a value has no field for one.** `legacy_own::index_for_set` gives a `Property` with the value
`undefined` today, of which only the attribute is read. In M1c-1 it gives the attribute. The closure of
`array_index::walk` then answers with a `Lookup`, which gets the variant `Virtual { writable: bool }` (NEW) beside
`Found(Property)`. The two callers of `array_index::lookup` treat it as a data property with that attribute.
`lookup_for_get` answers with `Found`, since it has a value.

What does not go into the seam, and why:
- `check_window_write`, `remote_window` and the integer keys of a typed array. They are questions about access and about
  numbers, asked before any name, and have one form each already (`typed_index`).
- The early calls of `host::dataset` and `host::storage` in `set_named`, `get_property_val` and `op_in`. They decide the
  order of a named setter against the prototype chain for two interfaces. The namespace has no such order.
- `supports_uninterned_name`. Each export name is an interned string, so a name that is not interned is no export.

**Features.** In M1c-1 the file is behind `engine`, as its callers' blocks are: every arm is a host kind. M1c-2 takes
the `cfg` off the file, the blocks at the callers and the two empty closures of `array_index.rs`; only the host arms
keep one. Three parameters are then read by host arms only: `value` and `same_receiver` of `set`, `index` of
`index_for_set`. These two functions get `cfg_attr(not(feature = "engine"), allow(unused_variables))`.
`KeySource::Legacy` becomes `KeySource::Virtual` (NEW).

**`Proxy`** needs eleven traps, and each is a question above or one of the four that read a field ([[GetPrototypeOf]],
[[SetPrototypeOf]], [[IsExtensible]], [[PreventExtensions]]). Its slice adds arms, and functions for those four. It
also has to let `get` and `set` see the receiver. No path is touched again for own names.

### §4.2 The census
Two searches in `vm/`, without files whose name has `tests` in it:

```sh
/usr/bin/grep -rnE '\.storage\b|iter_keys\(|iter_properties\(|PropertyStorage::(Shaped|Dictionary) *[{(]' \
  --include='*.rs' . | grep -v tests
/usr/bin/grep -rnE 'walk_property|locate_property\(|lookup_property\(|OwnSnapshot::|own_property\(|define_exotic\(|\
try_delete_property\(|data_without_getters_or_host\(|array_index::lookup' \
  --include='*.rs' . | grep -v tests | grep -v 'fn '
```

(The second pattern is one line; it is broken here for its length.) Controls: `ObjectKind::StringWrapper` finds 17 lines
in the same files, `ObjectKind::ModuleNamespace` none. The searches `\.extensible\b`, `ordinary_set(`, `set_named::<`,
`set_property_val(`, `set_element(` and `find_inherited_property(` gave the callers of the last rows.

**Paths that ask through the seam.** *Today* names the block that the seam replaces. The tests are those of §6.

| Path | Function | Today | Serves | Namespace test |
|---|---|---|---|---|
| `locate_property` over `walk_property` (`vm/ops_property.rs`) | `get` | closure `virtual_name` | `ns.x`, an inherited read, ToPrimitive, `toString`, `then` of a promise resolution, iteration | N10, N12, N13, N41 |
| `locate_present` (NEW, beside it) | `has` | — (reads the value) | `op_in`, `resolve_global_binding`, `set_global_binding` | N14, N15, N36 |
| `lookup_element` (`vm/ops_element.rs`) | `get_element` | `try_host_property` | `ns[k]` with each type of key | N11 |
| `lookup_for_get` (`vm/array_index.rs`) | `get_element` | the same, in a closure | an inherited index read | N13 |
| `lookup` (`vm/array_index.rs`) | `index_for_set` | `legacy_own::index_for_set` | an inherited index write | N22 |
| `OwnKey::current`, `for_in_enumerable`, `descriptor::own_property` | `own_property` | `legacy_own::descriptor`; for a window `window_property` | the descriptor natives, `hasOwnProperty`, `propertyIsEnumerable`, spread, `Object.assign`, `for-in` | N23 to N27 |
| `OwnSnapshot::capture` | `keys` | `legacy_own::keys`; for a window `window_keys` | the same, `Object.keys`, `getOwnPropertyNames`, `JSON.stringify`, `webidl_record.rs`, the options of `import()` | N16 to N19, N27 |
| `OwnKey::get` | — | `has_virtual_names` | the value is in the descriptor; no second read | N25 |
| `try_delete_property` | `delete` | `legacy_own::try_delete` | `delete`, the JSON reviver, `array_mutation.rs` | N28 |
| `define_exotic` (`vm/exotic_define.rs`) | `define` | `legacy_own::try_define` | `Object.defineProperty`, `create_data_property`, class fields, the reviver, `Array.from` | N29 to N31 |
| `ordinary_set_with_throw` | `set` | `legacy_own::try_set_index` | `ns.x = 1`, `ns[k] = 1`, `++`, a pattern target | N20 |
| `write_data_to_receiver` | `define` | `legacy_own::try_define` | not reached: `set` has refused before | §1 |
| `find_inherited_property` (`vm/coerce.rs`, after the move `vm/property_lookup.rs`) | `refuses_inherited_set` | — | a write to an object below a namespace | N21 |
| `key_on_prototype_chain` (`vm/host/named_property_exotic.rs`) | `owns_name` | `legacy_own::supports_key`; for a window `array_index::own_property` | visibility of a collection's names | N37 |
| `prevent_extensions` and the four integrity natives | `keys`, `own_property`, `define` | a refusal, and reads of the storage | §4.6 | N32 to N35 |

**Paths that read the storage or a field themselves, and stay.**

| Path | For a namespace | Test |
|---|---|---|
| `ic_get_prop` (`vm/dispatch_ic.rs`) | `has_virtual_names` leaves before the cache | N38 |
| `ic_get_found` for an inherited hit | the seam's answer has `position: None`: not cached | N38 |
| `ic_set_prop`, `collect_set_prop_ic` | the shape has the symbol only, so a string key has no slot: never filled, never hit | N38 |
| `ic_get_global`, `ic_set_global`, `cache_own_global_data` | need a position: not filled | N36 |
| `CallIC` | about the function that is called, not where it was read | N10 |
| `native_object_get_own_property_symbols` (`vm/natives_object/descriptor.rs`), after the seam's `keys` for a restricted window | reads the storage, which has exactly the symbols | N19 |
| `getPrototypeOf`, `setPrototypeOf`, `isExtensible`, `isPrototypeOf` (`vm/natives_object/prototype.rs`, `integrity.rs`) | read the fields: null and false. `setPrototypeOf` compares with the present value, which is §10.4.7.2 | N31 |
| `Object.prototype.toString` | the tag is a stored symbol | N10 |
| `can_add_private_element` (`vm/private_elements.rs`) | allows it. PrivateFieldAdd has no question about extensibility in the edition that webref has (§7.3.27) | N39 |
| `own_global_data`, `has_restricted_global_property`, `can_declare_global_function` (`vm/global_env.rs`) | own properties of the global object, which is no namespace | — |
| `has_plain_own_properties` and the paths that it guards | false for the kind | N25 |
| promise, regular expression and array fast paths | each asks for its own kind and a known prototype | N41 |
| `shape_ops.rs`, `globals_install.rs`, `array_length.rs` | behind `define_exotic`, or on an object that the realm makes | N29 |
| `coerce::data_without_getters_or_host` | the text of an error, the `prototype` of a generator function, the installation of the realm: none asks a namespace for an export that decides something | — |
| `host/serialized_value/serialize.rs` | after `classify`, which refuses the kind | N40 |
| `host/document.rs`, `events.rs`, `location.rs`, `serialized_value/deserialize.rs` | objects that the host makes | — |
| `super.x` ops, `GetSuperElem` | stubs (`#11-step9-class-extras`) | — |

**What U's table did not have**: the global object's record, whose lookup `coerce::locate_property` sees no virtual
name; a named write below a namespace; the visibility walk of a collection. They are in the tables above.

`locate_present(id, key) -> Result<Option<PropertyPlace>, VmError>` says whether and where, and cannot give a value.
`FoundProperty` is parted for it: `PropertyPlace` (NEW) has `holder`, `hops` and `position`, and `FoundProperty` is a
`result` and a `place`. `walk_property` is generic over what it takes from a property that it finds, and gives it
together with the place. `locate_property` takes a `PropertyResult`, `locate_present` takes nothing; for a name outside
the storage the first asks `get` and the second `has`. The treatment of a typed array's index is the same.
`fill_get_prop_ic` and `cache_own_global_data` read the place only, so they take a `&PropertyPlace`.

**The global object.** `Object.setPrototypeOf(globalThis, ns)` makes an export a global name. `get_global_binding` and
`find_global_binding` use `VmInner::locate_property`, so a slot without a value is a ReferenceError (§9.1.1.2.6 step 4).
`locate_in_object_record`, which `resolve_global_binding`, `set_global_binding` and `vm/legacy/global_store.rs` ask, is
`locate_present`. It takes `&mut self` and returns a `Result`; so does `resolve_global_binding`, and its callers in
`vm/dispatch_ic.rs` and `vm/global_env.rs` get a `?`. This changes an answer for the host kinds too: a collection on
the prototype chain of the global object gives its names to a read, as HasProperty (§9.1.1.2.1 step 2) and Get ask for.
A write goes another way than below a namespace: [[Set]] of a collection that is not the receiver ignores its named
properties (Web IDL §3.9.2 step 2), so the global object gets an own property, as today. So it is a
commit of its own in M1c-2, which has N36, N46 and the reason in its message. §5 measures the global names.

### §4.3 The kind (M1c-2)
```rust
// object_kind.rs
/// A module namespace exotic object (ECMA-262 §10.4.6).
ModuleNamespace(Box<ModuleNamespace>),

// module/namespace.rs (NEW)
pub(in crate::vm) struct ModuleNamespace {
    /// `[[Module]]`.
    pub(in crate::vm) module: ModuleId,
    /// `[[Exports]]`, in code unit order.
    names: Box<[StringId]>,
    /// What each name means, in the order of the string ids.
    targets: Box<[(StringId, NamespaceTarget)]>,
}
#[derive(Clone, Copy)]
enum NamespaceTarget { Binding { module: ModuleId, slot: u16 }, Namespace(ModuleId) }
```
- **Core, not host.** The kind and the file are not behind a feature, as the rest of `vm/module/`.
- The payload is a box: `ObjectKind` may not grow over 72 bytes, which an assertion in the file checks.
- `NamespaceTarget` is no `Resolution`: a namespace has no null and no ambiguous name (§10.4.6.8 step 6), and the type
  says so. A name is found by a binary search over the ids. There is no second hash table.
- The answer is kept in the object, so step 5 of [[Get]] is no call of `resolve_export`. It cannot change after Link
  (N2).
- The storage has one property, `@@toStringTag`: `well_known.module_tag` (NEW), `"Module"`, not writable, not
  enumerable, not configurable. `prototype` is `None`, `extensible` is `false`. Both are set at creation and no path
  changes them.
- `is_callable` and the other predicates in `vm/object_kind/predicates.rs` answer false.
- Exhaustive matches: `vm/gc/trace.rs` (§4.9) and `host/serialized_value/classify.rs`, where the kind is
  `CloneKind::Unclonable`. The compiler names any other.
- It is no component on an entity: a module record belongs to a VM and to no element, and the object is a per-VM handle.

### §4.4 GetExportedNames and GetModuleNamespace (M1c-2)
Both are in `vm/module/namespace.rs`.

```rust
enum Exporter { One(ModuleId), Several }

impl Modules {
    /// ECMA-262 §16.2.1.7.2.1 GetExportedNames, with the module that says each name itself.
    fn exported_names(&self, root: ModuleId, default: StringId) -> Result<HashMap<StringId, Exporter>, VmError>;
}
impl VmInner {
    /// ECMA-262 §16.2.1.13 GetModuleNamespace.
    pub(in crate::vm) fn get_module_namespace(&mut self, module: ModuleId) -> Result<ObjectId, VmError>;
}
```

**`exported_names`** is a loop. It has a list of modules to visit, a set of visited modules (the export star set) and
the map. The order of the visits has no meaning, since the result is sorted and `Several` does not depend on it. So a
plain list of ids is enough; B §4.6 planned cursors.
1. Visit `root` first: each key of `exports` of its record goes into the map as `One(root)`.
2. Take a module from the list. For each entry of its `stars`, get the imported module. If it was not visited, mark it
   and put it on the list.
3. At a visit of another module *m*: for each key of its `exports`, skip `default` (8.d.i). If the map has no such name,
   put `One(m)`. If it has `One(root)`, leave it: an own name of the root wins. Otherwise make it `Several`.

**`get_module_namespace`**: return `record.namespace` if it is there (step 2). Otherwise it makes that namespace and,
with it, each one that it leads to, in three steps:
1. *Names.* A list of modules starts with `module`. For each module *r* of the list, take `exported_names(r)` and the
   targets of its names: `One(m)` → `resolve_export(m, name)`; `Several` → `resolve_export(r, name)`. The start is *r*
   (3.c.i), not the module of the call: that one need not export the name. A `Binding` or a `Namespace` becomes a
   target. `Null` and `Ambiguous` are left out (3.c.ii). Then sort (step 6 of §10.4.6.12). The module of a target
   `Namespace` goes on the list if its record has no namespace and it was not on the list before.
2. *Objects.* For each module of the list, allocate the object, push it on a stack scope, define the tag.
3. *Records.* Store each id in its record. Nothing is allocated and nothing fails here.

So a namespace that a program can have has all its inner ones. A failure in step 1 stores nothing.

**Why `One(m)` may ask *m*.** ResolveExport of the root goes through stars until a module says the name itself, and goes
no further in that module (steps 5 and 6 come before 9). If *m* is the only one, all other modules on the way add
nothing. So the pairs that (root, name) reaches beyond stars are those that (*m*, name) reaches, and by B §4.6 the
answer is given by that set.

**Cost.** Let *E* be the number of the `exports` entries of all modules that the stars reach, and *S* the number of
stars. The walk is *E* + *S*. A name that one module says costs one call that starts at that module: one visit for a
local export, and the length of its chain of `export { x } from` otherwise. A name that several modules say costs a walk
over the modules between them and the root. M2a's plan decides how limits are treated; a test counts the visits (N3).

**Order.** `sort_unstable_by` on `strings.get(a).cmp(strings.get(b))`: slices of `u16`, which is code unit order. The
names are distinct. No array index goes first: `"10"` is before `"2"`, both before `"a"`.

**Errors.** `resolve_export` and `imported_module` fail only with the internal error for a graph that is not loaded,
which the callers' status excludes. It is passed on, and nothing is stored. The names were
interned at the parse. The string `"Module"` is an entry of `WellKnownStrings`, interned when the VM is made. So a full
string pool does not reach the namespace.

**Collections.** In step 1 core holds ids of modules and strings only. In step 2 the objects are on `vm.stack`, and from
step 3 on the records mark them. The bytes of the lists are added to `gc_bytes_since_last`.

**A namespace inside a namespace.** §10.4.6.8 step 9 calls GetModuleNamespace at the read. Here the object is there
already, and the read gives the id in the record. No program can tell: no page code runs in GetModuleNamespace, a
module has one namespace, and names and targets depend on the loaded graph only (N2 × N5). What differs is when memory
is asked for: an engine limit is met at Link or at `import()`, not at a read. That is VM-defined.

### §4.5 The eleven internal methods (M1c-2)
*Export* means that `targets` has the name. The third column is a slot without a value, or a target without an
environment.

| Method | Export with a value | Export without a value | Any other string | Symbol |
|---|---|---|---|---|
| [[GetPrototypeOf]] | null | | | |
| [[SetPrototypeOf]] | null: true. An object: false, so `Object.setPrototypeOf` throws a TypeError | | | |
| [[IsExtensible]] | false | | | |
| [[PreventExtensions]] | true; nothing changes | | | |
| [[GetOwnProperty]] | { value, W: true, E: true, C: false } | ReferenceError (step 4) | undefined | the tag: { "Module", false, false, false } |
| [[DefineOwnProperty]] | §10.4.6.6 steps 4–9 | ReferenceError (step 2), whatever the descriptor is | false (3) | ordinary: the tag accepts the same value; a new symbol is refused, as the object is not extensible |
| [[HasProperty]] | true | true | false; the prototype is null | ordinary |
| [[Get]] | the value, or a namespace | ReferenceError (11, 12) | undefined (3) | ordinary |
| [[Set]] | false | false | false | false |
| [[Delete]] | false (3) | false | true (4) | the tag: false. Another: true |
| [[OwnPropertyKeys]] | in the list | in the list | | after the names |

False from [[Set]] and [[Delete]] is a TypeError in strict code (§6.2.5.6 step 3.e, §13.5.1.2 step 4.f), so always in a
module. Core throws at each path, whatever the code that asks. The silent form for non-strict code that has a namespace
from `import()` is LegacySemantics': `#11-vm-legacy-sloppy-refused-write` (rows 7 and 16 of
`docs/plans/2026-12-vm-legacy-semantics.md`). M1c adds no question about strictness to core.

**The seam's arm.** All functions start with `export(name) -> Option<NamespaceTarget>`, the binary search. [[Get]] is
written once, as `export_value(target) -> Result<JsValue, VmError>` (NEW). `get` and `get_element` find the
target, each from its own form of the key, and call it; `own_property` calls `get`.
- `get`: Symbol → `None`, and the storage answers. No export → `None`; the storage has no string, and the walk ends at
  the null prototype. `Binding { module, slot }` → `get_module_var(module, slot)`. It has the error for a slot without
  a value. For a target without an environment it answers `broken(NO_ENVIRONMENT)` today, which is right for the
  running module only. So its first part becomes `module_binding(module, slot) -> Result<JsValue, VmError>` (NEW),
  which gives a ReferenceError for both, and the arm for `Indirect` of `get_module_var` calls it too. `module` there
  is the module that exports, so the message names the exporter's binding. `Namespace(m)` → the id in the record of
  `m`. §4.4 has put it there; a record without one is the internal error.
- `get_element`: a String is looked up. A finite Number is written with `write_number_es` and looked up with
  `strings.lookup`; no string is made. `NaN` and the infinities go through `to_property_key`. A Symbol → `None`. No
  other type comes here, since `element_key` has converted it. The function must answer for **every** string that is an
  export: the path after it does not ask the receiver again for an index name (`lookup_for_get` skips it).
- `own_property`: the value from `get`, and `Property { configurable: false, ..Property::data(value) }`. A
  `Property::data` has W, E and C true. `OwnKey::Dense` does not occur: `keys` gives names.
- `keys`: `names` as `OwnKey::Named`, then the symbols of the storage. A name that looks like an index stays a name, so
  no later step sorts it.
- `define`: Symbol → `Ordinary`; the storage's own path checks it. Otherwise the steps in their order: `own_property`
  first, so a ReferenceError comes before a refusal. Step 8 is `same_value`; equal BigInts have one id in the pool.
- `delete`: Symbol → `None`. Otherwise `Some(!export)`.
- `set`: `Refused` for every key. `ordinary_set_with_throw` gives `read_only_error(key)`; with `THROW` false, which
  `vm/legacy/` uses for a plain write to a global name, it gives nothing. It stands where the call of `try_set_index` is
  now, before the own descriptor is read.
- `refuses_inherited_set`: true. `find_inherited_property` asks before it looks at the storage of the holder, and
  answers `InheritedProperty::WritableFalse`. This is right for a name that the namespace does not have, and for a
  symbol: [[Set]] of the child calls [[Set]] of the parent (§10.1.9.2 step 1.b), which is false for each key.
- `index_for_set`: `Some(false)`, for every index.
- `has`, `owns_name`: whether there is an export. Neither reads a slot.

**No function allocates on the collected heap when it succeeds** (N10). `get` copies a slot or an id. `get_element` may
write a Number into a buffer or intern a string, and the VM frees no string. `own_property` and `keys` give Rust values.
**A slot without a value** ends the question with a `VmError` that has a class and a text. An instruction passes it to
`throw_error`, which makes the `Error` object and leaves the instruction, so no operand is read after it. A native
passes it to its caller. Where one keeps it instead and settles a promise or a stream, it goes through
`reject_with_error`, `reject_capability`, `fail_reaction_owner` or the stream's own path, and these hold their target.
It is the way of an exception from any getter, and N41 and N47 take it with a collection at each allocation.

### §4.6 Integrity (M1c-2)
`vm/natives_object/integrity.rs` gets one branch in each of the four natives, for `has_virtual_names`: SetIntegrityLevel
and TestIntegrityLevel as they are written, over `OwnSnapshot::capture`, the `own_property` of `descriptor.rs` and
`define_property_or_throw`, which becomes `pub(super)`.
- `prevent_extensions` refuses a kind with virtual names only while the object is extensible. A namespace is not, so the
  answer is true. A host kind is extensible always, so nothing changes for it, and the four natives never come
  further than step 1 or 2 with one.
- With every slot filled: `seal` returns the object. `freeze` is a TypeError at the first name (step 5.b.ii.3, refused
  by §10.4.6.6 step 7). `isSealed` is true, `isFrozen` false.
- **With a slot that is not filled**: `seal` and `isSealed` come to every name, so both are a ReferenceError. `freeze`
  and `isFrozen` stop at the first name with a value: a TypeError, and false. They are a ReferenceError only if the
  first name in code unit order is the one without a value (§7.3.15 step 5.b, §7.3.16 step 5).
- A namespace without a name: `freeze` returns the object and `isFrozen` is true, as the tag is not writable already.

### §4.7 Link (M1c-2)
`initialize_module_environment` in `vm/module/environment.rs`:
- **Step 1.** An indirect export with `ImportName::Namespace` (`export * as n from`) resolves at once to its module
  (§16.2.1.7.2.2 step 6.a.iii). So the loop skips it. For a name, `expect_binding` accepts `Resolution::Namespace`
  too.
- **Step 7.b.** `ImportName::Namespace`: `get_module_namespace(imported)`, then `init_module_var(id, slot, object)`.
  The slot of an import is made as `Own` without a value and not mutable. So it is the immutable binding of 7.b.ii, a
  read needs no new code, and a write is a TypeError.
- **Step 7.c.** `Resolution::Binding` → `ModuleSlot::Indirect`, as now. `Resolution::Namespace(m)` → the same as 7.b
  with `m` (7.c.iv).
- `imported_name` and `namespace_refused` go. `expect_binding` returns the `NamespaceTarget` of §4.3.

`import * as n from "a"; export { n }` is an indirect entry with `ImportName::Namespace`: `compiler/module.rs` does the
rewriting of ParseModule step 10.a.ii. So the export of `n` is a namespace target of module `a`, not a slot.

**What a namespace shows before its module ran.** Link goes from the dependencies up, but a circle has modules without
an environment when a namespace is made. The list does not need the environment. A read before the body ran gives a
function of a declaration and `undefined` for a `var`, and a ReferenceError for `let`, `const`, `class` and `default`
of an expression.

**A circle**: `a` has `import * as b from "b"; export * as self from "a"`, `b` has `import * as a from "a"`. Link makes
the two objects, each once. `a.self` is the object in the record of `a`.

**Link that fails** leaves namespaces in records that go back to `Unlinked`. No program has such an object, as no body
of that graph has run. A second Link finds it. The status that step 1 of GetModuleNamespace asserts is not checked in
the code: the list does not depend on it (N2).

### §4.8 `import.meta` (M1c-3)
```rust
pub trait ModuleLoader {
    /// ECMA-262 §13.3.12.1.1 HostGetImportMetaProperties.  Asked once for a module, at the first evaluation of
    /// `import.meta` in it.
    fn import_meta_properties(&self, module: ModuleId) -> Vec<ImportMetaProperty> { Vec::new() }
}
pub struct ImportMetaProperty { pub key: String, pub value: ImportMetaValue }
#[non_exhaustive]
pub enum ImportMetaValue {
    String(String),
    /// A value that the loader keeps as a root until the call of the VM that asked has ended.
    Value(JsValue),
}
```
`Value` has a reader in the tests: `resolve` of M2a is a function, and the test of the roots needs an object (I5).

`compiler/expr.rs` emits `Op::ImportMeta` for `MetaPropertyKind::ImportMeta`; `ExprKind::Super` keeps its stub. The
arm in `vm/dispatch.rs` calls `op_import_meta` (NEW, `vm/module/import_meta.rs`, NEW), which is not inlined, as the
bodies of the ops on a slot. It does §13.3.12.1:
1. `running_module()` (step 1). The parser allows the expression in module code only, so a frame without a module is the
   internal error. A function, an arrow, a generator and a class of the module have frames with it.
2. If the record has `import_meta`, push it (5, 6).
3. Clone the `Rc` of the loader and call `import_meta_properties` (4.b). No reference into the VM is alive. Without a
   loader the list is empty.
4. Intern each key and each `String` value. A full pool is the `ResourceLimit` of `intern_names` in `vm/module/mod.rs`;
   its check of one name becomes a function that both use. Then allocate an ordinary object with the prototype `None`
   (4.a), push it. For each entry `create_data_property` with the interned key (4.c). It cannot be refused: the object
   is ordinary and extensible.
5. Store the id in the record (4.e); the object on the stack is the result.

The host call comes before the allocation, the other way round than 4.a and 4.b. Nobody can see the object between
them, and so it needs no root over the call. An error in step 4, a full string pool, leaves the record without an
object; the next evaluation asks again. **HostFinalizeImportMeta has no method**: its default does nothing, and HTML
§8.1.6.7 defines none.

### §4.9 Roots and lifetimes
| Edge | Where | PR |
|---|---|---|
| record → `namespace`, `import_meta` | `trace_record` (`vm/gc/modules.rs`) | 2, 3 |
| namespace → its module | the arm in `vm/gc/trace.rs`: `modules.mark(namespace.module)` | 2 |
| namespace → targets | none. A target is a module that the loaded modules of its own module lead to | 2 |
| import slot with a namespace | the slot's value, as any value | 2 |

The reverse edge is needed: `const n = ns` in a script's variable can be all that is left of a graph. The marker
follows it in the same loop as any other object, so a circle between record and namespace ends at the mark bit.

**Where a collection can start**, and what holds everything then:

| Point | Held by | Test |
|---|---|---|
| Link allocates namespaces and their tags | `walk`; the new objects on `vm.stack` until the records have them | N43 |
| a question to a namespace | nothing starts one (N10) | N44 |
| `import.meta` allocates the object, a string, a property slot | the frame's module; the object on `vm.stack`; `Value` by the loader | I5 |
| after the last use | nothing: record, namespace and `import.meta` go together | N45, I6 |

No page code runs in GetModuleNamespace, in Link's step 7, or in `op_import_meta`. The one host call is step 3 of §4.8.

## §5. Speed
A read of a property asks `has_virtual_names` once more, for one more kind in its `match`. In a build without `engine`
the predicate was constant and is not any more. Measured in a release build, base against head of each PR, by
instructions, with the version of the toolchain in the report. The loops are the body of a classic script unless the
table says otherwise, in a build with all features and in one without `engine`:

| Loop | Limit |
|---|---|
| own data property, cached; the same inherited; the same not cached (a dictionary) | 1.02 |
| a method call; a write of an own property; a read of a global function | 1.02 |
| global names: a cached read and write of a `var`; `x = v` for an accessor of the global object, which no cache holds, so each write resolves the name; `typeof` of a name that nothing binds | 1.02 |
| `a[i]` read and write of an array; `Object.keys` and spread of a plain object with ten names; `for-in` | 1.02 |
| `coll.length`, `coll[0]`, a named read of an HTMLCollection | 1.02 |
| a read of an ordinary name on an object whose prototype is a TypedArray | 1.05: the walk asks the TypedArray whether the name is numeric (ECMA-262 §10.4.5.5) |
| an empty loop in module code (M1c-3: `vm/dispatch.rs` has one more call in an arm) | 1.02 |
| `ns.x` in a loop, against an imported `x`; module code | no limit; the number is in the report |

If a limit fails, one step is allowed without a new plan: `has_virtual_names` gets its answer from a discriminant
range or a bit of the object. If that is not enough, the PR stops and reports the numbers.

`ns.x` has no cache. One is possible, since a target never changes, but it needs a new form of inline cache, and no
measured program asks for it.

## §6. Tests
**M1c-1**: `vm/tests/tests_virtual_own.rs` (NEW), written before the change and green on both sides.

| # | Asserts |
|---|---|
| S1 | one table with a row for each of the kinds in `legacy_own::supports`, fifteen with `Storage`: read by `.`, `[]`, Number; `in`; `keys`; `getOwnPropertyDescriptor`; `delete`; `defineProperty`; a write of an index and of a name; each also with the object as a prototype. The values are those of Web IDL §3.9.1 to §3.9.6. |
| S2 | the same questions to a cross-origin window, each for an allowed name and for another: `getOwnPropertyDescriptor`, `hasOwn`, `hasOwnProperty`, `propertyIsEnumerable` throw the SecurityError for another name; `getOwnPropertyNames`, `getOwnPropertySymbols`, `Object.keys`, spread and `for-in` list the allowed names by their attributes and do not throw; a collection with the window as its prototype shows a named item whose name is not allowed, with the same result for a name that every window has (`document`) and for one that no window has, and hides one whose name is allowed |
| S3 | on an HTMLCollection: a class field (`define_own_property_or_throw`) and the JSON reviver (`create_data_property`), each for an index and for a name |

**M1c-2**: `vm/module/tests_namespace.rs` (NEW). N37, N40 and N46 need `engine` and stand in a module with
that `cfg`. Values are from the sections named.

| # | Program | Expected | Spec |
|---|---|---|---|
| N1 | names `b`, `a`, `"10"`, `"2"`, `"é"`, a surrogate pair, `"\uFFFF"`: `Object.getOwnPropertyNames(ns)` | `"10"`, `"2"`, `a`, `b`, `é`, the pair, `\uFFFF` | §10.4.6.12 step 6 |
| N2 | own, `export { x } from`, a star, a star of a star, a circle of stars, a star at oneself | each name once | §16.2.1.7.2.1 |
| N3 | a chain of 10,000 stars, one name each; count of `export_visits` | 10,000 names; at most 20,000 visits | — |
| N4 | two stars give `x` from two bindings; the same with one binding; own `x` beside a star's `x` | left out; there once; the own one | §16.2.1.13 step 3.c.ii |
| N5 | a star at a module with `default`; own `default`; `export { default } from` | not there; there; there | §16.2.1.7.2.1 step 8.d.i |
| N6 | root `a`: `import 'b'; export * from 'm'; export let y = 1`. `b`: `import * as n from 'a'`. `m`: `export { x } from 'm2'`. `m2`: `export * from 'a'`. `b` is initialised before `m` | Link: SyntaxError at `m`. The namespace that `b` has got is `["y"]`: `x` is null | §16.2.1.7.2.2 step 3.a, §16.2.1.13 step 3.c.ii |
| N7 | the four sources of K9 in `tests_link.rs`: `import * as`, `export * as`, an import and an indirect export that resolve to a namespace | link; the binding is the object of `a` | §16.2.1.7.3.1 steps 1, 7.b, 7.c.iv |
| N8 | `import * as n from 'a'` in two modules, `export { n }` read by a third, `ns2.n` | one object, `===` | §16.2.1.13 step 2 |
| N9 | the circle of §4.7; a module that imports its own namespace; `ns.self === ns` | link; identity | §10.4.6.8 step 9 |
| N10 | `ns.x`, `ns.f()`, `ns.nope`, `ns[Symbol.toStringTag]`, `Object.prototype.toString.call(ns)`, `typeof ns` | value; `this` is `ns`; undefined; `"Module"`; `"[object Module]"`; `"object"` | §10.4.6.8, §20.1.3.6 |
| N11 | `x as "0"`, `"1.5"`, `"NaN"`, `"-1"`, `"true"`, `"a b"`, `"__proto__"`: `ns[0]`, `ns["0"]`, `ns[0n]`, `ns[1.5]`, `ns[NaN]`, `ns[-1]`, `ns[true]`, `ns[{ toString }]` that gives `"0"`, a pattern `{ "0": y }`; `ns[7]` | the value, `toString` runs once; undefined, and the string pool has not grown | §10.4.6.8 |
| N12 | an exporter changes `x` through a function: `ns.x` before and after | the new value | §10.4.6.8 step 12 |
| N13 | `Object.create(ns).x`, `Object.create(ns)[0]`; an array with the prototype `ns`, a hole at 0 | the exports | §10.1.8.1 |
| N14 | `in` for an export, a missing name, the tag, another symbol, `0` with an export `"0"`; the same on `Object.create(ns)` | true, false, true, false, true | §10.4.6.7 |
| N15 | N14 for an export without a value | true, no error | §10.4.6.7 step 3 |
| N16 | `Object.keys`, `entries`, `for-in`, `{ ...ns }`, `Object.assign({}, ns)`, `JSON.stringify` | the names in the order of N1 where they are read from `ns`; the values. A copy is an ordinary object, so its own list has the array indices first: `"2"`, `"10"`. `JSON.stringify(ns)` reads `ns` itself and has its order | §7.3.23, §7.3.25, §10.1.11.1 |
| N17 | each of N16 when the second of three has no value. Not `for-in`: it gives the first name, then throws | ReferenceError | §10.4.6.5 step 4 |
| N18 | `for-in` on `Object.create(ns)` | the names in the order of the list. The order, and that N17's error comes at the name and not at the start, are VM-defined: §14.7.5.9 leaves both open when a namespace is in the chain | §14.7.5.9 |
| N19 | `getOwnPropertyNames`, `getOwnPropertySymbols` without a value | the names; the tag; no error | §10.4.6.11 |
| N20 | `ns.x = 1`, the same value, `ns.nope = 1`, `ns[0] = 1`, `ns[sym] = 1`, `ns.x++`, `[ns.x] = [1]`, `ns.x = 1` without a value; a setter on `Object.prototype` | TypeError each; no setter runs | §10.4.6.9 |
| N21 | `o = Object.create(ns)`: `o.x = 1`, `o.nope = 1`, `o[sym] = 1`; `Object.defineProperty(o, "x", …)` | TypeError; the last succeeds | §10.1.9.2 step 1.b |
| N22 | `arr[5] = 1`, `arr["5"] = 1` for an array below `ns`; `o[5] = 1` | TypeError; the array has not changed | the same |
| N23 | `getOwnPropertyDescriptor` of an export, the tag, a missing name; `getOwnPropertyDescriptors` | { value, W, E, ¬C }; { ¬W, ¬E, ¬C }; undefined | §10.4.6.5, §28.3.1 |
| N24 | `hasOwnProperty`, `propertyIsEnumerable`, and both without a value | true, true; ReferenceError | §7.3.12 |
| N25 | spread and `Object.assign` with a namespace among the values | the same object as `ns.n` | §7.3.25 |
| N26 | `{ a, ...rest } = ns` with `a` without a value; with `b` without a value | ReferenceError at `a`; ReferenceError at `rest` | §7.3.25 |
| N27 | `import("x", ns)` with `export { w as with }`; `import("x", { with: ns })` with string values; the same with a name without a value; a Web IDL record from `ns` | `with` is read from `ns`; the names are the attributes; the promise is rejected with the ReferenceError; the record has the names | §13.3.10.2 steps 11.b, 11.d.ii, 11.d.iii |
| N28 | `delete ns.x`, `ns.nope`, `ns[0]`, `ns[Symbol.toStringTag]`, `ns[sym]`; without a value | TypeError, true, by export, TypeError, true; TypeError | §10.4.6.10 |
| N29 | `defineProperty(ns, "x", d)` for { }, the same value, another, NaN for NaN, `0` for `-0`, W false, E false, C true, C false, a getter, all four right; a missing name; the tag with its value and another; a new symbol | accepted: { }, same, NaN, C false, all right, tag same; all others TypeError | §10.4.6.6 |
| N30 | N29 { } and { C: true } without a value; a missing name | ReferenceError twice; TypeError | §10.4.6.6 step 2 |
| N31 | `getPrototypeOf`, `setPrototypeOf(ns, null)`, `(ns, {})`, `isExtensible`, `preventExtensions`; a class field on a returned `ns`; `Array.from.call(function () { return ns }, [1])` | null; ns; TypeError; false; ns; TypeError twice | §10.4.6.1 to §10.4.6.4 |
| N32 | the four integrity natives, every slot filled | ns; TypeError; true; false | §7.3.15, §7.3.16 |
| N33 | names `a` with, `b` without a value | `seal`, `isSealed`: ReferenceError. `freeze`: TypeError. `isFrozen`: false | §4.6 |
| N34 | names `a` without, `b` with a value | ReferenceError from each | the same |
| N35 | a module without an export | ns, ns, true, true | the same |
| N36 | `Object.setPrototypeOf(globalThis, ns)`: `x`, `typeof x`, `typeof x` without a value, `x = 1`, `x` in a loop with a change between | value; type; ReferenceError; TypeError; the new value | §9.1.1.2.1, .5, .6 |
| N46 | `Object.setPrototypeOf(globalThis, coll)`, an HTMLCollection with a named item `x`: `x`, `typeof x`; the item leaves the document, `x`; it comes back, `x = 1`, `x`, `coll.x` | the element; `"object"`; ReferenceError; 1, an own property of the global object; the element | Web IDL §3.9.1, §3.9.2 step 2 |
| N37 | an HTMLCollection with a named item `x`, its prototype set to `ns` with the export `x`: `coll.x`, `"x" in coll`; the same without a value | the export wins, true; ReferenceError, true | Web IDL §3.9.7 step 5 |
| N38 | one site `o => o.x` gets a plain object 100 times, then `ns`, then a plain object below `ns`; the same for a write; then the value changes. A test counter in the part of `ic_get_prop` after the question `has_virtual_names` | the right values; the counter does not move for `ns` | — |
| N39 | a private field added to a returned `ns` | succeeds; `#p in ns` | §7.3.27 |
| N40 | `structuredClone(ns)`; `{ ns }` | DataCloneError | HTML §2.7.4 step 23 |
| N41 | `Promise.resolve(ns)` with an export `then`: a function; without a value | the function is called; the promise is rejected with the ReferenceError | §27.5.1.3 step 2.f, 2.g |
| N42 | root `a`: `import 'b'; export let y = 1; export { q } from 'c'`, and `c` has no `q`. `b`: `import * as n from 'a'`. Link fails at step 1 for `a`, so `a` has no environment; the test takes the object from the slot of `b` and reads `y` | ReferenceError | §10.4.6.8 step 11 |
| N43 | Link of N7 to N9 with a collection at each allocation, by `arm_gc_at_alloc`. Then `import * as o from 'a'` alone, where `a` has `export * as n from 'b'` and nothing else has asked for a namespace, with one collection right before the second object is allocated | the same results; every record that a target `Namespace` names has a namespace; `o` and `o.n` are the two objects of the records and their values read | §4.4, §4.9 |
| N44 | each function of the seam, asked for each kind of key and target; the first is the first read of a namespace inside a namespace. The count of allocated objects before and after | the count is the same | §4.5 |
| N45 | release every module, drop `ns`, collect; the same with `ns` kept | records gone; kept, and `ns.x` reads | §4.9 |
| N47 | a collection at each allocation. `b` exports nothing, `a` has `export * as prototype from "b"`, `f` is an arrow with the prototype `a`'s namespace: `({}) instanceof f`. `c` exports a function `toString` that gives `"1"`, `d` has `export * as n from "c"`: `Object.create(ns).n++` with the namespace of `d`. `ns` is held by the expression only. The same reads of an export without a value, in a `try` | false; `toString` runs once, then a TypeError; ReferenceError | §7.3.21, §13.4.2.1 |
| N48 | a chain of 10,000 modules, each with `export * as n from` the next | Link ends; the object at each place is that of the record; no recursion | §4.4 |
| N49 | only `a` is imported: `export * as n from 'b'`. `b`: `export * from 'c'; export * from 'd'`. `c` and `d`: `export { x } from 'e'` | `Object.keys(ns.n)` is `["x"]`, and `ns.n.x` reads | §16.2.1.13 step 3.c.i |

"Without a value" is a function called from a module of a circle before the `let` ran, or a module that imports itself.

**M1c-3**: `vm/module/tests_import_meta.rs` (NEW).

| # | Program | Expected |
|---|---|---|
| I1 | `import.meta === import.meta`; in a function, an arrow, a generator after `yield`, a class field, called from another module | one object, that of the module of the code |
| I2 | two modules; a module evaluated by two importers | two objects; one |
| I3 | the prototype; extensible; the descriptor of a property | null; true; W, E, C all true (§7.3.5) |
| I4 | the loader names two properties; a property is changed and read by a second evaluation; the count of the calls | the values in that order; the change stays; one call for a module |
| I5 | a collection at each allocation, with an object as `ImportMetaValue::Value`. Then a property is changed, nothing but the record keeps the object, a collection, a second read | the values are right; the change is still there, and the loader is not asked again |
| I6 | `import.meta` is the only thing kept, then the record; collect | the object lives without its record; the record without a holder goes |
| I7 | no loader; a loader without the method | an empty object |
| I8 | a module that has `import.meta` in a function that is not called | the loader is not asked |
| I9 | a full string pool, and a loader that names a new key; a known key with a new string value | the `ResourceLimit` error each time; the record has no object, and a read with room makes it |

**Existing tests that change.** `a_namespace_is_refused` (K9, `vm/module/tests_link.rs`) goes; its sources are N7.
`TestLoader` in `vm/module/tests_support.rs` gets a table for `import_meta_properties` (M1c-3). No other test names
either refusal: the search `module namespace` in the crate finds K9, `namespace_refused` and the doc of `link_module`.

**Mutations.** Each on the final head, one at a time; the test must be red.

| Mutation | Red |
|---|---|
| `has` reads the value | N15, N36 |
| `names` in the order of the ids; index names first | N1 |
| `Several` treated as `One` of the last | N4 |
| `default` taken from a star | N5 |
| each name resolved from the root | N3 |
| no visited set | N2 (the loop does not end) |
| `refuses_inherited_set` false for a name that is no export; false for a symbol | N21 |
| `index_for_set` gives `None`; gives `Some(true)` | N22 |
| `define` looks at the fields before the value | N30 |
| `configurable: true` in the descriptor | N23, N32 |
| the Number key is not looked up; is interned | N11 |
| the arm for `has_virtual_names` in `ic_get_prop` removed | N38 |
| `freeze` over the storage | N32 |
| `module_binding` without an environment gives the internal error | N42 |
| the inner namespaces are not made with the outer one | N43, N44 |
| the names of an inner module are resolved from the outer one | N49 |
| the new objects are not on `vm.stack` | N43 |
| `trace_record` without `namespace`; the trace arm without `mark` | N43; N45 |
| the record does not store the namespace | N8 |
| `locate_in_object_record` over the storage only | N36, N46 |
| `owns_name` without the arm | N37 |
| M1c-1: `owns_name` of a window passes the error on; `own_property` of a window drops it | S2 |
| the loader is asked at every evaluation; the prototype is `Object.prototype` | I4; I3 |
| `trace_record` without `import_meta` | I5 |
| `op_import_meta` uses the module of the last body, not that of the frame | I1 |
| M1c-1: in each function of the seam the host arm removed | S1 to S3 |

## §7. Files and lines
| M1c-1 | Lines |
|---|---|
| `vm/property_lookup.rs` (NEW): moved from `vm/coerce.rs`, no other change | 155 moved |
| `vm/virtual_own.rs` (NEW) | 145 |
| `vm/ops_property.rs`, `array_index.rs`, `ops_element.rs`, `exotic_define.rs`, `host/named_property_exotic.rs`, `host/legacy_own.rs`, `natives_object/descriptor.rs` | −45 net, 65 new |
| `vm/mod.rs`; the paths of the moved names | 2; 20 changed |
| **Sum without tests** | **150 net**, and the move |
| Tests | 300 |

| M1c-2 | Lines |
|---|---|
| `vm/module/namespace.rs` (NEW): names 70, the objects 80, the internal methods 110 | 260 |
| `vm/virtual_own.rs` | 60 |
| `vm/module/environment.rs`, `mod.rs`, `api.rs` | 40, 6, 2 |
| `vm/ops_property.rs` (`locate_present`), `property_lookup.rs` (`PropertyPlace`), `array_index.rs`, `exotic_define.rs` | 45, 18, 8, 4 |
| `vm/global_env.rs`, `dispatch_ic.rs`, `legacy/global_store.rs`, `dispatch_objects.rs` | 30, 10, 3, 3 |
| `vm/natives_object/integrity.rs`, `descriptor.rs` | 55, 1 |
| `vm/object_kind.rs`, `gc/trace.rs`, `gc/modules.rs`, `host/serialized_value/classify.rs`, `well_known.rs` | 8, 4, 4, 2, 1 |
| documents | 50 |
| **Sum without tests** | **613** |
| Tests | 1,000 |

| M1c-3 | Lines |
|---|---|
| `vm/module/import_meta.rs` (NEW), `loader.rs`, `mod.rs`, `gc/modules.rs` | 55, 30, 8, 3 |
| `compiler/expr.rs`, `vm/dispatch.rs`, documents | 6, 2, 10 |
| **Sum without tests** | **114** |
| Tests | 230 |

Together 877 without the move; U estimated 600 at first. The difference is the seam, the global object, integrity and
the three answers of §4.2 that U's table lacks. A PR that grows past its sum by a fifth stops and is reported.

**Files near or over 1,000 lines**

| File | Lines | Decision |
|---|---|---|
| `vm/coerce.rs` | 1,019 | **split first**: the part "Property lookup helper" to the end of the file goes to `vm/property_lookup.rs`: `PropertyResult`, `FoundProperty`, `PROTO_CHAIN_LIMIT`, `locate_property`, `InheritedProperty`, `find_inherited_property`. The seam is real: the rest converts values and compares them, this part walks prototypes. It is the first commit of M1c-1, which has no feature in it |
| `vm/object_kind.rs` | 1,667 | no split: one enum, a flat list of kinds; a new variant is one entry of it |
| `vm/dispatch.rs` | 1,055 | no split: a flat case table (U §8). One arm changes its body |
| `vm/mod.rs` | 2,771 | no split: two `mod` lines; `#11-vm-inner-substruct-decomposition` owns it |
| `vm/gc/collect.rs`, `vm/well_known.rs`, `vm/globals.rs` | 1,620, 1,608, 1,006 | one entry in the table of `well_known.rs`: `"Module"`. The others are not touched |
| `vm/gc/trace.rs` | 961 | one arm; stays below |

**Commits.** M1c-1: (1) the move, (2) the tests S1 to S3, (3) the seam. M1c-2: (1) the kind, the names, the seam's arms
and the integrity natives, (2) Link and the tests, (3) the global object with N36 and N46, (4) documents. M1c-3: one.
The PRs are squashed, and clippy is required for the head.

## §8. Documents and slots due
**M1c-2**
- `docs/architecture/script.md`: the paragraph on modules ends "Module namespaces and a top-level `await` are refused".
  The namespace leaves that sentence. One new sentence: an object whose names are not in its storage is asked through
  `vm/virtual_own.rs`.
- Comments: `link_module` in `vm/module/api.rs`, `has_virtual_names`, the header of `vm/module/exports.rs`,
  `ic_get_global` ("has no virtual names" is about own names).

**M1c-3**
- Comments: `Op::ImportMeta`; the arm `ExprKind::Super` in `compiler/expr.rs`; the header of `vm/module/loader.rs`.
- `docs/plans/2026-07-vm-p4-slice-plan.md`: Slice D names `Op::ImportMeta` and the slot below. Its precondition is
  met. Then the VM P4 family checker (`CLAUDE.md`, Workflow), exit 0.

**Slots, as proposals**

| Slot | Proposal |
|---|---|
| `#11-vm-module-opcode-connects` | closes with M1c-3: both ops have an emitter and a body, and the conditions of the slot are I1 to I3. Slice D is free of it |
| `#11-vm-test262-runner` | append: `language/module-code/namespace` can run after M1c-2, `language/expressions/import.meta` after M1c-3 |
| `#11-vm-proxy-reflect` | append: `Proxy` adds arms to `vm/virtual_own.rs` (§4.1). `Reflect.set` brings a receiver that is not the target, so `write_data_to_receiver` must ask [[GetOwnProperty]] of the receiver (§10.1.9.2 step 2.c) |
| `#11-step9-class-extras` | append: the same for a write to a `super` property |
| `#11-vm-prototype-walk-limit` | append: `locate_present` is one more walk of its list |

## §9. Not checked
- Nothing was compiled, run or measured. The line counts are estimates.
- That the census finds every path rests on the names in its two searches. A path that reads a property through a
  helper without one of them is not found. The kinds of `legacy_own` have the same exposure today.
- `vm/natives_console.rs` was searched for the storage and for the lookup functions, with no hit in either. How it
  prints a namespace was not read; it cannot read an export without one of the paths above.
- Whether a build without `engine` is compiled anywhere: `ci.yml` and `mise.toml` have no command for this crate alone.
  M1c-2 takes the feature off the seam, so its author builds the crate once without features.
- The area names of test262 follow U; the suite is not in the tree.
- Whether the predicate stays a jump table or becomes a range test is for the compiler; §5 measures it.
- `IncModuleVar` and `DecModuleVar` (planned in M1b-2) are not in the code that was read. They write to the running
  module's own slots, and `ns.x++` is no write to a slot, so nothing here depends on them.
