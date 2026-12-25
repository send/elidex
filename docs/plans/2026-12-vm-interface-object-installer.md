# One mechanism for Web IDL interface objects in the VM

Owner: VM P4. Go: PM 3656. Base: `d06a89358`. Tier: (1), product code. This is an umbrella plan: it fixes the
mechanism, the census and the order of the PRs. Each PR in §6 gets its own short plan and its own review.

## §0. Goal and scope

One place in the VM makes an interface object, its interface prototype object and the binding that publishes it,
from a declaration. A declaration says: name, parent, constructor or none, `length`, realms, spec level, constants,
and a function that adds the members. Every site that does this wiring by hand today moves to it. After that, the
owner of `Node`, `Element` or any other interface publishes it by writing a declaration, not wiring.

Outside:

- Publishing `EventTarget`, `Node`, `Element`, `CharacterData`, `Text`, `CDATASection`, `Document` and the
  `HTML*Element` interfaces. The DOM lane does that.
- Making instances. No constructor body changes.
- ECMA-262 built-ins. Their functions keep `wire_constructor_global` and their own sites.
- The attributes and operations of the interfaces. The helpers that install them stay as they are.

### §0.1 Decisions this plan starts from

These are settled. The plan quotes them and does not reopen them.

1. PM 1770 (architect ruling 2026-12-12, r2): "interface object を作って global に結ぶ場所は 1 つ。親・prototype との
   link・call の形・露出する realm はその入力で、site ごとの code にしない".
2. Same ruling: "同じ配線をしている既存の site は、性質で数えて一括で移す。古い配線との選択肢を残さない。Web IDL の規則を
   ECMA-262 の組込みに当てない".
3. Same ruling: "親が未登録の interface を根として扱わない。仮の親を入れない".
4. Same ruling: "機構は instance の生成に触れない". So there is no edge between this plan and R-JS or R-NAT. The
   ruling also says that "every user has its right parent" needs `EventTarget`, and that this plan must name that
   edge. §5.4 does.
5. PM 3549 (architect ruling 2026-12-25, r2): the order is {this mechanism, R-JS-2 → R-JS-3} → `EventTarget` →
   `Node` → `Element`. `EventTarget` is the only interface published before R-NAT.
6. PM 3550: `@@toStringTag` on every Web IDL interface prototype comes from this mechanism, from the name. No PR
   fixes single interfaces.

## §1. What is there today

- `install_ctor` in `vm/host/events.rs` makes a function, sets `prototype` and `constructor`, and defines the global.
  It does not set the function's parent, `length`, the class string or constants.
- Thin wrappers call it: `register_event_subclass`, `register_descendant`, `idb_install_interface`,
  `cache_install_interface`, `foreign_interface`, and `install_interface` in `vm/host/service_worker/mod.rs`.
- `css_interface` in `vm/host/cssom_sheet/grouping.rs` is a second installer. It sets both parent links and the
  class string. `wire_rect_constructor` in `vm/host/dom_rect.rs` is a third.
- The other sites repeat the property definitions inline.
- No interface object has an own `length`: `create_native_function_keyed` in `vm/shape_ops.rs` defines only `name`.
- A prototype is kept in a field of `VmInner`, named by hand in three more places: the struct, its initial value in
  `vm/init.rs`, and the `proto_roots` list in `vm/gc/collect.rs`.
- Realms and spec levels are `if` blocks around calls in `register_globals` (`vm/globals.rs`).

The order of the calls in `register_globals` is a hidden input as well: a site that needs a parent prototype panics
when it runs too early.

## §2. Invariants and where they meet

| | Invariant | Source |
|---|---|---|
| I | One interface object and one prototype per interface and realm. Existing wrappers and the binding see the same pair. | Web IDL §3.7.1, §3.7.3 |
| P | The function inherits from the parent's function and the prototype from the parent's prototype. | Web IDL §3.7.1 steps 2–3, §3.7.3 steps 3–5 |
| R | A realm has the interfaces exposed in it and no others. | Web IDL §3.3.7, §3.8 |
| C | With no constructor operation, call and construct both throw. With one, a call without `new` throws. | Web IDL §3.7.1 step 1 |
| A | Every property has the attributes, `length` and class string of the spec. | Web IDL §3.7.1, §3.7.3, §3.7.5, §3.8 |
| G | A legacy interface is there only when the engine mode admits its level. | CLAUDE.md, core/compat/deprecated |
| O | Everything a step needs exists when it runs, and everything made is rooted. | VM |
| V | Creating a VM stays cheap: every frame and every worker makes one. | VM |

Every pair, one line each:

| Pair | How the plan holds it |
|---|---|
| I × P | The parent is an `InterfaceId`, looked up in the pair table. It is never read back from a global name, which script can rewrite. |
| I × R | A pair is made once per VM, and a VM is one realm. A realm outside the declared set makes no pair. |
| I × C | The constructor steps find their own function by `InterfaceId`. The `HTMLElement` steps compare NewTarget with it. |
| I × A | `prototype` is { ¬W, ¬E, ¬C }, so the link to the pair is fixed. `constructor` and the global are { W, ¬E, C }: script may replace them, and the table does not change. |
| I × G | A gated interface has no pair, and code that makes its instances sits behind the same gate. |
| I × O | The table is the only home of the pair (from PR 3), and one loop roots it. |
| I × V | The table is a dense array indexed by `InterfaceId`. A lookup is an index. |
| P × R | The exposure set of a child is a subset of its parent's (§3.3.7), so a parent is always there. A test checks this over the table. |
| P × C | `super()` in a class that extends an interface goes through the function's own [[Construct]]. The parent link does not change admission. |
| P × A | The class string is on each prototype itself. No interface gets the string of its parent. |
| P × G | The gate of a parent must admit whenever the child's does. A test checks this in every engine mode. |
| P × O | Phase 1 makes all pairs in parent-first order before any member is added, so no hook can run before a parent exists. |
| P × V | One link per object, set when it is allocated. |
| R × C | The call shape is the same in every realm. |
| R × A | One set of attributes for every realm. Members exposed in fewer realms than their interface are the hook's work, as today. |
| R × G | Both are conditions on one row, evaluated in one function. No `if` stays around a call. |
| R × O | A row that is not exposed allocates nothing and leaves an empty table entry. |
| R × V | Correct exposure makes a worker cheaper: 34 fewer interfaces (§4.3). |
| C × A | `length` is 0 without a constructor operation, else the shortest constructor overload. It is declared beside the steps. |
| C × G | The engine mode decides whether the interface is there. It never changes a call shape. |
| C × O | The steps are a function pointer, so nothing has to be registered first. |
| C × V | The shape is a field that dispatch already reads. |
| A × G | None: attributes do not depend on the mode. |
| A × O | The class string and `length` come from the row, so they are written in phase 1. |
| A × V | The function's `length`, `name` and `prototype` share one shape for all interfaces. The class string is written first on the prototype, so that step shares one shape too. Its place among the keys is not visible, because symbols are listed after strings. |
| G × O | The mode is fixed before `register_globals` runs. |
| G × V | One comparison per row. |
| O × V | The collector is off while globals are registered (`gc_enabled` in `vm/init.rs`), so phase 1 needs no temporary roots. |

