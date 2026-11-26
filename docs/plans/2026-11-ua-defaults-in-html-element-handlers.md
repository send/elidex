# `#11-ua-defaults-in-html-element-handlers` (F-4) — every HTML element's UA rules and presentational hints on the `HtmlElementHandler` seam (umbrella plan-memo)

This memo is the **umbrella** for slot `#11-ua-defaults-in-html-element-handlers` (owner Layout; a slot since PM 1146,
a prerequisite program to the list-counter program's LC-3 since **PM 1153**, 2026-11-27, the user's ruling of that
program's OQ-2: 「これは Z ですね」). The work is edge-dense (cascade origin and order × spec-status classification ×
engine modes × shadow trees × the plugin seam × three other programs' ratified text), so by CLAUDE.md *Edge-dense
work* it is a multi-PR program: this memo fixes the end state, the slices and their order, and each slice then gets
its own plan-memo and `/elidex-plan-review` before code. Rev 1.1, 2026-11-27. Branch
`layout-ua-defaults-handlers-plan`, worktree `wt-f4-plan`, base `301eae83` (origin/main). **Docs only.**

**Status (rev 1.1).** Rev 1.1 folds **PM 1162** (2026-11-27): OQ-1 ruled (a), delete the dead facets in F4-1
(§8, with each concern's current home and the Plugin-first findings of §9.8); OQ-2 ruled (i'), the current-status
compat-gated mappings move to core in F4-3, which derives their cells (§8, §5); OQ-3 ruled B, `IBP-classify` first:
F4-0 proceeds now and F4-1 waits for `IBP-classify`'s landing, with a re-evaluation on 2026-12-16 (§7); §9.6 (1)
`tt` → compat, after #408's stated reasons were quoted and each given a rung (§4.2); §9.6 (2) `dir` accepted, with
the cells named (§9.6). No open question is left in §8.

**What this memo decides** (§0.5): the one form UA defaults take (§1), the per-feature status classification and how
a layer follows from it (§1.3, §4), how cascade origin, specificity and order are kept and tested (§1.4, §2, §6), the
reach into shadow trees (§1.5), the placement of `details`' UA shadow sheet (§1.6), the slices and their order with the
window table that grounds it (§5), and the further amendment of E0 this program causes (§4.3). The order against
`IBP-classify` is the PM's ruling (B, PM 1162; §7), recorded here, not decided by this memo. **What it does not
decide**: any slice of the list-counter program (§9 states only what LC-3 and LC-5 get from this form), and
`IBP-classify`'s registry shape (§7.3: this memo's registry decisions are input lines to that plan).

**The PM's six scope items** are answered in: (1) the move and its form — §0.5 D-1 – D-4, D-14, §1.1 – §1.2, §5;
(2) per-attribute status — D-5, §1.3; (3) origin, order, specificity and shadow reach — D-8, D-9, §1.4 – §1.5, §2,
§6; (4) E0's gate and #408 — §4; (5) CV-details' UA shadow sheet and F-17 — D-11, §1.6; (6) the order against
`IBP-classify` — §7 (ruled B, PM 1162).

**Approval scope**: a plan-review of this memo ratifies §0.5's decisions, §2's invariants, §5's slice set / order /
constraints and §9's records. §1's mechanism sketches (type and function names, signatures, crate-internal layout),
§6's cell expectations and the per-slice obligations are **input to each slice's plan-review**, which re-derives them
and may change them. A name marked (NEW) is a proposal for the slice that introduces it.

---

## §0. Frame, inputs, premises, decisions

### §0.1 Coordinate frame

- Every `file:line` reference is at main `301eae83` (`git rev-parse --short HEAD` in the worktree → `301eae83`),
  except references into other plans, which name their own commit. Each slice's plan re-greps at its own base.
- "The list-counter memo" is `docs/plans/2026-11-list-counter-ua-rule-and-hints.md` at rev 3.7, commit `f619a19b`
  (branch `layout-list-counter-hints-plan`, PR #793, not merged; read with `git -C <wt-lch-plan> show
  f619a19b:docs/plans/2026-11-list-counter-ua-rule-and-hints.md`). It is cited as **"list-counter memo rev 3.7
  (`f619a19b`)"** with § ids. Its file is not in this worktree's tree; no path into it is a `file:line` of this base.
- "E0" is `docs/plans/2026-06-e0-shell-style-compat-mode.md`; "A0" is
  `docs/plans/2026-06-web-api-compat-split-design.md`; "IBP" is `docs/plans/2026-09-inline-box-predicate.md`; "the
  E26 memo" is `docs/plans/2026-10-content-visibility.md`, read at `c9e3eef2` for its Erratum 2 (that erratum is on the
  list-counter branch; Erratum 1 and D7 are also at `301eae83`).
- Spec text is quoted from `.claude/tools/webref body <spec> <anchor>` with its `# source:` URL (§3.2); every § number
  is from `webref heading` / `webref coverage-map` (§3).
- Ground order for every decision (CLAUDE.md 至上命題): (1) spec → (2) where the spec is silent, elidex's principles →
  (3) only then measurement, as evidence. No decision here reaches rung (3) for its outcome; §5.2's census is a
  measurement of elidex's own output, used to prove that a move changes nothing. The memo cites no other engine.
- "A cell turns wrong" means: an observable that holds its spec value before a slice lands and does not hold it
  after. A cell that changes from one wrong value to another is not a hazard. A cell that the ruled carve (§0.2)
  places outside core is **carved**, not wrong; a change of the carve's extent is stated as such (Δ2, §5.2).
- "UA default" below means either kind of unit HTML §15.2 names: a rule of the user-agent level style sheet, or a
  presentational hint.

### §0.2 Inputs inherited (ratified; stated, not re-argued)

- **OQ-1 of the list-counter program — PM 1152 (user, 2026-11-27).** The user's words: 「既存の私の意見は一旦無視していいです。あなたに求めたいのは今現在 valid な仕様を考えることと、それ以外は compat に落とす振り分けです」.
  *Reading*: **DR-4** in its rung-1 force — every engine mode is held to HTML §15, less a compat carve recorded as a
  nonconformance (list-counter memo rev 3.7 (`f619a19b`) §1.2, §8 OQ-1 (a)). *Option*: **B** — a UA default's layer
  follows the status of the markup feature it maps: a current-standard feature is core in every engine mode; a
  feature HTML §16 lists as obsolete is compat (ibid. §1.5 P-1b, §1.6, §8 OQ-1 (b)). E0 is amended per that memo's §9
  record (§4.3 below lists which passages, and what this program adds).
- **PM 1158 (2026-11-27; the user left the call to the PM).** HTML §16.1's *obsolete but conforming* features go to
  compat beside §16.2's *non-conforming* ones (ibid. §8 OQ-1 (c)).
- **OQ-2 of the list-counter program — PM 1153 (user, 2026-11-27): Z.** F-4 runs first, as its own program; every
  HTML element's UA rules and presentational hints move onto `HtmlElementHandler`; then LC-3 lands the list hints in
  the form F-4 lands (ibid. §8 OQ-2). This memo's mandate.
- **The seven input lines** of ibid. §9 (the F-4 entry). §9.1 below answers each.
- **D-6 of the list-counter program** (ibid. §0.4): HTML §15.3.7's rule `ol, ul, menu { counter-reset: list-item }`
  is core in every mode, and `dir` has it with them by HTML §16.3.3's "must"; the rule's text, layer and modes do
  not change with the form. F-4 lands no list rule; it lands the form LC-3 writes that rule in.
- **E26 D7** (the E26 memo, §0.4 D7; user-ratified with that memo): `HtmlElementHandler` *declares* a UA shadow
  template — the tree's shape and its UA shadow sheet — as data, and builds nothing. §1.6 places that sheet in this
  program's form; it does not re-decide D7.
- **PM 1162 (2026-11-27)**, the rulings on rev 1's open questions and §9.6. Each is recorded where it applies, with
  rev 1's options kept as the record: OQ-1 (a) and OQ-2 (i') in §8, OQ-3 B in §7 and §8, §9.6 (1) and (2) in §4.2 and
  §9.6.

### §0.3 Facts measured at `301eae83`

