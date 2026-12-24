//! One publication path for initial layout, frames and synchronous reads.
//! A frame always runs. A read can reuse only a stable, completed pass.
use super::{
    screen_cascade, screen_sheets, AnimationEngine, EcsDom, EngineMode, Entity, FontDatabase,
    PipelineResult, Size, ViewportOverflow,
};
use elidex_css::media::MediaEnvironment;
use elidex_css_anim::engine::ActiveAnimations;
use elidex_custom_elements::{CEState, CustomElementState};
use elidex_ecs::{ElementState, IframeData, ImageData, LinkStylesheet};
use elidex_form::{FormControlKind, FormControlState};
use elidex_plugin::CssPropertyRegistry;
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Screen {
    pub document: Entity,
    pub registry: Arc<CssPropertyRegistry>,
    pub viewport: Size,
    media: MediaEnvironment,
    mode: EngineMode,
    fonts: Arc<FontDatabase>,
}

impl From<&PipelineResult> for Screen {
    fn from(page: &PipelineResult) -> Self {
        Self {
            document: page.document,
            registry: Arc::clone(&page.registry),
            viewport: page.viewport,
            media: page.device_facts.media_environment(page.viewport),
            mode: page.engine_mode,
            fonts: Arc::clone(&page.font_db),
        }
    }
}

// Keep an owner, not just an address that an allocator might recycle.
struct Identity<T: ?Sized>(Arc<T>);
impl<T: ?Sized> PartialEq for Identity<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

// Attaching derived components can move entities between archetypes. Compare
// by full entity identity, never by query order. The count catches additions
// and lookup catches removals, including a replacement at the same count.
struct Snapshot<C, V> {
    rows: Vec<(Entity, V)>,
    project: fn(&C) -> V,
}

impl<C: Send + Sync + 'static, V: PartialEq> Snapshot<C, V> {
    fn read(dom: &EcsDom, project: fn(&C) -> V) -> Self {
        let rows = dom
            .world()
            .query::<(Entity, &C)>()
            .iter()
            .map(|(entity, component)| (entity, project(component)))
            .collect();
        Self { rows, project }
    }

    fn matches(&self, dom: &EcsDom) -> bool {
        let mut query = dom.world().query::<&C>();
        if query.iter().len() != self.rows.len() {
            return false;
        }
        if self.rows.is_empty() {
            return true;
        }
        let view = query.view();
        self.rows.iter().all(|(entity, value)| {
            view.get(*entity)
                .is_some_and(|component| (self.project)(component) == *value)
        })
    }
}

// New component reads in selector/matching, style/walk or layout must
// either advance authored_revision or have a row here.
struct Inputs {
    revision: u64,
    scripting_disabled: bool,
    states: Snapshot<ElementState, ElementState>,
    defined: Snapshot<CustomElementState, bool>,
    controls: Snapshot<FormControlState, (FormControlKind, Size)>,
    frames: Snapshot<IframeData, (u32, u32)>,
    images: Snapshot<ImageData, (u32, u32, Identity<Vec<u8>>)>,
    links: Snapshot<LinkStylesheet, (u64, Identity<str>)>,
}

impl Inputs {
    fn eligible(dom: &EcsDom, document: Entity) -> bool {
        dom.authored_revision() != u64::MAX
            && dom.document_root() == Some(document)
            && !dom
                .world()
                .query::<&ActiveAnimations>()
                .iter()
                .any(ActiveAnimations::has_active)
    }

    fn scripting_disabled(dom: &EcsDom, document: Entity) -> bool {
        dom.world()
            .get::<&elidex_style::ua::ScriptingDisabled>(document)
            .is_ok()
    }

    fn read(dom: &EcsDom, document: Entity) -> Option<Self> {
        Self::eligible(dom, document).then(|| Self {
            revision: dom.authored_revision(),
            scripting_disabled: Self::scripting_disabled(dom, document),
            states: Snapshot::read(dom, |s| *s),
            defined: Snapshot::read(dom, |s| matches!(s.state, CEState::Custom)),
            controls: Snapshot::read(dom, |c| (c.kind, elidex_form::form_intrinsic_size(c))),
            frames: Snapshot::read(dom, |f| (f.width, f.height)),
            images: Snapshot::read(dom, |i| {
                (i.width, i.height, Identity(Arc::clone(&i.pixels)))
            }),
            links: Snapshot::read(dom, |l| (l.version, Identity(Arc::clone(&l.source)))),
        })
    }