## §3. Spec coverage map

Seeded by `.claude/tools/webref coverage-map webidl 3.3.7 webidl 3.3.13 webidl 3.4.4 webidl 3.7.1 …`.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §2.2 Interfaces | qualified name | with and without a namespace | class string in the installer | ✓ | no |
| Web IDL §3.3.7 [Exposed] | exposed in a realm, step 1 | Window, dedicated worker, service worker | `exposed` in the declaration | ✓ (no shared worker realm exists) | no |
| Web IDL §3.3.13 [SecureContext] | exposed in a realm, step 2 | not gated today | none, stays with `#11-secure-context-window-interface-gating` | ✗ (§5.5) | no |
| Web IDL §3.4.4 [LegacyNamespace] | holder | the five `WebAssembly` interfaces | `holder` in the declaration | ✓ | no |
| Web IDL §3.4.11 [LegacyWindowAlias] | alias on Window | `DOMRect` and `URL` have one | none | ✗ (§7, new slot) | no |
| Web IDL §3.7.1 Interface object | 1 | no constructor operation; no NewTarget | `CallShape` | ✓ | yes |
| Web IDL §3.7.1 Interface object | 2–3 | root; parent | phase 1 | ✓ | no |
| Web IDL §3.7.1 Interface object | 4–6 | `length` 0, or the shortest overload | phase 1 | ✓ | no |
| Web IDL §3.7.1 Interface object | 11–12 | `prototype` attributes | phase 1 | ✓ | no |
| Web IDL §3.7.1 Interface object | 13–15 | constants; static members | phase 2; the member hook | ✓ constants, members as today | no |
| Web IDL §3.7.3 Interface prototype object | 3–5 | parent; `DOMException`; %Object.prototype% | phase 1 | ✓ | no |
| Web IDL §3.7.3 Interface prototype object | 9, 11 | immutable prototype; unscopables | none, the member hook's work | ✗ (not touched) | no |
| Web IDL §3.7.3 Interface prototype object | 12–14 | members, constants, `constructor` | phase 2 | ✓ | no |
| Web IDL §3.7.5 Constants | attributes | on function and prototype | `define_constants` (NEW) | ✓ | no |
| Web IDL §3.8 Platform objects implementing interfaces | define the global property references | interface; namespace holder | phase 2 | ✓ | no |
| Web IDL §3.11.1 Legacy callback interface object | 1–4 | `NodeFilter` | installer | ✓ | yes |
| Web IDL §3.14.1 DOMException custom bindings | prototype parent | %Error.prototype% | `Parent::ErrorPrototype` (NEW) | ✓ | no |
| ECMA-262 §7.2.4 IsConstructor | whole | interface with no constructor operation | `vm/construct_admission.rs` | ✓ | yes |
| ECMA-262 §10.3.4 CreateBuiltinFunction | `length`, `name`, prototype | as given by Web IDL | phase 1 | ✓ | no |

**Breadth**: K=2, M=19

**Split decision**: K is small and M is close to 20, and eight invariants meet. The work is split into the PRs of §6.

### §3.1 User-input touch audit

| Row | What script can do | Result |
|---|---|---|
| Web IDL §3.7.1 step 1 | Call or construct any interface object, extend it, bind it. | The same two checkpoints as today: `admit_construct` and `call_dispatch`. The refusal message does not change. |
| Web IDL §3.11.1 | Call `NodeFilter()`, or use `new NodeFilter()`. | Both throw a TypeError. Today the value is not a function, so both already throw with another message. |
| ECMA-262 §7.2.4 | `class X extends Crypto {}`, `customElements.define('a-b', Crypto)`, a species constructor. | §5.6. |
| Rewritten globals | `Event = null`, `delete globalThis.Blob`, a changed `Event.prototype.constructor`. | The installer runs before any script and never reads these names. |

## §4. Census

### §4.1 Property and command

The property: production code that makes a native function with a constructor call shape and links it to the
interface prototype object of a Web IDL interface.

```sh
git grep -nP '\b(create_constructable_function|create_constructor_only_function|create_illegal_constructor_function|install_ctor|install_interface|cache_install_interface|idb_install_interface|foreign_interface|register_descendant|register_event_subclass|css_interface|css_list_interface|wire_rect_constructor)\s*\(' \
  -- crates/script/elidex-js/src/vm | /usr/bin/grep -vE '/tests?(_|/|\.)|:\s*//|\bfn '
```

Take the interface name at each hit, leave out the helpers' own bodies and the ECMA-262 names (`Promise`, `Error`,
`Object`, `ArrayBuffer`, `Date`, `RegExp`, the typed arrays, the collections and the rest). The result is
**123 interfaces in 63 files** (verified 2026-12-26 with this command). By wiring: 43 inline, 17 calling `install_ctor` directly,
53 through its thin wrappers, 8 through `css_interface`, 2 through `wire_rect_constructor`.

Control: the test `vm/tests/tests_global_object_record.rs` lists every global name per realm. Its interface names and
the 118 interfaces of the census that sit on the global object are the same set. The other five are on
`WebAssembly`. The names only that test has are `CSS`, `console`, `WebAssembly` (namespaces) and `NodeFilter` (a
callback interface).

Realms today: a Window has 119 of them, a dedicated worker 90, a service worker 94. The IDL columns below come from
`webref idl`, one query for each interface.

Not in the property, and outside:

- The three error classes of `WebAssembly` (`vm/host/wasm/errors.rs`). They are not Web IDL interfaces. Their
  prototype's `constructor` is { ¬W, ¬E, ¬C }, which looks wrong too. The driver should file it.
- ECMA-262 constructors.

### §4.2 The table

"W D S" means Window, dedicated worker and service worker. "Secure" means the IDL says `[SecureContext]`.