| # | Fact | Command / location |
|---|---|---|
| B1 | The seam: `HtmlElementHandler` (`crates/core/elidex-plugin/src/traits.rs:222`) has `spec_level` (`:227`), `default_style` (`:232`), `create_element` (`:237`), `parse_behavior` (`:240`), `accessibility_role` (`:245`). Its only uses are inside `elidex-plugin` | `git grep -n -E 'create_html_element_registry\|HtmlElementHandler\|default_style\(' -- crates` → hits under `crates/core/elidex-plugin/` only (`README.md:5`, `src/lib.rs:81`, `src/handlers/mod.rs:6`, `src/handlers/html.rs`, `src/traits.rs`) |
| B2 | Built-ins: six handlers (`div`, `a`, `img`, `script`, `button`, `iframe`), registered at `crates/core/elidex-plugin/src/handlers/html.rs:190`–`:195`; two carry a `default_style` (`a`: blue + underline; `iframe`: inline-block 300×150 with a 2px inset border) that disagrees with `UA_CSS` (`a:link` `#0000ee`, no `iframe` rule) and is read by nothing | `git grep -n 'registry.register_static' -- crates/core/elidex-plugin/src/handlers/html.rs` → the six lines |
| B3 | The plugin `CssRule` (`traits.rs:177`) is a string pair (`selector: String`, `declarations: Vec<(String, String)>`); `elidex-plugin` has no dependency on any elidex crate, so it cannot name `elidex_css::Selector`, `elidex_css::Declaration` (`crates/css/elidex-css/src/declaration.rs:50`) or `EcsDom` | `sed -n '/^\[dependencies\]/,/^\[/p' crates/core/elidex-plugin/Cargo.toml` lists no `elidex-*` line; `elidex-ecs` lists `elidex-plugin`; `elidex-css` lists `elidex-plugin`, `elidex-ecs`; `elidex-style` lists `elidex-css`, `elidex-ecs`, `elidex-plugin`; `elidex-dom-compat` lists `elidex-css`, `elidex-ecs`, `elidex-plugin`, `elidex-bidi` |
| B4 | `HtmlSpecLevel` (`crates/core/elidex-plugin/src/spec_level.rs:10`) has `Html5`, `Legacy`, `Deprecated`; it is read once, by the trait's default (`traits.rs:227`–`:228`) | `git grep -n 'HtmlSpecLevel' -- crates` → `lib.rs:76` (re-export), `spec_level.rs:10`, `traits.rs:10`, `:227`, `:228`, `:444` |
| B5 | The core UA sheet: `UA_CSS` (`crates/css/elidex-style/src/ua.rs:14`–`:193`), parsed once by `ua_stylesheet` (`:197`) as `Origin::UserAgent`. Two production reads: the sheet list of every document resolve (`crates/css/elidex-style/src/lib.rs:357`) and the shadow-tree list `[ua, shadow_sheet]` (`crates/css/elidex-style/src/walk.rs:409`–`:414`) | `git grep -n -E 'ua_stylesheet\(' -- crates` less `legacy_ua_stylesheet`: `lib.rs:357`, `walk.rs:409`, the definition, and seven test lines in `ua.rs` |
| B6 | Every selector in `UA_CSS` has a type selector as its subject compound; none has a combinator, a pseudo-element or an at-rule; compounds use `:link`, `:visited`, `:disabled`, `:not([type=…])` and `[dir='ltr']`-style attribute tests | by reading `ua.rs:15`–`:192` in full |
| B7 | The legacy UA sheet: `LEGACY_UA_CSS` (`crates/dom/elidex-dom-compat/src/legacy_ua.rs:28`–`:32`), three rules (`strike`, `big`, `center`), `Origin::UserAgent`; passed as an extra UA sheet by the shell's compat arm (`crates/shell/elidex-shell/src/lib.rs:127`–`:131`) and the print path (`crates/shell/elidex-shell/src/pipeline.rs:416`); **not** in the shadow-tree list (B5), so a `strike` inside a shadow tree gets no rule in any mode | `git grep -n -E 'legacy_ua_stylesheet\(' -- crates` |
| B8 | The hint generator: `get_presentational_hints` (`crates/dom/elidex-dom-compat/src/presentational.rs:47`), a `match` on the tag string. Its arms: the `dir` attribute on every element (`:61`, `push_dir_attr` `:426`, reading descendant text for `auto`); `width` / `height` (`:98`–`:115`); `bgcolor` / `background` (`:118`–`:133`); `align` (`:136`–`:160`); `table` `border` / `cellspacing` (`:163`–`:175`); `img` `border` (`:167`–`:169`); `font` (`:177`–`:179`); `valign` (`:182`–`:184`); `cellpadding`, read from the ancestor `table` (`:187`–`:189`, `:673`). It reads `TagType` and `Attributes` and no `Namespace` | by reading `presentational.rs:44`–`:194` in full |
| B9 | The hint seam in the cascade: `collect_and_cascade`'s `extra_declarations` (`crates/css/elidex-style/src/cascade/mod.rs:218`–`:239`) — `Origin::Author`, `Specificity::default()`, `stylesheet_index` 0, `source_order` 0, `TreeContext::Element`, pushed before the sheets. Fed by `hint_generator` at one call (`walk.rs:219`), reached from the flat-tree walk (`walk.rs:321`) and from `preliminary_root` (`walk.rs:252`) | `git grep -c -E 'hint_generator\|no_hints\|get_presentational_hints' -- crates` summed → 53 lines |
| B10 | UA-origin order today: `importance_layer` 0 for normal UA declarations (`cascade/mod.rs:93`–`:101`), then context, specificity, `stylesheet_index` (core sheet 0, legacy sheet 1: `lib.rs:356`–`:361`), `source_order` (`cascade/mod.rs:65`–`:85`). The matcher takes the highest specificity among a rule's matching selectors (`cascade/mod.rs:324`–`:330`) and walks every rule of every sheet for every element (`:310`–`:318`) | by reading |
| B11 | Selector matching reads no namespace: a type selector matches the tag string of an element in any namespace | `git grep -n -i 'namespace' -- crates/css/elidex-css/src/selector` → 0 lines; control: `git grep -n -i 'namespace' -- crates/css/elidex-style/src/walk.rs` → `:96` |
| B12 | E0's gate: `presentational_compat` of `StyleCompatPolicy` (`spec_level.rs:228`), read once in production, by `resolve_with_mode` (`crates/shell/elidex-shell/src/lib.rs:118`–`:156`): the compat arm passes `[legacy_ua]` + `get_presentational_hints`, the core arm `[]` + the shell's `no_hints` (`:162`). `PipelineResult.engine_mode` can change between two `re_render` calls on one DOM (`crates/shell/elidex-shell/src/tests.rs:925`–`:946`) | by reading |
| B13 | Cascade entries: 92 lines match the three entry names | `git grep -c -E '(resolve_styles(_with_compat)?\|prepare_print_style)\(' -- crates` summed → 92; the list-counter memo rev 3.7 (`f619a19b`) §5.3 LC-3 classifies the same 92 (4 production calls, 1 tool, 3 benches, 1 fixture, 75 test lines, 3 definitions, 1 delegation, 4 doc lines) |
| B14 | No UA shadow tree exists yet | `git grep -c -w 'UserAgentShadowRoot' -- crates` → no line; control: `git grep -c -w 'ShadowRoot' -- crates/css/elidex-style/src/walk.rs` → 2 |
| B15 | The facets `ParseBehavior`, `AccessibilityRole`, `ElementData` have no reader outside `elidex-plugin` | `git grep -n -E 'ParseBehavior\|AccessibilityRole\|ElementData' -- crates` less `crates/core/elidex-plugin/` → 0 lines; control: `git grep -c 'ParseBehavior' -- crates/core/elidex-plugin` → 16 lines over three files |
| B16 | Design SSoT of the trait: `docs/design/ja/07-plugin-system.md` §7.2 (`:28`–`:35`, `fn default_style(&self) -> &[CssRule]`) and §7.6 (`:181`–`:185`, `HtmlSpecLevel` "タグ単位の分類"); `docs/design/ja/15-rendering-pipeline.md:11` ("TagType … HtmlElementHandlerプラグインにディスパッチ") | `git grep -n -E 'HtmlElementHandler\|default_style\|HtmlSpecLevel' -- docs/design/ja docs/architecture` |

### §0.4 Premise notes

- **PN-1 (the slot draft).** The draft slot text (list-counter memo rev 3.7 (`f619a19b`) §7 F-4) says the split is
  "classified by `HtmlSpecLevel`". That is superseded by its own later note and by input line (1): `HtmlSpecLevel`
  is per tag and B classifies per mapped feature. §1.3 is the replacement.
- **PN-2 (IBP's and E26's anchor).** IBP `:1200` and E26 D7 cite the trait at `traits.rs:214`; at `301eae83` it is
  `:222` (B1). A drifted line number, not a drifted fact.
- **PN-3 (the built-ins' `default_style`).** The two `default_style` values in `handlers/html.rs` are not a second
  UA sheet that the move must preserve: nothing reads them (B1, B2), and they disagree with the sheet that is read.
  They are deleted with `default_style` (D-14); the census (§5.2) is taken from the forms that are read.
- **PN-4 (#408's `tt` exception; corrected in rev 1.1).** Rev 1 cited only the reach ground. #408 states **three**
  reasons, at two sources. `crates/css/elidex-style/src/ua.rs:68`–`:72` (at `301eae83`), verbatim: "<tt> is HTML
  §16.2-obsolete but stays in the CORE sheet (not the compat legacy sheet): its monospace rendering is harmless,
  shared with the conforming code/kbd/samp, and must reach shadow trees — where the compat legacy sheet is NOT
  applied (walk.rs builds the shadow list as [ua, shadow_sheet]). Moving it to the compat sheet regressed compat
  shadow <tt> rendering (Codex #408)." The PR's issue comment of 2026-06-25 ("Update — `<tt>` shadow regression
  fixed (bc20ed58)"; `gh api repos/send/elidex/issues/408/comments`) says the same: "the one §16.2-obsolete
  exception, kept in core because its monospace is harmless, shared with the conforming `code`/`kbd`/`samp`, and
  must reach shadow trees". The trigger was Codex's P2 inline comment on `ua.rs:68` ("Keep tt rendering reachable
  in compat shadow trees"). The rung of each reason is given in §4.2. In brief, none is a rung-1 reason for core
  placement. The reach ground is a property of the sheet list (B5, B7), not of `tt`: every legacy rule has the same
  defect, and `tt` was the one whose regression was reported. §1.5 removes the property, and §4.2 takes the
  consequence for `tt`.
- **PN-5 (the mandate's "per-element").** HTML §15's rule blocks are not per element: one selector list names
  elements of different status (`address, blockquote, center, …, listing, …, xmp { display: block; }`, §15.3.3;
  `code, kbd, samp, tt`, §15.3.4; `del, s, strike`, ibid.), and some rules have no element subject at all
  (`[hidden]`, §15.3.1; `[dir]`, §15.3.5). §1.1 says what "per element" means for both.

### §0.5 Decisions

Each line names the rung that decides it. Mechanism names are input (approval scope).

- **D-1 — one form, on the element kind.** A UA default is a unit of one of two kinds, the two cascade positions
  HTML §15.2 names: a **UA rule** (a rule of the user-agent level style sheet) or a **hint mapping** (a
  presentational hint). Both are declared, as data, by the element kind's `HtmlElementHandler`, in one value —
  `UaDefaults` (NEW) — that replaces `default_style`. The three forms of B5, B7 and B8 and the plugin's own
  `CssRule` form (B3) are deleted (D-14). *Rung 1*: HTML §15.2 (two positions, no third). *Rung 2*: Plugin-first
  (HTML tag behaviour on the plugin trait, not in a sheet, a second sheet and a `match`); One issue, one way.
- **D-2 — a UA rule belongs to its subject element; the spec's selector lists are split by subject.** Each rule
  unit's selector has, as its subject compound's type, the element whose handler declares it; a spec rule with a
  list of *n* subjects is *n* units. Rule text is CSS, parsed once by the existing parser as `Origin::UserAgent`.
  *Rung 1*: specificity is per selector, not per list (Selectors 4 §15), so the split changes no specificity.
  *Rung 2*: the unit of status is the subject, not the spec's block (PN-5) — a block cannot be classified, a
  subject can; and the registry key becomes the rule index, so the cascade reads an element's own rules instead of
  every rule (B10). "新しい型を足す前に既存の抽象": the text goes through the parser that exists; no selector type
  moves into `elidex-plugin` (B3).
- **D-3 — rules with no element subject are the global-attribute contribution.** One `UaDefaults` value for "every
  HTML element" (HTML §3.2.6 Global attributes) is held by the registry beside the per-element entries, and is
  where `[hidden]`, `[dir]` and their like are declared. At `301eae83` its only member is the `dir`-attribute
  mapping (B8). *Rung 1*: those rules' subject is every HTML element. *Rung 2*: One issue, one way (the same unit
  type; no "sheet for the rest").
- **D-4 — a hint mapping is keyed by the markup feature it maps, and declares it.** A mapping names its keys (one
  or more content attributes, or an element state for the cases HTML maps a state — §15.5.9's color well), its
  status (D-5) and a function from a read-only view of the element to declarations. The five mapping forms HTML
  §15.2 defines by name — *maps to the pixel length property*, *the dimension property*, *the dimension property
  (ignoring zero)*, *the aspect-ratio property*, *the aspect-ratio property (using dimension rules)* — each have one
  implementation, shared by every mapping that uses them. The declared keys are the mapping's style-input
  dependency: a change of a key attribute is a style-input change of the element, and of no other attribute. *Rung
  1*: HTML §15.2's definitions. *Rung 2*: ECS-native first (a pure function of components; the dependency is data,
  not a convention); One issue, one way (five named forms, five functions).
- **D-5 — status is a fact per unit; the layer is derived from it by one function.** Every UA rule unit, every
  hint mapping and every handler carries an `HtmlFeatureStatus` (NEW): *current*, *obsolete but conforming* (HTML
  §16.1) or *non-conforming* (HTML §16.2) — the spec's three classes, with the § that gives it. The layer is not
  written per unit: one total function maps status to `HtmlSpecLevel` — current → `Html5` (core, every engine
  mode); both obsolete classes → `Legacy` (compat). That function is option B (PM 1152) with PM 1158, in one
  place. **There is no exception list**: `tt` is classified by its status (§4.2), and `dir` needs none (D-6).
  *Rung 1*: HTML §16.1 / §16.2 give the status. *Rung 2*: the carve criterion (the three-layer rule; ruled, PM
  1152 / PM 1158); One issue, one way — #408's criterion had status "plus exceptions", and each exception was a
  decision every later rule had to be checked against.
- **D-6 — HTML §16.3.3's equivalences are a registry fact, not copied rules.** "User agents must treat *x* elements
  in a manner equivalent to *y* elements … for purposes of rendering" is declared once per *x*: the registry
  resolves *x*'s UA defaults to *y*'s entry — every unit *y* has, in the layer *y* has it, overlays included. An
  *x* holds no UA default of its own. **F-4 lands no equivalence** (none of the five has a rule at `301eae83`:
  `git grep -n -w -E 'dir\|listing\|plaintext\|xmp\|acronym' -- crates/css/elidex-style/src/ua.rs
  crates/dom/elidex-dom-compat/src/legacy_ua.rs` → two lines, both the `dir` *attribute* in `bdo[dir=…]`
  (`ua.rs:106`, `:107`) — no line names any of the five as an element; control `git grep -c -w 'strike' --
  crates/dom/elidex-dom-compat/src/legacy_ua.rs` → 4); the declaration lands with its first user — LC-3, for
  `dir` (§9.2). *Rung 1*: HTML §16.3.3's "must" is a requirement outside §15, so no carve reaches it. *Rung 2*: One
  issue, one way (one statement of the equivalence, no per-rule membership).
- **D-7 — the layer is applied where the registry is built, not in the cascade.** The core registry holds the
  handlers of current elements with their core units, and is what every resolution uses unless the embedder chooses
  otherwise. The compat contribution — the handlers of obsolete elements, and **overlays** that add obsolete-feature
  units to a current element's entry — is declared in `elidex-dom-compat` and installed onto the core registry by
  that crate's one install function (NEW); the result is the compat registry. The shell's dispatcher (E0 §1c) passes
  the compat registry when `presentational_compat()` is true and the core registry otherwise. `elidex-style`
  receives a registry and reads no `EngineMode` and no `StyleCompatPolicy`. *Rung 2*: Whole-engine core / compat
  consistency (legacy code stays out of core crates, and an `App` build that does not link the compat crate has
  none of it); Plugin-first ("Hot path built-in は static dispatch、… policy は dynamic extension"); the A0 §3.2b
  pattern (a mode decides what is installed).
- **D-8 — lookup is by element identity, with no tree input.** The key is the element's namespace and local name;
  HTML §15's sheets open with `@namespace "http://www.w3.org/1999/xhtml"`. The lookup does not ask which tree the
  element is in, so core units and — under the compat registry — compat units reach the document tree, author
  shadow trees and UA shadow trees alike. The shadow-tree list `[ua, shadow_sheet]` (B5) loses its first member.
  *Rung 1*: HTML §15.2 ("for all documents that contain HTML elements"); the `@namespace` line. *Rung 2*:
  ECS-native first — the answer is a function of the entity's `TagType` and `Namespace`, not of a list a walker
  assembled for the tree it happens to be in. **When the namespace half lands is §5.2's Δ3**: B11 shows today's
  reach is namespace-blind, so restricting it changes outcomes for foreign elements; the census decides the slice.
- **D-9 — cascade origin, specificity and order are kept, by construction and by census.** UA rule units enter the
  cascade as `Origin::UserAgent` declarations with their selector's specificity, exactly as a sheet's rules do.
  Their order key is (global contribution before the element's own; within each, core before compat; within each,
  declared order) — which, for every pair of rules that can match one element at `301eae83`, is the order of B10.
  Hint mappings feed the one existing hint position (B9), unchanged: author origin, specificity 0, before every
  author rule. A unit's declared order within a handler is the order of the spec's sheet. *Rung 1*: HTML §15.2;
  CSS Cascade 5 §6.1 (origin, context, specificity, order of appearance), §6.5. *Test*: §5.2's census and §6.
- **D-10 — no cascade entry can be without the core units.** No entry takes a hint generator or an extra UA sheet;
  the only UA-default input an entry has is a registry, and every registry contains the core registry (the compat
  one is built by installing onto it, D-7). So input line (2) holds at every one of B13's entries by construction.
  *Rung 2*: Security-by-structure's shape applied to correctness — an invariant held by what can be constructed,
  not by each caller passing the right argument.
- **D-11 — a UA shadow tree's sheet is part of its host kind's `UaDefaults`.** E26 D7's template (shape and sheet)
  is the third member of the value D-1 defines: the sheet's rules are UA-origin units scoped to that kind's UA
  shadow tree. For `details`, HTML §15.5.5's shadow form (`:host summary`, the `:host([open])` pair of D7) is
  declared by the `details` handler; the document form (`details > summary:first-of-type`) is a rule unit of the
  `summary` handler. *Rung 1*: HTML §15.5.5 gives both forms. *Rung 2*: E26 D7 (ratified); One issue, one way.
- **D-12 — the move is outcome-preserving, and every delta is named.** Before any unit moves, a census pins the
  computed result of every existing UA default (§5.2, F4-0). The program's deltas are exactly Δ1 – Δ4 of §5.2 (Δ4 is
  OQ-2's, ruled (i'), PM 1162); any other census change in a slice is a defect of that slice.
- **D-13 — four slices, in the order §5.2 derives** (F4-0 census → F4-1 the seam and the core rules → F4-2 the
  compat install and the legacy rules → F4-3 the hints), each with its own plan-memo and `/elidex-plan-review`.
  F4-1 starts after `IBP-classify` has landed (OQ-3 ruled B, PM 1162; §5.2 k7); F4-0 does not wait.
- **D-14 — the old forms are deleted, in the slice that moves their content.** `UA_CSS` and `ua_stylesheet`
  (F4-1); the plugin `CssRule`, `default_style` and the two unread values (F4-1); the dead facets
  `create_element` / `ElementData`, `parse_behavior` / `ParseBehavior`, `accessibility_role` / `AccessibilityRole`
  and the plugin's `Attributes` alias (F4-1; OQ-1 ruled (a), PM 1162; §8); `LEGACY_UA_CSS` and
  `legacy_ua_stylesheet` (F4-2); the `extra_ua_sheets` parameter (F4-2); `get_presentational_hints`, the
  `hint_generator` parameter and both `no_hints` functions (F4-3). *Rung 2*: 後方互換性は維持しない; One issue, one
  way (the program does not end with a seam and a legacy path).
- **D-15 — the registry is not entity state.** It is a session-level resource chosen per resolution (B12: the mode
  can change between two resolutions of one DOM), CLAUDE.md's side-store exception (b); it is not held on entities
  and not keyed by entity. The parsed form of the rule text is a cache keyed by element kind, built once per
  registry. No per-entity store is added: "which handler" is a live lookup over `TagType` and `Namespace` (a marker
  component would be a second copy of them — IBP §1's Home grounds say the same of classification).

### §0.6 OO idioms translated (ECS-native first)

| Shape in the code today | ECS-native shape this program lands |
|---|---|
| A global style sheet object that every element is matched against, rule by rule (`UA_CSS`; B10) | UA defaults are data of the element kind. The cascade system reads the units of the entity's kind — a lookup over two components (`TagType`, `Namespace`) — and the units of the global contribution; nothing is "matched against everything" |
| A second sheet object appended by the embedder for one mode, and a tree walker that forgets to append it (B7) | The layer is which contributions are installed in the registry the embedder passes; a walker has no list to assemble, so there is nothing to forget |
| A converter object with a class switch (`match tag { "table" => …, "td" | "th" => … }`, B8) that the embedder injects as a callback | Hint mappings are data of the element kind: (keys, status, pure function of the element's components). The cascade system calls the mappings of the entity's kind; there is no callback |
| "Is this legacy?" answered by where the code lives (which sheet, which crate) and by comments naming exceptions | Answered by a value on the unit (`HtmlFeatureStatus`) and one function from it to a layer |
| A mode flag consulted while resolving ("if compat { … }") | No flag in the resolving system. The mode is consumed once, by the embedder, when it picks a registry |

---

## §1. The end state

### §1.1 Units and their home

```
HtmlElementHandler                      (crates/core/elidex-plugin; one per element kind)
  tag_name, status() -> HtmlFeatureStatus (NEW), spec_level() = layer_of(status())
  ua_defaults() -> &UaDefaults (NEW)
        rules:   [UaRule (NEW)      { status, css: "<one or more rules whose subject is this element>" }]
        hints:   [HintMapping (NEW) { keys, status, map: fn(&dyn ElementView (NEW), &mut HintSink (NEW)) }]
        shadow:  Option<UaShadowTemplate (NEW; E26 D7's)>   // tree shape + UA shadow sheet text

HTML element registry (connected by IBP-classify, OQ-3 B; F4-1 adds the UA-default parts below)
  entry(namespace, local name) -> the handler + installed overlays (UaDefaults values from the compat crate)
  global: UaDefaults                    // HTML §3.2.6: units whose subject is every HTML element
  equivalences: x -> y                  // HTML §16.3.3 (D-6); none at F-4's landing
```

- **Core built-ins** live in `elidex-plugin`, one module per HTML §15 subsection under a `handlers/html/` (NEW)
  directory (the present `handlers/html.rs` is 278 lines and would pass 1000 with every element; it is authored as
  modules from F4-1 on, not split later). This is the crate IBP's ratified §1 names as Home of the element-kind
  classifications and E26 D7 names for the template; the three programs meet on one trait.
- **Compat** lives in `elidex-dom-compat`: handlers for obsolete elements (`strike`, `big`, `center`, `font`, and
  `tt` — §4.2), and overlays for the obsolete attributes of current elements (`table[bgcolor]`, `td[align]`,
  `img[border]`, …). An overlay is a `UaDefaults` value registered against an existing entry; it is not a second
  handler, so the handler's other facets (`IBP-classify`'s classifications, §7) have one owner. The trait has no
  parse-behaviour or role facet: F4-1 deletes them (OQ-1 (a), §8).
- **The element view** is the read-only interface a mapping function sees: the element's own attributes and state,
  and the related-element facts HTML §15 itself names — today the `table` a cell belongs to (`cellpadding`, B8).
  `elidex-plugin` cannot name `EcsDom` (B3), so the view is a trait there and the cascade implements it over the
  DOM. Its method set is F4-3's to derive from the mappings that exist; the decision is only that a mapping has no
  other access to the world.
- **What "per element" means** (PN-5): a rule is on the handler of its subject. `center`'s `display: block` is a
  unit of `center`'s (compat) handler; `div`'s is a unit of `div`'s. The repetition is of a declaration, not of a
  decision: each is a fact about its element, with its own status. Where two elements are equivalent *by spec*, D-6
  states it once.

### §1.2 How the cascade consumes it

For an element E the cascade's UA-origin candidates are: the global contribution's rule units, then the rule units
of E's entry (the handler's, then installed overlays', each in declared order) — matched by the existing selector
matcher with the existing arguments, pushed with `Origin::UserAgent` and the matched selector's specificity. The
sheet list (`ElementSheets`) then holds author sheets only. Hint candidates are the mappings of the global
contribution and of E's entry, called in the same order; their output is the block `collect_and_cascade` pushes at
the hint position (B9). The pseudo-element path (`generate_pseudo_entity`,
`crates/css/elidex-style/src/pseudo.rs:28`) takes its UA candidates from the originating element's entry through the
same lookup — one lookup, two callers, no second list.

`elidex-style` builds, once per registry, the parsed form of every rule unit (a cache keyed by element kind, D-15).
A rule unit whose subject compound does not name its handler's element, or which fails to parse, is rejected when
that cache is built — in a test for the built-ins, and as an install error for a runtime extension.

### §1.3 Per-feature status (scope item 2)

| Feature | Status (HTML) | Layer by D-5 | Where it is declared |
|---|---|---|---|
| `li`, `ol`, `ul`, `menu` and their §15.3.7 rules | current (§4.4.5 – §4.4.8) | core | their handlers' rule units |
| `ol[start]`, `ol[reversed]`, `li[value]`, `ol[type]` | current | core | hint mappings of `ol` / `li` (LC-3, LC-5) |
| `li[type]`, `ul[type]` | non-conforming (§16.2: "type on li elements", "type on ul elements") | compat | overlays on `li` / `ul` (LC-5) |
| `dir` (the element) | non-conforming (§16.2) — and equivalent to `ul` for rendering (§16.3.3) | `ul`'s, unit by unit | the equivalence `dir → ul` (D-6; LC-3). `dir[type]` follows `ul[type]`, through the overlay on `ul`'s entry |
| `tt` | non-conforming (§16.2); no §16.3.3 equivalence | compat | a compat handler (§4.2) |
| `strike`, `big`, `center`, `font` | non-conforming (§16.2) | compat | compat handlers |
| `img[border]` | obsolete but conforming when its value is "0" (§16.1); non-conforming otherwise (§16.2: "border on img elements (except as noted in the previous section)") | compat either way (PM 1158) | an overlay on `img`. The mapping exists only for values greater than zero (§15.4.3), so the unit's status is *non-conforming*; the "0" value has no mapping to classify |
| `table[bgcolor]`, `td[align]`, `table[width]`, `hr[width]`, `td[height]`, `valign`, `cellpadding`, `cellspacing`, `background`, … | non-conforming (§16.2, each by name) | compat | overlays on their elements |
| `width` / `height` → the dimension properties on `img`, `video`, `embed`, `object`, `iframe` | current (conforming attributes; HTML §15.4.3) | core by D-5 — compat-gated today; **moved to core in F4-3** (OQ-2 ruled (i'), PM 1162; Δ4) | core hint mappings of their handlers |
| `width` / `height` on `canvas` (generated today as dimension hints, `presentational.rs:111`–`:114`) | current attributes, but HTML §15.4.3 maps them **only to the aspect-ratio property** on `canvas` ("The width and height attributes map to the aspect-ratio property on canvas elements"), not to the dimension properties | **open — pending the PM** (R1 Ax4 finding: the spec maps canvas width/height to aspect-ratio, not to dimension properties). Not recorded as a core unit | not decided here. The aspect-ratio mappings for `canvas`, `img` and `video` are open from R1 as well |
| the `dir` attribute | current (§3.2.6) — and a UA rule by HTML §15.3.5, generated as a compat hint today | core by D-5 — compat-gated today; **moved to core in F4-3, still as a hint** (OQ-2 ruled (i'); Δ4). Its UA-rule position stays `#11-dir-attribute-ua-rule-in-core`'s (list-counter memo rev 3.7 (`f619a19b`) §7 F-2; registered, PM 1148) | a core hint mapping of the global contribution |

`HtmlFeatureStatus` records the spec's class and nothing else; "value-dependent" status (`img[border]`) is stated
at the granularity at which a unit exists. A status that has no unit needs no entry: the classification is of UA
defaults, not a conformance checker's table.

### §1.4 Origin, specificity and order (scope item 3)

- **UA rules stay UA-origin style rules with selector specificity.** A unit is CSS text parsed as
  `Origin::UserAgent`; its declarations take `importance_layer` 0 (normal) or 3 (important), as today (B10).
- **Hints stay author-level, specificity 0, before other author rules.** One hint position, unchanged (B9). CSS
  Cascade 5 §6.5 describes a separate author presentational-hint origin; elidex models the position as author
  origin at order 0, which differs only once `revert`, a user origin or layers exist — a facet of
  `#11-css-wide-revert-keyword` (list-counter memo rev 3.7 (`f619a19b`) §7 F-3), not changed here.
- **Order.** D-9's key. Two rules that could match one element are, at `301eae83`, always two rules with that
  element as subject in the core sheet, or one in the core sheet and one in the legacy sheet (B6, B7) — the first
  pair keeps its sheet order as declared order within the handler, the second keeps core-before-compat. The global
  contribution holds no UA *rule* at `301eae83`, so "global before the element's own" decides nothing yet; it is
  fixed now so that the first global rule's lander (`#11-dir-attribute-ua-rule-in-core`, or `IBP-ua-display`'s
  `[hidden]` rule) pins its tie-break cell instead of choosing an order.
- **What is tested** is §5.2's census (the computed result of every unit, in both modes, in a document tree and in
  a shadow tree, at three entries) and §6's order cells.

### §1.5 Reach into shadow trees (scope item 3)

D-8: the lookup has no tree input. Three consequences, each a row of §5.2:

1. Core units reach shadow trees as they do today (B5) — no change.
2. Compat units reach shadow trees under the compat registry. Today they do not (B7): `<strike>` in a shadow tree
   has no `line-through` in `BrowserCompat`. That cell turns right (Δ1).
3. `:host` rules and rules scoped to a UA shadow tree are units of the host kind's UA shadow sheet (D-11). They
   are UA-origin and belong to that shadow tree's context: for an element inside the UA shadow tree, its own
   kind's units and the UA shadow sheet's units compare in one context, by specificity and then order (own kind
   first) — so `:host summary { display: list-item }` beats `summary { display: block }` on specificity, as HTML
   §15.5.5 needs. No such unit exists at `301eae83` (B14); the mechanism that applies a UA-origin shadow sheet is
   CV-details' (E26 D7, "built by CV-details"), and this memo fixes only where the sheet is declared and that its
   candidates come through the same lookup. **Named risk for CV-details** (not decided here): a `:host`-*subject*
   UA rule against the host's own-kind rule on one property — CSS Cascade 5 §6.1's context step would let the outer
   one win; D7's set has no such rule (its `:host` compounds are ancestors, not subjects).

### §1.6 `details`' UA shadow sheet and F-17 (scope item 5)

- **Placement.** The UA shadow sheet is `details`' handler's, inside its `UaDefaults` (D-11). The E26 memo's §11
  placeholder "`<the UA shadow sheet's file>`" is, in this form, the module of `details`' handler.
- **Who lands it.** CV-details, as E26 D7 and Erratum 2 have it: the `:host summary` rule with its counter pair
  (`display: list-item`, `counter-increment: list-item 0`) and the second slot's positive pair. F-4 lands no UA
  shadow sheet (B14: there is no tree to style). If CV-details lands after F-4 it writes the sheet in this form;
  if before, F4-1 moves it (§7.4).
- **F-17 (`#11-disclosure-counter-styles`).** Its declarations — `list-style: disclosure-closed inside` and the
  `[open]` rules, both forms — are added to two units that then exist: the document form is a rule unit of the
  `summary` handler (`details > summary:first-of-type`, `details[open] > summary:first-of-type`), the shadow form
  is in `details`' UA shadow sheet. Both are *current* features, so both are core. F-17 adds no form and needs no
  seam change; it stays the only lander of those declarations (PM 1148).
- **E26's §11 D7 check** ("a test parses the core UA sheet and the UA shadow sheet and finds their
  `content-visibility` rules …") names two sheets that will be units of handlers; the check is re-derived on this
  form by whichever of CV-details and F4-1 lands second (§9.4).

### §1.7 The cascade's entry points

Every cascade entry of B13 reduces to one resolve entry that takes a registry. `resolve_styles` (the entry the WPT
harness, the benches and most tests use) passes the core registry. The shell's `resolve_with_mode` passes the
compat registry or the core one (D-7). The print entry (`prepare_print_style`,
`crates/css/elidex-style/src/page.rs:207`) takes a registry where it takes a hint generator today, and its
`preliminary_root` step (`walk.rs:252`) uses the same lookup as the walk. There is no entry-specific hint logic
left to diverge.

---

## §2. Coupled invariants

The axes: **A** cascade position (origin / specificity / order), **B** status → layer, **C** engine mode and
entry, **D** tree (document / author shadow / UA shadow), **E** element identity (namespace, equivalence), **F** the
seam's other users (IBP-classify's facets, E26's template), **G** style-input dependency (invalidation), **H** the
window between slices. Each pair that intersects, with what holds at the intersection:

| ID | Pair | Invariant at the intersection | Lands / checked |
|---|---|---|---|
| I1 | A × the split of selector lists (D-2) | For every element, the set of (matched selector, specificity, declarations) UA-origin candidates, and their relative order where two set one property at one specificity, equals the pre-move set. A spec list `a, b { … }` split into two units gives each of `a` and `b` the specificity of its own selector — the value the matcher took before (B10) | F4-1; census + the order cells of §6 |
| I2 | A × B | A unit's layer never changes its cascade position: a compat UA rule is a UA-origin rule, a compat hint is at the hint position. Core-before-compat is an order key *within* UA origin only | F4-2, F4-3 |
| I3 | A × D | A UA-origin candidate reaches an element the same way in every tree (D-8); a hint already does (B9). The only tree-dependent UA candidates are a UA shadow sheet's, scoped to that tree (D-11) | F4-1 (core), F4-2 (compat, Δ1) |
| I4 | B × C | Which units a resolution sees is decided by the registry it was given, and by nothing else: no `EngineMode` or `StyleCompatPolicy` read in `elidex-style` (`git grep -n -E 'EngineMode\|StyleCompatPolicy' -- crates/css/elidex-style` → 0 lines at `301eae83` and at the end state; control `git grep -c 'EngineMode' -- crates/shell/elidex-shell/src/lib.rs` → 7) | every slice |
| I5 | C × entries (D-10) | Every entry of B13 gets every core unit. No argument of any entry can remove one | F4-1 (rules), F4-3 (hints) |
| I6 | C × the mutable mode (B12) | The registry is chosen per resolution. Two resolutions of one DOM under different modes give each mode's result with no state carried on entities from the first (D-15); `engine_mode_gates_presentational_hints` (`tests.rs:925`) stays the cell | F4-2, F4-3 |
| I7 | B × E (equivalence) | An element with a §16.3.3 equivalence has, in every mode, exactly the units its target has in that mode — overlays included (`dir[type]` follows `ul[type]`). Its own status is not consulted for its UA defaults | LC-3 (first user); F4-1 provides the lookup step |
| I8 | D × E (namespace) | An element outside the HTML namespace gets no HTML UA default, in any tree — once Δ3 lands. Until then the one lookup site carries the namespace-blind reach of B11, and no second site tests a namespace for UA defaults | F4-1 or the slot named in Δ3 |
| I9 | B × D × `tt` | `tt` moves to the compat layer in the slice in which compat units reach shadow trees, and not before (#408's regression: a compat `tt` that did not reach shadow trees) | F4-2 (constraint k1) |
| I10 | A × G | A hint mapping reads only its declared keys (and the related-element facts its view offers). An attribute that is no mapping's key and no selector's test is not a UA-default style input of the element | F4-3 |
| I11 | G × overlays | The dependency set of an element is the union over its handler's and its installed overlays' keys; installing the compat contribution adds keys and removes none | F4-3 |
| I12 | F × D-1 | One trait, three programs: this program's `UaDefaults`, IBP-classify's element-kind classifications (F4's identity part, F7), E26's template. Each adds a facet; none adds a second registry or a second lookup. `IBP-classify` connects the registry and F4-1 extends it (OQ-3 ruled B, PM 1162; §7) | §7; F4-1 |
| I13 | F × D-11 | A UA shadow sheet's rules are declared by the host kind and by no sheet file; the E26 "no non-UA writer" check and the LC-2k `list-item` search (§9.2) read the handler modules | CV-details / F4-1, whichever is second |
| I14 | H × D-14 | Between F4-1 and F4-3 old and new forms coexist **by source, never by element**: a given source (core sheet, legacy sheet, hint generator) is wholly in one form in every window. No other program adds a UA default in an old form in those windows (§5.3) | §5 |
| I15 | H × the census | Every census cell that is right in the window before a slice is right after it, except the named deltas; a census cell that changes outside Δ1 – Δ4 fails the slice | every slice |
| I16 | A × pseudo-elements | A UA rule whose selector has a pseudo-element is a unit of its originating element's handler and reaches `generate_pseudo_entity` through the same lookup. None exists at `301eae83` (B6); the path is built in F4-1 so the first such rule (a `::marker` rule, or `q`'s `::before`) needs no second route | F4-1 |
| I17 | B × the dead facets | The facets B15 lists have no reader. F4-1 deletes them (OQ-1 ruled (a), PM 1162), so the connected trait has no dead half. Each concern keeps its present home (§8 OQ-1's table), and the Plugin-first defects among those homes are the PM's slots (§9.8) | F4-1 |

---

## §3. Spec coverage map

Seeded with `.claude/tools/webref coverage-map html 2.1.8 html 15.1 html 15.2 html 15.3.3 html 15.3.4 html 15.3.5
html 15.3.7 html 15.3.8 html 15.3.10 html 15.4.3 html 15.5.5 html 16.1 html 16.2 html 16.3.3 html 3.2.6
css-cascade-5 6.1 css-cascade-5 6.2 css-cascade-5 6.5 selectors-4 15 css-shadow-1 3.2.2 css-shadow-1 3.2.3`. The
Touch column names the slice; the sites are §1's.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §2.1.8 Conformance classes | "may be designated … as supporting the suggested default rendering"; "must, while so designated, implement the rules the Rendering section defines" | the designation reading | none — input (DR-4, PM 1152; §0.2) | ✓ (ruled) | no |
| WHATWG HTML §15.1 Introduction | "expected to render an element so that it conveys … the meaning"; *being rendered* | — | none — frame for §15's "expected" | ✗ | no |
| WHATWG HTML §15.2 The CSS user agent style sheet and presentational hints | UA-level rules vs "author-level zero-specificity presentational hints" | rule / hint — the two unit kinds (D-1) | the registry's rule units → UA origin; hint mappings → the hint position (F4-1, F4-3) | ✓ | yes (hints) |
| WHATWG HTML §15.2 The CSS user agent style sheet and presentational hints | the five named mapping forms (pixel length; dimension; dimension ignoring zero; aspect-ratio; aspect-ratio using dimension rules) | one function per form (D-4) | the shared mapping functions (F4-3) | ✗ (three of five exist at this base — pixel length, dimension, dimension ignoring zero; the two aspect-ratio forms have no mapping and are not added by this program) | yes |
| WHATWG HTML §15.3.3 Flow content | the block rules; `align` hints | per subject (D-2): conforming subjects core, `center` compat; `listing` / `plaintext` / `xmp` have no rule at this base (D-6, F-12) | rule units moved (F4-1, F4-2); `align` mappings moved (F4-3) | ✗ (only the rules and hints `UA_CSS`, `LEGACY_UA_CSS` and the generator hold; the section's other units are `#11-ua-sheet-html-rendering-display-fidelity`'s and `IBP-ua-display`'s) | yes (`align`) |
| WHATWG HTML §15.3.4 Phrasing content | the phrasing rules; `font` hints | per subject: `tt`, `strike`, `big` compat (§4.2); `font` mappings compat | rule units moved (F4-1, F4-2); `font` mappings moved (F4-3) | ✗ (as above) | yes (`font`) |
| WHATWG HTML §15.3.5 Bidirectional text | `[dir]` rules; `bdi`, `bdo` | the `dir` attribute is generated as a compat hint today (B8) | `bdi` / `bdo` units moved (F4-1); the `dir`-attribute mapping moved to core, still as a hint (F4-3; OQ-2 ruled (i')) | ✗ | yes (`dir`) |
| WHATWG HTML §15.3.7 Lists | the list rules and hints | the list-counter program's (D-6, D-7 of its memo) | none by F-4 beyond moving `ul, ol` margins / padding, `li`, `ol` (F4-1); LC-3 / LC-5 write the rest in this form | ✗ | yes (LC's) |
| WHATWG HTML §15.3.8 Tables | table rules; `bgcolor`, `align`, `border`, `cellpadding`, `cellspacing`, `width`, `height`, `valign`, `background` hints | each hint's status by §16.2 (§1.3) | rule units moved (F4-1); mappings moved as overlays (F4-3) | ✗ (the units that exist) | yes |
| WHATWG HTML §15.3.10 Form controls | form-control rules | per subject | rule units moved (F4-1) | ✗ (defects of the moved rules are `#11-form-control-ua-rendering-fidelity`'s, moved verbatim) | no |
| WHATWG HTML §15.4.3 Attributes for embedded content and images | `width` / `height` map to the dimension properties; `img[border]` | conforming `width` / `height` core (OQ-2 ruled (i')); `border` > 0 non-conforming | mappings moved, `width` / `height` to core (F4-3) | ✗ (the `align` / `hspace` / `vspace` rules of the section have no mapping at this base) | yes |
| WHATWG HTML §15.5.5 The details and summary elements | document form and shadow form of the `summary` rule | two homes (D-11) | none by F-4; CV-details, the document form's lander and F-17 write in this form (§1.6) | ✗ | no |
| WHATWG HTML §16.1 Obsolete but conforming features | "Authors should not specify a border attribute on an img element. If the attribute is present, its value must be the string "0"" | status *obsolete but conforming* → compat (PM 1158) | `HtmlFeatureStatus` (NEW) and its layer function (F4-1) | ✓ (the one §16.1 feature with a §15 mapping) | yes |
| WHATWG HTML §16.2 Non-conforming features | the obsolete elements and attributes, by name | status *non-conforming* → compat | each unit's status (F4-1 – F4-3) | ✗ (the features that have a UA default at this base; §1.3) | yes |
| WHATWG HTML §16.3.3 Other elements, attributes and APIs | "must treat *x* elements in a manner equivalent to *y* elements … for purposes of rendering" — `acronym`/`abbr`, `dir`/`ul`, `listing`/`pre`, `plaintext`/`pre`, `xmp`/`pre` | five equivalences | the registry's equivalence step (D-6); none declared by F-4 | ✓ (five sentences; `webref body html other-elements,-attributes-and-apis`) | no |
| WHATWG HTML §3.2.6 Global attributes | attributes every HTML element may have | the global contribution (D-3) | the registry's global `UaDefaults` (F4-1 creates it; F4-3 gives it its first member) | ✗ | yes |
| CSS CASCADE 5 §6.1 Cascade Sorting Order | origin and importance; context; specificity; order of appearance | UA normal / UA important; outer vs inner context | unchanged comparator (`cascade/mod.rs:65`); the order key of D-9 | ✓ (the steps elidex implements; layers and the user origin are absent and stay absent) | no |
| CSS CASCADE 5 §6.2 Cascading Origins | the user-agent origin | — | rule units enter as `Origin::UserAgent` | ✓ | no |
| CSS CASCADE 5 §6.5 Precedence of Non-CSS Presentational Hints | UA-origin or author presentational-hint origin; "A document language may define" which | HTML defines author-level, zero specificity (§15.2) | the hint position (B9), unchanged | ✗ (the separate origin is `#11-css-wide-revert-keyword`'s facet) | yes |
| CSS Selectors L4 §15 Calculating a selector’s specificity | specificity of a selector; of a selector list's matching member | per selector | D-2's split; I1 | ✓ | no |
| CSS SHADOW 1 §3.2.2 Selecting Shadow Hosts from within a Shadow Tree | the host in shadow-tree context | a UA shadow sheet's `:host` compounds | none by F-4 (CV-details, E26 D7); D-11 fixes the declaring handler | ✗ | no |
| CSS SHADOW 1 §3.2.3 Selecting Into the Light: the :host, :host(), and :host-context() pseudo-classes | `:host`, `:host()` | as above | none by F-4 | ✗ | no |

**Breadth**: K = 4 specs, M = 22 rows — a multi-PR program by rule (preflight's SPLIT-RECOMMENDED is the
expected verdict for an umbrella); each slice's plan carries its own map. Preflight verifies the HTML and Selectors
rows; its label table has no entry for the two CSS labels `webref coverage-map` emits ("CSS CASCADE 5", "CSS SHADOW
1"), so those five rows were verified by hand: `webref heading css-cascade-5 6` → §6.1 Cascade Sorting Order, §6.2
Cascading Origins, §6.5 Precedence of Non-CSS Presentational Hints; `webref heading css-shadow-1 3` → §3.2.2, §3.2.3
with the titles above (2026-11-27).

### §3.1 User-input touch audit

Hint mappings convert author-controlled attribute values into declarations (§15.2's parsers: non-negative
integers, dimension values, legacy colours). F-4 **moves** the conversions and changes none: the same functions,
called from mappings instead of from a `match`. No new attribute is parsed and no parser's accepted set changes; the
known defects of the moved parsers keep their slots (`#11-dom-compat-legacy-color-whitespace-empty-order`,
`#11-dom-compat-legacy-color-named-colors`, `#11-dom-compat-legacy-color-code-points`, cited in
`presentational.rs:278`–`:365`). UA rule text is static. A runtime extension's rule text is parsed by the same CSS
parser as an author sheet's and is rejected whole if a unit's subject is not its handler's element (§1.2).

### §3.2 Normative text quoted

- HTML §15.2 — "The CSS rules given in these subsections are, except where otherwise specified, expected to be used
  as part of the user-agent level style sheet defaults for all documents that contain HTML elements. Some rules are
  intended for the author-level zero-specificity presentational hints part of the CSS cascade; these are explicitly
  called out as presentational hints." (`# source: https://html.spec.whatwg.org/multipage/rendering.html#the-css-user-agent-style-sheet-and-presentational-hints`)
- HTML §15.2 — "When the text below says that an attribute attribute on an element element maps to the dimension
  property (ignoring zero) (or properties) properties, it means that if element has an attribute attribute set, and
  parsing that attribute's value using the rules for parsing nonzero dimension values doesn't generate an error,
  then the user agent is expected to use the parsed dimension as the value for a presentational hint for
  properties" (same source; the other four forms are defined beside it).
- HTML §2.1.8 — "User agents that are designated as supporting the suggested default rendering must, while so
  designated, implement the rules the Rendering section defines as the behavior that user agents are expected to
  implement." (`# source: https://html.spec.whatwg.org/multipage/infrastructure.html#conformance-classes`)
- HTML §16.1 — "Authors should not specify a border attribute on an img element. If the attribute is present, its
  value must be the string "0". CSS should be used instead." (`# source: https://html.spec.whatwg.org/multipage/obsolete.html#obsolete-but-conforming-features`)
- HTML §16.2 — "Elements in the following list are entirely obsolete, and must not be used by authors" (the list
  has `dir`, `strike`, `big`, `center`, `tt`, `font`, `listing`, `plaintext`, `xmp`, `acronym`); "The following
  attributes are obsolete (though the elements are still part of the language), and must not be used by authors"
  (the list has "border on img elements (except as noted in the previous section)", "type on li elements", "type on
  ul elements", "bgcolor on table elements", "width on table elements", "align on div elements").
  (`# source: https://html.spec.whatwg.org/multipage/obsolete.html#non-conforming-features`)
- HTML §16.3.3 — "User agents must treat dir elements in a manner equivalent to ul elements in terms of semantics
  and for purposes of rendering." (and the same sentence for `acronym` / `abbr`, `listing` / `pre`, `plaintext` /
  `pre`, `xmp` / `pre`; `# source: https://html.spec.whatwg.org/multipage/obsolete.html#other-elements,-attributes-and-apis`)
- HTML §15.3.3 opens its sheet with `@namespace "http://www.w3.org/1999/xhtml";` and lists `center`, `listing`,
  `plaintext`, `xmp` beside `div` and `p` in one `display: block` rule (`# source: https://html.spec.whatwg.org/multipage/rendering.html#flow-content-3`).
- CSS Cascade 5 §6.5 — "All document language-based styling must be translated to corresponding CSS rules and
  enter the cascade as rules in either the UA-origin or a special-purpose author presentational hint origin between
  the regular user origin and the author origin. … A document language may define whether such a presentational
  hint enters the cascade as UA-origin or author-origin; if so, the UA must behave accordingly." (`# source: https://drafts.csswg.org/css-cascade-5/#preshint`)
- CSS Cascade 5 §6.1 — "When comparing two declarations that are sourced from different encapsulation contexts,
  then for normal rules the declaration from the outer context wins, and for important rules the declaration from
  the inner context wins." ; "Each declaration has the same specificity as the style rule it appears in."
  (`# source: https://drafts.csswg.org/css-cascade-5/#cascade-sort`)

---

## §4. E0's gate and #408 on the new classification (scope item 4)

### §4.1 E0

E0's decision has three parts; each maps as follows.

| E0 (as amended by PM 1152) | In this form |
|---|---|
| One engine-wide `EngineMode`; `StyleCompatPolicy` derived from it in parallel to the Web-API policy (§1a; A0 §5's E0 row) | unchanged |
| One boolean, `presentational_compat()`, gating "the legacy UA sheet + the legacy hints" together (§1a `:59`–`:63`; §6 Q1) | unchanged in shape: one boolean gates **whether the compat contribution is installed** (D-7). What it covers is every unit D-5 classes `Legacy`: obsolete elements' handlers and obsolete-feature overlays, rules and hints alike. No mode splits them, so the boolean does not grow |
| The shell consults it at every resolve seam through one dispatcher, `resolve_with_mode` (§1c); `elidex-style` stays mode-agnostic (§2 Axis 1); the compat algorithm stays in `elidex-dom-compat` (§5 item 5) | the dispatcher stays the one reader of the policy and picks a registry (D-7). `elidex-style` is mode-agnostic in a stronger sense: it has no compat-shaped parameter at all (I4). The compat units stay in `elidex-dom-compat` |

### §4.2 #408

#408 split the UA rules by element conformance — conforming elements' rules in the core sheet, §16.2-obsolete
elements' in the compat sheet — with `tt` kept in core for reach, and (by the list-counter program's D-6) `dir` as a
second exception on HTML §16.3.3's ground. In this form:

- **The criterion becomes D-5's function**, and reaches what #408 could not: hints (option B), and obsolete
  *attributes* of conforming elements (a per-tag split cannot say `li` is current and `li[type]` is not).
- **`dir` is not an exception.** Its rules are `ul`'s by D-6, in `ul`'s layer; nothing classifies `dir`'s own units
  because it has none.
- **#408's reasons for `tt`'s exception, and their rungs** (PM 1162 §9.6 (1): under the N→1 rule, why `tt` was the
  exception is stated before the exception is folded; quotes and sources in PN-4):

  | # | #408's reason (verbatim) | Rung | Why |
  |---|---|---|---|
  | R-a | "its monospace rendering is harmless" | pragmatic | A judgement of low cost, not a requirement. No spec text and no elidex principle makes "harmless" a criterion for layer. PM 1152's criterion is the feature's status |
  | R-b | "shared with the conforming code/kbd/samp" | pragmatic | A fact about the sheet's text: HTML §15.3.4 writes `tt` in one selector list with `pre, code, kbd, samp`. A selector list is not a unit of status (PN-5). Splitting it changes no specificity (Selectors 4 §15; D-2). So the sharing gives no layer |
  | R-c | "must reach shadow trees — where the compat legacy sheet is NOT applied (walk.rs builds the shadow list as [ua, shadow_sheet])" | pragmatic, as a reason for **core placement** | The requirement it serves is rung 1: a UA rule applies to every element it matches, in any tree (HTML §15.2, "for all documents that contain HTML elements"). But that requirement asks for reach wherever the rule applies. It does not ask for the core layer. Core placement was a workaround for a sheet-list property (B5, B7). F-4 keeps the rung-1 requirement without the workaround: D-8 gives compat units the same reach, k1 moves `tt` only in the slice where that reach lands, and T-SH2 tests it |

  None of the three is a rung-1 reason for keeping `tt` in core, so PM 1162's carve applies.
- **`tt`'s exception is withdrawn — the overturn of #408's exception is recorded (PM 1162).** #408's three reasons
  are R-a – R-c above. R-c's requirement is kept by D-8 and k1, while R-a and R-b decide no layer. With the ground
  gone, `tt` is what HTML §16.2 says it is: `tt`'s handler is a compat handler, and its `font-family:
  monospace` is installed with the compat contribution. Lens (no principle selects keeping `tt` in core): *Whole-engine
  core / compat consistency* → compat (an entirely obsolete element; no "modern standard baseline" reason); *One
  issue, one way* → compat (no exception list, D-5); *Ideal over pragmatic* → compat; *ECS-native first*, *Plugin-first*
  → indifferent; *Supported-surface testing* → needs the cells of §6 (`tt` in a shadow tree under the compat
  registry stays monospace; `tt` under the core registry is the initial family). **Effect** (Δ2, §5.2): in
  `BrowserCompat` — production — nothing changes, in any tree. In `BrowserCore` / `App` `tt` stops being monospace:
  the recorded carve of PM 1152 ("the rules of §16.2-obsolete elements") now includes the one §16.2 element #408
  had left outside it. The criterion is the ruled one; the **extent** of the recorded nonconformance grows by `tt`,
  and that is recorded (§4.3, §9.6). **Ruled (PM 1162)**: the growth is inside PM 1152's carve, because `tt` is
  obsolete under HTML §16.2. This was conditional on #408's reasons not being rung 1, which the table above shows.

### §4.3 The E0 / A0 record: what is already amended, and what this program adds

**Already amended** (list-counter memo rev 3.7 (`f619a19b`) §9, "Amendment record", under PM 1152 / PM 1158 — not
repeated here): E0 §0 (`:26`–`:30`), §1a (`:43`–`:46`), §1c (`:79`–`:86`), the note on `registry` (`:93`–`:96`), §2
Axis 4 (`:117`–`:120`), §3's lead and rows (`:128`–`:132`, `:136`, `:137`), §5 item 4 (`:193`–`:194`); A0 §3.2b
(`docs/plans/2026-06-web-api-compat-split-design.md:516`). That record assigns to F-4 "any further E0 / A0 passage
that move changes". The line numbers were re-read at `301eae83` and hold.

**Amendment record — `docs/plans/2026-06-e0-shell-style-compat-mode.md` (E0), further changes caused by F-4 (PM
1153).** *Decision*: the user's ruling of OQ-2, Z (PM 1153). *Idiom*: recorded, not edited — the plan file is not
touched; this paragraph and the PM decision are the record, and the landings ledger carries a pointer (the PM's /
pmo's to apply, as for the first record). Each passage, and what holds once the named slice has landed:

| E0 passage | Says | After F-4 | Slice |
|---|---|---|---|
| §1c, compat arm (`:79`–`:80`) | "today's exact call: `legacy_ua_stylesheet()` as an extra UA sheet + `&get_presentational_hints` + `Some(registry)`. **Byte-identical.**" | amends: the arm passes the compat registry; both named functions are deleted (D-14) | F4-2, F4-3 |
| §1c, core arm (`:81`–`:86`) | `resolve_styles_with_compat(dom, author, &[], &no_hints, …)`; "`no_hints` = a shell-local 1-line empty generator" | amends: the arm passes the core registry; `no_hints` is deleted. (Its "no hints" was already amended to "no compat hints" by the first record) | F4-3 |
| §2 Axis 1 (`:100`–`:107`) | "`elidex-style` stays mode-agnostic … the shell … *selects which existing elidex-style entry to call*"; "`legacy_ua_stylesheet`/`get_presentational_hints` remain in `elidex-dom-compat`"; "E0 moves **no algorithm**" | first clause **kept** and strengthened (I4). Second amends: the shell selects a registry for the one entry. Third amends in letter, kept in substance: the two functions cease to exist; the compat rules and conversions they held remain in `elidex-dom-compat`, as handlers and overlays | F4-2, F4-3 |
| §3 rows, Touch column (`:136`, `:137`) | the gated sites are `legacy_ua_stylesheet()` and `get_presentational_hints` "(shell, unchanged)" | amends: the gated site is the compat install | F4-2, F4-3 |
| §3.1 (`:147`–`:153`) | the gated conversion is "via `get_presentational_hints` (in `elidex-dom-compat`, **unchanged**)" | amends as to the function; the list of what is gated (`bgcolor`/`width`/`align`/…) is the first record's item (d), which is now **this program's** (OQ-2 ruled (i'), PM 1162): F4-3 amends it, because the conforming `width` / `height` hints leave the gated list | F4-3 |
| §5 item 3 (`:192`) | "`BrowserCompat` path = **byte-identical**" | a landing-time acceptance criterion of E0, not a standing invariant; recorded because Δ1 changes a `BrowserCompat` result (legacy rules now reach shadow trees) | F4-2 |
| §5 item 5 (`:195`) | "Compat algorithm stays in `elidex-dom-compat`; crate boundaries / no impl moved" | **kept** for the compat algorithm. Units cross the boundary in both directions. `tt`'s rule moves from the core sheet into `elidex-dom-compat` (§4.2; F4-2). The conforming `width` / `height` mappings and the `dir`-attribute mapping move out of `elidex-dom-compat` into core handlers (OQ-2 (i'); F4-3). This is the first record's item (d) clause "stops holding for that conversion", now F4-3's | F4-2, F4-3 |
| §1a (`:59`–`:63`), §6 Q1 (`:200`–`:203`) | one boolean; grow "if a future mode must split" the two halves | **kept** (§4.1) | — |
| §2 Axis 3 (`:112`–`:116`), §5 item 6, §1b | the core arm is test-only; one mode authority on `PipelineResult` | **kept** | — |

*A0*: §3.2b (`:516`) "style layer derives: style-compat policy (UA sheet + presentational hints on/off)" — already
amended to "the legacy unit"; under F-4 the unit is "the compat contribution of the HTML element registry". No
further A0 passage changes: §5's E0 row (`:750`–`:755`) is about the derivation, which is kept.

*#408's statements of its criterion* (`crates/css/elidex-style/src/ua.rs:111`–`:116`, `:68`–`:72`;
`crates/dom/elidex-dom-compat/src/legacy_ua.rs:1`–`:11`; `crates/dom/elidex-dom-compat/src/lib.rs:10`–`:15`) are in
files this program deletes or rewrites; the criterion is then stated once, at `HtmlFeatureStatus`' layer function.
The list-counter memo's instruction to LC-3 ("where F-4 has already rewritten one of these passages, the rewrite is
F-4's record") resolves to: all four are F-4's.

*Landed rustdoc and comments the first record gives to LC-3* (its item (c)): the `StyleCompatPolicy` rustdoc
(`crates/core/elidex-plugin/src/spec_level.rs:203`–`:204`, `:206`–`:209`, `:218`–`:219`, `:224`–`:226`), the shell
comments (`crates/shell/elidex-shell/src/lib.rs:138`–`:145`, `:160`–`:161`) and the `hint_generator` doc
(`crates/css/elidex-style/src/lib.rs:333`–`:335`). F4-2 / F4-3 rewrite all of them (the functions they describe
change or go), so by that record's own rule they are F-4's edits and LC-3 finds them done.

*Design SSoT* (edited, not recorded — design docs are living): `docs/design/ja/07-plugin-system.md` §7.2
(`:28`–`:35`, the trait) and §7.6 (`:181`–`:185`: `HtmlSpecLevel` stays the per-tag layer; the per-feature status is
added beside it), in F4-1; `docs/architecture/core.md:5` and the `css.md` / `dom.md` descriptions of the UA sheets
and the compat crate, in the slice that changes each.

---

## §5. Slices

### §5.1 The set

| Slice | What lands | Decisions | Deletes | Gate |
|---|---|---|---|---|
| **F4-0** | The census (tests only): the computed result of every existing UA default, pinned (§5.2, §6.1) | D-12 | — | this memo's approval (it proceeds now, independent of `IBP-classify`: OQ-3 B, PM 1162) |
| **F4-1** | The seam's UA-default shape (`UaDefaults`, `UaRule`, `HtmlFeatureStatus` and its layer function — all (NEW)), added to the element registry `IBP-classify` connected, with the registry's global contribution and equivalence step; core handlers for every element `UA_CSS` names, with its rules as their units; the cascade and the pseudo path read UA-origin candidates from the registry, in every tree; the namespace key (Δ3, if the census allows) | D-1, D-2, D-3, D-5, D-8, D-9, D-10 (rules), D-15 | `UA_CSS`, `ua_stylesheet`; the plugin `CssRule`, `default_style` and its two values; the dead facets `create_element` / `ElementData`, `parse_behavior` / `ParseBehavior`, `accessibility_role` / `AccessibilityRole` and the plugin `Attributes` alias (OQ-1 (a)); the six sample handlers' sample bodies | F4-0; **`IBP-classify` landed** (OQ-3 ruled B, PM 1162; k7) |
| **F4-2** | The compat install: `elidex-dom-compat` declares compat handlers (`strike`, `big`, `center`, `tt`) and the install function (NEW); the shell's dispatcher passes a registry; compat units reach shadow trees (Δ1); `tt` moves (Δ2) | D-7, D-8 (compat), §4.2 | `LEGACY_UA_CSS`, `legacy_ua_stylesheet`; the `extra_ua_sheets` parameter | F4-1 |
| **F4-3** | Hint mappings: `HintMapping`, the element view, the hint sink (NEW); the five named mapping forms as shared functions; every arm of the generator as a mapping on its element (overlays for obsolete attributes of current elements, the `font` handler); the two current-status families that are compat-gated today, moved to **core** (OQ-2 ruled (i'), PM 1162; Δ4): `width` / `height` on `img`, `video`, `embed`, `object` and `iframe` as core mappings of their handlers (`canvas` excluded: open, pending the PM, §1.3), and the `dir` attribute as a core mapping of the global contribution; the cascade calls mappings through the lookup | D-4, D-5, D-10 (hints), D-14 | `get_presentational_hints`; the `hint_generator` parameter; both `no_hints` | F4-2 |

Each of F4-1 – F4-3 is a **node**: its plan decides, and its plan-review checks, whether it is one PR or a stacked
set (CLAUDE.md *Edge-dense work*). F4-1 is the largest; if it is divided, I14 applies at the nested granularity (the
core sheet is wholly in one form at every nested landing — so a nested PR that adds types and built-ins without the
cascade reading them must delete nothing and is followed directly by the one that switches the reader and deletes
`UA_CSS`). After F4-3 the program's own work is done; LC-3 follows (§9.2).

### §5.2 Why this order: the window table

**The census (F4-0).** Population, defined by the property under test — "every UA default elidex applies" — not by
a list of known cases:

- for every selector of every rule in the parsed core and legacy sheets, one element that satisfies its subject
  compound (tag, required attributes and states) — derived mechanically from the parsed sheets;
- for every arm of the hint generator (B8), the element with its key attribute at a valid value, at zero, at an
  unparsable value and absent; and the related-element case (`cellpadding` on the ancestor `table`). The generator
  is a `match`, so this half is listed by reading at F4-0 — its blind spot, stated — and becomes mechanical at
  F4-3, when mappings declare their keys;
- a negative population: an unknown HTML tag; and a foreign-namespace element whose local name is one a rule names
  (the Δ3 measurement);
- each of the above in the document tree and inside an author shadow tree;
- under `BrowserCompat` and `BrowserCore` through the shell's `re_render`, through `resolve_styles`, and through the
  print entry.

Recorded per cell: the `ComputedStyle` fields that any UA default's declarations write (the property set is derived
from the units, not listed). The artifact is a committed snapshot. **Ratchet**: the test fails when a rule selector
or a mapping key has no census element — so a program that adds a UA default between F4-0 and F4-3 adds its cell in
the same change, and from F4-1 on the population is derived from the registry. **Negative control**, shown in
F4-0's PR: deleting one rule of `UA_CSS` and one arm of the generator each fails the census.

**Windows.** W0 = `301eae83` with the census; W1 – W3 = after F4-1, F4-2, F4-3. "right" / "wrong" are against the
spec value; "carved" is the recorded carve (§0.1).

| # | Cell | W0 | W1 | W2 | W3 |
|---|---|---|---|---|---|
| c1 | a core rule's result (document tree; every mode; every entry) | right | right | right | right |
| c2 | a core rule's result inside an author shadow tree | right | right | right | right |
| c3 | `strike` / `big` / `center` rule, document tree, `BrowserCompat` | right | right | right | right |
| c4 | the same, `BrowserCore` / `App` and the `resolve_styles` entry | carved | carved | carved | carved |
| c5 | `strike` / `big` / `center` rule **inside a shadow tree**, `BrowserCompat` | wrong (B7) | wrong | **right (Δ1)** | right |
| c6 | `tt` monospace, `BrowserCompat`, document tree and shadow tree | right | right | right (k1) | right |
| c7 | `tt` monospace, `BrowserCore` / `App` and the `resolve_styles` entry | right | right | **carved (Δ2)** | carved |
| c8 | an obsolete-attribute hint (`table[bgcolor]`, `td[align]`, `img[border]`, `font[color]`, …), `BrowserCompat`, any tree | right | right | right | right |
| c9 | the same, `BrowserCore` / `App` and `resolve_styles` | carved | carved | carved | carved |
| c10 | `width` / `height` on `img` / `video` / `embed` / `object` / `iframe`, `BrowserCompat` | right | right | right | right |
| c11 | the same, `BrowserCore` / `App` and `resolve_styles` | wrong (list-counter memo's N-6) | wrong | wrong | **right (Δ4)** (OQ-2 ruled (i'); F4-3 derives the cells, §5.3) |
| c11c | `width` / `height` on `canvas`, any mode (today a dimension hint in `BrowserCompat`; HTML §15.4.3 maps them only to aspect-ratio) | open — pending the PM (R1 Ax4) | — | — | — (not decided by this memo; the census records today's value, §1.3) |
| c12 | the `dir` attribute's `direction`, `BrowserCompat` | right value (as a hint, not a UA rule) | same | same | same |
| c13 | the same, `BrowserCore` / `App` and `resolve_styles` | wrong (N-7) | wrong | wrong | **right value (Δ4)**, still as a hint, not a UA rule. The UA-rule position stays `#11-dir-attribute-ua-rule-in-core`'s |
| c14 | list numbering from `start` / `reversed` / `value` (the bake; every mode) | as the list-counter memo's tables have it | unchanged | unchanged | unchanged |
| c15 | a foreign-namespace element whose local name an HTML rule names | gets the HTML rule (B11) — wrong by HTML §15's `@namespace` | **Δ3**: no HTML rule, if the census shows no cell right at W0 turning wrong; else unchanged | as W1 | as W1 |
| c16 | two UA-origin rules setting one property on one element at one specificity (the order cells of §6.2) | winner by sheet order | same winner | same | same |
| c17 | an author rule of specificity 0 (`*`) against a hint; an inline style against a hint; a UA rule against a hint | author wins; inline wins; hint wins | same | same | same |

**The deltas.** Δ1 (c5) and Δ3 (c15) turn wrong cells right. Δ2 (c7) grows the recorded carve by `tt` in
non-production modes (§4.2; ruled inside PM 1152's carve, PM 1162). Δ4 (c11, c13) turns wrong cells right at W3
(OQ-2 ruled (i'), PM 1162). No cell that is right in a window is wrong in the next.

**Δ3's rule.** D-8's key includes the namespace at rung 1. Whether F4-1 applies the restriction is decided by the
census, not by preference: F4-0 records c15's cells. If none of them is right at W0 for a reason the restriction
removes (for instance a foreign element whose own language asks for the very declaration the HTML rule happens to
give it), F4-1 lands the restriction and the cells turn right. If some are, the restriction lands with whatever
supplies those elements' own defaults, the one lookup site carries the pointer to
`#11-html-element-type-tests-without-namespace` (L3's facet, list-counter memo rev 3.7 (`f619a19b`) §7 F-14) until
then, and LC-3's W-NS cell is pinned by LC-3 on that same site (§9.2). In both cases there is one site.

**Constraints** (each a cell that another order would turn wrong, or a code predecessor):

- **k1** — `tt` moves to compat in the slice in which compat units reach shadow trees (c6 would turn wrong in a
  shadow tree otherwise: #408's regression). Both are F4-2.
- **k2** — the legacy sheet is deleted in the slice that installs the compat handlers (c3).
- **k3** — the census precedes the first move (D-12).
- **k4** — the registry (F4-1) precedes the install onto it (F4-2), which precedes overlays carrying hints (F4-3):
  code predecessors.
- **k5** — the generator is deleted in the slice that lands the last mapping (c8; I14: a source is wholly in one
  form).
- **k6** — F4-3 precedes LC-3 (the list-counter program's gate, PM 1153); F4-1 alone does not unblock it, because
  LC-3's hints need mappings (F4-3) and its `dir[type]` overlay needs the install (F4-2). Through k7, LC-3 – LC-6
  therefore also wait for `IBP-classify`, and through it for E3 / E31 (§7.3, status §7.5).
- **k7** — `IBP-classify` precedes F4-1 (OQ-3 ruled B, PM 1162). This is a program order, not a cell: `IBP-classify`
  connects the seam (IBP `:1365`, `:1200`, kept), and F4-1 extends the registry it lands. F4-0 is not gated by k7.

### §5.3 Obligations per slice (requirements; mechanism is each plan's)

- **Every slice**: its plan re-greps B1 – B16 at its base; runs the census before and after; states its deltas
  against Δ1 – Δ4; carries the ECS-native and Layering check sections; names the other programs' UA defaults
  landed since `301eae83` (the ratchet makes them visible) and moves them with their source.
- **F4-0**: a new test module — `crates/shell/elidex-shell/src/tests.rs` is 1081 lines and is not edited (a slice
  that must edit it splits it first, as a standalone prerequisite, on its engine-mode seam at `:925`); the snapshot's
  format and location; the negative control; c15's measurement and the proposed outcome of Δ3's rule.
- **F4-1**: its base is `IBP-classify`'s landing (k7). It extends that registry with D-3, D-6, D-7, D-8 and D-15 as
  far as `IBP-classify`'s plan took them as input lines (§9.4). Where that plan shaped the registry otherwise, F4-1's
  plan states the reshape and its cells. It re-asks SQ-3 against the landed classification readers. The trait's
  shape: the three dead facets and the `Attributes` alias are deleted (OQ-1 (a)), after a re-grep at its base of each
  concern's home in §8 OQ-1's table, so that the table holds at the deletion; `handlers/html/` (NEW) as modules by §15 subsection;
  the equality proof for I1 (the parsed units, flattened to one selector per rule in D-9's order, against the
  parsed `UA_CSS` flattened the same way — as a test in the PR, deleted with `UA_CSS` in the same PR; the census is
  what stays); the migration of `ua.rs`'s tests (`:237`–`:435`) onto registry assertions; the lookup cost measured
  with the existing bench (`crates/css/elidex-style/benches/style_resolve.rs`) before and after, as a regression
  guard; design doc 07 §7.2 / §7.6. It adds the equivalence step with no member **only if** its plan can land it
  without dead code — otherwise the step lands with LC-3 (D-6), and F4-1's plan says which.
- **F4-2**: the install function's contract (idempotent; adds, never removes — I11; rejects an overlay for a tag
  with no core entry unless it is a compat handler); which registry each of B13's production calls passes;
  `crates/css/elidex-style/src/tests/shadow_compat.rs`'s extra-sheet tests rewritten against a test overlay; c5 – c7
  as tests; the shell comments and `StyleCompatPolicy` rustdoc of §4.3; what `elidex-navigation` uses of
  `elidex-dom-compat` (§9.7 SQ-4).
- **F4-3**: the element view's method set, derived from the mappings; each mapping's keys and status with its §16
  line; the five named forms as five functions and which mappings use each; I10 as a test (a mapping called with a
  view that panics on any undeclared attribute); the census ratchet switched to declared keys; `crates/dom/elidex-dom-compat/src/tests.rs`
  (790 lines) migrated. For OQ-2 (i') (PM 1162), the plan **derives the expected cells** of the two families moving
  to core: c11 / c13 in every mode and entry, and the exposures `IBP-layout`'s cell test would have derived. Its
  inputs are `IBP-layout`'s dimension-hint input (list-counter memo rev 3.7 (`f619a19b`) §1.9, §9 item (d)) and the
  input of `#11-dir-attribute-ua-rule-in-core` (that memo's §7 F-2; SQ-5 asks whether `dir=auto` needs a view method).
  Under IBP §0.6 item 7, a cell is evaluated under elidex's current cascade (IBP `:886`–`:887`), so the core-mode
  cascade change for `iframe[width]` and its siblings is stated as cells there, before code. `canvas` is not among
  them: its `width` / `height` row is open, pending the PM (§1.3, c11c), and so are the aspect-ratio mappings. The shared
  dimension-form functions are then reached from core mappings in `elidex-plugin` (B3: no elidex dependency), so
  where they live is this plan's to decide. It also takes the first record's item (d) amendments (E0 §3.1, §5 item
  5; `convert.rs:461`, `:467`; design docs `15` §15.3 and `29` §29.5; the crate doc's hint list,
  `crates/dom/elidex-dom-compat/src/lib.rs:16`–`:18`).

---

## §6. Test and cell plan (input to the slices)

### §6.1 The census

§5.2. It is the program's main instrument: a slice is correct when the census changes only by its named deltas.

### §6.2 Cells the census does not give

| Cell | Markup / setup | Expectation | Slice |
|---|---|---|---|
| T-ORD1 | an element matched by two core units setting one property at equal specificity (found by a search over the registry; if none exists, a test-only handler) | the later-declared unit wins, in every tree | F4-1 |
| T-ORD2 | a core unit and a compat overlay unit on one element, one property, equal specificity (test overlay) | the overlay's wins (core before compat) | F4-2 |
| T-ORD3 | the global contribution and an element's own unit, one property, equal specificity (test units) | the element's own wins | F4-1 |
| T-SPEC | a subject that matched two selectors of one spec list before the split (`input:not([type=checkbox]):not([type=radio]), textarea` is one such list; `button, input[type=submit], …` another) | each element takes the specificity of its own selector; the census shows no change | F4-1 |
| T-HINT1 | `<table bgcolor=red>` + `* { background-color: blue }` | blue (an author rule of specificity 0 beats a hint) | F4-3 |
| T-HINT2 | `<td align=center style="text-align:left">` | left | F4-3 |
| T-HINT3 | `<table bgcolor=red>` against a UA rule setting `background-color` on `table` (test unit) | red (author-level beats UA-origin) | F4-3 |
| T-SH1 | `<strike>` inside an author shadow tree, compat registry | `line-through` (Δ1) | F4-2 |
| T-SH2 | `<tt>` inside an author shadow tree, compat registry / core registry | monospace / the initial family (k1, Δ2) | F4-2 |
| T-SH3 | a hint on an element inside a shadow tree, and on a slotted element | applied, as at W0 | F4-3 |
| T-MODE1 | one DOM, `re_render` under `BrowserCompat` then `BrowserCore` then `BrowserCompat` | each result equals a fresh pipeline's in that mode (I6) | F4-2, F4-3 |
| T-ENTRY | every production call of B13, and `resolve_styles` | a core unit applies at each (I5) | F4-1 (rules), F4-3 (hints: the core dimension and `dir` mappings of OQ-2 (i')) |
| T-NS | `<svg>`-namespace element named `a` / `title` / `style`, MathML likewise | per Δ3's rule | F4-0 (measured), F4-1 or the slot |
| T-DEP | change an attribute that is no mapping's key and no unit selector's test | the element's UA-default candidates are unchanged (I10) | F4-3 |
| T-REJ | a unit whose subject compound is not its handler's element; an overlay for an unregistered tag | rejected when the registry is built / installed | F4-1, F4-2 |
| T-EQ | (LC-3's) `dir` against `ul` under each registry | equal UA-default candidates, overlays included (I7) | LC-3 |

### §6.3 Greps that close the program (also §10)

Each is a 0-hit claim and carries its control in the slice that makes it true:
`git grep -n -E 'UA_CSS|ua_stylesheet|LEGACY_UA_CSS|legacy_ua_stylesheet|get_presentational_hints|hint_generator|extra_ua_sheets|no_hints|default_style' -- crates`
→ 0 lines (control at `301eae83`: the same command → non-zero; each slice shows the count falling to the names it
still owns).

---

## §7. The order against `IBP-classify` (scope item 6) — ruled B (PM 1162); both orders kept as the record

### §7.1 What the two programs share

IBP's ratified text gives the seam's **connection** to `IBP-classify`: §4's row ("classification by kind of HTML
elements through the `HtmlElementHandler` plugin seam, which it connects", IBP `:1365`), §1's Home column for F4 and
F7 ("`elidex-plugin` (`HtmlElementHandler`, Home grounds)", `:1174`, `:1177`) and the Home-grounds paragraph
("IBP-classify connects it", `:1200`); the revision note at `:174`–`:176` records why (Plugin-first; "connect, not
bypass"). §1's Home and Owner columns and §4's sub-PR set, order and edges are in IBP's approval scope (`:3`–`:9`);
§4's obligations and the appendices are input. `IBP-classify` is gated by E3 (`IBP-sandbox`) and E31 (the
`#11-document-base-url` program's gate) (`:1396`, `:1422`). The E26 memo's edge c5 (`IBP-classify → CV-details`, "data
flow (the `HtmlElementHandler` seam, D7)") rests on the same connection.

"Connecting the seam" is, concretely: a registry of handlers that production code reads; the lookup key; where the
built-ins live; the trait's shape beyond its dead sample. D-1, D-3, D-7, D-8 and D-15 of this memo decide those for
UA defaults. `IBP-classify`'s facets (which elements are replaced by kind; the widget and button-layout classes;
the one `input@type` mapping) are further methods on the same trait, read through `EcsDom` queries.

### §7.2 Order A — F-4 first (F4-1 connects the seam) — not taken (PM 1162); kept as the record

- **Keeps** in IBP's ratified text: every Home and Owner of §1 (F4 and F7 stay `IBP-classify`'s, on
  `HtmlElementHandler`, in `elidex-plugin`; the queries stay in `elidex-ecs`); the sub-PR set; every edge E1 – E31;
  `IBP-classify`'s gate. Keeps PM 1153's intent that F-4 "runs first", with no wait on E3 / E31: LC-3 – LC-6 are
  blocked by F-4 alone.
- **Overturns** in IBP's ratified text: the clause "which it connects" in §4's `IBP-classify` row (`:1365`), and
  the sentence "IBP-classify connects it" of §1's Home grounds (`:1200`) with the revision note that states it
  (`:174`–`:176`). `IBP-classify` then *extends* a connected seam: it adds its facets to the handlers and its
  `EcsDom` queries read the registry F4-1 built. That is an amendment of a ratified decision of #526, recorded in
  IBP's idiom (recorded, not edited) by whoever the PM names.
- **Overturns** in the E26 memo: c5's ground. The edge stays an order fact (it is "implied by the parent's E4 → E5
  → E20 with D9", not a parent-edge addition), but the data flow it names — the seam — is supplied by F4-1; the
  E26 record is a line, not a re-plan.
- **Changes for IBP's input text** (not ratified; each owning plan re-derives): F15's Home ("UA rules in the core /
  compat sheets"; `elidex-style`, `elidex-dom-compat`, `elidex-css`, `:1186`) — F15's Home column **is** ratified,
  and it changes to the handlers' units under both orders, earlier under A; `IBP-ua-display`'s seed "compat-sheet
  placement for shadow trees decided with the `tt` precedent" (`:1586`–`:1587`) has nothing left to decide (D-8); its
  `walk.rs` hunk (`:1607`'s table row, "only if IBP-ua-display's placement decision adds the compat sheet there")
  disappears.
- **Costs / risks**: F4-1's registry is designed without `IBP-classify`'s plan in hand. The named risk is the
  lookup's reach: `IBP-classify`'s queries live in `elidex-ecs` and take no registry argument, so they need the core
  registry reachable from there (its built-ins are declared in `elidex-plugin`, which `elidex-ecs` depends on —
  B3; how it is reached is F4-1's mechanism), and they
  must not depend on the compat install (a classification by kind that changed with the mode would be a new
  decision; IBP has none). F4-1's plan takes IBP §1 (F4, F7) and Appendix B as input lines and shows the registry
  admits them; `IBP-classify`'s plan re-checks.

### §7.3 Order B — `IBP-classify` first — **Ruled (PM 1162)**

- **Keeps**: IBP's ratified text verbatim, including "which it connects"; E26's c5 as written.
- **Overturns**: nothing in IBP. It **strains PM 1153** ("F-4 runs first, as its own program"): F-4's first
  code slice then waits for `IBP-classify`, which waits for E3 and E31, and LC-3 – LC-6 wait for all of it —
  LC-3's only gate today is F-4 (list-counter memo rev 3.7 (`f619a19b`) §5.1; its §5.2 notes that any dependency on
  `IBP-classify` "reaches LC-3 through F-4's sequencing").
- **Changes**: `IBP-classify`'s plan fixes the registry's shape — key, built-ins' home, static / dynamic split —
  for classification alone. This memo's D-3 (global contribution), D-6 (equivalence step), D-7 (install and
  overlays), D-8 (namespace key, no tree input) and D-15 then become **input lines to `IBP-classify`'s plan**, or
  F4-1 reshapes a landed registry (a second change to a seam one PR after it was connected).
- **Costs / risks**: `IBP-ua-display` follows `IBP-classify` (E7) and writes UA rules (F15). If it lands before
  F4-1, it writes them into the sheets and F4-1 moves more; if F4-1 can be ordered between the two, F15's rules are
  written once, in this form. Under B the old forms stay the place every program adds UA defaults for the longest.
- **Recorded under B (PM 1162).** (1) The registry decisions D-3, D-6, D-7, D-8 and D-15 are routed as **input lines
  to `IBP-classify`'s plan** (§9.4). Where that plan declines one, F4-1's plan states the reshape and its cells
  (§5.3). (2) **F15's Home** (IBP `:1186`, a ratified Home column: "UA rules in the core / compat sheets";
  `elidex-style`, `elidex-dom-compat`, `elidex-css`) changes, at F4-1's landing, to units of the
  `HtmlElementHandler` handlers: core handlers in `elidex-plugin`, compat handlers and overlays in
  `elidex-dom-compat`, and the global contribution for rules with no element subject. Rules `IBP-ua-display` lands
  before F4-1 are written in the sheets and moved by F4-1, and the census ratchet (§5.2) makes them visible. Rules it
  lands after F4-1 are written as units. This is recorded in IBP's idiom by the PM's decision. IBP is not edited by
  this program. (3) IBP `:1365`, `:1200`, `:174`–`:176` and E26's c5 are kept verbatim. (4) LC-3 – LC-6 wait for
  `IBP-classify` through F4-1 (k6, k7), which is the PM 1153 strain named above, accepted by the ruling.
- **Re-evaluation condition (PM 1162).** If `IBP-classify` (gated on E3 / E31) has **no landing estimate by
  2026-12-16**, the PM reopens OQ-3. §7.5 gives the status at rev 1.1.

### §7.4 Common to both

- No order makes `IBP-css-machinery` a prerequisite of F-4: the units F-4 moves use only the selector forms that
  parse at `301eae83` (B6). Units that need the attribute `i` flag or `:is()` are written by their own programs.
- CV-details lands `details`' UA shadow sheet in this form if it lands after F4-1, and in a sheet file of its own
  choosing if before; then F4-1 moves it (D-11) and re-derives E26's §11 D7 check. Either way one lander, one form
  at the end.
- F4-1 (second, under B) adds its facets to `IBP-classify`'s trait and registry; neither adds a second registry
  (I12).

**The memo did not choose; the PM ruled B (PM 1162).** §8 OQ-3 keeps the question as the record.

### §7.5 E3 / E31 status (reported for PM 1162's re-evaluation, as of 2026-11-27)

| Edge | What it is (IBP) | State | Landing estimate |
|---|---|---|---|
| E3 | `IBP-sandbox → IBP-classify`, data flow F10 (IBP `:1396`) | `IBP-sandbox`'s node plan was approved by #532 (`6270e219`, 2026-10-02) with ten nested nodes, N1 – N9 with N2 split into N2a / N2b (`docs/plans/2026-09-ibp-sandbox.md:536`–`:545`). **Two have landed**: N2a `IBP-sandbox-flagset` (#544 `fd6955e8`, 2026-10-25) and N1 `IBP-sandbox-handler-gates` (#580 `27b50dfe`, 2026-11-01). N2b, N3 – N9 have not landed, and none of them has a per-PR plan-memo on origin/main (`git ls-tree --name-only origin/main docs/plans/` lists only the `ibp-sandbox`, `-input`, `-flagset` and `-handler-gates` memos; `git log origin/main -i --grep=sandbox` shows no later node) | **none** — no record in the ledger, the PORTFOLIO or the plan gives one |
| E31 | the `#11-document-base-url` program's **gate** → `IBP-classify`, data flow (the API base URL through one canonical path; USER DECIDED 2026-09-30, option (2′); IBP `:1422`) | The slot was opened 2026-09-30 (#526 `f1cf5d67`). The program has **no umbrella plan-memo** on origin/main (the same `ls-tree` shows none, with a control hit for the pattern: `2026-11-focus-fixup-change-on-blur-baseline.md`). Its ledger entry (`project_open-defer-slots.md:660`) carries Re-eval-date 2027-01-31 (PM 618) | **none**. The slot's own re-eval date falls after OQ-3's 2026-12-16 |

So neither edge has a landing estimate. Unless one is produced before 2026-12-16, PM 1162's condition is met on that
date, and the PM reopens OQ-3.

---

## §8. Open questions for the PM — all ruled (PM 1162); rev 1's options kept as the record

- **OQ-1 — the trait's other dead facets.** `create_element` / `ElementData`, `parse_behavior` / `ParseBehavior`,
  `accessibility_role` / `AccessibilityRole` and the plugin's `Attributes` alias have no reader (B15). F4-1 connects
  the registry, so from then on they are the dead half of a live trait.
  (a) *F4-1 deletes them*, and design doc 07 §7.2 is edited to the trait that exists; the parser or the
  accessibility tree re-adds a facet when it moves onto the seam.
  (b) *They stay declared*, each with a slot naming who connects it.
  (c) *F-4 grows to connect them*: the parser's void / raw-text knowledge and the accessibility role table move
  onto the handlers in this program.
  Lens. *設計優先* ("dead code は接続するか削除"): (a) or (c); rejects (b). *Plugin-first*: (c) — tag-specific
  behaviour held in hard-coded tables belongs on the trait; accepts (b) as the declared extension points of design
  doc 07 §7.2; against (a), which removes them. *Ideal over pragmatic*: (c). *One issue, one way*: (c) at the end
  state; indifferent between (a) and (b) meanwhile. *Edge-dense work* and the mandate (PM 1153 names "UA rules and
  hints"): not (c) inside this program without an approved growth — (c) adds the parser and the accessibility tree
  as axes. *ECS-native first*, *Supported-surface testing*: indifferent. **The principles split between (a) and
  (c)**; (b) is selected by none alone. Blocks F4-1's trait shape only. Fact still needed for (c): §9.7 SQ-2.
  **Ruled (PM 1162): (a), delete in F4-1.** The PM's lens: 設計優先 rejects (b); 後方互換性は維持しない picks (a);
  Edge-dense rejects (c), which would widen F-4 by three unrelated subsystems; Plugin-first picks the connection, by
  the concern's own program (c'), not by F-4; One issue, one way picks (a) where a live mechanism already exists;
  Ideal over pragmatic picks (c') over (c). Before deleting, each concern's home today (at `301eae83`; F4-1's plan
  re-greps at its base), classified as a canonical mechanism elsewhere or as an ad hoc registry / hard-coded branch,
  which would be a Plugin-first defect independent of F-4. This answers SQ-2 (§9.7):

  | Facet | Concern | Where it lives today | Class | Slot |
  |---|---|---|---|---|
  | `create_element` / `ElementData` (the plugin `Attributes` alias is its parameter type) | creating an element and its intrinsic data | The spawn: `EcsDom::create_element_with_owner` (`crates/core/elidex-ecs/src/dom/mod.rs:411`) and `create_element_ns` (`:434`), tag-agnostic. The creation-time derivation of intrinsic components: `derive_created_element_components` (`crates/dom/elidex-custom-elements/src/created_element.rs:56`), the one projection both creation paths call (the parser, `crates/dom/elidex-html-parser/src/element_init.rs:109`; `createElement`, `crates/dom/elidex-dom-api/src/document.rs:219`). Its per-kind part is a hard-coded tag test: `iframe_data: (local_name == "iframe").then(…)` (`created_element.rs:71`) | The algorithm is canonical: one derivation, both paths, namespace-gated (`:64`). The **per-element-kind dispatch is a hard-coded branch, a Plugin-first defect** (narrow: one tag today) | §9.8 PF-1 |
  | `parse_behavior` / `ParseBehavior` (`Normal`, `Void`, `RawText`, `EscapableRawText`) | how a tag parses | The strict tier's tree builder dispatches on the tag name in each insertion mode, as HTML §13.2.6.4.7 *The "in body" insertion mode* does (for example the void arm `"area" \| "br" \| "embed" \| "img" \| "keygen" \| "wbr"`, `crates/dom/elidex-html-parser-strict/src/tree_builder/modes/in_body.rs:166`). The generic raw-text / RCDATA algorithms are at `tree_builder/text_only.rs:34`, `:43`, and the fragment case's tokenizer states (HTML §13.4 *Parsing HTML fragments*) at `tree_builder/mod.rs:285`–`:289`, HTML-namespace-gated (`:280`). The tolerant tier is html5ever (`crates/dom/elidex-html-parser/Cargo.toml`). The serializer's lists (HTML §13.3 *Serializing HTML fragments*) are `VOID_ELEMENTS` (`crates/dom/elidex-dom-api/src/element/markup.rs:263`) and `RAW_TEXT_ELEMENTS` (`:22`) | **Canonical mechanism elsewhere.** Tag-keyed parse behaviour is the parsing algorithm's own closed dispatch. HTML defines it per insertion mode and per token, not per element kind: `noscript` depends on the scripting flag, `textarea` drops a leading newline, `plaintext` never exits. An element the parser does not name is "any other start tag" whatever a plugin declares. One `ParseBehavior` value per handler cannot express the algorithm and may not change it. Not a Plugin-first defect | none. Incidental spec defects, not Plugin-first, are routed as §9.8 PF-3 |
  | `accessibility_role` / `AccessibilityRole` (seven roles) | an element's default role (HTML-AAM) | `tag_to_role` (`crates/dom/elidex-a11y/src/roles.rs:13`), a `match` on the tag string: 26 arms, 25 tag arms plus the default (`sed -n 14,42p` of the file, `grep -c '=>'` → 26). `determine_role` (`crates/dom/elidex-a11y/src/tree.rs:150`) has further tag tests: `img` / `alt` (`:163`), `a` without `href` (`:175`), and the context-dependent `header` / `footer` / `section` / `form` arms (`:181`–`:211`) | **Ad hoc hard-coded branch: a Plugin-first defect.** A per-element-kind fact held in a tag `match`, off the seam | §9.8 PF-2 |
- **OQ-2 — existing mappings whose status is current but which are compat-gated today.** Two families (§1.3's last
  two rows): `width` / `height` on the six embedded-content elements, and the `dir` attribute. D-5 says their layer
  is core.
  (i) *Classify and apply at the move*: F4-3 installs them in the core registry. Δ4: c11 and c13 turn right in
  `BrowserCore` / `App` and at `resolve_styles`. For `dir` that corrects the value in core modes while it is still
  a hint rather than a UA rule (the position is `#11-dir-attribute-ua-rule-in-core`'s). It also brings forward the
  first record's item (d): E0 §3.1 (`:147`–`:153`), the parser test comments
  (`crates/dom/elidex-html-parser/src/convert.rs:461`, `:467`), design docs `15` §15.3 and `29` §29.5 become F4-3's
  to amend, not `IBP-layout`'s.
  (ii) *Move as they are*: F4-3 installs them with the compat contribution, each carrying its receiver
  (`IBP-layout` for the dimension family — list-counter memo rev 3.7 (`f619a19b`) §1.9, §9 item (d) and its
  `IBP-layout` input line; `#11-dir-attribute-ua-rule-in-core` for `dir`). Until those land, D-5's function has a
  two-member exception list.
  Lens. *Rung 1 (DR-4)*: neither turns a right cell wrong; (i) removes two nonconformances sooner. *Whole-engine
  core / compat consistency*: (i). *One issue, one way*: (i) — under (ii) "is this mapping where its status says?"
  is asked per mapping until the receivers land. *Ideal over pragmatic*: (i). *Edge-dense work*: (ii) — IBP §0.6
  item 7's cell test evaluates markup "under elidex's **current** cascade" (IBP `:886`–`:887`), so changing the
  core-mode cascade for `iframe[width]` changes the exposures IBP's sub-PRs derive, in a program whose `IBP-layout`
  plan has not derived those cells; and D-12 of this memo keeps the move outcome-preserving beyond Δ1 – Δ3 only
  under (ii). *Supported-surface testing*: (i) owes core-mode cells for the dimension family now; (ii) owes none.
  *ECS-native first*, *Plugin-first*: indifferent. **The design principles select (i); the slicing discipline and
  the other program's unreviewed cells select (ii).** Blocks F4-3 only.
  **Ruled (PM 1162): (i'), core on migration, with F4-3's per-PR plan deriving the cells `IBP-layout` would have
  derived.** The PM's lens: the user's rule (PM 1152) and whole-engine consistency pick (i); One issue, one way picks
  (i), because (ii) is an exception list; Supported-surface testing / Edge-dense accept (i) only with derived cells,
  which gives (i'). F4-3 moves the families to core (§5.1, Δ4). Its plan derives their expected cells from
  `IBP-layout`'s dimension-hint input and the input of `#11-dir-attribute-ua-rule-in-core` (§5.3). Those two records
  now point to F4-3 for this part (§9.5, §9.9). **Scope correction (R1 Ax4, verified with `webref body html
  attributes-for-embedded-content-and-images`, HTML §15.4.3).** The dimension family is five elements, not six.
  The spec maps `width` / `height` to the dimension properties on `embed`, `iframe`, `object`, `video`, `img` (via
  its dimension attribute source) and `input[type=image]`, and "The width and height attributes map to the
  aspect-ratio property on canvas elements". `canvas`'s present dimension hint (`presentational.rs:111`–`:114`) is
  therefore **open, pending the PM**, and is not recorded as a core unit (§1.3, c11c). The aspect-ratio mappings for
  `canvas`, `img` and `video` are not decided here (open from R1).
- **OQ-3 — the order against `IBP-classify`** (§7). Not a split of principles this memo can settle: both orders
  are written with what each keeps and overturns in IBP's ratified text, and the PM sequences (PM 1153). Blocks
  F4-1's start (F4-0 is independent of it).
  **Ruled (PM 1162): B, `IBP-classify` first.** The PM's lens: Ideal over pragmatic accepts B (waiting is no
  constraint); the ratified-surface rule counts against A, which would reopen IBP's ratified text; Edge-dense rejects
  A; One issue, one way is neutral. F4-0 proceeds now. F4-1 starts after `IBP-classify` lands (k7). F15's Home change
  is recorded under B (§7.3). Re-evaluation: if `IBP-classify` has no landing estimate by 2026-12-16, the PM reopens
  OQ-3 (E3 / E31 status: §7.5).

---

## §9. Routing and records (applied by the PM / pmo; nothing here is applied by this PR)

### §9.1 The seven input lines (list-counter memo rev 3.7 (`f619a19b`) §9, the F-4 entry)

| # | Input line | Answered by |
|---|---|---|
| 1 | The list hints are classified by B — `ol[start]`, `ol[reversed]`, `li[value]`, `ol[type]` core; `li[type]`, `ul[type]`, `dir[type]` compat — which a per-tag `HtmlSpecLevel` cannot express | D-5: status per unit (§1.3's rows); core mappings on `ol` / `li`, overlays on `li` / `ul`; `dir[type]` through D-6 |
| 2 | Every cascade entry gets the core hints, whatever hint argument it passes | D-10: no entry has a hint argument, and every registry contains the core registry (I5; T-ENTRY) |
| 3 | Every cell of that memo's §6 that is right in the window F-4 lands in stays right across it | D-12 and §5.2: F-4 moves `ol` / `ul` / `li`'s existing rules with a census on both sides and touches neither the bake nor the counter step (c14); each slice runs the suites that hold the landed LC cells (§5.3) |
| 4 | The UA rules of §15.3.7 are core in every mode; `dir`'s rules are in `ul`'s layer by §16.3.3 — #408's second exception, which a per-tag status classification cannot express | D-5 (the rules are units of current elements → core) and D-6 (`dir` resolves to `ul`'s entry; no exception is needed, §4.2) |
| 5 | D-6's invariant: the rule's text, layer and modes do not change with the form | D-2, D-9: the rule is the same CSS text, UA origin, on `ol`, `ul` and `menu`'s handlers (three units, one per subject), core; `dir` by D-6 |
| 6 | A ruling, not a design input: §16.1's obsolete-but-conforming features → compat (PM 1158) | D-5's layer function maps both obsolete classes to `Legacy`; §1.3's `img[border]` row |
| 7 | The order against `IBP-classify` is for F-4's umbrella and the PM | §7 (both orders), OQ-3 — routed to the PM, by instruction not chosen. **Ruled B (PM 1162)**: `IBP-classify` first (§7.3, k7) |

### §9.2 What LC-3, LC-5 and LC-2k get from this form (their slices are not redesigned here)

- **LC-3**: (a) `counter-reset: list-item` as one rule unit on each of `ol`, `ul`, `menu`'s handlers; (b) `dir` by
  declaring the equivalence `dir → ul` — LC-3 is its first user (D-6); (c) the `start` / `reversed` hint as one
  mapping on `ol` with **two** keys (the declaration depends on both attributes), and `value` as a mapping on `li`,
  both *current*; (d) the namespace restriction from the lookup (D-8) — LC-3 pins W-NS, on F4-1's site; (e) the one
  HTML integer parser: core mappings live in `elidex-plugin`, which has no elidex dependency (B3), so that memo's
  SQ-1 ("which crate below both") resolves to `elidex-plugin` or a crate it could depend on — LC-3's plan decides
  with its callers; (f) the deletion of the bake is unaffected by the form.
- **LC-5**: `ol[type]` as a core mapping on `ol`; `li[type]` / `ul[type]` as overlays in `elidex-dom-compat`;
  `dir[type]` needs nothing (I7). The shared keyword table (`OL_TYPE_VALUES`) has the same crate question as (e).
  The rule units go on their subjects' handlers.
- **LC-2k**'s search for `list-item` over "every form the UA rules take at its base": in this form it is `git grep
  -n 'list-item' -- crates/core/elidex-plugin/src/handlers crates/dom/elidex-dom-compat/src`, with the control hit
  `li`'s `display: list-item` unit, which this form holds from F4-1 on.
- **A consequence for LC's re-derivation, accepted (PM 1162; §9.6 (2))**: under D-6, `dir` receives every unit `ul`
  has at the moment the equivalence is declared, `display`, margins and padding included. It does not get
  `counter-reset` in LC-3 and the rest in LC-5. §9.6 (2) names the cells.

### §9.3 E0, A0 and #408

§4.3's record is the program's. Pointers owed by the PM / pmo (not applied here): the slot row of
`#11-ua-defaults-in-html-element-handlers` names this memo; E0's landing line in the landings ledger names §4.3 and
PM 1153 beside the first record's pointer.

### §9.4 IBP and the E26 program

- IBP, under Order B (ruled, PM 1162): `:1365`, `:1200` and `:174`–`:176` are **kept**. Order A's amendment of them
  (§7.2) is not taken. F15's Home (`:1186`) changes to the handlers' units at F4-1's landing (§7.3), and
  `IBP-ua-display`'s shadow-tree placement seed lapses (D-8). Both are recorded in IBP's idiom by the PM's decision.
  IBP is not edited by this program.
- `IBP-classify` input lines (OQ-3 B; §7.3): D-3, D-6, D-7, D-8 and D-15 as the registry's UA-default
  requirements, which the registry it connects must admit. Also §7.2's named risk, now `IBP-classify`'s to
  design: its kind classifications must not depend on the compat install (SQ-3).
- `IBP-layout` input line (OQ-2 ruled (i'), PM 1162): the dimension hints of `img`, `video`, `embed`, `object` and
  `iframe` move to core in **F4-3**, which derives their cells (§5.3). For this part, the P-1b repair the
  list-counter memo's §1.9 and §9 item (d) gave to `IBP-layout` is F4-3's. If F4-3 has landed when `IBP-layout`
  starts, those hints are core in its base cascade. If not, F4-3's plan derives its cells against `IBP-layout`'s
  state at F4-3's base. `canvas` is not in this line (§8 OQ-2, open).
- `IBP-ua-display` input lines: its rules are written as units on their subjects' handlers (D-2), global-attribute
  rules (`[hidden]`) in the global contribution (D-3) with T-ORD3's tie-break; the other four §16.3.3 equivalences
  are declarations of D-6's step (its F-12 input).
- E26 / CV-details input lines: the UA shadow sheet is declared by `details`' handler (D-11); c5 stands as written
  (Order B, ruled); the §11 D7 check re-derived on this form (§1.6); the named risk of §1.5 item 3.
- F-17 `#11-disclosure-counter-styles`: its two homes (§1.6). No change to its text.

### §9.5 Slots this program touches without closing

- `#11-dir-attribute-ua-rule-in-core` (F-2 of the list-counter memo; **registered 2026-11-26, PM 1148**, owner
  Layout, Re-eval-date 2026-12-31; ledger `project_open-defer-slots.md:1963`. Rev 1 said "not yet registered",
  which was stale): the `dir` mapping moves to **core** in F4-3, still as a hint (OQ-2 ruled (i'), PM 1162). For
  that part the slot points to F4-3 (§9.9). The UA-rule position stays the slot's, written as a
  global-contribution rule. F4-3's change to `push_dir_attr` is also the slot's own trigger ("the next change to
  `push_dir_attr`").
- `#11-html-element-type-tests-without-namespace` (L3): Δ3's receiver if the census forbids the restriction in
  F4-1.
- `#11-ua-sheet-flow-relative-box-properties` (F-9; registered 2026-11-26, PM 1148, ledger `:1965`),
  `#11-form-control-ua-rendering-fidelity`,
  `#11-ua-sheet-html-rendering-display-fidelity`: defects of the rule *text* (physical for flow-relative properties,
  form-control fidelity, missing rules). F-4 moves text verbatim; each slot's repair is then an edit of a unit.
- `#11-css-wide-revert-keyword` (the hint-origin facet, F-3): unchanged (§1.4).
- The three legacy-colour slots cited in `presentational.rs`: the parser moves with its pointers.

### §9.6 For the PM — consequences that cross a ratified record or another program (no principle splits)

1. **`tt` (§4.2, Δ2).** The criterion is PM 1152's; the recorded carve's extent grows by `tt` in `BrowserCore` /
   `App`. The first record (list-counter memo §9) words carve (2) as "the rules of §16.2-obsolete elements (#408's
   compat sheet)"; `tt` was not in that sheet. The PM confirms the growth falls under PM 1152, or routes it.
   **Ruled (PM 1162)**: inside PM 1152's carve (`tt` is obsolete under HTML §16.2), on the condition that #408's
   reason is not rung 1. #408 gives three reasons (PN-4, verbatim with sources). §4.2's table gives each its rung:
   R-a and R-b are pragmatic. R-c serves a rung-1 requirement (reach), which F-4 keeps (D-8, k1, T-SH2), but as a
   reason for **core placement** it is a workaround and so pragmatic. None is a rung-1 reason for the exception, so
   the overturn of #408's exception is recorded (§4.2).
2. **`dir` under D-6 (§9.2).** Declaring the equivalence gives `dir` all of `ul`'s units at once. That moves units
   between slices of two other plans: the list-counter program's LC-5 (`dir`'s non-counter units) and
   `IBP-ua-display` (`dir`'s `display`, its F-12 input). Every cell involved turns right earlier, none wrong; the
   ownership lines of those two memos change. **Accepted (PM 1162).** The cells, from the units' side and from the
   cells' side:

   | Unit (list-counter memo rev 3.7 (`f619a19b`) §4.3; identical at `703737ef`) | `dir`'s part was | Now | `dir`'s value today → at LC-3 |
   |---|---|---|---|
   | U1 `dir, …, ul { display: block }` | `IBP-ua-display`, via that memo's §7 F-12. IBP Appendix G seeds `dir` in the compat `dir, listing, plaintext, xmp { display: block }` rule (IBP `:1954`–`:1956`) | **LC-3** (the equivalence carries `ul`'s core `display: block`, `ua.rs:16`) | `inline` → `block`, in every mode |
   | U3 `dir, dl, menu, ol, ul { margin-block: 1em }` | LC-5 | **LC-3**, as `ul` holds it at LC-3's base (physical `margin-top` / `-bottom`, `ua.rs:53`–`:57`; F-9 is the flow-relative repair) | 0 → 1em |
   | U6 `dir, menu, ol, ul { padding-inline-start: 40px }` | LC-5 | **LC-3**, as `ul` holds it (physical `padding-left`) | 0 → 40px |
   | U7 `counter-reset: list-item` | LC-3 | LC-3 (unchanged) | — |
   | U4, U9 – U11, and `dir[type]` (U12, through `ul[type]`'s overlay) | LC-5 | LC-5, unchanged: `ul` gets them at LC-5 and `dir` follows in the same change, so LC-5 writes nothing for `dir` | — |

   *From the cells' side.* (a) The list-counter memo's §6: **no cell there measures `dir`'s `display`, margins or
   padding** (R3 is `menu`; R1, P18 and R4 are `ul`), so no §6 cell changes its first-green slice. W-H5 (`dir`'s
   counter, b = 1) keeps its value and LC-3. Only the parenthetical in its §0.2 row ("`dir` computes `display:
   inline`") stops describing the state after LC-3. The moved units have no cell, so LC-3's plan owes one,
   proposed here as **W-DIR**: `<div><ul><li>a</ul><dir><li>b</dir></div>`, where `dir`'s computed `display`,
   margins and padding equal `ul`'s in every mode. Its first green is LC-3 (it would have been LC-5 or
   `IBP-ua-display`). (b) IBP: `dir` leaves Appendix G's population for the class "Spec `block` / `inline-block`,
   element computes `inline`" (`:1954`–`:1956`), whose witnesses are right today and wrong at PR-1d. If LC-3 lands
   before PR-1d, `dir`'s exposure never fires. If after, `IBP-ua-display` repairs it as seeded and LC-3 replaces
   that rule with the equivalence (the census ratchet shows the move, §5.2). **None turns wrong.** Each of U1, U3 and
   U6 goes from a non-spec value to `ul`'s, which HTML §16.3.3 requires. W-H5's value is unchanged. The class's
   witness, an empty element with `line-height` that adds nothing to its neighbour's line, is right as a block too
   (IBP `:1957`–`:1959`).
3. **The record of §4.3** is owed with F4-2's and F4-3's landings, not with this memo's.

### §9.7 Scout questions (facts the slices' plans need; not blocking this memo)

- **SQ-1**: which SVG / MathML elements does elidex create whose local name an HTML rule names, and what does each
  compute today? (c15; F4-0 measures.)
- **SQ-2** — *answered in rev 1.1 by §8 OQ-1's table (PM 1162 replaces it there)*: where do the parser's void /
  raw-text element tables and the accessibility role table live, and how many tag-keyed branches does each have?
- **SQ-3**: does `IBP-classify`'s Appendix B site list include any reader that would need the *compat* registry?
  (§7.2's named risk. Under B it is an input line to `IBP-classify`'s plan, §9.4, and F4-1 re-asks it at its base.)
- **SQ-4**: what does `elidex-navigation` use from `elidex-dom-compat` (`crates/shell/elidex-navigation/Cargo.toml`
  lists it)? (F4-2.)
- **SQ-5**: is there a `:dir()` pseudo-class or a directionality query in `elidex-ecs` that a global UA rule for
  `dir` could use? (F4-3, for the core `dir` mapping under OQ-2 (i'), including `dir=auto`'s descendant-text read
  and the view method it needs; the F-2 slot.)

### §9.8 Findings for the PM — Plugin-first defects in the homes of the deleted facets (PM 1162, OQ-1)

Proposed slot texts, for the PM to register (not applied by this PR). Each is a defect independent of F-4. F4-1
deletes the facets anyway: the concern's own program connects it to the seam (PM 1162's (c')).

- **PF-1** — proposed `#11-created-element-components-on-handler`. *Defect*: which intrinsic components an
  element kind gets at creation (DOM *create an element*; for elidex, `IframeData` for HTML `iframe`, HTML §4.8.5)
  is decided by a hard-coded tag test inside the canonical derivation. A Plugin-first defect: an HTML-tag behaviour
  in a hard-coded branch, not on `HtmlElementHandler`. *Where*: `derive_created_element_components`
  (`crates/dom/elidex-custom-elements/src/created_element.rs:56`, the branch at `:71`), called by the parser
  (`crates/dom/elidex-html-parser/src/element_init.rs:109`) and `createElement`
  (`crates/dom/elidex-dom-api/src/document.rs:219`). The derivation itself stays one site (One issue, one way).
  Only its per-kind dispatch moves to the seam. *Owner*: proposed **L3 (DOM/form)**, which holds `elidex-dom-api`
  and the creation paths (lane 3's definition in the PORTFOLIO). The PM confirms. *Trigger*: a second element kind
  with a creation-time component, or `IBP-classify` connecting the registry (then the facet has a reader to sit
  beside). *Re-eval-date* proposed: 2026-12-31.
- **PF-2** — proposed `#11-a11y-default-role-on-handler`. *Defect*: an HTML element's default role (HTML-AAM) is a
  hard-coded `match` on the tag string, with further tag tests in the tree builder. These are per-element-kind
  facts off the seam, a Plugin-first defect. It is also tag-string-only: the lookup takes `tag: &str`, so the
  role tree's namespace handling is the slot's to check. *Where*: `tag_to_role`
  (`crates/dom/elidex-a11y/src/roles.rs:13`) and `determine_role` (`crates/dom/elidex-a11y/src/tree.rs:150`;
  tag tests at `:163`, `:175`, `:181`–`:211`). The deleted `AccessibilityRole` (seven roles) was not a candidate
  home: AccessKit's `Role` is what the tree emits. *Owner*: **left to the PM**. No lane in the docs or memory owns
  `elidex-a11y` (`docs/architecture/dom.md` lists the crate under the DOM notes; the memory ledger names no a11y
  owner). *Trigger*: the first role change (an HTML-AAM row added or corrected), or
  `IBP-classify` connecting the registry. *Re-eval-date* proposed: 2026-12-31.
- **PF-3** — no new slot (the parser concern is canonical, §8 OQ-1). Reading the serializer's lists for the table
  showed spec defects against HTML §13.3, which are **already slotted**: `#11-html-fragment-serializer-conformance`
  (owner L3; ledger `project_open-defer-slots.md:1294`; its items (a) and (d)). `VOID_ELEMENTS`
  (`markup.rs:263`) lacks `basefont`, `bgsound`, `frame` and `keygen`, which §13.3 lists beside the void elements
  in "serializes as void". `RAW_TEXT_ELEMENTS` (`:22`) lacks `plaintext` and treats `noscript` as raw whatever the
  scripting flag (`webref body html serialising-html-fragments`). The defect was confirmed at `301eae83`. No
  action for F-4.

### §9.9 Records re-pointed to F4-3 (PM 1162, OQ-2 (i'))

For the part F4-3 now takes, these records point to F4-3. Each record's other parts are unchanged.

- The list-counter memo rev 3.7 (`f619a19b`) §1.9 ("moving them is `IBP-layout`'s repair, under the ratified
  P-1b"), its §9 item (d) ("amended when `IBP-layout` applies P-1b to the width / height hints") and its
  `IBP-layout` input line: for `img`, `video`, `embed`, `object` and `iframe`, the repair and the item (d)
  amendments are **F4-3's**. `canvas` stays open, pending the PM (§8 OQ-2).
- `#11-dir-attribute-ua-rule-in-core` (registered, PM 1148): moving the `dir` mapping to core is **F4-3's**. The
  slot keeps the UA-rule position (§15.3.5's `[dir]` rules as a global-contribution rule) and the `:dir()` /
  `dir=auto` question (SQ-5).

---

## §10. Definition of done (the program)

- The 0-hit grep of §6.3 holds, with its control shown in the last slice.
- Every HTML element that has a UA default has a handler (core in `elidex-plugin`, compat in `elidex-dom-compat`),
  and every UA default is a unit of a handler, an overlay, or the global contribution; a test enumerates the
  registry and finds no unit whose subject is not its owner.
- The census holds in every window with exactly Δ1 – Δ4 (Δ4: OQ-2 ruled (i'), PM 1162); T-ORD1 – T-ORD3, T-SPEC,
  T-HINT1 – T-HINT3, T-SH1 – T-SH3, T-MODE1, T-ENTRY, T-DEP and T-REJ are tests.
- `git grep -n -E 'EngineMode|StyleCompatPolicy' -- crates/css/elidex-style` → 0 lines (control: the same pattern
  over `crates/shell/elidex-shell/src/lib.rs` → non-zero).
- No comment or rustdoc states #408's criterion with an exception; the criterion is stated once, at the layer
  function.
- §4.3's record exists in this memo; its ledger pointers are the PM's / pmo's to apply. OQ-1 – OQ-3's outcomes are
  folded (rev 1.1, PM 1162). §9.8's slot texts and §9.9's re-pointings are the PM's / pmo's to apply.
- `HtmlElementHandler` has no `create_element`, `parse_behavior` or `accessibility_role`, and `elidex-plugin` has no
  `ElementData`, `ParseBehavior`, `AccessibilityRole` or `Attributes` alias (OQ-1 (a)):
  `git grep -n -E 'ElementData|ParseBehavior|AccessibilityRole|fn parse_behavior|fn accessibility_role' -- crates`
  → 0 lines (control at `301eae83`: the same command → non-zero under `crates/core/elidex-plugin/`).
- The `width` / `height` hints of `img`, `video`, `embed`, `object` and `iframe` and the `dir`-attribute hint
  apply in every mode and at every entry (c11, c13; OQ-2 (i')). `canvas`'s row follows the PM's ruling on it.
- Design doc 07 §7.2 / §7.6 and the architecture notes describe the trait and the registry that exist.
- LC-3 can start: a core hint mapping, a core rule unit, an overlay and an equivalence can each be added by
  editing one handler module or one install list, with no change to `elidex-style`.

## Changelog

- **Rev 1 (2026-11-27)** — first draft, from PM 1153's mandate and the list-counter memo rev 3.7 (`f619a19b`)'s
  seven input lines; PM 1152 and PM 1158 taken as inputs. Not yet plan-reviewed.
- **Rev 1.1 (2026-11-27)** — folds PM 1162. Each ruling is recorded as "Ruled (PM 1162)", with rev 1's options kept.
  OQ-1 (a): the facets are deleted in F4-1 (D-14, §5.1, §5.3, I17, §10), after §8's table of each concern's home,
  which replaces SQ-2. §9.8 adds the Plugin-first slot texts PF-1 (creation's `iframe` branch, L3 proposed) and
  PF-2 (a11y roles, owner left to the PM). PF-3 points the serializer-list spec defects to the existing
  `#11-html-fragment-serializer-conformance`. OQ-2 (i'): `width` / `height` on `img`, `video`, `embed`, `object` and
  `iframe`, and the `dir` attribute, move to core in F4-3 (§1.3, §3, §4.3, §5.1, c11 / c13, Δ4, §5.3, §6.2 T-ENTRY,
  §10). §9.9 re-points the `IBP-layout` dimension-hint input and `#11-dir-attribute-ua-rule-in-core` to F4-3. After
  the coordinator relayed R1's Ax4 finding (HTML §15.4.3, verified with webref), `canvas` is held as open, pending
  the PM (c11c), and the aspect-ratio mappings are not decided. OQ-3 B: §7 records the ruling, F15's Home change,
  the registry decisions as `IBP-classify` input lines, the 2026-12-16 re-evaluation and the E3 / E31 status (§7.5:
  no landing estimate for either). k7 is added and F4-1 is gated on `IBP-classify`'s landing (§5.1, D-13, I12,
  §9.4). §9.6 (1): PN-4 corrected to #408's three stated reasons, quoted with sources. §4.2 gives each a rung (all
  pragmatic as reasons for core placement) and records the overturn. §9.6 (2): the units and cells named (U1, U3,
  U6 move to LC-3; no §6 cell changes its first green; W-DIR proposed; none turns wrong). §9.5: the stale "not yet
  registered" corrected (registered by PM 1148, as was F-9's slot). §0 gets a status line.
