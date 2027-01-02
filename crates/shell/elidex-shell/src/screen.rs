//! One publication path for initial layout, frames and synchronous reads.
//! Style and layout run again only when an input changed: a read or a frame can use a
//! stable, completed pass. A frame needs a pass that a frame made, because only a frame
//! starts transitions and animations.
//!
//! A pass runs style and then asks again, for layout alone: if every other input is that of
//! the last publication and no value that the style pass wrote differs from the one
//! published, the boxes of that publication stay, and it is published again with the new
//! inputs.
//!
//! No later step repairs a missed input. A value that style or layout reads, and that
//! neither advances a compared revision nor has a row in [`Inputs`], stays wrong on the
//! screen until something else changes. In tests, `check` runs the full pass on every
//! reuse, whole or of the boxes alone, and compares.
use super::{
    legacy_ua_stylesheet, screen_cascade, screen_sheets, style_inputs, AnimationEngine, EcsDom,
    EngineMode, Entity, FontDatabase, PipelineResult, Size, ViewportOverflow,
};
use elidex_css::media::MediaEnvironment;
use elidex_css_anim::engine::ActiveAnimations;
use elidex_css_anim::style::AnimStyle;
use elidex_custom_elements::CustomElementState;
use elidex_ecs::{ElementState, IframeData, ImageData, ImageRef, LinkStylesheet};
use elidex_form::{FormControlKind, FormControlState};
use elidex_plugin::{ComputedStyle, CssPropertyRegistry};
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Screen {
    pub document: Entity,
    pub(super) base: url::Url,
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
            base: page.api_base_url(),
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
pub(super) struct Snapshot<C, V> {
    rows: Vec<(Entity, V)>,
    project: fn(&C) -> V,
}

impl<C: Send + Sync + 'static, V> Snapshot<C, V> {
    pub(super) fn read(dom: &EcsDom, project: fn(&C) -> V) -> Self {
        let rows = dom
            .world()
            .query::<(Entity, &C)>()
            .iter()
            .map(|(entity, component)| (entity, project(component)))
            .collect();
        Self { rows, project }
    }

    pub(super) fn matches(&self, dom: &EcsDom) -> bool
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
    selector_state: u64,
    defined: Snapshot<CustomElementState, bool>,
    // The size of a select comes from its options: `revision` covers it.
    controls: Snapshot<FormControlState, (FormControlKind, Option<Size>)>,
    frames: Snapshot<IframeData, (u32, u32)>,
    images: Snapshot<ImageRef, Option<(u32, u32)>>,
    canvases: Snapshot<ImageData, (u32, u32)>,
    links: Snapshot<LinkStylesheet, LinkStylesheet>,
}

impl Inputs {
    /// Why this pass cannot be kept for the next, for measurement.
    fn why_not_kept(before: Option<&Self>, dom: &EcsDom, screen: &Screen) -> String {
        let document = screen.document;
        let root = dom.document_root() == Some(document);
        let differ = before.map_or_else(Vec::new, |before| before.differing(dom, document));
        let at_begin = before.is_some();
        let revision = before.map_or(0, |before| dom.authored_revision() - before.revision);
        format!(
            "root {root}, could be kept at the begin {at_begin}, revision +{revision}, \
             differ {differ:?}, {} effects that can change the next pass, {} elements with effects",
            dom.world()
                .query::<(&ActiveAnimations, Option<&AnimStyle>)>()
                .iter()
                .filter(|(effects, style)| effects.next_pass_can_differ(*style, &screen.registry))
                .count(),
            dom.world()
                .query::<&ActiveAnimations>()
                .iter()
                .filter(|effects| effects.has_active())
                .count()
        )
    }

    /// No effect lets a pass change anything when nothing was written. The last sample of
    /// one that is paused or holds its value is in the styles of the pass that follows it:
    /// the sampling retracts an earlier pass.
    fn eligible(dom: &EcsDom, document: Entity, registry: &CssPropertyRegistry) -> bool {
        dom.authored_revision() != u64::MAX
            && dom.document_root() == Some(document)
            && !dom
                .world()
                .query::<(&ActiveAnimations, Option<&AnimStyle>)>()
                .iter()
                .any(|(effects, style)| effects.next_pass_can_differ(style, registry))
    }

