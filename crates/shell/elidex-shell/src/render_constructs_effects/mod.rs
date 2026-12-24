//! BX-0 §4.3. Measure render writes independently of the contract cells.
use crate::{
    build_pipeline_interactive, parse_compat_stylesheet_with_registry, re_render,
    resolve_with_mode, HostDriver, PipelineResult, ScriptContext, ScriptEngine,
};
use elidex_ecs::{
    AnonymousTableMarker, EcsDom, Entity, MutationDispatcher, MutationEvent, PseudoElementMarker,
};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};

pub(super) mod hypotheses;
pub(super) mod rows;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Regime {
    Frame,
    Bound,
}
pub(super) use Regime::{Bound, Frame};
const REGIMES: [Regime; 2] = [Frame, Bound];
impl Regime {
    fn name(self) -> &'static str {
        match self {
            Frame => "R-frame",
            Bound => "R-bound",
        }
    }
    fn report(self, row: &str, fixture: &str, value: impl std::fmt::Display) {
        println!("BX0 {row} {} {fixture} {value}", self.name());
    }
}

#[derive(Default, Clone)]
pub(super) struct Entries(Arc<[AtomicUsize; 9]>);
impl Entries {
    fn snapshot(&self) -> [usize; 9] {
        std::array::from_fn(|i| self.0[i].load(Ordering::Relaxed))
    }
    pub(super) fn total(&self) -> usize {
        self.snapshot().iter().sum()
    }
}

struct EntryCounter {
    inner: Arc<Mutex<Box<dyn MutationDispatcher + Send + Sync>>>,
    counts: Entries,
}

impl MutationDispatcher for EntryCounter {
    fn dispatch(&mut self, event: &MutationEvent<'_>, dom: &mut EcsDom) {
        let i = match event {
            MutationEvent::Insert { .. } => 0,
            MutationEvent::Remove { .. } => 1,
            MutationEvent::TextChange { .. } => 2,
            MutationEvent::ReplaceData { .. } => 3,
            MutationEvent::SplitText { .. } => 4,
            MutationEvent::NormalizeMerge { .. } => 5,
            MutationEvent::AttributeChange { .. } => 6,
            MutationEvent::CloneCreated { .. } => 7,
            MutationEvent::Adopt { .. } => 8,
        };
        self.counts.0[i].fetch_add(1, Ordering::Relaxed);
        self.inner.lock().unwrap().dispatch(event, dom);
    }
}

fn install(dom: &mut EcsDom) -> Option<Entries> {
    let inner = dom.take_mutation_dispatcher()?;
    let counts = Entries::default();
    dom.set_mutation_dispatcher(Box::new(EntryCounter {
        inner: Arc::new(Mutex::new(inner)),
        counts: counts.clone(),
    }));
    Some(counts)
}

pub(super) fn eval(p: &mut PipelineResult, js: &str) {
    let result = p.eval_script(js);
    assert!(result.outcome.is_ok(), "{js}: {:?}", result.error);
}
pub(super) fn id(p: &PipelineResult, name: &str) -> Entity {
    p.dom
        .find_by_id(p.document, name)
        .unwrap_or_else(|| panic!("missing #{name}"))
}

// The shell's eval returns only success/failure. Export the answer outside
// the observed subtree. Version measurements never call this between reads.
pub(super) fn read(p: &mut PipelineResult, expression: &str) -> String {
    eval(
        p,
        &format!("document.documentElement.setAttribute('data-answer',String(({expression})))"),
    );
    let root = p.dom.query_by_tag("html")[0];
    p.dom
        .get_attribute(root, "data-answer")
        .unwrap()
        .to_scalar()
        .into_owned()
}

// Keep the fallback list outside the mutable #rules sheet. All fixtures,
// including generated text and content-state input tests, inherit it.
pub(crate) fn fixture_css(rules: &str) -> String {
    format!("body{{font-family:Arial, 'Liberation Sans', 'DejaVu Sans', 'Noto Sans'}}{rules}")
}

// The interactive builder already resolves style. Activate the fixture only
// after that initial pass so the first observed render really is the first.
pub(super) fn fixture(html: &str, css: &str) -> PipelineResult {
    let mut p = build_pipeline_interactive(
        &format!(
            "<!doctype html><style>{}</style><style id='rules'></style><body>{html}",
            fixture_css("")
        ),
        "",
    );
    eval(
        &mut p,
        &format!(
            "globalThis.byId = s => document.getElementById(s); byId('rules').textContent = {css:?};"
        ),
    );
    p
}

pub(super) const TABLE_HTML:&str="<div id='block'><div id='cell'><input id='input'><x-probe></x-probe></div></div><div id='table'><div id='x'>X</div><div id='y'>Y</div></div>";
pub(super) const TABLE_CSS: &str = "#table{display:table} #cell,#x,#y{display:table-cell}";
pub(super) fn table() -> PipelineResult {
    fixture(TABLE_HTML, TABLE_CSS)
}
// Remove both orphan runs and introduce a fresh row. BF-1 keeps the
// old wrappers attached instead of detaching them into a reuse pool.
pub(super) fn pool() -> PipelineResult {
    fixture("<div id='block'><div id='one'>1</div><div>gap</div><div id='two'>2</div><div id='fresh'>3</div></div><div id='table'><div id='x'>X</div></div>",
        "#one,#two{display:table-row}#table{display:table}#x{display:table-cell}")
}
pub(super) const CHANGE_RUNS: &str =
    "byId('one').remove();byId('two').remove();byId('fresh').style.display='table-row'";

