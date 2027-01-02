# VM ES modules, PRs M1b-1 and M1b-2 — module records: load, link, evaluate

Written 2026-12-31. Umbrella: `docs/plans/2026-12-vm-es-modules.md` (called U; its decisions are not argued again). The
code was read at 1a5d75437, which has M1a (`docs/plans/2026-12-vm-es-modules-m1a-source.md`). File names are relative to
`crates/script/elidex-js/src` unless they start with `docs/`, `crates/`, `scripts/` or `.claude/`. No cargo command was
run. What was not checked is in §9.

**Goal.** A `CompiledModule` becomes a module record. A graph of records loads through a trait that the host implements,
links, and evaluates once. Imports are live bindings. Nothing on a page reaches this yet: M2a brings the host.

## §1. Scope
**Two PRs**, in this order. M1b is the name for both. A pure move of code out of `vm/gc/trace.rs` goes between them (§7).

| | M1b-1: records and loading | M1b-2: environment, link, evaluation |
|---|---|---|
| In | the record with its status and its requests; `parse_module`; `ModuleLoader`, tokens, the table of loads; the loading walk; which records the collector keeps | the environment and the three ops; the row in the script table; the frame's module; ResolveExport; Link; Evaluate; the kept error; the two refusals; what a record, a frame and a function mark |
| Axes | loader answers × roots. The status has two values here, `New` and `Unlinked` | cycles (status) × bindings × roots. No host code runs |
| Right alone because | a graph loads, fails to load, is dropped and is collected, and each of these is tested. No module code can run, as after M1a | link and evaluation are one path from `Unlinked` to `Evaluated`; each op and each status is reached by a test |
| Lines without tests | 660 | 950 |

U gives M1b four axes: status, bindings, roots and loader answers. Four in one PR is what the rule on edge-dense work
in `CLAUDE.md` forbids. The cut is where the host stops taking part: a load that has ended is never resumed. A late
answer of a failed load is noted in its referrer (§4.3) and does nothing else. So no pair of M1b-2 has the loader in
it, and no pair of M1b-1 has a binding. U §5 names another cut, evaluation apart from linking. It is not taken: the ops
would land in a PR in which no module body runs, and a test could reach them only by calling a function that it takes
out of a slot.

M1b-1 has no form that M1b-2 replaces. `parse_module` keeps in the record the fields that loading reads. M1b-2 adds the
fields that it reads itself, and the registration of the code. The status gets four more values, the collector's walk
over records more edges.

**Outside, with the receiver.**
- The namespace object, `import.meta`, and with them GetExportedNames and `ModuleLoader::import_meta_properties` (NEW):
  M1c. In §16.2 only GetModuleNamespace step 3.a calls GetExportedNames, and M1b refuses a namespace, so the function
  has no caller here. Its form is fixed in §4.6. The refusal lasts until M1c. M1c lands before M2a, and a
  page reaches modules from M3 on: no page meets the refusal.
- `ModuleLoader::supported_import_attributes` (NEW): M6a. A `ModuleRequest` has no attributes before it, so step 2.d.i
  of InnerModuleLoading cannot be taken.
- The base URL and the fetch options in the row of a script; the host hook; the map: M2a.
- `Referrer` as a script or a realm, and a promise capability as payload: M3.
- `evaluating-async` and everything that counts asynchronous dependencies: M4.

A method, a field or a variant comes with its first reader. This is the rule for each item of this list, and it is what
lets both PRs land without an `allow(dead_code)`.

## §2. Coupled invariants
- **R1 status.** A record has one status, and only `vm/module/graph.rs` (NEW) writes it. The data of a status is in its
  variant.
- **R2 once.** A body runs at most once. If it throws, the value is kept, and every later importer gets the same value.
- **R3 one hop.** An import slot names an own slot of the exporting record. It holds no value.
- **R4 not initialised.** A slot without a value refuses reads and writes, whoever asks. An import slot refuses every
  write, whatever the state of its target.
- **R5 one answer.** A token is used once. A load ends once, and after its end no answer moves it.
- **R6 no borrow over the host.** While the loader runs, core holds ids and its own stack of ids, and no reference into
  the VM.
- **R7 roots.** Every record that core or a function can still reach is marked. A record that nothing reaches loses its
  values.
- **R8 no recursion.** The depth of a graph is on a heap stack, never on the native one.
- **R9 running module.** The module of a frame is that of its function, and the active script is the row of that module.

M1b-1 has R1 (two values), R5, R6, R7 and R8. M1b-2 has all but R5 and R6.

| Pair | Where they meet | How it holds |
|---|---|---|
| R1 × R2 | a cycle meets a module that is `Evaluating` | InnerModuleEvaluation step 3 returns; the module is not started again |
| R1 × R5 | two loads share a module that is `New` | each load has its own visited set; both ask the host; the second answer finds the entry of the first (FinishLoadingImportedModule 1.a) |
| R1 × R7 | a walk is under way and a collection starts | the root of the walk is in `Modules::walk` (NEW), and it reaches every module of the graph through the loaded modules |
| R1 × R8 | a walk fails in the middle of a component | the stack of the component is a list beside the cursors; Link sets its members back to `Unlinked`, Evaluate sets them to `Evaluated` with the error |
| R2 × R7 | the error is an object | it is in the status of each record that failed, and a marked record marks it |
| R2 × R4 | a body threw before a `let` ran | that slot stays without a value for good; a function that reads it throws a ReferenceError |
| R2 × R9 | the script of a kept error | the value is kept with the `ThrowScript` of its first throw; a later importer changes neither |
| R3 × R4 | an importer reads before the exporter's body ran | the read goes to the target, finds no value, and throws; a write is refused at the import slot and never looks at the target |
| R3 × R7 | the exporter is reached only through an importer | the importer's record marks its loaded modules and the targets of its slots |
| R4 × R9 | a function of module A is called from module B | its frame has A, so it reads A's slots |
| R5 × R6 | the loader answers inside its own call | the answer is its return value. The loader has no access to the VM in M1b-1, and the access that M2a adds cannot reach `finish_loading_imported_module`, so an answer inside the call has one form |
| R5 × R7 | an answer comes after its load has ended | the token keeps its referrer alive and nothing else; step 1 notes the record, then the load is not found and nothing follows |
| R5 × R8 | the first of three requests is refused at once | the load is over, the cursors are dropped, and the loader is not asked for the others |
| R6 × R7 | core makes the error object of a refusal, so a collection can start | the row of the load is gone by then and nothing of the load is needed; its promise is on `vm.stack` |
| R7 × R8 | marking a chain of records | the marker has its own list and does not recurse |
| R7 × R9 | a function outlives everything else of its graph | the function's code names the module, so the function marks the record |
| R3 × R8 | a chain of re-exports | ResolveExport is a loop, and its answer is kept in the record (§4.6) |

The pairs that are not in the table do not meet: R1 × R3, R1 × R4, R1 × R6, R1 × R9 (the slots are made and read without
the status, and no host code runs in M1b-2); R2, R3, R4 and R9 with R5 and R6 (no bindings and no code in M1b-1); R2 ×
R3; R2 × R8; R3 × R9; R4 × R7 (a slot without a value has no edge); R4 × R8; R6 × R8 (the stack holds ids only); R8 ×
R9.

