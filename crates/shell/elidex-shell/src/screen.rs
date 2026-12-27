//! One publication path for initial layout, frames and synchronous reads.
//! Style and layout run again only when an input changed: a read or a frame can use a
//! stable, completed pass. A frame needs a pass that a frame made, because only a frame
//! starts transitions and animations.
//!
//! No later step repairs a missed input. A value that style or layout reads, and that
//! neither advances a compared revision nor has a row in [`Inputs`], stays wrong on the
//! screen until something else changes. In tests, `check` runs the full pass on every
//! reuse and compares.
use super::{
    screen_cascade, screen_sheets, AnimationEngine, EcsDom, EngineMode, Entity, FontDatabase,
    PipelineResult, Size, ViewportOverflow,
};
use elidex_css::media::MediaEnvironment;
use elidex_css_anim::engine::ActiveAnimations;
use elidex_custom_elements::{CEState, CustomElementState};
use elidex_ecs::{ElementState, IframeData, ImageData, ImageRef, LinkStylesheet};
use elidex_form::{FormControlKind, FormControlState};
use elidex_plugin::CssPropertyRegistry;
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Screen {
    pub document: Entity,
    pub registry: Arc<CssPropertyRegistry>,
    pub viewport: Size,
    pub(super) media: MediaEnvironment,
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

// Attaching derived components can move entities between archetypes. Compare
// by full entity identity, never by query order. The count catches additions
// and lookup catches removals, including a replacement at the same count.
struct Snapshot<C, V> {
    rows: Vec<(Entity, V)>,
    project: fn(&C) -> V,
}

impl<C: Send + Sync + 'static, V> Snapshot<C, V> {
    fn read(dom: &EcsDom, project: fn(&C) -> V) -> Self {
        let rows = dom
            .world()
            .query::<(Entity, &C)>()
            .iter()
            .map(|(entity, component)| (entity, project(component)))
            .collect();
        Self { rows, project }
    }

    fn matches(&self, dom: &EcsDom) -> bool
    where
        V: PartialEq,
    {
        self.matches_by(dom, |component, value| (self.project)(component) == *value)
    }

    fn matches_by(&self, dom: &EcsDom, same: impl Fn(&C, &V) -> bool) -> bool {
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
                .is_some_and(|component| same(component, value))
        })
    }
}

// New component reads in selector/matching, style/walk or layout must
// either advance authored_revision or have a row here.
// `RenderInputs` in `task_turn.rs` asks another question (is there anything new to
// paint?); a value belongs here only if style or layout reads it.
struct Inputs {
    revision: u64,
    scripting_disabled: bool,
    states: Snapshot<ElementState, ElementState>,
    defined: Snapshot<CustomElementState, bool>,
    controls: Snapshot<FormControlState, (FormControlKind, Size)>,
    frames: Snapshot<IframeData, (u32, u32)>,
    images: Snapshot<ImageRef, Option<(u32, u32)>>,
    canvases: Snapshot<ImageData, (u32, u32)>,
    links: Snapshot<LinkStylesheet, LinkStylesheet>,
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
            images: Snapshot::read(dom, ImageRef::dimensions),
            canvases: Snapshot::read(dom, |i| (i.width, i.height)),
            links: Snapshot::read(dom, LinkStylesheet::clone),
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
            && self.canvases.matches(dom)
            && self.links.matches_by(dom, |live, saved| {
                // Retain the allocation to prevent address reuse. Only the final
                // location compares by value, borrowing both strings on a hit.
                live.version == saved.version
                    && Arc::ptr_eq(&live.source, &saved.source)
                    && live.href == saved.href
            })
    }
}

/// Whether the work that only a frame does (transition detection, animation sync,
/// `viewport_overflow`) is done for a pass; what a caller needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FrameDuties {
    Open,
    Done,
}

struct Published {
    generation: u64,
    /// The generated revision at the end of the pass, which moves it itself.
    generated: u64,
    duties: FrameDuties,
    screen: Screen,
    inputs: Inputs,
    #[cfg(test)]
    overflow: ViewportOverflow,
}

pub(super) struct Pass {
    screen: Screen,
    before: Option<Inputs>,
    duties: FrameDuties,
    pub overflow: ViewportOverflow,
}

impl Screen {
    pub fn current(&self, dom: &EcsDom, needs: FrameDuties) -> bool {
        let Ok(last) = dom.world().get::<&Published>(self.document) else {
            return false;
        };
        dom.published_screen_generation() == Some(last.generation)
            && dom.generated_revision() == last.generated
            && (needs == FrameDuties::Open || last.duties == FrameDuties::Done)
            && self.viewport == last.screen.viewport
            && self.mode == last.screen.mode
            && self.media == last.screen.media
            && Arc::ptr_eq(&self.fonts, &last.screen.fonts)
            && Arc::ptr_eq(&self.registry, &last.screen.registry)
            && last.inputs.matches(dom, self.document)
    }

    pub fn begin(
        &self,
        dom: &mut EcsDom,
        animations: &mut AnimationEngine,
        duties: FrameDuties,
    ) -> Pass {
        #[cfg(test)]
        check::SCREEN_PASSES.set(check::SCREEN_PASSES.get() + 1);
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
            duties,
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
            let generated = dom.generated_revision();
            let _ = dom.world_mut().insert_one(
                screen.document,
                Published {
                    generation,
                    generated,
                    duties: self.duties,
                    screen,
                    inputs,
                    #[cfg(test)]
                    overflow: self.overflow,
                },
            );
        }
    }
}

/// Retract the published pass, for a writer of styles that are not the screen's.
pub(super) fn unpublish(dom: &mut EcsDom) {
    if let Some(document) = dom.document_root() {
        let _ = dom.world_mut().remove_one::<Published>(document);
    }
}

#[cfg(test)]
pub(crate) mod check;
#[cfg(test)]
mod frame_reuse_tests;
#[cfg(test)]
mod reuse_tests;
#[cfg(test)]
mod tests;
