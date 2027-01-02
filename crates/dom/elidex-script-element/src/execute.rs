//! Execute the script element (HTML §4.12.1.1).

use elidex_ecs::{EcsDom, Entity, ScriptLists};

/// The value of Document.currentScript, including during a nested evaluation.
#[must_use]
pub fn current_script(dom: &EcsDom, document: Entity) -> Option<Entity> {
    dom.world()
        .get::<&ScriptLists>(document)
        .ok()
        .and_then(|lists| lists.current)
}

fn set_current(dom: &mut EcsDom, document: Entity, current: Option<Entity>) -> Option<Entity> {
    if let Ok(mut lists) = dom.world().get::<&mut ScriptLists>(document) {
        return std::mem::replace(&mut lists.current, current);
    }
    let _ = dom.world_mut().insert_one(
        document,
        ScriptLists {
            current,
            ..ScriptLists::default()
        },
    );
    None
}

/// Outcome at the parser/loader boundary. Preparation errors queue a task
/// (HTML §4.12.1.1, prepare 35.3 and 35.6), unlike fetch errors (execute 4).
#[derive(Debug, PartialEq, Eq)]
pub enum ScriptResult {
    Inline(elidex_plugin::DomString),
    External(elidex_plugin::DomString),
    FetchError,
    PreparationError,
}

/// An element's result, ready for execution.
#[derive(Debug)]
pub struct ReadyScript {
    result: ScriptResult,
    muted_errors: bool,
}

/// HTML §8.1.4.1, classic script input at the host boundary.
#[derive(Clone, Copy, Debug)]
pub struct ClassicScript<'a> {
    pub source: &'a str,
    pub muted_errors: bool,
}

/// The host lends its DOM only between calls that can enter page code.
pub trait ScriptHost {
    fn dom(&mut self) -> &mut EcsDom;
    fn run_classic(&mut self, script: ClassicScript<'_>);
    fn script_origin(&self) -> elidex_plugin::SecurityOrigin;
    /// What a script that is prepared now parses its URL in.
    fn url_environment(&self) -> elidex_ecs::UrlEnvironment;
    fn fetch_script(&mut self, element: Entity, request: elidex_net::Request);
    fn queue_error(&mut self, element: Entity);
    fn fire(&mut self, element: Entity, event: &'static str);
}

/// Consume the element's result at most once, without borrowing the world
/// across execution. Return true if the host evaluated a classic script.
pub fn execute_ready(host: &mut impl ScriptHost, document: Entity, entity: Entity) -> bool {
    let Ok(ready) = host.dom().world_mut().remove_one::<ReadyScript>(entity) else {
        return false;
    };
    ready.execute(host, document, entity)
}

impl ReadyScript {
    #[must_use]
    pub fn result(&self) -> &ScriptResult {
        &self.result
    }

    #[must_use]
    pub fn muted_errors(&self) -> bool {
        self.muted_errors
    }

    /// A result available without an outstanding host request.
    #[must_use]
    pub fn new(result: ScriptResult, muted_errors: bool) -> Self {
        Self {
            result,
            muted_errors,
        }
    }

    /// Associate the result with its element and record only the element
    /// in the document's execution order (HTML §4.12.1.1, prepare 35–38).
    pub fn store_parser_result(
        self,
        dom: &mut EcsDom,
        parser: &mut elidex_ecs::ParserScripts,
        entity: Entity,
        schedule: crate::ScriptSchedule,
    ) {
        if self.result != ScriptResult::PreparationError
            && schedule == crate::ScriptSchedule::AsSoonAsPossible
        {
            if dom.world_mut().insert_one(entity, self).is_ok() {
                crate::ParserAsync::Fetched.store(dom, parser, entity);
            }
            return;
        }
        let list = if self.result != ScriptResult::PreparationError
            && schedule == crate::ScriptSchedule::AfterParsing
        {
            &mut parser.deferred
        } else {
            &mut parser.ordinary
        };
        if dom.world_mut().insert_one(entity, self).is_ok() {
            list.push(entity);
        }
    }

    /// HTML §4.12.1.1, execute the script element, steps 1–8.
    pub(crate) fn execute(
        self,
        host: &mut impl ScriptHost,
        document: Entity,
        entity: Entity,
    ) -> bool {
        let dom = host.dom();
        if dom.is_destroyed(document)
            || dom
                .world()
                .get::<&elidex_ecs::ScriptState>(entity)
                .ok()
                .and_then(|state| state.preparation_document)
                != Some(document)
        {
            return false;
        }
        match &self.result {
            ScriptResult::PreparationError => host.queue_error(entity),
            _ if dom.node_document(entity) != Some(document) => {}
            ScriptResult::FetchError => host.fire(entity, "error"),
            ScriptResult::Inline(text) | ScriptResult::External(text) => {
                // Disconnection alone does not hide a script. No World borrow
                // spans evaluation, which can run another script recursively.
                let current = (!dom.is_shadow_root(dom.find_tree_root(entity))).then_some(entity);
                let previous = set_current(dom, document, current);
                // Scalar-only VM input until #11-vm-source-text-code-points.
                let form = match &self.result {
                    ScriptResult::Inline(_) => "inline",
                    _ => "external",
                };
                elidex_plugin::tally::stage(&format!("script begin, {form}"));
                host.run_classic(ClassicScript {
                    source: &text.to_scalar(),
                    muted_errors: self.muted_errors,
                });
                elidex_plugin::tally::stage("script end");
                set_current(host.dom(), document, previous);
                if matches!(self.result, ScriptResult::External(_))
                    && !host.dom().is_destroyed(document)
                {
                    host.fire(entity, "load");
                }
                return true;
            }
        }
        false
    }
}

/// HTML §13.2.7 steps 9–10. The executing head stays in the list until
/// execution returns. A later insertion cannot rescind a queued load.
#[must_use]
pub fn queue_load_if_ready(dom: &mut EcsDom, document: Entity) -> bool {
    if dom.is_destroyed(document)
        || dom
            .world()
            .get::<&ScriptLists>(document)
            .is_ok_and(|lists| !lists.in_order.is_empty() || !lists.as_soon_as_possible.is_empty())
    {
        return false;
    }
    dom.advance_document_loading(document, elidex_ecs::DocumentLoading::LoadQueued)
}
