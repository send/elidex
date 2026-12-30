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

/// A classic script and the document for which it was prepared.
#[derive(Debug)]
pub struct ResolvedScript {
    pub document: Entity,
    pub entity: Entity,
    pub result: ScriptResult,
    pub muted_errors: bool,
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
    fn base_url(&self) -> url::Url;
    fn fetch_script(&mut self, element: Entity, request: elidex_net::Request);
    fn queue_error(&mut self, element: Entity);
    fn fire(&mut self, element: Entity, event: &'static str);
}

impl ResolvedScript {
    /// Execute the script element (HTML §4.12.1.1). Return true only when
    /// the host evaluated a classic script, so the parser can settle its tasks.
    pub fn execute(&self, host: &mut impl ScriptHost) -> bool {
        let (document, entity) = (self.document, self.entity);
        let dom = host.dom();
        if dom.is_destroyed(document) {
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