| Interface | Site under `vm/` | Parent by IDL | Exposed by IDL | `length` by IDL | Realms today |
|---|---|---|---|---|---|
| AbortController | `host/abort.rs` | none | * | 0 | W D S |
| AbortSignal | `host/abort.rs` | EventTarget | * | 0, no constructor | W D S |
| Blob | `host/blob.rs` | none | (Window,Worker) | 0 | W D S |
| Cache | `host/cache/register.rs` | none | (Window,Worker), secure | 0, no constructor | W D S |
| CacheStorage | `host/cache/register.rs` | none | (Window,Worker), secure | 0, no constructor | W D S |
| CanvasRenderingContext2D | `host/canvas/mod.rs` | none | Window | 0, no constructor | W D S |
| ImageData | `host/canvas/mod.rs` | none | (Window,Worker) | 2 | W D S |
| Crypto | `host/crypto.rs` | none | (Window,Worker) | 0, no constructor | W D S |
| CryptoKey | `host/crypto_key.rs` | none | (Window,Worker), secure | 0, no constructor | W D S |
| CSSRuleList | `host/cssom_sheet.rs` | none | Window | 0, no constructor | W |
| CSSConditionRule | `host/cssom_sheet/grouping.rs` | CSSGroupingRule | Window | 0, no constructor | W |
| CSSGroupingRule | `host/cssom_sheet/grouping.rs` | CSSRule | Window | 0, no constructor | W |
| CSSMediaRule | `host/cssom_sheet/grouping.rs` | CSSConditionRule | Window | 0, no constructor | W |
| CSSRule | `host/cssom_sheet/grouping.rs` | none | Window | 0, no constructor | W |
| CSSStyleRule | `host/cssom_sheet/grouping.rs` | CSSGroupingRule | Window | 0, no constructor | W |
| CSSSupportsRule | `host/cssom_sheet/grouping.rs` | CSSConditionRule | Window | 0, no constructor | W |
| MediaList | `host/cssom_sheet/media.rs` | none | Window | 0, no constructor | W |
| HTMLElement | `host/custom_elements/html_element.rs` | Element | Window | 0 | W |
| CustomElementRegistry | `host/custom_elements/mod.rs` | none | Window | 0 | W |
| DOMException | `host/dom_exception.rs` | none | * | 0 | W D S |
| DOMParser | `host/dom_parser.rs` | none | Window | 0 | W |
| XMLSerializer | `host/dom_parser.rs` | none | Window | 0 | W |
| DOMRect | `host/dom_rect.rs` | DOMRectReadOnly | (Window,Worker) | 0 | W D S |
| DOMRectReadOnly | `host/dom_rect.rs` | none | (Window,Worker) | 0 | W D S |
| Selection | `host/dom_selection_proto.rs` | none | Window | 0, no constructor | W D S |
| EventSource | `host/event_source.rs` | EventTarget | (Window,Worker) | 1 | W D S |
| CustomEvent | `host/events.rs` | Event | * | 1 | W D S |
| Event | `host/events.rs` | none | * | 1 | W D S |
| AnimationEvent | `host/events_extras.rs` | Event | Window | 1 | W D S |
| CloseEvent | `host/events_extras.rs` | Event | (Window,Worker) | 1 | W D S |
| ErrorEvent | `host/events_extras.rs` | Event | * | 1 | W D S |
| HashChangeEvent | `host/events_extras.rs` | Event | Window | 1 | W D S |
| MediaQueryListEvent | `host/events_extras.rs` | Event | Window | 1 | W |
| PopStateEvent | `host/events_extras.rs` | Event | Window | 1 | W D S |
| PromiseRejectionEvent | `host/events_extras.rs` | Event | * | 2 | W D S |
| TransitionEvent | `host/events_extras.rs` | Event | Window | 1 | W D S |
| BeforeUnloadEvent | `host/events_misc.rs` | Event | Window | 0, no constructor | W D S |
| ClipboardEvent | `host/events_misc.rs` | Event | Window | 1 | W D S |
| CompositionEvent | `host/events_misc.rs` | UIEvent | Window | 1 | W D S |
| FormDataEvent | `host/events_misc.rs` | Event | Window | 2 | W D S |
| MessageEvent | `host/events_misc.rs` | Event | (Window,Worker,AudioWorklet) | 1 | W D S |
| PageTransitionEvent | `host/events_misc.rs` | Event | Window | 1 | W D S |
| ProgressEvent | `host/events_misc.rs` | Event | (Window,Worker) | 1 | W D S |
| SubmitEvent | `host/events_misc.rs` | Event | Window | 1 | W D S |
| ToggleEvent | `host/events_misc.rs` | Event | Window | 1 | W D S |
| WheelEvent | `host/events_misc.rs` | MouseEvent | Window | 1 | W D S |
| DataTransferItem | `host/events_modern/data_transfer/item.rs` | none | Window | 0, no constructor | W D S |
| DataTransferItemList | `host/events_modern/data_transfer/item_list.rs` | none | Window | 0, no constructor | W D S |
| DataTransfer | `host/events_modern/data_transfer/mod.rs` | none | Window | 0 | W D S |
| DragEvent | `host/events_modern/drag.rs` | MouseEvent | Window | 1 | W D S |
| PointerEvent | `host/events_modern/pointer.rs` | MouseEvent | Window | 1 | W D S |
| Touch | `host/events_modern/touch.rs` | none | Window | 1 | W D S |
| TouchEvent | `host/events_modern/touch.rs` | UIEvent | Window | 1 | W D S |
| TouchList | `host/events_modern/touch.rs` | none | Window | 0, no constructor | W D S |
| FocusEvent | `host/events_ui.rs` | UIEvent | Window | 1 | W D S |
| InputEvent | `host/events_ui.rs` | UIEvent | Window | 1 | W D S |
| KeyboardEvent | `host/events_ui.rs` | UIEvent | Window | 1 | W D S |
| MouseEvent | `host/events_ui.rs` | UIEvent | Window | 1 | W D S |
| UIEvent | `host/events_ui.rs` | Event | Window | 1 | W D S |
| File | `host/file.rs` | Blob | (Window,Worker) | 2 | W D S |
| FileList | `host/file_list.rs` | none | (Window,Worker) | 0, no constructor | W D S |
| FileReader | `host/file_reader.rs` | EventTarget | (Window,Worker) | 0 | W D S |
| MathMLElement | `host/foreign_elements.rs` | Element | Window | 0, no constructor | W |
| SVGAElement | `host/foreign_elements.rs` | SVGGraphicsElement | Window | 0, no constructor | W |
| SVGElement | `host/foreign_elements.rs` | Element | Window | 0, no constructor | W |
| SVGGraphicsElement | `host/foreign_elements.rs` | SVGElement | Window | 0, no constructor | W |
| SVGScriptElement | `host/foreign_elements.rs` | SVGElement | Window | 0, no constructor | W |
| SVGStyleElement | `host/foreign_elements.rs` | SVGElement | Window | 0, no constructor | W |
| FormData | `host/form_data.rs` | none | (Window,Worker) | 0 | W D S |
| Headers | `host/headers/mod.rs` | none | (Window,Worker) | 0 | W D S |
| IDBCursor | `host/indexeddb/register.rs` | none | (Window,Worker) | 0, no constructor | W D S |
| IDBCursorWithValue | `host/indexeddb/register.rs` | IDBCursor | (Window,Worker) | 0, no constructor | W D S |
| IDBDatabase | `host/indexeddb/register.rs` | EventTarget | (Window,Worker) | 0, no constructor | W D S |
| IDBFactory | `host/indexeddb/register.rs` | none | (Window,Worker) | 0, no constructor | W D S |
| IDBIndex | `host/indexeddb/register.rs` | none | (Window,Worker) | 0, no constructor | W D S |
| IDBKeyRange | `host/indexeddb/register.rs` | none | (Window,Worker) | 0, no constructor | W D S |
| IDBObjectStore | `host/indexeddb/register.rs` | none | (Window,Worker) | 0, no constructor | W D S |
| IDBOpenDBRequest | `host/indexeddb/register.rs` | IDBRequest | (Window,Worker) | 0, no constructor | W D S |
| IDBRecord | `host/indexeddb/register.rs` | none | (Window,Worker) | 0, no constructor | W D S |
| IDBRequest | `host/indexeddb/register.rs` | EventTarget | (Window,Worker) | 0, no constructor | W D S |
| IDBTransaction | `host/indexeddb/register.rs` | EventTarget | (Window,Worker) | 0, no constructor | W D S |
| IDBVersionChangeEvent | `host/indexeddb/register.rs` | Event | (Window,Worker) | 1 | W D S |
| IntersectionObserver | `host/intersection_observer.rs` | none | Window | 1 | W D S |
| MediaQueryList | `host/media_query.rs` | EventTarget | Window | 0, no constructor | W |
| MutationObserver | `host/mutation_observer.rs` | none | Window | 1 | W D S |
| NodeIterator | `host/node_iterator_proto.rs` | none | Window | 0, no constructor | W D S |
| OffscreenCanvas | `host/offscreen_canvas/mod.rs` | EventTarget | (Window,Worker) | 2 | W D S |
| OffscreenCanvasRenderingContext2D | `host/offscreen_canvas/mod.rs` | none | (Window,Worker) | 0, no constructor | W D S |
| Range | `host/range_proto.rs` | NodeRange | Window | 0 | W D S |
| ReadableStream | `host/readable_stream/mod.rs` | none | * | 0 | W D S |
| ReadableStreamDefaultController | `host/readable_stream/mod.rs` | none | * | 0, no constructor | W D S |
| ReadableStreamDefaultReader | `host/readable_stream/reader.rs` | none | * | 1 | W D S |
| ByteLengthQueuingStrategy | `host/readable_stream/strategies.rs` | none | * | 1 | W D S |
| CountQueuingStrategy | `host/readable_stream/strategies.rs` | none | * | 1 | W D S |
| Request | `host/request_response/mod.rs` | none | (Window,Worker) | 1 | W D S |
| Response | `host/request_response/mod.rs` | none | (Window,Worker) | 0 | W D S |
| ResizeObserver | `host/resize_observer.rs` | none | (Window) | 1 | W D S |
| Screen | `host/screen.rs` | none | Window | 0, no constructor | W |
| Client | `host/service_worker/clients.rs` | none | ServiceWorker | 0, no constructor | S |
| Clients | `host/service_worker/clients.rs` | none | ServiceWorker | 0, no constructor | S |
| ServiceWorkerContainer | `host/service_worker/container.rs` | EventTarget | (Window,Worker), secure | 0, no constructor | W |
| ExtendableEvent | `host/service_worker/event.rs` | Event | ServiceWorker | 1 | S |
| FetchEvent | `host/service_worker/event.rs` | ExtendableEvent | ServiceWorker | 2 | S |
| ServiceWorkerRegistration | `host/service_worker/registration.rs` | EventTarget | (Window,Worker), secure | 0, no constructor | W |
| ServiceWorker | `host/service_worker/worker.rs` | EventTarget | (Window,Worker), secure | 0, no constructor | W |
| StaticRange | `host/static_range_proto.rs` | NodeRange | Window | 1 | W D S |
| Storage | `host/storage.rs` | none | Window | 0, no constructor | W |
| StorageEvent | `host/storage_event.rs` | Event | Window | 1 | W |
| SubtleCrypto | `host/subtle_crypto/mod.rs` | none | (Window,Worker), secure | 0, no constructor | W D S |
| SVGAnimatedString | `host/svg_animated_string.rs` | none | Window | 0, no constructor | W |
| TextDecoder | `host/text_encoding.rs` | none | * | 0 | W D S |
| TextEncoder | `host/text_encoding.rs` | none | * | 0 | W D S |
| TreeWalker | `host/tree_walker_proto.rs` | none | Window | 0, no constructor | W D S |
| URL | `host/url/mod.rs` | none | * | 1 | W D S |
| URLSearchParams | `host/url_search_params.rs` | none | * | 0 | W D S |
| VisualViewport | `host/visual_viewport.rs` | EventTarget | Window | 0, no constructor | W |
| Global | `host/wasm/namespace.rs` | none | * | 1 | on `WebAssembly` |
| Instance | `host/wasm/namespace.rs` | none | * | 1 | on `WebAssembly` |
| Memory | `host/wasm/namespace.rs` | none | * | 1 | on `WebAssembly` |
| Module | `host/wasm/namespace.rs` | none | * | 1 | on `WebAssembly` |
| Table | `host/wasm/namespace.rs` | none | * | 1 | on `WebAssembly` |
| WebSocket | `host/websocket.rs` | EventTarget | (Window,Worker) | 1 | W D S |
| Worker | `host/worker.rs` | EventTarget | (Window,DedicatedWorker,SharedWorker) | 1 | W |

