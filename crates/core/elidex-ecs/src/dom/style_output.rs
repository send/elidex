//! The output that style resolution writes on nodes: which of it differs from what the last
//! layout saw.
//!
//! The value on the node is the only current one. The writer that first replaces it with another
//! value moves the old one into a component beside it, [`SinceLayout`], where it stays until
//! [`settle_style_outputs`](EcsDom::settle_style_outputs) says that the boxes on the DOM are
//! those of the values there now. Whether a node has changed is asked at the end
//! ([`style_outputs_changed`](EcsDom::style_outputs_changed)) and not at the write, because a
//! pass may write a value and then the old one again.
//!
//! What layout itself writes on a node (the style of an anonymous table box) goes past these
//! functions: it is part of what that layout saw.

use std::sync::Arc;

use elidex_plugin::ComputedStyle;
use hecs::Entity;

use super::EcsDom;
use crate::components::{ListItemMarker, TextContent};

/// A component that style resolution writes on a node. `TextContent` is one on a generated node;
/// the writers of authored text advance the authored revision instead.
///
/// Every type with an `impl` needs its row in `STYLE_OUTPUTS`.
pub trait StyleOutput: hecs::Component + Clone + PartialEq {
    /// Asked at a write: `false` if `new` differs from this value, or if finding out would cost
    /// too much for a question that is asked of every node. The comparison at the end is exact.
    fn is_known_equal(&self, new: &Self) -> bool {
        self == new
    }
}

impl StyleOutput for ComputedStyle {
    /// Two maps of custom properties are not looked into here. The cascade keeps the old map
    /// where the new one equals it, so two maps mostly differ.
    fn is_known_equal(&self, new: &Self) -> bool {
        Arc::ptr_eq(&self.custom_properties, &new.custom_properties) && self == new
    }
}
impl StyleOutput for ListItemMarker {}
impl StyleOutput for TextContent {}

/// What happened to the `T` of a node since the last layout. A node without this component
/// counts as [`Same`](Self::Same).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum SinceLayout<T> {
    /// It is as layout saw it, or every write since found an equal value.
    #[default]
    Same,
    /// Layout saw none.
    Added,
    /// The value that layout saw, once it was removed or one was written that is not known to be
    /// equal. Boxed, because most nodes hold none.
    Was(Box<T>),
}

impl<T: StyleOutput> SinceLayout<T> {
    /// Whether `now`, the value on the node, differs from the one that layout saw.
    fn differs(&self, now: Option<&T>) -> bool {
        match self {
            Self::Same => false,
            Self::Added => now.is_some(),
            Self::Was(old) => now != Some(&**old),
        }
    }
}

/// What the question and the settling need of one type of output.
struct OutputType {
    changed: fn(&EcsDom) -> bool,
    #[cfg(any(test, feature = "fixtures"))]
    changed_nodes: fn(&EcsDom) -> Vec<Entity>,
    settle: fn(&mut EcsDom),
}

impl OutputType {
    const fn of<T: StyleOutput>() -> Self {
        Self {
            changed: EcsDom::style_output_changed::<T>,
            #[cfg(any(test, feature = "fixtures"))]
            changed_nodes: EcsDom::changed_style_output::<T>,
            settle: EcsDom::settle_style_output::<T>,
        }
    }
}

/// Every type with an `impl StyleOutput`.
const STYLE_OUTPUTS: [OutputType; 3] = [
    OutputType::of::<ComputedStyle>(),
    OutputType::of::<ListItemMarker>(),
    OutputType::of::<TextContent>(),
];

impl EcsDom {
    /// Write `value` on `node`. It is written also when it equals the one there. Nothing happens
    /// when the node is gone.
    pub fn put_style_output<T: StyleOutput>(&mut self, node: Entity, value: T) {
        let Ok((there, since)) = self
            .world
            .query_one_mut::<(Option<&mut T>, Option<&mut SinceLayout<T>>)>(node)
        else {
            return;
        };
        match (there, since) {
            (Some(there), since) => {
                let settled = matches!(since.as_deref(), None | Some(SinceLayout::Same));
                let changes = settled && !there.is_known_equal(&value);
                let old = std::mem::replace(there, value);
                if changes {
                    self.mark_since_layout(node, SinceLayout::Was(Box::new(old)));
                }
            }
            (None, Some(since)) => {
                if matches!(since, SinceLayout::Same) {
                    *since = SinceLayout::Added;
                }
                let _ = self.world.insert_one(node, value);
            }
            // One insert, so the node changes its archetype once.
            (None, None) => {
                let _ = self.world.insert(node, (value, SinceLayout::<T>::Added));
            }
        }
    }