pub(super) fn generated(text: &str) -> PipelineResult {
    fixture(&format!("<p id='p'>{text}</p>"), "p::before{content:'x'}")
}
pub(super) fn case(f: &str) -> PipelineResult {
    match f {
        "T" => table(),
        "G" => generated("y"),
        "G-empty" => generated(""),
        _ => unreachable!(),
    }
}
pub(super) fn produced(p: &PipelineResult, parent: &str) -> Entity {
    let author = id(p, parent);
    p.dom
        .children_iter(author)
        .find(|&child| match parent {
            "p" | "option" => p.dom.world().get::<&PseudoElementMarker>(child).is_ok(),
            _ => p.dom.world().get::<&AnonymousTableMarker>(child).is_ok(),
        })
        .unwrap_or_else(|| panic!("producer did not run under #{parent}"))
}
fn check(p: &PipelineResult, f: &str) {
    if f == "T" {
        produced(p, "block");
        produced(p, "table");
    } else {
        produced(p, "p");
    }
}

pub(super) fn control(p: &mut PipelineResult, js: &str) -> Entries {
    let mut ctx = ScriptContext::new(&mut p.session, &mut p.dom, p.document);
    // SAFETY: the exclusive pipeline borrow owns the runtime and context
    // throughout the bracket. No raw reference escapes it.
    #[allow(unsafe_code)]
    unsafe {
        p.runtime.with_bound(&mut ctx, |engine, ctx| {
            let counts = install(engine.bound_dom_mut().unwrap()).expect("script dispatcher");
            let result = engine.eval(js, ctx);
            assert!(result.outcome.is_ok(), "{js}: {:?}", result.error);
            counts
        })
    }
}

pub(super) fn pass(p: &mut PipelineResult, r: Regime) -> Entries {
    if r == Frame {
        let Some(inner) = p.dom.take_mutation_dispatcher() else {
            re_render(p);
            return Entries::default();
        };
        // An unbind may legitimately clear the dispatcher. Restore the original
        // only if it stayed installed through this frame.
        let counts = Entries::default();
        let inner = Arc::new(Mutex::new(inner));
        p.dom.set_mutation_dispatcher(Box::new(EntryCounter {
            inner: inner.clone(),
            counts: counts.clone(),
        }));
        re_render(p);
        if let Some(current) = p.dom.take_mutation_dispatcher() {
            if Arc::strong_count(&inner) == 2 {
                drop(current);
                p.dom
                    .set_mutation_dispatcher(Arc::into_inner(inner).unwrap().into_inner().unwrap());
            } else {
                p.dom.set_mutation_dispatcher(current);
            }
        }
        return counts;
    }
    bound_pass(p, true, true)
}

pub(super) fn bound_pass(p: &mut PipelineResult, style: bool, layout: bool) -> Entries {
    bracket(p, style, layout, "", "")
}

// Live ranges and iterators are scoped to one VM bind. Keep the setup,
// the render and the control in the same bracket.
pub(super) fn bracket(
    p: &mut PipelineResult,
    style: bool,
    layout: bool,
    setup: &str,
    finish: &str,
) -> Entries {
    let mut ctx = ScriptContext::new(&mut p.session, &mut p.dom, p.document);
    // SAFETY: hold the exclusive pipeline borrow for the whole bracket.
    // DOM access is exclusively via the bound engine, never via ctx.
    #[allow(unsafe_code)]
    unsafe {
        p.runtime.with_bound(&mut ctx, |engine, ctx| {
            if !setup.is_empty() {
                let result = engine.eval(setup, ctx);
                assert!(result.outcome.is_ok(), "{setup}: {:?}", result.error);
            }
            let dom = engine.bound_dom_mut().unwrap();
            let counts = install(dom).expect("bound dispatcher");
            if style {
                let sheets = elidex_dom_api::collect_document_stylesheets(p.document, dom, |css| {
                    Arc::new(parse_compat_stylesheet_with_registry(
                        css,
                        elidex_css::Origin::Author,
                        &p.registry,
                    ))
                });
                let refs: Vec<_> = sheets.iter().map(AsRef::as_ref).collect();
                resolve_with_mode(
                    dom,
                    &refs,
                    &p.registry,
                    p.viewport,
                    p.device_facts.media_environment(p.viewport),
                    p.engine_mode,
                );
            }
            if layout {
                elidex_layout::layout_tree(dom, p.viewport, &p.font_db);
            }
            // Freeze the counts before draining any script callbacks.
            let measured = Entries(Arc::new(counts.snapshot().map(AtomicUsize::new)));
            engine.drain_reactions(ctx);
            engine.run_microtasks(ctx);
            if !finish.is_empty() {
                let result = engine.eval(finish, ctx);
                assert!(result.outcome.is_ok(), "{finish}: {:?}", result.error);
            }
            measured
        })
    }
}