Call shape today follows the IDL (a constructor where the IDL has one, else "Illegal constructor") with two
exceptions. `CustomElementRegistry` and `IDBVersionChangeEvent` have constructors in the IDL, and the VM refuses them
(`#11-shadow-scoped-custom-element-registry`, `#11-idbversionchangeevent-constructor`). Spec level: `Storage` and
`StorageEvent` are legacy and gated by `web_storage_spec_level()`. All others are modern.

### §4.3 What differs from the spec today

| # | Difference | Which | Behaviour change |
|---|---|---|---|
| D1 | The function has no own `length`. | all 123 | B1 |
| D2 | The prototype has no class string. | all but the 8 CSSOM ones, `DOMException` and `IDBRecord` (113) | B2 |
| D3 | The function's parent is %Function.prototype% though the parent interface is there. | 34: the `Event` descendants (31), `File`, `IDBOpenDBRequest`, `IDBCursorWithValue` | B3 |
| D4 | The prototype's parent is %Object.prototype% instead of `EventTarget.prototype`. | `ServiceWorker`, `ServiceWorkerRegistration`, `ServiceWorkerContainer` | B4 |
| D5 | Constants are configurable. | `Range`, `WheelEvent`, `NodeFilter` | B5 |
| D6 | Constants are not enumerable. | `WebSocket`, `EventSource`, `FileReader` | B5 |
| D7 | Constants are missing. | `Event` (4), `KeyboardEvent` (4), `DOMException` (25), and those `CSSRule` declares for rule kinds the VM lacks | B6 |
| D8 | The prototype's `constructor` is { ¬W, ¬E, ¬C }. | the five `WebAssembly` interfaces | B7 |
| D9 | `NodeFilter` is an ordinary object, not a function. | `NodeFilter` | B8 |
| D10 | An interface with no constructor operation is not a constructor for IsConstructor. | every "no constructor" row | B9 |
| D11 | A Window-only interface is there in workers. | 34, and `NodeFilter` | B10 |
| D12 | An interface exposed in workers is missing there. | `Worker` (dedicated worker), the three of D4 (both) | none, §5.5 |
| D13 | The parent does not exist in the VM or is not published. | 19, §5.4 | none here |