    fn matches(&self, dom: &EcsDom, document: Entity) -> bool {
        self.revision == dom.authored_revision()
            && Self::eligible(dom, document)
            && self.scripting_disabled == Self::scripting_disabled(dom, document)
            && self.states.matches(dom)
            && self.defined.matches(dom)
            && self.controls.matches(dom)
            && self.frames.matches(dom)
            && self.images.matches(dom)
            && self.links.matches(dom)
    }
}

struct Published {
    generation: u64,
    screen: Screen,
    inputs: Inputs,
    #[cfg(test)]
    overflow: ViewportOverflow,
}

pub(super) struct Pass {
    screen: Screen,
    before: Option<Inputs>,
    pub overflow: ViewportOverflow,
}

impl Screen {
    pub fn current(&self, dom: &EcsDom) -> bool {
        let Ok(last) = dom.world().get::<&Published>(self.document) else {
            return false;
        };
        dom.published_screen_generation() == Some(last.generation)
            && self.viewport == last.screen.viewport
            && self.mode == last.screen.mode
            && self.media == last.screen.media
            && Arc::ptr_eq(&self.fonts, &last.screen.fonts)
            && Arc::ptr_eq(&self.registry, &last.screen.registry)
            && last.inputs.matches(dom, self.document)
    }

    pub fn begin(&self, dom: &mut EcsDom, animations: &mut AnimationEngine) -> Pass {
        let _ = dom.world_mut().remove_one::<Published>(self.document);
        let before = Inputs::read(dom, self.document);
        let sheets = screen_sheets(dom, self.document, &self.registry);
        animations.sync_stylesheets(&sheets, &self.media);
        let overflow = screen_cascade(
            dom,
            &sheets,
            &self.registry,
            self.viewport,
            self.media,
            self.mode,
        );
        Pass {
            screen: self.clone(),
            before,
            overflow,
        }
    }
}

impl Pass {
    pub fn finish(self, dom: &mut EcsDom) {
        let screen = self.screen;
        elidex_layout::layout_tree(dom, screen.viewport, &screen.fonts);
        let Some(inputs) = self.before else { return };
        let Some(generation) = dom.published_screen_generation() else {
            return;
        };
        if inputs.matches(dom, screen.document) {
            let _ = dom.world_mut().insert_one(
                screen.document,
                Published {
                    generation,
                    screen,
                    inputs,
                    #[cfg(test)]
                    overflow: self.overflow,
                },
            );
        }
    }
}

#[cfg(test)]
#[derive(Debug, PartialEq)]
struct ObservedNode {
    owner: Entity,
    generated_index: Option<usize>,
    style: elidex_plugin::ComputedStyle,
    fragments: Vec<elidex_ecs::FragmentView>,
    text: Option<elidex_plugin::DomString>,
}

#[cfg(test)]
#[derive(Debug, PartialEq)]
pub(super) struct Observation {
    overflow: ViewportOverflow,
    nodes: Vec<ObservedNode>,
    text: Option<Vec<elidex_plugin::RenderedTextItem>>,
}

#[cfg(test)]
pub(super) fn observe(dom: &mut EcsDom, document: Entity, target: Entity) -> Observation {
    let geometry = dom.screen_geometry().expect("completed screen");
    let mut nodes = Vec::new();
    for (e, style) in &mut dom
        .world()
        .query::<(Entity, &elidex_plugin::ComputedStyle)>()
    {
        // A new pass replaces generated entities. Compare them by the
        // originating element and sibling position, including generated text.
        let generated = dom
            .world()
            .get::<&elidex_ecs::PseudoElementMarker>(e)
            .is_ok();
        nodes.push(ObservedNode {
            owner: if generated {
                dom.get_parent(e).unwrap()
            } else {
                e
            },
            generated_index: generated.then(|| dom.index_in_parent(e).unwrap()),
            style: style.clone(),
            fragments: geometry.box_fragments(e).collect(),
            text: dom
                .world()
                .get::<&elidex_ecs::TextContent>(e)
                .ok()
                .map(|t| t.0.clone()),
        });
    }
    nodes.sort_unstable_by_key(|n| (n.owner, n.generated_index));
    let overflow = dom
        .world()
        .get::<&Published>(document)
        .expect("stable publication")
        .overflow;
    Observation {
        overflow,
        nodes,
        text: elidex_layout::rendered_text_items(dom, target),
    }
}

#[cfg(test)]
mod tests;