## §3. Spec coverage map
| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| ECMA-262 §16.2.1.7.1 | 1, 2, 12 | errors → one SyntaxError object; a resource limit stays one; the record | `parse_module` (M1b-1; the code M1b-2). 3–11 are M1a's | ✓ | yes |
| ECMA-262 §16.2.1.6.1.1 | 1–5 | with and without a load state | `load_requested_modules` (M1b-1) | ✓ | yes |
| ECMA-262 §16.2.1.6.1.1.1 | 1–6 | not new or visited; already loaded (2.d.ii); ask the host (2.d.iii); the load ended (2.d.iv); count reaches 0 (5) | `graph.rs` (M1b-1); 2.d.i M6a | ✗ (M6a) | yes |
| ECMA-262 §16.2.1.6.1.1.2 | 1–4 | not loading any more; normal; throw | `graph.rs` (M1b-1) | ✓ | yes |
| ECMA-262 §16.2.1.10 | the requirements | an answer at once or later; the same answer for the same pair | `ModuleLoader::load_imported_module` (M1b-1); other referrers M3 | ✗ (M3) | yes |
| ECMA-262 §16.2.1.11 | 1, 2, 4 | new; repeated; throw; the payload is a graph load | `finish_loading_imported_module` (M1b-1); step 3 M3 | ✗ (M3) | yes |
| ECMA-262 §16.2.1.9 | 1–4 | — | `ModuleRecord::loaded` (M1b-1) | ✓ | no |
| ECMA-262 §16.2.1.6.1.2 | 1–7 | normal; abrupt: the stack goes back to unlinked | `link_module` (M1b-2) | ✓ | yes |
| ECMA-262 §16.2.1.6.1.2.1 | 1–14 | not cyclic (1); linking or later (2); component popped (13); an error of a child or of step 10 | `graph.rs` (M1b-2); 1 M6a | ✗ (M6a) | yes |
| ECMA-262 §16.2.1.7.3.1 | 1–26 | null or ambiguous (1.c, 7.c.iii); a namespace (7.b, 7.c.iv): refused; var (21); let, class, const (24.a.i, ii); function (24.a.iii) | `initialize_module_environment` (M1b-2); the namespace M1c | ✗ (M1c) | yes |
| ECMA-262 §16.2.1.7.2.2 | 1–10 | circular (3.a); local (5); indirect (6.a.vi); namespace (6.a.iii); `default` (7); one star, two that agree, two that differ (9) | `resolve_export` (M1b-2) | ✓ | yes |
| ECMA-262 §9.1.2.6 | 1, 2, 4 | step 3: Slice R of the slice plan (`using`) | `ModuleEnvironment` (M1b-2) | ✗ (3) | no |
| ECMA-262 §9.1.1.5.1 | 3–5 | indirect; the target's environment is empty (3.c); no value; value | `Op::GetModuleVar` (M1b-2) | ✓ | yes |
| ECMA-262 §9.1.1.5.4 | 1 | `undefined` | `run_module_function` (M1b-2) | ✓ | yes |
| ECMA-262 §9.1.1.5.5 | 1–4 | — | `ModuleSlot::Indirect` (M1b-2) | ✓ | yes |
| ECMA-262 §9.1.1.1.5 | 3–5 | no value; mutable; immutable; an import | `Op::SetModuleVar` (M1b-2) | ✓ | yes |
| ECMA-262 §9.1.1.1.4 | 1–4 | — | `Op::InitModuleVar` (M1b-2) | ✓ | yes |
| ECMA-262 §16.2.1.6.1.3 | 1–11 | the first call; a cycle root (3.a); a failure without one (3.b); a promise exists (4); abrupt (9); normal (10) | `evaluate_module` (M1b-2) | ✓ | yes |
| ECMA-262 §16.2.1.6.1.3.1 | 1–17 | not cyclic (1); done; kept error (2.b); evaluating (3); top-level `await` (12): refused; run (13); component popped (16) | `graph.rs` (M1b-2); 1 M6a; 8, 11.c.v, 12, 16.b.vi M4 | ✗ (M4) | yes |
| ECMA-262 §16.2.1.7.3.2 | 1–3, 5 | normal; throw | `execute_module` (M1b-2); 4 M4; 3.f Slice R | ✗ (M4) | yes |
| ECMA-262 §9.4.1 | 2 | code of a module | `script_of_function` (M1b-2) | ✓ | yes |

**Breadth.** One specification, 21 rows: seven in M1b-1, fourteen in M1b-2.

**Split decision.** Two PRs, §1.

### §3.1 User-input touch audit
The input is the shape of the graph, the names, the module code, and the order of the loader's answers. *Depth*: every
walk is a loop (§4.4 to §4.6, §4.9). *Order*: a token is looked up before its answer is used, and it is taken out in the
same step (R5). *Ids*: a slot position and a request index come from the compiler's table and are checked by the index
operation. A `ModuleId` comes only from `parse_module`. *Code*: a body and the instantiation function go through
`with_call_mode`, so `check_entry` stands before each. `Op::GetModuleVar` and its two partners get input for the first
time in M1b-2; before, they were an internal error.

## §4. Design
### §4.1 Files and owners
All of it is core: no file of `vm/module/` is behind `engine`. `VmInner` gets one field, `modules: Modules` (NEW).

| New file | Holds | PR |
|---|---|---|
| `vm/module/mod.rs` | `Modules`, `ModuleId`, `ParsedModule`, `ModuleRecord`, `parse_module`, `release_module` | 1; 2 adds fields and the registration |
| `vm/module/loader.rs` | `ModuleLoader`, `LoadAnswer`, `LoadFailure`, `LoadToken`, `LoadState`, `Referrer`, the two tables of loads | 1 |
| `vm/module/graph.rs` | `Status`, `ModuleStatus`; loading; Link; Evaluate | 1: loading; 2: the rest |
| `vm/module/exports.rs` | `ExportTarget`, `Resolution`, `resolve_export` | 2 |
| `vm/module/environment.rs` | `ModuleEnvironment`, `ModuleSlot`, `initialize_module_environment`, what the three ops do | 2 |
| `vm/module/api.rs` | the public methods of `Vm`, one call each | 1, 2 |
| `vm/gc/modules.rs` | `ModuleMarker`, the sweep of the table | 1, 2 |
| `vm/gc/trace/code.rs` | arms moved out of `vm/gc/trace.rs` (§7) | a PR of its own before 2 |

**The public surface** is on `Vm`, for an embedder without `engine`, as `Vm::run_script` is: `set_module_loader`,
`parse_module`, `release_module`, `load_requested_modules`, `finish_loading_imported_module`,
`drop_pending_module_loads` in M1b-1; `link_module`, `evaluate_module` in M1b-2. `Vm` gives out ids, promises and
errors, and no function of a module. M2a's code in `vm/host/` calls the methods of the same names on `VmInner`.

**What the public methods promise**, in the doc of each:
- A value that a method returns (a parse error, a promise) is valid until the next call into the VM that can allocate.
  Only host data inside the crate keeps one longer, and marks it. `Vm::run_script` has the same limit today. A public way to
  root a value is not part of modules (§8).
- A `ModuleId`, a `ParsedModule` and a `LoadToken` belong to the VM that gave them, as an `ObjectId` does. They end with it.
  The doc of the loader says so too, for a loader that serves several VMs.

### §4.2 The record
`Modules` has:

| Field | Form | PR |
|---|---|---|
| `records` | `Vec<Option<Box<ModuleRecord>>>`; a `ModuleId(u32)` is the index. `None` after the collector took the record. An id is not given again, and running out of them is a resource limit | 1 |
| `loader` | `Option<Rc<dyn ModuleLoader>>` | 1 |
| `loads`, `requests`, `next_load`, `next_token` | §4.3 | 1 |
| `marks` | the mark bits, kept between collections as `gc_upvalue_marks` is | 1 |
| `walk` | `Option<ModuleId>`: the module given to the Link or the Evaluate that is under way | 2 |

`ModuleRecord` has the fields of Tables 39, 41 and 53 that something reads:

| Field | Form | Spec field | PR |
|---|---|---|---|
| `status` | `Status` | Status, EvaluationError, DFSAncestorIndex, CycleRoot | 1 |
| `requests` | `Rc<[ModuleRequest]>`, moved out of the declarations | RequestedModules | 1 |
| `loaded` | `Box<[Option<ModuleId>]>`, one for each request | LoadedModules | 1 |
| `held` | `bool` (§4.9) | — | 1 |
| `names` | `Box<[StringId]>`: each name of the declarations as one string of the VM (below); slots, imports and exports use its index | — | 2 |
| `slots`, `imports`, `indirect_exports`, `stars` | the lists of `ModuleDeclarations`, moved | ImportEntries, IndirectExportEntries, StarExportEntries | 2 |
| `exports` | `HashMap<StringId, ExportTarget>` | LocalExportEntries and IndirectExportEntries, by export name | 2 |
| `resolved` | `HashMap<StringId, Resolution>` (§4.6) | — | 2 |
| `environment` | `Option<ModuleEnvironment>` | Environment | 2 |
| `instantiation`, `body` | `FuncId` | ECMAScriptCode | 2 |
| `script` | `ScriptId`, the row in the script table | HostDefined, by U §4.2 | 2 |
| `has_top_level_await` | `bool` | HasTLA | 2 |
| `evaluation_promise` | `Option<ObjectId>` | TopLevelCapability: its functions are those of the VM's own promise, so the promise is enough | 2 |

**A full string pool.** `StringPool::intern_utf16` answers a full pool with the id of the empty string. Two names would then
be one key, and a missing export would be found. So a name that is not empty and gets that id ends `parse_module` with a
resource-limit error (U §4.10), before the record is made. The empty string itself is a valid export name (N1).

**What later units add.** M1c: the namespace and `import.meta`, two `Option<ObjectId>`. M2a: nothing here; its values
are in the row that `script` names. M3: nothing here. M4: the asynchronous parents, the count of pending dependencies
and the order number, three fields, and the status below. M6a: attributes in `ModuleRequest`, and a second record kind,
which turns `records` into a table of an enum. Each is a field with a reader of its own; no field of `ModuleRecord`
changes its type.

**The status.** An enum with its data, so that no wrong pair can be written:

```rust
pub(crate) enum ModuleStatus {
    New,
    Unlinked,
    Linking { ancestor_index: u32 },
    Linked,
    Evaluating { ancestor_index: u32 },
    Evaluated(Evaluated),
}
pub(crate) enum Evaluated {
    /// Popped with its component.
    Done { cycle_root: ModuleId },
    /// On the stack when Evaluate failed (step 9.a).
    Failed(EvaluationError),
}
#[derive(Clone, Copy)]
pub(crate) struct EvaluationError { value: JsValue, script: ThrowScript }
```

- `Status` is a struct in `graph.rs` around a `ModuleStatus`, with a private field, `get()` for all and `set()` for
  `graph.rs`. So "only `graph.rs` writes it" holds by type.
- M1b-1 has `New` and `Unlinked`. M1b-2 has these six. M4 adds the seventh value of Table 41, `EvaluatingAsync`, with
  its cycle root, and an `Option` for the cycle root in `Failed`: a module that is rejected later has
  both.
- **For M4: `[[AsyncEvaluationOrder]]` is a field of the record, not data of a status** (unset, a number, done). Step 12 of
  InnerModuleEvaluation sets it while the module is still `Evaluating`, 11.c.v reads it from a module that is still
  `Evaluating`, and step 16 chooses the next status by it. M1b has no reader of it, so it has no field.
- There is no value for "evaluated, no error, no cycle root", and none for an ancestor index outside a walk.
- Each assertion of a step is a `debug_assert`. Where a `match` has an arm that an assertion excludes, the arm also
  returns `VmError::internal`, so a release build neither panics nor goes on.

Who changes a status:

| From → to | Where |
|---|---|
| `New` → `Unlinked` | the end of a load, for each module of its visited set |
| `Unlinked` → `Linking` → `Linked` | Link: steps 4 and 13.b.iv of InnerModuleLinking |
| `Linking` → `Unlinked` | Link step 4.a |
| `Linked` → `Evaluating` → `Done` | Evaluate: steps 5 and 16.b.v, viii of InnerModuleEvaluation |
| `Evaluating` → `Failed` | Evaluate step 9.a |

**`parse_module(source) -> Result<ParsedModule, VmError>`** compiles, makes the record with `held` true, and gives its
owner (§4.9). A
syntax error is made into its SyntaxError object here (`vm_error_to_thrown`) and comes back as `VmError::throw(object)`:
the host keeps one object for all importers (U §4.10). A resource limit stays a `VmError` for which `is_resource_limit`
is true. M1b-1 takes the declarations of the `CompiledModule` and drops its two functions; M1b-2 registers them (§4.7).
Nothing is lost by that: a record lives in one VM and is never stored, M1b-1 has nothing that would run a function, and
`parse_module` compiles both again from the source for each record that M1b-2 makes.
The `host_defined` of U §4.7 is an argument that M2a adds, with the fields of the row that it fills.

An id whose record is gone is an error of the embedder: the one accessor of the table panics with that text, as
`get_object` does for an object.

### §4.3 The loader
```rust
pub trait ModuleLoader {
    /// HostLoadImportedModule (ECMA-262 §16.2.1.10).
    fn load_imported_module(
        &self,
        referrer: Referrer,
        request: &ModuleRequest,
        load_state: Option<LoadState>,
        token: LoadToken,
    ) -> LoadAnswer;
}
#[non_exhaustive]
pub enum Referrer { Module(ModuleId) }
pub enum LoadAnswer { Now(Result<ModuleId, LoadFailure>), Later }
pub enum LoadFailure {
    /// Core makes the error object where it settles the answer.
    New { kind: LoadErrorKind, message: String },
    /// A value that the caller already keeps as a root.
    Value(JsValue),
}
#[non_exhaustive]
pub enum LoadErrorKind { TypeError }
```

- `LoadState(pub u64)` is the number that the caller of `load_requested_modules` gave. Core hands it on and reads
  nothing in it.
- `LoadToken(u64)` is a counter of the VM. A number is never given twice.
- **A new error crosses as its kind and text, never as an object.** So no value exists between the host and core that
  nobody holds. `Value` is for an error that the caller keeps anyway, such as the parse error of a module script in the
  map. A late answer has the same type.
- **The hook of HTML needs no more** (HTML §8.1.6.7.3). It refuses with a new TypeError (steps 2, 7.1.3, 7.1.5, 9 and a
  failed fetch), with a new SyntaxError for an attribute (step 7.1.1; M6a adds `SyntaxError` to `LoadErrorKind`), or with the
  parse error of a module script. HTML also wants the error to rethrow of the graph to be the same object. It is the
  reason of the rejected loading promise: the hook sets it in the step that gives the answer, and that answer ends the
  load. So the `GraphLoad` of M2a needs one bit, "the failure is an error to rethrow", and its reaction takes the object
  from its argument (*fetch the descendants of and link* step 7).
- **No borrow over the call (R6).** The walk clones the `Rc` of the loader and the `Rc` of the request list, then calls.
  In M1b-1 the loader gets no access to the VM. M2a adds an argument with the access that its hook needs, for the crate
  only; the walk is ready for it.
- Without a loader, a request is refused with a TypeError. The text and the choice are VM-defined.

**Two tables**, both roots:

| Table | Row | Lives |
|---|---|---|
| `loads`: `HashMap<LoadId, GraphLoad>` | the promise, the count of pending modules (1 at first), the visited set, the load state | from step 3 of LoadRequestedModules until the load ends. `[[IsLoading]]` is "the row is there" |
| `requests`: `HashMap<LoadToken, PendingRequest>` | the referrer, the index of the request, the payload: `Payload::Graph(LoadId)` | from just before the call until the answer |

**An answer.** `finish_loading_imported_module(token, result)` and `LoadAnswer::Now` (NEW) go through one function:

1. Take the row of the token. Without one, return: a second answer and an answer after a drop end here.
2. If the result is a record, write it to `loaded` of the referrer, unless an entry is there (step 1.a; the assertion
   that both are the same is a `debug_assert`; a release build keeps the first).
3. Look up the load of the payload. Without one, return (ContinueModuleLoading step 1).
4. A record: go on with the walk of §4.4 from that record. A failure: end the load and reject the promise with
   `reject_with_error`, which makes the error object if it is a new one and stores it in the promise with no allocation
   between. The promise is on `vm.stack` for that time.

**Ending a load** removes its row first and then settles the promise, which is on `vm.stack` for that time. On success
every visited module that is `New` becomes `Unlinked` before that. The tokens of its other requests stay in `requests`,
so a late record is still noted.

**`drop_pending_module_loads`** empties both tables. The promises stay pending. `Vm::release_document_state` calls it
beside `retire_document_requests`. An embedder without documents calls it itself.

**Where the others attach.** M2a implements the trait in `vm/host/` as a forwarder and keeps the token in its
`ModuleFetches`. M3 adds `Payload::Capability` (planned), which step 3 above dispatches on, and the other two referrers.
M4 does not touch this file.

### §4.4 The loading walk
A loop with its own stack of cursors `{ module, next }`. The recursion of InnerModuleLoading becomes:

- **enter(module)**: if its status is `New` and the visited set takes it, add the length of its request list to the
  count and push a cursor. Otherwise do *leave*.
- **loop**: take the top cursor. If a request is left, advance and look at it: with an entry in `loaded`, enter that
  module; otherwise make the token's row and call the loader. `Later`: go on with the loop. `Now`: run the four steps
  above, where step 4 is *enter* on this same stack. If no request is left, pop the cursor and do *leave*.
- **leave**: steps 4 and 5. Subtract 1 from the count; at 0 the load ends in success.
- After each step that can end the load, look whether its row is still there, and if not return with the cursors dropped
  (step 2.d.iv).

The request order is that of the recursion: a module that is answered at once is walked before the next request of its
referrer. The count is a `usize`. The count and the visited set are in the table and not on the Rust stack, because the
load outlives the walk when an answer comes later. **With the ten thousand modules of B1**: ten thousand cursors on the heap at the most.
`ensure_stack` is not needed.

### §4.5 Link
`link_module(id) -> Result<(), VmError>`. It sets `walk` for its time through a guard that empties it on every way out.
That it was empty before is asserted, here and in Evaluate: no job and no host code runs inside either. A loop with two
heap stacks: the cursors `{ module, index, next }`, and the component stack of the spec.

- Look at the next request of the top cursor. If the required module is `Unlinked`, make it `Linking` with the next
  index, push it on both stacks, and do not advance. Otherwise take the minimum of the ancestor indexes if it is
  `Linking` (step 9.c.iii), and advance. After a child has finished, its parent looks at the same request again and now
  finds it `Linking` or `Linked`. So one branch serves both cases.
- When no request is left: `initialize_module_environment` (step 10), then steps 11 to 13: if the module's ancestor
  index is its own index, pop the component down to it, each `Linked`. Pop the cursor.
- An error ends the loop. Every member of the component stack becomes `Unlinked` (Link step 4.a). A component that was
  popped stays `Linked`. The environment of a member stays in its record and is replaced by the next Link. No code can
  see it: only the members' own functions read it, and nothing holds them.

**`initialize_module_environment(id)`**, in the order of §16.2.1.7.3.1:

1. For each indirect export: `resolve_export`. Null or ambiguous: a SyntaxError (1.c). A namespace: the refusal below.
2. Make the environment (5, 6) with a slot for each declaration: `Var` has the value `undefined` and is mutable;
   `Function`, `Let` and `Class` are mutable without a value; `Const` and `Import` are immutable without a value. The
   steps 21 and 24 make the same bindings later. No code runs between, so the order cannot be seen.
3. For each import (7): a namespace is refused (7.b, 7.c.iv); otherwise `resolve_export` on the loaded module; null or
   ambiguous is a SyntaxError (7.c.iii); a binding makes the slot `Indirect`.
4. Run the instantiation function (24.a.iii) by `run_module_function`.

**The refusal of a namespace** is a TypeError: "module namespace objects are not supported". M1c replaces it. In M1c the
namespace goes into the slot that step 2 made, so it is in the record, and marked, from the moment it exists.

The messages of the SyntaxErrors are VM-defined: the export name, the specifier, and whether the name is missing or
ambiguous. Each Link makes a new error. An error gets the row of the module whose environment failed as its script
(`or_script`).

### §4.6 ResolveExport and GetExportedNames
```rust
enum ExportTarget { Local(u16), Indirect(u32) }   // a slot; an index into `indirect_exports`
#[derive(Clone, Copy, PartialEq, Eq)]
enum Resolution { Binding { module: ModuleId, slot: u16 }, Namespace(ModuleId), Null, Ambiguous }
```
One name has one slot (S2 of the M1a plan), so equal slots of one module mean equal binding names, and step 9.e.iii is
`==`.

`resolve_export(module, name) -> Result<Resolution, VmError>` is a loop. Its error is the internal one for a request
whose module is not loaded, which a linked graph does not have. Its stack has one frame for each module whose stars are being
tried: `{ module, next_star, found }`. The name is the same in one frame and the frames below it only until an indirect
export renames it, so a frame has its name too.

- Look at the pair (module, name). If it is in the resolve set: null (3.a). Otherwise add it. Local: the binding (5).
  Indirect: a namespace (6.a.iii), or go on with the pair (imported module, import name) and no new frame, since step
  6.a.vi returns what that call returns. `default`: null (7.b). No star: null. Otherwise push a frame and look at the
  first star.
- An answer goes to the top frame. Ambiguous: the whole call is ambiguous (9.d). A second binding that differs: the
  same. Then the next star; after the last, the frame's `found` is the answer for the frame below.

**The answer is kept.** `resolve_export` writes the answer for its own two arguments to `resolved` of that record,
unless the name is local, and the loop reads `resolved` at every pair before it does anything else. Answers for pairs
met on the way are not written. This is right for the following reason. Take the pairs as nodes. A pair has no successor
(local, namespace, `default`, missing), one (indirect) or some (stars). Let *R* be the set of bindings and namespaces
that a pair reaches. A call that starts with an empty resolve set visits each reachable pair once, unless it stops as
ambiguous, and it hands every binding up to its start. So it answers null, the one member, or ambiguous, as *R* has
none, one or more members. *R* of a pair is the union over its successors. So an answer that was made with an empty set
can stand for its pair inside any other call: it adds the same members, or more than one. An answer made on the way can
lack a member, because the resolve set cut a circle there; hence it is not written. The answer does not depend on the
time of the call either: a record is `Unlinked` or later only when its whole graph is loaded (U §4.5).

Link goes from the dependencies to the importers, so in a chain of `export { x } from` each module finds the answer of
the one before it. **With the ten thousand modules of B2**: a chain of stars is one walk with ten thousand frames on
the heap, a chain of indirect exports no frame at all.

**Width times depth.** *N* different names read through a chain of *D* stars cost *N*·*D* visits: an answer is kept for the
name and the module that asked, and the modules on the way ask for nothing. The resolve set, `exports` and `resolved` are
hash tables, so a visit costs the same at any size. B3 counts the visits. How much is allowed is M2a's (U §4.2).

**GetExportedNames** comes in M1c with GetModuleNamespace, as a loop with a stack of cursors `{ module, next_star }` and
a set of visited modules (the export star set). A name goes into one set of names; `default` only from the first module
(8.d.i). The order of the list has no meaning, since ModuleNamespaceCreate sorts it.