The three interfaces of D4 already count as event targets in `ObjectKind::is_non_node_event_target`, so only the
prototype link is missing for `addEventListener` to work on them.

### §4.4 Prototypes without an interface object

The VM also has prototypes for interfaces it does not publish: `EventTarget`, `Node`, `CharacterData`, `Text`,
`CDATASection`, `DocumentType`, `Element`, `Document`, `DocumentFragment`, `ShadowRoot`, `Attr`, `NamedNodeMap`,
`HTMLCollection`, `NodeList`, `HTMLOptionsCollection`, `HTMLFormControlsCollection`, `DOMTokenList`, `DOMStringMap`,
`ValidityState`, `CSSStyleSheet`, `StyleSheetList`, `CSSStyleDeclaration`, `Window`, the two worker scope prototypes,
and 55 `HTML*Element` prototypes. `vm/mod.rs` has 228 fields named `*_prototype`, and 193 of them belong to Web IDL
interfaces. Of these prototypes only `Text` and `CDATASection` have a class string.

## §5. The mechanism

### §5.1 The declaration

```rust
// vm/interfaces/mod.rs (new directory)
pub(in crate::vm) struct InterfaceDecl {
    name: &'static str,                  // the identifier in the IDL
    parent: Parent,
    object: InterfaceObject,
    exposed: Realms,                     // what the IDL says
    holder: Holder,                      // Global, or Namespace("WebAssembly")
    level: Level,                        // WebApi(..) or Dom(..), read from the family's source
    constants: &'static [(&'static str, f64)],
    members: fn(&mut VmInner, InterfacePair),
    open: &'static [Open],               // known differences from the IDL, each with its slot
}
enum Parent { Root, Interface(InterfaceId), ErrorPrototype }
enum InterfaceObject {
    Constructor { steps: NativeFn, length: u8 },
    NoConstructor,
}
```

- A declaration sits in the file that has the interface's members, under `vm/host/`. One macro in
  `vm/interfaces/table.rs` lists all declarations in parent-first order. It produces the `InterfaceId` enum and the
  static array. A declaration that is not listed is an unused constant, and the build reports it.
- This is static dispatch for built-ins, as "Plugin-first" asks. There is no runtime registration, because nothing
  would use it.
- `Open` is how a known difference is written down. It always names a slot. The kinds are:
  - `Unpublished { realms, slot }`: the prototype exists, the function and the binding do not.
  - `Overexposed { realms, slot }`: installed in a realm where the IDL does not expose it.
  - `ConstructorRefused { slot }`: the IDL has a constructor operation and the VM refuses it.
  - `ParentMissing { name, slot }`: the IDL parent has no declaration at all.

Where the interface goes is computed from `exposed` and `open`. A site does not decide it.

New symbols in this section are `InterfaceDecl` (NEW), `InterfaceId` (NEW), `InterfacePair` (NEW), `Parent` (NEW),
`InterfaceObject` (NEW), `Holder` (NEW), `Realms` (NEW), `Open` (NEW) and `Level` (NEW).

### §5.2 Installing

`install_interfaces` (NEW) runs once in `register_globals`, at the place where `register_event_target_prototype` is
called today. By then the ECMA-262 intrinsics exist, %Error.prototype% among them.

**Phase 1** walks the table in order. For each row that this realm and mode have, it allocates the prototype with its
parent and the class string, and the function with its parent, `length`, `name` and `prototype`. It stores the pair.

**Phase 2** walks the table again. For each pair it calls `members` (attributes, operations, static members), then
writes the constants on both objects, then `constructor`, then the binding on the global object or the namespace. The
constants go through `define_constants` (NEW), the only writer of Web IDL constants.

A hook can use any other pair, since phase 1 is finished. So the hidden call order of §1 is gone. The objects that
exist once per global (`crypto`, `caches`, `indexedDB`, `navigator`, the `WebAssembly` namespace object) are not
interface objects. Their functions stay, and run after the installer. The namespace object is allocated before it.

`NodeFilter` is a callback interface. It has no prototype and no members, so it is not an `InterfaceDecl`. The
installer makes its function in a separate step (§3.11.1) that uses the same `define_constants`.

### §5.3 Where the pair lives

