//! The comparison check, on in every shell test: where a published pass is reused, or a
//! pass keeps the boxes of the one before it, run style and layout in full all the same and
//! compare what the two leave. It repairs nothing: a difference ends the process.
use super::{EcsDom, Entity, FrameDuties, PipelineResult, Published, ViewportOverflow};
use elidex_ecs::{MutationDispatcher, MutationEvent};
use elidex_plugin::{ComputedStyle, DomString, InlineClientRects, Rect, RenderedTextItem, Size};
use std::cell::Cell;
use std::io::Write as _;
use std::sync::{atomic::AtomicU64, atomic::Ordering, Arc};

thread_local! {
    static CHECK: Cell<bool> = const { Cell::new(true) };
    /// Passes of style and layout on this thread, the check's own left out.
    pub(crate) static SCREEN_PASSES: Cell<u32> = const { Cell::new(0) };
    /// Those of them that laid out.
    pub(crate) static LAYOUT_RUNS: Cell<u32> = const { Cell::new(0) };
}

/// The check is off on this thread while this lives.
pub(crate) struct CheckOff(bool);

impl Drop for CheckOff {
    fn drop(&mut self) {
        CHECK.set(self.0);
    }
}

pub(crate) fn check_off() -> CheckOff {
    CheckOff(CHECK.replace(false))
}

/// Run a test cell with the check off, then with it on.
pub(crate) fn check_off_and_on(cell: impl Fn()) {
    {
        let _off = check_off();
        cell();
    }
    cell();
}

pub(crate) fn enabled() -> bool {
    CHECK.get()
}