### §4.7 Environment, frames and ops
```rust
pub(super) struct ModuleEnvironment { slots: Box<[ModuleSlot]> }
pub(super) enum ModuleSlot { Own(DeclarativeBinding), Indirect { module: ModuleId, slot: u16 } }
```
`DeclarativeBinding` stays in `vm/global_env.rs`. It gets a constructor, `uninitialized(mutable)` (NEW), which `create`
uses too, and `initialize` becomes `pub(super)`. No other change.

**The module of a frame.** `CompiledFunction` gets `module: Option<ModuleId>`, `None` when it is compiled. `CallFrame`
gets the same field, copied where a frame is built from a compiled function: the two literals in `call_internal` (one
is that of a coroutine) and the one in `push_js_call_frame`. The test helper `forged_frame` writes `None`. A coroutine
keeps its whole `CallFrame` while it is suspended (`SuspendedFrame`), so a generator or an async function of a module
has its module after a resume without further work. That answers U §10's question.

**Registration.** `register_module_code` (NEW, in `vm/script_table.rs`) opens a row with `ScriptKind::Module(ModuleId)`
(NEW), registers the instantiation function and then the body, and writes the module into every function from the first
to the last. Their ids are consecutive, since `register_function` appends the nested functions in the same call. The row
keeps the source if there is a function beyond the two. So `CompiledModule` gets `source: Arc<str>`. It does not get
line starts: nothing in the VM reads those of a script either. `script_of_function` admits `Module` beside `Classic`.
With that, `active_script`, `script_of`, `job_script_for` and `intern_source_text` serve modules unchanged, and
`has_muted_errors` is false for a module. The doc of `ScriptId` says "a classic script or a module". The id in
the row has two readers, both in a `debug_assert`: `script_of_function` compares it with the `module` of the function it was
asked about, and `execute_module` asks it for the row of the body and compares that with the record's `script`, and the
`module` of the body with the record (R9).
M3 reads it for the referrer.

A source that does not parse gets no row. Its error is an object and carries no script, and no code can ever name the
row.

**Running a function of a module.** `run_module_function(id)` (NEW, in `vm/interpreter.rs` beside `run_function`) goes
through `with_call_mode` and `call_internal` with `FrameThisEnv::bound(JsValue::Undefined)`, no arguments, no upvalues,
no callee, and `FrameKind::Function`. `Op::PopCompletion` writes `completion_value` only for an `Eval` frame, so a body
leaves no completion value. The entry precondition in the doc of `call_internal` names its callers; it gets this one,
which has nothing to root. An arrow at the top reads `this` through the `FrameThisEnv` as in any function.

**The ops.** Each arm of `vm/dispatch.rs` is one call with the frame's module and the position:

| Op | Own slot | Import slot |
|---|---|---|
| `GetModuleVar` | `get_value`; no value: ReferenceError | the target's environment is not there: ReferenceError (3.c); otherwise `get_value` of the target slot |
| `SetModuleVar` | `set_mutable`: ReferenceError without a value, TypeError if immutable | TypeError. The binding is initialised (§9.1.1.5.5 step 3), so step 5.b of §9.1.1.1.5 applies and step 3 does not |
| `InitModuleVar` | `initialize` | cannot be; `debug_assert` and an internal error |
| `IncModuleVar`, `DecModuleVar` (NEW) | a writable Number: `step_number` (NEW) of the binding, with one lookup; otherwise the read of `GetModuleVar`, `update_numeric`, the write of `SetModuleVar` | the second way: the target is read and converted, then a TypeError |

`IncModuleVar` and `DecModuleVar` (u16 position, u8 prefix flag; numbers 165 and 166) are the update as one instruction,
as a local, a global name, a property, an element and a private member have it. §5 needs them: the update as six
instructions takes 1.34 of the time in a script. An upvalue gets none, since no measured limit asks for it.
`DeclarativeBinding::step_number` is the short way of `ic_update_global` for a top-level `let`, moved to the type that
both have; ToNumeric of a Number runs no script (§7.1.3), so one lookup serves the read and the write.

`GetModuleVar` pushes the value, and the two updates push the old or the new one; the other two leave it on the stack,
as the comments of the ops say. The errors are made by `binding_refused` of `vm/global_env.rs`, which becomes
`pub(super)`, with the name of the slot in the running module. The arms of `GetModuleVar` and `SetModuleVar` hand a
refusal to `throw_error(e, entry_frame_depth)`, as those of `GetGlobal` and `SetGlobal` do, so a `try` of the module
catches it (E3). A frame without a module answers with today's internal error: the instruction was made by hand.

**The cost of a read**: the frame's module, the row of the table, the environment, the slot, two tests. §5 has the
limits.

**Functions that outlive the graph.** A closure has the `FuncId`, the `FuncId` has the module, and the collector marks
the record from the function object (§4.9). So the environment is there for as long as a function of the module is.

### §4.8 Evaluate and errors
`evaluate_module(id) -> ObjectId` returns a promise in every case.

- Steps 2 to 4: `Done`: go to the cycle root. `Failed`: stay. If the record then has a promise, return it.
- Steps 5 to 7: make the promise and put it into the record at once. `walk` is set before that, as in Link; the
  assertion that it was empty is step 1.
- The walk has the form of Link's: cursors and a component stack, and one look at each request after its child is done.
  `Linked`: enter. `Evaluating`: take the minimum. `Done`: nothing; that the cycle root has no error is a
  `debug_assert`, which M4 turns into the branch 11.c.iv.3. `Failed`: the walk ends with that error (2.b).
- No request left: with a top-level `await`, the refusal; otherwise `execute_module`, which is
  `run_module_function(body)`. Then step 16: pop the component, each `Done` with this module as cycle root.
- An error of the walk is a value with its script. A `VmError` from a body is turned into them once: `or_script` with
  the record's row, then `vm_error_to_thrown`. Each member of the component stack becomes `Failed` with a
  copy (9.a), before anything can allocate. Then the promise is rejected through `reject_with_error`, so that the
  rejection has the script of the first throw.
- Without an error the promise is fulfilled with `undefined`.

Core runs no microtask checkpoint. The host does (U §4.8).

**The refusal of a top-level `await`** is at step 12, where the spec starts the module asynchronously: its dependencies
have run, none of its own code has. It is a TypeError, "top-level await is not supported", kept like any evaluation
error. The `ThrowTypeError` that the compiler emits for such an `await` stays in the bytecode, and nothing runs it. M4
replaces both.

**A resource limit** while a body starts or runs is an error like another here: it becomes the RangeError object that
`vm_error_to_thrown` makes, and it is kept. The walk itself uses no native stack, so it does not depend on the depth of
the graph.

| Error | Kind | Kept by core |
|---|---|---|
| the source does not parse | SyntaxError object | no; the caller has it |
| no loader; the loader refuses | TypeError; the loader's value | no; the promise of the load has it |
| a name is missing or ambiguous; a namespace | SyntaxError; TypeError | no; the caller of Link has it, new each time |
| a body throws; top-level `await` | the value; TypeError | yes, in each record that was on the stack |

**With the ten thousand modules of B2**: two heap stacks, and one interpreter entry at a time, since a body has
returned before the next one starts.

### §4.9 Roots and lifetimes
**A record is held by the one who parsed it.** `parse_module` sets `held` and returns a `ParsedModule` (NEW): it cannot be
copied, `id()` gives the `ModuleId`, and `release_module(ParsedModule)` (NEW) takes it and clears `held`. So only the one who
parsed can release, once; everybody else has the id alone. A held record is a root. Core cannot see the tables of a
host, and between the end of a load and Link nothing else names the graph.

- **An external module script** is parsed when its fetch is answered, for the module map. The map has the `ParsedModule`
  and releases at the end of the document. Several elements can use the same record; their results have the id and
  release nothing.
