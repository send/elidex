//! The standalone fragment tree — a layout-output structure separate from the
//! ECS `World` (§15.4.1 "Layer Tree as Independent Structure",
//! `docs/design/en/15-rendering-pipeline.md`).
//!
//! It is **not** an [`EcsDom`](crate::EcsDom) component because the
//! entity↔fragment relationship is **N:M**: one entity (a multicol-spanning
//! box) produces N box fragments (one per column it spans), and — once the
//! committed-next program generalizes this — anonymous line and block boxes are
//! fragments with **no** entity at all. The N:M relation does not fit the ECS
//! "one component per entity" model (§15.4.1, the same reason the layer tree is
//! standalone), so the fragment tree is a sibling field of [`EcsDom`](crate::EcsDom), built by
//! layout as output and read by render.
//!
//! **Scope (Z-1a / Z-1b / C-1):** the tree is populated with multicol mid-break
//! **box** fragments (Z-1b folds the per-column inline **text** into the run-start's
//! `InlineFlow` component — the converged `emit_inline_flow` sink; see
//! `memory/terminal-z-z1b-consume-delta.md`, Option D). **Render now consumes this
//! store** (terminal-Z C-1, the first render consumer): for an entity flagged
//! [`is_consumable`](FragmentTree::is_consumable) (a direct-child IFC mid-break) the
//! paint walk reads its per-column box fragments and emits per-column chrome + clip +
//! content. Still *dark data* (committed-next): the per-column inline-line fold
//! (`FragmentContent::InlineLines`, when it lands), block / flex / grid / table box
//! fragments, the entity-less line / anonymous-block nodes, and making render walk the
//! tree as **primary** (C-1 consumes it as a per-entity router, not yet the walk root).
//! The node types here are the Z-final shape (a tree of fragments); Z-1a populates it
//! flat (no nesting yet).

use std::collections::{hash_map::Entry, HashMap};

use elidex_plugin::{BoxModel, EdgeSizes, Rect, Vector};
use hecs::Entity;

/// Index of a node in a [`FragmentTree`]'s arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FragmentId(pub u32);

/// Provenance of the store's current contents — the phase guard the terminal-Z
/// C-3 geometry seam reads (`EcsDom::screen_geometry`). It answers the question
/// *"does this store reflect a COMPLETED SCREEN layout pass?"* — a **store-global**
/// fact (not per-entity), so it lives on the store rather than as a component.
///
/// A geometry consumer reading box fragments as **screen** geometry needs this
/// because geometry on nodes and in the fragment store is complete only when a pass is:
/// both are partial mid-pass (`EcsDom::begin_layout_pass` clears the store and makes the
/// output on nodes old, and the sweep at the end removes what the pass did not place), and
/// both are **page-relative** during a paged/print render. None of those is a completed screen pass, and the
/// distinction is invisible from the node contents alone — so the **writers** stamp it,
/// under one rule at one granularity: *any write to either geometry source invalidates
/// the phase; only `layout_tree` publishes, at completion*. See the C-3a plan-memo §2.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum StorePhase {
    /// Not trustworthy as screen geometry: mid-pass, re-entrant, probe, paged/print,
    /// or never laid. The default — a fresh / cleared store is not a completed pass.
    #[default]
    Invalid,
    /// The store reflects a COMPLETED screen layout pass. The only state
    /// [`FragmentTree::is_completed_screen`] accepts. Published solely by the screen
    /// `layout_tree` entry at completion (single-publisher invariant).
    CompletedScreen,
}

/// The standalone fragment tree: an arena of [`FragmentNode`]s. Cleared and
/// rebuilt each layout pass (full-from-root relayout is the reconcile — no
/// incremental / staleness model). Root nodes are those with no
/// [`parent`](FragmentNode::parent); Z-1a populates only flat roots.
#[derive(Clone, Debug, Default)]
pub struct FragmentTree {
    nodes: Vec<FragmentNode>,
    /// Entity → box-fragment ids index (D-Z7). Keyed on **box-root** entities
    /// only (`entity == Some(e)` nodes inserted via [`push_box`](Self::push_box));
    /// anonymous line/anon-block nodes (`entity: None`, arriving with the
    /// committed-next inline fold) are **not** indexed — they are reached via
    /// their box parent's [`children`](FragmentNode::children) arena link. Makes
    /// the render router / [`shift_entity`](Self::shift_entity) / `fragments_for`
    /// O(1)-per-entity (the Z-1a `fragments_for` O(nodes) scan the paint walk was
    /// forbidden from calling).
    index: HashMap<Entity, Vec<FragmentId>>,
    /// Container → the nodes that its layout made
    /// ([`container`](FragmentNode::container)).
    made_by: HashMap<Entity, Vec<FragmentId>>,
    /// Provenance guard for the screen-geometry seam (terminal-Z C-3a). Demoted at every
    /// write to either geometry source — [`clear`](Self::clear) / `invalidate_on_write`
    /// (private) for the store, and [`invalidate`](Self::invalidate) from
    /// `EcsDom::put_output` / `output_mut` / `take_output` for the output on nodes — and
    /// promoted only by
    /// [`publish_completed_screen`](Self::publish_completed_screen), which only
    /// `layout_tree` calls; read by
    /// `EcsDom::screen_geometry` via [`is_completed_screen`](Self::is_completed_screen).
    /// `Default = Invalid`, so a freshly-constructed store is never mistaken for a
    /// completed pass. Additive to the existing render consumers (which read
    /// `fragments_for` / `is_consumable` directly and do not consult this).
    phase: StorePhase,
}