/// After a cascade and before its samples: every element of the flat tree has a path, which
/// gives the style that the cascade gave. A page of more than `limit` elements is left out;
/// `a_larger_page_answers_as_a_pass` compares one. No page here reaches the limit on the CSS
/// of all shadow trees.
pub(super) fn compare_paths(screen: &super::Screen, dom: &mut EcsDom, limit: usize) {
    let elements: Vec<_> = dom
        .world()
        .query::<(Entity, &elidex_ecs::NodeKind)>()
        .iter()
        .filter(|(_, kind)| **kind == elidex_ecs::NodeKind::Element)
        .map(|(entity, _)| entity)
        .collect();
    if elements.len() > limit {
        return;
    }
    for element in elements {
        let Some(path) = screen.style_path(dom, element) else {
            if dom.in_document_flat_tree(element) {
                stop_on(Some(format!("no path to {element:?}")));
            }
            continue;
        };
        let style = &path.last().expect("the element").1;
        let published = dom.world().get::<&ComputedStyle>(element).ok();
        stop_on(part("style of a path", &published.as_deref(), &Some(style)));
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ObservedNode {
    /// The node itself, or the parent of a generated node: a new pass replaces
    /// generated entities.
    pub owner: Entity,
    pub image_dimensions: Option<(u32, u32)>,
    pub generated_index: Option<usize>,
    pub style: ComputedStyle,
    pub fragments: Vec<elidex_ecs::FragmentView>,
    /// Those of an inline box of several lines.
    pub rects: Option<Vec<Rect>>,
    pub text: Option<DomString>,
}

/// What a pass leaves on the DOM. Nodes that are not connected are left out: no
/// pass writes on them.
#[derive(Clone, Debug)]
pub(super) struct Observation {
    pub overflow: ViewportOverflow,
    pub extent: Size,
    pub viewport: Option<elidex_layout::ScreenViewport>,
    pub nodes: Vec<ObservedNode>,
    pub text: Option<Vec<RenderedTextItem>>,
}

/// `None` when no pass is published.
///
/// The rendered text is that of `target`.
pub(super) fn observe(
    dom: &mut EcsDom,
    document: Entity,
    target: Option<Entity>,
) -> Option<Observation> {
    let geometry = dom.screen_geometry()?;
    let overflow = dom.world().get::<&Published>(document).ok()?.overflow;
    let mut nodes = Vec::new();
    for (e, style) in &mut dom.world().query::<(Entity, &ComputedStyle)>() {
        if !dom.is_connected(e) {
            continue;
        }
        let generated = dom
            .world()
            .get::<&elidex_ecs::PseudoElementMarker>(e)
            .is_ok();
        nodes.push(ObservedNode {
            owner: if generated {
                dom.get_parent(e).expect("connected")
            } else {
                e
            },
            image_dimensions: dom.image_dimensions(e),
            generated_index: generated.then(|| dom.index_in_parent(e).expect("connected")),
            style: style.clone(),
            fragments: geometry.box_fragments(e).collect(),
            rects: dom
                .world()
                .get::<&InlineClientRects>(e)
                .ok()
                .map(|rects| rects.0.clone()),
            text: dom
                .world()
                .get::<&elidex_ecs::TextContent>(e)
                .ok()
                .map(|t| t.0.clone()),
        });
    }
    nodes.sort_unstable_by_key(|n| (n.owner, n.generated_index));
    Some(Observation {
        overflow,
        extent: elidex_layout::screen_content_extent(dom),
        viewport: dom
            .world()
            .get::<&elidex_layout::ScreenViewport>(document)
            .ok()
            .map(|viewport| *viewport),
        nodes,
        text: target.and_then(|target| elidex_layout::rendered_text_items(dom, target)),
    })
}

/// What one side of a comparison shows.
#[derive(Clone, Debug)]
pub(super) struct Seen {
    pub observation: Observation,
    /// The `Debug` text of the display list, where one is built.
    pub list: Option<String>,
}

fn part<T: PartialEq + std::fmt::Debug>(name: &str, a: &T, b: &T) -> Option<String> {
    (a != b).then(|| format!("{name}: reused {a:?}, full pass {b:?}"))
}

/// The first difference between two sides.
pub(super) fn compare(expected: &Seen, actual: &Seen) -> Option<String> {
    let (a, b) = (&expected.observation, &actual.observation);
    part("viewport overflow", &a.overflow, &b.overflow)
        .or_else(|| part("content extent", &a.extent, &b.extent))
        .or_else(|| part("screen viewport", &a.viewport, &b.viewport))
        .or_else(|| {
            a.nodes.iter().zip(&b.nodes).find_map(|(a, b)| {
                let node = format!("node {:?} {:?}", a.owner, a.generated_index);
                part(
                    &node,
                    &(a.owner, a.generated_index),
                    &(b.owner, b.generated_index),
                )
                .or_else(|| part(&format!("{node} style"), &a.style, &b.style))
                .or_else(|| part(&format!("{node} fragments"), &a.fragments, &b.fragments))
                .or_else(|| part(&format!("{node} rectangles"), &a.rects, &b.rects))
                .or_else(|| part(&format!("{node} text"), &a.text, &b.text))
            })
        })
        .or_else(|| part("node count", &a.nodes.len(), &b.nodes.len()))
        .or_else(|| part("rendered text", &a.text, &b.text))
        .or_else(|| part("display list", &expected.list, &actual.list))
}

/// A dispatcher that discards every event.
pub(crate) struct Discard;

impl MutationDispatcher for Discard {
    fn dispatch(&mut self, _event: &MutationEvent<'_>, _dom: &mut EcsDom) {}
}

/// Undo a [`EcsDom::set_mutation_dispatcher`] that returned `previous`. Where nothing
/// was installed, nothing may stay: binding the script engine asserts on it.
pub(crate) fn put_back(
    dom: &mut EcsDom,
    previous: Option<Box<dyn MutationDispatcher + Send + Sync>>,
) {
    match previous {
        Some(dispatcher) => {
            dom.set_mutation_dispatcher(dispatcher);
        }
        None => dom.clear_mutation_dispatcher(),
    }
}

/// One checked reuse of a pass or of its boxes: [`start`](Self::start), run the pass, [`finish`](Self::finish).
pub(crate) struct Rerun {
    expected: Seen,
    duties: FrameDuties,
    passes: u32,
    layouts: u32,
    // Set aside for a `Discard`, so the pass is not counted as a mutation and moves
    // no range.
    dispatcher: Option<Box<dyn MutationDispatcher + Send + Sync>>,
}

impl Rerun {
    pub(crate) fn start(dom: &mut EcsDom, document: Entity, target: Option<Entity>) -> Self {
        let duties = dom
            .world()
            .get::<&Published>(document)
            .expect("a reuse")
            .duties;
        let observation = observe(dom, document, target).expect("a reuse");
        // Without a publication before it, the pass that follows cannot keep the boxes.
        super::unpublish(dom);
        Self {
            expected: Seen {
                observation,
                list: None,
            },
            duties,
            passes: SCREEN_PASSES.get(),
            layouts: LAYOUT_RUNS.get(),
            dispatcher: dom.set_mutation_dispatcher(Box::new(Discard)),
        }
    }

    /// The duties of the reused pass, which the pass that replaces it keeps.
    pub(crate) fn duties(&self) -> FrameDuties {
        self.duties
    }

    pub(crate) fn finish(self, dom: &mut EcsDom, document: Entity, target: Option<Entity>) {
        stop_on(self.difference(dom, document, target, None));
    }

    fn difference(
        self,
        dom: &mut EcsDom,
        document: Entity,
        target: Option<Entity>,
        list: Option<String>,
    ) -> Option<String> {
        put_back(dom, self.dispatcher);
        SCREEN_PASSES.set(self.passes);
        LAYOUT_RUNS.set(self.layouts);
        match observe(dom, document, target) {
            Some(observation) => compare(&self.expected, &Seen { observation, list }),
            None => Some("the full pass published nothing".into()),
        }
    }
}

fn document_element(page: &PipelineResult) -> Option<Entity> {
    page.dom
        .children_iter(page.document)
        .find(|&child| page.dom.is_element(child))
}

/// The check of an initial pass that kept the boxes of a read, before the display list is
/// built.
pub(crate) fn rerun_initial(page: &mut PipelineResult) {
    let document = page.document;
    let target = document_element(page);
    let rerun = Rerun::start(&mut page.dom, document, target);
    let _ = page.initial_pass();
    rerun.finish(&mut page.dom, document, target);
}

/// The check of a frame that reused a pass or its boxes, after its display list is built. An
/// effect that the full pass starts shows as a pass that publishes nothing.
pub(crate) fn rerun_frame(page: &mut PipelineResult) {
    let document = page.document;
    let target = document_element(page);
    let mut rerun = Rerun::start(&mut page.dom, document, target);
    rerun.expected.list = Some(format!("{:?}", page.display_list));
    let overflow = page.viewport_overflow;
    let events = page.pending_animation_events();
    // A number of its own, so the shared one does not move.
    let number = AtomicU64::new(page.transition_generation.load(Ordering::Relaxed));
    let shared = std::mem::replace(&mut page.transition_generation, Arc::new(number));
    let screen = crate::Screen::from(&*page);
    let _ = crate::style_and_layout(page, &screen, elidex_layout::LayoutEntry::capture());
    page.transition_generation = shared;
    let list = Some(format!("{:?}", page.paint_screen_list()));
    stop_on(
        rerun
            .difference(&mut page.dom, document, target, list)
            .or_else(|| part("frame overflow", &overflow, &page.viewport_overflow))
            .or_else(|| {
                let after = page.pending_animation_events();
                part("animation events", &events, &after)
            }),
    );
}

fn stop_on(difference: Option<String>) {
    if let Some(difference) = difference {
        // An abort, not a panic: a panic is lost on a thread that is only joined.
        // `std::io::stderr` is not captured by the test harness.
        let _ = writeln!(std::io::stderr(), "stale screen reuse: {difference}");
        std::process::abort();
    }
}
