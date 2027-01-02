use super::*;
use crate::test_helpers::{find_tag, parse_html_fragment};
use crate::tests::assert_subtree_eq;
use elidex_ecs::{Attributes, CommentData, DocTypeData, EcsDom, Entity, Namespace, TextContent};
use elidex_html_parser_strict::parse_fragment_strict;
use elidex_plugin::DomString;

// Use @ for an isolated high unit and ~ for a low unit.
fn markup(source: &str) -> DomString {
    DomString::from_units(
        source
            .encode_utf16()
            .map(|u| match u {
                64 => 0xd800,
                126 => 0xdc00,
                _ => u,
            })
            .collect(),
    )
}

fn data(dom: &EcsDom, e: Entity) -> Vec<u16> {
    dom.world()
        .get::<&TextContent>(e)
        .unwrap()
        .0
        .units()
        .collect()
}

fn fragment(s: &str) -> (EcsDom, Vec<Entity>) {
    let mut dom = EcsDom::new();
    let ctx = dom.create_element_ownerless_fixture("div", Attributes::default());
    let nodes =
        parse_fragment_progressive(&markup(s), ctx, &mut dom, ParseFragmentOptions::new(false));
    (dom, nodes)
}

#[test]
fn strict_reports_source_offsets_and_discards_prefix() {
    let mut dom = EcsDom::new();
    let ctx = dom.create_element_ownerless_fixture("div", Attributes::default());
    let opts = ParseFragmentOptions::new(false);
    let count = dom.world().len();
    for (s, error, offset) in [
        ("<b>ok</b>@", "surrogate", 9),
        ("<b>ok</b>😀\r\n@", "surrogate", 13),
        ("<b>ok</b>😀\r\n\u{80}", "control-character", 13),
    ] {
        let err = parse_fragment_strict(&markup(s), ctx, &mut dom, opts).unwrap_err();
        assert_eq!(
            err.errors,
            [format!("{error}-in-input-stream (input position {offset})")]
        );
        assert_eq!(dom.world().len(), count);
        assert!(dom.children(ctx).is_empty());
    }
    let roots = parse_fragment_progressive(&markup("<b>ok</b>@"), ctx, &mut dom, opts);
    assert_eq!(roots.len(), 2);
    assert!(dom.matches_element_name(roots[0], elidex_ecs::ElementNameQuery::Html("b")));
    assert_eq!(data(&dom, roots[1]), [0xd800]);
}

#[test]
fn document_decodes_completed_fields_independently() {
    let result = parse_progressive_dom(
        crate::ParseDocumentOptions::PAGE,
        &markup("<!DOCTYPE html PUBLIC 'a@' 'b~'><body>@<!--~-->"),
    );
    assert_eq!(result.tier, ParseTier::Recovered);
    assert!(result
        .errors
        .iter()
        .all(|e| !e.contains(['\u{80}', '\u{e000}', '\u{e400}'])));
    let dom = &result.dom;
    let dt = dom
        .world()
        .get::<&DocTypeData>(dom.children(result.document)[0])
        .unwrap();
    assert_eq!(dt.public_id, "a�");
    assert_eq!(dt.system_id, "b�");
    let body = find_tag(dom, result.document, "body").unwrap();
    let children = dom.children(body);
    assert_eq!(data(dom, children[0]), [0xd800]);
    assert_eq!(
        dom.world()
            .get::<&CommentData>(children[1])
            .unwrap()
            .0
            .units()
            .collect::<Vec<_>>(),
        [0xdc00]
    );
}

#[test]
fn reference_tables_cannot_synthesize_marker() {
    use html5ever::data::{C1_REPLACEMENTS, NAMED_ENTITIES};
    assert_eq!(C1_REPLACEMENTS[0], Some('€'));
    assert!(!C1_REPLACEMENTS.contains(&Some('\u{80}')));
    assert!(NAMED_ENTITIES.values().all(|&(a, b)| a != 128 && b != 128));
}