    /// Change the `T` of `node` in place, if it has one.
    pub fn edit_style_output<T: StyleOutput>(&mut self, node: Entity, edit: impl FnOnce(&mut T)) {
        let Ok((Some(there), since)) = self
            .world
            .query_one_mut::<(Option<&mut T>, Option<&SinceLayout<T>>)>(node)
        else {
            return;
        };
        if !matches!(since, None | Some(SinceLayout::Same)) {
            edit(there);
            return;
        }
        let old = there.clone();
        edit(there);
        if *there != old {
            self.mark_since_layout(node, SinceLayout::Was(Box::new(old)));
        }
    }

    /// Remove the `T` of `node`, if it has one.
    pub fn take_style_output<T: StyleOutput>(&mut self, node: Entity) {
        let Ok(old) = self.world.remove_one::<T>(node) else {
            return;
        };
        let settled = self
            .world
            .get::<&SinceLayout<T>>(node)
            .map_or(true, |since| matches!(*since, SinceLayout::Same));
        if settled {
            self.mark_since_layout(node, SinceLayout::Was(Box::new(old)));
        }
    }

    fn mark_since_layout<T: StyleOutput>(&mut self, node: Entity, mark: SinceLayout<T>) {
        if let Ok(since) = self.world.query_one_mut::<&mut SinceLayout<T>>(node) {
            *since = mark;
        } else {
            let _ = self.world.insert_one(node, mark);
        }
    }

    /// Whether a style output of any node differs from the one that the last layout saw. The
    /// first such node ends the search.
    #[must_use]
    pub fn style_outputs_changed(&self) -> bool {
        STYLE_OUTPUTS.iter().any(|output| (output.changed)(self))
    }

    fn style_output_changed<T: StyleOutput>(&self) -> bool {
        self.world
            .query::<(&SinceLayout<T>, Option<&T>)>()
            .iter()
            .any(|(since, now)| since.differs(now))
    }

