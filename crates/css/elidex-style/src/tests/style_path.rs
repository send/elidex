//! The style that [`resolve_style_path`] gives is the one of a pass. Every pass of this
//! crate's tests is compared, up to a size; the tests below add the pages.
use super::*;
use elidex_ecs::NodeKind;
use std::cell::Cell;

/// Larger pages are compared only where a test asks for it.
const COMPARED: usize = 64;

thread_local! { static COMPARE: Cell<bool> = const { Cell::new(true) }; }

/// Passes on this thread are not compared while this lives: for a test that counts what a
/// pass asks for.
pub(super) struct Off(bool);

pub(super) fn off() -> Off {
    Off(COMPARE.replace(false))
}

impl Drop for Off {
    fn drop(&mut self) {
        COMPARE.set(self.0);
    }
}

pub(crate) fn compare_with_pass(dom: &mut EcsDom, inputs: &StyleInputs<'_>) {
    if COMPARE.get() && elements(dom).len() <= COMPARED {
        compare(dom, inputs);
    }
}

fn elements(dom: &EcsDom) -> Vec<Entity> {
    let mut query = dom.world().query::<(Entity, &NodeKind)>();
    query
        .iter()
        .filter(|(_, kind)| **kind == NodeKind::Element)
        .map(|(entity, _)| entity)
        .collect()
}

/// Every element of the flat tree has a style from the last pass, and its path gives the
/// same one. Returns how many there were. No page here reaches the limit on the CSS of all
/// shadow trees, which is an exception of [`resolve_style_path`]'s contract.
fn compare(dom: &mut EcsDom, inputs: &StyleInputs<'_>) -> usize {
    let mut compared = 0;
    for entity in elements(dom) {
        let Some(path) = resolve_style_path(dom, inputs, entity) else {
            assert!(!dom.in_document_flat_tree(entity), "no path to {entity:?}");
            continue;
        };
        let (last, style) = path.last().expect("the element itself");
        assert_eq!(*last, entity);
        let published = get_style(dom, entity);
        let tag = dom.classify_known_element(entity, |ns, tag| (ns, tag.to_owned()));
        assert_eq!(*style, published, "{tag:?} {entity:?}");
        for property in ["min-width", "min-height"] {
            assert_eq!(
                resolved_value_for_element(
                    property,
                    style,
                    dom,
                    entity,
                    None,
                    Ancestors::Path(&path)
                ),
                resolved_value_for_element(
                    property,
                    &published,
                    dom,
                    entity,
                    None,
                    Ancestors::Published
                ),
                "{property} of {tag:?}"
            );
        }
        compared += 1;
    }
    compared
}

/// How many physical edges the path that needs the most of them walks, without sheets.
pub(super) fn most_edges_of_a_path(dom: &mut EcsDom) -> usize {
    let mut most = 0;
    for entity in elements(dom) {
        let before = dom.slot_work_fixture()[0];
        if resolve_style_path(dom, &inputs(&[]), entity).is_some() {
            most = most.max(dom.slot_work_fixture()[0] - before);
        }
    }
    most
}

const SIZE: Size = Size {
    width: 800.,
    height: 600.,
};

