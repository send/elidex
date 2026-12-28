//! Rendering after script (HTML §8.1.7.3). A wake alone says nothing about
//! whether the display list changed.
use crate::PipelineResult;
use elidex_ecs::Entity;
use elidex_form::FormControlState;
use elidex_plugin::{DomString, Size};
use elidex_script_session::{HostDriver, ScriptContext};

#[cfg(test)]
thread_local! {
    pub(crate) static SNAPSHOTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The brackets that [`PipelineResult::run_turn`] opened.
    pub(crate) static TURN_BRACKETS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What a turn compares to see if there is anything new to paint. Whether style and
/// layout must run is asked by `Inputs` in `screen.rs`.
pub(super) struct RenderInputs {
    base: Option<url::Url>,
    version: u64,
    images: u64,
    viewport: Size,
    focus: Option<Entity>,
    controls: Vec<Control>,
}

// Live values and selection can change without an attribute write.
// Query just the control archetypes, never walk the document.
struct Control {
    entity: Entity,
    value: DomString,
    checked: bool,
    indeterminate: bool,
    selection: (usize, usize, usize),
    selected: i32,
    options: Vec<bool>,
}

/// Whether one turn of one document needs a paint.
///
/// A turn can run script in several brackets: queued tasks and due timers, the
/// delivery of network events and workers' messages, and what the caller runs next.
/// One baseline, taken before the first of them that is compared, serves through the
/// last checkpoint. A turn with no script to run copies no form values.
#[derive(Default)]
pub(crate) enum TurnRender {
    #[default]
    Idle,
    Pixels(u64),
    Compare(RenderInputs),
    Required,
}

impl TurnRender {
    /// Call before running queued tasks. Window messages alone are compared with a
    /// baseline, and any other task asks for a paint. With no task queued, nothing
    /// changes.
    pub(crate) fn before_tasks(&mut self, pipeline: &PipelineResult) {
        if matches!(self, Self::Required) || !pipeline.runtime.has_queued_tasks() {
            return;
        }
        if !pipeline.runtime.has_only_window_messages() {
            *self = Self::Required;
        } else if matches!(self, Self::Idle) {
            *self = Self::Compare(pipeline.render_inputs());
        }
    }

    /// Call before running script that is not a queued task, such as a delivery of
    /// network events and workers' messages. It takes the baseline if the turn has
    /// none.
    pub(crate) fn before_script(&mut self, pipeline: &PipelineResult) {
        match self {
            Self::Idle => *self = Self::Compare(pipeline.render_inputs()),
            Self::Pixels(previous) => {
                let mut inputs = pipeline.render_inputs();
                inputs.images = *previous;
                *self = Self::Compare(inputs);
            }
            _ => {}
        }
    }

    /// Call after the last script of the turn.
    pub(crate) fn needs_render(self, pipeline: &PipelineResult) -> bool {
        match self {
            Self::Idle => false,
            Self::Compare(before) => pipeline.render_changed(&before),
            Self::Required | Self::Pixels(_) => true,
        }
    }
}

impl PipelineResult {
    /// The version of the document's tree. Each change of the tree gives a new one.
    pub(crate) fn tree_version(&self) -> u64 {
        self.dom.inclusive_descendants_version(self.document)
    }

    /// Whether this document needs an update: the one question for the page, for a frame in
    /// its thread and for a frame in a thread of its own. If the answer is no, an update
    /// would have no visible effect (HTML §8.1.7.3 "update the rendering" step 4).
    pub(crate) fn needs_update(&self) -> bool {
        self.update_due
            || self.listed_version != Some(self.tree_version())
            || self.runtime.has_pending_scroll()
            || self.has_dirty_canvas()
            // Only a visible document delivers, so only there does an update end this.
            || (self.is_visible() && elidex_api_observers::has_unreported_target(&self.dom))
    }

    /// Run `script` for this document outside a turn. If it changed something that is
    /// painted, an update is due. A turn has its own baseline ([`Self::run_turn`]).
    pub(crate) fn with_baseline<R>(&mut self, script: impl FnOnce(&mut Self) -> R) -> R {
        let mut render = TurnRender::default();
        render.before_script(self);
        let result = script(self);
        self.update_due |= render.needs_render(self);
        result
    }

    /// Set the visibility of this document, and return whether it changed. A document that
    /// becomes visible needs an update: while it was hidden, no layout observer was called.
    pub(crate) fn set_visible(&mut self, visible: bool) -> bool {
        let changed = self.dom.set_document_visibility(self.document, visible);
        self.update_due |= changed && visible;
        changed
    }

    pub(super) fn render_inputs(&self) -> RenderInputs {
        #[cfg(test)]
        SNAPSHOTS.with(|count| count.set(count.get() + 1));
        let controls = self
            .dom
            .world()
            .query::<(Entity, &FormControlState)>()
            .iter()
            .map(|(entity, state)| Control {
                entity,
                value: state.value.clone(),
                checked: state.checked,
                indeterminate: state.indeterminate,
                selection: (
                    state.cursor_pos(),
                    state.selection_start(),
                    state.selection_end(),
                ),
                selected: state.selected_index,
                options: state.options.iter().map(|o| o.selected).collect(),
            })
            .collect();
        RenderInputs {
            base: elidex_style::uses_document_base(&self.dom, self.document)
                .then(|| self.api_base_url()),
            images: self.dom.image_paint_revision(self.document),
            version: self.tree_version(),
            viewport: self.viewport,
            focus: elidex_dom_api::focus::current_focus(&self.dom, self.document),
            controls,
        }
    }

    pub(super) fn render_changed(&self, before: &RenderInputs) -> bool {
        self.runtime.has_pending_scroll()
            || self.has_dirty_canvas()
            || self.tree_version() != before.version
            || before
                .base
                .as_ref()
                .is_some_and(|base| !crate::screen::same_base(&self.api_base_url(), base))
            || self.dom.image_paint_revision(self.document) != before.images
            || self.viewport != before.viewport
            || elidex_dom_api::focus::current_focus(&self.dom, self.document) != before.focus
            || !self.controls_unchanged(&before.controls)
    }

    fn controls_unchanged(&self, before: &[Control]) -> bool {
        let mut saved = before.iter();
        for (entity, state) in &mut self.dom.world().query::<(Entity, &FormControlState)>() {
            let Some(old) = saved.next() else {
                return false;
            };
            if entity != old.entity
                || state.value != old.value
                || state.checked != old.checked
                || state.indeterminate != old.indeterminate
                || (
                    state.cursor_pos(),
                    state.selection_start(),
                    state.selection_end(),
                ) != old.selection
                || state.selected_index != old.selected
                || !state
                    .options
                    .iter()
                    .map(|o| o.selected)
                    .eq(old.options.iter().copied())
            {
                return false;
            }
        }
        saved.next().is_none()
    }

    /// Embedded and inline documents do not have ContentState's scroll
    /// consumer. Flush the effects used to decide whether to paint.
    pub(super) fn render_after_tasks(&mut self) {
        if self.has_dirty_canvas() {
            self.sync_dirty_canvases();
        }
        if let Some((x, y)) = self.runtime.take_pending_scroll() {
            #[allow(clippy::cast_possible_truncation)] // DOM coordinates to render space
            let offset = elidex_plugin::Vector::new(x as f32, y as f32);
            self.scroll_offset = offset;
            self.runtime.set_scroll_offset(x, y);
        }
        crate::re_render(self);
    }

    /// The update of a frame's document, in both kinds of thread: what
    /// [`Self::render_after_tasks`] does, then its layout observations (HTML §8.1.7.3
    /// "update the rendering" steps 16 and 19).
    pub(crate) fn update_frame(&mut self) {
        self.render_after_tasks();
        self.deliver_layout_observations();
    }

    fn runnable(&self) -> bool {
        self.runtime.has_queued_tasks()
            || self
                .runtime
                .next_timer_deadline()
                .is_some_and(|d| d <= std::time::Instant::now())
    }

    /// Run one turn ([`Self::run_turn`]) and say whether it needs a paint. Never
    /// wait for a future timer. None means there was no work: no queued task, no
    /// due timer and no arrival.
    pub(super) fn pump_host_turn(&mut self) -> Option<bool> {
        if !self.runnable() && !self.runtime.has_deliveries() {
            return None;
        }
        let mut render = TurnRender::default();
        self.run_turn(&mut render);
        Some(render.needs_render(self))
    }

    /// Run one turn of this document (HTML §8.1.7.3 step 2): the queued tasks and
    /// the due timers, then the network events and the workers' messages that have
    /// arrived. What arrives later waits for the next turn, and so does a message
    /// that a task or a delivered callback posts to its own window.
    ///
    /// Every bracket ends with a checkpoint, so none is owed when there is no work,
    /// and none is opened: a bracket costs time that grows with the document.
    pub(crate) fn run_turn(&mut self, render: &mut TurnRender) {
        if self.runnable() {
            self.run_tasks_and_due_timers(render);
        }
        if self.runtime.has_deliveries() {
            render.before_script(self);
            self.deliver_arrivals();
        }
        if let Some(requests) = self.backgrounds.as_mut().filter(|b| b.busy()) {
            let previous = self.dom.image_paint_revision(self.document);
            requests.step(&mut self.dom, &self.network_handle);
            if matches!(render, TurnRender::Idle)
                && previous != self.dom.image_paint_revision(self.document)
            {
                *render = TurnRender::Pixels(previous);
            }
        }
    }

    fn run_tasks_and_due_timers(&mut self, render: &mut TurnRender) {
        #[cfg(test)]
        TURN_BRACKETS.with(|count| count.set(count.get() + 1));
        // The comparison cannot see independent font, media or animation
        // state. CSSOM edits and class changes invalidate the document version.
        // Real timers always request paint, even if scheduled during a drain.
        if self.runtime.has_due_timer(std::time::Instant::now()) {
            *render = TurnRender::Required;
        } else {
            render.before_tasks(self);
        }
        let (timer, _) = self.drain_timers_with_activity();
        if timer {
            *render = TurnRender::Required;
        }
    }

    /// Deliver the network events and then the workers' messages, in ONE batch
    /// bracket (§4.1). What they queue runs in it too, except a posted message
    /// ([`HostDriver::deliver_arrivals`]).
    #[allow(unsafe_code)]
    fn deliver_arrivals(&mut self) {
        #[cfg(test)]
        TURN_BRACKETS.with(|count| count.set(count.get() + 1));
        self.bind_layout_reader();
        let mut ctx = ScriptContext::new(&mut self.session, &mut self.dom, self.document);
        // SAFETY: see `dispatch_event` — the `with_bound` unaliased contract.
        unsafe {
            self.runtime
                .with_bound(&mut ctx, |engine, _| engine.deliver_arrivals());
        }
    }
}