    fn scripting_disabled(dom: &EcsDom, document: Entity) -> bool {
        dom.world()
            .get::<&elidex_style::ua::ScriptingDisabled>(document)
            .is_ok()
    }

    fn read(dom: &EcsDom, document: Entity, registry: &CssPropertyRegistry) -> Option<Self> {
        Self::eligible(dom, document, registry).then(|| Self {
            revision: dom.authored_revision(),
            scripting_disabled: Self::scripting_disabled(dom, document),
            states: Snapshot::read(dom, |s| *s),
            selector_state: dom.selector_state_version(document),
            defined: Snapshot::read(dom, |s| s.state.is_defined()),
            controls: Snapshot::read(dom, |c| (c.kind, elidex_form::intrinsic_size_of_state(c))),
            frames: Snapshot::read(dom, |f| (f.width, f.height)),
            images: Snapshot::read(dom, ImageRef::dimensions),
            canvases: Snapshot::read(dom, |i| (i.width, i.height)),
            links: Snapshot::read(dom, LinkStylesheet::clone),
        })
    }

    fn matches(&self, dom: &EcsDom, document: Entity, registry: &CssPropertyRegistry) -> bool {
        self.match_for_layout(dom, document, registry) && self.match_for_selectors(dom, document)
    }

    fn differing(&self, dom: &EcsDom, document: Entity) -> Vec<&'static str> {
        [
            ("states", self.states.matches(dom)),
            (
                "selector state",
                self.selector_state == dom.selector_state_version(document),
            ),
            ("defined", self.defined.matches(dom)),
            ("controls", self.controls.matches(dom)),
            ("frames", self.frames.matches(dom)),
            ("images", self.images.matches(dom)),
            ("canvases", self.canvases.matches(dom)),
            (
                "links",
                self.links
                    .matches_by(dom, |live, saved| live.version == saved.version),
            ),
        ]
        .into_iter()
        .filter_map(|(name, same)| (!same).then_some(name))
        .collect()
    }

    /// The two rows that only selector matching reads.
    fn match_for_selectors(&self, dom: &EcsDom, document: Entity) -> bool {
        self.selector_state == dom.selector_state_version(document) && self.states.matches(dom)
    }

    /// Every row but those of [`Self::match_for_selectors`]: a state that changes a
    /// box does so through a style.
    fn match_for_layout(
        &self,
        dom: &EcsDom,
        document: Entity,
        registry: &CssPropertyRegistry,
    ) -> bool {
        self.revision == dom.authored_revision()
            && Self::eligible(dom, document, registry)
            && self.scripting_disabled == Self::scripting_disabled(dom, document)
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
    overflow: ViewportOverflow,
}

impl Published {
    /// What layout reads is as it was for this publication, except for what style writes on
    /// nodes ([`EcsDom::style_outputs_changed`]).
    /// The size of an image or a canvas is no style output: a request or the canvas writes it,
    /// and its row in [`Inputs`] compares it. Its pixels are read only by the paint.
    fn layout_inputs_hold(
        &self,
        dom: &EcsDom,
        screen: &Screen,
        entry: elidex_layout::LayoutEntry,
    ) -> bool {
        dom.published_screen_generation() == Some(self.generation)
            && !entry.can_extend(dom)
            && dom.generated_revision() == self.generated
            && screen.viewport == self.screen.viewport
            && screen.mode == self.screen.mode
            && screen.media == self.screen.media
            && Arc::ptr_eq(&screen.fonts, &self.screen.fonts)
            && Arc::ptr_eq(&screen.registry, &self.screen.registry)
            && self
                .inputs
                .match_for_layout(dom, screen.document, &screen.registry)
    }
}

/// On the document: since the last pass of a frame, a style was answered from its path
/// ([`Screen::style_path`]). An answer that ran a pass would have renewed every style, so a
/// published one may be older than what script was told. Then every element answers from its
/// path. A pass for boxes leaves it: it can style an element that script then changes.
pub(super) struct AnsweredByPath;

