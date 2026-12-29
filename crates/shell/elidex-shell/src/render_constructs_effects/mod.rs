//! BX-0 §4.3. Measure render writes independently of the contract cells.
use crate::screen::check::put_back;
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
pub(super) struct Entries(Arc<[AtomicUsize; 10]>);
impl Entries {
    fn snapshot(&self) -> [usize; 10] {
        std::array::from_fn(|i| self.0[i].load(Ordering::Relaxed))
    }
    pub(super) fn total(&self) -> usize {
        self.snapshot().iter().sum()
    }
}

/// The dispatcher that a counter wraps. Empty only before `count_entries` fills it
/// and after `pass` takes it out, and no event fires then.
type Inner = Arc<Mutex<Option<Box<dyn MutationDispatcher + Send + Sync>>>>;

struct EntryCounter {
    inner: Inner,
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
            MutationEvent::SubtreeCreated { .. } => 7,
            MutationEvent::Adopt { .. } => 8,
            MutationEvent::InsertionFinished { .. } => 9,
        };
        self.counts.0[i].fetch_add(1, Ordering::Relaxed);
        self.inner
            .lock()
            .unwrap()
            .as_mut()
            .expect("the counter wraps a dispatcher")
            .dispatch(event, dom);
    }
}

/// Wrap the installed dispatcher in a counter. `None` when none is installed, and
/// none is then left behind.
fn count_entries(dom: &mut EcsDom) -> Option<(Entries, Inner)> {
    let counts = Entries::default();
    let inner = Inner::default();
    let previous = dom.set_mutation_dispatcher(Box::new(EntryCounter {
        inner: inner.clone(),
        counts: counts.clone(),
    }));
    if previous.is_none() {
        put_back(dom, None);
        return None;
    }
    *inner.lock().unwrap() = previous;
    Some((counts, inner))
}

fn install(dom: &mut EcsDom) -> Option<Entries> {
    count_entries(dom).map(|(counts, _)| counts)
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
        let Some((counts, inner)) = count_entries(&mut p.dom) else {
            re_render(p);
            return Entries::default();
        };
        re_render(p);
        // An unbind may legitimately clear the dispatcher, and a bind replace it.
        // The original stays only if the counter stayed installed through this
        // frame, that is, if the box that comes back is the counter's.
        let original = inner.lock().unwrap().take().expect("filled above");
        let current = p.dom.set_mutation_dispatcher(original);
        let counter_stayed = current.is_some() && Arc::strong_count(&inner) == 2;
        if !counter_stayed {
            put_back(&mut p.dom, current);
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
                    None,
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
