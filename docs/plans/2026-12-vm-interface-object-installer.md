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
