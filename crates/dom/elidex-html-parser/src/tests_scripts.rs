//! What both parsers record about script elements: the marks of WHATWG HTML
//! §13.2.6.4.4 (a start tag "script") and the order of their end tags.

use elidex_ecs::{Attributes, EcsDom, Entity, ScriptState};
use elidex_html_parser_strict::parse_fragment_strict;

use crate::test_helpers::parse_html_fragment;
use crate::{
    parse_fragment_progressive, parse_html, parse_strict, ParseFragmentOptions, ParseResult,
};

fn texts(dom: &EcsDom, scripts: &[Entity]) -> Vec<elidex_plugin::DomString> {
    scripts.iter().map(|&s| dom.child_text_content(s)).collect()
}

fn state(dom: &EcsDom, script: Entity) -> ScriptState {
    (*dom.world().get::<&ScriptState>(script).expect("marked")).clone()
}

/// `body` in a conforming document, parsed by both backends.
fn both(body: &str) -> [ParseResult; 2] {
    let html = format!("<!DOCTYPE html><html><head></head><body>{body}</body></html>");
    [
        parse_strict(crate::ParseDocumentOptions::PAGE, &html).expect("conforming"),
        parse_html(crate::ParseDocumentOptions::PAGE, &html),
    ]
}

#[test]
fn document_scripts_belong_to_the_document() {
    for parsed in both("<script>a</script><template><script>b</script></template>") {
        assert_eq!(texts(&parsed.dom, &parsed.scripts), ["a", "b"]);
        for &script in &parsed.scripts {
            assert_eq!(
                state(&parsed.dom, script),
                ScriptState::parsed_in(parsed.document)
            );
        }
    }
}

#[test]
fn order_is_the_markup_order_around_a_declarative_shadow_root() {
    let shadow = "<template shadowrootmode=open><script>s</script></template>";
    for (body, expected) in [
        (
            format!("<div><script>a</script>{shadow}<script>c</script></div>"),
            ["a", "s", "c"],
        ),
        (
            format!("<div>{shadow}<script>a</script><script>c</script></div>"),
            ["s", "a", "c"],
        ),
    ] {
        for parsed in both(&body) {
            assert_eq!(texts(&parsed.dom, &parsed.scripts), expected);
        }
    }
}

#[test]
fn foster_parenting_does_not_change_the_order() {
    // The div is moved to before the table.
    let parsed = parse_html(
        crate::ParseDocumentOptions::PAGE,
        "<table><tr><td><script>a</script></td></tr><div><script>b</script></div></table>",
    );
    assert_eq!(texts(&parsed.dom, &parsed.scripts), ["a", "b"]);
}

#[test]
fn script_cut_off_by_the_end_of_the_input_is_started() {
    let parsed = parse_html(
        crate::ParseDocumentOptions::PAGE,
        "<script>a</script><script>b",
    );
    assert_eq!(texts(&parsed.dom, &parsed.scripts), ["a"]);
    let cut_off = crate::test_helpers::find_tag(&parsed.dom, parsed.document, "head")
        .and_then(|head| parsed.dom.children(head).last().copied())
        .expect("second script");
    assert_eq!(parsed.dom.child_text_content(cut_off), "b");
    let expected = ScriptState {
        already_started: true,
        ..ScriptState::parsed_in(parsed.document)
    };
    assert_eq!(state(&parsed.dom, cut_off), expected);
}

#[test]
fn svg_script_is_marked_and_a_mathml_one_is_not() {
    for parsed in both("<svg><script>a</script></svg><math><script>b</script></math>") {
        assert_eq!(texts(&parsed.dom, &parsed.scripts), ["a"]);
    }
}

fn context() -> (EcsDom, Entity, Entity) {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let div = dom.create_element_with_owner(
        "div",
        Attributes::default(),
        dom.node_document_for_new_nodes(document),
    );
    assert!(dom.append_child(document, div));
    (dom, document, div)
}

/// Parse one script as a fragment, with the strict or the tolerant backend.
fn parse_script(strict: bool, div: Entity, dom: &mut EcsDom, opts: ParseFragmentOptions) -> Entity {
    let html = "<script>a</script>";
    let nodes = if strict {
        parse_fragment_strict(html, div, dom, opts).expect("conforming")
    } else {
        parse_html_fragment(html, div, dom, opts)
    };
    nodes[0]
}