/// On the document: a style was answered for an element that no pass has laid out, so the
/// boxes may be older than what script was told. Any pass takes it away.
pub(super) struct BoxesOwed;

/// Whether a pass laid out, or kept the boxes of the last publication.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use = "a kept layout is for the check"]
pub(super) enum LayoutRun {
    Kept,
    Ran,
}

pub(super) struct Pass {
    entry: elidex_layout::LayoutEntry,
    screen: Screen,
    /// The publication that this pass replaces.
    last: Option<Published>,
    before: Option<Inputs>,
    duties: FrameDuties,
    pub overflow: ViewportOverflow,
}

pub(super) fn same_base(a: &url::Url, b: &url::Url) -> bool {
    a[..url::Position::AfterQuery] == b[..url::Position::AfterQuery]
}

impl Screen {
    #[cfg(test)]
    pub fn current(&self, dom: &EcsDom, needs: FrameDuties) -> bool {
        self.current_at(dom, needs, elidex_layout::LayoutEntry::capture())
    }

    pub(super) fn current_at(
        &self,
        dom: &EcsDom,
        needs: FrameDuties,
        entry: elidex_layout::LayoutEntry,
    ) -> bool {
        let Ok(last) = dom.world().get::<&Published>(self.document) else {
            return false;
        };
        (needs == FrameDuties::Open || last.duties == FrameDuties::Done)
            && (!elidex_style::uses_document_base(dom, self.document)
                || same_base(&self.base, &last.screen.base))
            && last.layout_inputs_hold(dom, self, entry)
            && last.inputs.match_for_selectors(dom, self.document)
    }

    pub(super) fn open_overflow(
        &self,
        dom: &EcsDom,
        entry: elidex_layout::LayoutEntry,
    ) -> Option<ViewportOverflow> {
        if !self.current_at(dom, FrameDuties::Open, entry) {
            return None;
        }
        Some(dom.world().get::<&Published>(self.document).ok()?.overflow)
    }

    /// The styles that a pass would now give to the nodes from the document down to `target`,
    /// animations left out, `target` last. The sheets are collected as for a pass.
    pub fn style_path(
        &self,
        dom: &mut EcsDom,
        target: Entity,
    ) -> Option<Vec<(Entity, ComputedStyle)>> {
        let sheets = screen_sheets(dom, self.document, &self.registry);
        let refs = elidex_style::sheets::applicable(&sheets, &self.media);
        let legacy_ua = [legacy_ua_stylesheet()];
        let inputs = style_inputs(
            &refs,
            &legacy_ua,
            Some(&self.base),
            self.viewport,
            self.media,
            self.mode,
        );
        elidex_style::resolve_style_path(dom, &inputs, target)
    }

    #[track_caller]
    pub fn begin(
        &self,
        dom: &mut EcsDom,
        animations: &mut AnimationEngine,
        duties: FrameDuties,
        entry: elidex_layout::LayoutEntry,
    ) -> Pass {
        #[cfg(test)]
        check::SCREEN_PASSES.set(check::SCREEN_PASSES.get() + 1);
        let last = dom.world_mut().remove_one::<Published>(self.document).ok();
        let _ = dom.world_mut().remove_one::<BoxesOwed>(self.document);
        if duties == FrameDuties::Done {
            let _ = dom.world_mut().remove_one::<AnsweredByPath>(self.document);
        }
        let before = Inputs::read(dom, self.document, &self.registry);
        let why = last.as_ref().map_or_else(
            || "nothing published".to_owned(),
            |last| {
                format!(
                    "revision +{}, generated +{}, viewport {}, fonts {}, duties {:?}, differ {:?}",
                    dom.authored_revision() - last.inputs.revision,
                    dom.generated_revision() - last.generated,
                    self.viewport == last.screen.viewport,
                    Arc::ptr_eq(&self.fonts, &last.screen.fonts),
                    last.duties,
                    last.inputs.differing(dom, self.document),
                )
            },
        );
        elidex_plugin::tally::stage(&format!(
            "sheets begin at line {}: {why}",
            std::panic::Location::caller().line()
        ));
        let sheets = screen_sheets(dom, self.document, &self.registry);
        elidex_plugin::tally::stage(&format!(
            "style begin: {} sheets, {} rules, {} elements, {} nodes",
            sheets.len(),
            sheets
                .iter()
                .map(|sheet| sheet.parsed.rules().len())
                .sum::<usize>(),
            dom.elements(),
            dom.world().query::<&elidex_ecs::NodeKind>().iter().count(),
        ));
        crate::animation::sync_animation_sheets(animations, &sheets, &self.media);
        let overflow = screen_cascade(
            dom,
            &sheets,
            Some(&self.base),
            self.viewport,
            self.media,
            self.mode,
        );
        elidex_plugin::tally::stage("style end");
        elidex_plugin::tally::index_sums();
        #[cfg(test)]
        if check::enabled() {
            check::compare_paths(self, dom, 64);
        }
        Pass {
            screen: self.clone(),
            entry,
            last,
            before,
            duties,
            overflow,
        }
    }
}