- **An inline module script** is parsed for its element. The element's result has the `ParsedModule` and releases in
  one of the three cases of U §4.9.

`Vm::unbind` releases nothing. M2a's plan has the test: an element ends, `unbind`, a collection, then a second element with
the same external script. The other values that the host keeps, such as errors, are values of its host data and are
marked there.

**What marks a record**

| From | PR |
|---|---|
| `held` | 1 |
| a row of `loads`: each module of the visited set. A row of `requests`: the referrer | 1 |
| another marked record: its loaded modules | 1 |
| `walk` | 2 |
| a frame, on the stack or in a suspended coroutine: its `module` | 2 |
| a function object: the `module` of its compiled function | 2 |
| another marked record: the targets of its import slots | 2 |

A row of `loads` marks its promise too. **What a marked record marks**, from M1b-2: the values of its own slots, the
kept error, the evaluation promise. M1c adds the namespace and `import.meta`.

**`ModuleMarker`** (NEW, `vm/gc/modules.rs`) has the records, the compiled functions, the mark bits and a list of marked
records that wait. `mark(id)` and `mark_function(func_id)` set a bit and add to the list. `next_object(work, obj_marks)`
gives the next object of the work list; when that is empty it takes a record from its own list, marks what the record
holds, and looks again.

- M1b-1 needs no object walk: the marker marks from `held` and the two tables and follows `loaded` until its list is
  empty. The promises go to the common work list.
- M1b-2: the loop of `trace_work_list` reads `while let Some(obj_idx) = modules.next_object(work, obj_marks)` in place
  of `work.pop()`. So a record that only a value of a `WeakMap` reaches is found in the same loop as everything else.
  `mark_frame` gets the marker as an argument and marks `frame.module`; it destructures `CallFrame` without `..`, so the
  new field cannot be forgotten. The arm for `ObjectKind::Function` calls `mark_function`.
- After the trace, a record without its bit becomes `None` in the table.
- `gc/collect.rs` makes the marker from the records, the compiled functions and the mark bits, hands it to the root scan
  and to the trace, and calls the sweep. The marker is an argument there and no field of `GcRoots`. `gc/tests_root_coverage.rs`
  checks that the mark phase names the field `modules` of `VmInner`; the entry is not in `UNTRACED`.

**Where a collection can start**, and what holds the graph then:

| Point | Held by |
|---|---|
| `parse_module` makes the SyntaxError | there is no record yet |
| the promise of a load is made | the module given is held by its parser |
| core makes the error object of an answer, after the row of the load is gone | nothing of the load is needed; the promise is on `vm.stack`, and the object goes into it at once |
| Link runs the instantiation function: for a function declaration two allocations, the prototype object and the function (`create_closure`) | `walk` and the frame; the closures made so far are in slots |
| Evaluate makes its promise | `walk`, set before it |
| a body runs | `walk`; the frame. After the walk, the frame of a function that still runs is the only holder (G10) |
| an error object is made for a body that hit a limit | `walk` |

**The end of a document**: `drop_pending_module_loads`. The comment on wrapper lifetimes in `vm/lifecycle.rs` gets the
two tables in its class 2.

## §5. Speed
A script compiles to the same instructions. The four loops of the M1a plan §5 are measured in M1b-2, as module code
against the code named there, by time and by instructions, in a release build with the version of the toolchain in the
report:

| Loop | Limit, time / instructions |
|---|---|
| `let s = 0; for (let i = 0; i < N; i++) s = s + i` | 1.7 / 1.8 of the same in a function |
| `let s = 0; for (let i = 0; i < N; i++) s = f(s)`, `f` a top-level function | 1.5 / 1.5 of the same in a function |
| `var i; for (i = 0; i < N; i++) ;` | 1.0 of the same at the top of a script |
| a function that reads a top-level `const` in a loop | 1.1 / 1.1 of the same with an upvalue |

Each is also at most the time of the same source as a script. Two more, because every frame gets a field: a loop that
calls an empty function, and one that calls `next` of a generator, both in a script, before and after the PR: at most
1.02 in instructions.

If a limit fails, one step is allowed without a new plan: the environments move out of the records into a table of their
own beside `records`, with the same index, which saves one load per access. If that is not enough, the PR stops and
reports the numbers.

## §6. Tests
The tests use an in-memory loader (`vm/module/tests_support.rs` (NEW)). It has a map from specifier to a `ModuleId` that
was parsed before, one of "now", "later" and "refuse" for each specifier, and a log of its calls. The test answers the
"later" ones in the order it wants. U's cells are in brackets. "Collects" means: the test-only one-shot collection of
`VmInner` is set, or `collect_garbage` is called where the VM is not running.

**M1b-1** (`vm/module/tests_load.rs` (NEW))

| # | Case | Expected | Ground |
|---|---|---|---|
| L1 [T4b] | `import {a} from "x"; import {b} from "y"; export {c} from "x"` | two calls, `x` then `y`, with the referrer, the load state and two tokens | InnerModuleLoading 2.d.iii |
| L2 | a module without requests | the promise is fulfilled with `undefined`; status `Unlinked`; no call | 5.a–c |
| L3 [T11] | three modules, answered in reverse order | the same `loaded` lists as in order; the promise is fulfilled after the last | FinishLoadingImportedModule 1, 2 |
| L4 [T11] | one token answered twice, the second time with an error | the second does nothing; the load is fulfilled | §16.2.1.10: one FinishLoadingImportedModule for each call; R5 |
| L5 [T11] | `drop_pending_module_loads`, then the answers | nothing happens; the promise stays pending; the status stays `New` | U §4.9 |
| L6 [T11b] | the first of three requests is refused at once | one call only. A new error: rejected with a TypeError with that text. A value: rejected with that very value | 2.d.iv; ContinueModuleLoading 3 |
| L7 | two requests wait; the first is refused, then the second gets a record | rejected once; the record is in `loaded`; a new load does not ask for it again | FinishLoadingImportedModule 1.b; ContinueModuleLoading 1 |
| L8 | after a failed load the same module is loaded again | the refused request is asked for again | 2.d.ii, iii |
| L9 | a cycle; a module that asks for itself; a diamond, answers at once and later | each pair (referrer, request) is asked once; the load ends | step 2; `[[Visited]]` |
| L10 | two loads that share a module, both under way | the host is asked twice for the shared pair; both are fulfilled | §16.2.1.10, second requirement; 1.a |
| L11 | a graph that is loaded, loaded again | no call; fulfilled | step 2: the status is not new |
| L12 | no loader | rejected with a TypeError | VM-defined |
| L13 | `let let` as source; a source over a compiler limit | a SyntaxError object; an error with `is_resource_limit()` | ParseModule 2; U §4.10 |
| L14 | a mix: "now" for a module that has a "later" child, then a "now" sibling | the calls come in the order of the recursion | 2.d |
| G1 [T12] | collects before each late answer, and right after the load is settled | every record of the graph is there; the load is fulfilled; the promise, in a temporary root, has its result | R7 |
| G12 | a load is refused with a new error, at once and late; a collection at the allocation of the error object and right after the settling; for the late one also while the load waits | the promise is pending until the answer, with the load as its only holder, and then rejected with the TypeError and its text | §4.3 |
| G13 | two sources that do not parse; the first error is in a temporary root; a collection at the allocation of the second and after it | both are SyntaxErrors with their own texts | §4.1 |
| G2 | `release_module` of the root while its load waits; collects; answers | the load is fulfilled: the visited set holds the root | R7 |
| G3 | a loaded graph with a cycle is released; collects | every record is gone; one that is still held is there with what it loaded | U §2, I4 × I6 |
| G4 | a load fails while a sibling waits; all are released; collects; the late answer comes | the referrer is there until the answer, and gone after the next collection | §4.3 |
| B1 [T16] | a chain of ten thousand imports, answered at once; the same, answered late one by one; then a collection | loaded; the collection ends; the test thread has the default stack | R8 |