/// One node of the [`FragmentTree`]. The fields are the Z-final tree shape;
/// Z-1a populates box fragments **flat** (`parent: None`, `children: []`, every
/// node a root), with nesting (line / anonymous-block children) added by the
/// committed-next program.
#[derive(Clone, Debug)]
pub struct FragmentNode {
    /// This node's id (its index in the arena).
    pub id: FragmentId,
    /// Parent node, or `None` for a root. Flat (always `None`) in Z-1a.
    pub parent: Option<FragmentId>,
    /// Child nodes in order. Empty in Z-1a.
    pub children: Vec<FragmentId>,
    /// The DOM entity this fragment realizes. `None` for anonymous fragments
    /// (line boxes, anonymous block boxes) — the entity-less half of the N:M
    /// relation, arriving with the committed-next generalization. Z-1a box
    /// fragments are always `Some`.
    pub entity: Option<Entity>,
    /// The multicol container whose layout made this node and whose columns
    /// [`fragmentainer`](Self::fragmentainer) counts.
    pub container: Entity,
    /// Fragmentainer index this fragment lives in (multicol column index; 0 for
    /// the first column). Unifies with paged media's page-number generation
    /// when paged folds into the store (committed-next).
    pub fragmentainer: u32,
    /// Whether render consumes this fragment's entity **per-fragment** (the C-1
    /// fragment-walk router signal): set iff this box's mid-break IFC lines were
    /// drained into a per-column `InlineFlow` carrier (`flow_groups` non-empty) at
    /// [`push_box`](FragmentTree::push_box) time — a **direct-child IFC mid-break**,
    /// the one category whose per-column chrome + clip + content render must emit
    /// (css-break-3 §5.4, css-multicol-1 §8.1). A **nested-block / deeper-IFC**
    /// mid-break writes box geometry but no carrier ⇒ `false` ⇒ render's single
    /// `LayoutBox` arm (G11). Box-fragment *presence* alone is NOT the signal — the
    /// carrier-drain is. Stored **per node** (not a per-entity side-set) so an upsert
    /// re-lay that replaces this `(entity, fragmentainer)` with a non-consumable
    /// snapshot updates the flag in place; [`is_consumable`](FragmentTree::is_consumable)
    /// ORs over the entity's *current* nodes, so it cannot go stale.
    pub consumable: bool,
    /// What this node carries.
    pub content: FragmentContent,
}

impl FragmentNode {
    /// The border box of this fragment, in absolute coordinates.
    #[must_use]
    pub fn border_box(&self) -> Rect {
        let FragmentContent::Box(fragment) = &self.content;
        fragment.border_box()
    }
}

/// What a [`FragmentNode`] carries. Z-1a / Z-1b need only [`Box`](Self::Box); the
/// per-column IFC line fold (`InlineLines`) and the block / flex / grid / table
/// specializations arrive in the committed-next program (the first render consumer
/// of this store) — variants are *added*, never reshaping the existing one.
#[derive(Clone, Debug)]
pub enum FragmentContent {
    /// A box fragment: this entity's box model for this fragmentainer, in
    /// **absolute** coords (already column-offset, so render reads it without a
    /// transform).
    ///
    /// Ancestor reposition (Z-1b-0, P2): an ancestor subtree shift
    /// (`shift_descendants` — relpos / margin-collapse / an outer multicol's
    /// column shift) moves these coords too, via
    /// [`shift_entity`](FragmentTree::shift_entity), so a multicol nested inside a
    /// later-shifted subtree stays absolute-correct. The multicol's OWN
    /// column-positioning shift does NOT move them (they are born-absolute, offset
    /// baked at commit) — it uses the fragment-excluding shifter.
    Box(BoxFragment),
}

/// Box-model geometry for one `(entity, fragmentainer)` box fragment — the
/// box-model fields of [`elidex_plugin::LayoutBox`] minus its component-era
/// `layout_generation` (the node's [`fragmentainer`](FragmentNode::fragmentainer)
/// replaces it).
#[derive(Clone, Debug, PartialEq)]
pub struct BoxFragment {
    /// Content area (absolute coords).
    pub content: Rect,
    /// Padding widths.
    pub padding: EdgeSizes,
    /// Border widths.
    pub border: EdgeSizes,
    /// Margin widths.
    pub margin: EdgeSizes,
    /// First baseline offset from the content-box top edge (`None` if none).
    pub first_baseline: Option<f32>,
}

impl BoxModel for BoxFragment {
    fn content(&self) -> Rect {
        self.content
    }
    fn padding(&self) -> EdgeSizes {
        self.padding
    }
    fn border(&self) -> EdgeSizes {
        self.border
    }
    fn margin(&self) -> EdgeSizes {
        self.margin
    }
}