#[test]
fn escaped_and_scalar_text_survive_preprocessing() {
    for (source, expected) in [
        ("\u{feff}@", vec![0xfeff, 0xd800]),
        ("\u{feff}", vec![0xfeff]),
        ("a\u{feff}@", vec![97, 0xfeff, 0xd800]),
        ("\u{80}\u{e000}", vec![128, 0xe000]),
        (
            "\u{80}&#128;\u{e000}&#xE800;�@-~😀",
            vec![
                128, 0x20ac, 0xe000, 0xe800, 0xfffd, 0xd800, 45, 0xdc00, 0xd83d, 0xde00,
            ],
        ),
    ] {
        let (dom, roots) = fragment(source);
        assert_eq!(roots.len(), 1);
        assert_eq!(data(&dom, roots[0]), expected);
        let result = parse_progressive_dom(crate::ParseDocumentOptions::PAGE, &markup(source));
        let body = find_tag(&result.dom, result.document, "body").unwrap();
        let children = result.dom.children(body);
        assert_eq!(children.len(), 1);
        assert_eq!(data(&result.dom, children[0]), expected);
    }
}

#[test]
fn recovered_attribute_names_preserve_distinct_spellings() {
    let cases = [
        ("a@=~ a~=@", vec![("a@", "~"), ("a~", "@")]),
        ("a@=1 a�=2", vec![("a@", "1"), ("a�", "2")]),
        (
            "a�=1 a~=2 a@=3",
            vec![("a�", "1"), ("a~", "2"), ("a@", "3")],
        ),
        ("A@=1 a@=2 b=3", vec![("a@", "1"), ("b", "3")]),
        ("a=1 A=2 b=@", vec![("a", "1"), ("b", "@")]),
    ];
    for (fields, expected) in cases {
        let source = format!("<i {fields}></i>");
        let expected: Vec<_> = expected
            .into_iter()
            .map(|(k, v)| (markup(k), markup(v)))
            .collect();
        let check = |dom: &EcsDom, el| {
            let attrs = dom.world().get::<&Attributes>(el).unwrap();
            let actual: Vec<_> = attrs.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            assert_eq!(actual, expected, "{source}");
        };
        let (dom, roots) = fragment(&source);
        check(&dom, roots[0]);
        let result = parse_progressive_dom(crate::ParseDocumentOptions::PAGE, &markup(&source));
        assert_eq!(result.tier, ParseTier::Recovered);
        check(
            &result.dom,
            find_tag(&result.dom, result.document, "i").unwrap(),
        );
    }
}

#[test]
fn recovered_attribute_value_preserves_isolated_units() {
    let (dom, roots) = fragment("<i title='@\u{80}\u{e000}'>");
    assert_eq!(
        dom.get_attribute(roots[0], "title"),
        Some(markup("@\u{80}\u{e000}"))
    );
}

#[test]
fn recovered_attribute_creation_is_retains_exact_units() {
    use elidex_custom_elements::{CEState, CustomElementState};
    for value in ["x-�", "x-@", "x-~", ""] {
        let (dom, roots) = fragment(&format!("<button is='{value}'></button>"));
        let state = dom.world().get::<&CustomElementState>(roots[0]).unwrap();
        assert_eq!(state.state, CEState::Undefined);
        assert_eq!(state.is_value(), Some(&markup(value)));
    }
}

#[test]
fn tag_names_and_foreign_adjustments_keep_existing_behavior() {
    let (dom, roots) = fragment("<x-@></x-�><b>");
    assert_eq!(roots.len(), 1);
    assert!(dom.matches_element_name(roots[0], elidex_ecs::ElementNameQuery::Html("x-�")));
    assert!(dom.matches_element_name(
        dom.children(roots[0])[0],
        elidex_ecs::ElementNameQuery::Html("b")
    ));
    for source in [
        "<svg><a href='1' xlink:href='2'>@</a></svg>",
        "<svg><a xlink:href='2' href='1'>@</a></svg>",
    ] {
        let (dom, roots) = fragment(source);
        let result = parse_progressive_dom(crate::ParseDocumentOptions::PAGE, &markup(source));
        let a = find_tag(&result.dom, result.document, "a").unwrap();
        assert_eq!(result.dom.get_attribute(a, "href"), Some("1".into()));
        assert_eq!(result.dom.get_attribute(a, "xlink:href"), Some("2".into()));
        let link = dom.children(roots[0])[0];
        assert_eq!(dom.get_attribute(link, "href"), Some("1".into()));
        assert_eq!(dom.get_attribute(link, "xlink:href"), Some("2".into()));
        assert_eq!(data(&dom, dom.children(link)[0]), [0xd800]);
    }
    // #11-html-processing-instruction-states owns the backend node kind.
    let (dom, roots) = fragment("<?p @?>");
    assert!(dom
        .world()
        .get::<&CommentData>(roots[0])
        .unwrap()
        .0
        .units()
        .any(|u| u == 0xd800));
}