**M1b-2** (`vm/module/tests_link.rs`, `tests_evaluate.rs`, `tests_gc.rs`, all NEW)

| # | Case | Expected | Ground |
|---|---|---|---|
| E1 [T5] | `a`: `export let n = 1; export function inc(){ n++ }`; `b` calls `inc()` and reads `n` | 2 | §9.1.1.5.1 step 3.d |
| E2 [T6] | `import { n } from "a"; n = (log("r"), 2)` | `r`, then a TypeError; `n` is as before | §13.15.2 `=` 1.d, 1.e; §9.1.1.1.5 step 5.b |
| E3 | **The pair.** `b`: `import "a"; export let v = 1`, evaluated as the root. `a` starts with `import {v} from "b"`, runs first and does, each in a `try`: `v = (log("r"), 1)`; `[v] = [1]`; `v += (log("no"), 1)`; `v++`; `++v`; `v &&= 1` | `r` and a TypeError; a TypeError; then four ReferenceErrors, and `no` is not logged | simple: §9.1.1.5.5 step 3 with §9.1.1.1.5 step 5.b. The others read first: §13.15.2 compound 3, `&&=` 2; §13.4.2.1 step 3; §13.4.4.1 step 3; §9.1.1.5.1 steps 3.d, 4 |
| E4 [T7] | `a` and `b` import each other; the body that runs first calls a function declaration of the other, reads its `var`, its `let`, its `class` | the call works; `undefined`; ReferenceError twice | InitializeEnvironment 24.a.iii, 21.a.i.1.b, 24.a.ii |
| E5 | `x = (log("r"), 1)` before `let x`; the same for `const x`, and after it | ReferenceError after `r`, twice; then a TypeError after `r` | §9.1.1.1.5 steps 3, 5.b |
| E6 | a function that reads a top-level `let` is called before and after the declaration | ReferenceError; the value | §9.1.1.5.1 step 4 |
| E7 [T15] | `this` at the top; in an arrow; in an arrow made at the top and called later | `undefined` three times | §9.1.1.5.4 |
| E8 | a function of `a` that is passed to `b` and called there, both with a `let x` at position 0; a generator and an async function of `a`, resumed from `b` | each reads the `x` of `a` | R9 |
| E9 | `f.toString()` of a declaration and of a class; an error thrown by a function of a module; one by its body | the source text; the script of the error is the module's row | §9.4.1; U §4.2 |
| E10 | `++` and `--` of a slot, prefix and postfix: a Number; a BigInt; an object whose `valueOf` writes the same variable; a `const` with an object and with a Number; a `const` whose `valueOf` throws; before the declaration; an import | the old or the new value; the write is the step from the value that was read; TypeError after `valueOf`; the thrown value; ReferenceError; TypeError after `valueOf` | §13.4.2.1–§13.4.5.1 |
| K1 | `import { q } from "a"` with no such export; `export { q } from "a"` | SyntaxError from Link; nothing ran; all of the component is `Unlinked` | 7.c.iii; 1.c; Link 4.a |
| K2 | Link again after K1 | another SyntaxError object | U §4.10 |
| K3 | the failing module has a dependency outside its component | that one is `Linked` | InnerModuleLinking 13 |
| K4 [T9] | `export *` from two modules that both export `x`: different bindings; one binding re-exported by both; two bindings of one module | SyntaxError if `x` is imported and none if it is not; 1; SyntaxError | ResolveExport 9.e.iii |
| K5 [T10] | `export { a as b } from "m"` and in `m` `export { b as a } from` the first | SyntaxError | 3.a; InitializeEnvironment 1.c |
| K6 | `import d from "s"`, where `s` is `export * from "t"` and `t` has a default export | SyntaxError | 7.b |
| K7 | `a`: `export * from "b"; export * from "c"`; `b`: `export * from "a"`; `c`: `export let x = 1`. Import `x` from `a`, then from `b`; the other way round in a new VM | 1 each time | §4.6: an answer made on the way is not kept |
| K8 | an imported name exported again under two names: `import {i as l} from "x"; export {l as m, l as n}` | both read the binding of `x` and follow its changes | ParseModule 10.a.ii.3 |
| K9 | `import * as n`; `export * as n from`; an import of a name that is one | a TypeError from Link | U §4.11 |
| V1 [T8] | a module that throws `{}`, imported by two others; evaluate both, and the module itself, each twice | the body ran once; every rejection has the same object; the second call on a module gives the same promise | Evaluate 4, 9.a; InnerModuleEvaluation 2.b |
| V2 | a cycle of two in which the second throws; both evaluated later; a third module imports one of them | the same object each time | 9.a |
| V3 | a cycle evaluated from `a`; then `evaluate_module(b)` | the promise of `a`, the same object | 3.a, 4 |
| V4 | a module in two graphs | runs once; the order of the bodies is that of the requests, dependencies first | 11, 13 |
| V5 [T14] | `await 1` at the top, after a statement, with a dependency and an importer; the same with `for await` | the dependency ran, the module did not, the importer did not; both promises have the same TypeError | 12; U §4.11 |
| V6 | an evaluated module fails after its dependency completed; then that dependency is imported by another | the dependency is `Done` and its importer runs | 16; 9.a |
| V7 | `1; 2` as a module, evaluated with a value in `completion_value` | that value is unchanged | ExecuteModule 3, 5 |
| G5 [T12] | a module with three function declarations is released and then linked. A collection at the first of its six allocations, then in new VMs at each of the other five (`arm_gc_at_alloc`) | all three are functions and work | §4.9 |
| G6 | collects at the promise of Evaluate, with every module released before: no frame is there, so `walk` alone holds the graph | the graph finishes; all bindings read back | R7 |
| G10 | after the walk of Evaluate, with all released: `forged_frame` with `module` set to a record is the only root; collects; the frame is popped; collects | the record is there with what it reaches; then it is gone | R7 |
| G11 | collects inside a body and in a function that another module's body calls | as G6 | R7 |
| G7 [T13] | a function of `a` is in a global; all is released; collects | it reads and writes its `let`; an unrelated record is gone | R7 × R9 |
| G8 | the same function only as value of a `WeakMap` whose key is alive; only in a suspended generator's stack; only as a queued job | the same | §4.9 |
| G9 | a kept error object, all released but the failed module | V1's object comes back after a collection | R2 × R7 |
| N1 | the string pool is full (`simulate_full_pool`), and the source imports or exports a name that the pool does not have; the same with the exported name `""` | the first: an error with `is_resource_limit()` from `parse_module`, and no record; the second: a record | §4.2 |
| B3 | a hundred names, each imported through a chain of a hundred stars | the bindings; at most one visit for each name and module | §4.6 |
| B2 [T16] | ten thousand modules: a chain of imports; of `export * from`; of `export { x } from`, each read at its end; then a collection | the value arrives; the VM runs a script after it; the test thread has the default stack | R8 |

**Existing tests that change**, all with M1b-2. M1a had made them check the compiled code only; they get their run back:

| File | Change |
|---|---|
| `vm/tests/tests_for_await.rs`, `unsupported_module_await_fails_before_evaluation` | evaluates; `called` is set to false by a script before, since the body does not run, and is still false; the promise is rejected with a TypeError. The search in the bytecode goes |
| `vm/tests/tests_function_expression_name.rs`, `name_binds_in_a_module` | evaluates; `out` is true |
| `vm/tests/tests_iteration_environment.rs`, `top_level_loops_of_a_module` | evaluates; `out` is `0,0,1,10`. The count of ops goes |
| `vm/tests/tests_script_evaluation.rs`, `only_a_script_root_instantiates_globals` | also evaluates; `m`, `v` and `b` are no property of the global object |
| `compiler/module_tests.rs` | its header no longer says that module code cannot run. The last test stays: the code has no module |

