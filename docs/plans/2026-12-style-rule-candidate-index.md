# Style rules: an index of the candidates for an element

One PR of the cascade program (CSS, owner L1; written by CI/tools). It lands after the cascade sort key and before the
rule order table. Base edb27fb2e.

A style pass tries every selector of every rule against every element (`collect_matching_rules`,
crates/css/elidex-style/src/cascade/mod.rs). Pages with thousands of rules and elements spend most of the pass there.
After this PR the loop visits only the rules that the element's id, classes or type can match, and the rules for which
that cannot be told. What matches, its specificity and its order stay the business of the code that decides them today.

## §1. Design

**Where.** The rule list of `Stylesheet` (crates/css/elidex-css/src/parser.rs) becomes private to the crate, in a type
`Rules` (NEW) that holds the vector and the index. Outside, `Stylesheet::rules()` (NEW) gives a shared slice, and the
three edits of CSSOM are methods of the sheet: insert, remove, and `Stylesheet::set_selector_text` (NEW), which finds
the rule by its ID. No caller can write a rule or put another list in. The index is a fact of one sheet's rule list: no
ECS component, no second version, no table per pass.

**When.** `Rules` has one way to its vector for writing, and that way drops the index. The next question builds it, for
the whole list, once. The sheet that script edits is a copy that the cascade never asks: its text goes back to the
owner and is parsed again (elidex-dom-api, cssom_sheet.rs). So an edit costs no index, however many follow each other,
and a sheet of the cascade is built once per parse. A clone takes the index along.

**Key.** One key per selector, from the subject compound, which is stored first (components are right to left, up to the
first combinator). Of the simple selectors that stand directly in it: an id, else a class, else a type. They hold
together (Selectors 4 §3.1), so any one of them is a necessary condition. Every other component gives no key and is not
looked into: `:is()`, `:where()`, `:not()`, `:nth-child(… of S)`, attributes, pseudo-classes, the universal selector,
the namespace condition of the user agent rules. A selector without a key puts its rule in the list that is always a
candidate; so does one with `:host`, `:host()` or `::slotted()` anywhere. Each selector of a list is registered.

**Question.** `Stylesheet::visit_candidates(entity, dom, visit)` (NEW) gives the positions of the rules, ascending and
without repeats: the always list and the lists of the element's id, each of its classes, and its type, each list once
however often `class` repeats a word. The body of the loop in `collect_matching_rules` runs for each, with the media,
pseudo-element, host and slot conditions where they are now.

A kind of key that no selector of the sheet has is not asked. While the words of `class` are read, the lists found so
far take room for the distinct ones, not for the words.

**Small sheets.** Up to `FEW_RULES` (NEW) rules the reader tries every rule, as before this PR, and the sheet gets no
index: matching stops at the first word that decides, and the question reads them all. It is 16. Measured
over 1,000 elements and 30 sheets, that is about where the time that the index saves on an element that matches nothing
is as long as the time that it costs on an element that every rule matches by its first word. In a larger sheet the
second kind of element still pays for the question; there is no size at which it does not (§4.1).

**Shadow readers.** `collect_shadow_rules` matches a host or a slotted element, whose subject is not the subject of the
selector. It keeps visiting every rule.

## §2. Invariants that meet

| | Invariant | How it holds |
|---|---|---|
| A | The candidates include every rule that matches | the key is a conjunct of the subject compound; no key means always |
| B | The index is that of the present rule list | `Rules` has one way to write, which drops the index |
| C | A key compares as the matcher compares | key and question live beside `match_simple`: exact id, the matcher's own split of `class`, and the type name folded on both sides, so that the question gives at least what the matcher takes, and the matcher decides |
| D | A shadow reader never asks | it uses the slice |

- A × B: the `selectorText` setter exchanges the selectors of a rule in place, attached or removed. It goes through the
  one way like the others, so the old key is gone with the index.
- A × C: a value with unpaired surrogates equals no scalar key, but the other words of the same `class` can. The
  question walks the words as the matcher does. A later change of the comparison (quirks documents, names outside the
  HTML namespace) changes the matcher and the key in one place, or gives that kind no key.
- A × D: rules with host or slot selectors are in the always list, so the document reader skips them where it does now.
- B × C: none; the index holds no fact of an element.
- B × D: positions and `source_order` move together in `reindex`, which writes the parent and the order of a rule. Neither
  is in a key.