/// Every name that html5ever splits into a prefix and a local name is stored
/// as it was written, by both parsers.
#[test]
fn foreign_attributes_keep_their_qualified_names() {
    let markup = "<svg xmlns='a' xmlns:xlink='b' xlink:title='c' title='d' \
                  xml:lang='e' lang='f'></svg>";
    let strict = format!("<!DOCTYPE html><html><head></head><body>{markup}</body></html>");
    for (source, tier) in [
        (strict.as_str(), ParseTier::Clean),
        (markup, ParseTier::Recovered),
    ] {
        let result = crate::parse_progressive_str(crate::ParseDocumentOptions::PAGE, source);
        assert_eq!(result.tier, tier);
        let svg = find_tag(&result.dom, result.document, "svg").unwrap();
        for (name, value) in [
            ("xmlns", "a"),
            ("xmlns:xlink", "b"),
            ("xlink:title", "c"),
            ("title", "d"),
            ("xml:lang", "e"),
            ("lang", "f"),
        ] {
            assert_eq!(
                result.dom.get_attribute(svg, name),
                Some(value.into()),
                "{name}"
            );
        }
    }
}

#[test]
fn form_pointer_depends_on_current_ancestors() {
    for inside in [false, true] {
        let mut dom = EcsDom::new();
        let ctx = dom.create_element_ownerless_fixture("div", Attributes::default());
        if inside {
            let form = dom.create_element_ownerless_fixture("form", Attributes::default());
            assert!(dom.append_child(form, ctx));
        }
        let nodes = parse_fragment_progressive(
            &markup("@<form><b></b></form>"),
            ctx,
            &mut dom,
            ParseFragmentOptions::new(false),
        );
        assert_eq!(nodes.len(), 2);
        assert_eq!(data(&dom, nodes[0]), [0xd800]);
        if inside {
            assert!(dom.matches_element_name(nodes[1], elidex_ecs::ElementNameQuery::Html("b")));
        } else {
            assert!(dom.matches_element_name(nodes[1], elidex_ecs::ElementNameQuery::Html("form")));
            assert!(dom.matches_element_name(
                dom.children(nodes[1])[0],
                elidex_ecs::ElementNameQuery::Html("b")
            ));
        }
    }
}

#[test]
fn recovery_reads_current_fragment_context_encoding() {
    let mut dom = EcsDom::new();
    let context = dom.create_element_ownerless_fixture("annotation-xml", Attributes::default());
    dom.world_mut()
        .insert_one(context, Namespace::MathMl)
        .unwrap();
    dom.set_attribute(context, &markup("encoding@"), "text/html");
    for (encoding, expected) in [
        (None, Namespace::MathMl),
        (Some("text/html"), Namespace::Html),
        (None, Namespace::MathMl),
        (Some("APPLICATION/XHTML+XML"), Namespace::Html),
    ] {
        if let Some(value) = encoding {
            dom.set_attribute(context, "encoding", value);
        } else {
            dom.remove_attribute(context, "encoding");
        }
        let nodes = parse_html_fragment(
            "<x></x>",
            context,
            &mut dom,
            ParseFragmentOptions::new(false),
        );
        assert_eq!(nodes.len(), 1);
        assert_eq!(dom.namespace_of(nodes[0]), expected);
    }
}

#[test]
fn annotation_context_tracks_current_encoding() {
    for encoding in ["text/html", "ApPlIcAtIoN/XhTmL+XmL"] {
        for initial in [true, false] {
            let mut dom = EcsDom::new();
            let doc = dom.create_document_root();
            let ctx = dom.create_element_ns(
                "annotation-xml",
                Namespace::MathMl,
                Attributes::default(),
                dom.node_document_for_new_nodes(doc),
            );
            for enabled in [initial, !initial] {
                if enabled {
                    let _ = dom.set_attribute(ctx, "encoding", encoding);
                } else {
                    let _ = dom.remove_attribute(ctx, "encoding");
                }
                for (source, unit) in [("<x>a</x>", 97), ("<x>@</x>", 0xd800)] {
                    let input = markup(source);
                    let opts = ParseFragmentOptions::new(false);
                    let nodes = if unit == 97 {
                        parse_fragment_strict(&input, ctx, &mut dom, opts).unwrap()
                    } else {
                        parse_fragment_progressive(&input, ctx, &mut dom, opts)
                    };
                    assert_eq!(
                        dom.namespace_of(nodes[0]),
                        if enabled {
                            Namespace::Html
                        } else {
                            Namespace::MathMl
                        }
                    );
                    assert_eq!(data(&dom, dom.children(nodes[0])[0]), [unit]);
                }
            }
        }
    }
}

