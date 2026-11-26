# `#11-ua-defaults-in-html-element-handlers` (F-4) — every HTML element's UA rules and presentational hints on the `HtmlElementHandler` seam (umbrella plan-memo)

This memo is the **umbrella** for slot `#11-ua-defaults-in-html-element-handlers` (owner Layout; a slot since PM 1146,
a prerequisite program to the list-counter program's LC-3 since **PM 1153**, 2026-11-27, the user's ruling of that
program's OQ-2: 「これは Z ですね」). The work is edge-dense (cascade origin and order × spec-status classification ×
engine modes × shadow trees × the plugin seam × three other programs' ratified text), so by CLAUDE.md *Edge-dense
work* it is a multi-PR program: this memo fixes the end state, the slices and their order, and each slice then gets
its own plan-memo and `/elidex-plan-review` before code. Rev 2, 2026-11-27. Branch
`layout-ua-defaults-handlers-plan`, worktree `wt-f4-plan`, base `301eae83` (origin/main). **Docs only.**

**Status (rev 2).** Rev 2 folds plan-review round 1 (run on rev 1, `31e1c36a`: CRIT 0 / IMP ≈ 18 / MIN ≈ 15 after
dedupe) and **PM 1163** (2026-11-27), the rulings on R1's six PM-bound items:

- **P1** — `canvas`'s `width` / `height` map to `aspect-ratio` only, in core; its dimension hint is a spec defect,
  removed in F4-3 (§1.3, Δ6). PM 1162's (i') now reads "five embedded elements and `img`'s dimension attribute
  source".
- **P2** — the `dir` model is fixed under two constraints: §15's own `dir`-subject rules keep matching, and `ul`'s
  units reach `dir` (D-6). The list-counter memo's "second exception" text gets an amendment record (§4.4). No cell
  outcome for `dir` changes (§9.6 (2)).
- **P3** — `Deprecated` keeps its own criterion and input, outside the status function (D-5).
- **P4** — hints get their own cascade origin, in F4-3, with cells (D-9, Δ5).
- **P5** — *current* needs positive evidence; `thead` / `tbody` / `tfoot[bgcolor]` are compat (D-5, §1.3).
- **P6** — after F4-0's census, no compat rule is added to the old sheet unless it also lands in this form (D-16).

PM 1162 (rev 1.1) stays folded: OQ-1 (a), OQ-2 (i'), OQ-3 B, §9.6 (1) and (2). No open question is left in §8.
§9.6 lists what this revision sends to the PM.

**What this memo decides** (§0.5): the one form UA defaults take (§1), the per-feature status classification and how
a layer follows from it (§1.3, §4), how cascade origin, specificity and order are kept and tested, and the origin
hints enter at (§1.4, §2, §6), what a hint mapping may read and which crate owns each read (§1.1, §1.8), the reach
into shadow trees (§1.5), the placement of `details`' UA shadow sheet (§1.6), the slices and their order with the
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
- "The list-counter memo" is `docs/plans/2026-11-list-counter-ua-rule-and-hints.md` at rev 3.7. It is **on main**
  since #793 (`703737ef`); the text at `703737ef` is the text of commit `f619a19b` (`git diff f619a19b 703737ef --
  docs/plans/2026-11-list-counter-ua-rule-and-hints.md` is empty). It is cited as **"list-counter memo rev 3.7
  (`f619a19b`)"** with § ids, and with `:line` numbers of `703737ef` where a line is named. This worktree's base
  (`301eae83`) precedes #793, so the file is not in this tree; read it with `git show
  703737ef:docs/plans/2026-11-list-counter-ua-rule-and-hints.md`.
- "E0" is `docs/plans/2026-06-e0-shell-style-compat-mode.md`; "A0" is
  `docs/plans/2026-06-web-api-compat-split-design.md`; "IBP" is `docs/plans/2026-09-inline-box-predicate.md`; "the
  E26 memo" is `docs/plans/2026-10-content-visibility.md`. Its Erratum 2 is on main with #793 (`703737ef`; the same
  text as `c9e3eef2`); Erratum 1 and D7 are also at `301eae83`.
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
- "**Unreachable**" (of a unit, in the census) means: no production code path at the base can put an element into
  the state the unit's selector needs. It is recorded with the command that shows it, not as "does not apply"
  (§5.2).
- R1's findings are cited as "R1 Ax*n* IMP-*m* / MIN-*m*" (axis and number in the round-1 reports on `31e1c36a`).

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
- **PM 1163 (2026-11-27)**, the rulings on R1's items P1 – P6. Each is recorded where it applies ("PM 1163 P*n*");
  §8 lists the six with the PM's lens.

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
| B12 | E0's gate: `presentational_compat` of `StyleCompatPolicy` (`spec_level.rs:228`), read at **two** sites (`/usr/bin/grep -n 'presentational_compat()' crates/shell/elidex-shell/src/lib.rs crates/shell/elidex-shell/src/pipeline.rs` → `lib.rs:126`, `pipeline.rs:412`). The first is `resolve_with_mode` (`crates/shell/elidex-shell/src/lib.rs:118`–`:156`): the compat arm passes `[legacy_ua]` + `get_presentational_hints`, the core arm `[]` + the shell's `no_hints` (`:162`). The second is the print path's `build_paged_pipeline` (`crates/shell/elidex-shell/src/pipeline.rs:401`, the read at `:412`; `#[allow(dead_code)]` at `:400`), which makes the same choice for `prepare_print_style` (rev 1 said "read once"; R1 Ax2 MIN-1). `PipelineResult.engine_mode` can change between two `re_render` calls on one DOM (`crates/shell/elidex-shell/src/tests.rs:925`–`:946`) | by reading |
| B13 | Cascade entries: 92 lines match the three entry names | `git grep -c -E '(resolve_styles(_with_compat)?\|prepare_print_style)\(' -- crates` summed → 92; the list-counter memo rev 3.7 (`f619a19b`) §5.3 LC-3 classifies the same 92 (4 production calls, 1 tool, 3 benches, 1 fixture, 75 test lines, 3 definitions, 1 delegation, 4 doc lines) |
| B14 | No UA shadow tree exists yet | `git grep -c -w 'UserAgentShadowRoot' -- crates` → no line; control: `git grep -c -w 'ShadowRoot' -- crates/css/elidex-style/src/walk.rs` → 2 |
| B15 | The facets `ParseBehavior`, `AccessibilityRole`, `ElementData` have no reader outside `elidex-plugin` | `git grep -n -E 'ParseBehavior\|AccessibilityRole\|ElementData' -- crates` less `crates/core/elidex-plugin/` → 0 lines; control: `git grep -c 'ParseBehavior' -- crates/core/elidex-plugin` → 16 lines over three files |
| B16 | Design SSoT of the trait: `docs/design/ja/07-plugin-system.md` §7.2 (`:28`–`:35`, `fn default_style(&self) -> &[CssRule]`) and §7.6 (`:181`–`:185`, `HtmlSpecLevel` "タグ単位の分類"); `docs/design/ja/15-rendering-pipeline.md:11` ("TagType … HtmlElementHandlerプラグインにディスパッチ") | `git grep -n -E 'HtmlElementHandler\|default_style\|HtmlSpecLevel' -- docs/design/ja docs/architecture` |
| B17 | The hint position is author origin in the outermost context: `hint_source` has `origin: Origin::Author`, `context: TreeContext::Element` (`cascade/mod.rs:231`–`:233`; PM 1163 and R1 cite the site as `:225`). `importance_layer` gives every non-UA normal declaration 1 (`:93`–`:101`); the comparator orders by `importance_layer`, then context, with the outer context winning for normal declarations (`:65`–`:85`; `TreeContext` is ordered `HostShadow`, `Slot`, `Element`, `:34`). A shadow tree's `::slotted()` and `:host` rules enter as `TreeContext::Slot` and `TreeContext::HostShadow` (`:258`, `:269`). So a hint on a shadow host beats that shadow tree's `:host` rule, and a hint on a slotted element beats `::slotted()`. `Origin` has two variants, `UserAgent` and `Author` (`crates/css/elidex-css/src/declaration.rs:40`–`:46`) | by reading; R1 Ax4 IMP-1 |
| B18 | Element states and who writes them. `ElementState::VISITED` has **no production writer**: `git grep -n 'ElementState::VISITED' -- crates` → `walk.rs:506` (a `remove`, in `set_link_state`, `:496`, which runs on every walk, `:147`, `:263`), `matching.rs:352` (the pseudo-class name table) and two lines inside `#[cfg(test)]` of `crates/dom/elidex-dom-api/src/computed_style.rs` (`:297`, `:325`; the test module opens at `:62`). `ElementState::DISABLED` is written only by `elidex-form` (`crates/dom/elidex-form/src/init.rs:92`, `:157`; `fieldset.rs:66`), reached from `init_form_controls` (`init.rs:37`), whose production callers are the shell pipeline's three (`crates/shell/elidex-shell/src/pipeline.rs:576`, `:664`, `:754`). `elidex-style` does not call it (`/usr/bin/grep -rn 'init_form_controls' crates/css/elidex-style` → 0 lines; control: the same pattern over `crates/shell/elidex-shell/src/pipeline.rs` → 3), so `resolve_styles` and `prepare_print_style` see the `disabled` attribute and not the state | R1 Ax2 IMP-1, IMP-2; the dry-run's first two scenarios |
| B19 | Crate order around the cascade (`[dependencies]` of each `Cargo.toml`). `elidex-dom-api` lists `elidex-style`; `elidex-form` lists `elidex-dom-api`. So neither can be called from `elidex-style`. The DOM-side crates below `elidex-style` are `elidex-ecs` (direct) and `elidex-custom-elements` (through `elidex-css`). `elidex-bidi` lists no `elidex-*` crate. No directionality algorithm exists outside the hint generator: `git grep -n -i -E 'directionality\|first_strong_direction' -- crates ':!crates/dom/elidex-dom-compat'` → `elidex-bidi/src/lib.rs:58`, `:63` and its tests, the re-export at `crates/text/elidex-text/src/lib.rs:7`, and a module doc line in `elidex-plugin` | by reading the manifests |
| B20 | elidex has no `aspect-ratio` property: `/usr/bin/grep -rn -i 'aspect-ratio\|aspect_ratio\|AspectRatio' crates --include='*.rs'`, less the media-query files (`crates/css/elidex-css/src/media*`), → 8 lines: two test-function names in `crates/layout/elidex-layout-block/src/block/tests/height_replaced.rs` (`:107`, `:124`; they test the natural ratio of an image) and six lines about SVG's `preserveAspectRatio` (five in a VM test, one in the strict parser's attribute-name table). Control: the same command without the exclusion → 52 lines | R1 Ax3 IMP-1 |
| B21 | The shared conversions are private functions of `elidex-dom-compat`: `push_dimension_attr` (`presentational.rs:196`), `push_nonzero_dimension_attr` (`:214`), `parse_dimension_value` (`:240`), and the pixel-length parser `parse_attr_f32` (`:548`). They use `CssValue` and `LengthUnit`, which are `elidex-plugin` types (`:15`). The HTML integer parser used for reflection is `parse_integer` of `elidex-dom-api`'s `numeric_reflect` module (`crates/dom/elidex-dom-api/src/element/numeric_reflect.rs:88`), above `elidex-plugin` in the crate order. "The table a row belongs to" has a second implementation, `ancestor_table` (`crates/dom/elidex-dom-api/src/element/table_mutation/mod.rs:621`, private), beside the generator's walk (`presentational.rs:673`) | R1 Ax1 IMP-1, MIN-1 |
| B22 | `canvas` and its size. The generator gives `canvas` dimension hints (`presentational.rs:111`–`:114`, the arm shared with `img`; PM 1163 cites it as `:109`). No file under `crates/layout` names `canvas` (`/usr/bin/grep -rn -i 'canvas' crates/layout --include='*.rs'` → 0 lines; control: `img` → 26). The bitmap's dimensions are resolved by `canvas_dimensions` (`crates/api/elidex-api-canvas/src/component.rs:29`), and a canvas gets an `ImageData` component only when its 2D context has been drawn to (`sync_dirty_canvases`, `:131`) | by reading; for Δ6 (§5.2) |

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
- **D-4 — a hint mapping declares everything it reads, and is a pure function of that.** A mapping names its
  **dependencies**: content attributes of the element (its *keys*), and, where HTML §15 maps a fact about a related
  element, a **declared fact** from a closed set (`ElementFact` (NEW); §1.1 lists the three this base needs). It
  names its status (D-5) and a function from the **resolved values of exactly those dependencies** to declarations.
  The function has no other access to the world: its input is a plain value that the cascade fills from the
  declaration, not an interface it can query (§1.1; R1 Ax2 MIN-3). Each fact names the related-element inputs it
  reads, so a mapping's style-input dependency is data: its keys on the element, and its facts' inputs on the
  related elements (R1 Ax2 IMP-3). HTML §15.2 defines five mapping forms by name: *maps to the pixel length
  property*, *the dimension property*, *the dimension property (ignoring zero)*, *the aspect-ratio property* and
  *the aspect-ratio property (using dimension rules)*. **Three exist at this base** (pixel length, dimension,
  dimension ignoring zero); F4-3 moves them, one implementation each, into `elidex-plugin` (§1.8), where core and
  compat mappings both reach them. **The two aspect-ratio forms have no implementation**, because elidex has no
  `aspect-ratio` property (B20). They land with that property, in this form, by the receiver §9.8 PF-4 names; F4-3
  ships no function for them (R1 Ax3 IMP-1). A hint mapping is a hint **on the element**. HTML §15.5.9's color-well
  hint is on the control's inner box ("a single block-level block container child box, which is expected to have a
  presentational hint setting the 'background-color' property to the element's value"), so it is not an element
  mapping and D-4 has no key type for it (R1 Ax4 MIN-4); it has no unit at this base. *Rung 1*: HTML §15.2's
  definitions. *Rung 2*: ECS-native first (a pure function of declared component data; the dependency is data, not a
  convention); One issue, one way (one implementation per named form).
- **D-5 — status is the one source of the layer.** Every UA rule unit, every hint mapping and every handler carries
  an `HtmlFeatureStatus` (NEW). Its three values, and what each needs (PM 1163 P5):
  - ***current*** — **a conforming element or attribute per the element's definition.** This needs positive
    evidence. For an element: HTML §4 defines it (`webref element html <tag>` finds it). For an attribute: it is in
    that element's *Content attributes* list, or it is a global attribute (HTML §3.2.6).
  - ***obsolete but conforming*** — HTML §16.1 names the feature.
  - ***non-conforming*** — **everything else.** A feature with no positive evidence lands here, whether or not HTML
    §16.2 names it. §16.2's entry is supporting evidence, recorded with the unit; it is not the criterion, so the
    predicate does not depend on §16.2's list being complete.

  The layer is not written per unit. One total function, `layer_of`, maps status to the layer: *current* → `Html5`
  (core, every engine mode); both other classes → `Legacy` (compat). That is option B (PM 1152) with PM 1158, in one
  place. **Placement is checked against status** (R1 Ax2 IMP-4): building the core registry rejects a unit whose
  `layer_of(status)` is not core, and the compat install rejects a unit whose `layer_of(status)` is core. A unit
  declared in the wrong crate therefore builds no registry (T-REJ, §6.2). The crate a unit is declared in cannot
  disagree with its status, and `layer_of` has a deciding reader.
  **`Deprecated` is a different fact, with its own input** (PM 1163 P3). The `Deprecated` value of `HtmlSpecLevel`
  is elidex's removal schedule, not a spec status: design doc 07 §7.6 (`:184`, 「削除予定（使用率 < 1%）」) and
  §7.7's lifecycle, under 01 §1.2's 「非推奨化を前提に設計」 (`:18`). Its criterion is §7.7's: measured web usage at or
  below 1% in elidex-crawler's survey (design doc 29). Its input is a **deprecation record** (NEW) declared on a
  compat handler or overlay, which names the survey measurement. `spec_level()` is `Deprecated` where a record is
  declared, and `layer_of(status())` otherwise. Only a unit whose `layer_of(status)` is `Legacy` may carry a record
  (the install rejects it otherwise): a *current* feature is core whatever its usage (PM 1152). A record does not
  change what is installed. A deprecated unit stays in the compat contribution until it is removed; what the record
  feeds is §7.7's lifecycle (warnings, exclusion from new feature sets), none of which exists at this base and none
  of which F-4 builds. **No unit is `Deprecated` today.** No handler returns it (B4: the trait default is the only
  value). Of the elements that have a UA default at this base, design doc 07 §7.7 (`:259`–`:262`) keeps `font`
  (2.0%) and `center` (1.6%) `Legacy`; `blink` (0.2%) qualifies, but it has no UA default and no handler. So the
  input is reachable and its population is empty, and a registry test pins the empty list.
  **There is no exception list**: `tt` is classified by its status (§4.2), and `dir`'s rendering follows from D-6.
  *Rung 1*: HTML §4's element definitions, §3.2.6, §16.1. *Rung 2*: the carve criterion (the three-layer rule;
  ruled, PM 1152 / PM 1158 / PM 1163); the fail-safe direction (an unknown feature must fall to compat, not to
  core); One issue, one way — #408's criterion had status "plus exceptions", and each exception was a decision every
  later rule had to be checked against.