From PR 3, one table in `VmInner` holds every pair, indexed by `InterfaceId`. Code that reads
`self.headers_prototype` today reads `self.interface(InterfaceId::Headers).prototype`. The 193 fields go away, and so
do their rows in `vm/init.rs` and `vm/gc/collect.rs`. One loop marks the table. Then publishing an interface needs no
edit outside its declaration and the list.

Check against the side-store rule of CLAUDE.md: a pair is a fact about a realm and not about an entity, and it holds
`ObjectId`s of one VM. It is not a candidate for a component. The table is not cleared on unbind, because its lifetime
is the realm's.

Until PR 3 the pairs are local to the installer's run, and the hooks set the fields as today. So there is never a
second lasting home for the same value.

### §5.4 Parents that are not there yet

Three parents have a prototype and no function: `EventTarget`, `Node`, `Element`. They are declared with
`Unpublished`. A child of such a parent gets the right prototype parent. Its function stays on %Function.prototype%,
as today, because there is no function to inherit from. No stand-in is made. The installer computes this from the
parent's row, so when the owner removes `Unpublished` from `EventTarget`, all its children are linked in the same PR.

`NodeRange` has no row, so `Range` and `StaticRange` carry `ParentMissing`.

The open set is exactly these 19:

| Missing parent | Interfaces | Closed by |
|---|---|---|
| `EventTarget` | `AbortSignal`, `EventSource`, `FileReader`, `IDBDatabase`, `IDBRequest`, `IDBTransaction`, `MediaQueryList`, `OffscreenCanvas`, `ServiceWorker`, `ServiceWorkerContainer`, `ServiceWorkerRegistration`, `VisualViewport`, `WebSocket`, `Worker` (14) | `#11-eventtarget-constructor` (DOM) |
| `Element` | `HTMLElement`, `MathMLElement`, `SVGElement` (3) | `#11-dom-interface-objects-exposure` (DOM) |
| `NodeRange` | `Range`, `StaticRange` (2) | `#11-range-interface-prototype-chain` (L3) |

**The edge that the ruling asks for**: "every user has its right parent" is not closed by this plan. It closes when
`EventTarget`, `Element` and `NodeRange` are there. A test computes the open set from the table and compares it with
these 19 names, so nobody can add to it or close part of it unseen.

### §5.5 Realms and secure contexts

`exposed` holds what the IDL says. PRs 2 to 5 keep today's behaviour with `Overexposed` rows that name
`#11-worker-scope-exposes-window-only-interfaces`. PR 6 removes those rows. The four interfaces of D12 stay open:
`Worker` in a dedicated worker with `#11-nested-dedicated-worker`, and the service worker ones with a new slot (§7).
They need behaviour behind them and not only a binding.

`[SecureContext]` applies to seven interfaces here: `Cache`, `CacheStorage`, `CryptoKey`, `SubtleCrypto` and the three
of D4. The VM knows this at creation for a worker. For a Window it does not: the answer comes from the document, which
is bound later. The plan does not add a field that nothing reads. `#11-secure-context-window-interface-gating` adds it
together with its use (question 5).

### §5.6 IsConstructor

Web IDL makes every interface object with steps that throw when it is constructed, and says it throws "both as a
function and as a constructor". So it has [[Construct]], and IsConstructor is true. The VM answers false.

The change is in `vm/construct_admission.rs`: `is_constructor` also accepts `IllegalConstructorNative`.
`admit_construct` still refuses it with the same message, and `call_dispatch` refuses it in every mode. So every path
that asks `is_constructor` and then constructs still ends in "Illegal constructor".

What script sees: `class X extends Crypto {}` is defined and `new X()` throws. `customElements.define('a-b', Crypto)`
no longer fails at the IsConstructor step. This does not depend on the installer. It must land before `Node` and
`Element` are published, so that `class X extends Node {}` can be defined.

## §6. PRs

Eight invariants meet, so this is a program of small PRs and not one PR ("Edge-dense work" in CLAUDE.md). Moves and
behaviour changes are never in the same PR.

| PR | Content | Behaviour | Files of other lanes |
|---|---|---|---|
| 1 | A test that records, for each realm, every interface object and prototype on the global object and `WebAssembly`: own keys with attributes, both parents, `length`, class string, constants. | none | none |
| 2 | The mechanism, and all 123 interfaces moved to it. `install_ctor`, its wrappers, `css_interface` and `wire_rect_constructor` are deleted. `create_illegal_constructor_function` becomes private to the installer. | none, but see the note on key order | DOM (`events*.rs`, `events_modern/`), CS (`headers/`, `request_response/`, `cache/`, `readable_stream/`), CI/tools (`indexeddb/`), L3 (`range_proto.rs`, `static_range_proto.rs`, `custom_elements/`, `foreign_elements.rs`, `cssom_sheet/`) |
| 3 | The unpublished prototypes of §4.4 get rows. The pair table replaces the 193 fields and their hand-written roots. | none | nearly every file under `vm/host/`, one expression at a time |
| 4 | `length`, class strings, function parents, the service worker prototypes, `constructor` on `WebAssembly` (B1–B4, B7) | yes | none, the change is in the installer and in rows |
| 5 | Constants and `NodeFilter` (B5, B6, B8) | yes | rows in DOM, CS and L3 files |
| 6 | Window-only interfaces leave workers (B10) | yes | L3 agrees first (question 3) |
| 7 | IsConstructor (B9) | yes | none |

**Order.** 1 → 2 → 3 → 4 → 5, then 6. PR 7 depends on nothing and can land at any time. For the DOM lane,
`EventTarget` can start after PR 4. Until then its function and children would lack the spec form.

**Why PR 2 is one PR.** The ruling says the sites move together and no choice stays. A move per family leaves two ways
until the last family lands, in every lane's files. The diff is wide but each site has the same shape, and PR 1's test
proves that nothing changed. One commit per family keeps it readable. Question 2 asks the architect to confirm.

**What PR 2 does not switch on.** In PR 2 the installer writes only what the sites write today. The class strings,
function parents and constants that a few sites already write stay in their hooks. PRs 4 and 5 delete them there and
write them centrally for all rows.

**Key order.** In PR 2, `constructor` comes after the members on every prototype (§3.7.3 step 14), and the globals are
defined in table order. Script can see this with `Object.getOwnPropertyNames`. PR 1's test compares sorted keys, so it
does not show this. It is the one visible effect of PR 2, and it follows the spec's order.

**Not blocking other lanes.** Both move PRs (2 and 3) edit files that the DOM, CS and CI/tools lanes changed in the last days. The driver asks the
PM for a slot between their landings, cuts the branch that day, and tells the lanes when it starts. A lane that adds
an interface before PR 2 uses the old helper, and PR 2 moves it. After PR 2 the old helper does not exist, so the
build stops such a branch and points at the new way.