const ATTRIBUTE_FEED: &str = "<i a@=~ title='@\u{80}\u{e000}&#128;~😀'></i>";

fn assert_feed_attributes(dom: &EcsDom, i: Entity) {
    assert!(dom.matches_element_name(i, elidex_ecs::ElementNameQuery::Html("i")));
    let attrs = dom.world().get::<&Attributes>(i).unwrap();
    let mut pairs = attrs.iter();
    let (name, value) = pairs.next().unwrap();
    assert!(name.units().eq([0x61, 0xd800]));
    assert!(value.units().eq([0xdc00]));
    let (name, value) = pairs.next().unwrap();
    assert!(name.units().eq("title".encode_utf16()));
    assert!(value
        .units()
        .eq([0xd800, 0x80, 0xe000, 0x20ac, 0xdc00, 0xd83d, 0xde00]));
    assert!(pairs.next().is_none());
}

#[test]
fn completed_tree_is_independent_of_backend_feed_boundaries() {
    for fixture in [
        "a\u{feff}@",
        "a\u{feff}@😀~",
        "<script><!--a-@--></script><!--~-->",
        "<table> @<tr><td>~</td></tr></table>",
        "<p><b>a</p>@-~<i title='@\u{80}'>b</i>",
        "<svg><title>@</title><text>~</text></svg>",
        ATTRIBUTE_FEED,
        "<frameset>@<frame></frameset>",
        "\u{80}&#128;\u{e000}&#xE800;�@-~😀",
    ] {
        let input = markup(fixture);
        let (mode, encoded) = Transport::prepare((&input).into());
        for is_fragment in [true, false] {
            let parser = if is_fragment {
                let sink = markup5ever_rcdom::RcDom::default();
                let name = html5ever::QualName::new(None, html5ever::ns!(html), "div".into());
                let context = html5ever::tree_builder::create_element(&sink, name, Vec::new());
                Recovery::fragment(sink, decoded_options(true), context, true, None)
            } else {
                Recovery::document(decoded_options(true))
            };
            for c in encoded.chars() {
                parser.feed(c.to_string().into());
            }
            let rc = parser.finish();
            if is_fragment {
                let mut dom = EcsDom::new();
                let root = dom.create_element_ownerless_fixture("html", Attributes::default());
                convert::convert_fragment_top_level(
                    &rc.rc_dom.document.children.borrow()[0],
                    root,
                    &mut dom,
                    ParseFragmentOptions::new(false),
                    mode,
                    &mut Converted::default(),
                );
                let (whole, roots) = fragment(fixture);
                let children = dom.children(root);
                assert_eq!(children.len(), roots.len(), "{fixture}");
                if fixture == ATTRIBUTE_FEED {
                    assert_feed_attributes(&whole, roots[0]);
                    assert_feed_attributes(&dom, children[0]);
                }
                for (one, chunked) in roots.into_iter().zip(children) {
                    assert_subtree_eq(&whole, one, &dom, chunked, fixture);
                }
            } else {
                let result = convert_document(crate::ParseDocumentOptions::PAGE, rc, mode);
                let whole = parse_progressive_dom(crate::ParseDocumentOptions::PAGE, &input);
                if fixture == ATTRIBUTE_FEED {
                    for parsed in [&whole, &result] {
                        let i = find_tag(&parsed.dom, parsed.document, "i").unwrap();
                        assert_feed_attributes(&parsed.dom, i);
                    }
                }
                assert_subtree_eq(
                    &whole.dom,
                    whole.document,
                    &result.dom,
                    result.document,
                    fixture,
                );
            }
        }
    }
}

#[test]
fn scalar_network_and_frameset_controls() {
    let source = "<!DOCTYPE html><html><head><title>x</title></head><body>😀</body></html>";
    let result = parse_progressive(
        crate::ParseDocumentOptions::PAGE,
        source.as_bytes(),
        Some("UTF-8"),
    );
    assert_eq!(result.tier, ParseTier::Clean);
    let body = find_tag(&result.dom, result.document, "body").unwrap();
    assert_eq!(
        data(&result.dom, result.dom.children(body)[0]),
        [0xd83d, 0xde00]
    );

    let result = parse_progressive_dom(
        crate::ParseDocumentOptions::PAGE,
        &markup("<frameset>@<frame></frameset>"),
    );
    let frameset = find_tag(&result.dom, result.document, "frameset").unwrap();
    let children = result.dom.children(frameset);
    assert_eq!(children.len(), 1);
    assert!(result
        .dom
        .matches_element_name(children[0], elidex_ecs::ElementNameQuery::Html("frame")));
}