| Mutation | Test that turns red |
|---|---|
| the token's row is not taken out / the load is looked up before step 1 | L4 / L7 |
| all requests are asked before the first answer is looked at | L6 |
| the visited set is left out / the count starts at 0 | L9 / L2 |
| the load gets its row after the first call / the visited set is no root | L6 / G2 |
| the error object of an answer is made before the promise is on `vm.stack` | G12 |
| the promise of a load is not marked | G12 |
| `held` is never cleared / is no root | G3 / G1 |
| `requests` is no root | G4 |
| the import copies the value at Link | E1, K8 |
| a write to an import looks at the target first | E3 (a ReferenceError in place of a TypeError) |
| the target's state is not checked | E3, E4 |
| the frame takes the module of its caller | E8 |
| `script_of_function` does not admit a module | E9 |
| the stack is not set back after a failed Link / popped components are set back too | K1, K2 / K3 |
| stars are compared by module only / never differ | K4 |
| `default` is found through a star | K6 |
| answers on the way are kept | K7 |
| the error is not kept / is made anew for each module | V1, V2 |
| the cycle root is the module itself | V3 |
| the refusal is thrown inside the body / before the dependencies | V5 |
| the records are drained before the object loop only | G8 |
| functions do not mark their module / frames do not | G7 / G10 |
| `walk` is no root | G6 |
| a name that the full pool refuses becomes the empty string | N1 |
| a refusal of an op leaves the dispatch loop | E3 |
| a record that is not marked is kept | G3, G7 |

B1 and B2 stand against recursion in a walk or in the marker.

## §7. Files and lines
| M1b-1 | Lines |
|---|---|
| `vm/module/mod.rs`, `loader.rs`, `graph.rs`, `api.rs` (NEW) | 140, 135, 200, 65 |
| `vm/gc/modules.rs` (NEW) | 80 |
| `vm/gc/mod.rs` (`mod modules`), `vm/gc/roots.rs`, `vm/gc/collect.rs` | 1, 6, 12 |
| `vm/mod.rs`, `vm/init.rs`, `vm/lifecycle.rs` | 4, 2, 6 |
| `bytecode/module.rs` (comments) | 10 |
| **Sum without tests** | **661** |
| Tests: `tests_support.rs` 110, `tests_load.rs` 430 | 540 |

| M1b-2 | Lines |
|---|---|
| `vm/module/mod.rs`, `api.rs` | 90, 25 |
| `vm/module/graph.rs`: the status 40, Link 130, Evaluate 180 | 350 |
| `vm/module/exports.rs`, `environment.rs` (NEW) | 130, 170 |
| `vm/script_table.rs`, `vm/interpreter.rs`, `vm/interpreter_call.rs`, `vm/frame.rs` | 45, 25, 8, 6 |
| `vm/dispatch.rs`, `vm/global_env.rs`, `bytecode/opcode.rs` | 14, 10, 4 |
| `bytecode/compiled.rs`, `bytecode/module.rs`, `compiler/module.rs`, the other literals of `CompiledFunction` | 6, 4, 4, 3 |
| `vm/gc/modules.rs`, `gc/mod.rs`, `gc/roots.rs`, `gc/collect.rs`, `gc/trace.rs` | 40, 6, 3, 3, 4 |
| `IncModuleVar`, `DecModuleVar`, added after the measurement: `vm/module/environment.rs`, `vm/dispatch.rs`, `bytecode/opcode.rs` | 45, 3, 8 |
| **Sum without tests**, without the moved lines | **1,006** |
| Tests: 720 new, 60 changed | 780 |

Together 1,610; U estimated 1,450. A PR that grows past its sum by a fifth stops and is reported. `graph.rs` ends at
about 550 lines.

**Files near or over 1,000 lines**

| File | Lines | Decision |
|---|---|---|
| `vm/gc/trace.rs` | 1,000 | split first, in a small PR of its own between M1b-1 and M1b-2 (`CLAUDE.md`: a split is not bundled with a feature): the bodies of the arms `Function`, `ThisEnvironment` and `Generator` go to `vm/gc/trace/code.rs`, as those of the host kinds are in `trace/host.rs`. The seam is real: these three are the kinds that hold code or a frame. The match and its exhaustiveness stay |
| `vm/dispatch.rs` | 1,054 | no split: a flat case table (U §8). One arm becomes four, and the bodies are functions in `environment.rs`: in the loop they make every other instruction slower |
| `vm/gc/collect.rs` | 1,609 | no split: a root entry, an argument, a call (U §8) |
| `vm/mod.rs` | 2,765 | no split: one field and one `mod` line; `#11-vm-inner-substruct-decomposition` owns it |
| `vm/init.rs` | 980 | one line; stays below |

**Commits.** M1b-1: (1) the record, `parse_module` and the marker, (2) the loader, the tables and the walk, (3)
documents. M1b-2: (1) registration, the frame's module, the environment and the ops with
their marking, (2) ResolveExport and Link, (3) Evaluate, the changed tests, (4) documents. Commit 1 of M1b-2 has no
caller for some functions until commit 2; the PR is squashed, and clippy is required for its head. The split of
`trace.rs` is a PR before it, a pure move.

## §8. Documents and slots due
**M1b-1**: the class 2 of the comment on wrapper lifetimes in `vm/lifecycle.rs`; the doc of
`CompiledModule`; `docs/architecture/script.md`, one paragraph: where records are and which trait
the host implements.

**M1b-2**
- Comments: `Op::GetModuleVar` in `bytecode/opcode.rs` ("there is no module environment yet"); the docs of
  `ScriptRecord`, `ScriptId` and `script_of_function`; the entry precondition of `call_internal`; the header of
  `compiler/module_tests.rs`; the doc of `DeclarativeBinding`, which already names modules, in the present tense.
- `docs/plans/2026-07-vm-p4-slice-plan.md`, "Slice M preconditions": module code runs, in tests. Then the VM P4 family
  checker (`CLAUDE.md`, Workflow).

**Slots, as proposals**: `#11-vm-public-value-root` (new) with M1b-1, the others with M1b-2

| Slot | Proposal |
|---|---|
| `#11-vm-upvalue-tdz-check` | append: a module's top-level names have left its population. They are slots, and a read by a closure is checked (E6). Block, loop and function bindings stay. The deliverable does not change |
| `#11-vm-test262-runner` | its trigger, M1b's landing, is met: module code can be linked and evaluated through a loader that a runner can implement. Areas that can run then: `language/module-code`, `language/import` and `language/export`, less namespaces, top-level `await` and attributes |
| `#11-vm-assignment-target-completeness` | the row still lists "a write to an imported binding, as an assignment, an update or a pattern target". It goes: E2 and E3 have all three. The other items of the row stay |
| `#11-vm-public-value-root` | new: an embedder outside the crate has no way to keep a value over a collection |
| `#11-vm-inner-substruct-decomposition` | nothing; `modules` is a struct of its own |

## §9. Not checked
- Nothing was compiled, run or measured. The line counts are estimates, and so is the number of modules that the default
  stack of a test thread would bear with recursion.
- The literals of `CallFrame` and `CompiledFunction` were found by a search for `CallFrame {` and `CompiledFunction {`.
  The compiler finds one that was missed.
- Whether `gc/tests_root_coverage.rs` follows a type into a `Box` in a `Vec<Option<…>>`. If it does not, the field
  `modules` needs no entry, and G1 to G13 are the guard.
- That an arrow at the top of a module gets its `this` as one in a function does was read in `FrameThisEnv`, not tried
  (E7).
- The area names of test262 are from U; the suite is not in the tree.