#[test]
fn fragment_scripts_are_started() {
    for strict in [true, false] {
        let (mut dom, _, div) = context();
        let script = parse_script(strict, div, &mut dom, ParseFragmentOptions::new(false));
        assert_eq!(state(&dom, script), ScriptState::parsed_in_fragment());
    }
}

#[test]
fn whole_document_fragment_marks_like_a_document() {
    let opts = ParseFragmentOptions {
        whole_document: true,
        ..ParseFragmentOptions::new(false)
    };
    for strict in [true, false] {
        let (mut dom, document, div) = context();
        let script = parse_script(strict, div, &mut dom, opts);
        assert_eq!(state(&dom, script), ScriptState::parsed_in(document));
    }
    let (mut dom, _, div) = context();
    let nodes = parse_fragment_progressive("<script>a", div, &mut dom, opts);
    assert!(state(&dom, nodes[0]).already_started);
}

#[test]
fn svg_scripts_are_listed_at_their_own_end() {
    // Nested: the inner one ends first. Self-closing: at its start tag.
    for parsed in both("<svg><script>a<script>b</script></script><script/></svg><script>c</script>")
    {
        assert_eq!(texts(&parsed.dom, &parsed.scripts), ["b", "a", "", "c"]);
    }
}

#[test]
fn svg_script_that_something_else_closes_is_not_listed() {
    for html in [
        "<svg><script>a",
        "<svg><script>a</svg>",
        "<svg><script>a<g></script></svg>",
        "<svg><script>a<p>x</p>",
    ] {
        let parsed = parse_html(crate::ParseDocumentOptions::PAGE, html);
        assert!(parsed.scripts.is_empty(), "{html}");
        let script = crate::test_helpers::find_tag(&parsed.dom, parsed.document, "script");
        let state = state(&parsed.dom, script.expect("in the tree"));
        // It keeps its parser document, so inserting it again does not
        // prepare it either.
        assert_eq!(state, ScriptState::parsed_in(parsed.document), "{html}");
    }
}

#[test]
fn formatting_elements_do_not_hide_the_end_of_an_svg_script() {
    let parsed = parse_html(
        crate::ParseDocumentOptions::PAGE,
        "<form><b><i><svg><script>a</script></svg></b><script>b</script>",
    );
    assert_eq!(texts(&parsed.dom, &parsed.scripts), ["a", "b"]);
}

#[test]
fn self_closing_script_at_an_integration_point_is_an_html_script() {
    let parsed = parse_html(
        crate::ParseDocumentOptions::PAGE,
        "<svg><title><script/>a</script></title></svg>",
    );
    assert_eq!(texts(&parsed.dom, &parsed.scripts), ["a"]);
}

#[test]
fn nested_tables_keep_the_order() {
    let parsed = parse_html(
        crate::ParseDocumentOptions::PAGE,
        "<table><script>a</script><tr><td><table><div><script>b</script></div></table>\
         <script>c</script></td></tr></table><script>d</script>",
    );
    assert_eq!(texts(&parsed.dom, &parsed.scripts), ["a", "b", "c", "d"]);
}

#[test]
fn both_backends_attach_declarative_shadow_roots_in_documents() {
    for parsed in both(
        "<div><template shadowrootmode=open><script>a</script></template>\
         <template shadowrootmode=open><script>b</script></template></div>",
    ) {
        let dom = &parsed.dom;
        let div = crate::test_helpers::find_tag(dom, parsed.document, "div").expect("div");
        let root = dom.get_shadow_root(div).expect("attached");
        assert!(
            dom.world()
                .get::<&elidex_ecs::ShadowRoot>(root)
                .unwrap()
                .declarative
        );
        assert_eq!(dom.children(root), parsed.scripts[..1]);
        // A host takes one; the second stays a template.
        let [template] = dom.children(div)[..] else {
            panic!("one light child")
        };
        let contents = dom.template_contents_fragment(template).expect("contents");
        assert_eq!(dom.children(contents), parsed.scripts[1..]);
    }
}