- **D-6 — HTML §16.3.3's equivalences are a registry fact, declared once; an equivalent element keeps its own §15
  rules.** (Rewritten in rev 2: PM 1163 P2; R1 Ax4 IMP-4, Ax5 IMP-2.) For an element *x* that §16.3.3 makes
  equivalent to *y* "for purposes of rendering", two things are true, and the model keeps both:
  - **(a) §15 names *x* in its own rules.** Seven rules of §15.3.7 name `dir` (besides its quirks-mode block);
    §15.3.3 names `listing`, `plaintext` and `xmp` in three rules; §15.3.5's `unicode-bidi` rule names all four; §15.3.4 has `acronym[title]`. Each is a
    UA rule unit whose subject is *x*, declared by *x*'s handler like any other unit (D-2), matched by *x*'s tag
    string like any other unit, and carrying *x*'s status. *x* is non-conforming, so by D-5 these are compat units.
  - **(b) *y*'s units reach *x*.** The registry holds the equivalence *x → y*. It is a current requirement
    (§16.3.3's "must"), so it is declared with the core registry and holds in every engine mode. Its effect: for UA
    defaults, an *x* element is also a *y* element. Its candidates are the units of *y*'s entry (the handler's and
    the installed overlays', each in the layer it has), in addition to *x*'s own. And in a UA-origin selector, a
    type selector that names *y* matches an *x* element, in any compound, as one that names *x* does. The matcher
    compares tag strings, so this is an explicit input to **UA-origin** matching (the registry's equivalence table)
    and to nothing else. An author's `ul { … }` does not match a `dir` element: a type selector matches the
    element's own name (Selectors 4 §5.1), and §16.3.3 binds the user agent's treatment, not author selectors.
    Hint mappings need no matching step: *y*'s mappings are called for *x* through the entry.

  The equivalence is one-way: *y* gets nothing of *x*'s. *y*'s units come before *x*'s own in the order key (D-9).
  **Together**: in every mode a `dir` has every core unit `ul` has, and under the compat registry also `ul`'s
  overlays (`dir[type]`). That is the ruled outcome, `dir`'s rendering is core (PM 1152 / PM 1153 / PM 1158),
  unchanged (PM 1163). *x*'s own compat units set nothing new today: every declaration §15 gives *x*, in a rule
  that names *x*, it gives *y* in the same rule (HTML §15.3.3, §15.3.4, §15.3.5 and §15.3.7 read in full with
  `webref body`, 2026-11-27). They are kept because §15 states them, and because that subset is a fact about
  today's text, which the model must not depend on. **F-4 lands no equivalence and no unit of an equivalent
  element** (none of the five has a rule at `301eae83`: `git grep -n -w -E 'dir\|listing\|plaintext\|xmp\|acronym'
  -- crates/css/elidex-style/src/ua.rs crates/dom/elidex-dom-compat/src/legacy_ua.rs` → two lines, both the `dir`
  *attribute* in `bdo[dir=…]` (`ua.rs:106`, `:107`); control `git grep -c -w 'strike' --
  crates/dom/elidex-dom-compat/src/legacy_ua.rs` → 4). The declaration lands with its first user, LC-3, for `dir`
  (§9.2). *Rung 1*: HTML §16.3.3's "must" is a requirement outside §15, so no carve reaches it; §15's own rules
  give (a). *Rung 2*: One issue, one way (one classification by status and no exception list; one statement of the
  equivalence, no per-rule membership).
- **D-7 — the layer is applied where the registry is built, not in the cascade.** The core registry holds the
  handlers of current elements with their core units, and is what every resolution uses unless the embedder chooses
  otherwise. The compat contribution — the handlers of obsolete elements, and **overlays** that add obsolete-feature
  units to a current element's entry — is declared in `elidex-dom-compat` and installed onto the core registry by
  that crate's one install function (NEW); the result is the compat registry. Both builds check each unit's status
  (D-5). The shell passes the compat registry when `presentational_compat()` is true and the core registry
  otherwise, at both of its readers of the policy (B12): the dispatcher `resolve_with_mode` (E0 §1c) and the print
  path's `build_paged_pipeline`. `elidex-style` receives a registry and reads no `EngineMode` and no
  `StyleCompatPolicy`. *Rung 2*: Whole-engine core / compat
  consistency (legacy code stays out of core crates, and an `App` build that does not link the compat crate has
  none of it); Plugin-first ("Hot path built-in は static dispatch、… policy は dynamic extension"); the A0 §3.2b
  pattern (a mode decides what is installed).
- **D-8 — lookup is by element identity; the tree enters through one declared input.** The key is the element's
  namespace and local name, read through the equivalence table (D-6). HTML §15's sheets open with `@namespace
  "http://www.w3.org/1999/xhtml"`, so their type selectors and implied universal selectors are HTML-only. The
  lookup does not ask which tree the element is in, so core units and (under the compat registry) compat units
  reach the document tree, author shadow trees and UA shadow trees alike. The shadow-tree list `[ua,
  shadow_sheet]` (B5) loses its first member. **One tree fact is an input, and it is explicit** (R1 Ax2 IMP-5): the
  host kind of the UA shadow tree the element is in, or whose host the element is. It selects that kind's UA shadow
  sheet units as further candidates, and gives the matcher the host those units' `:host` compounds need (D-11). It
  is an argument of the lookup, not a list a walker assembles. *Rung 1*: HTML §15.2 says the rules are UA-level
  defaults "for all documents that contain HTML elements" and states no tree limit; the `@namespace` line gives the
  namespace half. **That a UA-level rule reaches elements inside shadow trees is this memo's reading**, not quoted
  text (R1 Ax4 MIN-2): CSS Shadow 1 §3.2.1 gives a selector the tree context of the tree it is matched against, and
  a UA rule belongs to no shadow tree's own style sheets, so it is matched in each tree as it is in the document —
  which is what elidex already does for the core sheet (B5). *Rung 2*: ECS-native first — the answer is a function
  of the entity's `TagType` and `Namespace` and one declared relation, not of a list a walker assembled for the
  tree it happens to be in. **One §15 rule is outside this key** (R1 Ax4 MIN-1): §15.3.5's ISO-8859-8 block ends
  its selector list with `*|*`, which matches an element in any namespace. It has no unit at this base. It is a
  third subject class beside the per-element entries and the global (HTML-element) contribution of D-3; its lander
  adds an any-namespace contribution to the registry, and I8 is worded so that it does not forbid one. **When the
  namespace half lands is §5.2's Δ3**: B11 shows today's reach is namespace-blind, so restricting it changes
  outcomes for foreign elements; the census decides the slice.
- **D-9 — cascade origin, specificity and order: UA rules are kept, and hints move to their own origin.** UA rule
  units enter the cascade as `Origin::UserAgent` declarations with their selector's specificity, exactly as a
  sheet's rules do. Their order key has four steps, each with its rung (R1 Ax2 MIN-2):
  1. *the equivalence target's units before the element's own* (D-6). Rung 2: the statement about *x* itself is the
     more specific fact, so it wins a tie. Nothing observes it at this base (D-6's subset).
  2. *the global contribution before the element's entry.* Rung 2, the same ground: the statement about one element
     kind wins a tie against the statement about every element. Nothing observes it at this base (§1.4).
  3. *within an entry, core before compat*: the handler's units, then installed overlays'. Rung 2 and outcome
     preservation: it is B10's order (core sheet 0, legacy sheet 1), and an overlay is installed onto an entry
     (D-7), so it is later.
  4. *declared order*, which follows the order of appearance in HTML §15's sheet wherever two units come from one
     of its sheets. Rung 1: CSS Cascade 5 §6.1, order of appearance.

  For every pair of rules that can match one element at `301eae83`, that key gives the order of B10.
  **Hints enter the cascade at their own origin** (PM 1163 P4; R1 Ax4 IMP-1): the author presentational hint origin
  of CSS Cascade 5 §6.5, "treated as an independent origin" between the user origin and the author origin. Origin
  is compared before context (§6.1). So every author declaration wins over a hint, in whatever encapsulation
  context it is: an outer rule, a shadow tree's `:host` rule, a `::slotted()` rule, a style attribute. And a hint
  wins over every normal UA declaration. Today hints are author-origin declarations in the outermost context (B17),
  so a shadow tree's `:host` or `::slotted()` rule loses to a hint on the host or the slotted element. That is a
  defect against the spec, observable at `301eae83`; F4-3 fixes it (Δ5, §5.2), where this program rebuilds the hint
  path. Hints are normal declarations only. Within the hint origin the order is: the equivalence target's
  mappings, the global contribution's, then the entry's (core before compat), each in declared order. For `revert`,
  §6.5 counts the hint origin as part of the author origin; elidex has no `revert`, and that rollback stays
  `#11-css-wide-revert-keyword`'s (§9.5). *Rung 1*: HTML §15.2; CSS Cascade 5 §6.1, §6.5. *Test*: §5.2's census
  and §6.
- **D-10 — no cascade entry can be without the core units.** No entry takes a hint generator or an extra UA sheet;
  the only UA-default input an entry has is a registry, and every registry contains the core registry (the compat
  one is built by installing onto it, D-7). So input line (2) holds at every one of B13's entries by construction.
  *Rung 2*: Security-by-structure's shape applied to correctness — an invariant held by what can be constructed,
  not by each caller passing the right argument.
- **D-11 — a UA shadow tree's sheet is part of its host kind's `UaDefaults`.** E26 D7's template (shape and sheet)
  is the third member of the value D-1 defines: the sheet's rules are UA-origin units scoped to that kind's UA
  shadow tree. For `details`, HTML §15.5.5's shadow form (`:host summary`, the `:host([open])` pair of D7) is
  declared by the `details` handler; the document form (`details > summary:first-of-type`) is a rule unit of the
  `summary` handler. These units are reached through D-8's one tree input: for an element inside a UA shadow tree
  whose host is of kind *K*, and for that host itself, the lookup adds *K*'s UA shadow sheet units and passes the
  host to the matcher. Without that input a `:host …` unit could never match (the dry-run's fifth scenario). *Rung
  1*: HTML §15.5.5 gives both forms. *Rung 2*: E26 D7 (ratified); One issue, one way.
- **D-12 — the move is outcome-preserving, and every delta is named.** Before any unit moves, a census pins the
  computed result of every existing UA default (§5.2, F4-0). The program's deltas are exactly Δ1 – Δ6 of §5.2 (Δ4 is
  OQ-2's, ruled (i'), PM 1162; Δ5 and Δ6 are PM 1163's P4 and P1); any other census change in a slice is a defect of
  that slice.
- **D-13 — four slices, in the order §5.2 derives** (F4-0 census → F4-1 the seam and the core rules → F4-2 the
  compat install and the legacy rules → F4-3 the hints). F4-1 and F4-3 are **divided, by this memo**, into nested
  PRs (F4-1a / b / c, F4-3a / b; §5.1), because each spans more axes than one terminal slice may (R1 Ax3 IMP-6).
  Every PR has its own plan-memo and `/elidex-plan-review`. F4-1 starts after `IBP-classify` has landed (OQ-3 ruled
  B, PM 1162; §5.2 k7); F4-0 does not wait.
- **D-14 — the old forms are deleted, in the slice that moves their content.** `UA_CSS` and `ua_stylesheet`
  (F4-1b); the plugin `CssRule`, `default_style` and the two unread values (F4-1a); the dead facets
  `create_element` / `ElementData`, `parse_behavior` / `ParseBehavior`, `accessibility_role` / `AccessibilityRole`
  and the plugin's `Attributes` alias (F4-1a; OQ-1 ruled (a), PM 1162; §8); `LEGACY_UA_CSS` and
  `legacy_ua_stylesheet` (F4-2); the `extra_ua_sheets` parameter (F4-2); `get_presentational_hints`, the
  `hint_generator` parameter and both `no_hints` functions (F4-3b). *Rung 2*: 後方互換性は維持しない; One issue, one
  way (the program does not end with a seam and a legacy path).
- **D-15 — the registry is not entity state.** It is a session-level resource chosen per resolution (B12: the mode
  can change between two resolutions of one DOM), CLAUDE.md's side-store exception (b); it is not held on entities
  and not keyed by entity. The parsed form of the rule text is a cache keyed by element kind, built once per
  registry. No per-entity store is added: "which handler" is a live lookup over `TagType` and `Namespace` (a marker
  component would be a second copy of them — IBP §1's Home grounds say the same of classification). Where this
  meets `IBP-classify`'s queries, which take no registry, is I19 (§2).
- **D-16 — in the window, the old compat sheet takes no new rule alone.** (PM 1163 P6.) After F4-0's census, no
  compat rule may be added to the old sheet (`LEGACY_UA_CSS`) unless the same change also lands it in F-4's form.
  The old compat sheet does not reach shadow trees (B7), so a rule that exists only there repeats #408's
  regression. Until F4-2 there is no compat form to land it in, so until then the rule waits, or its program brings
  the order to the PM (§9.6 (4)). F4-0's census enforces it: the legacy sheet's rule set is pinned, and a rule
  added to it fails the census unless a unit of F-4's form carries it (§5.2). *Rung 2*: One issue, one way (no
  second form grows in the window); Supported-surface testing (no regression).

### §0.6 OO idioms translated (ECS-native first)

| Shape in the code today | ECS-native shape this program lands |
|---|---|
| A global style sheet object that every element is matched against, rule by rule (`UA_CSS`; B10) | UA defaults are data of the element kind. The cascade system reads the units of the entity's kind — a lookup over two components (`TagType`, `Namespace`) — and the units of the global contribution; nothing is "matched against everything" |
| A second sheet object appended by the embedder for one mode, and a tree walker that forgets to append it (B7) | The layer is which contributions are installed in the registry the embedder passes; a walker has no list to assemble, so there is nothing to forget |
| A converter object with a class switch (`match tag { "table" => …, "td" \| "th" => … }`, B8) that the embedder injects as a callback | Hint mappings are data of the element kind: (dependencies, status, pure function of the declared dependencies' values). The cascade system calls the mappings of the entity's kind; there is no callback |
| A callee that is handed the world and walks it (the generator takes `&EcsDom` and reads ancestors and descendants, B8) | The mapping declares what it reads (attributes and named facts). The system resolves those by component reads and DOM-side queries, and hands the function their values. What a mapping depends on is data that a later invalidation system can query |
| "Is this legacy?" answered by where the code lives (which sheet, which crate) and by comments naming exceptions | Answered by a value on the unit (`HtmlFeatureStatus`) and one function from it to a layer; where the code lives is checked against that value when a registry is built (D-5) |
| A mode flag consulted while resolving ("if compat { … }") | No flag in the resolving system. The mode is consumed once, by the embedder, when it picks a registry |

---

## §1. The end state

### §1.1 Units and their home

```
HtmlElementHandler                      (crates/core/elidex-plugin; one per element kind)
  tag_name, status() -> HtmlFeatureStatus (NEW)
  spec_level() = Deprecated where a deprecation record (NEW) is declared, else layer_of(status())   // D-5
  ua_defaults() -> &UaDefaults (NEW)
        rules:   [UaRule (NEW)      { status, css: "<one or more rules whose subject is this element>" }]
        hints:   [HintMapping (NEW) { deps: [HintDep (NEW)], status, map: fn(&HintInput (NEW), &mut HintSink (NEW)) }]
                    HintDep = Attr(name) | Fact(ElementFact (NEW))             // D-4: everything the mapping reads
        shadow:  Option<UaShadowTemplate (NEW; E26 D7's)>   // tree shape + UA shadow sheet text

HTML element registry (connected by IBP-classify, OQ-3 B; F4-1 adds the UA-default parts below)
  entry(namespace, local name) -> the handler + installed overlays (UaDefaults values from the compat crate)
  global: UaDefaults                    // HTML §3.2.6: units whose subject is every HTML element
  equivalences: x -> y                  // HTML §16.3.3 (D-6); core; none at F-4's landing
  build (core) / install (compat)       // each rejects a unit whose layer_of(status) is the other layer (D-5)
```

- **Core built-ins** live in `elidex-plugin`, one module per HTML §15 subsection under a `handlers/html/` (NEW)
  directory (the present `handlers/html.rs` is 278 lines and would pass 1000 with every element; it is authored as
  modules from F4-1 on, not split later). This is the crate IBP's ratified §1 names as Home of the element-kind
  classifications and E26 D7 names for the template; the three programs meet on one trait.
- **Compat** lives in `elidex-dom-compat`: handlers for obsolete elements (`strike`, `big`, `center`, `font`, and
  `tt` — §4.2; later `dir` and its like, for the rules §15 writes with them as subject, D-6), and overlays for the
  obsolete attributes of current elements (`table[bgcolor]`, `td[align]`, `img[border]`, …). A compat handler
  declares UA defaults; `IBP-classify`'s classification does not read it (I18). An overlay is a `UaDefaults` value
  registered against an existing entry; it is not a second handler, so the handler's other facets (`IBP-classify`'s
  classifications, §7) have one owner. The trait has no parse-behaviour or role facet: F4-1a deletes them (OQ-1
  (a), §8).
- **A mapping's input** (rewritten in rev 2; R1 Ax1 IMP-2, Ax2 IMP-3, MIN-3). A mapping function receives a
  `HintInput`: the values of the dependencies it declared, and nothing else. There is no view trait and no access
  to the DOM from `elidex-plugin` or `elidex-dom-compat` mappings. The cascade (`elidex-style`) fills the input: an
  `Attr` dependency is a read of the element's `Attributes`; a `Fact` dependency is one call of a DOM-side query.
  Because the function cannot read what it did not declare, I10 holds by structure and needs no "panicking view"
  test. The facts this base needs, each with the inputs it reads and the crate that owns its query:

  | `ElementFact` | Spec | Related-element inputs it reads | Query's home | Today |
  |---|---|---|---|---|
  | the named attribute of the cell's table | HTML §15.3.8: `cellpadding` maps to padding "of any td and th elements that have corresponding cells in the table corresponding to the table element" | the `table` the cell corresponds to (the tree between them), and that table's attribute | `elidex-ecs` (NEW query; one implementation with `ancestor_table`, B21) | `get_cellpadding_hints` walks up to four parents (`presentational.rs:673`) |
  | the element's auto directionality | HTML §3.2.6.4 (*auto directionality*, for `dir=auto`) | descendant `Text` data and the child lists on the way; descendants' `dir` attributes and element kinds | `elidex-ecs` (NEW query), calling `first_strong_direction` of `elidex-bidi` (`crates/text/elidex-bidi/src/lib.rs:63`) | `push_dir_attr`'s walk in `elidex-dom-compat` (`presentational.rs:426`–`:470`) |
  | `img`'s dimension attribute source | HTML §4.8.3 ("An img element has a dimension attribute source, initially set to the element itself") | the element chosen as source, and its `width` / `height` | `elidex-ecs` (NEW query; returns the `img` itself where no source selection exists, SQ-6) | the generator reads the `img`'s own attributes |

  **Why `elidex-ecs`.** These are DOM tree algorithms, so they do not go in `elidex-style` (and `elidex-plugin`
  cannot name `EcsDom`, B3). The DOM-algorithm crates `elidex-dom-api` and `elidex-form` both sit above
  `elidex-style` in the crate order (B19), so the cascade cannot call them. `elidex-ecs` is the DOM-side crate
  below it, and it is where IBP's ratified §1 puts its own element queries. The auto-directionality query makes
  `elidex-ecs` depend on `elidex-bidi`, which has no `elidex-*` dependency (B19). F4-3's plan re-checks this home
  against the code at its base (SQ-5) and may only move a query to another crate that `elidex-style` can reach.
  A later `:dir()` selector reads the same query (the matcher is in `elidex-css`, which depends on `elidex-ecs`).
  **The moved walk is not HTML's algorithm.** `push_dir_attr` concatenates every descendant's text to a depth of
  100. HTML's *contained text auto directionality* skips `bdi`, `script`, `style` and `textarea` subtrees and
  subtrees whose root has a `dir` attribute, stops at the first text node that has a strong character, and has
  steps for slots and for form controls' values. Those differences are defects against the spec. F4-3's plan lists
  them against `webref body html the-dir-attribute` and, for each, either fixes it with a named census delta or
  routes it to `#11-dir-attribute-ua-rule-in-core`, whose `dir=auto` question this is (§9.5).
- **What "per element" means** (PN-5): a rule is on the handler of its subject. `center`'s `display: block` is a
  unit of `center`'s (compat) handler; `div`'s is a unit of `div`'s. The repetition is of a declaration, not of a
  decision: each is a fact about its element, with its own status. Where two elements are equivalent *by spec*, D-6
  states it once.

### §1.2 How the cascade consumes it

For an element E the lookup takes three inputs: E's namespace and local name, the registry (with its equivalence
table), and the host kind of the UA shadow tree E is in or hosts, if any (D-8). The cascade's UA-origin candidates
are then, in D-9's order: the rule units of the equivalence target's entry (if E's kind has one), the global
contribution's, the rule units of E's own entry (the handler's, then installed overlays', each in declared order),
and the units of the UA shadow sheet of that host kind. They are matched by the existing selector matcher
(`matches_in_context`, `crates/css/elidex-css/src/selector/mod.rs:49`), which gets two inputs it lacks
for UA rules today: the equivalence table (D-6 (b)), and the host for UA shadow sheet units (today it passes a host
only for author sheets, and drops `:host` / `::slotted()` selectors outside `ShadowCascade`: `cascade/mod.rs:333`).
Each match is pushed with `Origin::UserAgent` and the matched selector's specificity. The sheet list
(`ElementSheets`) then holds author sheets only. Hint candidates are the mappings of the equivalence target's
entry, the global contribution and E's entry, called in that order. For each, the cascade resolves the mapping's
declared dependencies into a `HintInput` (§1.1) and calls the function; the output is one block, pushed at the
hint origin (D-9). The pseudo-element path (`generate_pseudo_entity`, `crates/css/elidex-style/src/pseudo.rs:28`)
takes its UA candidates from the originating element's entry through the same lookup — one lookup, two callers, no
second list.

`elidex-style` builds, once per registry, the parsed form of every rule unit (a cache keyed by element kind, D-15).
A rule unit whose subject compound does not name its handler's element, or which fails to parse, is rejected when
that cache is built — in a test for the built-ins, and as an install error for a runtime extension. A unit whose
status disagrees with the contribution it arrives in is rejected earlier, when the registry is built or installed
(D-5).

### §1.3 Per-feature status (scope item 2)

Re-derived in rev 2 under D-5's definition (PM 1163 P5). "Evidence" is the positive evidence for *current*: the
element's definition (`webref element html <tag>`) and its *Content attributes* list (`webref body html
the-<tag>-element`), read 2026-11-27. Where there is none, the status is *non-conforming*, and the §16.2 column
says whether §16.2 also names the feature (supporting evidence only).

| Feature | Evidence for *current* | §16 | Status | Layer | Where it is declared |
|---|---|---|---|---|---|
| `li`, `ol`, `ul`, `menu` and their §15.3.7 rules | elements defined (§4.4.5 – §4.4.8) | — | current | core | their handlers' rule units |
| `ol[start]`, `ol[reversed]`, `ol[type]` | in `ol`'s list ("reversed", "start", "type") | — | current | core | hint mappings of `ol` (LC-3, LC-5) |
| `li[value]` | in `li`'s list, with a condition on the parent ("If the element is not a child of an ul or menu element: value") | — | current (the attribute is in the element's list; §9.6 (7) puts the condition to the PM) | core | a hint mapping of `li` (LC-3) |
| `li[type]`, `ul[type]` | none (`li`: `value` only; `ul`: global attributes only) | §16.2: "type on li elements", "type on ul elements" | non-conforming | compat | overlays on `li` / `ul` (LC-5) |
| `dir` (the element) and §15's own `dir`-subject rules | none (no §4 definition) | §16.2 (entirely obsolete) | non-conforming | its own units: compat. Its rendering: `ul`'s units, in `ul`'s layers, by the equivalence (D-6) | `dir`'s own units on a compat handler; the equivalence `dir → ul` in the core registry (LC-3). `dir[type]` comes through the overlay on `ul`'s entry |
| `listing`, `plaintext`, `xmp`, `acronym` | none | §16.2 | non-conforming | as `dir`: own units compat; `pre`'s / `abbr`'s units by the equivalence | no unit and no equivalence at this base (`IBP-ua-display`'s F-12 input, §9.4) |
| `tt` | none | §16.2; no §16.3.3 equivalence | non-conforming | compat | a compat handler (§4.2) |
| `strike`, `big`, `center`, `font` (and `font`'s `color`, `face`, `size`) | none | §16.2 | non-conforming | compat | compat handlers |
| `img[border]` | none (not in `img`'s list) | §16.1 when its value is "0"; §16.2 otherwise ("border on img elements (except as noted in the previous section)") | non-conforming, at the granularity at which a unit exists: the mapping exists only for values greater than zero (§15.4.3), and the "0" value has no mapping to classify | compat | an overlay on `img` |
| `bgcolor` on `table`, `tr`, `td`, `th`, `body` | none (their lists hold no `bgcolor`) | §16.2, each by name | non-conforming | compat | overlays on their elements |
| `bgcolor` on `thead`, `tbody`, `tfoot` | none (their lists are "Global attributes" only) | **not named** by §16.1 or §16.2 (§16.2 has `bgcolor` on `body`, `table`, `td` and `th`, `tr`) | non-conforming: no positive evidence (PM 1163 P5). HTML §15.3.8 still maps it, so the mapping is implemented | compat | overlays on their elements |
| `background` on `body`, `table`, `thead`, `tbody`, `tfoot`, `tr`, `td`, `th`; `align` on `div`, `p`, `h1` – `h6`, `caption`, `table`, `thead`, `tbody`, `tfoot`, `tr`, `td`, `th`; `valign` on `thead`, `tbody`, `tfoot`, `tr`, `td`, `th`; `width` on `table`, `td`, `th`, `hr`; `height` on `table`, `td`, `th`; `border`, `cellpadding`, `cellspacing` on `table` | none | §16.2, each by name | non-conforming | compat | overlays on their elements |
| `width` / `height` → the dimension properties on `embed`, `iframe`, `object`, `video` | in each element's list | — | current | core — compat-gated today; **moved to core in F4-3** (OQ-2 ruled (i'), PM 1162; Δ4) | core hint mappings of their handlers |
| `width` / `height` → the dimension properties on `input` in the Image Button state | in `input`'s list | — | current | core. **No mapping exists at this base** (the generator has no `input` arm); F4-3 adds it with the family (PM 1163 P1: "five embedded elements"; Δ4) | a core hint mapping of `input` |
| `width` / `height` of `img`'s dimension attribute source → the dimension properties on the `img` | in `img`'s list | — | current | core, **moved in F4-3** (Δ4), reading the source through the declared fact (§1.1) | a core hint mapping of `img` |
| `width` / `height` on `canvas` → `aspect-ratio` | in `canvas`'s list | — | current | core (PM 1163 P1 (a)). HTML §15.4.3: "The width and height attributes map to the aspect-ratio property on canvas elements"; `canvas` is not among the elements whose attributes map to the dimension properties. The mapping lands with the aspect-ratio receiver (§9.8 PF-4). **Today's dimension hint on `canvas` (`presentational.rs:111`–`:114`) is a defect against the spec, removed in F4-3** (Δ6) | a core hint mapping of `canvas`, by PF-4's lander |
| `width` / `height` → `aspect-ratio` (using dimension rules) on `img`, `video`, `input` in the Image Button state | in each element's list | — | current | core; no mapping at this base (B20). One receiver with `canvas`'s (§9.8 PF-4) | core hint mappings, by PF-4's lander |
| the `dir` attribute | a global attribute (§3.2.6) | — | current — and a UA rule by HTML §15.3.5, generated as a compat hint today | core by D-5 — compat-gated today; **moved to core in F4-3, still as a hint** (OQ-2 ruled (i'); Δ4). Its UA-rule position stays `#11-dir-attribute-ua-rule-in-core`'s (list-counter memo rev 3.7 (`f619a19b`) §7 F-2; registered, PM 1148) | a core hint mapping of the global contribution |
| every subject of `UA_CSS` except `tt` (B5), and the attribute tests in its selectors (`input[type=…]`, `bdo[dir=…]`) | each element is defined in §4 (the 77 other subject tags, each found by `webref element html <tag>`; `tt` is not found); `type` is in `input`'s list and `dir` is global | — | current | core | their handlers' rule units (F4-1) |

`HtmlFeatureStatus` records the class and nothing else; "value-dependent" status (`img[border]`) is stated at the
granularity at which a unit exists. A status that has no unit needs no entry: the classification is of UA
defaults, not a conformance checker's table.

**What the re-derivation changed against rev 1.1.** No unit's layer changes. Three things are now stated that were
not: (1) `thead` / `tbody` / `tfoot[bgcolor]` are non-conforming without a §16.2 entry — rev 1.1's row said every
obsolete table attribute was named by §16.2, which was false for these three; (2) *non-conforming* is the default
class, so a unit added later with no evidence is compat without anyone consulting §16.2; (3) `input`'s `width` /
`height` in the Image Button state is a current feature with no mapping, which F4-3 adds.

### §1.4 Origin, specificity and order (scope item 3)

- **UA rules stay UA-origin style rules with selector specificity.** A unit is CSS text parsed as
  `Origin::UserAgent`; its declarations take `importance_layer` 0 (normal) or 3 (important), as today (B10).
- **Hints are author-level, specificity 0, and in their own origin** (rev 2; PM 1163 P4). HTML §15.2 calls them
  "author-level zero-specificity presentational hints"; CSS Cascade 5 §6.5 places them in the author presentational
  hint origin, an independent origin between the user origin and the author origin. In elidex's comparator that is
  one more step of the origin-and-importance key (`importance_layer`, B17): UA normal, **hint**, author normal,
  author important, UA important. Because that key is compared before context, the hint loses to an author
  declaration from any context, which is the correction (B17's defect; Δ5). Against rules in the outermost context
  nothing changes: an author rule of any specificity still wins, and a UA rule still loses. Layers and a user
  origin are absent and stay absent; `revert`'s treatment of the hint origin stays
  `#11-css-wide-revert-keyword`'s. The **hint-origin part** of that slot's facet (list-counter memo rev 3.7
  (`f619a19b`) §7 F-3) moves to this program, since its premise, "no reader can tell today", is false (B17); the
  facet keeps `revert`'s origin rollback (§9.5).
- **Order.** D-9's key. Two rules that could match one element are, at `301eae83`, always two rules with that
  element as subject in the core sheet, or one in the core sheet and one in the legacy sheet (B6, B7) — the first
  pair keeps its sheet order as declared order within the handler, the second keeps core-before-compat. The global
  contribution holds no UA *rule* at `301eae83`, and no equivalence is declared, so steps 1 and 2 of the key decide
  nothing yet. They are fixed now so that the first global rule's lander (`#11-dir-attribute-ua-rule-in-core`, or
  `IBP-ua-display`'s `[hidden]` rule) and the first equivalence's lander (LC-3) pin a tie-break cell instead of
  choosing an order.
- **What is tested** is §5.2's census (the computed result of every unit, in both modes, in a document tree and in
  a shadow tree, at three entries) and §6's order cells.

### §1.5 Reach into shadow trees (scope item 3)

D-8: the lookup is by element identity, and its one tree input is the host kind of a UA shadow tree. Three
consequences, each a row of §5.2:

1. Core units reach shadow trees as they do today (B5) — no change.
2. Compat units reach shadow trees under the compat registry. Today they do not (B7): `<strike>` in a shadow tree
   has no `line-through` in `BrowserCompat`. That cell turns right (Δ1).
3. `:host` rules and rules scoped to a UA shadow tree are units of the host kind's UA shadow sheet (D-11). They
   are reached through the lookup's one tree input, the host kind of the UA shadow tree (D-8): the lookup adds that
   kind's UA shadow sheet units for the elements inside the tree and for the host, and passes the host to the
   matcher so that `:host` compounds can match. They are UA-origin and belong to that shadow tree's context: for an
   element inside the UA shadow tree, its own kind's units and the UA shadow sheet's units compare in one context,
   by specificity and then order (own kind first) — so `:host summary { display: list-item }` beats `summary {
   display: block }` on specificity, as HTML §15.5.5 needs. No such unit exists at `301eae83` (B14); the mechanism
   that applies a UA-origin shadow sheet is CV-details' (E26 D7, "built by CV-details"), and this memo fixes where
   the sheet is declared, that its candidates come through the same lookup, and what input makes them reachable.
   **Named risk for CV-details** (not decided here): a `:host`-*subject* UA rule against the host's own-kind rule
   on one property — CSS Cascade 5 §6.1's context step would let the outer one win; D7's set has no such rule (its
   `:host` compounds are ancestors, not subjects).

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
harness, the benches and most tests use) passes the core registry. The shell passes the compat registry or the
core one (D-7) at its two readers of the policy (B12): `resolve_with_mode`, and the print path's
`build_paged_pipeline`, which hands it to `prepare_print_style` (`crates/css/elidex-style/src/page.rs:207`) where
that takes a hint generator today. The print entry's `preliminary_root` step (`walk.rs:252`) uses the same lookup
as the walk. There is no entry-specific hint logic left to diverge.

The entries do **not** all see the same element states (B18): only the shell pipeline runs the form-control
reconciler that derives `ElementState::DISABLED`. That difference is not a UA-default matter and F-4 does not
change it; the census runs the reconcilers itself at every entry, so that it measures UA defaults and not this
(§5.2), and §9.6 (8) reports it.

### §1.8 New types against existing APIs (R1 Ax1 MIN-1)

Every slice's plan carries its own Layering check (§5.3). This table is the umbrella's: for each new thing, what
exists already, and whether it is reused, moved or replaced. A row that says "one implementation" forbids a second
copy.

| New in this form | Existing API | Decision |
|---|---|---|
| `UaRule`'s text → parsed rules | the CSS parser as `ua_stylesheet` calls it (`crates/css/elidex-style/src/ua.rs:197`) | reused; no selector or declaration type moves into `elidex-plugin` (B3) |
| UA-origin matching | `matches_in_context(entity, dom, host)` (`crates/css/elidex-css/src/selector/mod.rs:49`) | reused, with two inputs it does not have for UA rules today: the equivalence table (D-6) and the UA shadow tree's host (D-8) |
| the registry | `create_html_element_registry` (`crates/core/elidex-plugin/src/lib.rs:81`), connected by `IBP-classify` | extended (global contribution, equivalences, overlays, the status checks); no second registry (I12) |
| `HtmlFeatureStatus`, `layer_of` | `HtmlSpecLevel` (`spec_level.rs:10`) | `HtmlSpecLevel` stays the layer type; the status is added beside it and the trait's `spec_level()` is derived (D-5) |
| the compat gate | `presentational_compat` of `StyleCompatPolicy` (`spec_level.rs:228`) | kept; its two readers pick a registry (B12, D-7) |
| `HintSink` | the generator returns `Vec<elidex_css::Declaration>` (`crates/css/elidex-css/src/declaration.rs:50`), built from `elidex_plugin::CssValue` (`presentational.rs:15`) | the sink takes property name and `CssValue`, both nameable in `elidex-plugin`; the cascade builds the `Declaration`. F4-3b's mechanism |
| the dimension form and the dimension (ignoring zero) form | `push_dimension_attr` (`presentational.rs:196`), `push_nonzero_dimension_attr` (`:214`), `parse_dimension_value` (`:240`), private in `elidex-dom-compat` | **moved to `elidex-plugin`** (F4-3b), one implementation, called by core mappings there and by compat mappings in `elidex-dom-compat` (which already depends on `elidex-plugin`). This is an algorithm crossing compat → core (§4.3's E0 §5 item 5 row) |
| the pixel length form | `parse_attr_f32` (`presentational.rs:548`), private; HTML's "rules for parsing non-negative integers" (§2.3.4.2) | moved to `elidex-plugin` with the other two forms |
| the HTML number parsers those forms call (§2.3.4.2, §2.3.4.4, §2.3.4.5), and the integer parser LC-3's `start` / `value` mappings need | `parse_integer` of `elidex-dom-api`'s `numeric_reflect` module (`numeric_reflect.rs:88`) is above `elidex-plugin` (B21) | **one implementation of each HTML number rule, in a place `elidex-plugin` can reach** (in it or below it). F4-3b's plan decides the place together with the list-counter memo's SQ-1, as one question, and re-points `numeric_reflect` to it so that no second copy stays |
| the cell's table (`ElementFact`) | `ancestor_table` (`table_mutation/mod.rs:621`, private) and the generator's walk (`presentational.rs:673`) | one query in `elidex-ecs` (§1.1); F4-3b re-points both, or its plan states how the two differ (row → table against cell → table) |
| auto directionality (`ElementFact`) | `collect_descendant_text` (`presentational.rs:457`) and `first_strong_direction` of `elidex-bidi` (`lib.rs:63`) | one query in `elidex-ecs` (§1.1); `first_strong_direction` reused |
| the legacy colour parser | `presentational.rs:262`–`:420` | stays in `elidex-dom-compat` (only compat mappings use it), with its three slots (§9.5) |
| element states in rule selectors | `ElementState` and its writers (B18) | read by the matcher as today; no store is added |

---

## §2. Coupled invariants

The axes: **A** cascade position (origin / specificity / order), **B** status → layer, **C** engine mode and
entry, **D** tree (document / author shadow / UA shadow), **E** element identity (namespace, equivalence), **F** the
seam's other users (IBP-classify's facets, E26's template), **G** style-input dependency (invalidation), **H** the
window between slices, **J** element state (who writes it, at which entry). Each pair that intersects, with what
holds at the intersection:

| ID | Pair | Invariant at the intersection | Lands / checked |
|---|---|---|---|
| I1 | A × the split of selector lists (D-2) | For every element, the set of (matched selector, specificity, declarations) UA-origin candidates, and their relative order where two set one property at one specificity, equals the pre-move set. A spec list `a, b { … }` split into two units gives each of `a` and `b` the specificity of its own selector — the value the matcher took before (B10) | F4-1b; census + the order cells of §6 |
| I2 | A × B | A unit's layer never changes its cascade position: a compat UA rule is a UA-origin rule, a compat hint is in the hint origin. Core-before-compat is an order key *within* an origin only | F4-2, F4-3b |
| I3 | A × D | A UA-origin candidate reaches an element the same way in every tree (D-8); a hint already does (B9). The only tree-dependent UA candidates are a UA shadow sheet's, scoped to that tree and selected by the lookup's one tree input, the host kind (D-8, D-11) | F4-1b (core), F4-2 (compat, Δ1); CV-details (the first UA shadow sheet) |
| I4 | B × C | Which units a resolution sees is decided by the registry it was given, and by nothing else: no `EngineMode` or `StyleCompatPolicy` read in `elidex-style` (`git grep -n -E 'EngineMode\|StyleCompatPolicy' -- crates/css/elidex-style` → 0 lines at `301eae83` and at the end state; control `git grep -c 'EngineMode' -- crates/shell/elidex-shell/src/lib.rs` → 7) | every slice |
| I5 | C × entries (D-10) | Every entry of B13 gets every core unit. No argument of any entry can remove one | F4-1b (rules), F4-3b (hints) |
| I6 | C × the mutable mode (B12) | The registry is chosen per resolution. Two resolutions of one DOM under different modes give each mode's result with no state carried on entities from the first (D-15); `engine_mode_gates_presentational_hints` (`tests.rs:925`) stays the cell | F4-2, F4-3 |
| I7 | B × E (equivalence) | An element *x* with a §16.3.3 equivalence to *y* has, in every mode, every unit *y* has in that mode — overlays included (`dir[type]` follows `ul[type]`) — and, where the compat contribution is installed, its own §15 units as well. *x*'s status decides only the layer of *x*'s own units; it never removes a unit of *y*'s. The equivalence is one-way, and it changes UA-origin matching only: an author selector naming *y* does not match *x* (D-6) | LC-3 (first user); F4-1b provides the lookup step and the matcher input, or LC-3 does (§5.3) |
| I8 | D × E (namespace) | The per-element entries and the global contribution are HTML-namespace units: an element outside the HTML namespace gets none of them, in any tree — once Δ3 lands. Until then the one lookup site carries the namespace-blind reach of B11, and no second site tests a namespace for UA defaults. A rule HTML §15 writes for every namespace (§15.3.5's `*\|*`, D-8) is not one of these units and is not forbidden by this row | F4-1c or the slot named in Δ3 |
| I9 | B × D × `tt` | `tt` moves to the compat layer in the slice in which compat units reach shadow trees, and not before (#408's regression: a compat `tt` that did not reach shadow trees) | F4-2 (constraint k1) |
| I10 | A × G | A hint mapping reads exactly its declared dependencies: its key attributes, and its declared facts with the related-element inputs each fact names (§1.1). This holds by structure: the function's input contains nothing else (D-4). An attribute that is no mapping's key, no fact's input and no selector's test is not a UA-default style input of the element | F4-3b |
| I11 | G × overlays | The dependency set of an element is the union, over its handler's, its equivalence target's and its installed overlays' mappings, of their keys **and their facts' related-element inputs** (the `table`'s `cellpadding` for a cell; descendant text for `dir=auto`). Installing the compat contribution adds dependencies and removes none | F4-3b |
| I12 | F × D-1 | One trait, three programs: this program's `UaDefaults`, IBP-classify's element-kind classifications (F4's identity part, F7), E26's template. Each adds a facet; none adds a second registry or a second lookup. `IBP-classify` connects the registry and F4-1 extends it (OQ-3 ruled B, PM 1162; §7). The UA shadow sheet's units come through the same lookup, by its host-kind input (D-8) | §7; F4-1b |
| I13 | F × D-11 | A UA shadow sheet's rules are declared by the host kind and by no sheet file; the E26 "no non-UA writer" check and the LC-2k `list-item` search (§9.2) read the handler modules | CV-details / F4-1, whichever is second |
| I14 | H × D-14 | Between F4-1 and F4-3 old and new forms coexist **by source, never by element**: a given source (core sheet, legacy sheet, hint generator) is wholly in one form in every window. What another program may add to an old form in the window is bounded by three checks of the census, not by a promise (R1 Ax3 MIN-1): a rule added to the core sheet gets a census element (and F4-1b moves it); a rule added to the legacy sheet fails the pinned set (D-16); an arm added to the generator is found by the probe ratchet (§5.2) | §5 |
| I15 | H × the census | Every census cell that is right in the window before a slice is right after it, except the named deltas; a census cell that changes outside Δ1 – Δ6 fails the slice | every slice |
| I16 | A × pseudo-elements | A UA rule whose selector has a pseudo-element is a unit of its originating element's handler and reaches `generate_pseudo_entity` through the same lookup. None exists at `301eae83` (B6); the path is built in F4-1b so the first such rule (a `::marker` rule, or `q`'s `::before`) needs no second route | F4-1b |
| I17 | B × the dead facets | The facets B15 lists have no reader. F4-1a deletes them (OQ-1 ruled (a), PM 1162), so the connected trait has no dead half. Each concern keeps its present home (§8 OQ-1's table), and the Plugin-first defects among those homes are the PM's slots (§9.8) | F4-1a |
| I18 | F × C (classification × mode) | An element kind's classification (`IBP-classify`'s facets) does not vary with the engine mode. The compat install adds UA-default units only: it adds no classification facet to a kind the core registry holds, and a classification query never reads what the install added. So `center` or `font` classifies the same under both registries (R1 Ax3 IMP-5) | an input line to `IBP-classify`'s plan (§9.4); F4-2 (T-CLS) |
| I19 | D-15 × `IBP-classify`'s queries | `IBP-classify`'s queries live in `elidex-ecs` and take no registry, while the registry is a per-resolution resource (D-15). The two agree only for the static core built-ins, which `elidex-ecs` can reach in `elidex-plugin`. A handler registered at run time is then invisible to a registry-less query. Which of the two gives way (the queries take a registry, or a run-time handler declares no classification) is `IBP-classify`'s decision (settled as such by PM 1162, OQ-3 B); F-4 requires only that the UA-default lookup and the classification read one registry content for the built-ins | an input line to `IBP-classify`'s plan (§9.4); F4-1b re-checks at its base |
| I20 | A × D (origin × encapsulation context) | A hint is compared with an author declaration by origin, before context: an author declaration wins from any context (the outer scope, `:host`, `::slotted()`, the style attribute). A hint is compared with a UA declaration by origin too, and wins. Context orders only declarations of one origin (CSS Cascade 5 §6.1, §6.5; D-9) | F4-3a (T-HINT4, T-HINT5) |
| I21 | B × the declaring crate | A unit's layer has one source, its status. The crate that declares a unit is checked against `layer_of(status)` when the core registry is built and when the compat contribution is installed; a mismatch builds no registry (D-5). A deprecation record is accepted only on a `Legacy` unit | F4-1b (core build), F4-2 (install); T-REJ |
| I22 | J × C (state × entry) | A rule unit whose selector tests an element state is census-tested with that state written by its production writer, run at every entry. A state with no production writer is recorded **unreachable**, with a forced-state cell that still pins the unit's declarations (§5.2). No census cell records "does not apply" for a reason that is not a UA default's | F4-0 |

---

## §3. Spec coverage map

Seeded with `.claude/tools/webref coverage-map html 2.1.8 html 15.1 html 15.2 html 15.3.3 html 15.3.4 html 15.3.5
html 15.3.7 html 15.3.8 html 15.3.10 html 15.4.3 html 15.5.5 html 16.1 html 16.2 html 16.3.3 html 3.2.6
css-cascade-5 6.1 css-cascade-5 6.2 css-cascade-5 6.5 selectors-4 15 css-shadow-1 3.2.2 css-shadow-1 3.2.3`, and in
rev 2 `html 3.2.6.4 html 4.8.3 html 15.5.9 css-shadow-1 3.2.1 css-shadow-1 3.2.4`. The Touch
column names the slice; the sites are §1's.

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| WHATWG HTML §2.1.8 Conformance classes | "may be designated … as supporting the suggested default rendering"; "must, while so designated, implement the rules the Rendering section defines" | the designation reading | none — input (DR-4, PM 1152; §0.2) | ✓ (ruled) | no |
| WHATWG HTML §15.1 Introduction | "expected to render an element so that it conveys … the meaning"; *being rendered* | — | none — frame for §15's "expected" | ✗ | no |
| WHATWG HTML §15.2 The CSS user agent style sheet and presentational hints | UA-level rules vs "author-level zero-specificity presentational hints" | rule / hint — the two unit kinds (D-1) | the registry's rule units → UA origin (F4-1b); hint mappings → the hint origin (F4-3a, F4-3b) | ✓ | yes (hints) |
| WHATWG HTML §15.2 The CSS user agent style sheet and presentational hints | the five named mapping forms (pixel length; dimension; dimension ignoring zero; aspect-ratio; aspect-ratio using dimension rules) | one implementation per form (D-4) | the three existing forms, moved to `elidex-plugin` (F4-3b, §1.8); the two aspect-ratio forms have no implementation and land with the `aspect-ratio` property (§9.8 PF-4) | ✗ (three of five; the other two have a named receiver) | yes |
| WHATWG HTML §15.3.3 Flow content | the block rules; `align` hints | per subject (D-2): conforming subjects core, `center` compat; `listing` / `plaintext` / `xmp` have no rule at this base (their own units are compat, and `pre`'s reach them by the equivalence: D-6, F-12) | rule units moved (F4-1b, F4-2); `align` mappings moved (F4-3b) | ✗ (only the rules and hints `UA_CSS`, `LEGACY_UA_CSS` and the generator hold; the section's other rules are `IBP-ua-display`'s, and the hints with no mapping are §9.8 PF-5's) | yes (`align`) |
| WHATWG HTML §15.3.4 Phrasing content | the phrasing rules; `font` hints | per subject: `tt`, `strike`, `big` compat (§4.2); `font` mappings compat; `acronym[title]` has no rule at this base | rule units moved (F4-1b, F4-2); `font` mappings moved (F4-3b) | ✗ (as above) | yes (`font`) |
| WHATWG HTML §15.3.5 Bidirectional text | `[dir]` rules; `bdi`, `bdo`; the ISO-8859-8 block with `*\|*` | the `dir` attribute is generated as a compat hint today (B8); `*\|*` matches every namespace (D-8) | `bdi` / `bdo` units moved (F4-1b); the `dir`-attribute mapping moved to core, still as a hint (F4-3b; OQ-2 ruled (i')); the ISO-8859-8 block has no unit and F-4 lands none | ✗ | yes (`dir`) |
| WHATWG HTML §15.3.7 Lists | the list rules and hints; seven rules name `dir` | the list-counter program's (D-6, D-7 of its memo); `dir`'s own rules are compat units and `ul`'s reach it (D-6 here) | none by F-4 beyond moving `ul, ol` margins / padding, `li`, `ol` (F4-1b); LC-3 / LC-5 write the rest in this form | ✗ | yes (LC's) |
| WHATWG HTML §15.3.8 Tables | table rules; `bgcolor`, `align`, `border`, `cellpadding`, `cellspacing`, `width`, `height`, `valign`, `background` hints | each hint's status by D-5 (§1.3): all non-conforming, `thead` / `tbody` / `tfoot[bgcolor]` without a §16.2 entry | rule units moved (F4-1b); mappings moved as overlays (F4-3b); `cellpadding` through the cell's-table fact (§1.1) | ✗ (the units that exist; the section's hints with no mapping are §9.8 PF-5's) | yes |
| WHATWG HTML §15.3.10 Form controls | form-control rules | per subject | rule units moved (F4-1b) | ✗ (defects of the moved rules are `#11-form-control-ua-rendering-fidelity`'s, moved verbatim) | no |
| WHATWG HTML §15.4.3 Attributes for embedded content and images | `width` / `height` map to the dimension properties on `embed`, `iframe`, `object`, `video`, `input` (Image Button) and, from its dimension attribute source, `img`; to `aspect-ratio` on `canvas`, and (using dimension rules) on `img`, `video`, `input` (Image Button); `img[border]`; `align` / `hspace` / `vspace` | the dimension family core (OQ-2 ruled (i'); PM 1163 P1); `canvas` → `aspect-ratio` only; `border` > 0 non-conforming; `align` / `hspace` / `vspace` non-conforming (§16.2 names each) | the dimension mappings moved to core, `input`'s added, `canvas`'s dimension hint removed (F4-3b; Δ4, Δ6); the aspect-ratio mappings by §9.8 PF-4's lander; `align` / `hspace` / `vspace` have no mapping (§9.8 PF-5) | ✗ | yes |
| WHATWG HTML §15.5.5 The details and summary elements | document form and shadow form of the `summary` rule | two homes (D-11) | none by F-4; CV-details, the document form's lander and F-17 write in this form (§1.6) | ✗ | no |
| WHATWG HTML §16.1 Obsolete but conforming features | "Authors should not specify a border attribute on an img element. If the attribute is present, its value must be the string "0"" | status *obsolete but conforming* → compat (PM 1158) | `HtmlFeatureStatus` (NEW) and its layer function (F4-1b) | ✓ (the one §16.1 feature with a §15 mapping) | yes |
| WHATWG HTML §16.2 Non-conforming features | the obsolete elements and attributes, by name | supporting evidence for status *non-conforming*; not the criterion (D-5, PM 1163 P5) | each unit's status (F4-1b – F4-3b) | ✗ (the features that have a UA default at this base; §1.3) | yes |
| WHATWG HTML §16.3.3 Other elements, attributes and APIs | "must treat *x* elements in a manner equivalent to *y* elements … for purposes of rendering" — `acronym`/`abbr`, `dir`/`ul`, `listing`/`pre`, `plaintext`/`pre`, `xmp`/`pre` | five equivalences | the registry's equivalence table and the UA-origin matcher's input (D-6); none declared by F-4 | ✓ (five sentences; `webref body html other-elements,-attributes-and-apis`) | no |
| WHATWG HTML §3.2.6 Global attributes | attributes every HTML element may have | the global contribution (D-3); positive evidence for *current* (D-5) | the registry's global `UaDefaults` (F4-1b creates it; F4-3b gives it its first member) | ✗ | yes |
| CSS CASCADE 5 §6.1 Cascade Sorting Order | origin and importance; context; specificity; order of appearance | UA normal / UA important; the hint origin; outer vs inner context | the comparator's origin step gains the hint origin (`cascade/mod.rs:93`; F4-3a); the order key of D-9 | ✓ (the steps elidex implements; layers and the user origin are absent and stay absent) | no |
| CSS CASCADE 5 §6.2 Cascading Origins | the user-agent origin | — | rule units enter as `Origin::UserAgent` | ✓ | no |
| CSS CASCADE 5 §6.5 Precedence of Non-CSS Presentational Hints | "a special-purpose author presentational hint origin between the regular user origin and the author origin"; "treated as an independent origin"; part of the author origin for `revert` | HTML defines author-level, zero specificity (§15.2) | hints leave author origin for their own (`cascade/mod.rs:231`; F4-3a; Δ5) | ✗ (the `revert` clause is `#11-css-wide-revert-keyword`'s) | yes |
| CSS Selectors L4 §15 Calculating a selector’s specificity | specificity of a selector; of a selector list's matching member | per selector | D-2's split; I1 | ✓ | no |
| CSS SHADOW 1 §3.2.2 Selecting Shadow Hosts from within a Shadow Tree | the host in shadow-tree context | a UA shadow sheet's `:host` compounds | none by F-4 (CV-details, E26 D7); D-11 fixes the declaring handler | ✗ | no |
| CSS SHADOW 1 §3.2.3 Selecting Into the Light: the :host, :host(), and :host-context() pseudo-classes | `:host`, `:host()` | a UA shadow sheet's `:host` compounds; an author `:host` rule against a hint on the host (I20) | none by F-4 for UA shadow sheets (CV-details); T-HINT4 (F4-3a) | ✗ | no |
| CSS SHADOW 1 §3.2.1 Matching Selectors Against Shadow Trees | a selector's tree context is the tree it is matched against; "Declarations inherit the tree context of the selector that was matched to apply them" | a UA rule is in no shadow tree's own sheets (D-8's reading) | the lookup, in every tree (F4-1b, F4-2) | ✗ | no |
| CSS SHADOW 1 §3.2.4 Selecting Slot-Assigned Content: the ::slotted() pseudo-element | `::slotted()` | an author `::slotted()` rule against a hint on the slotted element (I20) | T-HINT5 (F4-3a) | ✗ | no |
| WHATWG HTML §3.2.6.4 The dir attribute | the directionality; *auto directionality*; *contained text auto directionality* | `dir=auto` | the auto-directionality fact, a query in `elidex-ecs` (F4-3b; §1.1) | ✗ (the moved walk is not the algorithm; its differences are named in F4-3b's plan, §1.1) | yes |
| WHATWG HTML §4.8.3 The img element | "An img element has a dimension attribute source, initially set to the element itself" | the `img` itself, or the source chosen for it | the dimension-attribute-source fact (F4-3b; §1.1, SQ-6) | ✗ | yes |
| WHATWG HTML §15.5.9 The input element as a color well | the hint is on "a single block-level block container child box" | not an element hint mapping (D-4) | none — F-4 has no unit for it | ✗ | no |

**Breadth**: K = 4 specs, M = 27 rows — a multi-PR program by rule (preflight's SPLIT-RECOMMENDED is the
expected verdict for an umbrella); each slice's plan carries its own map. Preflight verifies the HTML and Selectors
rows; its label table has no entry for the two CSS labels `webref coverage-map` emits ("CSS CASCADE 5", "CSS SHADOW
1"), so those seven rows were verified by hand: `webref heading css-cascade-5 6` → §6.1 Cascade Sorting Order, §6.2
Cascading Origins, §6.5 Precedence of Non-CSS Presentational Hints; `webref heading css-shadow-1 3` → §3.2.1,
§3.2.2, §3.2.3, §3.2.4 with the titles above (2026-11-27). CSS Sizing 4 §4.1 (the `aspect-ratio` property) is cited
by §9.8 PF-4 and is not in the map: this program touches no site for it (`webref heading css-sizing-4 4` → §4.1
Preferred Aspect Ratios: the aspect-ratio property).

### §3.1 User-input touch audit

Hint mappings convert author-controlled attribute values into declarations (§15.2's parsers: non-negative
integers, dimension values, legacy colours). F-4 **moves** the conversions: the same functions, called from
mappings instead of from a `match`, with the three named forms now in `elidex-plugin` (§1.8). No parser's accepted
set changes. Two things change which attributes are converted, both ruled: `input`'s `width` / `height` in the
Image Button state gain the dimension mapping that `embed` and its siblings have (Δ4; the same form, no new
parser), and `canvas`'s `width` / `height` lose theirs (Δ6). Each moved mapping is read against its §15 sentence
in F4-3b's plan; a difference is named a defect against the spec there, and is either fixed with a named census
delta or given slot text in that plan (§5.3). The known defects of the moved colour parser keep their slots
(`#11-dom-compat-legacy-color-whitespace-empty-order`, `#11-dom-compat-legacy-color-named-colors`,
`#11-dom-compat-legacy-color-code-points`, cited in `presentational.rs:278`–`:365`). UA rule text is static. A runtime extension's rule text is parsed by the same CSS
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
  properties, with the value given as a pixel length if the dimension was a length, and with the value given as a
  percentage if the dimension was a percentage." (same source; the other four forms are defined beside it).
- HTML §15.2 — "When the text below says that a pair of attributes w and h on an element element map to the
  aspect-ratio property, it means that if element has both attributes w and h, and parsing those attributes' values
  using the rules for parsing non-negative integers doesn't generate an error for either, then the user agent is
  expected to use the parsed integers as a presentational hint for the 'aspect-ratio' property of the form auto w /
  h." (same source).
- HTML §15.4.3 — "The width and height attributes on an img element's dimension attribute source map to the
  dimension properties 'width' and 'height' on the img element respectively. They similarly map to the aspect-ratio
  property (using dimension rules) of the img element." ; "The width and height attributes on embed, iframe,
  object, and video elements, and input elements with a type attribute in the Image Button state and that either
  represents an image or that the user expects will eventually represent an image, map to the dimension properties
  'width' and 'height' on the element respectively." ; "The width and height attributes map to the aspect-ratio
  property (using dimension rules) on img and video elements, and input elements with a type attribute in the Image
  Button state." ; "The width and height attributes map to the aspect-ratio property on canvas elements."
  (`# source: https://html.spec.whatwg.org/multipage/rendering.html#attributes-for-embedded-content-and-images`)
- HTML §15.3.8 — "The table element's cellpadding attribute maps to the pixel length properties 'padding-top',
  'padding-right', 'padding-bottom', and 'padding-left' of any td and th elements that have corresponding cells in
  the table corresponding to the table element." ; "When a table, thead, tbody, tfoot, tr, td, or th element has a
  bgcolor attribute set, the new value is expected to be parsed using the rules for parsing a legacy color value,
  and if that does not return failure, the user agent is expected to treat the attribute as a presentational hint
  setting the element's 'background-color' property to the resulting color."
  (`# source: https://html.spec.whatwg.org/multipage/rendering.html#tables-2`)
- HTML §15.5.9 — "The element, when it generates a CSS box, is expected to use button layout, that has a single
  block-level block container child box, which is expected to have a presentational hint setting the
  'background-color' property to the element's value."
  (`# source: https://html.spec.whatwg.org/multipage/rendering.html#the-input-element-as-a-colour-well`)
- HTML §4.8.3 — "An img element has a dimension attribute source, initially set to the element itself."
  (`# source: https://html.spec.whatwg.org/multipage/embedded-content.html#the-img-element`)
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
  the regular user origin and the author origin. For the purpose of cascading this author presentational hint
  origin is treated as an independent origin; however for the purpose of the revert keyword (but not for the
  revert-layer keyword) it is considered part of the author origin." ; "A document language may define whether
  such a presentational hint enters the cascade as UA-origin or author-origin; if so, the UA must behave
  accordingly." (`# source: https://drafts.csswg.org/css-cascade-5/#preshint`)
- CSS Cascade 5 §6.1 — "When comparing two declarations that are sourced from different encapsulation contexts,
  then for normal rules the declaration from the outer context wins, and for important rules the declaration from
  the inner context wins." ; "Each declaration has the same specificity as the style rule it appears in." The
  section lists its criteria "in descending order of precedence": Origin and Importance, then Context, then
  Element-Attached Styles, Layers, Specificity, Order of Appearance.
  (`# source: https://drafts.csswg.org/css-cascade-5/#cascade-sort`)
- CSS Shadow 1 §3.2.1 — "When a selector is matched against a tree, its tree context is the root of the root
  elements passed to the algorithm. If the tree context is a shadow root, that selector is being matched in the
  context of a shadow tree." ; "Declarations inherit the tree context of the selector that was matched to apply
  them." (`# source: https://drafts.csswg.org/css-shadow-1/#selectors-data-model`)
- HTML §15.3.5 — the second sheet ("When the document's character encoding is ISO-8859-8, the following rules are
  additionally expected to apply") ends its first selector list with `[dir=ltr i], [dir=rtl i], [dir=auto i], *|*`.
  (`# source: https://html.spec.whatwg.org/multipage/rendering.html#bidi-rendering`)

---

## §4. E0's gate and #408 on the new classification (scope item 4)

### §4.1 E0

E0's decision has three parts; each maps as follows.

| E0 (as amended by PM 1152) | In this form |
|---|---|
| One engine-wide `EngineMode`; `StyleCompatPolicy` derived from it in parallel to the Web-API policy (§1a; A0 §5's E0 row) | unchanged |
| One boolean, `presentational_compat()`, gating "the legacy UA sheet + the legacy hints" together (§1a `:59`–`:63`; §6 Q1) | unchanged in shape: one boolean gates **whether the compat contribution is installed** (D-7). What it covers is every unit D-5 classes `Legacy`: obsolete elements' handlers and obsolete-feature overlays, rules and hints alike. No mode splits them, so the boolean does not grow |
| The shell consults it at every resolve seam through one dispatcher, `resolve_with_mode` (§1c); `elidex-style` stays mode-agnostic (§2 Axis 1); the compat algorithm stays in `elidex-dom-compat` (§5 item 5) | the policy has two readers today, the dispatcher and the print path's `build_paged_pipeline` (B12); each picks a registry (D-7), and nothing else reads the policy. `elidex-style` is mode-agnostic in a stronger sense: it has no compat-shaped parameter at all (I4). The compat units stay in `elidex-dom-compat`; the three named mapping forms, which core mappings now also use, move to `elidex-plugin` (§1.8) |

### §4.2 #408

#408 split the UA rules by element conformance — conforming elements' rules in the core sheet, §16.2-obsolete
elements' in the compat sheet — with `tt` kept in core for reach, and (by the list-counter program's D-6) `dir` as a
second exception on HTML §16.3.3's ground. In this form:

- **The criterion becomes D-5's function**, and reaches what #408 could not: hints (option B), and obsolete
  *attributes* of conforming elements (a per-tag split cannot say `li` is current and `li[type]` is not).
- **`dir` is not an exception** (rev 2; PM 1163 P2). `dir` is classified by its status like every element: it is
  non-conforming, so the rules §15 writes with `dir` as subject are compat units. `dir`'s core rendering does not
  come from an exception to that classification. It comes from a different fact, HTML §16.3.3's equivalence, which
  gives `dir` every unit `ul` has, in `ul`'s layers (D-6). The outcome the list-counter program ratified, `dir`
  renders as `ul` does in every mode, is unchanged; §4.4 is the amendment record for the text that called it an
  exception.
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
| §5 item 5 (`:195`) | "Compat algorithm stays in `elidex-dom-compat`; crate boundaries / no impl moved" | **amends.** Units cross the boundary in both directions, and so does one algorithm. `tt`'s rule moves from the core sheet into `elidex-dom-compat` (§4.2; F4-2). The conforming `width` / `height` mappings and the `dir`-attribute mapping move out of `elidex-dom-compat` into core handlers (OQ-2 (i'); F4-3b). **The shared conversions those core mappings call move with them, compat → core**: `push_dimension_attr`, `push_nonzero_dimension_attr`, `parse_dimension_value` and the pixel-length parser leave `elidex-dom-compat` for `elidex-plugin`, where compat mappings call them too (§1.8; R1 Ax1 IMP-1). The `dir=auto` walk moves to `elidex-ecs` (§1.1). What stays in `elidex-dom-compat` is what only compat units use: the legacy colour parser, the `font` and `align` conversions, and the compat units themselves. This is the first record's item (d) clause "stops holding for that conversion", now F4-3b's | F4-2, F4-3b |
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
(`:28`–`:35`, the trait) and §7.6 (`:181`–`:185`: `HtmlSpecLevel` stays the layer type and keeps its three values;
the per-feature status is added beside it, with the rule that `Html5` / `Legacy` follow from the status and
`Deprecated` from a deprecation record under §7.7's criterion — D-5; the three-layer SSoT of 01 §1.2 and 07 §7.6 is
not changed, PM 1163 P3), in F4-1b; `docs/architecture/core.md:5` and the `css.md` / `dom.md` descriptions of the
UA sheets
and the compat crate, in the slice that changes each.

### §4.4 Amendment record — the list-counter memo's "second exception" text (PM 1163 P2)

**Amendment record — `docs/plans/2026-11-list-counter-ua-rule-and-hints.md` (the list-counter memo, rev 3.7, on
origin/main at `703737ef`), D-6 and its §9 line.** *Decision*: **PM 1163** (2026-11-27), P2. The PM approves it,
because the text amended is plan design text ratified through plan-review and PM 1146 / PM 1148, not the user's
text; the user's rulings (PM 1152 / PM 1153 / PM 1158) fixed the outcome, which this record keeps. *Idiom*:
recorded, not edited — the list-counter memo is not touched; this paragraph and the PM decision are the record, and
the ledger pointer is the PM's / pmo's to apply.

| Passage (at `703737ef`) | Says | After this record |
|---|---|---|
| D-6, `:232`–`:235` | "**`dir` resets with them, in the same sheet** (`ol, ul, menu, dir`): *rung 1*, HTML §16.3.3's "must" — a requirement outside §15, so no designation reading touches it — gives `dir` every rendering rule `ul` has, in the sheet and the modes in which `ul` has it (§4.3). For #408's status criterion that is a second exception beside `tt`, on a rung-1 ground (`tt`'s is reach)." | **The outcome is unchanged**: `dir` has every rendering rule `ul` has, in the layers and the modes in which `ul` has it; `dir`'s rendering is core. **The expression changes.** `dir` is not written into `ul`'s rules and is not an exception to a status criterion. The registry's equivalence `dir → ul` (D-6 of this memo) carries `ul`'s units to `dir`, `counter-reset: list-item` among them, and the rule's selector stays the spec's `ol, ul, menu`. The last sentence ("a second exception beside `tt`") is withdrawn: this memo's classification has no exception list, `tt` is compat by its status (§4.2), and `dir`'s own §15 rules are compat units by its status |
| §9, the "kept as written" list, `:1955` | "#408's criterion, with `dir` as its second exception (D-6) and extended to hints by B" | amends: #408's criterion is kept **as D-5's status function**, extended to hints by B, **with no exception**. `dir`'s rendering is core by the equivalence, not by an exception |

The same statement is restated in that memo at `:533` (§1.7's #408 row: "a **second exception** … LC-3 … adds `dir`
to them"), `:944`–`:946` (§4.3: "each `dir` rule lands beside the `ul` rule it mirrors … as a second exception
beside `tt`"), `:1247`–`:1248` (§5.3 LC-3: "LC-3 records `dir` as the second exception wherever its base states the
criterion"), `:1987`–`:1988` and `:2030` (its F-4 input line (4)). Each reads with this record. For LC-3 that means:
it declares the equivalence and writes no `dir` selector into `ul`'s rules; it records no "second exception" in a
comment, because F4-1b and F4-2 will have rewritten the passages that stated the criterion (§4.3); and its D-6
invariant ("the rule's text, layer and modes do not change with the form") holds as written. Input line (4)'s claim
that a per-tag status classification "cannot express" `dir`'s layer is answered by D-6: the status classifies
`dir`'s own units, and the equivalence, a separate fact, expresses the rest.

**No cell outcome for `dir` changes** (PM 1163's condition); §9.6 (2) checks each cell.

---

## §5. Slices

### §5.1 The set

| Slice | What lands | Decisions | Deletes | Gate |
|---|---|---|---|---|
| **F4-0** | The census (tests only): the computed result of every existing UA default, pinned, with each state-dependent unit tested through its state's production writer or recorded unreachable; the probe ratchet over the hint generator; the pinned rule set of the legacy sheet (§5.2, §6.1) | D-12, D-16 | — | this memo's approval (it proceeds now, independent of `IBP-classify`: OQ-3 B, PM 1162) |
| **F4-1a** | The trait without its dead half: the facets with no reader are deleted (OQ-1 (a)) | D-14 | the plugin `CssRule`, `default_style` and its two values; the dead facets `create_element` / `ElementData`, `parse_behavior` / `ParseBehavior`, `accessibility_role` / `AccessibilityRole` and the plugin `Attributes` alias; the six sample handlers' sample bodies | F4-0; **`IBP-classify` landed** (OQ-3 ruled B, PM 1162; k7) |
| **F4-1b** | The seam's UA-default shape for rules (`UaDefaults`, `UaRule`, `HtmlFeatureStatus`, `layer_of` and the core build's status check — all (NEW)), added to the element registry `IBP-classify` connected, with the registry's global contribution; core handlers for every element `UA_CSS` names, with its rules as their units; the cascade and the pseudo path read UA-origin candidates from the registry, in every tree. Types, built-ins, the reader and the deletion land in **one PR** | D-1, D-2, D-3, D-5, D-8 (the tree half), D-9 (rules), D-10 (rules), D-15 | `UA_CSS`, `ua_stylesheet` | F4-1a |
| **F4-1c** | The namespace key (Δ3), if the census allows it | D-8 (the namespace half) | — | F4-1b |
| **F4-2** | The compat install: `elidex-dom-compat` declares compat handlers (`strike`, `big`, `center`, `tt`) and the install function (NEW) with its status check; the deprecation record (NEW; population empty); the shell's two policy readers pass a registry; compat units reach shadow trees (Δ1); `tt` moves (Δ2) | D-5 (install check, `Deprecated`), D-7, D-8 (compat), §4.2 | `LEGACY_UA_CSS`, `legacy_ua_stylesheet`; the `extra_ua_sheets` parameter | F4-1b |
| **F4-3a** | The hint origin (Δ5): hints leave author origin for the author presentational hint origin, compared before context | D-9 (hints) | — | F4-2 in the program's order. Its only code predecessor is F4-0 (§9.6 (6)) |
| **F4-3b** | Hint mappings: `HintMapping`, `HintDep`, `ElementFact`, `HintInput`, the hint sink (NEW); the three existing named forms moved to `elidex-plugin`; the fact queries in `elidex-ecs`; every arm of the generator as a mapping on its element (overlays for obsolete attributes of current elements, the `font` handler); the current-status family moved to **core** (OQ-2 ruled (i'), PM 1162, as restated by PM 1163 P1; Δ4): `width` / `height` on `embed`, `iframe`, `object`, `video` and (new) `input` in the Image Button state, on `img` from its dimension attribute source, and the `dir` attribute as a core mapping of the global contribution; `canvas`'s dimension hint removed (Δ6); the cascade calls mappings through the lookup | D-4, D-5, D-10 (hints), D-14 | `get_presentational_hints`; the `hint_generator` parameter; both `no_hints` | F4-3a |

**The division is this memo's decision, not each plan's option** (R1 Ax3 IMP-6). Rev 1 had F4-1 as one node that
"may" be divided. F4-1 spans the trait's other users (axis F), the cascade position and the selector-list split
(A), the trees (D) and the namespace (E), and it absorbed OQ-1's deletion; that is not one terminal slice. It is
three PRs, each a narrowly scoped slice under this umbrella with its own plan-memo and `/elidex-plan-review`, which
is where CLAUDE.md *Edge-dense work*'s recursion ends (`.claude/skills/elidex-plan-review/SKILL.md`, "When to
invoke"). F4-1a touches axis F only. F4-1b is the move of the rules. F4-1c is one outcome delta on axis E. F4-3 is
divided the same way, by delta: F4-3a is the cascade-origin axis PM 1163 P4 adds, and F4-3b the mappings. Below
and above, "F4-1" and "F4-3" without a letter name the node, that is, all of its nested PRs.

**No dead window between nested PRs** (R1 Ax3 MIN-2). Every nested PR lands a type together with its reader.
F4-1b is not divided into "types and built-ins" and "the reader": that division would leave types and handlers on
main that nothing reads, for an unbounded time, and would put the core sheet's rules in two forms at once (I14).
F4-1b's size is the number of rule units; the move is mechanical and its equality test proves it (§5.3). The
equivalence table and the matcher's input for it (D-6) land in F4-1b only if its plan can land them without dead
code (no equivalence is declared by F-4); otherwise they land with LC-3, their first user. After F4-3b the
program's own work is done; LC-3 follows (§9.2).

### §5.2 Why this order: the window table

**The census (F4-0).** Population, defined by the property under test — "every UA default elidex applies" — not by
a list of known cases:

- **Rule units.** For every selector of every rule in the parsed core and legacy sheets, one element that satisfies
  its subject compound (tag, required attributes and states) — derived mechanically from the parsed sheets.
- **States** (R1 Ax2 IMP-1, IMP-2; I22). For each element state a selector tests, the census names the state's
  **production writer** and runs it at **every entry** before resolving, so that the entries are compared on UA
  defaults and not on who ran a reconciler. For `:disabled` that is the form-control reconciler
  (`elidex_form::init_form_controls`), which only the shell pipeline runs by itself (B18); for `:link` it is the
  walk's own step (`set_link_state`). A state with no production writer at the base is recorded **unreachable**,
  with the command that shows it. Today that is `:visited` (B18): the `a:visited` unit cannot apply through any
  entry. An unreachable unit gets two things in place of a production cell. A *forced-state cell*: the test writes
  the state component directly and pins the unit's declarations, so deleting `a:visited` still fails the census.
  And a *pinned unreachable list*: the test asserts that, with every production writer run, no census element has
  the state; when a writer appears that assertion fails, and the unit then gets a production cell.
- **Hint arms.** For every arm of the hint generator (B8), the element with its key attribute at a valid value, at
  zero, at an unparsable value and absent; and the related-element cases (`cellpadding` on the cell's `table`,
  including a cell of a table nested in a `table[cellpadding]`; `dir=auto` over descendant text). The generator is
  a `match`, so these cells are listed by reading.
- **The probe ratchet for hints** (R1 Ax3 IMP-3). In rev 1 the ratchet could not see a new generator arm until
  F4-3 gave mappings declared keys, and under Order B that window is long. F4-0 closes it with a probe of the
  generator's behaviour. The vocabulary is every string literal in
  `crates/dom/elidex-dom-compat/src/presentational.rs`, read by the test from the source file and used both as tag
  names and as attribute names. For each (tag, attribute) pair the test calls the generator on an element of that
  tag with the attribute at a probe value — placed on the element, and on each of its four nearest ancestors (the
  generator's deepest walk, `:673`) — and compares the output with the attribute absent. A pair whose output
  differs must have a census cell. A generator arm added in the window therefore fails F4-0's test until its cell
  is added. Stated blind spots: an arm whose tag or attribute name is not a literal in that file, and a read of
  something other than an attribute of the element or those ancestors (today only `dir=auto`'s descendant text,
  which has its listed cells). From F4-3b on, the population is derived from the mappings' declared dependencies,
  facts' related-element inputs included.
- **The pinned legacy rule set** (D-16). The legacy sheet's parsed rules are pinned at F4-0. A rule added to
  `LEGACY_UA_CSS` fails the census unless a unit of F-4's form carries it.
- **A negative population**: an unknown HTML tag; and a foreign-namespace element whose local name is one a rule
  names (the Δ3 measurement).
- Each of the above in the document tree and inside an author shadow tree. For hints, also on a shadow host with a
  `:host` rule and on a slotted element with a `::slotted()` rule setting the hinted property (Δ5's cells).
- Under `BrowserCompat` and `BrowserCore` through the shell's `re_render`, through `resolve_styles`, and through the
  print entry.

Recorded per cell: the `ComputedStyle` fields that any UA default's declarations write (the property set is derived
from the units, not listed). The artifact is a committed snapshot. **Ratchet**: the test fails when a rule selector
has no census element, when a probe pair has no cell, or when the legacy sheet's rule set differs from the pinned
one — so a program that adds a UA default between F4-0 and F4-3b adds its cell in the same change. From F4-1b on
the rule population is derived from the registry, and from F4-3b on the hint population is. **Negative controls**,
shown in F4-0's PR: deleting one rule of `UA_CSS`, deleting `a:visited` (the forced-state cell), deleting one arm of
the generator, adding one arm to the generator, and adding one rule to `LEGACY_UA_CSS` each fail the census.

**Windows.** W0 = `301eae83` with the census; W1 – W3 = after F4-1 (all of a – c), F4-2, F4-3 (a and b). "right" /
"wrong" are against the spec value; "carved" is the recorded carve (§0.1).

| # | Cell | W0 | W1 | W2 | W3 |
|---|---|---|---|---|---|
| c1 | a core rule's result (document tree; every mode; every entry, with the state writers run) | right | right | right | right |
| c2 | a core rule's result inside an author shadow tree | right | right | right | right |
| c3 | `strike` / `big` / `center` rule, document tree, `BrowserCompat` | right | right | right | right |
| c4 | the same, `BrowserCore` / `App` and the `resolve_styles` entry | carved | carved | carved | carved |
| c5 | `strike` / `big` / `center` rule **inside a shadow tree**, `BrowserCompat` | wrong (B7) | wrong | **right (Δ1)** | right |
| c6 | `tt` monospace, `BrowserCompat`, document tree and shadow tree | right | right | right (k1) | right |
| c7 | `tt` monospace, `BrowserCore` / `App` and the `resolve_styles` entry | right | right | **carved (Δ2)** | carved |
| c8 | an obsolete-attribute hint (`table[bgcolor]`, `tbody[bgcolor]`, `td[align]`, `img[border]`, `font[color]`, …), `BrowserCompat`, any tree | right | right | right | right |
| c9 | the same, `BrowserCore` / `App` and `resolve_styles` | carved | carved | carved | carved |
| c10 | `width` / `height` on `img` / `video` / `embed` / `object` / `iframe`, `BrowserCompat` | right | right | right | right |
| c11 | the same, `BrowserCore` / `App` and `resolve_styles` | wrong (list-counter memo's N-6) | wrong | wrong | **right (Δ4)** (OQ-2 ruled (i'); F4-3b derives the cells, §5.3) |
| c11i | `width` / `height` on `input` in the Image Button state, every mode | wrong (no mapping exists) | wrong | wrong | **right (Δ4)** |
| c11c | `canvas`'s computed `width` / `height` from its attributes | `BrowserCompat`: wrong (a dimension hint the spec does not give, B22). Core modes: right (no hint) | same | same | **right in every mode (Δ6)**: no dimension hint |
| c11u | `canvas`'s used size, with `width` / `height` attributes and no author size | `BrowserCompat`: the attributes' size (the right size, reached through the wrong hint). Core modes: what layout gives a `canvas` without the hint — F4-0 measures it | same | same | **must not turn wrong (k9)** |
| c11a | `aspect-ratio` from `width` / `height` on `canvas`, `img`, `video`, `input` (Image Button) | wrong in every mode (no property, B20) | wrong | wrong | wrong — right when §9.8 PF-4's receiver lands. Wrong before and after: not a hazard of this program |
| c12 | the `dir` attribute's `direction`, `BrowserCompat` | right value (as a hint, not a UA rule) | same | same | same |
| c13 | the same, `BrowserCore` / `App` and `resolve_styles` | wrong (N-7) | wrong | wrong | **right value (Δ4)**, still as a hint, not a UA rule. The UA-rule position stays `#11-dir-attribute-ua-rule-in-core`'s |
| c14 | list numbering from `start` / `reversed` / `value` (the bake; every mode) | as the list-counter memo's tables have it | unchanged | unchanged | unchanged |
| c15 | a foreign-namespace element whose local name an HTML rule names | gets the HTML rule (B11) — wrong by HTML §15's `@namespace` | **Δ3**: no HTML rule, if the census shows no cell right at W0 turning wrong; else unchanged | as W1 | as W1 |
| c16 | two UA-origin rules setting one property on one element at one specificity (the order cells of §6.2) | winner by sheet order | same winner | same | same |
| c17 | an author rule of specificity 0 (`*`) in the outermost context against a hint; an inline style against a hint; a UA rule against a hint | author wins; inline wins; hint wins | same | same | same |
| c18 | a shadow tree's `:host` rule against a hint on the host (`<div align=center>` as a shadow host, `:host { text-align: left }`), `BrowserCompat` | **wrong**: `center`, the hint wins (B17) | wrong | wrong | **right (Δ5)**: `left` |
| c19 | a `::slotted()` rule against a hint on the slotted element (`<table bgcolor=red slot=s>`, `::slotted(table) { background-color: blue }`), `BrowserCompat` | **wrong**: red | wrong | wrong | **right (Δ5)**: blue |
| c20 | `a:visited`'s declarations | **unreachable** in every mode and entry (B18); the forced-state cell holds them | unreachable | unreachable | unreachable |
| c21 | `input:disabled` and its siblings, at each entry with the reconciler run | right | right | right | right |

**The deltas.** Δ1 (c5) and Δ3 (c15) turn wrong cells right. Δ2 (c7) grows the recorded carve by `tt` in
non-production modes (§4.2; ruled inside PM 1152's carve, PM 1162). Δ4 (c11, c11i, c13) turns wrong cells right at
W3 (OQ-2 ruled (i'), PM 1162; PM 1163 P1). Δ5 (c18, c19) turns wrong cells right at W3 (PM 1163 P4). Δ6 (c11c)
turns a wrong cell right at W3 (PM 1163 P1), under k9. No cell that is right in a window is wrong in the next.

**Δ3's rule.** D-8's key includes the namespace at rung 1. Whether F4-1c applies the restriction is decided by the
census, not by preference: F4-0 records c15's cells. If none of them is right at W0 for a reason the restriction
removes (for instance a foreign element whose own language asks for the very declaration the HTML rule happens to
give it), F4-1c lands the restriction and the cells turn right; the PR also records, on
`#11-html-element-type-tests-without-namespace` (L3's slot, ledger `project_open-defer-slots.md:1703`), that the
UA-default lookup is no longer one of its sites (R1 Ax5 MIN-4; the PM's / pmo's to apply). If some are, the
restriction lands with whatever supplies those elements' own defaults, the one lookup site carries the pointer to
that slot (list-counter memo rev 3.7 (`f619a19b`) §7 F-14) until then, and LC-3's W-NS cell is pinned by LC-3 on
that same site (§9.2). In both cases there is one site.

**Constraints** (each a cell that another order would turn wrong, or a code predecessor):

- **k1** — `tt` moves to compat in the slice in which compat units reach shadow trees (c6 would turn wrong in a
  shadow tree otherwise: #408's regression). Both are F4-2.
- **k2** — the legacy sheet is deleted in the slice that installs the compat handlers (c3).
- **k3** — the census precedes the first move (D-12).
- **k4** — the registry's UA-default shape (F4-1b) precedes the install onto it (F4-2), which precedes overlays
  carrying hints (F4-3b): code predecessors.
- **k5** — the generator is deleted in the slice that lands the last mapping (c8; I14: a source is wholly in one
  form).
- **k6** — F4-3b precedes LC-3 (the list-counter program's gate, PM 1153); F4-1 alone does not unblock it, because
  LC-3's hints need mappings (F4-3b) and its `dir[type]` overlay needs the install (F4-2). Through k7, LC-3 – LC-6
  therefore also wait for `IBP-classify`, and through it for E3 / E31 (§7.3, status §7.5).
- **k7** — `IBP-classify` precedes F4-1 (OQ-3 ruled B, PM 1162). This is a program order, not a cell: `IBP-classify`
  connects the seam (IBP `:1365`, `:1200`, kept), and F4-1 extends the registry it lands. F4-0 is not gated by k7.
- **k8** — from F4-0 until F4-2, no compat rule is added to `LEGACY_UA_CSS` alone (D-16; PM 1163 P6). A compat rule
  that only the old sheet holds does not reach shadow trees (c5's defect, and for an element that had a core rule
  before, #408's regression). This binds other programs in the window, `IBP-ua-display` among them (§7.3); the
  pinned set enforces it.
- **k9** — `canvas`'s dimension hint is removed in F4-3b (PM 1163 P1), and c11u must not turn wrong. The core modes
  have no hint today, so F4-0's c11u cells there are the measurement of "`canvas` without the hint". If they show
  the bitmap's size (HTML §4.12.5: "The natural dimensions of the canvas element when it represents embedded
  content are equal to the dimensions of the element's bitmap"), the removal changes only c11c. If they do not —
  B22 suggests layout knows no `canvas` size before the first draw; the natural size of replaced elements is IBP's
  F14, `IBP-layout`'s — then removing the hint would turn the right `BrowserCompat` size wrong. F4-3b's plan then
  brings the order of the removal against `canvas`'s natural size to the PM before code (§9.6 (5)); it does not
  pick one.
- **k10** — F4-3a precedes F4-3b: the hint origin is fixed before the mappings move onto it, so F4-3b's cells
  (those `IBP-layout` would have derived among them, §5.3) are derived once, against the final cascade.

### §5.3 Obligations per slice (requirements; mechanism is each plan's)

- **Every slice**: its plan re-greps B1 – B22 at its base; runs the census before and after; states its deltas
  against Δ1 – Δ6; carries the ECS-native and Layering check sections, the latter against §1.8's table; names the
  other programs' UA defaults landed since `301eae83` (the ratchet makes them visible) and moves them with their
  source. **Docstrings** (R1 Ax4 MIN-5): every new type and function that implements spec text carries a rustdoc
  citation of the section it implements, with the number and title checked by `webref` in that plan, and states the
  step's condition of application where it has one (CLAUDE.md *Spec citation*). Where elidex's behaviour differs
  from the cited text, the docstring names the difference as a defect against the spec.
- **F4-0**: a new test module — `crates/shell/elidex-shell/src/tests.rs` is 1081 lines and is not edited (a slice
  that must edit it splits it first, as a standalone prerequisite, on its engine-mode seam at `:925`); the snapshot's
  format and location; the state writers run at each entry and the unreachable list (§5.2); the probe ratchet and
  its vocabulary; the pinned legacy rule set; the five negative controls; c15's measurement and the proposed outcome
  of Δ3's rule; c11u's measurement (k9).
- **F4-1a**: its base is `IBP-classify`'s landing (k7). The three dead facets and the `Attributes` alias are
  deleted (OQ-1 (a)), after a re-grep at its base of each concern's home in §8 OQ-1's table, so that the table
  holds at the deletion. `default_style` and the plugin `CssRule` go with them (nothing reads them, B1 – B3). Design
  doc 07 §7.2.
- **F4-1b**: it extends `IBP-classify`'s registry with D-3, D-5's checks, D-6, D-7, D-8 and D-15 as far as
  `IBP-classify`'s plan took them as input lines (§9.4). Where that plan shaped the registry otherwise, F4-1b's
  plan states the reshape and its cells. It re-asks SQ-3 and I19 against the landed classification readers.
  `handlers/html/` (NEW) as modules by §15 subsection; the equality proof for I1 (the parsed units, flattened to
  one selector per rule in D-9's order, against the parsed `UA_CSS` flattened the same way — as a test in the PR,
  deleted with `UA_CSS` in the same PR; the census is what stays); the core build's status check with its T-REJ
  cell; the migration of `ua.rs`'s tests (`:237`–`:435`) onto registry assertions; the lookup cost measured with
  the existing bench (`crates/css/elidex-style/benches/style_resolve.rs`) before and after, as a regression guard;
  design doc 07 §7.6 (§4.3). It adds the equivalence table and the matcher's input with no member **only if** its
  plan can land them without dead code — otherwise they land with LC-3 (D-6), and F4-1b's plan says which. It
  states how the lookup takes its tree input (D-8) so that CV-details' units are reachable, without building a UA
  shadow tree.
- **F4-1c**: Δ3's rule applied to F4-0's c15 cells; the record on L3's slot (§5.2).
- **F4-2**: the install function's contract (idempotent; adds, never removes — I11; rejects an overlay for a tag
  with no core entry unless it is a compat handler; rejects a unit whose status maps to core, and a deprecation
  record on such a unit — I21); the deprecation record's shape and the test that pins its empty population (D-5);
  which registry each of B13's production calls passes, the print path's reader included (B12);
  `crates/css/elidex-style/src/tests/shadow_compat.rs`'s extra-sheet tests rewritten against a test overlay; c5 – c7
  as tests; T-CLS (I18); the shell comments and `StyleCompatPolicy` rustdoc of §4.3; what `elidex-navigation` uses of
  `elidex-dom-compat` (§9.7 SQ-4).
- **F4-3a**: the origin axis, mapped (PM 1163 P4): where the hint origin sits in the comparator's origin step
  (B17), for normal declarations only; every pair (hint × UA normal, UA important, author normal in each of the
  three contexts, author important, the style attribute) as a cell, with T-HINT1 – T-HINT5; the census cells of
  c17 – c19 before and after; the record that the hint-origin part of `#11-css-wide-revert-keyword`'s facet is
  discharged here (§9.9).
- **F4-3b**: each mapping's declared dependencies and status, with its evidence (§1.3); the fact queries in
  `elidex-ecs` and what each reads (§1.1), including the differences of the moved `dir=auto` walk from HTML
  §3.2.6.4; the three moved forms and which mappings use each, and the one home of the HTML number parsers,
  decided with the list-counter memo's SQ-1 (§1.8); T-DEP and T-FACT; the census ratchet switched to declared
  dependencies; `crates/dom/elidex-dom-compat/src/tests.rs` (790 lines) migrated. **Each moved mapping is read
  against its §15 sentence**; a difference is a defect against the spec, fixed there with a named census delta or
  given slot text in that plan. That covers the two items of `presentational.rs:7`–`:10`'s "Phase 4 TODO", which
  the deletion of the file's generator would otherwise erase (R1 Ax3 IMP-2): (1) "`<font size="+2">` relative sizes
  (needs parent reference in cascade)" is **stale** — `push_font_attrs` already applies a signed value relative to
  3 (`:645`–`:665`), which is what HTML §15.3.4's rules for parsing a legacy font size do (steps 5 and 9), and they
  need no parent; the plan checks the remaining steps (digit collection, clamping) and deletes the comment; (2)
  "`cellpadding` nested table propagation" names no defect — the plan derives the nested cell (a cell of a table
  nested in a `table[cellpadding]` takes its own table's attribute, by §15.3.8's "the table corresponding to the
  table element") against the cell's-table fact, and either pins it right or names the defect. For OQ-2 (i') (PM
  1162, PM 1163 P1), the plan **derives the expected cells** of the family moving to core: c11, c11i and c13 in
  every mode and entry, c11c and c11u for `canvas` (k9), and the exposures `IBP-layout`'s cell test would have
  derived. Its inputs are `IBP-layout`'s dimension-hint input (list-counter memo rev 3.7 (`f619a19b`) §1.9, §9 item
  (d)) and the input of `#11-dir-attribute-ua-rule-in-core` (that memo's §7 F-2; SQ-5). Under IBP §0.6 item 7, a
  cell is evaluated under elidex's current cascade (IBP `:886`–`:887`), so the core-mode cascade change for
  `iframe[width]` and its siblings is stated as cells there, before code. It also takes the first record's item
  (d) amendments (E0 §3.1, §5 item 5; `convert.rs:461`, `:467`; design docs `15` §15.3 and `29` §29.5; the crate
  doc's hint list, `crates/dom/elidex-dom-compat/src/lib.rs:16`–`:18`).

---

## §6. Test and cell plan (input to the slices)

### §6.1 The census

§5.2. It is the program's main instrument: a slice is correct when the census changes only by its named deltas.

### §6.2 Cells the census does not give

| Cell | Markup / setup | Expectation | Slice |
|---|---|---|---|
| T-ORD1 | an element matched by two core units setting one property at equal specificity (found by a search over the registry; if none exists, a test-only handler) | the later-declared unit wins, in every tree | F4-1b |
| T-ORD2 | a core unit and a compat overlay unit on one element, one property, equal specificity (test overlay) | the overlay's wins (core before compat) | F4-2 |
| T-ORD3 | the global contribution and an element's own unit, one property, equal specificity (test units) | the element's own wins (D-9 step 2) | F4-1b |
| T-ORD4 | an equivalence *x → y* (test kinds), a unit of *y* and a unit of *x*, one property, equal specificity | *x*'s own wins on an *x* element (D-9 step 1); the *y* element is untouched by *x*'s unit | with the equivalence table (F4-1b or LC-3, §5.3) |
| T-SPEC | a subject that matched two selectors of one spec list before the split (`input:not([type=checkbox]):not([type=radio]), textarea` is one such list; `button, input[type=submit], …` another) | each element takes the specificity of its own selector; the census shows no change | F4-1b |
| T-HINT1 | `<table bgcolor=red>` + `* { background-color: blue }` | blue (an author rule of specificity 0 beats a hint) | F4-3a (kept), F4-3b |
| T-HINT2 | `<td align=center style="text-align:left">` | left | F4-3a (kept), F4-3b |
| T-HINT3 | `<table bgcolor=red>` against a UA rule setting `background-color` on `table` (test unit) | red (a hint beats a normal UA declaration) | F4-3a (kept), F4-3b |
| T-HINT4 | `<div align=center>` as a shadow host; its shadow tree's sheet has `:host { text-align: left }`. (PM 1163's example host was `table[bgcolor]`; `table` is not a valid shadow host name — DOM §4.9, enforced at `crates/core/elidex-ecs/src/dom/shadow.rs:134` — so the cell uses a host that can exist) | `left` (an author declaration from the inner context beats a hint; Δ5). At `301eae83`: `center` | F4-3a |
| T-HINT5 | `<table bgcolor=red slot=s>` slotted into a shadow tree whose sheet has `::slotted(table) { background-color: blue }` | blue (Δ5). At `301eae83`: red | F4-3a |
| T-HINT6 | a hint against an important UA declaration on the same property (test unit) | the UA declaration wins (important UA is above every normal origin) | F4-3a |
| T-SH1 | `<strike>` inside an author shadow tree, compat registry | `line-through` (Δ1) | F4-2 |
| T-SH2 | `<tt>` inside an author shadow tree, compat registry / core registry | monospace / the initial family (k1, Δ2) | F4-2 |
| T-SH3 | a hint on an element inside a shadow tree, and on a slotted element | applied, as at W0 | F4-3 |
| T-MODE1 | one DOM, `re_render` under `BrowserCompat` then `BrowserCore` then `BrowserCompat` | each result equals a fresh pipeline's in that mode (I6) | F4-2, F4-3 |
| T-ENTRY | every production call of B13 (the print path's registry choice included, B12), and `resolve_styles` | a core unit applies at each (I5) | F4-1b (rules), F4-3b (hints: the core dimension and `dir` mappings of OQ-2 (i')) |
| T-NS | `<svg>`-namespace element named `a` / `title` / `style`, MathML likewise | per Δ3's rule | F4-0 (measured), F4-1c or the slot |
| T-DEP | change an attribute that is no mapping's key, no declared fact's input and no unit selector's test | the element's UA-default candidates are unchanged (I10) | F4-3b |
| T-FACT | change a declared fact's related-element input: the `table`'s `cellpadding` for a cell (and for a cell of a nested table, the outer table's); a descendant's text under `dir=auto` | the element's hint output follows the input the fact names, and no other element's does (I11) | F4-3b |
| T-REJ | a unit whose subject compound is not its handler's element; an overlay for an unregistered tag; **a unit of non-conforming status among the core built-ins; a unit of *current* status in the compat contribution; a deprecation record on a unit whose status maps to core** | rejected when the registry is built / installed (I21) | F4-1b (subject, core build), F4-2 (install) |
| T-EQ | (LC-3's) `dir` against `ul` under each registry | every property a UA default writes computes equal on the two, overlays included (I7). Under the compat registry a unit whose subject is `dir` (test unit) applies to the `dir` and not to the `ul`. An author rule `ul { … }` does not apply to the `dir` | LC-3 |
| T-CLS | the kind classification of `center` and `font` (and of a current element that has a compat overlay) under the core registry and under the compat registry | equal (I18) | F4-2, against the classification `IBP-classify` landed |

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
  overlays), D-8 (namespace key; one declared tree input) and D-15 then become **input lines to `IBP-classify`'s
  plan**, or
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
- **The window under B (PM 1163 P6; R1 Ax5 IMP-1 (b)).** Rev 1.1 said `IBP-ua-display`'s shadow-tree placement
  seed (IBP `:1586`–`:1587`) "lapses" under both orders. Under B that is true only once F4-2 has landed. If
  `IBP-ua-display` or CV-details lands before F4-2, the old compat sheet still does not reach shadow trees (B7), so
  a compat rule added to it there would repeat #408's regression. Hence D-16 / k8: after F4-0's census, no compat
  rule goes into the old sheet unless it also lands in F-4's form, and the pinned set enforces it. A core rule may
  still be added to `UA_CSS` in the window (it reaches every tree, B5), and F4-1b moves it. **The order of F4-1 /
  F4-2 against `IBP-ua-display` and CV-details is the PM's to sequence** (§9.6 (4)); this memo fixes the constraint
  and names no order.
- **Re-evaluation condition (PM 1162).** If `IBP-classify` (gated on E3 / E31) has **no landing estimate by
  2026-12-16**, the PM reopens OQ-3. §7.5 gives the status (unchanged at rev 2, the same day).

### §7.4 Common to both

- No order makes `IBP-css-machinery` a prerequisite of F-4: the units F-4 moves use only the selector forms that
  parse at `301eae83` (B6). Units that need the attribute `i` flag or `:is()` are written by their own programs.
- CV-details lands `details`' UA shadow sheet in this form if it lands after F4-1b, and in a sheet file of its own
  choosing if before; then F4-1b moves it (D-11) and re-derives E26's §11 D7 check. Either way one lander, one form
  at the end. In this form its `:host` units are reachable through the lookup's host-kind input (D-8).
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

## §8. Open questions for the PM — all ruled (PM 1162, PM 1163); rev 1's options kept as the record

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
  attributes-for-embedded-content-and-images`, HTML §15.4.3).** The dimension family is not rev 1's six: `canvas`
  is not in it.
  The spec maps `width` / `height` to the dimension properties on `embed`, `iframe`, `object`, `video`, `img` (via
  its dimension attribute source) and `input[type=image]`, and "The width and height attributes map to the
  aspect-ratio property on canvas elements". **Ruled (PM 1163 P1): (a).** `canvas` maps `width` / `height` to
  `aspect-ratio`, through the one aspect-ratio receiver, in core (§9.8 PF-4); its present dimension hint
  (`presentational.rs:111`–`:114`) is a defect against the spec and is removed in F4-3b (Δ6, under k9). (i') reads
  "five embedded elements and `img`'s dimension attribute source": `embed`, `iframe`, `object`, `video`, `input` in
  the Image Button state, and `img`. `input`'s mapping does not exist at this base and F4-3b adds it (c11i).
- **OQ-3 — the order against `IBP-classify`** (§7). Not a split of principles this memo can settle: both orders
  are written with what each keeps and overturns in IBP's ratified text, and the PM sequences (PM 1153). Blocks
  F4-1's start (F4-0 is independent of it).
  **Ruled (PM 1162): B, `IBP-classify` first.** The PM's lens: Ideal over pragmatic accepts B (waiting is no
  constraint); the ratified-surface rule counts against A, which would reopen IBP's ratified text; Edge-dense rejects
  A; One issue, one way is neutral. F4-0 proceeds now. F4-1 starts after `IBP-classify` lands (k7). F15's Home change
  is recorded under B (§7.3). Re-evaluation: if `IBP-classify` has no landing estimate by 2026-12-16, the PM reopens
  OQ-3 (E3 / E31 status: §7.5).

### §8.1 PM 1163's rulings on R1's PM-bound items (the record)

| Item | Question | Ruling | The PM's lens, in brief | Folded in |
|---|---|---|---|---|
| P1 | `canvas`'s `width` / `height`: (a) drop the dimension hint, `aspect-ratio` only; (b) keep it as compat; (c) keep it as core | **(a)** | Rung 1 picks (a). The core-requirement rule rejects (c). (b) needs a measured compat need, and none is recorded. One issue, one way: one aspect-ratio receiver for `img`, `video`, `input` (Image Button) and `canvas` | §1.3, Δ6, k9, §9.8 PF-4 |
| P2 | the `dir` model, and the amendment of the list-counter memo's "second exception" text | F-4's model, fixed under two constraints (§15's own `dir`-subject rules keep matching; `ul`'s units reach `dir`), with an amendment record; stop if a `dir` cell outcome changes | One issue, one way and Plugin-first pick one classification with no exception list. Rung 1: §15 names `dir`, `listing`, `plaintext`, `xmp` and `abbr[title]` / `acronym[title]` in its own rules, and the matcher matches by tag string. The PM approves, because the amended text is plan text and the user's rulings fixed only the outcome | D-6, §4.2, §4.4, §9.6 (2) |
| P3 | the `Deprecated` layer: (a) keep it, with its own criterion, outside `layer_of(status)`; (b) drop it from design docs 01 / 07 | **(a)** | (b) edits the ratified design SSoT. (a) is a different fact (elidex's removal schedule), acceptable if stated as its own input. It must have a reachable input, or it is dead | D-5, §4.3 |
| P4 | the hint origin: (a) in F-4 (F4-3), with cells; (b) a new slot; (c) leave it in the `revert` facet | **(a)** | Rung 1: fix it. One issue, one way: fix it where F-4 moves the hint path. TODO 先送り禁止 rejects (b) and (c). Edge-dense: F4-3's plan maps the origin axis | D-9, §1.4, Δ5, F4-3a, §9.9 |
| P5 | `thead` / `tbody` / `tfoot[bgcolor]`: §15.3.8 maps it and §16 does not name it | **compat**; *current* is "a conforming attribute or element per the element's definition" and needs positive evidence; §16 is supporting evidence | The user's rule (PM 1152), whole-engine consistency and the fail-safe direction all pick compat. Rung 1: §15 still requires the mapping, so it is implemented, in compat | D-5, §1.3 |
| P6 | the order of F4-1 / F4-2 against `IBP-ua-display` / CV-details under B | the constraint is added (no compat rule into the old sheet after F4-0 without F-4's form); the sequencing goes to the PM | One issue, one way (no second form in the window); Supported-surface testing (no regression) | D-16, k8, §7.3, §9.6 (4) |

---

## §9. Routing and records (applied by the PM / pmo; nothing here is applied by this PR)

### §9.1 The seven input lines (list-counter memo rev 3.7 (`f619a19b`) §9, the F-4 entry)

| # | Input line | Answered by |
|---|---|---|
| 1 | The list hints are classified by B — `ol[start]`, `ol[reversed]`, `li[value]`, `ol[type]` core; `li[type]`, `ul[type]`, `dir[type]` compat — which a per-tag `HtmlSpecLevel` cannot express | D-5: status per unit, by positive evidence (§1.3's rows); core mappings on `ol` / `li`, overlays on `li` / `ul`; `dir[type]` through D-6's equivalence, in the overlay's layer |
| 2 | Every cascade entry gets the core hints, whatever hint argument it passes | D-10: no entry has a hint argument, and every registry contains the core registry (I5; T-ENTRY) |
| 3 | Every cell of that memo's §6 that is right in the window F-4 lands in stays right across it | D-12 and §5.2: F-4 moves `ol` / `ul` / `li`'s existing rules with a census on both sides and touches neither the bake nor the counter step (c14); each slice runs the suites that hold the landed LC cells (§5.3) |
| 4 | The UA rules of §15.3.7 are core in every mode; `dir`'s rules are in `ul`'s layer by §16.3.3 — #408's second exception, which a per-tag status classification cannot express | D-5 (the rules are units of current elements → core) and D-6: `ul`'s units reach `dir` by the equivalence, in `ul`'s layers, and `dir`'s own §15 rules are compat units by its status. No exception is needed (§4.2); the "second exception" wording is amended by §4.4's record |
| 5 | D-6's invariant: the rule's text, layer and modes do not change with the form | D-2, D-9: the rule is the same CSS text, UA origin, on `ol`, `ul` and `menu`'s handlers (three units, one per subject), core; it reaches `dir` by D-6's equivalence, so its selector stays the spec's `ol, ul, menu` |
| 6 | A ruling, not a design input: §16.1's obsolete-but-conforming features → compat (PM 1158) | D-5's layer function maps both obsolete classes to `Legacy`; §1.3's `img[border]` row |
| 7 | The order against `IBP-classify` is for F-4's umbrella and the PM | §7 (both orders), OQ-3 — routed to the PM, by instruction not chosen. **Ruled B (PM 1162)**: `IBP-classify` first (§7.3, k7) |

### §9.2 What LC-3, LC-5 and LC-2k get from this form (their slices are not redesigned here)

- **LC-3**: (a) `counter-reset: list-item` as one rule unit on each of `ol`, `ul`, `menu`'s handlers; (b) `dir` by
  declaring the equivalence `dir → ul` in the core registry — LC-3 is its first user (D-6), and it lands the
  equivalence table and the UA-origin matcher's input if F4-1b did not (§5.3). It writes no `dir` selector into
  `ul`'s rules and declares no unit of `dir`'s own (§15's `dir`-subject rules are compat units; whoever lands
  `dir`'s compat handler declares them — `IBP-ua-display`'s F-12 input, §9.4); (c) the `start` / `reversed` hint as one
  mapping on `ol` with **two** keys (the declaration depends on both attributes), and `value` as a mapping on `li`,
  both *current*; (d) the namespace restriction from the lookup (D-8) — LC-3 pins W-NS, on F4-1's site; (e) the one
  HTML integer parser: core mappings live in `elidex-plugin`, which has no elidex dependency (B3), so that memo's
  SQ-1 ("which crate below both") resolves to `elidex-plugin` or a crate it could depend on — LC-3's plan decides
  with its callers; (f) the deletion of the bake is unaffected by the form.
- **LC-5**: `ol[type]` as a core mapping on `ol`; `li[type]` / `ul[type]` as overlays in `elidex-dom-compat`;
  `dir[type]` needs nothing (I7: `ul`'s overlay is called for `dir` through the entry). The shared keyword table (`OL_TYPE_VALUES`) has the same crate question as (e).
  The rule units go on their subjects' handlers.
- **LC-2k**'s search for `list-item` over "every form the UA rules take at its base": in this form it is `git grep
  -n 'list-item' -- crates/core/elidex-plugin/src/handlers crates/dom/elidex-dom-compat/src`, with the control hit
  `li`'s `display: list-item` unit, which this form holds from F4-1 on.
- **A consequence for LC's re-derivation, accepted (PM 1162; §9.6 (2))**: under D-6, `dir` receives every unit `ul`
  has at the moment the equivalence is declared, `display`, margins and padding included. It does not get
  `counter-reset` in LC-3 and the rest in LC-5. §9.6 (2) names the cells.

### §9.3 E0, A0 and #408

§4.3's record is the program's, and §4.4's amends the list-counter memo's D-6 text (PM 1163 P2). Pointers owed by
the PM / pmo (not applied here): the slot row of
`#11-ua-defaults-in-html-element-handlers` names this memo; E0's landing line in the landings ledger names §4.3 and
PM 1153 beside the first record's pointer.

### §9.4 IBP and the E26 program

- IBP, under Order B (ruled, PM 1162): `:1365`, `:1200` and `:174`–`:176` are **kept**. Order A's amendment of them
  (§7.2) is not taken. F15's Home (`:1186`) changes to the handlers' units at F4-1b's landing (§7.3).
  `IBP-ua-display`'s shadow-tree placement seed (`:1586`–`:1587`) has nothing left to decide **once F4-2 has
  landed** (D-8); before that, D-16 binds it (§7.3). Both are recorded in IBP's idiom by the PM's decision. IBP is
  not edited by this program.
- `IBP-classify` input lines (OQ-3 B; §7.3; R1 Ax3 IMP-4, Ax5 IMP-1 (a) — rev 1.1 had the first line only). The
  registry it connects must admit, or its plan says which it declines so that F4-1b can state the reshape:
  1. **D-3** — a global contribution beside the per-element entries.
  2. **D-5** — a status on every handler, `spec_level()` derived from it (and from a deprecation record), and a
     check of each unit's status where the registry is built.
  3. **D-6** — an equivalence table (*x → y*), readable by the UA-origin matcher.
  4. **D-7** — an install step that adds overlays and compat handlers to a built core registry, giving a second
     registry value; the core one is unchanged by it.
  5. **D-8** — the key (namespace, local name), and the lookup's one tree input (the host kind of a UA shadow
     tree).
  6. **D-15** — the registry is a per-resolution resource, not entity state.
  7. **I18** — a kind's classification does not vary with the mode: the compat install adds no classification
     facet, and a classification query does not read what it added (§7.2's named risk; SQ-3).
  8. **I19** — its queries take no registry while the registry is per resolution; its plan says how a handler
     registered at run time is seen, or that it declares no classification.
- `IBP-layout` input lines (OQ-2 ruled (i'), PM 1162; PM 1163 P1). (1) The dimension hints of `embed`, `iframe`,
  `object`, `video`, `input` (Image Button) and `img` (from its dimension attribute source) are core from
  **F4-3b**, which derives their cells (§5.3). For this part, the P-1b repair the list-counter memo's §1.9 and §9
  item (d) gave to `IBP-layout` is F4-3b's. If F4-3b has landed when `IBP-layout` starts, those hints are core in
  its base cascade. If not, F4-3b's plan derives its cells against `IBP-layout`'s state at F4-3b's base. (2)
  `canvas` has **no dimension hint** after F4-3b (Δ6): its size comes from its natural dimensions, the bitmap's
  (HTML §4.12.5), which is F14's contract. k9 orders the removal against that (§9.6 (5)). (3) F14's named risk,
  "the natural-aspect-ratio channel" (IBP `:259`), meets §9.8 PF-4: the `aspect-ratio` hints are of the form `auto
  w / h`, which prefers a natural ratio where one exists.
- `IBP-ua-display` input lines: its rules are written as units on their subjects' handlers (D-2), global-attribute
  rules (`[hidden]`) in the global contribution (D-3) with T-ORD3's tie-break. Its F-12 input changes with D-6: the
  other four §16.3.3 equivalences (`listing`, `plaintext`, `xmp` → `pre`; `acronym` → `abbr`) are declarations in
  the core registry's equivalence table, and the rules §15 writes with those elements, or `dir`, as subject (IBP
  Appendix G's `dir, listing, plaintext, xmp { display: block }`, `:1954`–`:1956`) are **compat units of those
  elements' own handlers**, which stay beside the equivalence. Before F4-2 has landed, D-16 binds any compat rule
  it adds (§7.3).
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
- `#11-html-element-type-tests-without-namespace` (L3; ledger `:1703`): Δ3's receiver if the census forbids the
  restriction in F4-1c. If F4-1c lands the restriction, the slot gets a record that the UA-default lookup is no
  longer one of its sites (§5.2; R1 Ax5 MIN-4).
- `#11-ua-sheet-flow-relative-box-properties` (F-9; registered 2026-11-26, PM 1148, ledger `:1965`) and
  `#11-form-control-ua-rendering-fidelity`: defects of the rule *text* (physical for flow-relative properties,
  form-control fidelity). F-4 moves text verbatim; each slot's repair is then an edit of a unit.
- `#11-ua-sheet-html-rendering-display-fidelity` is **not a registered slot** (ledger `:704`: "NOT REGISTERED …
  registered by IBP-ua-display only if a remainder exists"). Rev 1 cited it as a slot (R1 Ax5 MIN-2). §15's missing
  *rules* are `IBP-ua-display`'s to build; if it registers that slot for a remainder, the remainder's rules are
  written as units. §15's missing *hints* are §9.8 PF-5's.
- `#11-css-wide-revert-keyword` (owner L1; ledger `:719`): its facet (PM 1146 / PM 1161; source = list-counter
  memo §7 F-3, `:1467`–`:1471` at `703737ef`) is **divided** (PM 1163 P4). The hint-origin part — "is a
  presentational hint in its own origin?" — **moves to F-4** and is discharged by F4-3a (D-9, Δ5); its stated
  ground, that no reader can tell today, is false (B17). The facet keeps only `revert`'s origin rollback (§6.5: for
  `revert` the hint origin counts as part of the author origin). The PM updates the ledger (§9.9).
- The three legacy-colour slots cited in `presentational.rs`: the parser stays in `elidex-dom-compat` with its
  pointers (§1.8).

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

   **Rev 2's check of every `dir` cell under the rewritten D-6 (PM 1163 P2's condition).** Rev 1.1's model was
   "`dir` resolves to `ul`'s entry and holds no unit of its own". Rev 2's is "`dir` gets `ul`'s units by the
   equivalence, and §15's `dir`-subject rules are compat units of `dir`'s own". Cell by cell:

   | `dir` cell | Rev 1.1's outcome | Under rev 2's D-6 | Changed? |
   |---|---|---|---|
   | U7 `counter-reset: list-item` on `dir` (LC-3) | every mode, from `ul`'s core unit | every mode, from `ul`'s core unit, by the equivalence | no |
   | U1 `display: block` (at LC-3) | `block` in every mode | `block` in every mode (`ul`'s core unit). Under the compat registry `dir`'s own `display: block` unit, once declared, sets the same value | no |
   | U3 margins, U6 padding (at LC-3) | `ul`'s values in every mode | `ul`'s values in every mode | no |
   | U4, U9 – U11 (at LC-5) | follow `ul` | follow `ul`; the nested rules' ancestor compounds match a `dir` ancestor by its own name or as `ul` (D-6 (b)) | no |
   | U12 `dir[type]` | `ul[type]`'s overlay: compat registry only | the same overlay, called for `dir` through the entry: compat registry only | no |
   | W-DIR (`dir`'s computed `display`, margins and padding equal `ul`'s in every mode) | holds from LC-3 | holds from LC-3 | no |
   | W-H5 (`dir`'s counter, b = 1) | unchanged, LC-3 | unchanged, LC-3 | no |
   | IBP Appendix G's `dir` witness (computes `inline`, spec `block`) | never fires if LC-3 precedes PR-1d; else repaired by `IBP-ua-display`'s compat rule, which LC-3 then replaced | never fires if LC-3 precedes PR-1d; else repaired by `IBP-ua-display`'s compat rule, **which stays** as `dir`'s own unit beside the equivalence | no (the value is `block` either way; only which units hold it differs) |
   | T-EQ | "equal UA-default candidates" | equal computed values; the candidate sets differ under the compat registry by `dir`'s own units | no outcome changes; the cell's wording moves from candidates to computed values (§6.2) |

   No `dir` cell outcome changes, so PM 1163's stop condition is not met.

   *From the cells' side.* (a) The list-counter memo's §6: **no cell there measures `dir`'s `display`, margins or
   padding** (R3 is `menu`; R1, P18 and R4 are `ul`), so no §6 cell changes its first-green slice. W-H5 (`dir`'s
   counter, b = 1) keeps its value and LC-3. Only the parenthetical in its §0.2 row ("`dir` computes `display:
   inline`") stops describing the state after LC-3. The moved units have no cell, so LC-3's plan owes one,
   proposed here as **W-DIR**: `<div><ul><li>a</ul><dir><li>b</dir></div>`, where `dir`'s computed `display`,
   margins and padding equal `ul`'s in every mode. Its first green is LC-3 (it would have been LC-5 or
   `IBP-ua-display`). (b) IBP: `dir` leaves Appendix G's population for the class "Spec `block` / `inline-block`,
   element computes `inline`" (`:1954`–`:1956`), whose witnesses are right today and wrong at PR-1d. If LC-3 lands
   before PR-1d, `dir`'s exposure never fires. If after, `IBP-ua-display` repairs it as seeded, with a compat rule
   that is `dir`'s own unit, and LC-3 adds the equivalence beside it (rev 2; rev 1.1 said LC-3 replaced the rule). **None turns wrong.** Each of U1, U3 and
   U6 goes from a non-spec value to `ul`'s, which HTML §16.3.3 requires. W-H5's value is unchanged. The class's
   witness, an empty element with `line-height` that adds nothing to its neighbour's line, is right as a block too
   (IBP `:1957`–`:1959`).
3. **The record of §4.3** is owed with F4-2's and F4-3's landings, not with this memo's. §4.4's record (the
   list-counter memo's D-6) is owed with this memo's approval: PM 1163 has approved it, and the ledger pointer is
   the PM's / pmo's.
4. **Sequencing in the window (PM 1163 P6).** D-16 / k8 forbid a compat rule in the old sheet alone after F4-0. The
   order of F4-1 / F4-2 against `IBP-ua-display` and CV-details is not fixed by this memo: the PM sequences it.
   What each order costs: if `IBP-ua-display` lands first, its compat rules (Appendix G's obsolete-element rules
   among them) wait for F4-2 or are held back, and its core rules are moved by F4-1b; if F4-2 lands first, it
   writes every rule once, in this form.
5. **`canvas` and k9 (PM 1163 P1).** The ruling removes `canvas`'s dimension hint in F4-3b. Today that hint is what
   gives a `canvas` its size in `BrowserCompat` (B22: layout names no `canvas`; a canvas has image data only after
   a draw). F4-0 measures the size without the hint (c11u). If it is not the bitmap's, removing the hint in F4-3b
   would turn a right production cell wrong, which this program's rule forbids, and F4-3b's plan brings the order
   against `canvas`'s natural size (IBP F14, `IBP-layout`) to the PM. Reported now so that the PM can sequence
   before F4-3b's plan is written.
6. **Where the hint-origin fix sits (PM 1163 P4).** The ruling puts it in F4-3; this memo makes it F4-3a. Its only
   code predecessor is F4-0: it changes the origin step of the comparator and the source the hint block is pushed
   with (B17), and reads no registry. Under Order B it therefore waits behind `IBP-classify`, F4-1 and F4-2 for no
   code reason, while c18 / c19 stay wrong in production. Landing it right after F4-0 is a sequencing choice the PM
   can make without changing any decision here.
7. **`li[value]`'s status (PM 1163 P5's definition).** `li`'s *Content attributes* list has `value` under a
   condition: "If the element is not a child of an ul or menu element". §1.3 classes `li[value]` *current*: the
   attribute is in the element's list, the unit is `li[value]`, and the list-counter program's ratified input line
   (1) has it core. A reading that classed it by the parent would make one mapping's layer depend on a related
   element, and would cross that ratified line. The PM confirms the reading, or routes it.
8. **State reconcilers and the entries (B18).** `resolve_styles` and `prepare_print_style` do not derive
   `ElementState::DISABLED`; only the shell pipeline runs `init_form_controls`. So `:disabled` rules of any origin
   do not match at those entries unless the caller ran the reconciler. This is not a UA-default defect and F-4 does
   not change it (the census runs the reconcilers itself). It has no slot that this memo found; the PM routes it.
   Likewise `:visited` has no writer at all (B18), by a privacy choice stated at `walk.rs:494`–`:495`; the
   `a:visited` unit is unreachable until that changes.
9. **P2's first constraint, as this memo reads it.** "§15's own `dir`-subject rules keep matching" is kept as: they
   are units with subject `dir`, and they match `dir` elements wherever they are installed — the compat registry,
   since `dir` is non-conforming (D-6 (a)). In the core modes they are carved like every §16.2 element's own rules
   (PM 1152's carve (2)), and `dir`'s rendering there is `ul`'s core units, by the equivalence. No `dir` cell
   depends on this (§9.6 (2), the check below), because every declaration those rules make, `ul`'s units make too.
   The PM confirms that this is the reading PM 1163 meant.

### §9.7 Scout questions (facts the slices' plans need; not blocking this memo)

- **SQ-1**: which SVG / MathML elements does elidex create whose local name an HTML rule names, and what does each
  compute today? (c15; F4-0 measures.)
- **SQ-2** — *answered in rev 1.1 by §8 OQ-1's table (PM 1162 replaces it there)*: where do the parser's void /
  raw-text element tables and the accessibility role table live, and how many tag-keyed branches does each have?
- **SQ-3**: does `IBP-classify`'s Appendix B site list include any reader that would need the *compat* registry?
  (§7.2's named risk. Under B it is an input line to `IBP-classify`'s plan, §9.4, and F4-1 re-asks it at its base.)
- **SQ-4**: what does `elidex-navigation` use from `elidex-dom-compat` (`crates/shell/elidex-navigation/Cargo.toml`
  lists it)? (F4-2.)
- **SQ-5** — *partly answered in rev 2*: there is no directionality query anywhere outside the hint generator
  (B19), so F4-3b adds one, in `elidex-ecs` (§1.1). Still open for F4-3b's plan: which other HTML tree algorithms
  `elidex-ecs` hosts today (the precedent for the home), and whether the selector matcher has a `:dir()` arm that
  should read the same query.
- **SQ-6**: does elidex select a `source` for an `img` in a `picture` (HTML §4.8.3's dimension attribute source)?
  If not, the fact's query returns the `img` itself, which is the spec's initial value. (F4-3b.)
- **SQ-7**: what size does layout give a `canvas` that has `width` / `height` attributes, no author size and no
  drawn context, in `BrowserCore`? (c11u, k9; F4-0 measures it.)
- **SQ-8**: do `IBP-classify`'s planned queries need a handler registered at run time to be visible (I19)? (An
  input line to its plan, §9.4.)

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

- **PF-4** — proposed `#11-aspect-ratio-property-and-html-hints` (rev 2; R1 Ax3 IMP-1, Ax5 IMP-4; PM 1163 P1's
  "the one aspect-ratio receiver"). *Defect*: elidex has no `aspect-ratio` property (CSS Sizing 4 §4.1; B20), so
  the two mapping forms HTML §15.2 defines for it have no implementation, and four mappings HTML §15.4.3 requires
  are missing in every mode: `width` / `height` → `aspect-ratio` on `canvas` (the plain form, the only mapping
  `canvas`'s attributes have), and → `aspect-ratio` (using dimension rules) on `img`, `video` and `input` in the
  Image Button state. All four are *current* features, so they are core (D-5). *Where they land*: the two forms as
  functions beside the other three in `elidex-plugin` (§1.8), and the four mappings as core hint mappings of their
  handlers, in F-4's form. *Why not F4-3b*: a mapping to a property that does not exist is dead code, and the
  property is layout work (preferred aspect ratio in sizing) outside this program's axes. *Check against IBP F14*
  (R1 Ax5 IMP-4): F14 is the natural-size contract of replaced elements, in the layout crates (IBP `:1185`); it is
  not the receiver of a cascade hint. Its named risk, "F14's natural-aspect-ratio channel" (IBP `:259`), is the
  neighbouring fact, since `auto w / h` prefers a natural ratio. *Owner*: proposed **Layout**; the PM confirms.
  *Trigger*: the first of — a program that implements the `aspect-ratio` property; `IBP-layout`'s plan (which
  says whether it does); F4-3b's landing (after which `canvas`'s attributes map to nothing, Δ6). *Re-eval-date*
  proposed: 2026-12-31.
- **PF-5** — proposed `#11-html-presentational-hints-without-mapping` (rev 2; R1 Ax3 MIN-3, Ax5 IMP-4). *Defect*:
  HTML §15 states presentational hints for which elidex has no mapping, so they are ignored in `BrowserCompat` too.
  The population is "§15's hint statements, less the registry's mappings", derived at the trigger. Members known at
  `301eae83`, from §15.3.3, §15.3.4, §15.3.8 and §15.4.3 as read for this memo (not a complete list): `align` /
  `hspace` / `vspace` on `embed`, `iframe`, `img`, `input` (Image Button) and `object`; `iframe[frameborder]`;
  `border` on `object` and `input` (Image Button); `br[clear]`; `pre[wrap]`; `td` / `th[nowrap]`;
  `table[bordercolor]`, `table[rules]`, `table[frame]`; `height` on `thead`, `tbody`, `tfoot`, `tr`; `col[width]`;
  `caption[align=bottom]`. Each is non-conforming under D-5 (none is in its element's content-attribute list), so
  each is a compat overlay when it lands. F-4 moves the mappings that exist and adds none of these. *Owner*: left
  to the PM (compat, best-effort under Supported-surface testing). *Trigger*: a site or test that needs one; or
  `IBP-ua-display` registering a remainder slot for §15's rules, which this could join. *Re-eval-date* proposed:
  2026-12-31.

### §9.9 Records re-pointed to F4-3 (PM 1162, OQ-2 (i'); PM 1163 P1, P4)

For the part F4-3 now takes, these records point to F4-3. Each record's other parts are unchanged.

- The list-counter memo rev 3.7 (`f619a19b`) §1.9 ("moving them is `IBP-layout`'s repair, under the ratified
  P-1b"), its §9 item (d) ("amended when `IBP-layout` applies P-1b to the width / height hints") and its
  `IBP-layout` input line: for `embed`, `iframe`, `object`, `video`, `input` (Image Button) and `img`, the repair
  and the item (d) amendments are **F4-3b's**. `canvas` is not among them: its dimension hint is removed (PM 1163
  P1; Δ6), and its `aspect-ratio` mapping is §9.8 PF-4's.
- `#11-dir-attribute-ua-rule-in-core` (registered, PM 1148): moving the `dir` mapping to core is **F4-3b's**. The
  slot keeps the UA-rule position (§15.3.5's `[dir]` rules as a global-contribution rule), the `:dir()` question,
  and the differences of the moved `dir=auto` walk from HTML §3.2.6.4 that F4-3b's plan does not fix (§1.1; SQ-5).
- `#11-css-wide-revert-keyword`'s facet (PM 1146 / PM 1161): the hint-origin part is **F4-3a's** (PM 1163 P4). The
  facet keeps `revert`'s origin rollback. The PM updates the ledger entry (`:719`).
- The list-counter memo's D-6 (`:232`–`:235`) and §9 line (`:1955`): amended by §4.4's record (PM 1163 P2).

---

## §10. Definition of done (the program)

- The 0-hit grep of §6.3 holds, with its control shown in the last slice.
- Every HTML element that has a UA default has a handler (core in `elidex-plugin`, compat in `elidex-dom-compat`),
  and every UA default is a unit of a handler, an overlay, or the global contribution; a test enumerates the
  registry and finds no unit whose subject is not its owner.
- The census holds in every window with exactly Δ1 – Δ6 (Δ4: OQ-2 ruled (i'), PM 1162; Δ5, Δ6: PM 1163), with
  every state-dependent unit either tested through its production writer or recorded unreachable with a
  forced-state cell; T-ORD1 – T-ORD3, T-SPEC, T-HINT1 – T-HINT6, T-SH1 – T-SH3, T-MODE1, T-ENTRY, T-DEP, T-FACT,
  T-CLS and T-REJ are tests (T-ORD4 and T-EQ land with the first equivalence).
- A unit's status is the one source of its layer: the core build and the compat install each reject a unit of the
  other layer (T-REJ), `spec_level()` is derived, and a test pins the list of units that carry a deprecation
  record (empty at this program's end unless a record was declared with its survey measurement).
- A hint is in the author presentational hint origin: an author declaration from any encapsulation context wins
  over it (T-HINT4, T-HINT5), and it wins over a normal UA declaration (T-HINT3).
- No hint mapping function can read what its mapping did not declare: its input holds the declared dependencies'
  values only, and the DOM-side facts are queries in `elidex-ecs`. `elidex-style` holds no DOM algorithm for them,
  and `elidex-dom-compat` holds no copy of the three named forms.
- `git grep -n -E 'EngineMode|StyleCompatPolicy' -- crates/css/elidex-style` → 0 lines (control: the same pattern
  over `crates/shell/elidex-shell/src/lib.rs` → non-zero).
- No comment or rustdoc states #408's criterion with an exception; the criterion is stated once, at the layer
  function.
- §4.3's and §4.4's records exist in this memo; their ledger pointers are the PM's / pmo's to apply. OQ-1 – OQ-3's
  outcomes (rev 1.1, PM 1162) and P1 – P6's (rev 2, PM 1163) are folded. §9.8's slot texts (PF-1, PF-2, PF-4, PF-5)
  and §9.9's re-pointings are the PM's / pmo's to apply.
- `HtmlElementHandler` has no `create_element`, `parse_behavior` or `accessibility_role`, and `elidex-plugin` has no
  `ElementData`, `ParseBehavior`, `AccessibilityRole` or `Attributes` alias (OQ-1 (a)):
  `git grep -n -E 'ElementData|ParseBehavior|AccessibilityRole|fn parse_behavior|fn accessibility_role' -- crates`
  → 0 lines (control at `301eae83`: the same command → non-zero under `crates/core/elidex-plugin/`).
- The `width` / `height` hints of `embed`, `iframe`, `object`, `video`, `input` (Image Button) and `img`, and the
  `dir`-attribute hint, apply in every mode and at every entry (c11, c11i, c13; OQ-2 (i')). `canvas` has no
  dimension hint in any mode (c11c; PM 1163 P1), and its used size did not turn wrong (c11u, k9). The aspect-ratio
  mappings are not part of this program's end state: they are §9.8 PF-4's.
- Design doc 07 §7.2 / §7.6 and the architecture notes describe the trait and the registry that exist.
- LC-3 can start: a core hint mapping, a core rule unit, an overlay and an equivalence can each be added by
  editing one handler module or one install list, with no change to `elidex-style` — except the equivalence
  table and its matcher input, if F4-1b's plan left them to LC-3 (§5.3).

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
- **Rev 2 (2026-11-27)** — folds R1 (31e1c36a; CRIT 0 / IMP ~18 / MIN ~15 after dedupe) and PM 1163. Structural.
  - *PM 1163.* P1 (R1 Ax4 IMP-2): `canvas` → `aspect-ratio` only, core; its dimension hint is a named defect, removed in F4-3b
    (§1.3, c11c / c11u, Δ6, k9); the dimension family is `embed`, `iframe`, `object`, `video`, `input` (Image
    Button, a new unit, c11i) and `img` from its dimension attribute source. P2: D-6 rewritten (an equivalent
    element keeps its own §15 rules as compat units; the target's units reach it by the registry's equivalence,
    which is an input to UA-origin matching); §4.4 is the amendment record for the list-counter memo's D-6
    (`:232`–`:235`) and §9 line (`:1955`); §9.6 (2) checks every `dir` cell — none changes. P3 (R1 Ax5 IMP-3): `Deprecated` has
    its own criterion and input, the deprecation record; population empty (D-5). P4: hints get their own origin in
    F4-3a (D-9, §1.4, I20, c18 / c19, Δ5, T-HINT4 – T-HINT6); the hint-origin part of
    `#11-css-wide-revert-keyword`'s facet moves here (§9.5, §9.9). P5 (R1 Ax4 IMP-3): *current* needs positive
    evidence, and
    *non-conforming* is the default class (D-5); §1.3 re-derived with an evidence column — no layer changes;
    `thead` / `tbody` / `tfoot[bgcolor]` stated compat. P6: D-16 / k8 and the pinned legacy rule set; sequencing to
    the PM (§9.6 (4)). §8.1 records the six rulings.
  - *R1, structural.* The layer has one source: registries reject a unit whose status disagrees with its
    contribution (D-5, I21, T-REJ; Ax2 IMP-4). The census names each state's production writer, runs it at every
    entry, and records `:visited` as unreachable with a forced-state cell (§5.2, I22, c20 / c21, B18; Ax2 IMP-1 /
    IMP-2). A mapping declares its dependencies, attributes and named facts, and receives only their values; the
    element view is gone; the facts' queries live in `elidex-ecs` (D-4, §1.1, I10 / I11, T-FACT; Ax1 IMP-2, Ax2
    IMP-3 / MIN-3). The three existing named forms move to `elidex-plugin`, the E0 §5 item 5 row is corrected, and
    §1.8 maps the new types to existing APIs (Ax1 IMP-1 / MIN-1). The "five forms" contradiction is removed: three
    move, two have PF-4 as receiver (Ax3 IMP-1, Ax5 IMP-4). The `presentational.rs:7`–`:10` TODOs get F4-3b
    obligations, and the hints with no mapping get PF-5 (Ax3 IMP-2 / MIN-3). The probe ratchet closes the census's
    blind window for hints (Ax3 IMP-3). `IBP-classify`'s input lines are spelled out, with I18 and I19 (Ax3 IMP-4
    / IMP-5, Ax5 IMP-1). F4-1 is divided into F4-1a / b / c and F4-3 into F4-3a / b, with no dead window (Ax3
    IMP-6 / MIN-2). The lookup takes the host kind of a UA shadow tree as an explicit input (D-8, D-11; Ax2 IMP-5).
  - *R1, smaller.* `*|*` and I8 (Ax4 MIN-1); D-8's shadow reach stated as a reading, with CSS Shadow 1 §3.2.1
    (Ax4 MIN-2); the dimension quote completed (Ax4 MIN-3); the color-well hint is not an element mapping (Ax4
    MIN-4); docstring citations required (Ax4 MIN-5); the second policy reader, `pipeline.rs:412` (Ax2 MIN-1); a
    rung for each order-key step (Ax2 MIN-2); I14 enforced by the census's three checks (Ax3 MIN-1); the
    display-fidelity slot is not registered (Ax5 MIN-2); the list-counter memo and E26 Erratum 2 are on main (Ax5
    MIN-3); the L3 slot gets a record if Δ3 lands (Ax5 MIN-4); `IBP-ua-display`'s seed lapses only after F4-2 (Ax5
    IMP-1 (b)). R1 Ax5 MIN-1 (the `dir` slot is registered) was already corrected in rev 1.1 (§9.5).
  - *Sent to the PM* (§9.6 (4) – (9)): the window's sequencing; `canvas`'s size under k9; where F4-3a sits;
    `li[value]`'s conditional listing; the state reconcilers at the entries; the reading of P2's first constraint.