fn inputs<'a>(sheets: &'a [&'a Stylesheet]) -> StyleInputs<'a> {
    StyleInputs {
        author_stylesheets: sheets,
        extra_ua_sheets: &[],
        hint_generator: &no_hints,
        viewport: SIZE,
        media: MediaEnvironment::for_viewport(SIZE, Medium::Screen),
        base: None,
    }
}

fn sheet(css: &str) -> Stylesheet {
    elidex_css::parse_stylesheet_with_registry(css, Origin::Author, default_css_property_registry())
}

fn add(dom: &mut EcsDom, parent: Entity, tag: &str, attrs: &[(&str, &str)]) -> Entity {
    let mut list = Attributes::default();
    for (name, value) in attrs {
        list.set(*name, *value);
    }
    let element = dom.create_element_ownerless_fixture(tag, list);
    assert!(dom.append_child(parent, element));
    element
}

/// Run a pass, compare all of it, and give the number of elements compared.
fn pass(dom: &mut EcsDom, css: &str) -> usize {
    let _off = off();
    let sheet = sheet(css);
    let sheets = [&sheet];
    let inputs = inputs(&sheets);
    resolve_styles_with_compat(dom, &inputs);
    compare(dom, &inputs)
}

#[test]
fn the_path_goes_as_deep_as_the_page() {
    let (mut dom, _, _, body) = build_simple_dom();
    let mut parent = body;
    for level in 0..200 {
        let class = ["a", "b", "c"][level % 3];
        parent = add(&mut dom, parent, "div", &[("class", class)]);
    }
    let css = "html{font-size:20px;--x:3em;color:red} \
               .a{font-size:1.02em;width:2rem;--y:var(--x)} \
               .b{font-size:.99em;line-height:2;padding:1lh;color:inherit} \
               .c{margin:var(--y);display:contents;min-width:auto} \
               .a > .b:first-child{border:1px solid currentcolor} \
               @media (min-width:500px){.c{height:1vw}} @media (min-width:900px){.c{height:0}}";
    assert_eq!(pass(&mut dom, css), 202);
}

#[test]
fn the_path_gives_what_the_parent_decides() {
    let (mut dom, _, html, body) = build_simple_dom();
    for display in [
        "none",
        "contents",
        "flex",
        "inline-flex",
        "grid",
        "flow-root",
        "table",
    ] {
        let style = format!("display:{display};float:left");
        let parent = add(&mut dom, body, "div", &[("style", &style)]);
        let through = add(&mut dom, parent, "div", &[("style", "display:contents")]);
        for parent in [parent, through] {
            add(&mut dom, parent, "span", &[]);
            add(
                &mut dom,
                parent,
                "span",
                &[("style", "position:absolute;display:inline")],
            );
        }
    }
    let row = add(&mut dom, body, "table", &[]);
    let row = add(&mut dom, row, "tr", &[]);
    add(&mut dom, row, "th", &[]);
    let list = add(&mut dom, body, "ol", &[("reversed", ""), ("start", "7")]);
    add(&mut dom, list, "li", &[("value", "3")]);
    add(&mut dom, list, "li", &[]);
    let list = add(&mut dom, body, "ul", &[]);
    add(&mut dom, list, "li", &[]);
    let count = pass(
        &mut dom,
        "div::before,li::after{content:'x'} div:empty{color:red}",
    );
    assert_eq!(count, 2 + 7 * 6 + 3 + 3 + 2);

    // The viewport takes the overflow of the root, or that of the body.
    for (root, of_body) in [
        ("visible", "hidden"),
        ("scroll", "hidden"),
        ("visible", "visible"),
    ] {
        dom.set_attribute(html, "style", format!("overflow:{root}"));
        dom.set_attribute(body, "style", format!("overflow:{of_body}"));
        add(&mut dom, body, "p", &[("style", "overflow:inherit")]);
        pass(&mut dom, "");
    }
    dom.set_attribute(body, "style", "overflow:hidden;display:none");
    pass(&mut dom, "");
}

/// A shadow tree with `:host`, `::slotted()`, a named and a default slot, fallback, and a
/// slot that forwards into a second tree.
fn shadow_page() -> (EcsDom, Vec<Entity>) {
    let (mut dom, _, _, body) = build_simple_dom();
    let host = add(&mut dom, body, "div", &[("class", "host")]);
    let named = add(&mut dom, host, "i", &[("slot", "n"), ("class", "out")]);
    let light = add(&mut dom, host, "b", &[("class", "out")]);
    let leaf = add(&mut dom, light, "u", &[]);
    let tree = setup_shadow_with_style(
        &mut dom,
        host,
        ":host{color:red;font-size:30px} ::slotted(.out){font-size:2em;margin:1px} \
         .in{color:lime} slot{letter-spacing:2px} .out{color:white}",
    );
    let wrap = add(&mut dom, tree, "div", &[("class", "in")]);
    add(&mut dom, wrap, "slot", &[("name", "n")]);
    let unused = add(&mut dom, wrap, "slot", &[("name", "none")]);
    let fallback = add(&mut dom, unused, "em", &[("class", "in out")]);
    let inner = add(&mut dom, wrap, "section", &[]);
    let forwarded = add(&mut dom, inner, "slot", &[]);
    let inner_tree = setup_shadow_with_style(
        &mut dom,
        inner,
        ":host{word-spacing:3px} ::slotted(*){text-indent:4px;font-size:3em}",
    );
    let last = add(&mut dom, inner_tree, "slot", &[]);
    (
        dom,
        vec![
            host, named, light, leaf, wrap, fallback, inner, forwarded, last,
        ],
    )
}

const OUTER: &str = ".out{padding:5px} .in{padding:9px} .host{font-size:10px}";

#[test]
fn the_path_follows_the_scopes_of_shadow_trees() {
    let (mut dom, elements) = shadow_page();
    pass(&mut dom, OUTER);
    for element in elements {
        assert!(dom.in_document_flat_tree(element));
    }
    // The page has what it is for.
    let em = |tag: &str, size: f32| {
        let node = elements_with_tag(&dom, tag);
        assert!(
            (get_style(&dom, node).font_size - size).abs() < 0.01,
            "{tag}"
        );
    };
    // CSS Cascade 5 §6.1, Context: both trees have a normal rule for the forwarded element,
    // and that of the outer tree wins. The inner tree alone sets the indent.
    em("i", 20.);
    em("b", 20.);
    let indent = |tag: &str| get_style(&dom, elements_with_tag(&dom, tag)).text_indent;
    assert_ne!(indent("b"), indent("i"));
}

fn elements_with_tag(dom: &EcsDom, tag: &str) -> Entity {
    let mut found = elements(dom).into_iter().filter(|entity| {
        dom.matches_element_name(*entity, elidex_ecs::ElementNameQuery::Html(tag))
    });
    let first = found.next().unwrap();
    assert_eq!(found.next(), None);
    first
}

/// The styles that an earlier pass left play no part: after a change of an ancestor and of
/// the sheet, the path gives what a pass would.
#[test]
fn the_path_reads_no_published_style() {
    let _off = off();
    let change = |dom: &mut EcsDom| {
        let host = elements(dom)
            .into_iter()
            .find(|entity| {
                dom.world()
                    .get::<&Attributes>(*entity)
                    .is_ok_and(|attrs| attrs.get("class").is_some_and(|class| class == "host"))
            })
            .unwrap();
        dom.set_attribute(host, "style", "font-size:44px;visibility:hidden");
        let body = elements_with_tag(dom, "body");
        dom.set_attribute(body, "style", "cursor:pointer");
        let b = elements_with_tag(dom, "b");
        add(dom, b, "kbd", &[]);
    };
    let (old, new) = (
        sheet(OUTER),
        sheet(".out{padding:6px} body{text-align:right}"),
    );
    let (mut read, _) = shadow_page();
    resolve_styles_with_compat(&mut read, &inputs(&[&old]));
    change(&mut read);
    let (mut passed, _) = shadow_page();
    change(&mut passed);
    let sheets = [&new];
    let inputs = inputs(&sheets);
    resolve_styles_with_compat(&mut passed, &inputs);

    let (mut now, mut then) = (elements(&read), elements(&passed));
    now.sort_unstable();
    then.sort_unstable();
    assert_eq!(now.len(), then.len());
    let mut compared = 0;
    for (now, then) in now.into_iter().zip(then) {
        assert_eq!(
            read.classify_known_element(now, |ns, tag| (ns, tag.to_owned())),
            passed.classify_known_element(then, |ns, tag| (ns, tag.to_owned()))
        );
        let Some(path) = resolve_style_path(&mut read, &inputs, now) else {
            continue;
        };
        assert_eq!(path.last().unwrap().1, get_style(&passed, then));
        compared += 1;
    }
    assert!(compared >= 14, "{compared}");
}

#[test]
fn there_is_a_path_only_in_the_flat_tree() {
    let _off = off();
    let (mut dom, root, _, body) = build_simple_dom();
    let host = add(&mut dom, body, "div", &[]);
    let unassigned = add(&mut dom, host, "p", &[("slot", "nowhere")]);
    setup_shadow_with_style(&mut dom, host, "p{color:red}");
    let detached = dom.create_element_ownerless_fixture("p", Attributes::default());
    let inputs = inputs(&[]);
    for (node, there) in [
        (body, true),
        (host, true),
        (unassigned, false),
        (detached, false),
        (root, false),
    ] {
        let path = resolve_style_path(&mut dom, &inputs, node);
        assert_eq!(path.is_some(), there, "{node:?}");
    }
    assert_eq!(
        dom.world().query::<&ComputedStyle>().iter().count(),
        0,
        "a path writes no style"
    );
}