#[test]
fn replay_preserves_text_at_tree_builder_destinations() {
    let (dom, nodes) = fragment("<table> @<tr><td>~</td></tr></table>");
    assert_eq!(nodes.len(), 2);
    assert_eq!(data(&dom, nodes[0]), [32, 0xd800]);
    assert!(dom.matches_element_name(nodes[1], elidex_ecs::ElementNameQuery::Html("table")));
    let cell = find_tag(&dom, nodes[1], "td").unwrap();
    assert_eq!(data(&dom, dom.children(cell)[0]), [0xdc00]);

    let (dom, nodes) = fragment("<p><b>a</p>@-~");
    assert_eq!(nodes.len(), 2);
    assert!(dom.matches_element_name(nodes[1], elidex_ecs::ElementNameQuery::Html("b")));
    assert_eq!(data(&dom, dom.children(nodes[1])[0]), [0xd800, 45, 0xdc00]);

    let (dom, nodes) = fragment("<script><!--a-@--></script><!--~-->");
    assert_eq!(nodes.len(), 2);
    assert_eq!(
        data(&dom, dom.children(nodes[0])[0]),
        markup("<!--a-@-->").units().collect::<Vec<_>>()
    );
    assert!(dom
        .world()
        .get::<&CommentData>(nodes[1])
        .unwrap()
        .0
        .units()
        .eq([0xdc00]));
}

#[test]
fn earlier_syntax_errors_win_over_later_input_errors() {
    let mut dom = EcsDom::new();
    let ctx = dom.create_element_ownerless_fixture("div", Attributes::default());
    let err = parse_fragment_strict(
        &markup("<i a=>@"),
        ctx,
        &mut dom,
        ParseFragmentOptions::new(false),
    )
    .unwrap_err();
    assert!(err.errors[0].starts_with("missing-attribute-value"));
}

#[test]
fn scalar_recovery_escapes_markers_when_only_context_has_unpaired_units() {
    let mut dom = EcsDom::new();
    let ctx = dom.create_element_ownerless_fixture("div", Attributes::default());
    let value = markup("@\u{80}\u{e000}");
    dom.set_attribute(ctx, "data-x", value.clone());
    let text = "\u{80}\u{e000}\u{80}\u{e800}";
    let source = format!("</bogus>{text}");
    let opts = ParseFragmentOptions::new(false);
    assert!(parse_fragment_strict(&source, ctx, &mut dom, opts).is_err());
    let nodes = parse_fragment_progressive(&source, ctx, &mut dom, opts);
    assert_eq!(nodes.len(), 1);
    assert_eq!(
        data(&dom, nodes[0]),
        text.encode_utf16().collect::<Vec<_>>()
    );
    assert_eq!(dom.get_attribute(ctx, "data-x"), Some(value));
}

#[test]
fn scalar_recovery_escapes_markers_when_only_context_key_has_unpaired_units() {
    let mut dom = EcsDom::new();
    let ctx = dom.create_element_ownerless_fixture("div", Attributes::default());
    let key = markup("data-@");
    dom.set_attribute(ctx, &key, "scalar");
    let text = "\u{80}\u{e000}\u{80}\u{e800}";
    let source = format!("</bogus>{text}");
    let opts = ParseFragmentOptions::new(false);
    assert!(parse_fragment_strict(&source, ctx, &mut dom, opts).is_err());
    let nodes = parse_fragment_progressive(&source, ctx, &mut dom, opts);
    assert_eq!(nodes.len(), 1);
    assert_eq!(
        data(&dom, nodes[0]),
        text.encode_utf16().collect::<Vec<_>>()
    );
    assert_eq!(dom.get_attribute(ctx, &key), Some("scalar".into()));
}

#[test]
fn recovered_attribute_registry_matches_only_scalar_is() {
    use elidex_custom_elements::{
        prepare_upgrade, CustomElementDefinition, CustomElementRegistry, CustomElementState,
        UpgradeResolution,
    };
    let (dom, buttons) = fragment(
        "<button is=x-@></button><button is=x-�></button><button></button><button is=''></button>",
    );
    assert_eq!(buttons.len(), 4);
    assert!(dom.world().get::<&CustomElementState>(buttons[2]).is_err());
    let mut registry = CustomElementRegistry::new();
    registry
        .define(CustomElementDefinition::new(
            "x-�".into(),
            1,
            vec![],
            Some("button".into()),
        ))
        .unwrap();
    for (i, button) in buttons.into_iter().enumerate() {
        assert_eq!(
            matches!(
                prepare_upgrade(&dom, &registry, button),
                UpgradeResolution::Proceed { .. }
            ),
            i == 1
        );
    }
}

