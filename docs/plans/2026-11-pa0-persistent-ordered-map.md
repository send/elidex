# Persistent ordered map for P-A0

## §1. Landing boundary and verified inputs

PM 1306 separates the private ordered map from the grant ledger. This prerequisite lands a generic Rust data structure in the Layout Block crate under source_progress, with its own correctness and complexity tests. P-A0 is its first consumer. Its two maps will associate stamps with shared grants and ordered item/slot keys with fact entries. Only the subsequent selector implementation can issue a grant. The dependency graph, public cursor, ECS traversal and formatter dispatch stay outside this PR.

Three checks precede the design:

- At main 8b35470f, elidex-ecs re-exports hecs::Entity (lib.rs:53). The locked hecs 0.11.2 Entity derives Ord on its complete identity. The index can use Entity in an ordered tuple without inventing another identifier; key ordering serves lookup, while layout order comes from the frozen population.
- A docs/plans audit of Admitted, its progress accessor, accumulated additions, per-piece additions and cumulative union found the accumulated-visible-set contract in the P-A0 plan §1/§2. The formatter slices' Grid overlap control (§G1.4) and selected-source-and-formatter-end's repeated row (§2, line 95) observe individual winning pieces before union. The latter's line 37 requires cumulative replay, which the ledger supplies. No additional plan was found that needs the visible set after extend. PM 1306 authorizes the subsequent delta to give Selection the read-only per-selection view and to state the contained-join bound in terms of heads and logarithmic lookup.
- At 53f2fbd0, a rustc trait-bound probe against the built Layout Block crate accepted SourceInput: Sync. The current production dispatch borrows the snapshot in dispatch_with_source; the call graph shows no required concurrent stamp allocator today. Preserve this existing public auto-trait when adding stamps later (checked atomic monotone allocation, no wrap/reuse). Shared immutable map versions must remain Send + Sync for Send + Sync keys and values.

## §2. Map contract and falsifiers

Use a safe, immutable AVL tree with a shared root and shared child links. Each node stores one key/value binding, two child links and its subtree height. A version carries its cardinality. Updates rebuild only the search path and nodes involved in rotations, sharing untouched subtrees. Share immutable entries when copying the path so that rebuilding an index node does not copy large keys or payloads. An empty map owns zero nodes. Clone of a version shares its root in O(1). The module and its API are visible only as widely as the sibling selection consumer requires. The map has no notion of stamps, entities, evidence, identity binding or certified facts.

For n bindings and height H = O(log(n+1)), get and predecessor lookup take O(1+H) comparisons and allocate no tree nodes. Predecessor returns the greatest key strictly below the bound, which lets the future coverage reader discover an interval starting before its query. Forward iteration starts at the first key greater than or equal to a bound and yields entries in increasing order, taking O(1+H+t) total for t emitted entries and O(1+H) cursor space. Reads borrow entries. Insert replaces an equal key's value, increasing cardinality only for a new key. Remove decreases cardinality only on success. A missing removal returns the original root and allocates zero tree nodes. Effective updates use O(1+H) comparisons, tree-node allocations and stack space. Removing a two-child node must preserve the successor's surviving subtree. A retained old version always presents its original contents, even when a subsequent update rotates its former root.

| Coupled case | Acceptance |
|---|---|
| Empty and singleton; below, equal, between and above stored keys | Compare get, predecessor and all suffixes (including the empty suffix) against BTreeMap. Check length through replacement, missing removal and deletion of the last key. Exercise a tuple key with neighboring item/slot groups. |
| Ordered, reverse, zigzag and mixed updates | Force LL/RR/LR/RL rebalances on insertion and deletion, including deletion with a balanced heavy child and cascaded rebalancing. For leaf, one-child and two-child deletion cover immediate and deeper successors with surviving right children. After each mutation independently verify ordering, exact heights, balance factor at every node, count and BTreeMap equality. |
| Forks with live parents and siblings | Clone one version, make conflicting replacements, inserts and removals on each fork, then interleave reads and drops. Check all live versions against independent BTreeMap snapshots. A test-only address inventory checks sharing of off-path subtrees, root sharing on clone and on absent removal. Verify values stay live while referenced and are released after the last version drops. |
| Complexity under adversarial key order | At N and 2N, count comparisons, tree-node allocations and iterator node visits in the actual storage operations. Check every update against a fixed multiple of measured pre-update height plus a constant; independently require AVL height bounded by twice ceil(log2(n+1)) for n>0. Check a late lower bound and short suffix without visiting its discarded prefix. Iterating a full suffix must have linear total visits after the initial descent. Preserve old roots during the measurement. |
| Differential model | With a fixed reproducible seed, fork arbitrary historical versions, mutate either branch, and query bounds after every step. Compare lengths, values, predecessor and suffix order with the same operation sequence on BTreeMap. Include equal keys, missing keys, repeated deletion and later reinsertion. |

Counters belong to test builds and distinguish shared entries from newly allocated nodes. Count costs within each operation, excluding the exhaustive oracle and invariant walk. AVL balance is the worst-case argument; the operation counters detect implementations that silently traverse or copy an entire version. A focused crate test and workspace Stage 1–2 gate the implementation.

## §3. Spec coverage map

| Spec section | Step | Branch | Touch (compile/dispatch site) | Full enum? | User-input flow |
|---|---|---|---|---|---|
| This memo §2 (engine contract, PM 1306) | Read an ordered version | empty, hit, gap, extremes | private map lookup and cursor | yes, §2 boundary fixtures | no direct user entry |
| This memo §2 (engine contract, PM 1306) | Update and rebalance | insert/replace, absent removal, deletion with zero/one/two children, single/double rotations | immutable map nodes and version roots | yes, §2 structure and fork fixtures | future layout keys determine operation order |

This terminal slice has one observable contract: versions behave as ordered maps within the stated worst-case costs. The BTreeMap oracle exercises the complete artifact independently of P-A0. The later P-A0 delta owns ledger closure, grant creation, heads, selection and C1–C10. The public cursor index performance defect is separately proposed to the page-source program. LC-1c2's three traversal guarantees remain inputs to the later P-A0 delta (PM 1298).
