
# 13. ScriptSession: Unified Script ↔ ECS Boundary

The scripting layers are the most complex part of a browser engine and the area where elidex's "cut legacy" philosophy has the greatest impact. The design applies the same three-tier pattern used throughout the engine: a clean core for modern standards, a pluggable compat layer for legacy, and the dual dispatch plugin system unifying both.

| Layer | Core (Modern) | Compat (Legacy) | Cut Boundary |
| --- | --- | --- | --- |
| HTML | HTML5 Living Standard | Deprecated tags → HTML5 | HTML5 spec |
| DOM API | DOM Living Standard | Live collections, document.write, legacy events | DOM Living Standard vs. legacy quirks |
| CSSOM | CSSOM Living Standard | (None currently; architecture ready for future compat) | CSSOM spec |
| ECMAScript | ES2020+ (let/const, arrow, async/await, modules, class) | Annex B semantics, assignment to an undeclared name, this coercion, mapped arguments, with, arguments.callee | ES2020 baseline + Annex B boundary |

Standard web APIs present an object-oriented view to scripts (Node → Element → HTMLElement inheritance, CSSStyleDeclaration, CSSStyleSheet hierarchy), while elidex's internals are data-oriented (ECS entity IDs + typed component arrays). This impedance mismatch appears in every Object Model API: DOM, CSSOM, and future OMs (Selection, Range, Performance, etc.).

ScriptSession gives DOM, CSSOM and future object models a single boundary between language bindings and engine-independent operations. A script that sets an attribute and immediately reads it sees the new value. An interested observer can retrieve its record with `takeRecords()` before the callback runs.

## 13.1 Architecture

```text
JS binding   ─┐
              ├── ScriptSession ── shared DOM / CSSOM operation ── ECS
Wasm import  ─┘                          │
calling agent ◀── ordered effects of the applied operation ──────┘
```

| Responsibility | Contract |
| --- | --- |
| Writes and their effects | Apply each operation synchronously. Update the affected versions and hand records and lifetime changes to the calling agent in operation order. Script can read its writes immediately. Rendering reads ECS state in its own phase. |
| Entity references | The session maps an entity and component kind to an opaque handle for handler arguments and results. A Wasm import translates its ABI handle at this boundary. |
| JS wrapper identity | Repeated access to a SameObject attribute such as `element.style` returns the same JS object in its realm. The VM interns the wrapper by owner, kind and subkey. Moving this state to ECS components depends on the agent-scoped World and must preserve realm identity. |
| Live views | On access, compare the backing version with the version used to build the view. Rebuild on a mismatch. Every mutation that can change membership or ordering must advance a version the view checks. Snapshot results keep the membership captured at query time. |
| Lifetime | The VM traces and sweeps JS wrappers according to reachability and their registration policy. The session owns the entity handles and parsed stylesheet cache. Releasing an entity retires its session entries. These lifetimes can end at different times. |

## 13.2 Operation contract

A binding converts the receiver and arguments to engine-independent values. For example, the DOM handler for `appendChild` resolves the handles, runs the tree operation, and records its effects in order. Moving a child can produce a removal record for its old parent followed by an insertion record for its new parent. The JS bridge takes the records for the applied operation and queues them for interested observers before returning to script.

`SessionCore::get_or_create_wrapper` returns a `JsObjectRef` that identifies an entity in a handler call. The JS binding resolves a returned handle to an entity and obtains the wrapper for its realm. VM unbind retires keys according to their registration policy, and GC handles wrapper reachability. On the session side, `release(entity)` retires that entity’s handles and stylesheet cache together. The missing production release path is tracked by `#11-session-identity-map-entry-never-released`.

JS and Wasm must use the same operation and complete the handoff to the calling agent. Passing a session parameter or reaching a dispatch function establishes only the entry path. The existing implementation uses `SessionCore`, including `push_notify_record` and `take_notify_records` for records from completed operations. The ordered handoff on Wasm calls is tracked by `#11-wasm-dom-op-mutation-records-not-delivered`. X32 (`#11-ecs-component-write-capability`) covers writes that bypass the shared operation. Removal of the residual deferred-write buffer belongs to `#11-session-mutation-buffer-no-producer`.

## 13.3 Event loop integration

1. The renderer collects work from task sources. The event loop selects a runnable task according to its scheduling policy and runs it on the ECS owner's thread. DOM and CSSOM operations apply during script execution, including calls from microtasks.
2. If no observer is interested in the mutation, record queuing returns without scheduling a notification. Otherwise it enqueues a record for each interested observer. If the agent already has a notification microtask queued, later records join the pending delivery. Otherwise the agent queues the notification at that point. At a microtask checkpoint the VM processes the oldest queued microtask until the queue is empty, including work added during the checkpoint. With no notification already pending, a promise reaction queued before an observed mutation runs before its notification. A reaction queued after it runs afterwards. [DOM: queue a mutation record](https://dom.spec.whatwg.org/#queue-a-mutation-record) · [DOM: queue a mutation observer microtask](https://dom.spec.whatwg.org/#queue-a-mutation-observer-compound-microtask) · [HTML: perform a microtask checkpoint](https://html.spec.whatwg.org/multipage/webappapis.html#perform-a-microtask-checkpoint)
3. At a rendering opportunity the design schedules animation-frame callbacks before style, layout and paint. Their writes also apply synchronously. The renderer checks document versions and explicit inputs such as animation, scrolling and canvas changes to decide what to redraw. The compositor receives the resulting display list. When time remains, idle callbacks may run. The frame and idle callback phases describe the design target tracked by `M4-13:#raf-tick`.

Phase ownership gives the renderer a consistent view after script and its checkpoint. Chapter 5 §5.4.2 places these phases within the renderer loop, including IPC, I/O and waiting for the next event.
