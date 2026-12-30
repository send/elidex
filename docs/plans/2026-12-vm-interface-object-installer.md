# One mechanism for Web IDL interface objects in the VM

Owner: VM P4. Go: PM 3656. Base: `5859c86b2`. Tier: (1), product code. This is an umbrella plan: it fixes the
mechanism, the census and the order of the PRs. Each PR in §6 gets its own short plan and its own review.
Structure review: PASS (architect, 2026-12-26, r1 at `5a8a1996e`; r2 and r3 for the shared identity and the final form
of the table; PM 3667, 3707, 3710). §10 has the decisions of r1.
Revised 2026-12-30 on `a30be9f5e`, after PR 1 (#1595), PR 7 (#1582) and the publication of five interfaces by the DOM
lane: `EventTarget` (#1600), `Node` (#1624), `Element` (#1626), `DocumentFragment` (#1628) and `ShadowRoot` (#1629).

**Order.** All edges are here, and no other section repeats them:

- PR 1 → PR 2 → PR 3 → PR 4 → PR 5 → PR 6. PR 7 depends on none of them. PR 1 and PR 7 have landed.
- The lane takes this program after C2 of the unbind program and `#11-vm-global-store-rechecks-declarative-record`
  (PM 3667), and before R-JS-2 → R-JS-3 (PM 3656). This is the PM's order and no dependency (§0.1 item 4).
- `EventTarget`, `Node`, `Element`, `DocumentFragment` and `ShadowRoot` were published before PR 2 with the helpers of
  today (architect ruling 2026-12-29, r2; PM 4445). PR 2 moves them like every other site (§5.4).
- PR 2 and PR 7 → the publication, by rows, of `CharacterData`, `DocumentType`, `NodeList`, `NamedNodeMap`,
  `DOMTokenList`, `DOMStringMap`, `ValidityState`, `StyleSheetList`, `CSSStyleDeclaration` and the `HTML*Element`
  interfaces. `CharacterData` and `DocumentType` come after `Node`, which is there.
- R-NAT → the publication of `Document`, `Text`, `CDATASection` and `CSSStyleSheet`, unless a ruling makes an
  exception for one of them.
- PR 2 → PR 3 → PR-1 of L3's brand-check program (PM 3696). If L3 is ready first, §5.7 says what its
  PR-1 brings.
- PR 2 and S2a-2 of the serialized-value plan (CI/tools) have no order. The first adds the enum with the variants it
  uses, and the second extends it. P0 of that plan comes after S2a-2, in a form agreed with VM P4 (§5.7).
- PR 3 → `#11-cssom-stylesheet-interface-missing` (L3): its trigger is the landing of PR 3.
- PR 6 → L3's PR on the cause of `#11-worker-scope-exposes-window-only-interfaces`, which removes the prototypes that
  PR 6 leaves in workers.
- PR 2 → the next run of R-NAT's constructor census (§11).

## §0. Goal and scope

One place in the VM makes an interface object, its interface prototype object and the binding that publishes it,
from a declaration. A declaration says: which interface, constructor or none, `length`, realms, spec level,
constants, and a function that adds the members. The name and the parent come with the interface (§5.1). Every site
that does this wiring by hand today moves to it. After that, the owner of `CharacterData` or any other interface
that is missing publishes it by writing a declaration, not wiring.

Outside:

- Publishing the interfaces of §4.4. Their owners do that (the table at the end of §4.4).
- Making instances. No constructor body changes.
- ECMA-262 built-ins. Their functions keep `wire_constructor_global` and their own sites.
- The attributes and operations of the interfaces. The helpers that install them stay as they are.

### §0.1 Decisions this plan starts from

These are settled. The plan quotes them and does not reopen them.

1. PM 1770 (architect ruling 2026-12-12, r2): "interface object を作って global に結ぶ場所は 1 つ。親・prototype との
   link・call の形・露出する realm はその入力で、site ごとの code にしない".
2. Same ruling: "同じ配線をしている既存の site は、性質で数えて一括で移す。古い配線との選択肢を残さない。Web IDL の規則を ECMA-262 の組込みに当てない".
3. Same ruling: "親が未登録の interface を根として扱わない。仮の親を入れない".
4. Same ruling: "機構は instance の生成に触れない". So there is no edge between this plan and R-JS or R-NAT. The
   ruling also says that "every user has its right parent" needs `EventTarget`, and that this plan must name that
   edge. §5.4 does.
5. Architect ruling 2026-12-29, r2, which replaces the order of PM 3549: `EventTarget` → `Node` → `Element` do not wait
   for this mechanism. In return PR 2 takes them over without a step back: it may not undo a parent, a `length` or an
   attribute that they have, not even for one commit, and test 2 of §9 finds a hand-made interface object that PR 2
   forgot.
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
- 13 interface objects have an own `length` and 117 have none (D1). `create_native_function_keyed` in
  `vm/shape_ops.rs` takes one, and most callers pass none.
- A prototype is kept in a field of `VmInner`, named by hand in three more places: the struct, its initial value in
  `vm/init.rs`, and the `proto_roots` list in `vm/gc/collect.rs`.
- Realms and spec levels are `if` blocks around calls in `register_globals` (`vm/globals.rs`). The Web Storage family
  is also behind `cfg(feature = "compat-webapi")`, so that an `App` build does not contain it.

The order of the calls in `register_globals` is a hidden input as well: a site that needs a parent prototype panics
when it runs too early.

## §2. Invariants and where they meet

| | Invariant | Source |
|---|---|---|
| I | One interface object and one prototype per interface and realm. Existing wrappers and the binding see the same pair. | Web IDL §3.1, §3.7.1, §3.7.3 |
| P | The function inherits from the parent's function and the prototype from the parent's prototype. | Web IDL §3.7.1 steps 2–3, §3.7.3 steps 3–5 |
| R | A realm has the interfaces exposed in it and no others. | Web IDL §3.3.7, §3.8 |
| C | With no constructor operation, call and construct both throw. With one, a call without `new` throws. | Web IDL §3.7.1 step 1 |
| A | Every property has the attributes, `length` and class string of the spec. | Web IDL §3.7.1, §3.7.3, §3.7.5, §3.8 |
| G | A legacy interface is there only when the engine mode admits its level, and its code only in a build with the feature. | CLAUDE.md, core/compat/deprecated |
| O | Everything a step needs exists when it runs, everything made is rooted, and all of it is made before any script of the realm runs. | VM; Web IDL §3.1 |
| V | Creating a VM stays cheap: every frame and every worker makes one. | VM |

Every pair, one line each:

| Pair | How the plan holds it |
|---|---|
| I × P | The parent is `parent()` of the interface's identity, and its pair is looked up in the table. It is never read back from a global name, which script can rewrite. |
| I × R | A pair is made once per realm, and today a VM is one realm. A realm outside the declared set makes no pair. For more than one realm in a VM, see §5.3. |
| I × C | The constructor steps find their own function by the interface's identity. The `HTMLElement` steps compare NewTarget with it. |
| I × A | `prototype` is { ¬W, ¬E, ¬C }, so the link to the pair is fixed. `constructor` and the global are { W, ¬E, C }: script may replace them, and the table does not change. |
| I × G | A gated interface has nothing: no pair and no prototype alone. The gate is read first, before `exposed` and `open`. A reader gets `None` for it and keeps the handling it has today (§5.3). `Storage` objects are made behind the same gate. `StorageEvent` objects are not: their delivery depends on the feature and not on the mode, and with no prototype of their own they get `Event.prototype`. That is `#11-storage-event-mode-aware-delivery`. |
| I × O | The table is the home of the pair from PR 2, and one loop roots it. Until PR 3 the old prototype fields hold a copy, which `fills` writes; PR 3 deletes them (§5.2). An entry is empty, a prototype alone, or a pair. |
| I × V | The table is a dense array in row order. A lookup is a `match` on the identity and an index. |
| P × R | The exposure set of a child is a subset of its parent's (§3.3.7), so the parent of an exposed interface is always there. Where a prototype stays alone in a realm (§5.5), the parent's prototype stays too if the VM has one. A test checks both over the table. |
| P × C | `super()` in a class that extends an interface goes through the function's own [[Construct]]. The parent link does not change admission. |
| P × A | The class string is on each prototype itself. No interface gets the string of its parent. |
| P × G | The gate of a parent must admit whenever the child's does. A test checks this in every engine mode. |
| P × O | Phase 1 makes all pairs in parent-first order before any member is added, so no hook can run before a parent exists. In PR 2 it also fills the old fields, so a hook may read any of them (§5.2). A prototype made on first use has its parent already, for the same reason (§5.3). |
| P × V | One link per object, set when it is allocated. The exception is the prototype of a worker's scope: it exists before phase 1, and phase 1 links it (§5.2). |
| R × C | The call shape is the same in every realm. |
| R × A | One set of attributes for every realm. Members exposed in fewer realms than their interface are the hook's work, as today. |
| R × G | Both are conditions on one row, evaluated in one function. No `if` stays around the install of an interface. §5.5 says which PR deletes which branch. |
| R × O | A row that is not exposed allocates nothing and leaves an empty table entry. The exception is written in the row: with `PrototypeStays` it allocates the prototype alone, and with `Overexposed` the pair. When no row has either, there is no exception. |
| R × V | Correct exposure makes a worker cheaper: 34 functions and bindings fewer from PR 6 (§4.3), and their prototypes when L3 has removed the cause. |
| C × A | `length` is 0 without a constructor operation, else the shortest constructor overload, also where the VM refuses the constructor (§5.1). It is declared beside the steps. |
| C × G | The engine mode decides whether the interface is there. It never changes a call shape. |
| C × O | The steps are a function pointer, so nothing has to be registered first. |
| C × V | The shape is a field that dispatch already reads. |
| A × G | None: attributes do not depend on the mode. |
| A × O | The class string and `length` come from the row, so they are written in phase 1. |
| A × V | The function's `length`, `name` and `prototype` share one shape for all interfaces. The class string is written first on the prototype, so that step shares one shape too. Symbols are listed after strings, so its place shows only among the symbols. There it comes first, because the spec gives the object its class string when it is created (§3). On a worker scope's prototype the scope's members come before it. |
| G × O | The mode is fixed before `register_globals` runs, and the feature when the VM is built. |
| G × V | One comparison per row. |
| O × V | The collector is off while globals are registered (`gc_enabled` in `vm/init.rs`), so phase 1 needs no temporary roots. |

## §3. Spec coverage map

Seeded by `.claude/tools/webref coverage-map webidl 3.3.7 webidl 3.3.13 webidl 3.4.4 webidl 3.7.1 …`.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| Web IDL §2.2 Interfaces | qualified name | with and without a namespace | class string in the installer | ✓ | no |
| Web IDL §3 JavaScript binding | class string | attributes, and when it is defined | phase 1 | ✓ | no |
| Web IDL §3.1 JavaScript environment | initial objects | one set per realm, made before any script of the realm | `install_interfaces` in `register_globals` | ✓ | no |
| Web IDL §3.3.7 [Exposed] | exposed in a realm, step 1 | Window, dedicated worker, service worker | `exposed` in the declaration | ✓ (no shared worker realm exists; step 3 applies to no row, since none has `[CrossOriginIsolated]`) | no |
| Web IDL §3.3.13 [SecureContext] | Web IDL §3.3.7, exposed in a realm, step 2 | not gated today | `Open` kind `SecureContextNotGated` on each such row; the gate itself is `#11-secure-context-window-interface-gating` | ✗ (§5.5) | no |
| Web IDL §3.3.14 [Unscopable] | Web IDL §3.7.3 step 11 | `Element`, `Document`, `DocumentFragment`, `CharacterData`, `DocumentType` | none; `Open` kind `PrototypeShape` on these rows | ✗ (§5.4, `#11-webidl-prototype-unscopables-and-immutable`) | no |
| Web IDL §3.4.4 [LegacyNamespace] | holder | the five `WebAssembly` interfaces | `holder` in the declaration | ✓ | no |
| Web IDL §3.4.11 [LegacyWindowAlias] | alias on Window | `DOMRect` and `URL` have one | none | ✗ (§7, new slot) | no |
| Web IDL §3.7.1 Interface object | 1 | no constructor operation; no NewTarget; overridden constructor steps (`HTMLElement`) | `CallShape`; the row's `steps` | ✓ | yes |
| Web IDL §3.7.1 Interface object | 2–3 | root; parent | phase 1 | ✓ | no |
| Web IDL §3.7.1 Interface object | 4–6 | `length` 0, or the shortest overload; the function itself | phase 1 | ✓ | no |
| Web IDL §3.7.1 Interface object | 7–10 | unforgeable members | none, instances get them where they are made | ✗ (not touched) | no |
| Web IDL §3.7.1 Interface object | 11–12 | `prototype` attributes | phase 1 | ✓ | no |
| Web IDL §3.7.1 Interface object | 13–15 | constants, then static members | phase 2: `define_constants` (NEW), then the member hook | ✓ constants, members as today | no |
| Web IDL §3.7.3 Interface prototype object | 2 | `[Global]` with named properties: `Window` | none; `Open` kind `PrototypeShape` | ✗ (§5.4, `#11-window-named-properties-object`) | no |
| Web IDL §3.7.3 Interface prototype object | 3–5 | parent; `DOMException`; %Object.prototype% | phase 1 | ✓ | no |
| Web IDL §3.7.3 Interface prototype object | 8–10 | immutable prototype: `Window`, the worker scopes, `EventTarget`; ordinary: the rest | phase 1 makes all ordinary; `Open` kind `PrototypeShape` on the four | ✗ (§5.4, `#11-webidl-prototype-unscopables-and-immutable`) | no |
| Web IDL §3.7.3 Interface prototype object | 12 | not `[Global]`: members on the prototype; `[Global]`: on the global object | the member hook | ✓ not `[Global]`; ✗ `[Global]` (`#11-webidl-global-interface-members-own`, §7.1) | no |
| Web IDL §3.7.3 Interface prototype object | 13–14 | constants; `constructor` | phase 2 | ✓ | no |
| Web IDL §3.7.4 Named properties object | whole | `Window` | none | ✗ (`#11-window-named-properties-object`) | no |
| Web IDL §3.7.5 Constants | attributes | on function and prototype | `define_constants` (NEW) | ✓ | no |
| Web IDL §3.8 Platform objects implementing interfaces | define the global property references, 2, 3.1, 4 and 5 | parent before child; interface; callback interface; namespace | phase 2; the `NodeFilter` step; the `WebAssembly` binding | ✓ (legacy factory functions, 3.2: no published interface has one) | no |
| Web IDL §3.11.1 Legacy callback interface object | 1–4 | `NodeFilter` | the installer's `NodeFilter` step | ✓ | yes |
| Web IDL §3.13.1 Namespace object | 3, 5 | the operations of `WebAssembly`, then its five interfaces | `alloc_wasm_namespace` (NEW); phase 2, `holder` | ✓ | no |
| Web IDL §3.14.1 DOMException custom bindings | prototype parent | %Error.prototype% | phase 1 | ✓ | no |
| ECMA-262 §7.2.4 IsConstructor | whole | interface with no constructor operation | `vm/construct_admission.rs` | ✓ | yes |
| ECMA-262 §10.3 Built-in Function Objects | [[Construct]] only where the function is described as a constructor | interface objects have it (Web IDL §3.7.1); `NodeFilter` does not | `CallShape` | ✓ | yes |
| ECMA-262 §10.3.4 CreateBuiltinFunction | `length`, `name`, prototype | as given by Web IDL | phase 1 | ✓ | no |
| ECMA-262 §10.4.7 Immutable Prototype Exotic Objects | [[SetPrototypeOf]] | the four prototypes of Web IDL §3.7.3 step 9 | none | ✗ (same slot as that row) | no |
| ECMA-262 §20.5.6.2 Properties of the NativeError Constructors | [[Prototype]] is %Error% | the three `WebAssembly` error classes | `install_error_class`, E2 of the native-error program | ✓ (no touch) | no |
| ECMA-262 §20.5.6.3.1 NativeError.prototype.constructor | attributes (ECMA-262 §18) | the three `WebAssembly` error classes (WebAssembly JavaScript Interface §5.10) | `install_error_class`, outside the installer | ✓ | no |
| WHATWG HTML §3.2.3 HTML element constructors | overridden constructor steps | `HTMLElement` | the row's `steps`, unchanged | ✓ | yes |

**Breadth**: K=3, M=32

**Split decision**: K is small, M is above 30, and eight invariants meet. The work is split into the PRs of §6.

### §3.1 User-input touch audit

| Row | What script can do | Result |
|---|---|---|
| Web IDL §3.7.1 step 1 | Call or construct any interface object, extend it, bind it. | The same two checkpoints as today: `admit_construct` and `call_dispatch`. The refusal message does not change. |
| Web IDL §3.11.1, ECMA-262 §10.3 | Call `NodeFilter()`, use `new NodeFilter()`, or extend it. | The call throws a TypeError from the steps. `new` and `extends` throw one because the function has no [[Construct]]. Today the value is not a function, so all three already throw, with other messages. |
| ECMA-262 §7.2.4 | `class X extends Crypto {}`, `customElements.define('a-b', Crypto)`, a species constructor. | §5.6. |
| WHATWG HTML §3.2.3 | `new HTMLElement()`, `class X extends HTMLElement {}`. | The steps do not change. They find their function in the table instead of a field (§5.3). |
| Rewritten globals | `Event = null`, `delete globalThis.Blob`, a changed `Event.prototype.constructor`. | The installer runs before any script and never reads these names. |

## §4. Census

### §4.1 Property and command

The property: production code that makes a native function with a constructor call shape and links it to the
interface prototype object of a Web IDL interface.

```sh
git grep -nP '\b(create_constructable_function|create_constructor_only_function|create_illegal_constructor_function|install_ctor|install_interface|cache_install_interface|idb_install_interface|foreign_interface|register_descendant|register_event_subclass|css_interface|css_list_interface|wire_rect_constructor)\s*\(' \
  -- crates/script/elidex-js/src/vm | /usr/bin/grep -vE '/tests?(_|/|\.)|:\s*//|\bfn '
```

This is the command for the base of the plan. Since then `create_illegal_interface` (`vm/shape_ops.rs`) and
`create_constructor_only_function_with_arity` make such functions too, and `wire_constructor_global`
(`vm/globals_install.rs`) links them. PR 2 searches for these three as well.

Take the interface name at each hit, leave out the helpers' own bodies and the ECMA-262 names (`Promise`, `Error`,
`Object`, `ArrayBuffer`, `Date`, `RegExp`, the typed arrays, the collections and the rest). The result is
**124 interfaces in 63 files** (the census at `d06a89358` plus `SVGSVGElement` in `host/foreign_elements.rs`). By wiring:
43 inline, 17 calling `install_ctor` directly, 54 through its thin wrappers, 8 through `css_interface`, 2 through
`wire_rect_constructor`.

**On `a30be9f5e` there are 130 interfaces**: these 124, `DOMStringList` (#1471), and the five that the DOM lane has
published. The number comes from the record of PR 1: the names in `vm/tests/tests_interface_object_record/*.facts.txt`
whose shape is `ConstructorOnly` or `IllegalConstructor` are the rows of §4.2, no name more and none less (verified
2026-12-30). PR 2 takes its list from the record in the same way on the day it is cut.

Control for the 124: the test `vm/tests/tests_global_object_record.rs` lists every global name per realm. Its
interface names and the 119 interfaces of the census that sit on the global object are the same set. The other five
are on `WebAssembly`. The names only that test has are `CSS`, `console`, `WebAssembly` (namespaces) and `NodeFilter` (a
callback interface).

Realms on `a30be9f5e`: a Window has 126 of them, a dedicated worker 92, a service worker 96. The IDL columns below agree
with the IDL in all 130 rows. The script in Appendix A checks this. It reads every IDL file that webref has, so an
interface that one spec only extends is found in the spec that defines it.

Not in the property, and outside:

- The three error classes of `WebAssembly` (`vm/host/wasm/errors.rs`). They are not Web IDL interfaces: WebAssembly
  JavaScript Interface §5.10 Error Objects gives them the NativeError Object Structure of ECMA-262 §20.5.6. So they
  get no row in the table. Their prototype's `constructor` is { ¬W, ¬E, ¬C }, and ECMA-262 §18 makes it
  { W, ¬E, C }. PR 4 corrects this (B11). `install_error_class` (`vm/globals_errors.rs`), which makes the error
  classes of ECMA-262 too, defines `prototype` and `constructor` itself, and the classes are bound on `WebAssembly`.
  Their functions inherit from %Error% (ECMA-262 §20.5.6.2), which E2 of the
  native-error program set (`docs/plans/2026-12-vm-native-error-e2-prototypes.md`).
- The namespaces `CSS`, `console` and `WebAssembly`.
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
| DocumentFragment | `host/document_fragment_proto.rs` | Node | Window | 0 | W |
| ShadowRoot | `host/shadow_root_proto.rs` | DocumentFragment | Window | 0, no constructor | W |
| EventTarget | `host/event_target.rs` | none | * | 0 | W D S |
| Node | `host/node_proto.rs` | EventTarget | Window | 0, no constructor | W |
| Element | `host/element_proto.rs`; the function in `globals.rs` | Node | Window | 0, no constructor | W |
| HTMLElement | `host/custom_elements/html_element.rs` | Element | Window | 0 | W |
| CustomElementRegistry | `host/custom_elements/mod.rs` | none | Window | 0 | W |
| DOMException | `host/dom_exception.rs` | none | * | 0 | W D S |
| DOMStringList | `host/dom_string_list.rs` | none | (Window,Worker) | 0, no constructor | W D S |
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
| SVGSVGElement | `host/foreign_elements.rs` | SVGGraphicsElement | Window | 0, no constructor | W |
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
`StorageEvent` are legacy. They are gated by `web_storage_spec_level()` when the VM is made and by
`cfg(feature = "compat-webapi")` when it is built. All others are modern.

### §4.3 What differs from the spec today

| # | Difference | Which | Changed by |
|---|---|---|---|
| D1 | The function has no own `length`. | 117: all but the five of the DOM lane, `HTMLElement`, `MathMLElement` and the six SVG ones | B1, PR 4 |
| D2 | The prototype has no class string. | 120: all but the 8 CSSOM ones, `DOMException` and `IDBRecord` | B2, PR 4 |
| D3 | The function's parent is %Function.prototype% though the parent interface is there. | 48: the `Event` descendants (31), `File`, `IDBOpenDBRequest`, `IDBCursorWithValue`, and the 14 children of `EventTarget` other than `Node` | B3, PR 4 |
| D4 | The prototype's parent is %Object.prototype% instead of `EventTarget.prototype`. | `ServiceWorker`, `ServiceWorkerRegistration`, `ServiceWorkerContainer` | B4, PR 4 |
| D5 | Constants are configurable. | `Range`, `WheelEvent`, `NodeFilter` | B5, PR 5 |
| D6 | Constants are not enumerable. | `WebSocket`, `EventSource`, `FileReader` | B5, PR 5 |
| D7 | Constants are missing. | `Event` (4), `KeyboardEvent` (4), `DOMException` (25), 10 of the 13 of `CSSRule` (§4.5) | B6, PR 5 |
| D8 | The prototype's `constructor` is { ¬W, ¬E, ¬C }. | the five `WebAssembly` interfaces | B7, PR 4 |
| D9 | `NodeFilter` is an ordinary object, not a function. | `NodeFilter` | B8, PR 5 |
| D10 | An interface with no constructor operation is not a constructor for IsConstructor. | none any more | B9, PR 7 (landed) |
| D11 | A Window-only interface is there in workers. | 34, and `NodeFilter` | B10, PR 6 |
| D12 | An interface exposed in workers is missing there. | `Worker` (dedicated worker), the three of D4 (both) | none, §5.5 |
| D13 | The parent does not exist in the VM. | `Range`, `StaticRange` (§5.4) | none here |
| D14 | The function and the prototype inherit from the parent's parent, `CSSRule`, though `CSSGroupingRule` is there. | `CSSStyleRule` (§5.4) | none here |

PRs 2 and 3 change none of them: the installer writes only what the sites write today. For D1 to D3, D5 to D7 and D9
that is nothing. The few sites that already write a class string, a function parent or a constant keep doing so in
their hooks (a hook that sets the parent of its function takes the parent's function from the table), until PR 4 or PR
5 writes it for all rows and deletes it there. The own `length` of the 13 functions that have one is the exception: the
installer writes it from PR 2 on (§5.1). D4 and D8 are different: there the installer itself must write
something else for some rows than the row says. Those rows carry `Open::Interim` (§5.1) until PR 4. D14 is written
as `ParentUnlinked`, because PR 4 does not end it.

The three interfaces of D4 already count as event targets in `ObjectKind::is_non_node_event_target`, so only the
prototype link is missing for `addEventListener` to work on them.

### §4.4 Prototypes without an interface object

The VM also has prototypes for interfaces it does not publish: `CharacterData`, `Text`, `CDATASection`,
`DocumentType`, `Document`, `Attr`, `NamedNodeMap`,
`HTMLCollection`, `NodeList`, `HTMLOptionsCollection`, `DOMTokenList`, `DOMStringMap`,
`ValidityState`, `CSSStyleSheet`, `StyleSheetList`, `CSSStyleDeclaration`, `Window`, the two worker scope prototypes,
and 55 `HTML*Element` prototypes. `vm/mod.rs` has 225 fields named `*_prototype`, and 195 of them belong to Web IDL
interfaces (verified 2026-12-30: `grep -cE '_prototype: ' vm/mod.rs`, less the 27 of ECMA-262 and the three of the pair
iterators). One of the 195 is never filled: `html_form_controls_collection_prototype` is reserved, and
`form.elements` has `HTMLCollection.prototype`. PR 1's record says "not made" for it in every realm. So its row is
`Absent` in a Window with `#11-tags-radionodelist`, and the walk of `nearest_prototype` ends where it ends today. Of
these prototypes only `Text` and `CDATASection` have
a class string. That of `CSSStyleDeclaration` is made on first use and not when the VM is created (§5.3).

By the IDL (Appendix A) all of them are `Exposed=Window` except the worker scopes. The parents
in the VM are those of the IDL, with these exceptions:

- `Attr` inherits from `Node`. In a Window its prototype does so since #1613. In a worker, where the IDL does not expose
  `Attr`, the prototype that is there inherits from %Object.prototype%.
- `CSSStyleSheet` inherits from `StyleSheet`, which the VM does not have.
- The IDL has `WorkerGlobalScope` and two interfaces that inherit from it, `DedicatedWorkerGlobalScope`
  (`Exposed=DedicatedWorker`) and `ServiceWorkerGlobalScope` (`Exposed=ServiceWorker`, `[SecureContext]`). The VM has
  one prototype in each kind of worker, with the members of both levels.
- `Window` is `[Global]` and has a named getter, so the parent of its prototype is the named properties object
  (Web IDL §3.7.3 step 2, §3.7.4), and that object's parent is `EventTarget.prototype`. The VM has no such object
  and links the two directly.

`HTMLImageElement` and `HTMLOptionElement` also have a `[LegacyFactoryFunction]` (`Image`, `Option`). It comes with
the publication of the interface.

Who publishes each of them (an unpublished row names this slot, §5.1):

| Prototypes | Slot |
|---|---|
| `CharacterData`, `Text`, `CDATASection`, `Document`, the `HTML*Element` ones | `#11-dom-interface-objects-exposure` |
| `DocumentType`, `Attr`, `NamedNodeMap`, `HTMLCollection`, `NodeList`, `HTMLOptionsCollection`, `DOMTokenList`, `DOMStringMap`, `ValidityState`, `Window`, the two worker scopes | `#11-dom-interface-objects-exposure`, widened to them (proposed, §7) |
| `CSSStyleSheet`, `StyleSheetList` | `#11-cssom-stylesheet-interface-missing` |
| `CSSStyleDeclaration` | `#11-cssstyleproperties-interface` |

### §4.5 Constants

These are all constants of the interfaces in §4.2 and §4.4 and of `NodeFilter` (Appendix A). Every constant that the
VM has carries the right value.

| Interface | Constants by IDL | In the VM |
|---|---|---|
| `Event` | `NONE` 0, `CAPTURING_PHASE` 1, `AT_TARGET` 2, `BUBBLING_PHASE` 3 | none |
| `KeyboardEvent` | `DOM_KEY_LOCATION_STANDARD` 0, `DOM_KEY_LOCATION_LEFT` 1, `DOM_KEY_LOCATION_RIGHT` 2, `DOM_KEY_LOCATION_NUMPAD` 3 | none |
| `DOMException` | `INDEX_SIZE_ERR` 1, `DOMSTRING_SIZE_ERR` 2, `HIERARCHY_REQUEST_ERR` 3, `WRONG_DOCUMENT_ERR` 4, `INVALID_CHARACTER_ERR` 5, `NO_DATA_ALLOWED_ERR` 6, `NO_MODIFICATION_ALLOWED_ERR` 7, `NOT_FOUND_ERR` 8, `NOT_SUPPORTED_ERR` 9, `INUSE_ATTRIBUTE_ERR` 10, `INVALID_STATE_ERR` 11, `SYNTAX_ERR` 12, `INVALID_MODIFICATION_ERR` 13, `NAMESPACE_ERR` 14, `INVALID_ACCESS_ERR` 15, `VALIDATION_ERR` 16, `TYPE_MISMATCH_ERR` 17, `SECURITY_ERR` 18, `NETWORK_ERR` 19, `ABORT_ERR` 20, `URL_MISMATCH_ERR` 21, `QUOTA_EXCEEDED_ERR` 22, `TIMEOUT_ERR` 23, `INVALID_NODE_TYPE_ERR` 24, `DATA_CLONE_ERR` 25 | none |
| `CSSRule` | `STYLE_RULE` 1, `CHARSET_RULE` 2, `IMPORT_RULE` 3, `MEDIA_RULE` 4, `FONT_FACE_RULE` 5, `PAGE_RULE` 6, `KEYFRAMES_RULE` 7, `KEYFRAME_RULE` 8, `MARGIN_RULE` 9, `NAMESPACE_RULE` 10, `COUNTER_STYLE_RULE` 11, `SUPPORTS_RULE` 12, `FONT_FEATURE_VALUES_RULE` 14 | `STYLE_RULE`, `MEDIA_RULE`, `SUPPORTS_RULE` |
| `Range` | `START_TO_START` 0, `START_TO_END` 1, `END_TO_END` 2, `END_TO_START` 3 | all |
| `WheelEvent` | `DOM_DELTA_PIXEL` 0, `DOM_DELTA_LINE` 1, `DOM_DELTA_PAGE` 2 | all |
| `NodeFilter` | `FILTER_ACCEPT` 1, `FILTER_REJECT` 2, `FILTER_SKIP` 3, `SHOW_ALL` 0xFFFFFFFF, `SHOW_ELEMENT` 0x1, `SHOW_ATTRIBUTE` 0x2, `SHOW_TEXT` 0x4, `SHOW_CDATA_SECTION` 0x8, `SHOW_ENTITY_REFERENCE` 0x10, `SHOW_ENTITY` 0x20, `SHOW_PROCESSING_INSTRUCTION` 0x40, `SHOW_COMMENT` 0x80, `SHOW_DOCUMENT` 0x100, `SHOW_DOCUMENT_TYPE` 0x200, `SHOW_DOCUMENT_FRAGMENT` 0x400, `SHOW_NOTATION` 0x800 | all |
| `WebSocket` | `CONNECTING` 0, `OPEN` 1, `CLOSING` 2, `CLOSED` 3 | all |
| `EventSource` | `CONNECTING` 0, `OPEN` 1, `CLOSED` 2 | all |
| `FileReader` | `EMPTY` 0, `LOADING` 1, `DONE` 2 | all |
| `Node` | `ELEMENT_NODE` 1, `ATTRIBUTE_NODE` 2, `TEXT_NODE` 3, `CDATA_SECTION_NODE` 4, `ENTITY_REFERENCE_NODE` 5, `ENTITY_NODE` 6, `PROCESSING_INSTRUCTION_NODE` 7, `COMMENT_NODE` 8, `DOCUMENT_NODE` 9, `DOCUMENT_TYPE_NODE` 10, `DOCUMENT_FRAGMENT_NODE` 11, `NOTATION_NODE` 12, `DOCUMENT_POSITION_DISCONNECTED` 0x01, `DOCUMENT_POSITION_PRECEDING` 0x02, `DOCUMENT_POSITION_FOLLOWING` 0x04, `DOCUMENT_POSITION_CONTAINS` 0x08, `DOCUMENT_POSITION_CONTAINED_BY` 0x10, `DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC` 0x20 | all, on both objects (#1624) |

A row takes its constants from the crate that owns the values, and writes a number itself only where no other crate
owns it (PR 5). `Node` has its constants already: the PR that published it put them in `install_node_constants`
(`vm/host/node_proto.rs`), which sets both objects from one list, in a Window only. In PR 2 the hook of `Node` calls
that function where `InterfacePair` has a function, so not in a worker. PR 5 takes the list into the row and deletes
the function, and no constant of `Node` changes in any realm, because the constants of a row go only where the
interface object is (§5.1):

| Constants | Owner today | The row |
|---|---|---|
| `NodeFilter` | `elidex-dom-api`, `traversal/filter.rs`. `vm/host/node_filter_namespace.rs` holds a second copy. | imports them; the copy goes |
| `Range` | `elidex_dom_api::range` | imports them, as the site does today |
| `Node`, document positions | `elidex-ecs`, `dom/equality.rs` | imports them |
| `Node`, node types | `NodeKind::node_type` in `elidex-ecs`, for the nine kinds it has | reads that function, which becomes `const`; writes the three that no kind has (5, 6, 12), as `install_node_constants` does today |
| `Event` | `elidex_plugin::EventPhase` | converts the four variants |
| `CSSRule` | `elidex_css::RuleKind`, for three | converts those three; writes the other ten |
| `WebSocket`, `EventSource` | `elidex-api-ws`: `WS_READYSTATE_CONSTANTS`, `SSE_READYSTATE_CONSTANTS` | imports them |
| `FileReader` | `ReadyState` in `vm/host/file_reader.rs` | converts the three variants |
| `DOMException` | `legacy_code_for_name` in `vm/host/dom_exception.rs`, from name to code | one table in that file gives the constants and that function |
| `KeyboardEvent`, `WheelEvent` | none: `location` and `delta_mode` are plain numbers in `elidex-plugin` | writes them |

## §5. The mechanism

### §5.1 The declaration

**Identity.** What an interface is, apart from how the VM installs it, is `elidex_plugin::PlatformInterface` (NEW): a
fieldless enum with one variant per interface, its name, and `parent()`, the parent of the IDL (PM 3696). Three plans
use this one enum: this one, L3's brand check and S2a-2 of the serialized-value plan (§5.7). It is in `elidex-plugin`
because `elidex-dom-api` returns it and the VM is above both. It holds nothing else: exposure, constructor,
`length`, constants and `Open` stay in the installer's table, and each other user keeps its own facts in the same
way. It is not `#[non_exhaustive]`, because each user has a `match` on it without a wildcard, and that is what makes
a new variant ask every user for an answer. Whoever lands first adds the variants it uses. The parent of a variant
is always added with it, and no variant is added without a user. The enum also has `ALL`, the list of its variants
(PM 3704), so that no user keeps a second list. One macro makes the enum, `name`, `parent()` and `ALL` from one list,
so none of them can miss a variant.

```rust
// vm/interfaces/mod.rs (new directory)
pub(in crate::vm) struct InterfaceDecl {
    interface: PlatformInterface,        // name and IDL parent come from here
    object: InterfaceObject,
    exposed: Realms,                     // what the IDL says
    holder: Holder,                      // Global, or Namespace("WebAssembly")
    level: LevelSource,
    made: Made,                          // who makes the prototype, and when
    constants: &'static [(&'static str, f64)],
    members: fn(&mut VmInner, InterfacePair),
    open: &'static [Open],               // known differences from the IDL
}
enum InterfaceObject {
    Constructor { steps: NativeFn, length: u8 },
    NoConstructor,
    Refused { length: u8 },              // the IDL has a constructor, and the VM refuses it
}
enum Made {
    ByInstaller,                         // phase 1
    BeforeInstaller,                     // the prototype of a worker's scope: phase 1 links it
    OnFirstUse,                          // the first `nearest_prototype` that comes to the row
}
enum LevelSource { Modern, WebApi(fn() -> WebApiSpecLevel), Dom(fn() -> DomSpecLevel) }
```

- A declaration sits in the file that has the interface's members, under `vm/host/`. One macro in
  `vm/interfaces/table.rs` lists all declarations in parent-first order. It produces the static array and a `match`
  without a wildcard from the enum to the row. So a variant without a row does not build, and a declaration that is
  not listed is an unused constant, which the build reports.
- This is static dispatch for built-ins, as "Plugin-first" asks. There is no runtime registration, because nothing
  would use it.
- An interface that the VM does not have at all still gets a row when it becomes a variant, as the parent of a row or
  through another plan. Its row is `Absent` in every realm where the IDL exposes it, with the slot that brings the
  interface. From PR 2 these are `NodeRange` and `AbstractRange`, and the 13 variants on main that have neither a
  function nor a prototype in the VM: `History`, `IntersectionObserverEntry`, `Location`, `MimeTypeArray`,
  `MutationRecord`, `Navigator`, `Performance`, `PluginArray`, `ResizeObserverEntry`, `ResizeObserverSize`,
  `TextMetrics`, `WorkerLocation`, `WorkerNavigator` (verified 2026-12-30 against PR 1's record). The plan of PR 2 finds
  the slot of each.
- Every variant that is in the enum on the day PR 2 lands gets its true row in PR 2: `Unpublished` if the VM has the
  prototype, `Absent` if it has not. The old site that makes such a prototype goes in the same PR. After that, the PR
  that adds a variant writes its row.
- A row in the macro may carry `cfg(feature = "compat-webapi")`. The two rows of the Web Storage family do. The
  macro puts the `cfg` on the array entry and gives the variant the arm "no row" in the other build, and the tests'
  expectations carry the same `cfg`. So an `App` build has none of the family's code. The variant itself has no
  `cfg`: it is a name and no glue, and a variant that exists in some builds only would break the matches of the
  other users.
- `Refused` has the call shape of `NoConstructor` and the `length` of the IDL. It always comes with
  `ConstructorRefused`, which names the slot. A test checks that the two go together.
- `level` holds the function that gives the family's level, and not the level. The sources
  (`web_storage_spec_level`, `live_collection_spec_level`) are not `const`, and a literal in the row would be a
  second source. The gate calls the function and asks `installs` or `installs_dom`, as the sites do today.
- `made` is a fact about order and not a difference from the IDL, so it is not an `Open` entry. Three rows are not
  `ByInstaller`: the two worker scopes and `CSSStyleDeclaration` (§5.3).
- `Open` is how a known difference is written down. Each entry names the slot that ends it:

| Kind | Meaning |
|---|---|
| `Unpublished { realms, slot }` | The IDL exposes it, and only the prototype exists. The function and the binding do not. |
| `Absent { realms, slot }` | The IDL exposes it in these realms, and nothing is there. |
| `Overexposed { realms, slot }` | The IDL does not expose it in these realms, and it is installed there. |
| `PrototypeStays { realms, slot }` | The IDL does not expose it in these realms, and only the prototype exists there. |
| `SecureContextNotGated { slot }` | The IDL says `[SecureContext]`, and the interface is installed in every context. |
| `ConstructorRefused { slot }` | The IDL has a constructor operation and the VM refuses it. |
| `ParentUnlinked { realms, instead, slot }` | The parent has a prototype in these realms, and this pair does not inherit from it. `instead` names the interface it inherits from, or none for %Object.prototype% (`CSSStyleRule`; `Attr` in workers; §5.4). |
| `PrototypeShape { missing, slot }` | The prototype is an ordinary object, and the spec asks for more: a named properties object as its parent, an immutable prototype, or `@@unscopables` (§5.4). |
| `Interim { what }` | The installer writes what the site writes today and not what the row says: the prototype's parent (D4) or the attributes of `constructor` (D8). It names no slot, because PR 4 removes the entries and the kind. |

`ParentUnlinked` is only for a link that is missing on main today. A new row does not get it: the entry would change
the lists of §5.4, and test 4 of §9 turns red.

What a realm gets is computed from the row, and a site does not decide it. The gate of `level` comes first. If it does
not admit, there is nothing. After it:

| `exposed` has the realm | `open` for the realm | The realm gets |
|---|---|---|
| yes | none | the pair and the binding |
| yes | `Unpublished` | the prototype alone |
| yes | `Absent` | nothing |
| no | none | nothing |
| no | `Overexposed` | the pair and the binding |
| no | `PrototypeStays` | the prototype alone |

A prototype alone has its parent, its members and its class string. It has no `constructor` and no constants. That is
VM-defined: Web IDL has no prototype without its interface object here. It is what `Node.prototype` in a worker is
today, and no row of §4.4 has constants. The function in `InterfacePair` is an `Option`, so a member hook adds static members
only where there is a function. In PRs 2 to 4, while hooks still write constants, a hook writes them under the same
condition.

A part of the declaration comes with the PR that first uses it: `constants` with PR 5, and `Made` and
`LevelSource::Dom` with the first row that needs them. `length` comes in two steps. In PR 2 it is an `Option<u8>` in all
three variants, `Some` for the 13 functions that have one today (D1), and phase 1 writes it before `name`. A hook could
only write it after `name`, and ECMA-262 §10.3.4 has it before (steps 12–13), as these 13 have it today (PR 1's record
of the order). PR 4 fills in the rest and takes the `Option` away. `LevelSource::WebApi` is under the `cfg` of its two
rows. So no variant is unused in any build. What else `-D warnings` calls unused (a field of `Open`
that only tests read, a table read without a caller in PR 2) the plan of PR 2 settles when it compiles. Two parts are
there only for a time: `fills` in PR 2 (§5.2), and `Open::Interim` in PRs 2 and 3.

New symbols in this section are `PlatformInterface` (NEW), `InterfaceDecl` (NEW), `InterfacePair` (NEW),
`InterfaceObject` (NEW), `LevelSource` (NEW), `Made` (NEW), `Holder` (NEW), `Realms` (NEW) and `Open` (NEW).

### §5.2 Installing

`install_interfaces` (NEW) runs once in `register_globals`, at the place where `register_event_target_prototype` is
called today. By then %Object.prototype%, %Function.prototype% and %Error.prototype% exist, and phase 1 reads no
other intrinsic. It is behind `engine`. The build without `engine` keeps `register_event_target_prototype` with its
three stubs (§11).

**Phase 1** walks the table in order. For each row that this realm and mode have, it allocates the prototype with its
parent and the class string, and the function with its parent, `length`, `name` and `prototype`. It stores the pair.
For a row that gets the prototype alone it makes no function. The parents:

- The prototype of `DOMException` inherits from %Error.prototype% (Web IDL §3.7.3 step 4). Every other prototype
  inherits from what `nearest_prototype` gives for the IDL parent, or from %Object.prototype% if there is no parent.
  Rows with `ParentUnlinked` take the one it names, and rows with `Interim` keep the parent of today (§5.1).
- The function inherits from the function of the IDL parent if this realm has one, and else from
  %Function.prototype%. With `ParentUnlinked` it is the function of the interface that the entry names, or
  %Function.prototype% if it names none. There is no walk
  and no stand-in (§5.4).

**The one function that follows parents** is `nearest_prototype(&mut self, start: PlatformInterface) -> ObjectId`
(NEW). It begins at `start` itself and goes from parent to parent up to the first interface that has a prototype in
this realm, and returns that prototype. If none has one, it returns %Object.prototype%. Whether an interface has a
prototype in this realm comes from its row, by the table of §5.1. Why it has none makes no difference: the row is
`Absent`, or not exposed here, or closed by the gate, or not compiled. In a worker the walk from `Range`'s parent
passes `AbstractRange` and `NodeRange`, which are Window-only, and ends at %Object.prototype%, as today. That the
reason for a missing prototype is right is for tests 1 and 4 to check and not for the walk. Web IDL has no such walk
(§3.7.3 step 3 takes the prototype of the inherited interface): it is VM-defined, for parents that are not there yet
(D13). The code that chooses the prototype of a wrapper calls the same function with the wrapper's interface (§5.7).

**Phase 2** walks the table again. For each pair it writes the constants on the function, calls `members`
(attributes and operations on the prototype, static members on the function), then writes the constants on the
prototype if there is a function, then `constructor`, then the binding on the global object (Web IDL §3.8) or the
namespace (Web IDL §3.13.1 step 5). So constants come before static members on the function (Web IDL §3.7.1 steps 13–15), and
`constructor` comes last on the prototype (§3.7.3 steps 12–14). No interface here has both constants and static
members, so script cannot see the first today. The constants go through `define_constants` (NEW), the only writer of
Web IDL constants.

**What a hook may read.** Phase 1 is finished when the first hook runs, so a hook may read any pair in the table, the
functions too. In PR 2 the rest of the VM still reads the prototypes from the fields of `VmInner`. So in PR 2 a row
also has `fills`, a function that copies its pair into the old fields of its interface, and whoever stores a prototype
in the table calls it: phase 1, or `nearest_prototype` for a row made on first use. The table is the original and the
fields are the copy. PR 3 moves the readers and deletes `fills` with the fields. If a hook of PR 2 reads a prototype
that has no row yet, that prototype gets its row in PR 2. There is no second install point. So the hidden call order
of §1 is gone for every row.

Three sites today write members of another interface, or outside their own site: `getReader` is written from the
site of `ReadableStreamDefaultReader`, three attributes from that of `SVGAnimatedString`, and the body mixin of
`Request` and `Response` from `register_globals`. In PR 2 each member is written by the hook of its own interface, so
that `constructor` comes last there. `register_globals` also writes the constraint validation members on six form
control prototypes (`install_constraint_validation_mixin`). They go into the hooks of those six in the PR that writes
their rows, and that PR searches for more such writes.

**Objects that exist before the installer.** Two are needed before phase 1 or 2, and neither gets a field for it.

- The prototype of a worker's scope, because the members of the scope are defined on it first
  (`alloc_scope_prototype`, read by `scope_member_holder`). Until it has a row it stays in its field and is
  linked as today. Its row is `BeforeInstaller`: `alloc_scope_prototype` writes it into the table entry,
  `scope_member_holder` reads it there, and phase 1 links the parent instead of allocating. Phase 1 goes by the row
  and not by the state of the entry, and an empty entry stops the creation of the VM. No script has run by then, so
  nobody sees the late link.
- The `WebAssembly` namespace object. `alloc_wasm_namespace` (NEW) makes it and defines its three operations on it
  (Web IDL §3.13.1 steps 1–3), before the installer. Its id is an argument of `install_interfaces`, and phase 2
  defines the five interfaces on it (step 5). After the installer the three error classes are defined on it and it
  is bound on the global object.

The objects that exist once per global (`crypto`, `caches`, `indexedDB`, `navigator`) are not interface objects.
Their functions stay, and run after the installer.

**`NodeFilter`** is a callback interface. It has no prototype, no members and no instances, so it is no variant of
the enum and no `InterfaceDecl`. After the rows the installer makes its function in a separate step (Web IDL
§3.11.1). The function is `CallShape::CallableOnly` and its steps throw a TypeError. It is not a constructor: Web IDL
calls it a built-in function object and gives it no [[Construct]] (ECMA-262 §10.3), so PR 7 does not touch it. The
step uses the same `define_constants`, and the same `exposed` and `open` with the same function that reads them.

### §5.3 Where the pair lives

One table holds every pair from PR 2, and from PR 3 nothing else does. The table is a type of its own,
`InterfaceTable` (NEW): one value that a realm holds. `VmInner` has one such value, because a VM is one realm today.
It is not a group of fields in `VmInner`.

The table has three reads. They are `interface_prototype` (NEW) and `interface_object` (NEW), which give an
`Option<ObjectId>` as the fields do, and `nearest_prototype`. Its storage is private to its module, so the build
refuses a direct index. PR 3 rewrites the about 500 uses of the fields to these reads and to nothing else:
`self.headers_prototype` becomes `self.interface_prototype(PlatformInterface::Headers)`. The type is the same, so
whatever follows the read today (`.expect`, `.or`, a test for `None`) stays as it is, and no use gets a new abort. An
entry is empty where the field is `None` today: a row that the gate or the realm leaves out, and a row under `cfg`.

The 195 fields go away, and so do their rows in `vm/init.rs` and `vm/gc/collect.rs`.
`VmInner::html_element_constructor` goes with them: it is the function of the `HTMLElement` row, and its readers
take it from the table. One loop marks the table. Then publishing an interface needs no edit outside its declaration
and the list.

**Who writes the table.** Only its own module does, in three places: phase 1, `nearest_prototype`, and
`store_scope_prototype` (NEW), which `alloc_scope_prototype` calls. The last takes only the object: it finds the one
`BeforeInstaller` row that this realm has. Each of them checks that the row carries the right mark, that this realm
gets the prototype, and that the entry is empty. No function that writes an arbitrary row leaves the module. So a
third object that is made outside phase 1 cannot come in without a mark in its row, and a test lists the marked rows
(§9, test 8).

**The prototype that is made on first use** is that of `CSSStyleDeclaration`, because it has an accessor for every style
property and most VMs never read one (V). Its row is `Unpublished` like the others of §4.4. When the walk of
`nearest_prototype` comes to an `OnFirstUse` row that this realm gets and whose entry is empty, it does for this row
what phases 1 and 2 do for a prototype alone: it allocates the object, stores it in the table, and then calls the
row's `members`. The entry is a GC root, so the object is safe while the accessors are allocated;
`ensure_style_prototype` has the same order today. The accessors move to the `members` hook, `ensure_style_prototype`
goes, and its three callers ask `nearest_prototype`. So whoever needs the prototype gets the same one, on every way
and at every time.

Before that, `interface_prototype` gives `None` for this row. It answers "is it made?" and not "which prototype", and
only tests ask it that for an `OnFirstUse` row. PR 1's record writes the prototype down as not made. In a worker the
IDL does not expose the interface. Today `ensure_style_prototype` has no check of the realm. The plan of the PR that
writes this row finds out whether a worker can reach it through an element of its internal document. If it can, the
row also gets `PrototypeStays { workers }`, with the slot of the others (§5.5). `#11-cssstyleproperties-interface`
ends the mark: a published interface has its pair at creation, and that slot measures what this costs.

**What stays outside the table**, by name:

- The prototypes of the three pair iterators (`Headers`, `URLSearchParams`, `FormData`). They are iterator prototype
  objects, which Web IDL §3.1 lists apart from interface prototype objects. They keep their fields.
- The prototypes of the three `WebAssembly` error classes (§4.1).

**What stops a second home.** After PR 2 the old helpers do not exist, so a branch that calls one does not build.
The inline form still builds, because `create_constructable_function` and `create_constructor_only_function` stay
`pub(crate)` for the ECMA-262 constructors. Tests catch that form. Test 5 of §9 finds a function on the global object
or on `WebAssembly` that the installer did not make. From PR 3 the field list of `single_object_fields` in
`vm/gc/tests.rs` is changed: a field of `VmInner` named `*_prototype` fails it unless it is in a short list written
in the test (the ECMA-262 intrinsics and the names above). Test 6 covers the pairs that are in the table.

Check against the side-store rule of CLAUDE.md: a pair is a fact about a realm and not about an entity, and it holds
`ObjectId`s of one VM. It is not a candidate for a component. The table is not cleared on unbind, because its lifetime
is the realm's.

**More than one realm in a VM.** B1 brings this (`docs/plans/2026-06-agent-scoped-ecsdom-world.md` §5 req 7: one heap,
N Window realms, a prototype chain for each). Then there is one `InterfaceTable` for each realm, and the reads take
the realm. A constructor's steps then need the pair of the realm that their function belongs to, and not the pair of
the running realm: Web IDL §3.7.1 step 1 makes the object in the realm that the interface object was created in. And
when NewTarget's `prototype` is not an object, the prototype comes from the table of a third realm, that of
NewTarget (Web IDL §3.8, internally create a new object, step 3.3). The steps find their function by the
interface's identity, which is unique only while a VM has one realm. The receiver is B1's multi-realm work: §8 of
that plan, "Multi-realm `Vm` rollout", names this section.

### §5.4 Parents that are not there yet

**The three parents that were missing are there.** `EventTarget`, `Node` and `Element` have an interface object since
#1600, #1624 and #1626, so their rows in PR 2 are ordinary rows with no `Unpublished`, and so are those of
`DocumentFragment` and `ShadowRoot`. What these five have today, PR 2 keeps:

- The function parents: `Node` → `EventTarget`; `Element` and `DocumentFragment` → `Node`; `ShadowRoot` →
  `DocumentFragment`; `HTMLElement`, `SVGElement` and `MathMLElement` → `Element`.
- Their own `length`, 0, and that of `HTMLElement`, `MathMLElement` and the six SVG interfaces.
- The constants of `Node` on both objects, and their place among the keys.

The other 14 children of `EventTarget` still have a function that inherits from %Function.prototype%: `AbortSignal`,
`EventSource`, `FileReader`, `IDBDatabase`, `IDBRequest`, `IDBTransaction`, `MediaQueryList`, `OffscreenCanvas`,
`ServiceWorker`, `ServiceWorkerContainer`, `ServiceWorkerRegistration`, `VisualViewport`, `WebSocket` and `Worker`. That
is D3, and PR 4 links them with the rest. The test `event_target_child_function_parent_before_installer`
(`vm/tests/tests_platform_object_census/event_target.rs`) fixes the value of today for one of them, and PR 4 rewrites it
to the value of the spec.

**Two parents are not in the VM**: `NodeRange` and its parent `AbstractRange`. Their rows are `Absent`, so `Range` and
`StaticRange` get %Object.prototype% and %Function.prototype%, as today. The installer computes this from the parent's
row, so the two are linked in the PR that removes `Absent` (`#11-range-interface-prototype-chain`, L3). No stand-in is
made.

**One parent is there and not linked.** By the IDL `CSSStyleRule` inherits from `CSSGroupingRule` (CSSOM §6.4.3). In
the VM its function and its prototype inherit from those of `CSSRule`. The census of 2026-12-26 did not see this. The link
alone would be wrong: the three members of `CSSGroupingRule` refuse a style rule (`group` in
`vm/host/cssom_sheet/grouping.rs`), so `rule.cssRules` would change from `undefined` to a TypeError for every style
rule. The link belongs with members that work on a style rule. So the row carries
`ParentUnlinked { realms: Window, instead: CSSRule }` with `#11-css-nesting-missing` (L1, §7). The PR of that slot that
makes the members work on a style rule links the parent and removes the entry.

**The edge that the ruling asks for**: "every user has its right parent" is not closed by this plan. After PR 4 it is
open for three interfaces: `Range`, `StaticRange` and `CSSStyleRule`. A test computes this set from the rows that
have an interface object, and compares it with these three names, so nobody can add to it or close part of it unseen.

PR 3 adds the rows of the other unpublished prototypes. Some of them, and some rows of PR 2, have a prototype that
is not the one the spec describes. Each such row is in the list of the same test, with the slot that closes it:

| Row | Difference | Written as | Slot |
|---|---|---|---|
| `Range`, `StaticRange` | the prototype inherits from %Object.prototype% | computed: `NodeRange` is `Absent` | `#11-range-interface-prototype-chain` (L3) |
| `CSSStyleSheet` | the same | computed: `StyleSheet` is `Absent` | `#11-cssom-stylesheet-interface-missing` (L3) |
| `DedicatedWorkerGlobalScope`, `ServiceWorkerGlobalScope` | the prototype inherits from `EventTarget.prototype` and has the members of `WorkerGlobalScope` | computed: `WorkerGlobalScope` is `Absent` | `#11-webidl-global-interface-members-own` (L3) |
| `CSSStyleRule` | the prototype inherits from `CSSRule.prototype` | `ParentUnlinked` | `#11-css-nesting-missing` (L1) |
| `Attr`, in workers only | the prototype inherits from %Object.prototype% though `Node.prototype` exists | `ParentUnlinked`, beside `PrototypeStays` | `#11-worker-scope-exposes-window-only-interfaces` |
| `Window` | no named properties object between it and `EventTarget.prototype` (Web IDL §3.7.3 step 2, §3.7.4) | `PrototypeShape` | `#11-window-named-properties-object` (NEW) |
| `Window`, the two worker scopes, `EventTarget` | not an immutable prototype exotic object (§3.7.3 step 9) | `PrototypeShape` | `#11-webidl-prototype-unscopables-and-immutable` (NEW) |
| `Element`, `Document`, `DocumentFragment`, `CharacterData`, `DocumentType` | no `@@unscopables` (§3.7.3 step 11) | `PrototypeShape` | the same |

The members of `Window` and of the worker scopes are on the prototype, and the spec puts those of a `[Global]`
interface on the global object (§3.7.3 step 12). Members are the hook's and not the installer's, so no row says
this. `#11-webidl-global-interface-members-own` has it (§7.1).

### §5.5 Realms and secure contexts

**One declaration.** `exposed` holds what the IDL says. This table is the only place where exposure is declared.
PR-E of L3's brand-check plan is replaced by PR 6 of this plan (PM 3668), and the shared enum has no exposure
(§5.1).

**Window-only interfaces in workers.** PRs 2 to 5 keep today's behaviour: the 34 rows of D11 carry
`Overexposed { workers }`. PR 6 turns each of these entries into `PrototypeStays { workers }`. So in a worker the
function and the binding are gone, and the prototype stays alone. It stays because a worker's VM is bound to an
internal document, and wrappers of that document may still need it. Both entries name
`#11-worker-scope-exposes-window-only-interfaces` (owner L3). L3's PR on the cause removes the entry and with it the
prototype. From then on these rows get nothing in a worker. The slot's date, 2027-02-28, is when it is looked at
again and not when that PR lands.

Some `Exposed=Window` prototypes are alone in a worker today: those of `Node`, `Element`, `DocumentFragment`,
`ShadowRoot` and `HTMLElement`, and those of §4.4 that `register_globals` makes outside a branch by scope (most of
them). Their rows carry
`PrototypeStays { workers }` from the PR that adds the row, with the same slot and the same end. So §2's R × O has
these exceptions and no others, and each is an entry that test 4 of §9 lists. I × G has none: the two gated
interfaces are not in workers.

**Interfaces that workers lack.** The four of D12 stay as they are, with `Absent`: `Worker` in a dedicated worker with
`#11-nested-dedicated-worker`, and the service worker ones with `#11-service-worker-interfaces-in-workers`. They need
behaviour behind them and not only a binding.

**Branches by scope.** `register_globals` has eight `if` on the kind of the global and one `match`. The declaration
holds the exposure from PR 2 on, so the `if` go before PR 6:

| Branch around | Deleted by | What moves |
|---|---|---|
| `register_storage_global`; `register_storage_event_global` | PR 2 | the gate by spec level becomes `level` in the two rows, and the `cfg` goes to the rows (§5.1) |
| `register_media_query_list_global` | PR 2 | |
| `register_screen_global`, `register_visual_viewport_global` | PR 2 | |
| `register_dom_parser_global`, `register_xml_serializer_global` | PR 2 | |
| the function of `Element`, `register_custom_element_registry_global`, `register_html_element_constructor`, `register_foreign_element_prototypes` | PR 2 | the object `customElements` goes to the Window arm of the `match` |
| `register_service_worker_globals` (`is_service_worker`) | PR 2 | the object `clients` goes to the service worker arm of the `match` |
| `register_cssom_sheet_prototypes` | PR 3 | PR 2 takes its interfaces, and PR 3 the prototypes of `CSSStyleSheet` and `StyleSheetList` |
| the `match` | stays | PR 2 takes `Worker` and the three service worker interfaces out of it, and PR 3 the prototypes of `Document`, `Window` and the worker scopes |

Three sites have such a branch in their own file: `Node` (`host/node_proto.rs`), `DocumentFragment`
(`host/document_fragment_proto.rs`) and `ShadowRoot` (`host/shadow_root_proto.rs`). PR 2 deletes these with the sites.
Two more files branch by scope while they build a prototype. `host/attr_proto.rs` chooses the parent of `Attr`; PR 3
deletes that branch, and `ParentUnlinked` says it. `host/element_proto.rs` installs `insertAdjacentHTML` and
`hasAttributes` in a Window only; that is a member and not an interface, so the branch stays in the hook.

The `match` that stays installs no interface. It links the global object to its prototype and makes the objects that
exist once per global (`navigator`, `location`, `history`, `performance` and the like), with the data of each kind of
global. No interface is declared exposed or not exposed there, so it is no second declaration of exposure, and it
stays (PM 3672). PR 6 checks that no other branch by scope is left in `vm/globals.rs`.

**Spec level of the unpublished rows.** PR 3 gives them all `Modern`, which is today's behaviour: the prototypes of
`HTMLCollection`, `NodeList` and `HTMLOptionsCollection` exist in every mode, and
`alloc_collection` relies on that. Whether such an interface is legacy is decided when it is published, with
`#11-dom-interface-objects-exposure`.

**Secure contexts.** `[SecureContext]` applies to seven interfaces here: `Cache`, `CacheStorage`, `CryptoKey`,
`SubtleCrypto` and the three of D4. Their rows carry `SecureContextNotGated`, which names
`#11-secure-context-window-interface-gating`. From PR 3 the row of `ServiceWorkerGlobalScope` carries it too. Test 4
of §9 reads these entries. The VM knows the answer at creation for a worker. For a Window it does not: the answer
comes from the document, which is bound later. That slot adds the condition, for every realm at once, and removes the
entries. For it, the secure context of a Window has to be known before its VM is made.

### §5.6 IsConstructor

Web IDL makes every interface object with steps that throw when it is constructed, and says it throws "both as a
function and as a constructor". So it has [[Construct]], and IsConstructor is true (ECMA-262 §7.2.4; §10.3 says a
built-in function has [[Construct]] only where it is described as a constructor, and Web IDL describes it so). The
VM answers false.

The change is in `vm/construct_admission.rs`: `is_constructor` also accepts `IllegalConstructorNative`.
`admit_construct` still refuses it with the same message, and `call_dispatch` refuses it in every mode. So every path
that asks `is_constructor` and then constructs still ends in "Illegal constructor". The `%TypedArray%` statics and the
species of a typed array ask `is_constructor` and do not construct: they walk the prototype chain of the constructor
(`#11-vm-typed-array-create-construct`). PR 7 sends that walk through `admit_construct` first.

What script sees: `class X extends Crypto {}` is defined and `new X()` throws. `customElements.define('a-b', Crypto)`
no longer fails at the IsConstructor step. This does not depend on the installer.

### §5.7 The other users of the identity

Three plans share `PlatformInterface` (PM 3696). A PR that adds a variant writes the answer of every user that is on
main by then: the row of this plan, the `match` of the brand check, and `platform_body` of S2a-2. What each of the
other two keeps and what this plan gives it:

- **L3's brand check** (`docs/plans/2026-11-vm-host-receiver-brand-check.md` on the branch
  `vm-host-brand-check-plan`). Its `Installer` installs members with their brand, and it is what a `members` hook
  calls with the pair's prototype. It makes no interface object, no prototype and no constructor: the installer of
  this plan makes all three, and a constructor's function carries no brand, since Web IDL has no receiver step for it.
  Its choice of a wrapper's prototype is `nearest_prototype` of §5.2. Its enum has no exposure (PM 3668) and no other
  column.

  If L3's PR-1 lands before PR 2, it brings three things (PM 3707): (i) the enum, with the variants it uses and their
  parents (PR 2 then writes their rows, §5.1); (ii) the one function that follows parents, `nearest_prototype`, with
  that name and those arguments, reading the fields of today, and calling `ensure_style_prototype` for
  `CSSStyleDeclaration`; (iii) the `Installer` for members only. Constructors stay where they are. PR 2 then changes
  only where (ii) reads, from the fields to the table, because some parents have no field (`CSSRule`,
  `CSSGroupingRule`, `CSSConditionRule`). So there is one function that follows parents from the first day.
- **S2a-2** (`docs/plans/2026-12-serialized-value-and-idb-storage.md`). Its kind `ObjectKind::PlatformObject` (NEW)
  holds the interface as an opaque `HostBrand` (NEW), which one host conversion turns into the shared
  `PlatformInterface`, and its answer per interface is `platform_body` (NEW), a `match` of its own in the VM. Its
  census walks the functions on the global object as test 5 of §9 does. The two ask different questions (is the kind
  of an instance stated; was the function made by the installer), so both stay, and PR 2 or S2a-2, whichever is
  second, makes them read the same list of ECMA-262 names.
- **P0** of the same plan gives prototypes a constructor of their own, `alloc_prototype_object` (NEW). For an
  interface prototype object its callers are phase 1, `alloc_scope_prototype` and `nearest_prototype`, and no hook.
  The second of these allocates without a parent (§5.2), so the form that is agreed takes an optional parent.
- **The namespace program** (CS lane, PM 4530) does not add a variant. It fixes the interface of an element whose
  namespace is null or any other URI: `Element`. When PR 3 moves the choice of a wrapper's prototype to the pair table,
  the code of that program reads the same table through `nearest_prototype`, and keeps no choice of its own.

## §6. PRs

Eight invariants meet, so this is a program of small PRs and not one PR ("Edge-dense work" in CLAUDE.md). Moves and
behaviour changes are never in the same PR. The edges between the PRs and to other work are at the head of the plan.

**What belongs to a row comes with the PR that writes the row.** The table below says PR 3 for the unpublished
prototypes. If L3's PR-1 or another plan has made some of them variants before PR 2, PR 2 writes those rows (§5.1),
and with each row its old site, its branch by scope in `vm/globals.rs`, its mark in `Made` with test 8, its `Open`
entries in the list of test 4, and its question to the code (a worker and `ensure_style_prototype`, §5.3).

| PR | Content | Behaviour | Files of other lanes |
|---|---|---|---|
| 1 | A test that records, for each realm, every interface object and prototype on the global object and `WebAssembly`, and the prototypes of §4.4: own keys with attributes, both parents, `length`, class string, constants. It records the order of the own keys too, and the order in which the globals are defined, apart from the rest ("The record" below). | none | none |
| 2 | The mechanism, the enum of §5.1 (it is on main with 21 variants; PR 2 extends it), and all 130 interfaces moved to it, the five of the DOM lane among them, with what they have (§5.4). The rows of the two parents that the VM lacks, `NodeRange` and `AbstractRange`, and of the variants on main that have nothing in the VM (`Absent`, §5.1). The pair table and its root; `fills` keeps the old fields as a copy. `install_ctor`, its wrappers, `css_interface` and `wire_rect_constructor` are deleted. `create_illegal_constructor_function` becomes private to the installer, and `create_illegal_interface` and `create_constructor_only_function_with_arity` go. Seven of the eight branches by scope in `vm/globals.rs` go (§5.5). | none but the order of keys ("Key order" below) | `elidex-plugin` (the enum); DOM (`events*.rs`, `events_modern/`), CS (`headers/`, `request_response/`, `cache/`, `readable_stream/`), CI/tools (`indexeddb/`), L3 (`range_proto.rs`, `static_range_proto.rs`, `custom_elements/`, `foreign_elements.rs`, `intersection_observer.rs`), L1 (`cssom_sheet/`) |
| 3 | The unpublished prototypes of §4.4 that have no row yet get one (how many depends on what PR 2 had to take), that of `CSSStyleDeclaration` with `OnFirstUse`, those of the two worker scopes with `BeforeInstaller`. The 195 fields, `html_element_constructor` and their hand-written roots go, and every use goes through the table's reads (§5.3). `fills` goes. The last `if` by scope in `vm/globals.rs` goes (§5.5). | none | nearly every file under `vm/host/`, one expression at a time |
| 4 | `length`, class strings, function parents, the service worker prototypes, `constructor` on `WebAssembly` (B1–B4, B7). `Open::Interim` and its entries go. The `constructor` of the prototypes of the three `WebAssembly` error classes, outside the installer, with a red test first (B11). | yes | none, the change is in the installer, in rows and in `vm/host/wasm/errors.rs` |
| 5 | Constants, each from its owner (§4.5), those of `Node` taken over from `install_node_constants`, and `NodeFilter` (B5, B6, B8) | yes | rows in DOM, CS and L3 files; `NodeKind::node_type` in `elidex-ecs` becomes `const` |
| 6 | Window-only interface objects leave workers (B10): `Overexposed` becomes `PrototypeStays` (§5.5); `NodeFilter` has no prototype and just loses the entry. No branch by scope around an interface is left in `vm/globals.rs`. | yes | none. L3 has agreed (PM 3668) and removes the prototypes with the cause. |
| 7 | IsConstructor (B9). Landed (#1582). | yes | none |

**Why PR 2 is one PR.** The ruling says the sites move together and no choice stays. A move per family leaves two ways
until the last family lands, in every lane's files. The diff is wide but each site has the same shape, and PR 1's test
proves that nothing changed but the order of keys. One commit per family keeps it readable. The facts files stay the
same in every one of these commits, so no commit undoes a parent, a `length` or an attribute that a later one restores.

**The record.** PR 1's test compares the VM with files in its directory, two for each realm. The objects are the global
object, `WebAssembly`, and the interface objects and prototypes.

- `<realm>.facts.txt`: one line for each own key of each object, sorted, with attributes and, for a constant, the
  value. A function that a property holds, or that gets or sets it, is shown with its `name` and `length`; one that
  several properties share is described once and named at the others, so a lost alias shows. Then the parent of the
  object, its `length` and its class string, each "absent" where it has none, and the `CallShape` of a function.
- `<realm>.order.txt`: one line for each object, with its own keys in the order in which script sees them. The line
  of the global object shows the order in which all globals are defined.

The test also checks that the keys of a line in the order file are the keys of that object in the facts file. So a
key cannot be added or lost in the order file alone.

The record is scaffolding for this program. It lives from PR 1 until the program's last PR has landed, and that PR
deletes it; tests 1 to 8 of §9 and the tests of B1 to B11 stay. While it lives, every member that any lane adds or
changes on a prototype changes a line of the facts files. So the failure message of the test gives the one command
that writes the files again, and two lanes that both changed the files
settle the conflict by running that command.

**Key order.** In PR 2, `constructor` comes after the members on every prototype (Web IDL §3.7.3 step 14), and a
parent is defined on the global object before its children (Web IDL §3.8, define the global property references,
step 2). These two come from the spec. The rest of the order in which the globals are defined is the table's, and
VM-defined. Script can see all of it with `Object.getOwnPropertyNames`, and it is the one visible effect of PR 2. So
PR 2 changes the order files and leaves the facts files as they are, byte for byte, and `git diff --stat` of PR 2
shows that the change is order only. In PR 3 the same rule holds.

**Not blocking other lanes.** Both move PRs (2 and 3) edit files that the DOM, CS and CI/tools lanes changed in the
last days. The driver asks the PM for a slot between their landings, cuts the branch that day, and tells the lanes
when it starts. A lane that adds an interface before PR 2 uses the old helper, and PR 2 moves it. What stops the old
ways after PR 2 is in §5.3.

**Files over 1,000 lines.** `VmInner` has a slot of its own for this question, `#11-vm-inner-substruct-decomposition`
(VM P4). The pair table is the cohesion seam for the prototype fields, so PR 3 takes that part of the slot: 195 fields
leave `vm/mod.rs` (2,756 lines), with their rows in the flat lists of `vm/gc/collect.rs` (1,603) and `vm/init.rs`
(976). What is left of `VmInner` stays with the slot. Nothing is split before PR 2: PR 2 leaves `vm/globals.rs` (1,000)
smaller and adds one field, the table. `vm/well_known.rs` (1,607) is a flat name table and loses the names nobody
reads. `vm/tests/tests_css_style_declaration.rs` (1,025) changes in one line, the read of the field. The driver
confirms this for each PR against the tree of that day.

## §7. Slots

Owner and date are those of the ledger on 2026-12-26. "Decided" is a decision of the PM that the ledger does not
show yet, and "proposed" is what this plan asks for.

| Slot | Owner, Re-eval-date | This plan | Why, and what to write in the ledger |
|---|---|---|---|
| `#11-dom-interface-objects-exposure` | VM P4, 2027-01-31 (PM 3704) | partly | The mechanism lands here. `Node`, `Element`, `DocumentFragment` and `ShadowRoot` are published. From PR 2 the rest is published by changing rows. Proposed: it also receives the 12 prototypes of §4.4 that have no slot, and the spec level of the live collections (§5.5). |
| `#11-eventtarget-constructor` | DOM-Codex, 2027-01-31 | done by #1600 | PR 2 moves it, and PR 4 links the function of its 14 children (§5.4). |
| `#11-interface-ctor-prototype-wiring-convergence` | none | closed by PR 2 | The same defect under an older name. |
| `#11-vm-inner-substruct-decomposition` | VM P4, 2027-01-31 | partly, by PR 3 | The prototype fields leave `VmInner` (§6). |
| `#11-webidl-interface-object-isconstructor` | VM P4, 2027-01-15 | closed by PR 7 (#1582) | §5.6 settles the reading. |
| `#11-vm-webidl-constants-configurable` | VM P4, 2026-12-26; decided 2027-01-31 (PM 3659) | closed by PR 5 | Constants become data with one writer. |
| `#11-worker-scope-exposes-window-only-interfaces` | L3, 2026-12-26; decided 2027-02-28 (PM 3668) | partly, by PR 6 | The interface objects leave workers. The cause, a worker VM bound to an internal document, stays with L3, and with it the prototypes that stay in workers and their `PrototypeStays` entries (§5.5). |
| `#11-secure-context-window-interface-gating` | none; proposed VM P4, 2027-03-31 | untouched | It adds the condition for every realm at once and removes the eight `SecureContextNotGated` entries (§5.5). Proposed trigger: the secure context of a Window is known before its VM is made. |
| `#11-storage-event-mode-aware-delivery` | none, 2026-12-31 | untouched | With it, no `StorageEvent` is made where the row is gated (§2, I × G). |
| `#11-dom-api-attr-entity-model-unification` | L3, 2026-12-26 | untouched | No row waits for it any more: in a Window the prototype of `Attr` inherits from `Node.prototype` since #1613 (§5.4). |
| `#11-cssom-stylesheet-interface-missing` | decided L3, 2027-03-31 (PM 3672) | untouched | `StyleSheet` loses `Absent` and becomes the parent of `CSSStyleSheet` (§5.4). Proposed: it also publishes `CSSStyleSheet` and `StyleSheetList`. |
| `#11-css-nesting-missing` | L1, 2027-01-15 | untouched | The PR that makes `cssRules`, `insertRule` and `deleteRule` work on a style rule also links `CSSStyleRule` to `CSSGroupingRule` and removes `ParentUnlinked` (§5.4). |
| `#11-cssstyleproperties-interface` | L3, 2027-01-31 | untouched | Proposed: it ends `OnFirstUse` of `CSSStyleDeclaration` and makes the measurement of §5.3. |
| `#11-webidl-global-interface-members-own` | L3, 2027-03-31 | untouched | It receives `WorkerGlobalScope` (§5.4) and the members of the `[Global]` interfaces (§7.1). |
| `#11-window-platform-object-rigor-engine-wide` | none, 2026-12-31; decided 2027-03-31 (PM 3659) | untouched | See §7.1. |
| `#11-webidl-operations-not-enumerable` | DOM, 2027-02-28 | untouched | Operations are installed by the member helpers, which the hooks go on using. |
| `#11-range-interface-prototype-chain` | L3, 2026-12-31 | untouched, but smaller | `AbstractRange` and `NodeRange` lose `Absent`, and members move to them. Better after PR 2. If L3 goes first, PR 2 moves the result. |
| `#11-html-unknown-element-interface` | L3, 2026-12-31 | untouched | A new row, and a choice of prototype when the wrapper is made. The second part is instance creation. |
| `#11-htmlframesetelement-interface` | none, 2026-12-31 | untouched | As above. It is a compat interface, and elements have `HtmlSpecLevel`: its row needs a third kind of `LevelSource` and a function that gives the level, which does not exist. |
| `#11-html-marquee-element-interface`, `#11-svg-interfaces-incomplete`, `#11-quotaexceedederror-interface` | L3, 2026-12-31; DOM, 2027-03-31; L3, 2026-12-31 | untouched | New rows. |
| `#11-navigator-interface-object-branding` | none | not touched | No PR here adds the missing interfaces. Whoever adds them may use the table: a variant and a row each. |
| `#11-nested-dedicated-worker` | VM P4, 2027-01-31 | untouched | It removes `Absent` from `Worker` in a dedicated worker (§5.5). |
| `#11-shadow-scoped-custom-element-registry`, `#11-idbversionchangeevent-constructor` | none | untouched | Each turns a `Refused` row into `Constructor`. |
| `#11-ce-registry-get-name` | VM P4, 2027-01-31 | untouched | A missing operation, in the member hook. |
| `#11-builtin-ctor-length-uniform` | none | untouched | It is about ECMA-262 constructors. |
| `#11-vm-native-error-prototypes` | VM P4 | closed by E2 of the native-error program | The functions of the three `WebAssembly` error classes inherit from %Error% (ECMA-262 §20.5.6.2). PR 4 corrects only their `constructor`. |
| `#11-elidex-js-no-default-features-support` | VM P4, 2027-01-15 | untouched | The build without `engine` keeps its `EventTarget` prototype outside the installer (§11). |

New slots. The first two are decided (PM 3659: Owner VM P4, Re-eval-date 2027-03-31), the last two are proposed with
the same owner and date:

- `#11-service-worker-interfaces-in-workers` (NEW): `ServiceWorker`, `ServiceWorkerContainer` and
  `ServiceWorkerRegistration` are `Exposed=(Window,Worker)`, and workers do not have them.
- `#11-webidl-legacy-window-alias` (NEW): `DOMRect` and `URL` have a `[LegacyWindowAlias]` (Web IDL §3.4.11, defined by
  §3.8, define the global property references, step 3.1.4) that the VM does not define. It is a legacy name, so it
  belongs behind the compat gate, with a level of its own and not that of its interface's row.
- `#11-window-named-properties-object` (NEW) and `#11-webidl-prototype-unscopables-and-immutable` (NEW): the last
  three lines of the table of §5.4.

### §7.1 `#11-window-platform-object-rigor-engine-wide`

The slot is about attributes of `Window`: `[Replaceable]` ones that do not give way to a value, and `customElements`
as a data property. An attribute of the global object is a member. It is not an interface object, and this mechanism
does not install it. So the slot is outside, and finishing this plan does not close it.

It overlaps `#11-webidl-global-interface-members-own` (owner L3, 2027-03-31), which already says that the own
accessors and the `[Replaceable]` setter must come together. `#11-window-platform-object-rigor-engine-wide` is extended
to 2027-03-31, with that slot as the receiver. Text:

> **Extended (2026-12-26, VM P4, installer plan §7.1)**: not covered by the interface object installer, which installs
> interface objects and not members of the global object. Receiver: `#11-webidl-global-interface-members-own`, because
> `[Replaceable]` and own accessors must land together (Web IDL §3.7.6). `customElements` as an accessor is part of
> that work. Re-eval-date 2027-03-31.

## §8. Behaviour changes and their tests

Each is a correction against the spec. "Red" means the test fails at the base by reading the code. Nobody has run
it yet. Tests over the table loop over the declarations and do not hold a copy of the list.

| # | Change | Spec | Test | PR |
|---|---|---|---|---|
| B1 | Every interface object has an own `length`, { ¬W, ¬E, C }. | §3.7.1 steps 4–6 | Every row: the value declared, and the attributes. Fixed samples: `Event` 1, `File` 2, `Blob` 0, `Crypto` 0, `IDBVersionChangeEvent` 1. Red. | 4 |
| B2 | Every prototype has its class string, { ¬W, ¬E, C }, unpublished ones too. | §3 (class string), §3.7.3, §2.2 (qualified name) | Every row: the tag is the qualified name. Samples: `Object.prototype.toString.call(new Headers())` is `[object Headers]`; an element from the parser; `WebAssembly.Module`. Red. | 4 |
| B3 | The function inherits from its parent's function. | §3.7.1 steps 2–3 | Every row with a published parent, except those with `ParentUnlinked`. Samples: `MouseEvent` → `UIEvent` → `Event`, `File` → `Blob`, `FileReader` → `EventTarget` (this one rewrites the test that fixes the value of today, §5.4). Red. | 4 |
| B4 | The three service worker prototypes inherit from `EventTarget.prototype`. | §3.7.3 step 3 | Prototype identity, and `navigator.serviceWorker.addEventListener` receives an event. Red. | 4 |
| B5 | Constants are { ¬W, E, ¬C } on both objects. | §3.7.5 | Every constant of every row, compared with the names and values of §4.5 written out in the test, not with the row; `'use strict'; delete WheelEvent.DOM_DELTA_PIXEL` throws a TypeError (ECMA-262 §13.5.1.2), and the constant is still there. Red. | 5 |
| B6 | The missing constants of `Event`, `KeyboardEvent`, `DOMException` and `CSSRule` are there (§4.5). Those of `Node` stay as they are, and `Node.prototype` in a worker still has none (§5.1). | §3.7.1 step 13, §3.7.3 step 13 | `Event.AT_TARGET` is 2, `KeyboardEvent.DOM_KEY_LOCATION_NUMPAD` is 3, `DOMException.INDEX_SIZE_ERR` is 1, `CSSRule.NAMESPACE_RULE` is 10, and the same on the prototypes. Red. `Node.ELEMENT_NODE` and `document.ELEMENT_NODE` are 1, green before and after. | 5 |
| B7 | `constructor` on the `WebAssembly` prototypes is { W, ¬E, C }. | §3.7.3 step 14 | Every row. Red for five. | 4 |
| B8 | `NodeFilter` is a function that throws a TypeError, and no constructor. | §3.11.1; ECMA-262 §10.3 | `typeof NodeFilter`, `length` 0, call and `new` throw, no `prototype`, and `class X extends NodeFilter {}` throws. Red for the first two. All green from PR 5, and still after PR 7. | 5 |
| B9 | An interface without a constructor operation is a constructor for IsConstructor. | §3.7.1; ECMA-262 §7.2.4, §10.3 | Every such row: `class X extends I {}` is defined, and `new X()`, `new I()` and `I()` throw. Red for the first. One case for each other caller of `is_constructor` with such an interface: `customElements.define`, a species constructor, the `%TypedArray%` statics and NewPromiseCapability (`vm/natives_promise_capability.rs`). Each still ends in a TypeError. | 7 |
| B10 | The 34 Window-only interfaces and `NodeFilter` are absent in both kinds of worker. The prototypes that stay there lose their `constructor` and their constants (`Range`, `WheelEvent`, `KeyboardEvent`, `CSSRule`; §5.1). | §3.3.7, §3.8 | The worker lists of `tests_global_object_record.rs` lose `WINDOW_ONLY_ALSO_IN_WORKERS`. Red. | 6 |
| B11 | `constructor` on the prototypes of `WebAssembly.CompileError`, `LinkError` and `RuntimeError` is { W, ¬E, C }. | WebAssembly JavaScript Interface §5.10; ECMA-262 §20.5.6.3.1, §18 | The attributes for the three, and that the value is the constructor. Red for the attributes. | 4 |

**What a page can notice.** Both follow the spec.

- B2: `Object.prototype.toString.call(x)` gives `[object File]` or `[object Window]` where it gives `[object Object]`
  today, and so does `String(x)` where the interface has no stringifier. A script that recognises a platform object
  by this string now does so. A script that takes everything with `[object Object]` for a plain object no longer
  walks or copies platform objects that way.
- B10: in a worker, `typeof Range` is `"undefined"`, and naming one of the 35 globals is a ReferenceError. A script
  that asks for `MutationObserver` or `UIEvent` to learn whether it runs in a window now gets the right answer, and a
  worker script that made such an object fails at that line.

## §9. Acceptance

**Table tests** (in every realm and engine mode). Each names the PR that adds it:

1. (PR 2) A row's parent comes before it. The exposure set of a child is a subset of its parent's, and the parent's
   gate admits whenever the child's does. For every row that has a prototype in a realm, a parent that the IDL exposes
   there has one too, or its row is `Absent` there. Where the IDL does not expose the parent (a row with
   `PrototypeStays` or `Overexposed`), the parent has a prototype too, or its row is `Absent` in the realms where it
   is exposed (`Range` in a worker).
2. (PR 2) The table and the realm agree, in both directions. From the table: for each row that has a pair in this
   realm, the value of the binding on its holder is the table's function, that function's `prototype` is the table's
   prototype, and that prototype's `constructor` is the function. A row that has the prototype alone, or nothing, has no
   own binding on its holder, and its prototype has no own `constructor`. From the realm: each function that test 5
   takes for an interface object is the function of the row with its name, and no such row carries `Unpublished` for
   this realm. A test of names alone would not see an interface object made by hand next to its row; this one does.
   Control: a second function, bound by hand over a row's name in the test, makes it fail.
3. (PR 2) The prototype's parent is the prototype of the first interface above it that has one in this realm, else
   %Object.prototype% (%Error.prototype% for `DOMException`), except for the rows with `ParentUnlinked` or `Interim`.
   For a row with `ParentUnlinked` it is the prototype of the interface that the entry names. The test walks `parent()`
   itself and compares. For an `OnFirstUse` row, tests 1 and 3 ask `nearest_prototype`
   first. (PR 4) The function's parent is the parent's function where the parent has one in this realm. The exceptions
   are the open set of test 4, cut to this realm. For a row with `ParentUnlinked` it is the function of the interface
   that the entry names, or %Function.prototype% if it names none.
4. (PR 2, longer from PR 3) The open set, among the rows that have an interface object, is the three names of §5.4, and the rows whose prototype differs are those of
   its table. The set of every `Open` entry equals a list in the test, with slots, the
   `SecureContextNotGated` ones among them. This is the one hand-written list, and its purpose is that a change to
   it is seen in review. The realms of `Unpublished` and `Absent` are in `exposed`, those of
   `Overexposed` and `PrototypeStays` are not.
5. (PR 2) Every function on the global object or on `WebAssembly` that has an own `prototype` is in the table or in
   the test's list of ECMA-262 names. The three `WebAssembly` error classes are in that list, as named exceptions.
   This is what finds a new site that wires by hand.
6. (PR 2) After a collection with every global deleted, each pair in the table is still alive. (PR 3) The field list
   of §5.3. In PR 2 each old field equals its table entry.
7. (PR 2) The rows and the enum agree. The build checks that every variant has a row, or the arm "no row" of a `cfg`
   (§5.1). The test checks the other side: each row is the row that the `match` gives for its variant, no name is
   there twice, and a row is `Refused` exactly when it has `ConstructorRefused`. If S2a-2 has landed with a test for
   its own variants, PR 2 joins the two (PM 3696).
8. (The PR that writes the first such row.) The rows that are not `ByInstaller` are the two worker scopes and
   `CSSStyleDeclaration`, written out in the test. `nearest_prototype` for `CSSStyleDeclaration` gives the same object
   before and after a page has used a style, and that object is the prototype of the page's style declaration.

**Checking the declarations against the IDL.** The table tests cannot find a wrong declaration. The driver compares
every row with the IDL, with the script of Appendix A changed to read the declarations and `parent()` of the enum,
and puts the output in the PR: name, parent, exposure and `[SecureContext]` in PRs 2 and 3, `length` in PR 4,
constants in PR 5. In PRs 2 and 3 the output lists the rows with `Interim` apart: there the declaration agrees with
the IDL and the VM does not yet. It is not a CI step, since it needs the network.

**Each move PR** (2 and 3): the facts files of PR 1's record do not change. The order files may, and nothing else in
the test's expectations does. PRs 4 to 6 change the facts files, and each changed line belongs to a row of §8.

**Feature profiles** (PRs 2 and 3): `cargo run --locked -p elidex-feature-profiles` is green. It builds `elidex-js` in
its declared profiles, `browser` and `app`. In `app` (`engine` without `compat-webapi`) the two rows of the Web
Storage family are not compiled.

**Branches by scope**: after PR 3, one line is left of the nine that `/usr/bin/grep -nE
'self\.(global_scope_kind|is_service_worker)' crates/script/elidex-js/src/vm/globals.rs` gives today: the `match` of
§5.5.

**Cost of creating a VM.** A release test binary creates 200 VMs of each kind of scope and drops them. Instructions
come from `/usr/bin/time -l` (three runs, median). Time is the median of 11 runs, alternating with the base. The
base is measured before PR 2, and the limits are fixed then. Until then these are provisional. A PR's own limit is
against the base of that PR, and the last line is against the base of PR 2:

| PR | Instructions | Time |
|---|---|---|
| 2 | 1.01 | 1.02 |
| 3 | 1.01 | 1.02 |
| 4 | 1.02 | 1.02 |
| 5 | 1.01 | 1.01 |
| 6 | 1.00 for a Window, and no more than before for a worker | the same |
| 7 | 1.00 | 1.00 |
| PRs 2 to 7 together, for a Window | 1.03 | 1.03 |

The limits of the single PRs add up to more than the last line, so the last line is the one that binds. PR 4 adds
at most one property to a prototype and one to a function for each row, so a larger rise means a shape is copied for
every row. Look there first. If the noise of the base is larger than a limit, the PR says so and raises the number of
runs, not the limit.

## §10. Decisions

Source: the architect's structure review of 2026-12-26 (r1, at `5a8a1996e`), §2 and §4. For 3, also PM 3668.

1. The declarations live in the VM (`vm/interfaces/` and `vm/host/`). `level` reads the existing source of the spec
   level and holds no copy.
2. The move of all interfaces (124 then, 130 now) is one PR (PR 2), with one commit per family.
3. This plan corrects the realms of the interface objects, in PR 6. L3 keeps the cause, and the prototypes stay in
   workers until L3 has removed it.
4. The pair table replaces the prototype fields (194 then, 195 now), in PR 3.
5. `[SecureContext]` stays with `#11-secure-context-window-interface-gating`. The shape for that slot is to decide the
   secure context of a Window before its VM is made, and to gate everywhere.
6. This plan writes the rows of the unpublished prototypes, in PR 3.

One of these is narrower in the plan than in its wording here. For 1, the declarations live in the VM and the
identity of an interface lives below it (§5.1, PM 3696).

## §11. Not checked

- For PRs 2 to 6 nothing was built or run. Every "red" in §8 and every "no change" in §6 comes from reading. The counts
  of the revision of 2026-12-30 come from PR 1's record on `a30be9f5e`.
- The cost of creating a VM today has not been measured.
- Existing tests that would change were searched by text only. `tests_global_object_record.rs` changes in PR 6.
  Others may too.
- Which code in worker VMs needs the prototypes of Window-only interfaces. PR 6 keeps them all.
- Whether a member hook reads, when it runs, an object that `register_globals` makes after the install point.
  `ArrayBuffer`, the typed arrays and `DataView` are registered later today. PR 2's plan lists such hooks; for an
  ECMA-262 object the registration moves before the installer, and for a prototype §5.2 says what happens.
- The build without `engine`. It only has the `EventTarget` prototype, with three stubs. The installer is behind
  `engine`, so `register_event_target_prototype` stays for that build alone, and its removal belongs to
  `#11-elidex-js-no-default-features-support`. L3's brand-check plan makes the same split in its PR-1.
- What the record costs the other lanes between PR 1 and the end of the program (§6): one regenerated file per realm
  for each change of a member, and conflicts in those files between lanes. Nobody has counted the changes of a week.
- The constructor census of R-NAT (`docs/plans/2026-11-vm-native-construct-contract.md`) counts constructors
  through `register_event_subclass`, `register_descendant` and `wire_rect_constructor`, which PR 2 deletes. After
  PR 2 its script must count the `steps:` of the rows.
- The form of `alloc_prototype_object` in P0 of the serialized-value plan (§5.7) is not agreed yet.

## Appendix A. The check of the declarations against the IDL

It compares parent, exposure, `[SecureContext]` and `length` of every row of §4.2 with the IDL that webref has. From
the root of the checkout:

```sh
P=docs/plans/2026-12-vm-interface-object-installer.md
awk '/^```python/{on=1;next} /^```/{on=0} on' $P | python3 - . $P                    # the table
awk '/^```python/{on=1;next} /^```/{on=0} on' $P | python3 - . $P Event Node Attr    # facts of single interfaces
```

Result on 2026-12-30: "130 rows, 356 IDL files, 0 rows differ". Control: with a wrong `length` for `Blob` and
without "secure" for `Cache` in a copy of the plan, it reports these two rows. The second form gave the facts of §4.4
and §4.5: parent, exposure, `length`, constants with their values, legacy extended attributes.

```python
# usage: python3 - <repo> <plan> [name ...]   (with names: print their facts)
import re, sys
from concurrent.futures import ThreadPoolExecutor
repo, plan, *names = sys.argv[1:]
sys.path.insert(0, repo + "/.claude/tools")
from _webref.sources.webref_data import fetch_bytes, fetch_json

DECL = re.compile(r"(partial\s+)?(callback\s+interface|interface\s+mixin|interface|namespace)\s+(\w+)"
                  r"\s*(?::\s*(\w+))?\s*\{")
ATTRS = r"(?:\[.*?\]\s*)?"

def split(text, sep):                      # at `sep`, outside brackets
    out, depth, cur = [], 0, ""
    for c in text:
        depth += (c in "([{<") - (c in ")]}>")
        if c == sep and not depth: out.append(cur.strip()); cur = ""
        else: cur += c
    return out + ([cur.strip()] if cur.strip() else [])

def attributes(text, end):                 # the [...] list just before a declaration
    head = text[:end].rstrip()
    if not head.endswith("]"): return []
    depth, i = 0, len(head)
    while True:
        i -= 1
        depth += (head[i] == "]") - (head[i] == "[")
        if not depth: return split(head[i + 1:-1], ",")

files = {r["idl"]: r["shortname"] for r in fetch_json("index.json")["results"]
         if r.get("idl") and r["shortname"] != "DOM-Level-2-Style"}      # replaced by cssom-1
with ThreadPoolExecutor(4) as pool: texts = list(pool.map(fetch_bytes, files))
defs, mixins = {}, {}
for text in texts:
    text = re.sub(r"//[^\n]*|/\*.*?\*/", " ", text.decode(), flags=re.S)
    for m in DECL.finditer(text):
        depth, end = 1, m.end()
        while depth: depth += (text[end] == "{") - (text[end] == "}"); end += 1
        body = split(text[m.end():end - 1], ";")
        defs.setdefault(m[3], []).append((bool(m[1]), m[4], attributes(text, m.start()), body))
    for a, b in re.findall(r"(\w+)\s+includes\s+(\w+)\s*;", text): mixins.setdefault(a, set()).add(b)

def required(args):                        # arguments before the first optional or variadic one
    n = 0
    for a in split(args, ","):
        a = re.sub("^" + ATTRS, "", a)
        if a.startswith("optional") or "..." in a: break
        n += 1
    return n

def facts(name):
    whole = [d for d in defs.get(name, []) if not d[0]]
    assert len(whole) == 1, (name, len(whole))
    _, parent, attrs, _ = whole[0]
    exposed = next(a.split("=")[1].replace(" ", "") for a in attrs if a.startswith("Exposed"))
    own = [m for d in defs[name] for m in d[3]]
    mixed = [m for x in mixins.get(name, ()) for d in defs[x] for m in d[3]]
    ctors = [re.match(ATTRS + r"constructor\s*\((.*)\)$", m, re.S) for m in own]
    lengths = [required(c[1]) for c in ctors if c]
    consts = [re.match(ATTRS + r"const\s.*?(\w+)\s*=\s*(\S+)$", m, re.S) for m in own + mixed]
    return (parent or "none", exposed + (", secure" if "SecureContext" in attrs else ""),
            str(min(lengths)) if lengths else "0, no constructor",
            [(c[1], c[2]) for c in consts if c], [a for a in attrs if a.startswith("Legacy")])

for name in names: print(name, *facts(name))
if not names:
    table = open(plan).read().split("### §4.2")[1].split("### §4.3")[0]
    rows = [[c.strip() for c in line.strip("|").split("|")] for line in table.splitlines() if "| `host/" in line]
    wrong = [(r[0], r[2:5], facts(r[0])[:3]) for r in rows if tuple(r[2:5]) != facts(r[0])[:3]]
    print(f"{len(rows)} rows, {len(texts)} IDL files, {len(wrong)} rows differ", *wrong, sep="\n")
```