**Files over 1,000 lines.** PR 2 leaves `vm/globals.rs` (984) smaller. PR 3 only deletes rows from the flat field
lists in `vm/mod.rs` (2,793) and `vm/gc/collect.rs` (1,581), and `vm/init.rs` (936) shrinks too. `vm/well_known.rs`
(1,608) is a flat name table and loses the names nobody reads. No split is needed first. The driver confirms this for
each PR against the tree of that day.

## §7. Slots

| Slot | This plan | Why, and what to write in the ledger |
|---|---|---|
| `#11-dom-interface-objects-exposure` | partly | The mechanism lands here. The interfaces are published by the DOM lane. After PR 3 publishing one means changing its row. |
| `#11-window-platform-object-rigor-engine-wide` | untouched | See §7.1. |
| `#11-webidl-interface-object-isconstructor` | closed by PR 7 | §5.6 settles the reading. |
| `#11-worker-scope-exposes-window-only-interfaces` | partly, by PR 6 | The interfaces leave workers. The cause that the slot names, a worker VM bound to an internal document, stays with L3. |
| `#11-vm-webidl-constants-configurable` | closed by PR 5 | Constants become data with one writer. The ledger gives the writing to CS. Move it to VM P4, and tell CS not to start, or the same lines are written twice. Move the date from 2026-12-26 to PR 5's. |
| `#11-webidl-operations-not-enumerable` | untouched | Operations are installed by the member helpers, which the hooks go on using. Owner stays DOM. |
| `#11-range-interface-prototype-chain` | untouched, but smaller | It becomes two new rows (`AbstractRange`, `NodeRange`), a new parent for two rows, and moved members. Better after PR 2. If L3 goes first, PR 2 moves the result. |
| `#11-html-unknown-element-interface` | untouched | A new row, and a choice of prototype when the wrapper is made. The second part is instance creation. |
| `#11-htmlframesetelement-interface` | untouched | As above. It is a compat interface, so its row has a legacy level. |
| `#11-navigator-interface-object-branding` | partly | The missing interfaces become rows. The brand checks of their members are separate. |
| `#11-eventtarget-constructor` | untouched | The DOM lane removes `Unpublished` and adds the steps. 14 children link in that PR (§5.4). |
| `#11-ce-registry-get-name` | untouched | A missing operation, in the member hook. |
| `#11-builtin-ctor-length-uniform` | untouched | It is about ECMA-262 constructors. |
| `#11-interface-ctor-prototype-wiring-convergence` | closed by PR 2 | The same defect under an older name. |

New slots to register (the PM decides):

- `#11-service-worker-interfaces-in-workers` (NEW): `ServiceWorker`, `ServiceWorkerContainer` and
  `ServiceWorkerRegistration` are `Exposed=(Window,Worker)`, and workers do not have them.
- `#11-webidl-legacy-window-alias` (NEW): `DOMRect` and `URL` have a `[LegacyWindowAlias]` (Web IDL §3.4.11) that the
  VM does not define. It is a legacy name, so it belongs behind the compat gate.

### §7.1 `#11-window-platform-object-rigor-engine-wide` (date 2026-12-31)

The slot is about attributes of `Window`: `[Replaceable]` ones that do not give way to a value, and `customElements`
as a data property. An attribute of the global object is a member. It is not an interface object, and this mechanism
does not install it. So the slot is outside, and finishing this plan does not close it.

It overlaps `#11-webidl-global-interface-members-own` (owner L3, 2027-03-31), which already says that the own
accessors and the `[Replaceable]` setter must come together. Proposal: extend, with that slot as the receiver. Text:

> **Extended (2026-12-26, VM P4, installer plan §7.1)**: not covered by the interface object installer, which installs
> interface objects and not members of the global object. Receiver: `#11-webidl-global-interface-members-own`, because
> `[Replaceable]` and own accessors must land together (Web IDL §3.7.6). `customElements` as an accessor is part of
> that work. Re-eval-date 2027-03-31.

Closing it as a duplicate would be possible too, but then the `customElements` part has to be copied first.

## §8. Behaviour changes and their tests

Each is a correction against the spec. "Red" means the test fails at `d06a89358` by reading the code. Nobody has run
it yet. Tests over the table loop over the declarations and do not hold a copy of the list.

| # | Change | Spec | Test | PR |
|---|---|---|---|---|
| B1 | Every interface object has an own `length`, { ¬W, ¬E, C }. | §3.7.1 steps 4–6 | Every row: the value declared, and the attributes. Fixed samples: `Event` 1, `File` 2, `Blob` 0, `Crypto` 0. Red. | 4 |
| B2 | Every prototype has its class string, { ¬W, ¬E, C }, unpublished ones too. | §3.7.3 | Every row: the tag is the qualified name. Samples: `Object.prototype.toString.call(new Headers())` is `[object Headers]`; an element from the parser; `WebAssembly.Module`. Red. | 4 |
| B3 | The function inherits from its parent's function. | §3.7.1 steps 2–3 | Every row with a published parent. Samples: `MouseEvent` → `UIEvent` → `Event`, `File` → `Blob`. Red. | 4 |
| B4 | The three service worker prototypes inherit from `EventTarget.prototype`. | §3.7.3 step 3 | Prototype identity, and `navigator.serviceWorker.addEventListener` receives an event. Red. | 4 |
| B5 | Constants are { ¬W, E, ¬C } on both objects. | §3.7.5 | Every constant of every row; `delete WheelEvent.DOM_DELTA_PIXEL` is false. Red. | 5 |
| B6 | The missing constants of `Event`, `KeyboardEvent`, `DOMException` and `CSSRule` are there. | §3.7.1 step 13, §3.7.3 step 13 | `Event.AT_TARGET` is 2, `DOMException.INDEX_SIZE_ERR` is 1, and the same on the prototypes. Red. | 5 |
| B7 | `constructor` on the `WebAssembly` prototypes is { W, ¬E, C }. | §3.7.3 step 14 | Every row. Red for five. | 4 |
| B8 | `NodeFilter` is a function that throws a TypeError. | §3.11.1 | `typeof NodeFilter`, `length` 0, call and `new` throw, no `prototype`. Red. | 5 |
| B9 | An interface without a constructor operation is a constructor for IsConstructor. | §3.7.1; ECMA-262 §7.2.4 | Every such row: `class X extends I {}` is defined, and `new X()`, `new I()` and `I()` throw. Red for the first. | 7 |
| B10 | The 34 Window-only interfaces and `NodeFilter` are absent in both kinds of worker. | §3.3.7, §3.8 | The worker lists of `tests_global_object_record.rs` lose `WINDOW_ONLY_ALSO_IN_WORKERS`. Red. | 6 |