/// The strict parse records a script, then gives up at the stray end tag. Its
/// tree is gone, and the second parse lists every script once.
#[test]
fn fallback_after_a_recorded_script_lists_each_script_once() {
    let body = "<script>a</script></b><script>b</script>";
    let html = format!("<!DOCTYPE html><html><head></head><body>{body}</body></html>");
    assert!(parse_strict(crate::ParseDocumentOptions::PAGE, &html).is_err());
    let parsed = crate::parse_progressive_str(crate::ParseDocumentOptions::PAGE, &html);
    assert_eq!(parsed.tier, crate::ParseTier::Recovered);
    assert_eq!(texts(&parsed.dom, &parsed.scripts), ["a", "b"]);
    // None is left over from the first parse.
    assert_eq!(parsed.dom.query_by_tag("script").len(), 2);

    let (mut dom, _, div) = context();
    assert!(parse_fragment_strict(body, div, &mut dom, ParseFragmentOptions::new(false)).is_err());
    let nodes = parse_fragment_progressive(body, div, &mut dom, ParseFragmentOptions::new(false));
    assert_eq!(nodes.len(), 2);
    assert_eq!(dom.query_by_tag("script").len(), 2);
    for node in nodes {
        assert_eq!(state(&dom, node), ScriptState::parsed_in_fragment());
    }
}

#[test]
fn both_backends_keep_declarative_shadow_template_under_svg_host() {
    use crate::test_helpers::find_tag;
    for parsed in
        both("<svg><my-el><template shadowrootmode=open><circle/></template></my-el></svg>")
    {
        let dom = &parsed.dom;
        let host = find_tag(dom, parsed.document, "my-el").expect("host");
        assert_eq!(dom.namespace_of(host), elidex_ecs::Namespace::Svg);
        assert!(dom.get_shadow_root(host).is_none());
        let template = find_tag(dom, host, "template").expect("template");
        assert_eq!(dom.children(host), [template]);
        let circle = find_tag(dom, template, "circle").expect("circle");
        assert_eq!(dom.children(template), [circle]);
        assert_eq!(dom.namespace_of(circle), elidex_ecs::Namespace::Svg);
    }
}

#[test]
fn both_backends_read_declarative_shadow_attributes() {
    use elidex_ecs::{ShadowRoot, ShadowRootMode, SlotAssignmentMode};
    for parsed in both("<div><template shadowrootmode=ClOsEd shadowrootslotassignment=MaNuAl \
        shadowrootdelegatesfocus shadowrootclonable shadowrootserializable \
        shadowrootcustomelementregistry='false'></template></div>\
        <section><template shadowrootmode=open shadowrootslotassignment=invalid></template></section>") {
        let dom=&parsed.dom;
        let root = |tag| {
            let host=crate::test_helpers::find_tag(dom,parsed.document,tag).unwrap();
            dom.get_shadow_root(host).unwrap()
        };
        let closed=dom.world().get::<&ShadowRoot>(root("div")).unwrap();
        assert_eq!(closed.mode,ShadowRootMode::Closed);
        assert_eq!(closed.slot_assignment,SlotAssignmentMode::Manual);
        assert!(closed.delegates_focus && closed.clonable && closed.serializable && closed.null_registry);
        let open=dom.world().get::<&ShadowRoot>(root("section")).unwrap();
        assert_eq!(open.mode,ShadowRootMode::Open);
        assert_eq!(open.slot_assignment,SlotAssignmentMode::Named);
        assert!(!open.delegates_focus && !open.clonable && !open.serializable && !open.null_registry);
    }
}

#[test]
fn document_shadow_permission_is_independent_of_scripting_in_both_backends() {
    use crate::test_helpers::find_tag;
    let html = "<!DOCTYPE html><html><head></head><body><noscript><b>x</b></noscript>\
        <div><template shadowrootmode=open><span>y</span></template></div></body></html>";
    for scripting_enabled in [false, true] {
        for allow_declarative_shadow in [false, true] {
            let options = crate::ParseDocumentOptions {
                scripting_enabled,
                allow_declarative_shadow,
            };
            for parsed in [
                parse_strict(options, html).unwrap(),
                parse_html(options, html),
            ] {
                let dom = &parsed.dom;
                let noscript = find_tag(dom, parsed.document, "noscript").unwrap();
                assert_eq!(find_tag(dom, noscript, "b").is_some(), !scripting_enabled);
                let host = find_tag(dom, parsed.document, "div").unwrap();
                let root = if allow_declarative_shadow {
                    assert!(dom.children(host).is_empty());
                    dom.get_shadow_root(host).unwrap()
                } else {
                    assert!(dom.get_shadow_root(host).is_none());
                    let template = find_tag(dom, host, "template").unwrap();
                    dom.template_contents_fragment(template).unwrap()
                };
                assert!(find_tag(dom, root, "span").is_some());
            }
        }
    }
}