impl From<&elidex_plugin::LayoutBox> for BoxFragment {
    /// Project a [`LayoutBox`](elidex_plugin::LayoutBox) to its box-fragment
    /// geometry, dropping the component-era `layout_generation` (the node's
    /// `fragmentainer` discriminates instead). The single source of the
    /// `LayoutBox`↔`BoxFragment` field correspondence — a new box-model field on
    /// `LayoutBox` surfaces here.
    fn from(lb: &elidex_plugin::LayoutBox) -> Self {
        Self {
            content: lb.content,
            padding: lb.padding,
            border: lb.border,
            margin: lb.margin,
            first_baseline: lb.first_baseline,
        }
    }
}

impl FragmentTree {
    /// Remove all nodes — called at the start of each layout pass (the tree is
    /// rebuilt from scratch every pass; full-from-root relayout is the reconcile).
    ///
    /// Also `invalidate()`s the `phase` guard **by construction**: an emptied store
    /// is definitionally not a completed screen pass, so a cleared store can never
    /// read as valid screen geometry regardless of caller ordering (a future
    /// teardown/navigation `clear()` without a preceding `invalidate()` is safe).
    /// This does not weaken the single-publisher rule — only `layout_tree` ever
    /// re-`publish`es after clearing + laying out (plan-memo §2).
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.index.clear();
        self.made_by.clear();
        self.phase = StorePhase::Invalid;
    }

    // ---- Provenance guard (terminal-Z C-3a screen-geometry seam) ----

    /// Mark the store as **not** a completed screen pass.
    ///
    /// The production callers are `EcsDom::put_output` / `output_mut` / `take_output` and
    /// the sweep, through which all layout output on nodes is written: the component half of the one
    /// rule (`invalidate_on_write`, private, is the store half). Both fire *at the write*,
    /// so the rule holds at one granularity with no caller obligation anywhere.
    ///
    /// No layout entry and no dispatcher marks. `layout_tree` invalidates by construction
    /// via [`clear`](Self::clear); `layout_fragmented_with_tokens` and
    /// `dispatch_layout_child` do nothing at all, because whatever they end up writing
    /// invalidates itself. Two earlier revisions did otherwise — entry marks, then a
    /// `dispatch_layout_child` bracket — and both were superseded: see plan §2 for why
    /// each was the wrong site (the entry marks were the *One issue, one way* strangler
    /// state; the bracket was simultaneously bypassable and over-eager).
    ///
    /// Idempotent; redundant calls are harmless (only `publish_completed_screen` moves
    /// the phase the other way).
    pub fn invalidate(&mut self) {
        self.phase = StorePhase::Invalid;
    }

    /// Mark the store as reflecting a **completed screen** layout pass. **Single
    /// publisher**, now structurally: this is `pub(crate)`, and the only caller is
    /// [`EcsDom::screen_layout_pass`](crate::EcsDom::screen_layout_pass) — the
    /// clear→lay-out→publish bracket. No paged/probe path publishes, so a page-relative
    /// or mid-pass store can never read as screen geometry (plan-memo §2).
    ///
    /// It was `pub` until Codex PR#488 R6 observed that `FragmentTree` and
    /// `EcsDom::fragment_tree_mut()` are both public, so "only `layout_tree` publishes"
    /// was a review convention sitting inside a PR whose whole argument is that such
    /// conventions must become structure. ⚠ The bracket **narrows** rather than seals:
    /// `screen_layout_pass(|_| {})` still publishes an emptied store. A true seal is not
    /// reachable — the legitimate publisher (`elidex_layout::layout_tree`) is DOWNSTREAM
    /// of this crate, so no capability token minted here could be given to it and
    /// withheld from everyone else. What the bracket does buy: publication is no longer
    /// reachable without clearing first, there is exactly one named site, and the raw
    /// `fragment_tree_mut().publish…()` path is gone from every other crate.
    ///
    /// The single-publisher rule is not load-bearing on its own — a publish survives
    /// only until the next write to EITHER of the seam's two geometry sources, and both
    /// are covered by construction:
    ///
    /// * **store** — every content mutator here calls `invalidate_on_write` (private).
    /// * **layout output on nodes** (the `LayoutBox` among it) — every write goes through
    ///   `EcsDom::put_output` / `output_mut` / `take_output`, which call
    ///   [`invalidate`](Self::invalidate), and the D4 trip-wire's wire #5 rejects a raw
    ///   `insert_one(e, LayoutBox { … })` / `get::<&mut LayoutBox>`.
    ///
    /// Both fire **at the write**, so neither rests on a caller remembering anything.
    /// Without the second, a dirty-subtree or probe relayout of an ordinary non-multicol
    /// box would rewrite components while leaving `CompletedScreen` standing, and the
    /// projection would serve a MIXED GENERATION — this pass's component geometry beside
    /// the previous pass's fragments (Codex PR#488 R1).
    ///
    /// ⚠ An intermediate revision put the component guard at
    /// `elidex_layout::dispatch_layout_child` instead. That was wrong in *both*
    /// directions — bypassable (the algorithms below it are `pub` and called directly
    /// cross-crate) and over-eager (it demoted on `display: contents`, which writes
    /// nothing). Both are one root: the guard was not where the write is. Neither
    /// direction was testable while it stood; both are pinned now
    /// (`a_write_that_bypasses_the_dispatcher_still_invalidates`,
    /// `a_boxless_dispatch_after_publish_leaves_the_phase_alone`).
    pub(crate) fn publish_completed_screen(&mut self) {
        self.phase = StorePhase::CompletedScreen;
    }

    /// Whether the store reflects a completed screen pass — the gate
    /// `EcsDom::screen_geometry` checks before handing out a readable projection.
    /// `false` (mid-pass / re-entrant / probe / paged / never-laid) is a signal
    /// **distinct** from per-entity box-absence: it fails the whole projection, not a
    /// single entity's lookup (plan-memo §1 req 3 / §2 I-phase).
    #[must_use]
    pub fn is_completed_screen(&self) -> bool {
        self.phase == StorePhase::CompletedScreen
    }

    /// Every CONTENT mutation invalidates the phase, so `CompletedScreen` means
    /// "published after the last write" **by construction** rather than by callers
    /// keeping their side of a protocol.
    ///
    /// Without this the single-publisher invariant is only as strong as the review
    /// convention around it: `fragment_tree_mut()` is public, and
    /// `elidex_layout::dispatch_layout_child` — which reaches
    /// [`push_box`](Self::push_box) / [`remove_made_by`](Self::remove_made_by) /
    /// [`shift_entity`](Self::shift_entity) via multicol — is `pub`, re-exported, and
    /// already called cross-crate from `elidex-render`'s paged Phase 2. Such a caller
    /// (incremental / dirty-subtree relayout is the obvious one) would otherwise inherit a
    /// stale `CompletedScreen` with no compile error and no failing test. CLAUDE.md
    /// *"Security by structure, not review convention"* — the same argument the seam's
    /// phase guard already makes for the READ side, applied to the WRITE side.
    ///
    /// **Write-conditional, deliberately.** A mutator that writes nothing must NOT demote
    /// a published store: the store still holds exactly the pass that was published, so
    /// `Some` is the truthful answer, and demoting would force a needless full relayout
    /// (`remove_made_by`'s no-op guard here, and
    /// `a_zero_write_paged_early_return_leaves_the_phase_alone` on the layout side). The
    /// component half is conditional in the same sense and for the same reason — it fires
    /// from the write chokepoint, so a pass that writes no `LayoutBox` (`display:
    /// contents`) does not demote either.
    fn invalidate_on_write(&mut self) {
        self.phase = StorePhase::Invalid;
    }

    /// `true` if the tree has no nodes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Remove the nodes that an earlier layout of `container` made. A container calls this
    /// once in each layout that is not a probe, before it fills its first column: a box can
    /// be in fewer columns now, or whole in one, and [`push_box`](Self::push_box) does not
    /// reach the nodes that are too many. The nodes of a container inside `container` name
    /// that one and stay.
    ///
    /// The arena keeps the nodes until the next [`clear`](Self::clear), because an id is a
    /// place in it; only the indices forget them.
    pub fn remove_made_by(&mut self, container: Entity) {
        // A call that removes nothing leaves a published store published.
        let Some(ids) = self.made_by.remove(&container) else {
            return;
        };
        self.invalidate_on_write();
        for id in ids {
            let Some(entity) = self.nodes[id.0 as usize].entity else {
                continue;
            };
            if let Entry::Occupied(mut of_entity) = self.index.entry(entity) {
                let nodes = &self.nodes;
                of_entity
                    .get_mut()
                    .retain(|id| nodes[id.0 as usize].container != container);
                if of_entity.get().is_empty() {
                    of_entity.remove();
                }
            }
        }
    }

    /// Upsert a root box fragment for `entity` in fragmentainer `fragmentainer` of
    /// `container`, returning its id. Z-1a fragments are flat roots (no parenting yet).
    ///
    /// **Upsert, not append** (last definitive write wins, keyed on
    /// `(entity, container, fragmentainer)`): a subtree can be laid out more than once within
    /// a single layout pass — a multicol child attempted in one column then
    /// deferred and re-laid in the next, a table cell's height-probe + final
    /// relayout, a flex item's measure + reposition — and each definitive lay
    /// re-commits the same `(entity, fragmentainer)` fragment. Replacing rather
    /// than appending keeps exactly one fragment per `(entity, fragmentainer)` at
    /// its final position, mirroring how the `InlineFlow`/`LayoutBox` components
    /// use `insert_one` (replace). (Throwaway *probe* re-lays are suppressed
    /// upstream by `is_probe`; this dedups the unavoidable definitive re-lays.)
    ///
    /// `consumable` records (per node) whether render consumes this `(entity,
    /// fragmentainer)` fragment **per-fragment** — `true` iff this box's mid-break IFC
    /// lines were drained into a per-column carrier (`flow_groups` non-empty = a
    /// direct-child IFC mid-break), `false` for nested-block / deeper-IFC mid-break
    /// (box geometry only, no per-column content). See
    /// [`is_consumable`](Self::is_consumable). Stored on the node: an upsert re-lay
    /// that replaces this `(entity, fragmentainer)` with a non-consumable snapshot
    /// **updates the flag in place** (no stale per-entity latch), and `is_consumable`
    /// ORs over the entity's current nodes.
    #[allow(clippy::cast_possible_truncation)]
    pub fn push_box(
        &mut self,
        entity: Entity,
        container: Entity,
        fragmentainer: u32,
        box_fragment: BoxFragment,
        consumable: bool,
    ) -> FragmentId {
        self.invalidate_on_write();
        // Replace an existing (entity, fragmentainer) node if one is present — the
        // `consumable` flag is overwritten alongside the geometry, so a re-lay that
        // drops the carrier flips the node to non-consumable (no stale latch).
        if let Some(ids) = self.index.get(&entity) {
            for &id in ids {
                let node = &mut self.nodes[id.0 as usize];
                if node.container == container && node.fragmentainer == fragmentainer {
                    node.content = FragmentContent::Box(box_fragment);
                    node.consumable = consumable;
                    return id;
                }
            }
        }
        let id = FragmentId(self.nodes.len() as u32);
        self.nodes.push(FragmentNode {
            id,
            parent: None,
            children: Vec::new(),
            entity: Some(entity),
            container,
            fragmentainer,
            consumable,
            content: FragmentContent::Box(box_fragment),
        });
        self.index.entry(entity).or_default().push(id);
        self.made_by.entry(container).or_default().push(id);
        id
    }

    /// All box fragments for `entity` (one per fragmentainer it spans), in
    /// insertion (fragmentainer) order. Empty for a non-fragmented / non-store
    /// entity — the **positive presence** of a fragment is the render router
    /// (Z-1b), never `LayoutBox`-absence.
    ///
    /// O(1)-keyed via the D-Z7 entity index (box-roots only), so the committed-next
    /// render router may call it per entity inside the paint walk. Anonymous
    /// `InlineLines` child nodes are NOT returned here — they are reached via a
    /// box node's [`children`](FragmentNode::children) arena link.
    pub fn fragments_for(&self, entity: Entity) -> impl Iterator<Item = &FragmentNode> {
        self.index
            .get(&entity)
            .into_iter()
            .flatten()
            .map(move |id| &self.nodes[id.0 as usize])
    }

    /// The fragment of `entity` in this column of `container`, or its last one there if the
    /// column is `None` or has none. The cost does not depend on the number of fragments.
    ///
    /// A layout of `container` pushes the fragments of a box in the order of the columns and
    /// without a gap: a box that breaks out of a column is the first one laid out in the next.
    /// All of them are of one container, the one that the box is a child of.
    #[must_use]
    pub fn fragment_or_last(
        &self,
        entity: Entity,
        container: Entity,
        column: Option<u32>,
    ) -> Option<&FragmentNode> {
        let ids = self.index.get(&entity)?;
        let node = |id: &FragmentId| &self.nodes[id.0 as usize];
        let (first, last) = (node(ids.first()?), node(ids.last()?));
        debug_assert!(
            first.container == last.container
                && first.fragmentainer as usize + ids.len() == last.fragmentainer as usize + 1,
            "the fragments of a box are in successive columns of one container"
        );
        let in_column = column
            .and_then(|column| column.checked_sub(first.fragmentainer))
            .and_then(|index| ids.get(index as usize));
        Some(in_column.map_or(last, node)).filter(|node| node.container == container)
    }

    /// Whether render consumes `entity`'s box fragments **per-fragment** (the C-1
    /// fragment-walk router signal). `true` iff a [`push_box`](Self::push_box) for
    /// this entity passed `consumable = true` (its mid-break IFC lines were drained
    /// into a per-column carrier — a direct-child IFC mid-break). `false` for a
    /// non-store entity, or a nested-block / deeper-IFC mid-break whose box fragments
    /// exist but carry no per-column content (those ride render's single `LayoutBox`
    /// arm). `consumable ⟹ fragments_for non-empty` (the flag lives on a node, only
    /// set alongside a push). Reads the entity's **current** nodes, so a re-lay that
    /// replaced a carrier snapshot with a non-consumable one is reflected at once — no
    /// stale latch; the store is also cleared each pass.
    #[must_use]
    pub fn is_consumable(&self, entity: Entity) -> bool {
        self.fragments_for(entity).any(|n| n.consumable)
    }

    /// Shift all box fragments of `entity` by physical `delta` (P2 — keep store
    /// coords absolute-correct after an ancestor subtree shift). Mirrors the
    /// `LayoutBox`/`InlineFlow` arms of block layout's `shift_descendants`, called
    /// per visited entity; O(1) per entity via the index. A box origin shifts by
    /// the raw physical `delta` (a [`Rect`] origin is physical, exactly like
    /// `LayoutBox.content.origin`). The anonymous `InlineLines` child nodes (the
    /// committed-next inline fold) are reached via the box node's `children` arena
    /// link and shift with the writing-mode-projected delta — added with that
    /// variant; Z-1a / Z-1b has box nodes only.
    pub fn shift_entity(&mut self, entity: Entity, delta: Vector) {
        // The id list is tiny (one box per spanned column); clone it so we can
        // mutate `self.nodes` without holding the `self.index` borrow. Every
        // indexed id is a box root (the index keys box-roots only), so the match
        // is irrefutable today; the committed-next `InlineLines` variant turns this
        // into a match whose lines arm applies the WM-projected delta (those nodes
        // are reached via `children`, not the index).
        let Some(ids) = self.index.get(&entity).cloned() else {
            return;
        };
        // Only AFTER the early return — an entity with no fragments writes nothing,
        // so it must not invalidate a legitimately-published store.
        self.invalidate_on_write();
        for id in ids {
            let FragmentContent::Box(bf) = &mut self.nodes[id.0 as usize].content;
            bf.content.origin += delta;
        }
    }

    /// All nodes (the committed-next render-walk entry; Z-1a tests read it).
    /// Root nodes are those whose [`parent`](FragmentNode::parent) is `None`.
    #[must_use]
    pub fn nodes(&self) -> &[FragmentNode] {
        &self.nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_plugin::{EdgeSizes, Point, Rect, Size};

    fn box_at(x: f32) -> BoxFragment {
        BoxFragment {
            content: Rect::from_origin_size(Point::new(x, 0.0), Size::new(100.0, 50.0)),
            padding: EdgeSizes::default(),
            border: EdgeSizes::default(),
            margin: EdgeSizes::default(),
            first_baseline: None,
        }
    }

    fn entity(world: &mut hecs::World) -> Entity {
        world.spawn(())
    }

    #[test]
    fn push_box_is_a_flat_root_with_fragmentainer_stamp() {
        let mut w = hecs::World::new();
        let e = entity(&mut w);
        let mut tree = FragmentTree::default();
        assert!(tree.is_empty());

        let id = tree.push_box(e, e, 1, box_at(300.0), false);

        assert!(!tree.is_empty());
        assert_eq!(tree.nodes().len(), 1);
        let node = &tree.nodes()[0];
        assert_eq!(node.id, id);
        assert_eq!(
            node.parent, None,
            "Z-1a fragments are flat roots (no parent)"
        );
        assert!(node.children.is_empty(), "flat: no children in Z-1a");
        assert_eq!(node.entity, Some(e));
        assert_eq!(node.fragmentainer, 1);
        let FragmentContent::Box(bf) = &node.content;
        assert_eq!(bf.content.origin.x, 300.0);
    }

    #[test]
    fn fragments_for_returns_all_columns_of_one_entity_in_order() {
        let mut w = hecs::World::new();
        let span = entity(&mut w);
        let other = entity(&mut w);
        let mut tree = FragmentTree::default();
        // A spanning entity with one fragment per column it crosses.
        tree.push_box(span, span, 0, box_at(0.0), false);
        tree.push_box(other, other, 0, box_at(0.0), false); // interleaved unrelated node
        tree.push_box(span, span, 1, box_at(300.0), false);

        let cols: Vec<u32> = tree.fragments_for(span).map(|n| n.fragmentainer).collect();
        assert_eq!(
            cols,
            vec![0, 1],
            "all of span's fragments, in insertion order"
        );
        assert_eq!(
            tree.fragments_for(other).count(),
            1,
            "fragments_for is entity-scoped"
        );
        let unrelated = entity(&mut w);
        assert_eq!(
            tree.fragments_for(unrelated).count(),
            0,
            "absent entity ⇒ no fragments (the positive-presence render router signal)"
        );
    }

    #[test]
    fn fragment_or_last_finds_the_column_of_a_box() {
        let mut w = hecs::World::new();
        let [span, other, container] = [(); 3].map(|()| entity(&mut w));
        let mut tree = FragmentTree::default();
        for column in 3..900 {
            tree.push_box(span, container, column, box_at(0.0), false);
            tree.push_box(other, container, column + 1, box_at(0.0), false);
        }
        let column = |column| {
            let node = tree.fragment_or_last(span, container, column)?;
            assert_eq!(node.entity, Some(span));
            Some(node.fragmentainer)
        };
        let asked = [Some(3), Some(400), Some(899), Some(2), Some(900), None];
        let found = [3, 400, 899, 899, 899, 899].map(Some);
        assert_eq!(asked.map(column), found);
        assert!(tree.fragment_or_last(span, other, Some(3)).is_none());
        assert!(tree.fragment_or_last(container, container, None).is_none());
    }

    #[test]
    fn clear_empties_the_tree_for_the_next_pass() {
        let mut w = hecs::World::new();
        let e = entity(&mut w);
        let mut tree = FragmentTree::default();
        tree.push_box(e, e, 0, box_at(0.0), false);
        tree.push_box(e, e, 1, box_at(300.0), false);
        assert_eq!(tree.nodes().len(), 2);

        tree.clear();

        assert!(tree.is_empty());
        assert_eq!(tree.nodes().len(), 0);
        assert_eq!(tree.fragments_for(e).count(), 0);
        // The D-Z7 index is cleared alongside the arena (else a stale id would
        // dangle into the rebuilt arena next pass).
        let again = entity(&mut w);
        tree.push_box(again, again, 0, box_at(0.0), false);
        assert_eq!(tree.fragments_for(again).count(), 1);
        assert_eq!(
            tree.fragments_for(e).count(),
            0,
            "old entity gone after clear"
        );
    }

    #[test]
    fn shift_entity_moves_all_box_fragments_of_one_entity() {
        use elidex_plugin::Vector;
        let mut w = hecs::World::new();
        let span = entity(&mut w);
        let other = entity(&mut w);
        let mut tree = FragmentTree::default();
        tree.push_box(span, span, 0, box_at(0.0), false);
        tree.push_box(other, other, 0, box_at(10.0), false);
        tree.push_box(span, span, 1, box_at(300.0), false);

        tree.shift_entity(span, Vector::new(5.0, 7.0));

        let xs: Vec<f32> = tree
            .fragments_for(span)
            .map(|n| {
                let FragmentContent::Box(bf) = &n.content;
                (bf.content.origin.x, bf.content.origin.y)
            })
            .map(|(x, _)| x)
            .collect();
        assert_eq!(
            xs,
            vec![5.0, 305.0],
            "both of span's fragments shifted by +5 x"
        );
        let ys: Vec<f32> = tree
            .fragments_for(span)
            .map(|n| {
                let FragmentContent::Box(bf) = &n.content;
                bf.content.origin.y
            })
            .collect();
        assert_eq!(ys, vec![7.0, 7.0], "both shifted by +7 y");
        // The unrelated entity is untouched (index is entity-scoped).
        let FragmentContent::Box(o) = &tree.fragments_for(other).next().unwrap().content;
        assert_eq!((o.content.origin.x, o.content.origin.y), (10.0, 0.0));
    }

    #[test]
    fn shift_entity_absent_is_noop() {
        use elidex_plugin::Vector;
        let mut w = hecs::World::new();
        let e = entity(&mut w);
        let absent = entity(&mut w);
        let mut tree = FragmentTree::default();
        tree.push_box(e, e, 0, box_at(0.0), false);
        tree.shift_entity(absent, Vector::new(5.0, 5.0));
        let FragmentContent::Box(bf) = &tree.fragments_for(e).next().unwrap().content;
        assert_eq!((bf.content.origin.x, bf.content.origin.y), (0.0, 0.0));
    }

    #[test]
    fn consumable_flag_is_recorded_per_entity_and_latches_or() {
        let mut w = hecs::World::new();
        let ifc = entity(&mut w); // direct-child IFC mid-break (consumable)
        let nested = entity(&mut w); // nested-block mid-break (box only)
        let mut tree = FragmentTree::default();

        // The IFC span: one column without a carrier (false) then one with (true).
        // The flag must LATCH to true (OR across the entity's per-column pushes).
        tree.push_box(ifc, ifc, 0, box_at(0.0), false);
        tree.push_box(ifc, ifc, 1, box_at(300.0), true);
        // The nested-block span: box fragments but never a carrier ⇒ NOT consumable.
        tree.push_box(nested, nested, 0, box_at(0.0), false);
        tree.push_box(nested, nested, 1, box_at(300.0), false);

        assert!(
            tree.is_consumable(ifc),
            "any column with a drained carrier ⇒ entity is consumable (OR latch)"
        );
        assert!(
            !tree.is_consumable(nested),
            "box-fragment presence without a carrier ⇒ NOT consumable (rides LayoutBox arm)"
        );
        let absent = entity(&mut w);
        assert!(
            !tree.is_consumable(absent),
            "non-store entity ⇒ not consumable"
        );
    }

    #[test]
    fn clear_resets_the_consumable_set() {
        let mut w = hecs::World::new();
        let e = entity(&mut w);
        let mut tree = FragmentTree::default();
        tree.push_box(e, e, 0, box_at(0.0), true);
        assert!(tree.is_consumable(e));

        tree.clear();

        assert!(
            !tree.is_consumable(e),
            "consumable set is cleared with the arena each pass (no staleness)"
        );
    }

    #[test]
    fn upsert_relay_flips_consumable_in_place_no_stale_latch() {
        // Codex PR#321 R1 (F5): a definitive re-lay can replace an (entity,
        // fragmentainer) node within one pass — a mid-break child attempted in one
        // column then re-laid whole. The per-node flag must be OVERWRITTEN on the
        // upsert, so an entity that drops its carrier flips to non-consumable. A
        // per-entity OR-latch side-set could not un-latch and would leave it stale.
        let mut w = hecs::World::new();
        let e = entity(&mut w);
        let mut tree = FragmentTree::default();

        // First definitive lay: this column carriers ⇒ consumable.
        tree.push_box(e, e, 0, box_at(0.0), true);
        assert!(tree.is_consumable(e));

        // Re-lay replaces (e, 0) with a non-carrier snapshot ⇒ must flip to false.
        tree.push_box(e, e, 0, box_at(0.0), false);
        assert_eq!(tree.fragments_for(e).count(), 1, "upsert, not append");
        assert!(
            !tree.is_consumable(e),
            "the upsert overwrites the node's consumable flag in place — no stale latch"
        );
    }

    #[test]
    fn remove_made_by_drops_orphaned_fragments_on_a_shrinking_relay() {
        // Codex PR#321 R4 (F4): a definitive re-lay that shrinks an entity's span
        // (3 spanned columns → 2) must not leave the col-2 node behind — upsert only
        // overwrites matching (entity, fragmentainer) keys, and the router ORs over
        // all of `fragments_for`, so a stale higher-fragmentainer node would keep the
        // entity consumable AND paint a phantom column. The committer calls
        // `remove_made_by` before re-pushing the current span.
        let mut w = hecs::World::new();
        let e = entity(&mut w);
        let mut tree = FragmentTree::default();

        // First lay: spans 3 columns, all carriers.
        tree.push_box(e, e, 0, box_at(0.0), true);
        tree.push_box(e, e, 1, box_at(300.0), true);
        tree.push_box(e, e, 2, box_at(600.0), true);
        assert_eq!(tree.fragments_for(e).count(), 3);

        // Definitive re-lay shrinks to 2 columns: remove, then re-push the new span.
        tree.remove_made_by(e);
        tree.push_box(e, e, 0, box_at(0.0), true);
        tree.push_box(e, e, 1, box_at(300.0), true);

        let cols: Vec<u32> = tree.fragments_for(e).map(|n| n.fragmentainer).collect();
        assert_eq!(
            cols,
            vec![0, 1],
            "the orphaned col-2 fragment is gone — no phantom column painted"
        );
        assert!(tree.is_consumable(e));
    }

    #[test]
    fn remove_made_by_takes_the_nodes_of_one_container() {
        let mut w = hecs::World::new();
        let [outer, inner, broken, deep, other] = [(); 5].map(|()| entity(&mut w));
        let mut tree = FragmentTree::default();
        for column in 0..2 {
            tree.push_box(broken, outer, column, box_at(0.0), true);
            tree.push_box(deep, outer, column, box_at(0.0), false);
            tree.push_box(other, inner, column, box_at(0.0), true);
        }
        assert!(tree.fragments_for(deep).all(|node| node.container == outer));

        tree.remove_made_by(outer);

        let counts = [broken, deep, other].map(|e| tree.fragments_for(e).count());
        assert_eq!(counts, [0, 0, 2]);
        // The next layout of the outer container starts from nothing.
        tree.push_box(broken, outer, 0, box_at(0.0), false);
        assert_eq!(tree.fragments_for(broken).count(), 1);
        tree.remove_made_by(inner);
        tree.remove_made_by(outer);
        let counts = [broken, deep, other].map(|e| tree.fragments_for(e).count());
        assert_eq!(counts, [0, 0, 0]);
    }

    #[test]
    fn phase_defaults_invalid_and_transitions_only_on_explicit_writes() {
        // The provenance guard (terminal-Z C-3a). A fresh / cleared store is NOT a
        // completed screen pass — the seam's phase gate must never mistake it for one.
        let mut tree = FragmentTree::default();
        assert!(
            !tree.is_completed_screen(),
            "Default = Invalid — a fresh store is not a completed pass"
        );

        // `layout_tree` publishes at completion — the single publisher.
        tree.publish_completed_screen();
        assert!(tree.is_completed_screen());

        // A write of layout output on a node demotes it: `EcsDom::put_output` /
        // `output_mut` / `take_output` call this, so any pass that actually writes geometry (screen
        // re-entry, paged, probe) clears a stale `CompletedScreen` before it can be read.
        tree.invalidate();
        assert!(
            !tree.is_completed_screen(),
            "a component write clears a stale CompletedScreen"
        );

        // clear() invalidates by construction: an emptied store is definitionally
        // not a completed pass, so a clear on a published store is safe regardless of
        // caller ordering (only layout_tree re-publishes, after clearing + laying out).
        tree.publish_completed_screen();
        tree.clear();
        assert!(
            !tree.is_completed_screen(),
            "clear() invalidates the phase — a cleared store is never a completed pass"
        );
    }

    #[test]
    fn every_content_mutator_invalidates_a_published_store() {
        // `CompletedScreen` must mean "published after the LAST write", by construction
        // — not "callers kept their side of a protocol". `fragment_tree_mut()` is
        // public and `dispatch_layout_child` (which reaches these mutators via multicol)
        // is `pub` and already called cross-crate, so a writer that forgets to
        // invalidate must not be able to leave a stale green phase behind.
        let mut world = hecs::World::new();
        let e = entity(&mut world);
        let f = entity(&mut world);

        let mut tree = FragmentTree::default();
        tree.publish_completed_screen();
        tree.push_box(e, e, 0, box_at(0.0), false);
        assert!(
            !tree.is_completed_screen(),
            "push_box invalidates — a written store is not a published one"
        );

        tree.publish_completed_screen();
        tree.shift_entity(e, Vector::new(1.0, 1.0));
        assert!(
            !tree.is_completed_screen(),
            "shift_entity invalidates — it moves committed geometry"
        );

        tree.publish_completed_screen();
        tree.remove_made_by(e);
        assert!(
            !tree.is_completed_screen(),
            "remove_made_by invalidates — it drops committed geometry"
        );

        // ...but a mutator that writes NOTHING must not invalidate: demoting a
        // legitimately-published store there would be a spurious phase failure that
        // closes `screen_geometry()` engine-wide for a frame that really did complete.
        // Both no-op mutators are pinned — every layout of a multicol container calls
        // `remove_made_by`.
        tree.publish_completed_screen();
        tree.shift_entity(f, Vector::new(1.0, 1.0));
        assert!(
            tree.is_completed_screen(),
            "a no-op shift_entity (entity has no fragments) leaves the phase alone"
        );

        tree.publish_completed_screen();
        tree.remove_made_by(f);
        assert!(
            tree.is_completed_screen(),
            "a no-op remove_made_by (a container without nodes) leaves the phase alone"
        );
    }
}