impl Pass {
    /// Lay out, unless nothing that layout reads differs from the last publication, and
    /// publish. All that writes a style output in this pass must have run.
    pub fn finish(self, dom: &mut EcsDom) -> LayoutRun {
        let screen = self.screen;
        // The key is all of `ComputedStyle`, so a change of colour lays out too; the split of
        // the style components in `#11-layout-reads-components-per-entity` narrows it to what
        // layout reads.
        let held = self
            .last
            .is_some_and(|last| last.layout_inputs_hold(dom, &screen, self.entry))
            && !dom.style_outputs_changed()
            && self
                .before
                .as_ref()
                .is_some_and(|inputs| inputs.matches(dom, screen.document, &screen.registry));
        let run = if held {
            LayoutRun::Kept
        } else {
            #[cfg(test)]
            check::LAYOUT_RUNS.set(check::LAYOUT_RUNS.get() + 1);
            elidex_plugin::tally::stage("layout begin");
            self.entry.layout(dom, screen.viewport, &screen.fonts);
            elidex_plugin::tally::stage("layout end");
            LayoutRun::Ran
        };
        dom.settle_style_outputs();
        if run == LayoutRun::Ran {
            boxes_said::say(dom, &screen);
        }
        elidex_plugin::tally::stage(match run {
            LayoutRun::Kept => "layout kept",
            LayoutRun::Ran => "pass end",
        });
        if !held
            && !self
                .before
                .as_ref()
                .is_some_and(|inputs| inputs.matches(dom, screen.document, &screen.registry))
        {
            let why = Inputs::why_not_kept(self.before.as_ref(), dom, &screen);
            elidex_plugin::tally::stage(&format!("not kept: {why}"));
        }
        let Some(inputs) = self.before else {
            return run;
        };
        let Some(generation) = dom.published_screen_generation() else {
            return run;
        };
        // Where the boxes were kept, the inputs were compared above.
        if held || inputs.matches(dom, screen.document, &screen.registry) {
            let generated = dom.generated_revision();
            let _ = dom.world_mut().insert_one(
                screen.document,
                Published {
                    generation,
                    generated,
                    duties: self.duties,
                    screen,
                    inputs,
                    overflow: self.overflow,
                },
            );
        }
        run
    }
}

/// Retract the published pass, for a writer of styles that are not the screen's and for the
/// sample at which an effect stops.
pub(super) fn unpublish(dom: &mut EcsDom) {
    if let Some(document) = dom.document_root() {
        let _ = dom.world_mut().remove_one::<Published>(document);
    }
}

pub(crate) mod boxes_said;
#[cfg(test)]
pub(crate) mod check;
#[cfg(test)]
mod form_state_tests;
#[cfg(test)]
mod frame_reuse_tests;
#[cfg(test)]
mod held_effect_tests;
#[cfg(test)]
mod layout_keep_tests;
#[cfg(test)]
mod reuse_tests;
#[cfg(test)]
mod style_read_tests;
#[cfg(test)]
mod tests;