- C × D: none; shadow readers do not compare keys.

**Writers of the list** (`git grep -n -P 'rules$|rules\b\s*(\.(push|splice|drain|iter_mut|pop)|\[.*\]\.\w+ =)' -- crates/css crates/dom`,
verified 2026-12-30): the parser appends (parser.rs); `insert_part` appends or splices, `detach` drains, `relink` writes
the parent and the order of a rule (groups/edit.rs); the `selectorText` setter (elidex-dom-api, cssom_sheet.rs). One
test took a rule out by value.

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

Selectors, class values and inserted rules come from the page. An element asks once per sheet and pseudo-element: one
look-up per word of `class`, then a sort of the positions found. Each list is read once, and a selector is in one list,
so there are at most as many positions as the sheet has selectors, all of which the loop tries today. The index holds
one position per selector and one copy of each distinct key.

## §4. Tests

1. In the unit tests of elidex-style every call of `collect_matching_rules` runs the same collection twice, over the
   candidates and over every position, and compares the two lists of entries before they are sorted: declaration, block,
   position and priority. So all style tests compare the two ways. One more test has rules whose two selectors come from
   different lists, in both orders, and a repeated word.
2. Rules (elidex-css): for one table of selectors, the key or the always list. Direct id, class, type; `.a:not(.b)`; only `:is()`, `:where()`, `:not()`, `:nth-child(of)`, attribute, universal, host, slotted; compound after a
   combinator; list with two keys; type in capitals; class in capitals.
3. Edits: append, insert in the middle, insert a group, remove (both parts), `selectorText`; after each, the candidates.
4. A long `class` of repeated words gives each rule once. Type names in mixed case
   (`linearGradient`) are found under either spelling.
5. Values: several words, tabs and newlines, repeated words, capitals that must not be found, a word beside an unpaired surrogate, no attributes, text.

Each must fail when: the always list is not read; a key is taken from an argument; only the first selector of a list is
registered; an edit keeps the old index; class keys fold case.

**Speed.** `resolve_styles` before and after: the existing benches (one rule; 100 and 1,000 class rules, the sheet parsed
each time), a sheet of 3,000 class rules with 1,000 elements, 300 sheets of two type rules with 1,000 elements, 300
sheets of two class rules that match every element by the first words of its `class`, and a `class` of 1,000 repeated
words. A real page that spent 20 seconds in its first pass,
before and after on the same machine, and there also the comparison of test 1. No factor is promised.

### §4.1 What it costs where most rules match

An element that most rules of a sheet match gains nothing from the index and pays for the question. Measured with
`resolve_styles` in a release build, the base and this PR in turn, six times, medians:

1. **For each rule and element**, where every rule of 30 sheets matches every element by the first word of its `class`:
   17 ns more with 24 rules in a sheet, 14 ns with 32, 10 ns with 64 (1.27, 1.23 and 1.18 times the base). For 24
   rules on `*` it is 6 ns (1.14 times). In one sheet of 3,000 rules that all match it is 5 ns (1.09 times).
2. **The share of rules that match**, one sheet, every element alike:

   | Rules | 0% | 10% | 25% | 50% | 75% | 100% |
   |---|---|---|---|---|---|---|
   | 100 | 0.40 | 0.48 | 0.56 | 0.70 | 0.82 | 0.95 |
   | 3,000 | 0.03 | 0.18 | 0.37 | 0.64 | 0.87 | 1.09 |

   One sheet of 100 rules is never slower, and one of 3,000 only where more than three quarters of the rules match.
3. **Pages as they are.** Six pages of installed documentation, from four generators, with their own sheets (37 to 15,878
   elements, sheets of up to 515 rules): 0.39 to 0.59 times the base. In their sheets of more than 16 rules an element
   has at most 24% of the rules as candidates, and half of the elements have 14% or less. A sheet in the form of a reset
   (three rules on `*`, one list of 54 types, 30 rules on one type each) takes 0.83 times the base. A page where every
   rule of many sheets matches every element was only found by making one, so its cost is accepted.

## §5. Not here

An index by selector, a cache of results per element, a filter of ancestors, class sets as components. Each waits for a
measurement after this one. How often a style pass runs, and the time of layout, are other questions.