#[test]
fn recovered_attribute_value_states_and_references() {
    let value = "@~"; // adjacent units form a valid pair
    for quote in ["", "'", "\""] {
        let source = format!("<i title={quote}@-~�&#xD800;&#xDC00;\u{80}&#128;\u{e000}&#xE000;\u{e800}&#xE800;😀{value}{quote}></i>");
        let check = |dom: &EcsDom, node| {
            let attr = dom.get_attribute(node, "title").unwrap();
            assert!(attr.units().eq([
                0xd800, 45, 0xdc00, 0xfffd, 0xfffd, 0xfffd, 128, 0x20ac, 0xe000, 0xe000, 0xe800,
                0xe800, 0xd83d, 0xde00, 0xd800, 0xdc00
            ]));
        };
        let (dom, nodes) = fragment(&source);
        check(&dom, nodes[0]);
        let parsed = parse_progressive_dom(crate::ParseDocumentOptions::PAGE, &markup(&source));
        check(
            &parsed.dom,
            find_tag(&parsed.dom, parsed.document, "i").unwrap(),
        );
    }
}

#[test]
fn recovered_attribute_derived_data_and_nested_destinations() {
    let (dom, roots) = fragment("<iframe loading=lazy srcdoc='@'></iframe><template><i title=~></i></template><p><b title=@>a</p>b");
    let frame = dom
        .world()
        .get::<&elidex_ecs::IframeData>(roots[0])
        .unwrap();
    assert_eq!(frame.srcdoc, Some(markup("@")));
    assert_eq!(frame.loading, elidex_ecs::LoadingAttribute::Lazy);
    let contents = dom.template_contents_fragment(roots[1]).unwrap();
    assert_eq!(
        dom.get_attribute(dom.children(contents)[0], "title"),
        Some(markup("~"))
    );
    assert!(dom.matches_element_name(roots[3], elidex_ecs::ElementNameQuery::Html("b")));
    assert_eq!(dom.get_attribute(roots[3], "title"), Some(markup("@")));
    for mode in ["open", "open@"] {
        let mut dom = EcsDom::new();
        let ctx = dom.create_element_ownerless_fixture("body", Attributes::default());
        let _ = dom.create_document_root();
        let source =
            format!("<div><template shadowrootmode='{mode}'><i title=@></i></template></div>");
        let roots = parse_fragment_progressive(
            &markup(&source),
            ctx,
            &mut dom,
            ParseFragmentOptions {
                allow_declarative_shadow: true,
                scripting_disabled: false,
                whole_document: false,
            },
        );
        let shadow = dom.get_shadow_root(roots[0]);
        assert_eq!(shadow.is_some(), mode == "open");
        let contents = shadow.unwrap_or_else(|| {
            dom.template_contents_fragment(dom.children(roots[0])[0])
                .unwrap()
        });
        assert_eq!(
            dom.get_attribute(dom.children(contents)[0], "title"),
            Some(markup("@"))
        );
    }
}

#[test]
fn recovered_attribute_replay_after_strict_prefix() {
    let mut dom = EcsDom::new();
    let ctx = dom.create_element_ownerless_fixture("div", Attributes::default());
    let opts = ParseFragmentOptions::new(false);
    let prefix = "<i title='😀'></i>";
    let strict = parse_fragment_strict(prefix, ctx, &mut dom, opts).unwrap();
    assert_eq!(dom.get_attribute(strict[0], "title"), Some("😀".into()));
    for value in ["@", "\u{80}\u{e000}"] {
        let count = dom.world().len();
        let source = markup(&format!("{prefix}<b title='{value}'></b>"));
        assert!(parse_fragment_strict(&source, ctx, &mut dom, opts).is_err());
        assert_eq!(dom.world().len(), count);
        let nodes = parse_fragment_progressive(&source, ctx, &mut dom, opts);
        assert_eq!(nodes.len(), 2);
        assert_eq!(dom.get_attribute(nodes[0], "title"), Some("😀".into()));
        assert_eq!(dom.get_attribute(nodes[1], "title"), Some(markup(value)));
    }
}
