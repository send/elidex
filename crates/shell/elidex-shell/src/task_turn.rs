//! Rendering after script (HTML §8.1.7.3). A wake alone says nothing about
//! whether the display list changed.
use crate::PipelineResult;
use elidex_ecs::Entity;
use elidex_form::FormControlState;
use elidex_plugin::{DomString, Size};
use elidex_script_session::HostDriver;

#[cfg(test)]
thread_local! {
    pub(crate) static SNAPSHOTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What a turn compares to see if there is anything new to paint. Whether style and
/// layout must run is asked by `Inputs` in `screen.rs`.
pub(super) struct RenderInputs {
    version: u64,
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

/// A host turn can drain several message generations. Keep one baseline
/// from the first message through the last drain, including network and
/// worker checkpoints. No queued work means no form-value copies.
#[derive(Default)]
pub(crate) enum TurnRender {
    #[default]
    Idle,
    Compare(RenderInputs),
    Required,
}

impl TurnRender {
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

    /// Call before running script that is not a queued task.
    pub(crate) fn before_script(&mut self, pipeline: &PipelineResult) {
        if matches!(self, Self::Idle) {
            *self = Self::Compare(pipeline.render_inputs());
        }
    }

    pub(crate) fn needs_render(self, pipeline: &PipelineResult) -> bool {
        match self {
            Self::Idle => false,
            Self::Compare(before) => pipeline.render_changed(&before),
            Self::Required => true,
        }
    }
}

impl PipelineResult {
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
            version: self.dom.inclusive_descendants_version(self.document),
            viewport: self.viewport,
            focus: elidex_dom_api::focus::current_focus(&self.dom, self.document),
            controls,
        }
    }

    pub(super) fn render_changed(&self, before: &RenderInputs) -> bool {
        self.runtime.has_pending_scroll()
            || self.has_dirty_canvas()
            || self.dom.inclusive_descendants_version(self.document) != before.version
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

    fn runnable(&self) -> bool {
        self.runtime.has_queued_tasks()
            || self
                .runtime
                .next_timer_deadline()
                .is_some_and(|d| d <= std::time::Instant::now())
    }

    pub(super) fn pump_tasks_and_due_timers(&mut self) {
        if self.runnable() {
            self.drain_timers();
        }
    }

    /// Run one generation followed by its due timers. Never wait for a
    /// future timer. None means there was no work.
    pub(super) fn pump_host_turn(&mut self) -> Option<bool> {
        if !self.runnable() {
            return None;
        }
        let mut render = TurnRender::default();
        self.pump_into(&mut render);
        Some(render.needs_render(self))
    }

    pub(crate) fn pump_into(&mut self, render: &mut TurnRender) {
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
}
