# Style rules: an index of the candidates for an element

One PR of the cascade program (CSS, owner L1; written by CI/tools). It lands after the cascade sort key and before the
rule order table. Base edb27fb2e.

A style pass tries every selector of every rule against every element (`collect_matching_rules`,
crates/css/elidex-style/src/cascade/mod.rs). Pages with thousands of rules and elements spend most of the pass there.
After this PR the loop visits only the rules that the element's id, classes or type can match, and the rules for which
that cannot be told. What matches, its specificity and its order stay the business of the code that decides them today.

## §1. Design

**Where.** `Stylesheet::rules` (crates/css/elidex-css/src/parser.rs) changes its type from a vector to `Rules` (NEW),
which holds the vector and the index as private fields. It dereferences to a slice of rules, so readers do not change.
The index is a fact of one sheet's rule list: no ECS component, no second version, no table per pass. The sheet is
already kept per owner and replaced when `sheet_version` moves.

**Key.** One key per selector, from the subject compound, which is stored first (components are right to left, up to the
first combinator). Of the simple selectors that stand directly in it: an id, else a class, else a type. They hold
together (Selectors 4 §3.1), so any one of them is a necessary condition. Every other component gives no key and is not
looked into: `:is()`, `:where()`, `:not()`, `:nth-child(… of S)`, attributes, pseudo-classes, the universal selector,
the namespace condition of the user agent rules. A selector without a key puts its rule in the list that is always a
candidate; so does one with `:host`, `:host()` or `::slotted()` anywhere. Each selector of a list is registered.

**Question.** `Rules::candidates(entity, dom)` (NEW) returns the positions of the rules, ascending and without repeats:
the always list and the entries of the element's id, each of its classes, and its type. The loop in
`collect_matching_rules` runs over them, with the media, pseudo-element, host and slot conditions where they are now.

**Shadow readers.** `collect_shadow_rules` matches a host or a slotted element, whose subject is not the subject of the
selector. It keeps visiting every rule.

## §2. Invariants that meet

| | Invariant | How it holds |
|---|---|---|
| A | The candidates include every rule that matches | the key is a conjunct of the subject compound; no key means always |
| B | The index is that of the present rule list | the list is written only by the methods of `Rules`; each leaves both in step |
| C | A key compares as the matcher compares | key and question live beside `match_simple`: the folded type name against the stored name, exact id, the matcher's own split of `class` |
| D | A shadow reader never asks | it uses the slice |

- A × B: a rule whose selectors change would keep an old key. Selectors have no writer after a rule is in a list: the
  slice is shared and `Rules` gives no mutable access to a rule.
- A × C: a value with unpaired surrogates equals no scalar key, but the other words of the same `class` can. The
  question walks the words as the matcher does. A later change of the comparison (quirks documents, names outside the
  HTML namespace) changes the matcher and the key in one place, or gives that kind no key.
- A × D: rules with host or slot selectors are in the always list, so the document reader skips them where it does now.
- B × C: none; the index holds no fact of an element.
- B × D: positions and `source_order` move together in `reindex`, which writes the parent and the order of a rule. Neither
  is in a key.
- C × D: none; shadow readers do not compare keys.

**Writers of the list** (`git grep -n -P 'rules\.(push|splice|drain)' -- crates/css/elidex-css/src`, verified
2026-12-30): the parser appends (parser.rs), `insert_part` appends or splices, `detach` drains (groups/edit.rs).
`reindex` writes `parent` and `source_order`. The CSSOM insertion and removal go through the last three, and their owner
write-back moves `sheet_version`, as before. An append adds keys. A splice or a drain builds the index again.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| CSS Selectors L4 §3.1 Structure and Terminology | compound selector | conditions hold together; key from any one | key of a selector (selector/matching.rs) | ✓ | yes |
| CSS Selectors L4 §5.1 Type (tag name) selector | match | folded name, exact name | same | ✓ | yes |
| CSS Selectors L4 §6.6 Class selectors | match | words of the attribute | same | ✓ | yes |
| CSS Selectors L4 §6.7 ID selectors | match | whole value | same | ✓ | yes |
| CSS Shadow 1 §3.2 Shadow DOM and Selectors | subject | host, slotted: no index | `collect_shadow_rules` | ✓ | yes |

**Breadth**: K=2, M=5. Single PR.

### §3.1 User-input touch audit

Selectors, class values and inserted rules come from the page. Keys are bounded by the number of selectors. An element
asks once per sheet and pseudo-element, and the work is bounded by its words plus the candidates, which is no more than
the matching it replaces, except for an element with very many words: each word is one look-up per sheet, where today
each class selector walks those words.

## §4. Tests

1. In the unit tests of elidex-style every call of `collect_matching_rules` also visits the rules left out, and fails if
   one of them matches. All style tests thereby compare the two ways; the entries are then equal, since the visited
   rules keep their order.
2. Rules (elidex-css): for one table of selectors, the key or the always list. Direct id, class, type; `.a:not(.b)`; only `:is()`, `:where()`, `:not()`, `:nth-child(of)`, attribute, universal, host, slotted; compound after a
   combinator; list with two keys; type in capitals; class in capitals.
3. Edits: append, insert in the middle, insert a group, remove; after each, the index equals that of a sheet parsed from
   the serialized text.
4. Values: several words, tabs and newlines, repeated words, a word beside an unpaired surrogate, no attributes, text.

Each must fail when: the always list is not read; a key is taken from an argument; only the first selector of a list is
registered; a splice or drain keeps the old index; class keys fold case.

**Speed.** `resolve_styles` on the existing bench and on a sheet of 5,000 class rules with 2,000 elements, before and
after. A real page that spent 20 seconds in its first pass, before and after on the same machine. No factor is promised.

## §5. Not here

An index by selector, a cache of results per element, a filter of ancestors, class sets as components. Each waits for a
measurement after this one. How often a style pass runs, and the time of layout, are other questions.
