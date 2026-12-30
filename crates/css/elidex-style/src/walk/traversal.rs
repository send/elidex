//! Pre-order style resolution. Only a live ancestor can own a sheet used
//! by the current node, so stack indices survive vector reallocations.
use super::{
    child_display, host_stylesheet, is_generated_pseudo, resolve_and_attach_style, resolve_style,
    ComputedStyle, Display, EcsDom, ElementSheets, Entity, ResolveContext, ShadowCascade,
    SlotRuleScope, Stylesheet, WalkState,
};
use elidex_ecs::{SlotExpansion, StructuralStop};

/// What entering a node does with its style. Everything else about entering is the same for
/// a pass and for a path, so that both resolve one style.
trait Visit {
    /// Whether the children of an entered node are asked for.
    const DESCENDS: bool;
    fn dom(&self) -> &EcsDom;
    /// May renew the slot projections, which are derived from the tree.
    fn expand(&mut self, slot: Entity) -> Result<Option<SlotExpansion>, StructuralStop>;
    /// The style that children inherit, and their font context.
    fn style(
        &mut self,
        entity: Entity,
        sheets: ElementSheets<'_>,
        parent: &ComputedStyle,
        state: &WalkState<'_>,
        shadow: &ShadowCascade<'_>,
    ) -> (ComputedStyle, ResolveContext);
}

/// Writes the style, the animation declarations and the generated nodes.
struct Publish<'d>(&'d mut EcsDom);

impl Visit for Publish<'_> {
    const DESCENDS: bool = true;
    fn dom(&self) -> &EcsDom {
        self.0
    }
    fn expand(&mut self, slot: Entity) -> Result<Option<SlotExpansion>, StructuralStop> {
        self.0.slot_expansion(slot)
    }
    fn style(
        &mut self,
        entity: Entity,
        sheets: ElementSheets<'_>,
        parent: &ComputedStyle,
        state: &WalkState<'_>,
        shadow: &ShadowCascade<'_>,
    ) -> (ComputedStyle, ResolveContext) {
        resolve_and_attach_style(self.0, entity, sheets, parent, state, shadow)
    }
}

struct Resolve<'d>(&'d mut EcsDom);

impl Visit for Resolve<'_> {
    const DESCENDS: bool = false;
    fn dom(&self) -> &EcsDom {
        self.0
    }
    fn expand(&mut self, slot: Entity) -> Result<Option<SlotExpansion>, StructuralStop> {
        self.0.slot_expansion(slot)
    }
    fn style(
        &mut self,
        entity: Entity,
        sheets: ElementSheets<'_>,
        parent: &ComputedStyle,
        state: &WalkState<'_>,
        shadow: &ShadowCascade<'_>,
    ) -> (ComputedStyle, ResolveContext) {
        let (style, _, ctx) = resolve_style(self.0, entity, sheets, parent, state, shadow);
        (style, ctx)
    }
}

struct Shadow {
    root: Entity,
    host: Entity,
    outer: Option<usize>,
    depth: usize,
    sheet: Stylesheet,
}

struct Frame {
    entity: Entity,
    style: ComputedStyle,
    saved_ctx: ResolveContext,
    saved_display: Option<Display>,
    children: std::vec::IntoIter<Entity>,
    // None selects document sheets. Assigned children can leave a shadow
    // scope while continuing to inherit from this frame.
    child_scope: Option<usize>,
    shadow: Option<Box<Shadow>>,
    slot_scope: Option<usize>,
    // Consecutive forwarding frames provide the origins for the next child.
    forwarding: usize,
    complete: bool,
    valid_tail: bool,
}

impl Frame {
    // Only a host installs its own index, after storing its sheet. Inherited
    // and outer scopes point farther up the stack. Children leave first.
    // Only a successfully expanded slot extends the consecutive forwarding
    // suffix, so every frame read by slot_rules also has a slot scope.
    // Check the writers with
    // git grep -nE 'child_scope|outer:|forwarding|frame.shadow|stack\.(push|pop)' -- crates/css/elidex-style/src/walk/traversal.rs
    fn shadow(&self) -> &Shadow {
        self.shadow
            .as_deref()
            .expect("scope points to an active shadow host")
    }

    fn accept(&mut self, complete: bool) {
        if self.forwarding != 0 {
            self.complete &= complete;
        }
    }
}

pub(crate) fn walk_tree(
    dom: &mut EcsDom,
    entity: Entity,
    sheets: ElementSheets<'_>,
    parent: &ComputedStyle,
    state: &mut WalkState<'_>,
) {
    let mut visit = Publish(dom);
    let mut remaining = visit.dom().world().len();
    let mut stack: Vec<Frame> = Vec::new();
    let mut next = Some(entity);
    loop {
        if let Some(node) = next.take() {
            if !is_generated_pseudo(visit.dom(), node) && remaining != 0 {
                remaining -= 1;
                if let Some(frame) = enter(&mut visit, node, sheets, parent, state, &stack) {
                    #[cfg(test)]
                    crate::tests::entered_children::enter(node);
                    stack.push(frame);
                } else if let Some(frame) = stack.last_mut() {
                    frame.accept(false);
                }
            } else if let Some(frame) = stack.last_mut() {
                frame.accept(false);
            }
        }
        let Some(frame) = stack.last_mut() else { break };
        if remaining != 0 {
            next = frame.children.next();
            if next.is_some() {
                continue;
            }
        }
        if frame.slot_scope.is_some() {
            state.active_slots.remove(&frame.entity);
        }
        #[cfg(test)]
        crate::tests::entered_children::leave(visit.dom(), frame.entity);
        state.effective_parent = frame.saved_display;
        state.ctx = frame.saved_ctx;
        let complete = frame.complete && frame.valid_tail;
        stack.pop();
        if let Some(parent) = stack.last_mut() {
            parent.accept(complete);
        }
    }
}