A page can notice B2 when it compares `Object.prototype.toString` with `[object Object]`, and B10 when a worker uses
`typeof Range` as a feature test. Both follow the spec.

## §9. Acceptance

**Table tests** (in every realm and engine mode):

1. A row's parent comes before it. The exposure set of a child is a subset of its parent's, and the parent's gate
   admits whenever the child's does.
2. The function's `prototype` is the row's prototype, and that prototype's `constructor` is the function.
3. Both parent links are those of the row's parent. Where the parent is not published, the pair is in the open set.
4. The open set is the 19 names of §5.4. The set of every `Open` entry equals a list in the test, with slots. This is
   the one hand-written list, and its purpose is that a change to it is seen in review.
5. Every function on the global object or on `WebAssembly` that has an own `prototype` is in the table or in the
   test's list of ECMA-262 names. This is what finds a new site that wires by hand.
6. After a collection with every global deleted, each pair in the table is still alive.

**Checking the declarations against the IDL.** The table tests cannot find a wrong declaration. In PRs 2 and 3 the
driver compares name, parent, exposure, `length` and constants of every row with `webref idl`, by script, and puts the
output in the PR. It is not a CI step, since it needs the network.

**Each move PR**: the test of PR 1 passes without a change.

**Cost of creating a VM.** A release test binary creates 200 VMs of each kind of scope and drops them. Instructions
come from `/usr/bin/time -l` (three runs, median). Time is the median of 11 runs, alternating with the base. Limits
against the base of the same PR:

| PR | Instructions | Time |
|---|---|---|
| 2, 3 | 1.01 | 1.02 |
| 4, 5 together | 1.03 | 1.03 |
| 6 | 1.00 in workers | 1.00 in workers |

PR 4 adds at most one property to a prototype and one to a function for each row, so a larger rise means a shape is
copied for every row. Look there first. The base has not been measured. If its noise is larger than a limit, the PR
says so and raises the number of runs, not the limit.

## §10. Questions for the architect

**1. Where do the declarations live?**

- (a) All in the VM (`vm/interfaces/` and `vm/host/`), with the spec levels read from the existing functions in
  `elidex-script-session`.
- (b) The parts that do not need the engine (name, parent, realms, level, constants) in `elidex-plugin` or
  `elidex-script-session`, and the function pointers in the VM.

ECS-native: no side, nothing here belongs to an entity. Layering mandate: prototype install is what `vm/host/` is for,
so (a). Plugin-first: static tables for built-ins, both. ScriptSession as the sole boundary: no DOM operation is
involved, both. One issue, one way: a row split over two crates has two places to edit, so (a). Ideal over pragmatic:
(b) pays when a second script engine or Wasm reads the table, and none does.
**Recommendation: (a).**

**2. Is the move one PR, or one per family?**

- (a) One PR for all 123.
- (b) One per family, with a count of old call sites that may only fall.

One issue, one way: (a), and the ruling's "一括で移す" says the same. Edge-dense work: small PRs, so (b), but the move
changes no behaviour and PR 1 checks that. Not blocking lanes: (a) blocks once and briefly, (b) several times.
**Recommendation: (a).**

**3. Does this plan correct the realms, or does L3's work on `HostData::bind`?**

- (a) This plan, in PR 6, for the interface objects only. L3 keeps the cause.
- (b) This plan only records the exposure, and L3 removes the `Overexposed` rows.

Security by structure: script in a worker loses `new Range()`, one way to the internal document, so (a) helps sooner.
It does not remove the document. TODO 先送り禁止: (a). One issue, one way: exposure is an input of the mechanism, so
(a). Against (a): L3 has this in its plan, and its date is 2026-12-26.
**Recommendation: (a), after L3 agrees.** The prototypes stay in workers until L3 is done, because wrappers of the
internal document may still need them.

**4. Does the pair table replace the 193 fields?**

- (a) Yes, in PR 3.
- (b) No. The declaration names the field to fill.

ECS-native, side-store rule: identity handles of one VM, allowed in both. One issue, one way: (b) keeps four places to
edit for each interface, so (a). Security by structure: with (b) a forgotten root is a use after free, and only a
source check stands against it, so (a). Cost: about 500 uses change by one expression, in almost every host file.
**Recommendation: (a).**

**5. `[SecureContext]` on interfaces.**

- (a) Leave it to `#11-secure-context-window-interface-gating`. It adds the field and the condition together.
- (b) Gate in workers now, and leave Windows open.
- (c) Decide the secure context of a Window before its VM is made, and gate everywhere.

Spec: only (c) is right, because a global has these properties or not from the start. Secure by default: (c). Design
discipline: (a) adds no field without a reader. One issue, one way: (b) makes two answers. (c) changes how a document
gets its VM, which is outside this plan.
**Recommendation: (a) here, with (c) as the shape that slot should take.**

**6. Who writes the rows of the unpublished prototypes?**

- (a) This plan, in PR 3, with `Unpublished`.
- (b) Each owner, when it publishes the interface.

PM 3550 wants the class string on every prototype from the mechanism, so (a). One issue, one way: with (b) about 80
prototypes stay on the old way for months, so (a). The ruling on parents: with (a), "not published" is written down
and tested, so it is not taken for a root.
**Recommendation: (a).**

## §11. Not checked

- Nothing was built or run. Every "red" in §8 and every "no change" in §6 comes from reading.
- The cost of creating a VM today has not been measured.
- The IDL columns are from `webref idl` by script (parent, exposure, constructor arguments). The arguments were
  counted by the script and only a few rows were compared by eye.
- The IDL of the unpublished prototypes of §4.4 was not queried one by one.
- Whether each constant the VM has carries the right value, and the full list `CSSRule` should have.
- Existing tests that would change were searched by text only. `tests_global_object_record.rs` changes in PR 6
  and `tests_construct_isconstructor.rs` in PR 7. Others may too.
- Whether code in worker VMs needs the prototypes of Window-only interfaces (PR 6 keeps them).
- The no-`engine` build. It only has the `EventTarget` prototype, whose removal belongs to
  `#11-elidex-js-no-default-features-support`.
