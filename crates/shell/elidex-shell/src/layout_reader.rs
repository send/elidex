//! Synchronous layout reads for the script session.

use super::{
    animation, capture_before_change, screen, AnimationEngine, EcsDom, Entity, FrameDuties,
    LayoutRun, PipelineResult, Screen,
};
use elidex_script_session::{DomApiError, DomApiErrorKind, HostDriver};

struct ScreenRead {
    document_url: url::Url,
    screen: Screen,
    animations: AnimationEngine,
}

impl std::fmt::Debug for ScreenRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScreenRead")
            .field("document", &self.screen.document)
            .finish_non_exhaustive()
    }
}

impl ScreenRead {
    fn update_layout(&mut self, dom: &mut EcsDom, target: Entity) -> Result<(), DomApiError> {
        // The reader can outlive the call that bound it to the VM.
        let entry = elidex_layout::LayoutEntry::capture();
        self.screen.base =
            elidex_dom_api::api_base_url(dom, self.screen.document, &self.document_url);
        let current = self.screen.current_at(dom, FrameDuties::Open, entry);
        if !current {
            elidex_stack::ensure_render_entry().map_err(|_| DomApiError {
                kind: DomApiErrorKind::StackExhausted,
                message: "Insufficient stack for synchronous layout".into(),
            })?;
        }
        capture_before_change(dom, self.screen.document);
        let kept = current || self.run_pass(dom, FrameDuties::Open, entry) == LayoutRun::Kept;
        #[cfg(not(test))]
        let _ = (target, kept);
        #[cfg(test)]
        if kept && screen::check::enabled() {
            let document = self.screen.document;
            let rerun = screen::check::Rerun::start(dom, document, Some(target));
            let _ = self.run_pass(dom, rerun.duties(), entry);
            rerun.finish(dom, document, Some(target));
        }
        Ok(())
    }

    fn pay_boxes(&mut self, dom: &mut EcsDom, target: Entity) -> Result<(), DomApiError> {
        let document = self.screen.document;
        if dom.world().satisfies::<&screen::BoxesOwed>(document) {
            self.update_layout(dom, target)?;
        }
        Ok(())
    }

    fn run_pass(
        &mut self,
        dom: &mut EcsDom,
        duties: FrameDuties,
        entry: elidex_layout::LayoutEntry,
    ) -> LayoutRun {
        let screen = &self.screen;
        let pass = screen.begin(dom, &mut self.animations, duties, entry);
        animation::apply_samples(
            dom,
            screen.document,
            &screen.registry,
            screen.viewport,
            screen.media.resolution_dppx,
            &self.animations,
        );
        pass.finish(dom)
    }
}

impl elidex_script_session::LayoutReader for ScreenRead {
    fn document_url_changed(&mut self, url: &url::Url) {
        self.document_url.clone_from(url);
    }
    fn refresh(
        &mut self,
        dom: &mut EcsDom,
        target: Entity,
        property: &str,
    ) -> Result<bool, DomApiError> {
        let name = if property.starts_with("--") {
            "--*"
        } else {
            property
        };
        elidex_plugin::tally::count("script-reads", name);
        self.update_layout(dom, target)?;
        Ok(elidex_layout::geometry_applies(dom, target, property))
    }

    fn style_path(
        &mut self,
        dom: &mut EcsDom,
        target: Entity,
    ) -> Result<Option<Vec<(Entity, elidex_plugin::ComputedStyle)>>, DomApiError> {
        let document = self.screen.document;
        let published = dom
            .world()
            .satisfies::<&elidex_plugin::ComputedStyle>(target);
        if published {
            if !dom.world().satisfies::<&screen::AnsweredByPath>(document) {
                return Ok(None);
            }
            // A sample is written over the published style only.
            if animation::has_effect(dom, target) {
                self.pay_boxes(dom, target)?;
                return Ok(None);
            }
        }
        self.screen.base = elidex_dom_api::api_base_url(dom, document, &self.document_url);
        let path = self.screen.style_path(dom, target);
        elidex_plugin::tally::count(
            "style-reads",
            match (path.is_some(), published) {
                (true, true) => "path-of-a-styled-element",
                (true, false) => "path-of-a-new-element",
                (false, _) => "no-path",
            },
        );
        if path.is_some() {
            let _ = dom.world_mut().insert_one(document, screen::AnsweredByPath);
            if !published {
                let _ = dom.world_mut().insert_one(document, screen::BoxesOwed);
            }
        } else if !published {
            self.update_layout(dom, target)?;
        }
        Ok(path)
    }

    fn refresh_boxes(&mut self, dom: &mut EcsDom, target: Entity) -> Result<(), DomApiError> {
        self.pay_boxes(dom, target)
    }

    fn rendered_text(
        &mut self,
        dom: &mut EcsDom,
        target: Entity,
    ) -> Result<Option<Vec<elidex_plugin::RenderedTextItem>>, DomApiError> {
        self.update_layout(dom, target)?;
        Ok(elidex_layout::rendered_text_items(dom, target))
    }
}

impl PipelineResult {
    pub(super) fn bind_layout_reader(&mut self) {
        self.session.set_layout_reader(ScreenRead {
            document_url: self
                .runtime
                .current_url()
                .unwrap_or_else(elidex_ecs::about_blank_url),
            screen: Screen::from(&*self),
            animations: self.animation_engine.clone(),
        });
    }
}
