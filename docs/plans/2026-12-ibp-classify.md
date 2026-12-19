# IBP-classify — classification by kind on the `HtmlElementHandler` seam (node plan-memo)

Node `IBP-classify` of the inline-box predicate prereq program (`docs/plans/2026-09-inline-box-predicate.md`, approved
by #526 at rev 73; "the parent", "IBP"). The parent's decisions bind here (its approval scope, parent `:3-9`). This
memo applies the parent's node rule (parent `:1375-1386`) to the node: it **divides it into five nested PRs** and
binds each parent edge to the nested PR that supplies or consumes the edge's fact.

**Draft 4** (2026-12-20). Draft 1 (`9e6065f09`) passed the architect's structural review on one condition, the wording
of KD-6 and KD-7, and with five notes; PM 1883 answered OQ-K2, K3 and K4; draft 2 applied them, moved the additive
layer out of CL1 (KD-4) and took in the requirements of the box-generation predicate's memo (§5.6). The plan-review of
draft 2 (`a20e24b84`) returned seven findings, all accepted (PM 1959), and that of draft 3 (`603c2ccd0`) three text
findings (PM 1974); §13 says where each landed. The cut, the edges
and the owners are unchanged. Written after PM 1862 (the architect's ruling r2 of 2026-12-05,
`rulings/2026-12-05-lc3-order-oq3.md` in the PM's records, adopted as written), which rules that the node is divided
so that the F-4 program waits for the node's **first nested PR** only, and lists what that PR's plan must show (its
item 3). §4 answers item 3 condition by condition.

**Approval scope (the #526 idiom).** This memo **decides**: the nested-PR set, their order and edges and the parent
edges they bind (§5.1, §5.2); the decisions KD-1 – KD-13 (§0.4); the node invariants KI-1 – KI-10 (§2); the home and
representation kind of each seam piece (§4.1's *Home* column); which facet lands in which nested PR (§5.4); F7's
population and its assignment (§5.3). §4.1's signatures, §5.3's cells, §5.5's scope lines, §3's *Touch* column and
§6 are **input to each nested PR's plan-review**, which re-derives them. A review finding against that input changes
this memo only when it changes a decision.

**Not reopened here**: PM 1862; the parent's ratified rows (F4 – F8, F10, F16, the Home grounds, I1 – I7, §4's edges);
the user decisions (2′) and R43-B (parent §0.6 item 18).

---

## §0. Frame, premises, decisions

### §0.1 Coordinate frame

- Every code `file:line` and every count is read at **`610c1eb6`** (origin/main), with its command where it is a
  count. `git grep` is used with `-w` or fixed strings; a zero that decides something has a control beside it.
- Lines marked **[d1692a60]**, and everything §4.6 and MC-h – MC-l cite, are read at `d1692a60f` (origin/main,
  2026-12-20). Between the two, of the files CL1 edits only `elidex-form-core/src/input.rs` changed.
- Parent coordinates are the parent's own text at `610c1eb6` (the file is 1997 lines). The parent's *code*
  coordinates are `e2d62b9e` ones and are **not** carried over: §0.2 re-reads each one this memo uses.
- The F-4 umbrella (`docs/plans/2026-11-ua-defaults-in-html-element-handlers.md`) is read at `d27ff582` (rev 5.5), on
  an unpushed branch under architect review. It is cited **by section and item** (k6, k7, k19, I12, I18, I19, D-3 …,
  §7.6, §9.4), never by line. If that revision changes before it lands, §4.3 is re-read against it (§11).
- Spec section numbers were looked up with `.claude/tools/webref` (`heading`, `dfn`, `body`); the anchors are in §3.

### §0.2 Premises re-measured at `610c1eb6`

| # | Premise (source) | What holds at `610c1eb6` | Used by |
|---|---|---|---|
| KP-1 | The HTML handler registry has no caller outside `elidex-plugin` (the fact survey; parent Home grounds) | Holds. `git grep -n -e 'HtmlElementHandler' -e 'create_html_element_registry' 610c1eb6 -- crates ':!crates/core/elidex-plugin' \| wc -l` → **0**; control, the same expression over `crates/core/elidex-plugin` → 19 | KD-3, R3-2 |
| KP-2 | The factory registers six sample built-ins by bare name, no `input` (the fact survey) | Holds: `div`, `a`, `img`, `script`, `button`, `iframe` (`crates/core/elidex-plugin/src/handlers/html.rs:188-197`). The generic `PluginRegistry` keys by one string and stores static entries as `Arc<T>` trait objects too (`crates/core/elidex-plugin/src/registry.rs:14-17`, `:33-38`) | KD-3, KD-4 |
| KP-3 | `elidex-ecs` depends on `elidex-plugin`, not the reverse | Holds: `crates/core/elidex-ecs/Cargo.toml:19`; `elidex-plugin`'s `[dependencies]` list names no `elidex-*` crate (`sed -n '/^\[dependencies\]/,/^\[/p' crates/core/elidex-plugin/Cargo.toml`) | KD-5, KD-6 |
| KP-4 | `elidex-plugin` has no namespace type; `Namespace` is an `elidex-ecs` type (F-4 B30, B24) | Holds: `git grep -n -w -E '(enum\|struct\|type) Namespace' 610c1eb6 -- crates` → one hit, `crates/core/elidex-ecs/src/components.rs:29` (`Html`, `Svg`, `MathMl`). 64 files name `Namespace` (`git grep -l -w Namespace 610c1eb6 -- 'crates/**/*.rs' \| wc -l`) | KD-5 |
| KP-5 | `namespace_of` answers `Html` for a non-element (the fact survey) | Holds: `crates/core/elidex-ecs/src/dom/classify.rs:76` maps absence to `Html`; `is_html_namespace` (`:135`) gates on `is_element` (`:84`) first | KI-2, MC-a |
| KP-6 | The focus predicate decides "hidden `input`" from namespace, local name and the raw `type` (the fact survey) | Holds: `is_hidden_input`, `crates/dom/elidex-dom-api/src/focus/predicate.rs:283`, called by `is_focusable` (`:207`) at `:214`; and the `TagDefault::Input` arm at `:84` (inside `tab_index_default_for`, `:31`). Production callers of `is_focusable` (`git grep -n -w is_focusable 610c1eb6`, less tests and doc lines): `crates/script/elidex-js/src/vm/host/html_element_proto.rs:305`, `crates/dom/elidex-dom-api/src/focus/update_steps.rs:219`, `crates/dom/elidex-dom-api/src/focus/delegate.rs:135`, `crates/shell/elidex-shell/src/content/focus.rs:212` | R3-2 |
| KP-7 | The parent's two splits landed | Holds: `git log --oneline 610c1eb6 -i --grep='IBP-split'` → #537 (`dom/classify.rs`, 138 lines) and #538 | CL1's touch set |
| KP-8 | F10's composition is not on main | Holds: `git grep -n -w -e scripting_disabled_for -e ImageRequestBroken -e image_request_state -e is_replaced_element -e is_native_widget -e uses_button_layout 610c1eb6 -- crates \| wc -l` → **0**; control `-w is_base_element` → 13. IBP-sandbox's memo binds E3 to its N8 (`docs/plans/2026-09-ibp-sandbox.md:603`) | CL2's gate |
| KP-9 | `#11-document-base-url` has no umbrella plan-memo | Holds: `git ls-tree --name-only 610c1eb6 docs/plans/ \| /usr/bin/grep -c -i base-url` → **0**; control `-c -i ibp-sandbox` → 4 | CL4's gate |
| KP-10 | F7's site list is seven mappings (parent Appendix B, `:1828`) | The count holds; **every coordinate moved**, and two facts were not in Appendix B. §5.3 | KD-8 |

### §0.3 Premise drift recorded (other memos are not edited)

§10 lists these for their owners. None changes a parent decision.

- Parent Appendix B's `F7` coordinates (`:1828`) and §4.1's F7 touch rows (`:1609-1612`) are `e2d62b9e` ones; §5.3
  gives the `610c1eb6` ones.
- Parent Appendix B records how the sites disagree on keywords, not that they disagree on the element test in front
  of the keyword. The `:checked` candidate test and the labelable test read the tag string with no namespace gate
  (§5.3 MC-b), which is the open slot `#11-html-element-type-tests-without-namespace` (named at
  `crates/dom/elidex-form/src/label.rs:17-18`); and the sites compare the local name in two ways (MC-c).
- `FormControlKind::from_type_str`'s three wrong arms have a slot of their own,
  `#11-input-type-keyword-state-mapping` (named at `crates/dom/elidex-form-core/src/lib.rs:250`, `:276`), whose
  trigger CL1 fires (KD-9; OQ-K2).

### §0.4 Decisions

Each carries its rung (CLAUDE.md's order: (1) specification, (2) elidex's design principles, (3) evidence).

- **KD-1 — the node is edge-dense and is divided into five nested PRs** (§5.1): CL1 `IBP-classify-seam`, CL2
  `IBP-classify-media`, CL3 `IBP-classify-widget`, CL4 `IBP-classify-image`, CL5 `IBP-classify-replaced`.
  *Rung 2*: Edge-dense work (the parent's gate column names seven axes for the node, parent `:1365`); the parent's
  order rule — an edge is a data dependency (parent `:1388-1390`) — applied inside the node: E3's fact (F10) and
  E31's fact (the base URL) are consumed by different facts of the node (F16 / F4's canvas arm; F6), so they bind to
  different nested PRs, and what reads neither does not wait for either.
- **KD-2 — CL1 is the PR k7 calls "`IBP-classify`'s first nested PR".** It connects the seam (registry, key, lookup,
  home of the built-ins) and lands F7's `input@type` mapping whole, with a production reader. It reads no fact E3
  or E31 carries. *Rung*: PM 1862 item 1; §4.2 shows item 3.
- **KD-3 — one registry type, `HtmlElementRegistry` (NEW), replaces the string-keyed `PluginRegistry<dyn
  HtmlElementHandler>` for HTML handlers; one lookup, `HtmlElementRegistry::lookup` (NEW).** The factory
  `create_html_element_registry` is deleted with its type alias use; `PluginRegistry` stays for the traits that keep
  a one-string key. *Rung 1*: HTML §2.1.3 — "The term element type is used to refer to the set of elements that have
  a given local name and namespace" (`webref body html xml`): a one-string key cannot say which element type a
  handler is for. *Rung 2*: One issue, one way (no second HTML registry beside the generic one; I12); 後方互換性は
  維持しない. *The alternative, widening the generic type* to take a key type and a static-dispatched layer, is what
  design doc 07 §7.3.3 draws ("static table first, then dynamic"), and `PluginRegistry` does not do it at `610c1eb6`
  (KP-2). It is not taken **here**: its other users are the CSS, layout, network, DOM API and CSSOM traits, whose keys
  and built-in sets are not this node's population. The shape of KD-4 is the one §7.3.3 asks for, so this is the first
  trait to reach it and not a second mechanism to keep. Bringing the others to it needs a receiver: §8, OQ-K5.
- **KD-4 — the registry is a value whose core layer is a closed, static-dispatched set of built-ins. The additive layer
  for trait objects is not in CL1: F4-1b adds it, with its first writer.** The core layer is the enum-backed
  `HtmlBuiltin` (NEW), an opaque handle that only the lookup produces; it implements `HtmlElementHandler`.
  `HtmlElementRegistry::core` (NEW) returns the process-wide immutable value. Draft 1 also had `register`, a map of
  `Arc<dyn HtmlElementHandler>` and an `Extension` arm of the result. Nothing in production would write or read them
  before F4-1b's compat install, so KD-10's rule leaves them there. What CL1 fixes is enough for that: one method,
  `lookup`, on a registry value. Adding the layer widens the method's result, and at CL1 one caller reads it
  (`EcsDom::html_builtin`). **Requirement on F4-1b**: the layer cannot hold a key the core layer holds, and `register`
  (NEW) refuses one. *Rung 2*: Plugin-first — "static enum dispatch for built-ins + dynamic trait object for runtime
  extension", "Hot path built-in は static dispatch"; the parent's Home grounds (`:1200`); "dead code は接続するか削除".
- **KD-5 — the key is `ElementKey { namespace, local_name }` (NEW), and its namespace half is the existing
  `Namespace` enum, moved into `elidex-plugin` and re-exported by `elidex-ecs`.** One type, three variants, the same
  hecs component as today. §4.5.
- **KD-6 — I19: a classification query takes no registry, and at this node it reads the core layer.** No element kind
  that has a classification is registered at run time today, so there is nothing else to read. This is a statement about
  the present population and not a rule that a run-time handler can never have a classification. §4.4.
- **KD-7 — classification is declared on the closed built-in set and reached through the lookup's result; this node adds
  no classification method to the open trait.** In CL1 the one declared fact is the `input` element's type state. A
  method on the trait that no query reads would be a declaration that is silently ignored; §4.4 gives the form that
  stays open for an extension and the slot that owns the choice. The architect confirmed the reading of the parent's
  Home-grounds sentence this rests on (§8, OQ-K1).
- **KD-8 — F7's mapping is `InputTypeState` (NEW), the 22 states of HTML §4.10.5's table, derived by §2.3.3's
  algorithm; every one of the seven production sites that map an `input@type` string moves onto it in CL1** (§5.3).
  No site keeps a string match. *Rung 1*: HTML §4.10.5 — "It is an enumerated attribute with the following keywords
  and states"; "The attribute's missing value default and invalid value default are both the Text state"
  (`webref body html the-input-element`). *Rung 2*: the parent's F7 row (`:1177`); One issue, one way.
- **KD-9 — `FormControlKind` is a projection of the state, not a second mapping.** `from_type_str` is deleted;
  `FormControlKind` gets a total match over `InputTypeState`. The constructor reads the state from the entity it
  builds for (§4.6). Two of the slot's three wrong arms disappear with the
  string match (`select-one` and `textarea` are not keywords of §4.10.5, so they take the invalid value default,
  Text). The third stays as one named arm, Image Button → `TextInput`, outcome-preserving, with the slot on the same
  line (PM 1883). *Rung 1* for the two; *rung 2* for the third (設計優先: a new
  `FormControlKind` variant changes validation, submission, sizing, paint and the accessibility role, which is the
  form program's population, not F7's).
- **KD-10 — a facet is placed in the nested PR that holds its first reader inside the node** (§5.4). CL1 places no
  widget, devolvability, button-layout or replaced-by-kind facet. *Rung 2*: PM 1862 item 3 ("F4 の identity の facet
  は読み手が無い間は置かない"); CLAUDE.md "dead code は接続するか削除".
- **KD-11 — F6 is not divided.** The marker, its whole writer set, `image_request_state` and the consumption of the
  base URL are one nested PR, CL4, behind E31's gate. No nested PR builds a second route to an image's URL and none
  reads a Window-only base as E31 supplied. *Rung*: the parent's F6 row ("the marker lands with its whole writer
  set", `:1176`); user decision (2′); PM 1862 item 3.
- **KD-12 — F16 is its own nested PR, CL2.** E7's fact is F16; bundling F16 with F4 would put `IBP-ua-display`
  behind E31 with no data dependency, the bundling fault PM 1862 removed from F4-1. *Rung 2*: the order rule.
- **KD-13 — there is one test for "is an HTML `input`", and the guards in front of the seven sites use it.** It is
  `EcsDom::is_input_element` (NEW), true exactly when the type-state query has an answer. The state query has two
  different empty cases and they stay apart: `None` means *not an `input`*, and an `input` with no `type` is
  `Some(Text)`. A caller never turns `None` into Text. *Rung 1*: HTML §2.1.3 (the element type is namespace and local
  name), §3.2.2 (the HTML elements implement the interfaces listed for them, so nothing else is an
  `HTMLInputElement`). §4.7.

---

## §1. Node shape and verdicts

| Nested PR | Verdict | Reason |
|---|---|---|
| **CL1** `IBP-classify-seam` | **narrow slice** (*decision*; its plan-review confirms or returns it) | One mechanism (the lookup), one fact (the type state), a closed population (seven sites, six files, §5.3, and the guards in front of them, §4.7). Its three axes — key × mapping × the sites' guards — meet in one enumerated table (MC-a – MC-l). It is **not** divided: moving the focus sites first and the rest later would leave two mappings in production (One issue, one way; PM 1862 item 3). If its plan finds that a site needs a semantics decision beyond §5.3 (a new `FormControlKind` variant is the known candidate), that part goes to its owner; it is not stacked inside CL1 |
| **CL2** `IBP-classify-media` | **narrow slice** (*decision*) | One query, three inputs (kind, `controls`, F10), an elidex policy the parent already states (F16). No algorithm of its own |
| **CL3** `IBP-classify-widget` | **edge-dense** (*decision*); its plan decides the stack (*input*: a cascade prerequisite first) | Cascade origin × `revert` / `revert-layer` rollback × the 44 properties of css-ui-4 §7.2.1 × the widget and devolvability classes × a new `ComputedStyle` input. The cascade does not keep the winner's origin today (parent `:1532-1534`, not re-measured, §11) |
| **CL4** `IBP-classify-image` | **edge-dense, indivisible in its fact** (*decision*); its plan decides whether behaviour-free prerequisites stack in front | Image request × HTML §4.8.4.3.2's relevant mutations × the reconcile seam's contract × the loader × the base URL × the clone policy. KD-11 keeps the marker with its whole writer set in one PR; a prerequisite that moves or widens a seam with no behaviour change may precede it |
| **CL5** `IBP-classify-replaced` | **edge-dense** (*decision*); its plan decides the stack | Identity × the composed query's read order (null source, F6, F5) × the probe × widget and button-layout rows × the outermost `svg`'s tree position × F10 through F10r. The probe is recorded in CL5's plan-memo before the rows it decides (parent `:1515-1524`) |

Each nested PR gets its own per-PR plan-memo and `/elidex-plan-review` before code (CLAUDE.md *Edge-dense work*; the
parent `:1375-1378`). CL1's follows this memo.

---

## §2. Coupled invariants

- **KI-1 One lookup.** Every resolution of an element to its handler, by any reader in any crate, is
  `HtmlElementRegistry::lookup` (NEW) on a registry value (F-4's I12).
- **KI-2 The key is the element type.** `(Namespace, local name)`, the local name compared exactly; an entity that
  is not an element has no key (HTML §2.1.3).
- **KI-3 Classification reads the core layer only.** A classification query calls the lookup on
  `HtmlElementRegistry::core` (NEW) and uses only what the built-in declares (F-4's I18 and I19 together).
- **KI-4 One `input@type` mapping.** A string becomes a state in one function of `elidex-plugin`; every other site
  holds an `InputTypeState` or a projection of one (the parent's F7).
- **KI-5 Liveness.** The type state is a live read of `Attributes`; no component stores a copy of it (the parent's
  Home grounds: "a marker would be a second copy of `TagType`/`Attributes`"). `FormControlState.kind` is a
  pre-existing cache of a projection and is not made the source of any classification.
- **KI-6 Edge data.** A nested PR reads a fact E3 or E31 carries only if that edge is bound to it (§5.2).
- **KI-7 I1 hold-back** (the parent's). No nested PR adds an F4 consumer or an F5 writer; a facet is placed with its
  first reader inside the node (KD-10).
- **KI-8 Layering.** The mapping and the built-ins are in `elidex-plugin`; the queries in `elidex-ecs`; `vm/host/`
  and the shell marshal (the parent's I4, I5).
- **KI-9 Whole writer set.** F6 lands with every writer (the parent's F6 row; KD-11).
- **KI-10 One home per facet.** Each of F4's and F7's classes is declared once, on the built-in, and each query
  that composes it is one `EcsDom` method (the parent's I1).

Pairs (each intersection in one line; "—" where the two do not meet):

| Pair | Intersection |
|---|---|
| KI-1 × KI-3 | The registry-less query still calls the one lookup: `core` returns a registry **value**, so the method the cascade later calls on the value it is given is the method the query calls. There is no built-ins-only function beside it |
| KI-1 × KI-4 | A site obtains a type state only through a looked-up `HtmlBuiltin`; the handle is opaque, so re-pointing a site to a free string function is not expressible (PM 1862 item 3's "free な関数に付け替えるだけ") |
| KI-2 × KI-3 | An HTML-namespace element whose local name is not the exact name (`INPUT` made by `createElementNS`) and a foreign element of the same local name resolve to no built-in, so they classify as ordinary. MC-b, MC-c |
| KI-2 × KI-4 | Two case rules meet and stay apart: the local name is exact (the key's), the keyword is an ASCII case-insensitive match (§2.3.3 step 2, the mapping's). MC-c, MC-d |
| KI-3 × D-7 (F-4) | The compat install (F4-1b) adds entries to an additive layer of a new value; `register` refuses a core key (KD-4's requirement), so `lookup(k)` returns the same built-in on the core and the compat value for every core key — a classification cannot vary with the mode |
| KI-3 × KD-7 | A run-time handler has no place to declare a classification at this node, so none is ignored; when an element kind with a classification becomes a run-time handler, the choice of form is the slot's (§4.4) |
| KI-4 × KI-5 | `FormControlKind` is computed from the state at the points that compute it today (the two creation entries, the `type` reconcile; §4.6); CL1 adds no new cache and does not repair the cached kind's staleness (`crates/dom/elidex-form-core/src/input.rs:786-791` records it) |
| KI-4 × KI-8 | The IDL `type` getter returns `InputTypeState::keyword` (NEW), the canonical keyword of the state (HTML §2.6.1, limited to only known values); the host holds no keyword list |
| KI-6 × KI-9 | F6 cannot be cut so that a part lands before E31: the loader's writer and step 13 resolve against one base (parent `:1176`), so CL4 is whole and gated |
| KI-6 × KI-10 | F4's canvas and audio arms read F10 only through F10r and F16; CL5 follows CL2, so the first use of F10 in the node is CL2's and E3 binds there |
| KI-7 × KI-1 | The lookup can resolve `img` or `iframe` in CL1 without any reader learning replacedness: resolving a key reads `TagType` and `Namespace` only |
| KI-7 × KI-10 | A class with no in-node reader at a PR is not declared there: button-layout waits for CL5 although §15.5.3 fixes its members independently of the probe |
| KI-5 × KI-9 | F6 is a component because no other component holds the fact; the type state is not, because `Attributes` holds it. The two representation kinds are chosen by the same rule |
| KI-8 × KI-2 | `Namespace` is named by `elidex-plugin` (the key) and stored by `elidex-ecs` (the component): one enum, moved down (KD-5) |
| KI-1 × KI-6, KI-4 × KI-6, KI-5 × KI-6 | — (the lookup and the type state read `TagType`, `Namespace` and `Attributes` only) |

---

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §2.1.3 XML compatibility | *element type* (local name and namespace); *HTML elements* | HTML namespace + exact local name; same local name in a foreign namespace; a non-element | CL1 (`ElementKey`, the lookup; MC-a – MC-c) | ✓ | yes |
| WHATWG HTML §2.3.3 Keywords and enumerated attributes | state derivation steps 1 – 5 | not specified → missing value default (step 1.1); ASCII case-insensitive keyword (step 2); empty value default (step 3: `type` defines none); invalid value default (step 4) | CL1 (the one mapping; MC-d, MC-e) | ✓ | yes |
| WHATWG HTML §4.10.5 The input element | the `type` keyword table; both defaults = Text | 22 keywords → 22 states; any other value → Text | CL1 (`InputTypeState`) | ✓ | yes |
| WHATWG HTML §4.10.5.1.1 Hidden state (type=hidden) | the state | Hidden / not Hidden | CL1 (the focus reader; labelable) | ✓ | yes |
| WHATWG HTML §2.6.1 Reflecting content attributes in IDL attributes | getter, limited to only known values | the canonical keyword of the state | CL1 (the `type` getter, marshalling) | ✓ | yes |
| WHATWG HTML §6.6.2 Data model | *focusable area*: being rendered | an `input` in the Hidden state is not rendered | CL1 (`is_hidden_input` re-sourced); omitted branch: the computed-style half, `#11-focusable-area-being-rendered` (pre-existing) | ✗ | yes |
| WHATWG HTML §6.6.3 The tabindex attribute | the `tabIndex` getter step 3; the suggested default for `input` not in the Hidden state | the `Input` arm | CL1 (the arm's entry and state re-sourced; its answer for a hidden `input` kept, SQ-K4; MC-c, MC-j) | ✗ | yes |
| WHATWG HTML §4.10.2 Categories | *labelable elements*: `input` if not in the Hidden state | the `input` arm | CL1 (MC-b, MC-c, MC-h); omitted branch: the six other tags' namespace test, `#11-html-element-type-tests-without-namespace` | ✗ | yes |
| WHATWG HTML §4.10.5.3.9 The list attribute | applies-to states | the nine states it does not apply to | CL1 (a predicate over the state) | ✓ | yes |
| WHATWG HTML §4.16.3 Pseudo-classes | `:checked`, `:indeterminate` candidates | Checkbox, Radio Button | CL1 (the candidate test) | ✓ | yes |
| WHATWG HTML §4.8.11.13 User interface | "should expose a user interface" | `controls` present; scripting disabled (F10) | CL2 (F16; elidex policy, the parent's) | ✓ | yes |
| WHATWG HTML §15.5.1 Native appearance | widgets; devolvable / non-devolvable per §15.5.x | F7's widget and devolvability classes | CL3 | ✓ | yes |
| CSS UI 4 §7.2.1 Properties Disabling Native Appearance | devolution on an author-origin cascaded value after rollback | F8 | CL3 | ✓ | yes |
| WHATWG HTML §4.8.4.3.5 Updating the image data | steps 11, 13, 18 | F6's transitions (F5's removal is IBP-layout's) | CL4 | ✓ | yes |
| WHATWG HTML §15.4.2 Images | rules (1) – (4) in order | F6; `image_request_state` | CL4 (state); CL5 (the rules); omitted branch: responsive selection, `#11-img-responsive-source-selection` (the parent's) | ✗ | yes |
| WHATWG HTML §15.4 Replaced elements | the element list | F4's identity facet | CL5 | ✓ | yes |
| WHATWG HTML §15.4.1 Embedded content | embed / iframe / video; canvas; object; audio | F4 (canvas via F10r; audio via F16) | CL5; omitted branch: `object`, `#11-object-element-replacedness` (the parent's) | ✗ | yes |
| WHATWG HTML §15.5.3 Button layout | the elements using button layout | F7's button-layout class; F4 probe-decided | CL5 | ✓ (probe-bound) | yes |
| WHATWG HTML §15.3.1 Hidden elements | `input[type=hidden i]` | F4's explicit answer for the Hidden state (the rule's placement is IBP-layout's) | CL5 | ✓ | yes |
| CSS UI 4 §7.2 Switching appearance: the appearance property | widget = replaced under `auto` | F4's widget rows | CL5; omitted branch: `appearance: none`, `#11-appearance-replacedness` (the parent's) | ✗ | yes |
| SVG2 §5.1.3 Definitions | *outermost svg element* | document element; parent not in the SVG namespace; nested `svg` | CL5 | ✓ | yes |

**Full enum?** as the parent defines it (`:1341-1344`). The rows for CL2 – CL5 restate the parent's §3 rows by owner
and are re-derived by each PR's plan; CL1's rows are this memo's.

**Breadth**: K=3 specs (html, css-ui-4, SVG2), M=21 rows → 分割推奨. The split is §5.1: CL1 holds 10 rows of one
spec, CL2 1, CL3 2, CL4 2, CL5 6.

### §3.1 User-input touch audit

Author-controlled: the element's namespace and local name (`createElementNS`, the parsers), the `type` value
including case, white space, the empty string and a non-scalar UTF-16 value, `controls`, `src`, `alt`, author
border and background declarations.

- CL1 — the `type` value reaches one match, total over strings (any string is a keyword or takes the invalid value
  default). A non-scalar value is not a keyword (MC-e). The local name reaches an exact compare. No exposure widens:
  the seven sites read the same attribute today. A getter borrowed onto a look-alike element stops answering (MC-i).
- Adjacent pre-existing code: the tag-string tests that ignore namespace at the six other labelable tags and in
  the sites §5.3 lists as staying with `#11-html-element-type-tests-without-namespace`: exposure unchanged by CL1. At
  the sites CL1 moves, `input` becomes namespace- and case-exact (MC-b, MC-c).
- CL2 – CL5 — the parent's §3.1 stands; each plan re-audits.

---

## §4. The seam (CL1): shape, PM 1862 item 3, I19, the key, F-4's input lines

### §4.1 Types and signatures (*Home* decided; the signatures are input to CL1's plan)

| Piece | Sketch | Home |
|---|---|---|
| `Namespace` (moved) | the existing enum and its `uri`, unchanged | `elidex-plugin`; re-exported by `elidex-ecs` under its present path |
| `ElementKey` (NEW) | `struct ElementKey<'a> { namespace: Namespace, local_name: &'a str }` | `elidex-plugin` |
| `HtmlBuiltin` (NEW) | opaque `Copy` handle over a private enum of the built-in kinds (the six at `610c1eb6` and `input`); `impl HtmlElementHandler for HtmlBuiltin` by `match` | `elidex-plugin`, module `handlers::html` (a directory from CL1 on; `input`'s state in its own file) |
| `HtmlElementRegistry` (NEW) | a struct with no field in CL1: the core layer is code, not data | `elidex-plugin` |
| `HtmlElementRegistry::core` (NEW) | `fn core() -> &'static HtmlElementRegistry` — the immutable core value | `elidex-plugin` |
| `HtmlElementRegistry::lookup` (NEW) | `fn lookup(&self, key: ElementKey<'_>) -> Option<HtmlBuiltin>` — the core layer. F4-1b adds the additive layer behind it and widens the result | `elidex-plugin` |
| `InputTypeState` (NEW) | the 22 states; `InputTypeState::keyword` (NEW) gives the canonical keyword | `elidex-plugin` |
| `HtmlBuiltin::input_type_state` (NEW) | `fn input_type_state(self, type_attr: Option<&DomString>) -> Option<InputTypeState>` — `Some` only for the `input` built-in; §2.3.3's steps | `elidex-plugin` |
| `EcsDom::html_builtin` (NEW) | `fn html_builtin(&self, entity: Entity) -> Option<HtmlBuiltin>` — `None` for a non-element; else the lookup on `core` with the entity's key | `elidex-ecs`, `dom/classify.rs` |
| `EcsDom::is_input_element` (NEW) | `fn is_input_element(&self, entity: Entity) -> bool` — `input_type_state(entity).is_some()` (KD-13) | `elidex-ecs`, `dom/classify.rs` |
| `FormControlState::from_element` (re-signed) | `fn from_element(dom: &EcsDom, entity: Entity) -> Option<Self>` (§4.6) | `elidex-form-core`, where it is |
| `EcsDom::input_type_state` (NEW) | `fn input_type_state(&self, entity: Entity) -> Option<InputTypeState>` — `html_builtin`, then the built-in's mapping over the entity's `type` | `elidex-ecs`, `dom/classify.rs` |

`HtmlElementHandler` keeps its present methods in CL1 (`tag_name`, `spec_level`, `default_style`, `create_element`,
`parse_behavior`, `accessibility_role`; `crates/core/elidex-plugin/src/traits.rs:226-252`). Deleting the ones with
no reader is F-4's F4-1a (its D-14), whose base is CL1's landing; CL1 adds one built-in (`input`) and gives it the
required `create_element` by the existing helper. That is the cost of k7's order (CL1 before F4-1a), which the PM kept
(PM 1883).

**The rules the built-ins own** (`a` and `iframe`, `handlers/html.rs:35-61`, `:144-172`): a `Copy` handle cannot own
the `Vec<CssRule>` that `default_style` lends. They become process-wide static data, built once, and the handle lends
from that. They are not emptied: `default_style` keeps answering what it answers now, until F4-1a deletes it. *Tests*:
the six per-kind checks of `handlers/html.rs:205-253` move onto `lookup` with their assertions unchanged. The test that
registers `my-widget` at run time (`:255-277`) cannot compile without the factory; CL1 deletes it, and its assertion is
part of F4-1b's cell in §4.4. No factory stays for a test.

### §4.2 PM 1862 item 3 — each condition, with the evidence that it can be met

**R3-1 — reads no E3 or E31 data; no substitute route for an image's URL; no Window-only migration counted as E31.**
*Met.* CL1's two queries read `NodeKind`, `TagType`, `Namespace` and the `type` attribute (§4.1). F10's composition
does not exist at `610c1eb6` (KP-8), and CL1 names neither it nor a URL: none of the seven sites of §5.3 reads a
URL, a request state or a scripting state (each was read, §5.3). CL1 adds no `img` behaviour: `img` stays one of the six built-ins
it re-homes, with no new method. `DocumentBaseUrl` and the loader are not in its touch set.

**R3-2 — a production decision uses the result of the handler lookup; the existing branches are migration cells.**
*Met.* The path: `HTMLElement.focus()` (`crates/script/elidex-js/src/vm/host/html_element_proto.rs:305`), the shell's
focus gate (`crates/shell/elidex-shell/src/content/focus.rs:212`) and the focus fixup
(`crates/dom/elidex-dom-api/src/focus/update_steps.rs:219`) → `is_focusable`
(`crates/dom/elidex-dom-api/src/focus/predicate.rs:207`) → `is_hidden_input` (`:283`) → `EcsDom::input_type_state`
(NEW) → `HtmlElementRegistry::lookup` (NEW) on the core value → the `input` built-in →
`HtmlBuiltin::input_type_state` (NEW) → `InputTypeState::Hidden`. The decision (focusable or not) is taken from the
value the lookup's result computed; `HtmlBuiltin` is opaque, so no site can reach the mapping without a lookup
(KI-1 × KI-4). The three existing branches are cells MC-a (non-element), MC-b (foreign namespace) and MC-c / MC-d
(ASCII case of the local name and of the keyword), §5.3. Evidence that the path is expressible: `elidex-ecs` already
depends on `elidex-plugin` (KP-3) and already reads the three inputs (`classify.rs:76`, `:84`, `:135`).

**R3-3 — F7 is every production `input@type` mapping becoming one; the unconsumed facets are left by name.** *Met.*
§5.3 re-measures the population (seven mappings, six files, two commands with their controls and blind spots) and
assigns **all seven to CL1**. The facets CL1 does not consume are named with their PR in §5.4: the widget class and
devolvability → CL3; the button-layout class → CL5.

**R3-4 — the trait, the registry and the lookup are one; I19 is decided here.** *Met.* KD-3 (one registry type),
KI-1 (one lookup), KD-6 (I19, §4.4). There is no focus-only lookup: the query calls `HtmlElementRegistry::lookup`
on `HtmlElementRegistry::core`, and F4-1b's cascade calls the same method on the value the shell passes it.
*Stated plainly*: in CL1 production code calls the registry and the lookup, and reaches the trait only as the type the
lookup's result implements. No trait **method** has a production caller until F4-1b adds one, since every present
method is one F4-1a deletes or F4-1b replaces. The architect confirmed that this meets the condition: it asks for the
identity of the seam, not for a method call (OQ-K1, second half).

**R3-5 — each input line of F-4's connection contract.** *Met*: §4.3 gives, per line, the form admitted or the
decline with what falls to F4-1b.

**R3-6 — no F4 consumer, no F5 writer; F4's identity facet is not placed while nothing reads it.** *Met.* CL1
declares no replaced-by-kind fact on any built-in, adds no query that answers replacedness, and writes no
component (`ImageData` included). KD-10; §5.4.

**R3-7 — if the later nested PRs divide further, E3 follows the first use of F10 and E31 the PR in which F6's step
13 and the loader use the common base; E4 and E7 release nothing before their fact is supplied.** *Met* by §5.2:
E3 → CL2, E31 → CL4, E7 from CL2, E4 from CL5 (with CL3). A further division inside CL3, CL4 or CL5 re-binds by the
same rule and is recorded in that PR's plan.

No condition fails; nothing returns to the PM on item 3.

### §4.3 F-4's input lines (its §9.4, lines 1 – 8)

| Line | Form admitted by CL1, or the decline | What falls to F4-1b |
|---|---|---|
| 1 — D-3, a global contribution keyed by namespace | **Admitted in form, not placed.** The registry is a struct, so `global(namespace)` is one more member keyed by the same `Namespace`; CL1 creates no contribution (D-3 itself gives its creation, with its reader and pinned population, to F4-1b) | the member, its accessor, its reader, T-ORD3 |
| 2 — D-5, a status on every handler; a spec level per contribution; a check where the registry is built | **Declined for the core layer in its run-time form; admitted for the additive layer, which F4-1b adds.** The core layer is code with no build step, so "building the core registry rejects a unit" becomes a test that iterates every built-in (CL1 exposes that iteration for tests). F4-1b's `register` is the one additive entry, where the run-time check goes. CL1 adds no status type (nothing in CL1 reads one) | `HtmlFeatureStatus`, `layer_of`, the iteration test's status assertion, the `register` check; F-4 re-reads D-5's "rejects" against a test-time check (§10) |
| 3 — D-6, the equivalence table | **Admitted in form, not placed.** An equivalence is a key → key step in front of `lookup`, applied by the reader that wants rendering equivalence. A classification query does not apply it: it looks up the element's own key (named risk, §5.5) | the table and its reader (with LC-3, by F-4's own schedule) |
| 4 — D-7, an install step giving a second registry value | **Admitted in form, not placed.** The registry is a value, so an install is a function from the core value to a new one. CL1 has no additive layer (KD-4). A compat handler must not shadow a core key. Overlays are not handlers and get their own additive member | the additive layer, `register` and its refusal of a core key, the wider result of `lookup`, the install function, the overlay member, the status checks |
| 5 — D-8, the key and the two tree inputs | **Key admitted as KD-5** (one `Namespace` type, moved). **Tree inputs: not in the lookup's signature.** They select units of a UA shadow sheet, which is a read on the resolved entry; `lookup` resolves the key only, and classification has no tree input | the two arguments on the UA-default read; the cell of an element inside one kind's UA shadow tree that hosts another's |
| 6 — D-15, the registry is a per-resolution resource, not entity state | **Admitted.** No registry is stored on an entity or in `EcsDom`; the cascade is passed a value. The classification queries use the constant core value, which is code (§4.4) | passing the chosen value at both of the shell's readers |
| 7 — I18, classification does not vary with the mode | **Admitted, by structure** (KI-3 × D-7): `lookup` returns the same built-in for a core key on every value, and the query reads the core value | T-CLS, in each slice that lands a compat handler |
| 8 — I19 | **Decided: KD-6** (§4.4) | F4-1b re-checks at its base that the UA-default read and the classification resolve a built-in through the same `lookup`; it also takes the cell of §4.4, since it adds the layer the cell needs |

### §4.4 I19 — the classification queries and run-time handlers (KD-6, KD-7)

The question (F-4's I19): the parent's queries live in `elidex-ecs` and take no registry; F-4's registry is a
per-resolution resource. A handler registered at run time is then invisible to a registry-less query. Which gives
way?

*Rung 1 (specification).* Which elements are replaced, which are widgets and which use button layout is stated by
HTML for the element types it defines (§15.4, §15.5.x), each an element type in the sense of §2.1.3. The
specifications give an element type they do not define no such class, so a handler for such a key has nothing to
declare: "ordinary" is then the specification's answer and not an elidex default. **This does not cover one case**: an
element type that HTML defines and whose support has moved from the core to an extension. Design doc 07 allows that move
(§7.7: a removed static plugin can live on as a dynamic extension) and says the only difference is how the plugin is
registered (§7.1). Such an element would keep its class by the specification. The population is empty today.

*Rung 2 (lens — which alternative each principle selects).*

| Principle | (a) every query takes a registry | (b) queries read the core layer; no run-time handler declares one at this node | (c) the registry is stored in `EcsDom` |
|---|---|---|---|
| ECS-native first | rejects: the answer depends on a value outside the World, so two readers in one pass can hold different registries and get different answers for one entity | **selects**: the answer is a function of the entity's components and of constants of the specification | rejects: session state placed in the DOM to make a query look parameterless |
| The parent's I1 (one answer) | rejects: one answer per predicate cannot be enforced by types | **selects** | rejects: the stored value can be swapped between two reads |
| Plugin-first | allows | **selects**: built-ins are static-dispatched on the hot path (`is_inline_box` runs per inline item); the dynamic layer stays the extension form for what extensions may declare | allows |
| Whole-engine core / compat (F-4's I18) | rejects: the parameter's only effect would be a mode-dependent classification | **selects** | rejects |
| Side-store rule, exception (b) (F-4's D-15) | allows | **selects** | rejects: a session-level resource is not entity state |
| One issue, one way | rejects: every consumer crate threads an argument that changes nothing for the standard's elements | **selects** | allows |

Every row selects (b) or allows it; none ranks another above it. **Decision (b)** for this node, at rung 1 for the
element types with no class and at rung 2 otherwise.

*A fourth form, (d): the class of an extension's element is data in the World* — a component, written where the
extension's element is created or its handler installed, when no other component holds the fact. This is the rule KI-5 ×
KI-9 already uses for F6. The queries would still take no registry. (d) does not compete with (b) today: it has no
writer and no reader, so it is **not built**. It is recorded because it shows that (b) does not close the door.

*Who decides later.* Slot `#11-runtime-handler-element-classification` (named in the architect's review; registration is
the PM's). Trigger: the first time an element kind that has a classification is registered as a run-time handler, the
move of design doc 07 §7.7 included. Its owner chooses the form, (d) or another.

*How this looks in the code* (KD-7). The classification facts are inherent to `HtmlBuiltin`; `HtmlElementHandler`, the
open trait, has no classification method.

*Rejected for good*: a trait method whose return type only `elidex-plugin` can construct beyond "ordinary". It keeps the
facet on the trait in the letter of I12 ("each adds a facet"), but no query would call it on a trait object. An
extension author could write it and nothing would read it.

*Cell* (F4-1b, with the layer): a handler registered in a test under a key the core lacks is returned by `lookup` on that
value; the same entity's `EcsDom::html_builtin` (NEW) is `None`; registering under `input`'s key is an error. This cell
replaces `html_registry_dynamic_custom_tag` (§4.1), `create_element` included while the trait still has it. In CL1 the
second half alone is a cell: an element the core has no built-in for has no type state.

### §4.5 The key's namespace half (KD-5)

| Option | Verdict |
|---|---|
| (i) move `Namespace` into `elidex-plugin`; `elidex-ecs` re-exports it | **Taken.** One type (F-4's §1.8 row). A re-export is the same Rust type, so the hecs component, its sparse "absent = HTML" convention (`components.rs:17-27`) and every file that names it (KP-4's count) are unchanged. `elidex-plugin` is the lowest crate both sides can name (KP-3) and already holds vocabulary `elidex-ecs` stores (`DomString`) |
| (ii) the key carries the namespace URI as a string | Loses: a string compare on a per-element path, and two spellings of one fact (the enum in the World, a string in the key) with a conversion at every lookup |
| (iii) a second enum in `elidex-plugin` with a conversion | Ruled out by F-4's row and by One issue, one way |
| (iv) the key type lives in `elidex-ecs` | Not expressible: the registry is in `elidex-plugin`, which cannot name `elidex-ecs` (KP-3) |

*Rung 1*: HTML §2.1.3 makes the namespace half of the element type. *Rung 2*: One issue, one way; Layering.
The move is CL1's first commit (a pure move with the re-export; no behaviour). Named gap, not CL1's: the enum has
three variants, so an element in any other namespace, or in none, has no representation (SQ-K2).

### §4.6 How a form control gets its state (S1)

Today `FormControlState::from_element(tag, attrs)` (`elidex-form-core/src/lib.rs:843`) receives neither the DOM nor the
entity, so no query can be asked inside it. **It takes `(dom, entity)`**, and reads everything from that entity: the
namespace, the name, the attributes and, for an `input`, `EcsDom::input_type_state`. The kind and the attributes then
cannot come from two elements.

| Entry or writer | Today | After |
|---|---|---|
| bulk, `init_form_controls` (`elidex-form/src/init.rs:38`) | copies every (entity, name, attributes), tests the namespace, passes name and attributes | collects the entities with a name and attributes, passes the entity |
| single, `create_form_control_state` (`:64`), reached from an insertion and from `createElement` | tests the namespace, copies name and attributes; absent attributes read as empty | passes the entity; absent attributes read as empty, inside the constructor |
| the `type` change, `reconcile_type_change` (`reconciler.rs:325`) | maps the event's new value by `from_tag_and_type_attr` | `EcsDom::input_type_state` on the node, then the same projection. The event is sent straight after the write, so the live value is the event's value. A `button` takes its own arm |

The namespace test of `init.rs:20` moves into the constructor, in front of all seven control names: a foreign
look-alike still gets no state, as today. `from_tag_and_type_attr` splits: the `input` arm goes, and the `button` arm
(`lib.rs:261-267`, used at `:937` and by the reconcile) becomes a function of its own with its result unchanged.

*Rejected*: passing the state beside `(tag, attrs)`. A caller could then pass a state that the attributes do not have,
and an `Option` argument would mean nothing for six of the seven controls.

*Tests.* 132 lines in 14 files name the constructor (verified 2026-12-20, `git grep 'FormControlState::from_element' -- 'crates/**/*.rs'`
**[d1692a60]**), nearly all in tests. They pass an entity; where a test has none it makes one with the DOM fixtures
that both crates already use in tests. No `(tag, attrs)` form stays for tests. The re-signing is a commit of its own
with no change of behaviour. `from_type_str_round_trip` (`lib_tests.rs:366-396`) tests the inverse that KD-9 removes,
for kinds that are not `input` types too. Two tests replace it: each of the 22 states against its keyword and back,
and each state against its kind.

### §4.7 The guards in front of the sites (KD-13)

Moving only the mapping would leave callers that decide "this is an `input`" by name in front of it. They then reach
the new query with an element it has no answer for.

| Guard | Today | After |
|---|---|---|
| the choice of `HTMLInputElement.prototype` (`vm/host/elements.rs:292`) | name, ASCII case-insensitive, no namespace | `is_input_element`. Otherwise the element takes the prototype an unlisted name takes now. The chain's other arms are unchanged |
| the receiver check `require_input_receiver` (`vm/host/html_input_proto.rs:405-422`), the one check of the `input` members, the value and selection files included | the same | `is_input_element`; failing it throws the same TypeError as for any other element |
| `resolve_input_list` (`elidex-form-core/src/input.rs:728`) | none: it asks only about the `type` | `None` from the query → no list |
| the `input` arm of `tab_index_default_for` (`focus/predicate.rs:71`, `:84`) | HTML namespace, name case-insensitive | the query decides the entry: `Some(Hidden)` → −1, another state → 0, `None` → the remaining arms. Testing only "not Hidden" would send `None` to 0 |
| `is_hidden_input` (`:283`) | the same | the query gives Hidden |
| the `input` name in `is_actually_disabled` (`:258-270`) | the same | `is_input_element`; its other six names are unchanged |
| the `input` arm of `is_labelable_element` (`label.rs:19`) | name case-insensitive, no namespace | the query; the other six names are unchanged |

Both host guards stay marshalling: they call one `EcsDom` method (KI-8).

---

## §5. Nested PRs

### §5.1 List (decided)

| Nested PR | Scope | Owner facts | Gate |
|---|---|---|---|
| **CL1 `IBP-classify-seam`** | The seam: `Namespace` moved, `ElementKey`, `HtmlBuiltin`, `HtmlElementRegistry` with `core` and `lookup`, the built-ins' home (no additive layer, KD-4). F7's mapping: `InputTypeState`, the two `EcsDom` queries, all seven sites moved (§5.3) with the guards in front of them (§4.7), the constructor re-signed (§4.6), `from_type_str` and `KNOWN_INPUT_TYPES` deleted. Reader: the focus predicate | F7 (the mapping); the seam the parent's Home grounds say the node connects | own plan-memo + review; **no parent in-edge** (the split file it edits, `dom/classify.rs`, exists: KP-7) |
| **CL2 `IBP-classify-media`** | F16: one `EcsDom` query, "this media element exposes a user interface" — `controls` present or scripting disabled for the element (F10 through F10r). The `audio` and `video` built-ins | F16 | own plan-memo + review; **E3** (IBP-sandbox's N8, KP-8) |
| **CL3 `IBP-classify-widget`** | F7's widget class and devolvability per §15.5.x, declared on the built-ins; `EcsDom::is_native_widget` (NEW). F8: the devolution input in `ComputedStyle`, written by the cascade, with the author-origin cascaded value after `revert` / `revert-layer` rollback (the parent's G8) | F7 (widget, devolvability), F8 | own plan-memo + review; no parent in-edge |
| **CL4 `IBP-classify-image`** | F6: `ImageRequestBroken` (NEW) with its whole writer set — the loader's outcome, *update the image data* steps 11 / 13 / 18 from HTML §4.8.4.3.2's relevant mutations verbatim, the clone row, the reconcile seam's widened contract; `EcsDom::image_request_state` (NEW). Step 13 and the loader read the base URL through `#11-document-base-url`'s canonical path | F6 | own plan-memo + review; **E31** (the program's gate, user decision (2′)) |
| **CL5 `IBP-classify-replaced`** | The probe, recorded first. F4: the replaced-by-kind facet on the built-ins and `EcsDom::is_replaced_element` (NEW), composing identity, `image_request_state`, the widget class, F8 only if the probe keeps it, F16, and F10 through F10r for `canvas`; the outermost `svg`; the explicit answer for the Hidden state. F7's button-layout class and `EcsDom::uses_button_layout` (NEW) | F4; F7 (button layout) | own plan-memo + review; CL2, CL3, CL4 |

The parent's requirements 3, 4, 5 (as amended) and 6 are discharged when CL5 lands; req 6's home decision is met
from CL1 on (the classification's home is `elidex-plugin`, the queries' `elidex-ecs`).

### §5.2 Edges (decided; the parent's one rule)

| # | Edge | Kind |
|---|---|---|
| ke1 | CL1 → CL2, CL3, CL4, CL5 | data flow (the lookup and the built-ins' home; for CL3 and CL5 also the type state, which the `input` rows of §15.5.x and §15.4 key on) |
| ke2 | CL2 → CL5 | data flow (F16, for the `audio` arm) |
| ke3 | CL3 → CL5 | data flow (the widget class; F8, read only if the probe keeps it) |
| ke4 | CL4 → CL5 | data flow (`image_request_state`) |
| — | CL2, CL3, CL4 | mutually unordered: none reads another's fact. They share the built-in enum and `dom/classify.rs`; whichever lands later rebases |

Acyclic. **Parent and sibling edges, bound to a nested PR:**

| Edge | Fact | Binds to | Note |
|---|---|---|---|
| E1, E2 (the splits →) | — | not this node's | both go to IBP-sandbox; CL1 edits `dom/classify.rs`, which #537 created (KP-7) |
| **E3** (IBP-sandbox →) | F10 | **CL2**, the first use of F10 in the node | CL5's `canvas` arm also reads F10 and follows CL2. E3 is IBP-sandbox's N8 (its memo `:603`) |
| **E31** (`#11-document-base-url` →) | the API base URL through one canonical path | **CL4** | the gate as the user decided it (2′); CL4 waits for the last PR inside the gate |
| **E4** (→ IBP-layout) | F4, F7 | from **CL5**, and for F7's widget class from CL3 | IBP-layout consumes F4, so it waits for CL5, which follows the rest. Nothing is released by CL1 – CL4 |
| **E7** (→ IBP-ua-display) | F16 (F10 transitively) | from **CL2** | IBP-ua-display no longer waits for E31 through this node |
| I1's hold-back | no F4 consumer, no F5 writer before IBP-layout | every CL | CL5 lands F4 with pins and no consumer, as the parent ratified for the node |
| E5, E6 and the F1 chain | F4 transitively | unchanged | behind IBP-layout |
| **k7** (F-4; → F4-1a) | one trait, registry and lookup production reaches; F7's mapping | from **CL1** | F4-1a's base is CL1's landing |
| **k19** (F-4; F4-1e) | F16's query | from **CL2** | only where an `audio` force exists |
| k6's three questions (F-4) | F6; F4's identity facet | CL4; CL5 | a slice that answers one of them yes waits for that PR and reports to the PM first (F-4's rule) |
| **c5** (E26's; → CV-details) | the connected `HtmlElementHandler` seam on which `details`' kind declares its UA shadow template (E26 D7) | from **CL1** | D7 reads no classification, so nothing of CL2 – CL5. This is this memo's reading of D7: E26's plan (CV-details) confirms it at its base. CV-details stays behind E20 and E22 by its own D9 |
| E19, E25, E30 | — | not this node's | IBP-layout's in-edges, unchanged |

The node has no edge to or from `IBP-css-machinery` (parent `:876-878`); a nested PR that finds it needs CSS
machinery builds it (the parent's item 7).

**Cell test (parent §0.6 item 7).** Each nested PR's plan applies it to its own new outputs × their readers. For
CL1 this memo did: its outputs are the three queries, read by the seven sites and their guards; the changed cells are
MC-b, MC-c, MC-f and MC-h – MC-j, each wrong at CL1's base and right after it, so CL1 exposes no defect and takes no
own deferral (OQ-K2 is answered as recommended). **CL1's plan shows each changed cell as a failing test first**, one by
one per site: MC-c at S4, S5 and S6; MC-f at both entries and at the attribute change; MC-h in both directions.

### §5.3 F7's population, re-measured, and CL1's migration cells

**Property** (the parent's, `:1177`): every production site that maps an `input@type` string to a kind or a
predicate.

**Command 1** (the parent's, Appendix B): every production `"type"` literal, then keep the reads of an `input`
element's attribute.
`git grep -n '"type"' 610c1eb6 -- 'crates/**/*.rs' | grep -v -E '/tests?/|/tests?\.rs:|tests_[a-z_0-9]*\.rs:|_tests?\.rs:|/benches/|/examples/'`
→ 106 lines in 38 files (217 before the filter, which is the control that the expression matches). Kept by reading:
the lines below. Dropped by reading: `#[cfg(test)]` modules inside production files (the filter cannot see them),
other elements' `type` (`script`, `button`, `ol`, `link`, `a`, `style`), IDL property names, and non-DOM uses.

**Command 2** (added: it finds a mapping whose attribute read is elsewhere): keyword literals.
`git grep -n -E '"(hidden|checkbox|radio|submit|reset|image|file|range|color|datetime-local|password|search|tel|email|month|week)"' 610c1eb6 -- 'crates/**/*.rs'`,
the same filter → 268 lines; and for the six keywords it omits (`number`, `date`, `time`, `url`, `text`, `button`)
the same form over `crates/dom`, `crates/shell`, `crates/layout`, `crates/core`, the selector and style crates and
`vm/host/html_*.rs`. Read file by file: it adds **no** mapping to command 1's.

**What neither command sees**: a read through a variable key or through `iter()` with a computed name
(`git grep -n -E 'type_attr' 610c1eb6 -- 'crates/**/*.rs'` → 13 lines; the interned name the parent gave as its
example is still there, `type_attr => "type"` at `well_known.rs:1065`, and `html_input_proto.rs` uses it to register
the accessor. It names an IDL member and reads no attribute, so it adds no mapping); a
mapping that matches only keywords outside both sets; and consumers of the already-mapped `FormControlKind`, which
are outside the property (they hold a kind, not a string).

**The population: seven mappings, defined in six files (S1's second caller is in a seventh) — all CL1's.**

| # | Site (`610c1eb6`) | Maps the string to | After CL1 |
|---|---|---|---|
| S1 | `FormControlKind::from_type_str`, `crates/dom/elidex-form-core/src/lib.rs:278`, through `from_tag_and_type_attr`'s `input` arm (`:255-260`); callers `from_input_element` (`:867-873`, under `from_element`, `:843`; its two entries in `elidex-form/src/init.rs`) and `reconcile_type_change` (`crates/dom/elidex-form/src/reconciler.rs:325-336`; the `"type"` dispatch at `:153`) | a `FormControlKind` | deleted; the kind is a total match over the state the caller got from `EcsDom::input_type_state` (KD-9) |
| S2 | `input_list_applies_to_type`, `crates/dom/elidex-form-core/src/input.rs:796-817` | a predicate (nine keywords) | a predicate over the state |
| S3 | `is_checkable_element`, `crates/css/elidex-css/src/selector/matching.rs:523-535` (callers `:419`, `:544`) | a predicate (Checkbox, Radio Button) | the state |
| S4 | the hidden-`input` fallback of `is_labelable_element`, `crates/dom/elidex-form/src/label.rs:38-44` | a predicate (Hidden) | the state; the `FormControlState.kind` shortcut above it (`:35-37`) goes, since it reads a cache (KI-5) |
| S5 | the `TagDefault::Input` arm, `crates/dom/elidex-dom-api/src/focus/predicate.rs:84-91` | a predicate (Hidden) | the state; outcome kept (SQ-K4) |
| S6 | `is_hidden_input`, `crates/dom/elidex-dom-api/src/focus/predicate.rs:283-292`, called at `:214` | a predicate (Hidden) | the state — **CL1's named reader** (R3-2) |
| S7 | `KNOWN_INPUT_TYPES`, `crates/script/elidex-js/src/vm/host/html_input_proto.rs:823-846`, read at `:865` | the canonical keyword | deleted; behind the receiver check (§4.7) the getter marshals `InputTypeState::keyword` (NEW) |

**Outside the property, decided** (the parent's, re-read): the strict parser's frameset-ok test
(`crates/dom/elidex-html-parser-strict/src/tree_builder/modes/in_body.rs:185`) reads a start-tag **token**'s
attributes before an element exists; it stays a token test. **Outside, named**: `button@type`
(`from_tag_and_type_attr`'s `button` arm, `lib.rs:261-267`; the getter's list at
`crates/script/elidex-js/src/vm/host/html_button_proto.rs:295`) is a second enumerated attribute with two string
sites. It is not an `input@type` site, so F7 does not move it; it is the same kind of duplication and is reported in
§10 for a slot (it meets `#11-button-type-auto-state`).

**The edge of the population.** F7's property is a mapping from the value of an `input`'s `type`. Two other families
look like it and stay outside, so CL1 must not change them in passing:

- **Attribute selectors on `type`.** The user-agent sheet has `input[type=checkbox]` and the like
  (`elidex-style/src/ua.rs:129`, `:141`, `:157`), and `AttributeMatcher::Exact` compares with case
  (`selector/matching.rs:583`). So `<input type=CHECKBOX>` is in the Checkbox state and the sheet's rule does not match
  it. HTML §4.16.2 makes the value of `type` ASCII case-insensitive in an attribute selector, for every attribute in its
  list and for author sheets too. That is a rule of selector matching and not of this mapping. It has no slot that names
  it: §8, OQ-K6.
- **Name tests that do not read `type`**, with `input` as one name among several: `matching.rs:308-311` (`:required`),
  `:504-516` and `:550-553` (enabled and disabled), `live_collection/mod.rs:530` (listed elements), `validity_state.rs:304`,
  and single uses in paint, style, accessibility and the form crate. They accept a foreign `input` before and after CL1
  and stay with `#11-html-element-type-tests-without-namespace`. CL1 therefore settles that slot's `input` half **at the
  sites and guards it moves**, and not everywhere.

**Migration cells** (CL1; each is the existing branch at the sites and its value after). Elements for MC-b, MC-c, MC-i
and MC-j are made with the ECS constructor: `createElementNS` is not wired to script (`vm/test_helpers.rs:187`), and
the parser maps every other namespace to HTML, so no parser path stands in for a general one. A namespace outside the
three has no representation (SQ-K2) and no cell:

| Cell | Input | At `610c1eb6` | After CL1 |
|---|---|---|---|
| MC-a | a non-element entity | S5, S6: not an input (`is_html_namespace` gates on `is_element`). S3, S4: no `TagType`, so false | `EcsDom::html_builtin` → `None` at every site. Unchanged |
| MC-b | an SVG or MathML element with local name `input` | S5, S6: not an input (the gate; pinned by `crates/dom/elidex-dom-api/src/focus/tests.rs:343`). **S3, S4: treated as an input** (no namespace test; `label.rs:17-18` names the slot) | not an input at every site. **S3 and S4 change, toward HTML §2.1.3**. The slot `#11-html-element-type-tests-without-namespace` is discharged for `input` at the migrated sites and guards only |
| MC-c | an HTML-namespace element whose local name is `INPUT` | S4, S5, S6: an input (`eq_ignore_ascii_case`). S1, S3: not (exact compare) — the sites disagree | not an input at every site (KI-2). **S4 – S6 change**. S4: not labelable (`label.rs:379-389` asserts the opposite for `INPUT`; that one assertion turns, its `BuTToN` and `TEXTAREA` ones stay). S5: the default of an element with no arm, −1 instead of 0. S6: with `type=hidden` and a valid `tabindex`, focusable. The cell needs a creation path that keeps the case (SQ-K1); the ECS constructor does. `create_element_ns` itself compares exactly (`crates/core/elidex-ecs/src/dom/mod.rs:489`) |
| MC-d | `type="HiDDen"` | Hidden at every site (each lowercases or compares ASCII case-insensitively) | Hidden (§2.3.3 step 2). Unchanged |
| MC-e | `type` absent; `""`; `" hidden"`; an unknown word; a value with an isolated surrogate | Text at every site (`as_scalar` → `None` reads as absent) | Text (steps 1.1 and 4; white space is not trimmed; a non-scalar value matches no keyword). Unchanged |
| MC-f | `type=select-one`, `type=textarea` | S1: `Select` / `TextArea` kinds; S7: `"text"` — the sites disagree | Text at every site. **S1 changes** (KD-9). Two things show it: the kind, and the value. With `value=x`, `textarea` had its value replaced by the (empty) child text and `select-one` ran the option set-up (`init.rs:128-134`); after, the value is `x` |
| MC-g | `type=image` | S1: `TextInput`; S2: `list` does not apply; S7: `"image"` — the sites disagree | the state is Image Button at every site; S2 and S7 unchanged; the kind projection keeps `TextInput` on one named arm (KD-9, OQ-K2) |
| MC-h | an `input` whose stored kind and whose `type` disagree, since the attribute was written without the event | S4 trusts the stored kind: Text state, then `hidden` written → labelable; Hidden state, then `type` removed → not labelable | S4 reads the attribute (HTML §4.10.2): not labelable; labelable. **S4 changes, in both directions** |
| MC-h2 | `type` written, then removed, with the event | — | S1's kind, S2, S4, S5, S6 and S7 agree after each step; for `image` with MC-g's one difference. A guard, not a change |
| MC-i | `HTMLInputElement` members on an SVG or MathML `input`, and on an HTML `INPUT` | prototype: `HTMLInputElement.prototype`. A borrowed `type` getter on an SVG `type=radio`: `"radio"`. `list` on **a second element**, with no `type` (and once with `type=text`) and a `list` that names the `id` of a `datalist` in the same tree: the `datalist`. `radio` cannot show this one, `list` does not apply to it at the base either | another prototype; the borrowed getter throws a TypeError; `resolve_input_list` gives none. **All three change** (§4.7). A real `input` with no `type`: `"text"`, unchanged |
| MC-j | a connected HTML `INPUT` with `disabled` and `tabindex=0` | not focusable | focusable: no element type of that name can be disabled. **Changes**. The same on `input`: not focusable, unchanged |
| MC-k | an HTML `input` created by each entry of §4.6 and by the parser; a foreign one | a state; none | the same |
| MC-l | `button` with `type` absent, `reset`, `button`, an unknown word, at creation and by the attribute change | its present kinds | the same (§4.6's split) |

### §5.4 Facets the first nested PR leaves, by name

| Facet (parent fact) | First reader inside the node | Lands in |
|---|---|---|
| widget class (F7) — `EcsDom::is_native_widget` (NEW) | F8's cascade computation (only a widget devolves); then F4 | **CL3** |
| devolvable / non-devolvable (F7) | F8 | **CL3** |
| button-layout class (F7) — `EcsDom::uses_button_layout` (NEW) | F4's probe-decided rows; outside the node, F1 (IBP-predicate) | **CL5** |
| replaced by kind (F4's identity facet) | `EcsDom::is_replaced_element` (NEW) | **CL5** |
| media element kinds (`audio`, `video`) | F16 | **CL2** |
| `img` as F6's subject | F6's writers | **CL4** |

### §5.5 The later nested PRs — scope, edges, open questions (each gets its own plan-memo)

- **CL2.** *Scope*: §5.1. *Edges*: ke1 in, ke2 out; E3 in, E7 and k19 out. *Open*: (1) the query has no production
  reader at its landing — its readers are CL5 and `IBP-ua-display`'s F15; the alternative, bundling it into CL5, is
  rejected by KD-12, and the plan states the pins that stand in for a reader. The plan also writes when that window
  closes: at CL5 (ke2) or at `IBP-ua-display` (E7), whichever lands first. (2) F16 is stated for a media element;
  the plan says whether the query answers for `video` as well as `audio` (F4 reads it for `audio` only).
- **CL3.** *Scope*: §5.1. *Edges*: ke1 in, ke3 out; part of E4 out. *Open*: (1) whether the cascade change that
  keeps the winner's origin through rollback (the parent's G8) is a behaviour-free PR in front of F8 — the likely
  stack; (2) F8 has no reader inside CL3 (its readers are CL5, if the probe keeps it, and IBP-layout): the parent
  ratified "always built", and the plan names the pins; (3) the per-§15.5.x table of widget and devolvability for
  every `input` state, including what Hidden and Image Button are.
- **CL4.** *Scope*: §5.1; the parent's `:1507-1514`, `:1525-1536` and Appendix B's loader facts are its input.
  *Edges*: ke1 in, ke4 out; E31 in. *Open*: (1) E31 has no owner or estimate (KP-9; the PM's, by 12-26 per the
  ruling's record); (2) the loader's extraction matches `img` in any namespace (the parent's Appendix B, not
  re-measured) — it moves onto the lookup, MC-b's cell there; (3) the clone row; (4) the population of
  entity-creation paths that take `Attributes`.
- **CL5.** *Scope*: §5.1; the parent's `:1500-1506`, `:1515-1529`. *Edges*: ke2 – ke4 in; E4 out. *Open*: (1) the
  probe's result, including whether F4 reads F8; (2) F4 lands with no consumer (I1), pinned as the parent lists;
  (3) named risk from §4.3 line 3: a classification looks up the element's own key and does not read F-4's
  equivalence table — every §16.3.3 equivalent classifies as ordinary either way at this base, and the plan pins it.
- **I18 and I19 bind CL2 – CL5** (F-4's §9.4 lines 7 – 8): each class is declared on `HtmlBuiltin` and read from the
  core value; none adds a trait method for classification or a query that takes a registry.

### §5.6 What the box-generation predicate asks of this program

`2026-12-box-generation-predicate.md` §4.2 ("the predicate memo") names IBP as the home of one decision, an element's
effective content source, and reads it in two ways: **Cc**, the content is not the element's flat-tree children, and
**Cp**, its `::before` and `::after` are suppressed. They are independent. F4's one answer, "is replaced", does not give
the pair.

**Who lands what.** The facts are CL3's (widgets), CL4's (the image state) and CL5's (F4, button layout). CL5's
plan-memo fixes the table below and shows that its facts are enough for every row. The composed decision, as a
function, lands in **IBP-layout**, in the PR that replaces layout's early returns: that is Cc's first reader, and
nothing inside this node reads either value (KD-10, KI-7).

| Element | (Cc, Cp) | State at CL5 |
|---|---|---|
| an element with no row here; `details`; `template` | (false, false) | — |
| `button` | (false, probe) | the first is fixed: its children are its content (the parent's I1) |
| `input`, Submit, Reset, Button, Color | (true, probe) | its content is its value, not children |
| `input`, the other states with a box; `textarea`, `select`, `meter`, `progress` | (true, true) | widgets, CSS UI 4 §7.2 |
| `input`, Hidden | no box | IBP-ua-display and IBP-layout place the rule; F4 answers explicitly |
| `iframe`, `embed`, `video` | (true, true) | HTML §15.4.1, with no condition on loading: an `embed` has no component that says so, and needs none |
| `canvas`, scripting enabled for it | (true, true) | it represents embedded content from the start (HTML §4.12.5). **Not yet drawn is the same row**: its `ImageData` comes at the first sync and is not the test |
| `canvas`, scripting disabled for it | (false, false) | it represents its fallback content (F10 through F10r) |
| `object` representing its children | (false, false) | **every `object` today**: nothing loads `object` content, so HTML §4.8.7's algorithm can only end in its fallback step |
| `object` representing an image, a plugin or a navigable | (true, true) | **not reachable**. Receiver: `#11-object-element-replacedness`, whose trigger is the first loading of `object` content. The PR that fires it adds this row's input; until then no code answers for it |
| `img`, available | (true, true) | F5 |
| `img`, pending | (true, true), **whatever its `alt`** | HTML §15.4.2, the second rule: the image is still expected |
| `img`, broken, no `alt` | (true, true) | the second rule again |
| `img`, broken, `alt` not empty | (true, false) | the third rule: non-replaced, its content is the text. In quirks mode with natural dimensions already, the second rule wins: (true, true) |
| `img`, broken, `alt` empty | (true, true) | the fourth rule: replaced, of size 0 |
| `audio` exposing a user interface | (true, true) | F16 (CL2) |
| `audio` not exposing one | no box | IBP-ua-display. The question is whether it **exposes a user interface**, with scripting disabled included, not whether `controls` is present; F16 reads it so |
| outermost `svg` (SVG2 §5.1.3) | (probe, probe) | **not decided**. CL5's probe decides whether it is replaced, and CL5's plan fixes both values from that. Replaced: (true, true), and the parent's pinned `foreignObject` cell (parent `:1097-1102`) fires at IBP-layout, where the text inside stops being painted and hit. Not replaced: its children are still walked, its Cp comes from the same probe, and that cell does not fire. CL5's plan says which, in so many words |
| an element below it; MathML | (false, false) here | F4 does not answer for them; how SVG and MathML draw is not this program's |

"Broken" includes a null selected source (no `src`, or an empty one), which is the parent's F6 order.

**Replacing an earlier Cp.** `#11-pseudo-generation-on-replaced-originating-element` may land Cp before IBP, on a
source that cannot see every origin: component presence misses an undrawn `canvas`, a pending `img`, a `video` and an
`embed`. **IBP-layout's PR above replaces it**, in the same PR that lands the decision, and it is done when all of these
hold:

1. Cp reads the decision. The earlier source has no reader left and is deleted, not kept as a fallback.
2. `::before` generates no box on: an undrawn `canvas` with scripting, a pending `img` with a non-empty `alt`, a broken
   `img` with an empty `alt`, a `video`, an `embed`.
3. It does generate one on: a broken `img` with a non-empty `alt`, a `canvas` with scripting disabled, an `object`
   showing its fallback, a `div`.

Cells 2 and 3 are red against component presence where that source is wrong, so a PR that only adds a first use of the
decision does not pass them. This is the check that the umbrella's sentence "IBP brings Cc and puts both on its
decision" (`2026-12-render-constructs-out-of-dom-tree.md`, the row "Whether an element is replaced") does not give by
itself. If IBP lands first, the slot's PR calls the decision and the same cells are its own. Moving Cc route by route
stays IBP-layout's, with the predicate memo's route table.

---

## §6. ECS-native and layering checks (seed; input)

| OO idiom the seam could be mistaken for | ECS-native form here |
|---|---|
| an element object that knows its class through a virtual method | a live query over `TagType`, `Namespace` and `Attributes`, composing a constant table declared per element kind |
| a per-document handler table the DOM owns | no entity state and no `EcsDom` field: the core value is code; the per-resolution value is passed by the caller (F-4's D-15) |
| a cached "kind" field kept in sync by observers | no cache: the state is derived at each read (KI-5); the one pre-existing cache, `FormControlState.kind`, is not read by any classification |
| a subclass per `input` type | one enum of states and a `match` |

Layering: no algorithm enters `vm/host/` — S7 becomes a marshal of a state's keyword. The mapping is engine-
independent and in `elidex-plugin`; `elidex-css`, `elidex-form-core`, `elidex-form` and `elidex-dom-api` already
depend on `elidex-ecs` and `elidex-plugin` (their `Cargo.toml`s), so CL1 adds no dependency edge.

Supported-surface testing (CL1; the per-PR plan fixes the cells): engine-independent unit tests for the mapping (22
keywords, the defaults, MC-d, MC-e), the lookup (MC-a – MC-c) and
each migrated site's existing tests; no new WPT subset is claimed.

---

## §7. Out of scope, dispositions, records

- **`FormControlKind` gaining an Image Button variant** — not CL1's (KD-9); `#11-input-type-keyword-state-mapping`
  keeps that half, re-worded by the PM at CL1's landing (PM 1883).
- **`button@type`** — outside F7's property (§5.3); reported (§10).
- **The six other labelable tags, the prototype chain's other arms and the name tests of §5.3's edge** — stay with
  `#11-html-element-type-tests-without-namespace`; CL1 settles `input` at its own sites and guards (MC-b, MC-i).
- **The trait's methods with no reader** — F-4's F4-1a (§4.1; OQ-K3).
- **A general "enumerated attribute → state" facet** for every reflected attribute — not built: one reader set
  (`input@type`) is this node's; a general facet is IDL-reflection work with its own population.
- **Everything the parent places elsewhere** stands: F5's removal (IBP-layout), F14, the presence-keyed sites, the
  slots of parent §6.
- **Records.** None is applied by this memo. At CL1's landing: the parent's Appendix B and §4.1 F7 rows get the
  annotation of §10 (1); the two slots above are updated by the PM.

---

## §8. Questions, all answered

- **OQ-K1 (architect) — answered, 2026-12-19**, in the structural review of draft 1. (1) The parent's Home-grounds
  sentence describes the seam's two dispatch forms; it does not ratify that a query sees a classification declared by a
  run-time handler. The queries keep their signatures. The condition is the wording of KD-6, KD-7 and §4.4, applied here.
  (2) CL1 meets k7 without a production call of a trait method.
- **OQ-K2 (PM 1883)** — CL1 closes the mapping half of `#11-input-type-keyword-state-mapping`. The slot keeps the Image
  Button control kind and the stale `default_value` path, with a new trigger, rewritten at CL1's landing; owner L3.
- **OQ-K3 (PM 1883)** — the order of k7 stays: CL1, then F4-1a.
- **OQ-K4 (PM 1883)** — E3 (→ CL2) and E31 (→ CL4) are tracked apart. LC-3 waits for CL1 only.
- **OQ-K5 (PM 1955)** — the other traits' move to design doc 07 §7.3.3's shape has its own slot,
  `#11-plugin-registry-static-dispatch-shape`. `#11-runtime-handler-element-classification` (§4.4) is registered too.
- **OQ-K6 (PM 1973)** — attribute selectors and HTML §4.16.2: the values of the attributes on its list, `type` among
  them, compare ASCII case-insensitively on an HTML element in an HTML document, and the matcher never does. Slot
  `#11-selector-html-attribute-value-case`, owner L1, trigger the next change to `match_attribute`, Re-eval-date
  2027-01-31. Its rule needs the element's namespace as well as the attribute's name. It does not block CL1.

---

## §9. Questions for the scout (facts the per-PR plans need; none blocks this memo)

- **SQ-K1**: which production creation paths can give an HTML-namespace element a local name that is not lower
  case (`createElementNS`, the XML-ish paths)? `Document.createElement` lowercases
  (`crates/dom/elidex-dom-api/src/document.rs:199`). (MC-c's fixture.)
- **SQ-K2**: what does `createElementNS` do with a namespace other than the three, and with null? (The key cannot
  represent it, §4.5.)
- **SQ-K3**: does any live branch touch the six files of §5.3 or `handlers/html.rs` (the focus lane's next slice;
  the L3 lane's `elidex-form-core/src/lib.rs` hunks, parent `:1609`, `:1612`)? (CL1's touch set at its cut.)
- **SQ-K4**: HTML §6.6.3's `tabIndex` getter step 3 returns 0 for every `input`; the `TagDefault::Input` arm
  returns −1 for a hidden one because the same function also feeds `is_focusable` (`predicate.rs:232`). Is that a
  recorded deviation of the focus lane's? CL1 keeps the arm's outcome either way.
- **SQ-K5** (F-4's SQ-3): does any of the seven sites need the compat registry? Read here: none takes a registry or
  an engine mode. The scout confirms at CL1's base.

---

## §10. Problems found in other memos (not edited here)

1. **Parent (IBP), Appendix B `:1828` and §4.1 `:1609-1612`** — every F7 code coordinate is stale at `610c1eb6`
   (for example `lib.rs:232-279` → `:255-303`; `matching.rs:401` → `:523-535`; `reconciler.rs:130` → `:325-336`;
   `html_input_proto.rs:783-806` → `:823-846`; the blind-spot example `well_known.type_attr`,
   `well_known.rs:1071` → `:1065`, still there). Line numbers only. Needs an annotation pointing to §5.3, in the parent's
   "recorded, not edited" idiom, at this memo's approval.
2. **Parent, Appendix B** — does not record that the sites disagree on **namespace** and on the **case of the local
   name** (MC-b, MC-c), only on keywords. Annotation as (1).
3. **Parent `:1365`, `:1396`, `:1400`, `:1422`** — the node row and E3 / E4 / E7 / E31 name `IBP-classify` as one
   unit. Correct as ratified; after this memo's approval they read through §5.2 (the parent's own rule,
   `:1382-1386`). An annotation, not a correction.
4. **F-4 umbrella (rev 5.5), D-5** — "building the core registry rejects a unit" assumes a run-time build of the
   core registry. Under KD-4 the core layer is code; the check is a test over every built-in (§4.3 line 2). F-4's
   owner re-reads D-5 and its F4-1b cells against that.
5. **F-4 umbrella, I12** — "each adds a facet" to the one trait. Under KD-7 this node's classifications are declared
   on the built-in set, not as trait methods. Needs a sentence there (OQ-K1 is answered).
6. **F-4 umbrella, §1.1's sketch** — `entry(namespace, local name) -> the handler + installed overlays` reads as one
   map; under KD-4 it is a core layer, to which F4-1b adds its members. Wording only.
7. **`docs/plans/2026-10-content-visibility.md:697` (c5)** — "IBP-classify → CV-details". Correct as written; after
   approval it reads "from CL1" (§5.2). An annotation.
8. **The fact survey** (`second-opinion/2026-12-05-ibp-seam-fact.md`) — its code lines are `94f9308f` ones (for
   example `form-core/src/lib.rs:246–251,860`, `reconciler.rs:132`); its conclusions were re-verified here (KP-1 –
   KP-6) and hold. No action.
9. **The predicate memo, §4.2, "Who brings each reading"** — its table left the `object`, `canvas` and `img` rows and
   the replacement of an earlier Cp to IBP without saying which of IBP's PRs. **Edited in this PR** to point at §5.6's
   table and completion conditions, so the two texts cannot drift.
10. **Code, not a memo**: `button@type` has two string sites (§5.3) and no slot that names the duplication.

---

## §11. Not verified

- **No code was compiled or run.** The signatures of §4.1 are a sketch; that `HtmlBuiltin` can be opaque and
  `core` a `&'static` value, and that the re-export keeps every use of `Namespace` compiling, are claims for CL1's
  plan.
- The parent's code coordinates for CL3 – CL5 (the cascade's origin handling, the loader, the reconcile seam, the
  clone table, `resource.rs`) were **not** re-read at `610c1eb6`.
- IBP-sandbox's and `#11-document-base-url`'s state beyond KP-8 and KP-9; whether E3 = N8 still holds after that
  memo's later amendments.
- The ledger text of `#11-input-type-keyword-state-mapping` and `#11-html-element-type-tests-without-namespace`
  (read only where the code names them, and in a lane note for the first's trigger).
- Command 2's reading was done file by file over the dom, css-selector, shell, core and `vm/host/html_*` files; the
  remaining files of its 268 lines were classified by path and not opened.
- Live branches' touch sets (SQ-K3); the creation paths of MC-c (SQ-K1).
- The F-4 umbrella was read at `d27ff582` in the sections named in §0.1 and in D-3, D-5 – D-8, D-15, §1.1 and §9.7;
  the rest of its 3954 lines was not read.
- `PORTFOLIO`, `dependency-order.md` and the PM 1862 record beyond the ruling file.

---

## §12. Definition of done (node)

- CL1 – CL5 landed, each from its own plan-reviewed plan-memo, in an order §5.2 allows.
- `git grep -n -e from_type_str -e from_tag_and_type_attr -e KNOWN_INPUT_TYPES -e create_html_element_registry -- crates`
  → 0 after CL1 (control: the same expression at `610c1eb6` → 22 lines), and §5.3's command 1 re-run shows no kept line that
  matches a keyword outside the one mapping.
- Every parent own-pin for the node (parent `:1525-1529`) holds after CL5.
- The parent's reqs 3, 4, 5 (as amended) and 6 discharged; E4 and E7 released by CL5 and CL2.
- The annotations of §10 (1) – (3) and (7) recorded by their owners.

---

## §13. Where the findings of draft 2's review landed

| Finding | Place |
|---|---|
| F1 the constructor has no key | §4.6 (new), KD-9, §4.1's table, S1's row; MC-f, MC-k, MC-l |
| F2 look-alikes reach the receiver and the prototype | KD-13, §4.7 (new), S2's and S7's rows; MC-i |
| F3 "unchanged" was wrong for labels | MC-h (both directions), MC-h2 |
| F4 the old name branches in focus | §4.7, three rows; MC-c (S5, S6, the label assertion), MC-j |
| F5 the hand-over of the content source | §5.6, rewritten; the predicate memo's §4.2 |
| F6 the edge of the population | §5.3 "The edge of the population", MC-b's wording, §7, OQ-K6 |
| F7 the built-ins' own rules and old tests | §4.1 "The rules the built-ins own", §4.4's cell |

Draft 3's review (PM 1974):

| Finding | Place |
|---|---|
| the outermost `svg` was fixed before the probe | §5.6, its row |
| the interned `type` name is still there | §5.3 "What neither command sees"; §10 (1); §11's bullet removed |
| MC-i could not fail for `list` | MC-i, a second element |
