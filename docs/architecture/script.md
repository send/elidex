# Architecture: Script (session, JS and Wasm)

## elidex-script-session

[Chapter 13](../design/en/13-script-session.md) defines the ScriptSession contract. The concrete session is `SessionCore`. The following services have separate owners and lifetimes.

- **Handler dispatch.** `DomApiHandler::invoke` and `CssomApiHandler::invoke` take the receiver entity, marshalled arguments, the session and a mutable DOM. The shared operation applies the write synchronously and updates the affected versions. DOM handlers can call `push_notify_record` for an already-applied change. The JS bridge drains these records in order for the calling agent.
- **Identity.** The session's `IdentityMap` maps `(Entity, ComponentKind)` to an opaque `JsObjectRef` and back for handler calls. JS wrapper identity belongs to the VM's wrapper store. The agent-scoped World migration must preserve owner, kind, subkey and realm.
- **Lifetime and derived state.** `SessionCore::release(entity)` removes the entity's handles and cached stylesheet. The missing production release path is tracked by `#11-session-identity-map-entry-never-released`. Stylesheet access compares the owning element's subtree version against `CssomSheetState::snapshot_version`. Live collections likewise check their dependencies on access.
- **Residual deferred writes.** `record_mutation` and `flush` still exist. Removal of this path is tracked by `#11-session-mutation-buffer-no-producer`. New operations use synchronous writes and per-operation effect handoff.
- **Event dispatch** uses `build_propagation_path(dom, event, active, related)` for script and shell events. The VM reads `HostData::active_document` inside the binding bracket, directly or through `HostDriver::active_document`. For events other than `load`, the bound document's parent is its Window. A non-composed event stops at its originating shadow root. Before any callback runs, the plan freezes each invocation target, shadow-adjusted target and related target in root-first order. A transition between nodes in one shadow tree stops before the host. Both dispatch routes use `seed_composed_path` to build the JS array in target-first order. Listeners outside a shadow tree see the retargeted host.

## elidex-js

`ElidexJsEngine` implements `ScriptEngine`. The VM binds the current session and DOM for a batch of script execution. Bindings in `vm/host` validate receivers, marshal values and invoke engine-independent operations. The wrapper store in `HostData` and the VM's GC maintain JS reachability. Unbind retires batch-scoped registrations. Primary registrations survive between batches of the same document and are released at document teardown. So do the tables of `CryptoKey`, WebAssembly, IndexedDB and `Cache` objects, which are keyed by the wrapper's `ObjectId` and refer to no `Entity`. A row goes with its wrapper in the GC sweep, or at document teardown, which also rolls back the IndexedDB transactions that are not finished. A held wrapper then throws an `InvalidStateError` where it needs its row.

Module records are rows of `VmInner::modules` (`vm/module/`), which is core and needs no `engine`. `Vm::parse_module` makes a record and gives its owner, a `ParsedModule`. `Vm::load_requested_modules` walks the graph and asks the host for each module through the `ModuleLoader` trait, which the embedder implements. An answer comes at once or later, by its token. The collector keeps a record while it has its owner, while a load or a request needs it, or while a kept record has loaded it. Records are not linked or evaluated yet.

The lowering and the instructions of LegacySemantics, the ECMAScript compat semantics, are built under `compat-webapi`: the compiler lowers its sites in `compiler/legacy.rs`, and the instruction bodies are in `vm/legacy/`.

The DOM bridge takes the session's notification records after the operation. The observer code queues records for interested observers and schedules a notification microtask on the agent. The VM drains that queue at a microtask checkpoint, alongside promise reactions. Wasm host calls must hand off their effects at the same boundary. The missing observer delivery is tracked by `#11-wasm-dom-op-mutation-records-not-delivered`.

## elidex-wasm-runtime

- **WasmRuntime**: Owns wasmtime `Engine` + `Linker<HostState>` + `Arc<DomHandlerRegistry>` / `Arc<CssomHandlerRegistry>`. `compile(bytes)` → `WasmModule`, `instantiate(module)` → `WasmInstance`.
- **WasmInstance** exposes `exports()` and `get_func()`. `WasmFunc::call` receives a `ScriptHostBinding` with the session, DOM and document. Its `UnbindGuard` clears the host binding when the call returns or unwinds.
- **HostState** binds the session, document and ECS world for the duration of an export call. The registry handles are shared through `Arc`. The store's raw session and DOM pointers keep it thread-local.
- **Host functions** ("elidex" namespace): 12 functions registered via `Linker`. Entity handles as `i64` (0 = null). Strings via `(ptr, len)` pairs in Wasm linear memory. Returns: packed `i64` `(ptr << 32) | len`, allocated via guest's `__alloc(len) -> ptr`.
  The engine's attribute ABI in `host/funcs.rs` accepts checked UTF-8. Guest attribute names match exact scalar keys. A UTF-8 U+FFFD in a key cannot select an isolated surrogate stored by script. Invalid input bytes abort `set_attribute` before a write. For `get_attribute`, only the output copied to guest memory replaces isolated UTF-16 units with U+FFFD. The packed length counts UTF-8 bytes. Script reads still see the original code units.
- **Identity map bridge**: `objref_to_entity_i64()` / `entity_i64_to_objref()` translate between Wasm entity handles and `JsObjectRef` for handler dispatch.
- **Dependencies**: wasmtime (version and features: workspace `Cargo.toml`), elidex-plugin, elidex-ecs, elidex-script-session, elidex-dom-api. Dev: wat 1.