/// Resolve the styles of `path`, which leads from the document to an element along the flat
/// tree, without writing any of them. `None` where the walk could not enter a node.
///
/// Each is the one that [`walk_tree`] gives to the node, because a node takes its context from
/// the frames above it, but for two things that the walk carries from node to node: the limit
/// on the CSS of all shadow trees together, which here counts the trees on the path only, and
/// in a damaged tree whether an earlier node of a slot could be entered.
pub(crate) fn resolve_path(
    dom: &mut EcsDom,
    path: impl Iterator<Item = Entity>,
    sheets: ElementSheets<'_>,
    parent: &ComputedStyle,
    state: &mut WalkState<'_>,
) -> Option<Vec<(Entity, ComputedStyle)>> {
    let mut stack: Vec<Frame> = Vec::new();
    for node in path {
        let frame = enter(&mut Resolve(dom), node, sheets, parent, state, &stack)?;
        stack.push(frame);
    }
    Some(stack.into_iter().map(|f| (f.entity, f.style)).collect())
}

fn enter<V: Visit>(
    visit: &mut V,
    entity: Entity,
    document: ElementSheets<'_>,
    initial: &ComputedStyle,
    state: &mut WalkState<'_>,
    stack: &[Frame],
) -> Option<Frame> {
    let scope = stack.last().and_then(|parent| parent.child_scope);
    let slot_scope = scope.filter(|_| visit.dom().is_slot_element(entity));
    if slot_scope.is_some() && !state.active_slots.insert(entity) {
        return None;
    }
    let own = host_stylesheet(visit.dom(), entity, state.total_shadow_css);
    let list;
    let sheets = if let Some(index) = scope {
        let shadow = stack[index].shadow();
        list = [crate::ua::for_document(visit.dom()), &shadow.sheet];
        ElementSheets {
            list: &list,
            base: document.base,
            author_host: Some(shadow.host),
            depth: shadow.depth,
        }
    } else {
        document
    };
    let parent = stack.last().map_or(initial, |f| &f.style);
    let origins = stack
        .last()
        .filter(|f| f.complete)
        .map_or(0, |f| f.forwarding);
    // CSS Shadow 1 §4.1: intermediate slots get their own style. Only the
    // terminal subject and its pseudos need the collected slot rules.
    let element = visit.dom().is_element(entity);
    let slots = if slot_scope.is_some() || !element {
        Vec::new()
    } else {
        slot_rules(stack, origins)
    };
    let (style, ctx) = visit.style(
        entity,
        sheets,
        parent,
        state,
        &ShadowCascade {
            slots: &slots,
            host: own.as_ref(),
        },
    );
    let mut frame = Frame {
        entity,
        style,
        saved_ctx: state.ctx,
        saved_display: state.effective_parent,
        children: Vec::new().into_iter(),
        child_scope: scope,
        shadow: None,
        slot_scope,
        forwarding: 0,
        complete: true,
        valid_tail: true,
    };
    if element {
        state.effective_parent = child_display(frame.style.display, state.effective_parent);
    }
    state.ctx = ctx;
    let dom = visit.dom();
    if let Some(sheet) = own {
        if let Some(root) = dom.get_shadow_root(entity) {
            frame.shadow = Some(Box::new(Shadow {
                root,
                host: entity,
                outer: scope,
                depth: sheets.depth + 1,
                sheet,
            }));
            frame.child_scope = Some(stack.len());
            if V::DESCENDS {
                frame.children = dom.checked_composed_children(entity).0.into_iter();
            }
        }
    } else if let Some(index) = slot_scope {
        let shadow = stack[index].shadow();
        // Reacquire after pseudo generation. A failed child cuts off origins
        // for later siblings, but the expansion status applies only on exit.
        match visit.expand(entity) {
            Ok(Some(step)) if step.origin.root == shadow.root => {
                frame.forwarding = origins + 1;
                if !step.origin.fallback {
                    frame.child_scope = shadow.outer;
                }
                frame.children = step.children.into_iter();
                frame.valid_tail = step.status.is_ok();
            }
            _ => frame.complete = false,
        }
    } else if V::DESCENDS {
        frame.children = dom.checked_structural_children(entity).0.into_iter();
    }
    Some(frame)
}

fn slot_rules(stack: &[Frame], origins: usize) -> Vec<SlotRuleScope<'_>> {
    stack
        .iter()
        .rev()
        .take(origins)
        .map(|f| {
            let shadow = stack[f.slot_scope.expect("forwarding slot")].shadow();
            SlotRuleScope {
                slot: f.entity,
                host: shadow.host,
                sheet: &shadow.sheet,
                depth: shadow.depth,
            }
        })
        .collect()
}