    /// The nodes for which [`style_outputs_changed`](Self::style_outputs_changed) holds, for
    /// tests. A node comes once for each type that differs.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn changed_style_outputs(&self) -> impl Iterator<Item = Entity> + '_ {
        STYLE_OUTPUTS
            .iter()
            .flat_map(|output| (output.changed_nodes)(self))
    }

    /// [`changed_style_outputs`](Self::changed_style_outputs) for one type.
    #[cfg(any(test, feature = "fixtures"))]
    #[must_use]
    pub fn changed_style_output<T: StyleOutput>(&self) -> Vec<Entity> {
        self.world
            .query::<(Entity, &SinceLayout<T>, Option<&T>)>()
            .iter()
            .filter(|(_, since, now)| since.differs(*now))
            .map(|(node, ..)| node)
            .collect()
    }

    /// The boxes on the DOM are now those of the style outputs there: layout has run, or nothing
    /// it reads had changed. This must follow every layout of the screen, also one whose result
    /// is not published, or a later comparison would use the values of an older layout.
    pub fn settle_style_outputs(&mut self) {
        for output in &STYLE_OUTPUTS {
            (output.settle)(self);
        }
    }

    fn settle_style_output<T: StyleOutput>(&mut self) {
        for since in self.world.query_mut::<&mut SinceLayout<T>>() {
            *since = SinceLayout::Same;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug)]
    enum Act {
        Put(&'static str),
        Edit(&'static str),
        Take,
    }

    const ACTS: [Act; 5] = [
        Act::Put("a"),
        Act::Put("b"),
        Act::Edit("a"),
        Act::Edit("b"),
        Act::Take,
    ];

    fn text(value: &str) -> TextContent {
        TextContent(value.into())
    }

    fn act(dom: &mut EcsDom, node: Entity, act: Act) {
        match act {
            Act::Put(value) => dom.put_style_output(node, text(value)),
            Act::Edit(value) => dom.edit_style_output(node, |t: &mut TextContent| *t = text(value)),
            Act::Take => dom.take_style_output::<TextContent>(node),
        }
    }

    fn value(dom: &EcsDom, node: Entity) -> Option<TextContent> {
        dom.world()
            .get::<&TextContent>(node)
            .ok()
            .map(|t| (*t).clone())
    }

    fn changed(dom: &EcsDom) -> Vec<Entity> {
        let nodes: Vec<_> = dom.changed_style_outputs().collect();
        assert_eq!(dom.style_outputs_changed(), !nodes.is_empty());
        nodes
    }

    /// Every sequence of up to three acts.
    fn sequences() -> Vec<Vec<Act>> {
        let mut all = vec![vec![]];
        let mut last = all.clone();
        for _ in 0..3 {
            last = last
                .iter()
                .flat_map(|sequence| {
                    ACTS.iter().map(move |&act| {
                        let mut longer = sequence.clone();
                        longer.push(act);
                        longer
                    })
                })
                .collect();
            all.extend(last.iter().cloned());
        }
        all
    }

    /// E1. The start is a node with "a" or with nothing, written past the functions (as layout
    /// does) or through them and settled.
    #[test]
    fn a_node_is_yielded_exactly_when_its_end_differs_from_its_start() {
        for start in [None, Some("a")] {
            for through in [false, true] {
                for sequence in sequences() {
                    let mut dom = EcsDom::new();
                    let node = dom.world_mut().spawn(());
                    if through {
                        dom.put_style_output(node, text("b"));
                        match start {
                            Some(value) => dom.put_style_output(node, text(value)),
                            None => dom.take_style_output::<TextContent>(node),
                        }
                        dom.settle_style_outputs();
                    } else if let Some(value) = start {
                        dom.world_mut().insert_one(node, text(value)).unwrap();
                    }
                    let before = value(&dom, node);
                    assert_eq!(before, start.map(text), "control");
                    for &step in &sequence {
                        act(&mut dom, node, step);
                    }
                    let differs = value(&dom, node) != before;
                    let name = format!("{start:?} {through} {sequence:?}");
                    assert_eq!(changed(&dom), vec![node; usize::from(differs)], "{name}");
                    dom.settle_style_outputs();
                    assert_eq!(changed(&dom), [], "{name}: settled");
                }
            }
        }
    }

    /// E8.
    #[test]
    fn a_map_of_custom_properties_is_looked_into_at_the_end_only() {
        use elidex_plugin::component_values::ComputedCustom;

        let style = |names: &[&str]| {
            let map = names
                .iter()
                .map(|name| ((*name).into(), ComputedCustom::Invalid));
            ComputedStyle {
                custom_properties: Arc::new(map.collect()),
                ..ComputedStyle::default()
            }
        };
        for (names, differs) in [(["--a"].as_slice(), false), (&["--a", "--b"], true)] {
            let mut dom = EcsDom::new();
            let old = style(&["--a"]);
            let node = dom.world_mut().spawn((old.clone(),));
            dom.put_style_output(node, old.clone());
            let marked = |dom: &EcsDom| {
                let since = dom.world().get::<&SinceLayout<ComputedStyle>>(node);
                since.is_ok_and(|since| *since == SinceLayout::Was(Box::new(old.clone())))
            };
            assert!(!marked(&dom), "the same map");
            dom.put_style_output(node, style(names));
            assert!(marked(&dom), "another map");
            assert_eq!(changed(&dom), vec![node; usize::from(differs)]);
        }
    }

    /// E2.
    #[test]
    fn only_the_changed_node_is_yielded_and_settling_drops_the_old_value() {
        let mut dom = EcsDom::new();
        let [changing, other] = [(), ()].map(|()| dom.world_mut().spawn((text("a"),)));
        dom.put_style_output(other, text("a"));
        dom.put_style_output(changing, text("b"));
        assert_eq!(changed(&dom), [changing]);
        dom.settle_style_outputs();
        let since = |dom: &EcsDom| {
            dom.world()
                .get::<&SinceLayout<TextContent>>(changing)
                .map(|since| (*since).clone())
                .unwrap()
        };
        assert_eq!(since(&dom), SinceLayout::Same);

        dom.put_style_output(changing, text("c"));
        assert_eq!(
            since(&dom),
            SinceLayout::Was(Box::new(text("b"))),
            "control"
        );
        dom.world_mut().despawn(changing).unwrap();
        assert_eq!(changed(&dom), []);
        dom.put_style_output(changing, text("d"));
        assert_eq!(changed(&dom), [], "a write on a node that is gone");
    }
}
