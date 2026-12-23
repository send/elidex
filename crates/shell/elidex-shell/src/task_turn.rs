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

#[derive(PartialEq)]
pub(super) struct RenderInputs {
    version: u64,
    viewport: Size,
    focus: Option<Entity>,
    controls: Vec<Control>,
}

// Live values and selection can change without an attribute write.
// Query just the control archetypes, never walk the document.
#[derive(PartialEq)]
struct Control {
    entity: Entity,
    value: DomString,
    checked: bool,
    indeterminate: bool,
    selection: (usize, usize, usize),
    selected: i32,
    options: Vec<bool>,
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
            || self.render_inputs() != *before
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
        // Compare only message turns. The snapshot cannot see independent
        // font, media or animation state. CSSOM edits and class changes
        // invalidate the document version. Real timers always request paint.
        let before = (self.runtime.has_only_window_messages()
            && !self.runtime.has_due_timer(std::time::Instant::now()))
        .then(|| self.render_inputs());
        let (timer, _) = self.drain_timers_with_activity();
        Some(timer || before.is_none_or(|inputs| self.render_changed(&inputs)))
    }
}
