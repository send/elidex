use std::sync::Arc;

use elidex_ecs::{Attributes, DocumentEncoding, EcsDom, Entity, ScriptState, UrlEnvironment};
use elidex_plugin::{parse_sandboxing_directive, SandboxingFlagSet};

use crate::{
    prepare, ActiveDocument, PreparedScript, ScriptEncoding, ScriptOptions, ScriptSchedule,
    ScriptSource,
};

const UNSANDBOXED: SandboxingFlagSet = SandboxingFlagSet::unsandboxed();

fn environment(encoding: &str) -> Arc<UrlEnvironment> {
    let base = url::Url::parse("https://example.test/").unwrap();
    let encoding = DocumentEncoding::from_label(encoding).unwrap();
    Arc::new(UrlEnvironment::new(base, encoding))
}

#[allow(clippy::unnecessary_wraps)]
fn active(document: Entity) -> Option<ActiveDocument> {
    Some(ActiveDocument {
        document,
        environment: environment("utf-8"),
    })
}

/// The options of a script element without attributes, prepared in [`environment`].
fn options() -> ScriptOptions {
    ScriptOptions {
        encoding: ScriptEncoding::prepare(DocumentEncoding::default(), None),
        environment: environment("utf-8"),
        crossorigin: crate::CrossOrigin::Missing,
        nonce: "".into(),
        integrity: "".into(),
        referrer_policy: "".into(),
        fetch_priority: "".into(),
        parser_inserted: false,
    }
}

/// A script element with `attributes` and `text`, as a child of a Document.
fn script(attributes: &[(&str, &str)], text: &str) -> (EcsDom, Entity, Entity) {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let script = detached(&mut dom, document, attributes, text);
    assert!(dom.append_child(document, script));
    (dom, document, script)
}

fn detached(dom: &mut EcsDom, document: Entity, attributes: &[(&str, &str)], text: &str) -> Entity {
    let mut attrs = Attributes::default();
    for &(name, value) in attributes {
        attrs.set(name, value);
    }
    let owner = dom.node_document_for_new_nodes(document);
    let script = dom.create_element_with_owner("script", attrs, owner);
    if !text.is_empty() {
        let text = dom.create_text_with_owner(text, owner);
        assert!(dom.append_child(script, text));
    }
    script
}

/// Prepare a script that the parser of its document created.
fn prepare_parsed(
    attributes: &[(&str, &str)],
    text: &str,
) -> (Option<PreparedScript>, ScriptState) {
    let (mut dom, document, script) = script(attributes, text);
    set(&mut dom, script, ScriptState::parsed_in(document));
    let prepared = prepare(&mut dom, script, active(document), UNSANDBOXED);
    (prepared, state(&dom, script))
}

fn set(dom: &mut EcsDom, script: Entity, state: ScriptState) {
    dom.world_mut().insert_one(script, state).unwrap();
}

fn state(dom: &EcsDom, script: Entity) -> ScriptState {
    dom.world()
        .get::<&ScriptState>(script)
        .map_or_else(|_| ScriptState::default(), |state| (*state).clone())
}

fn runs(attributes: &[(&str, &str)]) -> bool {
    prepare_parsed(attributes, "x").0.is_some()
}

#[test]
fn inline_script_runs_at_once_and_only_once() {
    let (mut dom, document, script) = script(&[], "x = 1");
    assert_eq!(
        prepare(&mut dom, script, active(document), UNSANDBOXED),
        Some(PreparedScript {
            source: ScriptSource::Inline("x = 1".into()),
            schedule: ScriptSchedule::Immediately,
        })
    );
    assert_eq!(state(&dom, script).preparation_document, Some(document));
    assert!(state(&dom, script).already_started);
    assert_eq!(
        prepare(&mut dom, script, active(document), UNSANDBOXED),
        None
    );
}

#[test]
fn type_and_language_decide_whether_it_is_javascript() {
    for attributes in [
        &[("type", "")][..],
        &[("type", " text/javascript\n")],
        &[("type", "TEXT/JavaScript")],
        &[("type", "application/x-javascript")],
        &[("type", "text/javascript1.5")],
        &[("language", "")],
        &[("language", "JavaScript")],
        &[("type", "text/javascript"), ("language", "vbscript")],
    ] {
        assert!(runs(attributes), "{attributes:?}");
    }
    for attributes in [
        &[("type", " ")][..],
        &[("type", "text/template")],
        &[("type", "application/json")],
        &[("type", "text/javascript;charset=utf-8")],
        &[("language", "vbscript")],
        &[("language", " javascript")],
        &[("type", "text/template"), ("language", "javascript")],
    ] {
        let (prepared, state) = prepare_parsed(attributes, "x");
        assert_eq!(prepared, None, "{attributes:?}");
        assert!(!state.already_started, "{attributes:?}");
    }
}

#[test]
fn module_and_data_block_types_count_as_started() {
    for kind in ["module", "ImportMap", "speculationrules"] {
        let (prepared, state) = prepare_parsed(&[("type", kind)], "x");
        assert_eq!(prepared, None, "{kind}");
        assert!(state.already_started, "{kind}");
    }
}

#[test]
fn script_that_does_not_start_is_no_longer_parser_inserted() {
    // Steps 3 to 6: a script may fill it in later, and it then runs async.
    for (attributes, text) in [(&[][..], ""), (&[("type", "text/template")], "x")] {
        let (prepared, state) = prepare_parsed(attributes, text);
        assert_eq!(prepared, None);
        assert_eq!(state, ScriptState::default());
    }
    // With an async attribute, force async stays as the parser set it.
    let (_, state) = prepare_parsed(&[("async", "")], "");
    assert!(!state.force_async);
}

#[test]
fn disconnected_script_waits_for_its_insertion() {
    let mut dom = EcsDom::new();
    let document = dom.create_document_root();
    let script = detached(&mut dom, document, &[], "x");
    set(&mut dom, script, ScriptState::parsed_in(document));
    assert_eq!(
        prepare(&mut dom, script, active(document), UNSANDBOXED),
        None
    );
    assert_eq!(state(&dom, script), ScriptState::default());
    assert!(dom.append_child(document, script));
    assert!(prepare(&mut dom, script, active(document), UNSANDBOXED).is_some());
}

#[test]
fn script_moved_away_from_its_document_is_spent() {
    // Step 19: the parser of `document` made it, and it now is in `other`.
    let (mut dom, document, script) = script(&[], "x");
    set(&mut dom, script, ScriptState::parsed_in(document));
    let other = dom.create_document_node();
    assert!(dom.append_child(other, script));
    assert_eq!(prepare(&mut dom, script, active(other), UNSANDBOXED), None);
    assert!(state(&dom, script).already_started);
}

#[test]
fn disabled_scripting_spends_the_script() {
    let (mut dom, document, script) = script(&[], "x");
    let flags = parse_sandboxing_directive("allow-same-origin");
    assert_eq!(prepare(&mut dom, script, active(document), flags), None);
    assert!(state(&dom, script).already_started);

    // A document without a browsing context.
    let other = dom.create_document_node();
    let inert = detached(&mut dom, other, &[], "x");
    assert!(dom.append_child(other, inert));
    assert_eq!(
        prepare(&mut dom, inert, active(document), UNSANDBOXED),
        None
    );
    let inert = detached(&mut dom, other, &[], "x");
    assert!(dom.append_child(other, inert));
    assert_eq!(prepare(&mut dom, inert, None, UNSANDBOXED), None);
    assert!(state(&dom, inert).already_started);
}

#[test]
fn for_and_event_allow_only_window_onload() {
    assert!(runs(&[("for", " Window "), ("event", "onload")]));
    assert!(runs(&[("for", "window"), ("event", " onLoad() ")]));
    assert!(runs(&[("for", "x")]));
    assert!(runs(&[("event", "onclick")]));
    assert!(!runs(&[("for", "x"), ("event", "onload")]));
    assert!(!runs(&[("for", "window"), ("event", "onclick")]));
}

#[test]
fn attributes_choose_when_an_external_script_runs() {
    let parsed = |attributes: &[(&str, &str)]| {
        let mut all = vec![("src", "a.js")];
        all.extend_from_slice(attributes);
        let prepared = prepare_parsed(&all, "ignored").0.unwrap();
        assert_eq!(
            prepared.source,
            ScriptSource::External(
                "a.js".into(),
                Box::new(ScriptOptions {
                    parser_inserted: true,
                    ..options()
                })
            )
        );
        prepared.schedule
    };
    assert_eq!(parsed(&[]), ScriptSchedule::BlocksParser);
    assert_eq!(parsed(&[("defer", "")]), ScriptSchedule::AfterParsing);
    assert_eq!(parsed(&[("async", "")]), ScriptSchedule::AsSoonAsPossible);
    assert_eq!(
        parsed(&[("async", ""), ("defer", "")]),
        ScriptSchedule::AsSoonAsPossible
    );
    assert_eq!(
        prepare_parsed(&[("src", "")], "x").0.unwrap().source,
        ScriptSource::External(
            "".into(),
            Box::new(ScriptOptions {
                parser_inserted: true,
                ..options()
            })
        )
    );
    // `defer` has no effect on an inline script.
    assert_eq!(
        prepare_parsed(&[("defer", "")], "x").0.unwrap().schedule,
        ScriptSchedule::Immediately
    );
}

#[test]
fn svg_script_takes_its_source_from_href() {
    let prepare_svg = |attributes: &[(&str, &str)]| {
        let (mut dom, document, script) = script(attributes, "x");
        dom.world_mut()
            .insert_one(script, elidex_ecs::Namespace::Svg)
            .unwrap();
        prepare(&mut dom, script, active(document), UNSANDBOXED).map(|script| script.source)
    };
    let external = |url: &str| Some(ScriptSource::External(url.into(), Box::new(options())));
    assert_eq!(prepare_svg(&[("href", "a.js")]), external("a.js"));
    assert_eq!(prepare_svg(&[("xlink:href", "b.js")]), external("b.js"));
    assert_eq!(
        prepare_svg(&[("xlink:href", "b.js"), ("href", "a.js")]),
        external("a.js")
    );
    // An empty one is there, so the text does not run.
    assert_eq!(prepare_svg(&[("href", "")]), None);
    assert_eq!(prepare_svg(&[("href", ""), ("xlink:href", "b.js")]), None);
    // `src` means nothing here, and `href` nothing on an HTML element.
    assert_eq!(
        prepare_svg(&[("src", "a.js")]),
        Some(ScriptSource::Inline("x".into()))
    );
    assert!(runs(&[("href", "a.js")]));
}

#[test]
fn script_made_by_a_script_is_async_unless_force_async_is_off() {
    let schedule = |force_async| {
        let (mut dom, document, script) = script(&[("src", "a.js"), ("defer", "")], "");
        let state = ScriptState {
            force_async,
            ..ScriptState::default()
        };
        set(&mut dom, script, state);
        prepare(&mut dom, script, active(document), UNSANDBOXED)
            .unwrap()
            .schedule
    };
    assert_eq!(schedule(true), ScriptSchedule::AsSoonAsPossible);
    assert_eq!(schedule(false), ScriptSchedule::InOrderAsSoonAsPossible);
}

#[test]
fn current_script_restores_the_outer_element_after_a_nested_script() {
    use crate::{current_script, ReadyScript, ScriptHost, ScriptResult};

    struct Host {
        dom: EcsDom,
        document: Entity,
        inner: Entity,
        log: Vec<Option<Entity>>,
    }
    impl ScriptHost for Host {
        fn dom(&mut self) -> &mut EcsDom {
            &mut self.dom
        }
        fn run_classic(&mut self, script: crate::ClassicScript<'_>) {
            assert!(!script.muted_errors);
            let source = script.source;
            let document = self.document;
            self.log.push(current_script(&self.dom, document));
            if source == "destroy" {
                self.dom.mark_destroyed(document);
            }
            if source == "outer" {
                ReadyScript::new(ScriptResult::Inline("inner".into()), false)
                    .execute(self, document, self.inner);
                self.log.push(current_script(&self.dom, document));
            }
        }
        fn script_origin(&self) -> elidex_plugin::SecurityOrigin {
            unreachable!()
        }
        fn url_environment(&self) -> UrlEnvironment {
            unreachable!()
        }
        fn fetch_script(&mut self, _: Entity, _: elidex_net::Request) {
            unreachable!()
        }
        fn queue_error(&mut self, _: Entity) {
            panic!("inline script task")
        }
        fn fire(&mut self, _: Entity, _: &'static str) {
            panic!("inline script event")
        }
    }
    let (mut dom, document, outer) = script(&[], "outer");
    let inner = detached(&mut dom, document, &[], "inner");
    let other = dom.create_document_node();
    assert!(dom.append_child(outer, inner));
    for node in [outer, inner] {
        assert!(prepare(&mut dom, node, active(document), UNSANDBOXED).is_some());
    }
    let run = || ReadyScript::new(ScriptResult::Inline("outer".into()), false);
    let mut host = Host {
        dom,
        document,
        inner,
        log: vec![],
    };
    run().execute(&mut host, document, outer);
    assert_eq!(host.log, [Some(outer), Some(inner), Some(outer)]);
    assert_eq!(current_script(&host.dom, document), None);
    let owner = host.dom.node_document_for_new_nodes(document);
    let div = host
        .dom
        .create_element_with_owner("div", Attributes::default(), owner);
    let root = host
        .dom
        .attach_shadow(div, elidex_ecs::ShadowRootMode::Open)
        .unwrap();
    assert!(host.dom.append_child(root, inner));
    host.log.clear();
    run().execute(&mut host, document, outer);
    assert_eq!(host.log, [Some(outer), None, Some(outer)]);
    host.log.clear();
    run().execute(&mut host, other, outer);
    assert!(host.log.is_empty());
    ReadyScript::new(ScriptResult::External("destroy".into()), false)
        .execute(&mut host, document, outer);
    assert_eq!(current_script(&host.dom, document), None);
    run().execute(&mut host, document, outer);
    assert_eq!(host.log, [Some(outer)]);
}

#[test]
fn clone_attribute_steps_preserve_already_started() {
    use elidex_ecs::{CloneScope, CreationCause, MutationEvent};
    let (mut dom, _, node) = script(&[("async", "")], "x");
    dom.world_mut()
        .insert_one(node, ScriptState::started())
        .unwrap();
    crate::handle_mutation(
        &MutationEvent::SubtreeCreated {
            root: node,
            cause: CreationCause::Clone(CloneScope::SelfOnly),
        },
        &mut dom,
    );
    let state = dom.world().get::<&ScriptState>(node).unwrap();
    assert!(state.already_started);
    assert!(!state.force_async);
}

#[test]
fn insertion_walk_cost_tracks_depth_width_and_surviving_child_text() {
    use crate::consumer::VISITS;
    use elidex_ecs::MutationEvent;

    struct Host(EcsDom);
    impl crate::ScriptHost for Host {
        fn dom(&mut self) -> &mut EcsDom {
            &mut self.0
        }
        fn run_classic(&mut self, _: crate::ClassicScript<'_>) {
            panic!("inert type")
        }
        fn script_origin(&self) -> elidex_plugin::SecurityOrigin {
            unreachable!()
        }
        fn url_environment(&self) -> UrlEnvironment {
            (*environment("utf-8")).clone()
        }
        fn fetch_script(&mut self, _: Entity, _: elidex_net::Request) {
            unreachable!()
        }
        fn queue_error(&mut self, _: Entity) {
            panic!("unexpected task")
        }
        fn fire(&mut self, _: Entity, _: &'static str) {
            panic!("unexpected event")
        }
    }
    const N: usize = 256;
    let (mut dom, doc, root) = script(&[("type", "x")], "");
    let owner = dom.node_document_for_new_nodes(doc);
    let mut parent = root;
    for _ in 1..N {
        let child = dom.create_element_with_owner("div", Attributes::default(), owner);
        assert!(dom.append_child(parent, child));
        parent = child;
    }
    let mut roots = Vec::new();
    for _ in 0..N {
        let child = dom.create_text_with_owner("🌲", owner);
        assert!(dom.append_child(parent, child));
        roots.push(child);
    }
    let mut host = Host(dom);
    let queue = crate::Insertions::default();
    let _ = EcsDom::take_walk_counts_fixture();
    VISITS.set(0);
    queue.collect(
        &MutationEvent::InsertionFinished {
            parent,
            roots: &roots,
        },
        &mut host.0,
        doc,
    );
    let changes = queue.take(&host.0, doc, 0);
    crate::run_insertions(&mut host, doc, UNSANDBOXED, changes);
    assert_eq!(VISITS.take(), N);
    assert_eq!(EcsDom::take_walk_counts_fixture(), (N, 0, 0));

    let mut removed = Vec::new();
    for _ in 0..N {
        let child = host.0.create_comment_with_owner("", owner);
        assert!(host.0.append_child(root, child));
        removed.push(child);
    }
    for _ in 0..N {
        let child = host.0.create_text_with_owner("🌲", owner);
        assert!(host.0.append_child(root, child));
    }
    for &node in &removed {
        assert!(host.0.remove_child(root, node));
    }
    let _ = EcsDom::take_walk_counts_fixture();
    for node in removed {
        queue.collect(
            &MutationEvent::Remove {
                parent: root,
                node,
                removed_index: 1,
                descendants: &[],
                was_connected: true,
            },
            &mut host.0,
            doc,
        );
    }
    let changes = queue.take(&host.0, doc, 0);
    assert_eq!(changes.len(), N);
    crate::run_insertions(&mut host, doc, UNSANDBOXED, changes);
    assert_eq!(VISITS.take(), 0);
    // Each removal checks the parent. The exit and prepare each check it once more.
    assert_eq!(EcsDom::take_walk_counts_fixture(), (N + 2, N + 1, 2 * N));
}

#[test]
fn script_options_and_query_encoding_are_fixed_at_preparation() {
    for parser_inserted in [true, false] {
        let (mut dom, document, entity) = script(
            &[
                ("src", "?あ"),
                ("nonce", "n"),
                ("charset", "utf-8"),
                ("crossorigin", "USE-credentials"),
                ("integrity", "digest"),
                ("referrerpolicy", "origin"),
                ("fetchpriority", "high"),
            ],
            "",
        );
        if parser_inserted {
            set(&mut dom, entity, ScriptState::parsed_in(document));
        }
        let active = ActiveDocument {
            document,
            environment: environment("shift_jis"),
        };
        let ScriptSource::External(src, options) =
            prepare(&mut dom, entity, Some(active), UNSANDBOXED)
                .unwrap()
                .source
        else {
            panic!()
        };
        for name in [
            "nonce",
            "charset",
            "crossorigin",
            "integrity",
            "referrerpolicy",
            "fetchpriority",
        ] {
            dom.remove_attribute(entity, name);
        }
        let url = options.resolve(&src.to_scalar()).unwrap().into_url();
        assert_eq!(url.as_str(), "https://example.test/?%82%A0");
        let utf_8 = ScriptEncoding::prepare(DocumentEncoding::default(), None);
        assert_eq!(options.encoding, utf_8);
        assert_eq!(options.nonce, "n");
        assert_eq!(options.crossorigin, crate::CrossOrigin::UseCredentials);
        assert_eq!(options.integrity, "digest");
        assert_eq!(options.referrer_policy, "origin");
        assert_eq!(options.fetch_priority, "high");
        assert_eq!(options.parser_inserted, parser_inserted);
    }
}

#[test]
fn classic_script_request_options() {
    use crate::CrossOrigin;
    use elidex_net::{CredentialsMode, RequestMode};
    let source = elidex_plugin::SecurityOrigin::opaque();
    let url = environment("utf-8").parse("script.js").unwrap();
    for (crossorigin, mode, credentials) in [
        (
            CrossOrigin::Missing,
            RequestMode::NoCors,
            CredentialsMode::SameOrigin,
        ),
        (
            CrossOrigin::Anonymous,
            RequestMode::Cors,
            CredentialsMode::SameOrigin,
        ),
        (
            CrossOrigin::UseCredentials,
            RequestMode::Cors,
            CredentialsMode::Include,
        ),
    ] {
        let options = ScriptOptions {
            crossorigin,
            ..options()
        };
        let request = options.request(url.clone(), &source);
        assert_eq!(request.origin.as_ref(), Some(&source));
        assert_eq!(request.mode, mode);
        assert_eq!(request.credentials, credentials);
    }
}

#[test]
fn a_nested_delivery_does_not_pass_the_executing_script() {
    check_ordered_delivery(FirstReply::Nested);
}

#[test]
fn destroying_the_first_script_releases_the_ready_second_script() {
    check_ordered_delivery(FirstReply::Destroyed);
}

#[test]
fn retiring_a_destroyed_head_discards_ready_scripts() {
    check_ordered_delivery(FirstReply::Retired);
}

#[test]
fn retirement_during_execution_leaves_the_head_to_the_outer_runner() {
    check_ordered_delivery(FirstReply::DuringExecution);
}

#[derive(Clone, Copy)]
enum FirstReply {
    Nested,
    Destroyed,
    Retired,
    DuringExecution,
}

fn start_ordered_script(host: &mut impl crate::ScriptHost, document: Entity, entity: Entity) {
    set(
        host.dom(),
        entity,
        ScriptState {
            force_async: false,
            ..ScriptState::default()
        },
    );
    let prepared = prepare(host.dom(), entity, active(document), UNSANDBOXED).unwrap();
    let ScriptSource::External(src, options) = prepared.source else {
        panic!("expected external script")
    };
    assert_eq!(prepared.schedule, ScriptSchedule::InOrderAsSoonAsPossible);
    let environment = Arc::downgrade(&options.environment);
    crate::external::start(host, document, entity, &src, &options, prepared.schedule);
    drop(options);
    // The pending script does not keep a base URL, which can be long, for each element.
    assert!(environment.upgrade().is_none());
}

struct OrderedHost {
    retire_during_execution: bool,
    dom: EcsDom,
    document: Entity,
    second: Entity,
    log: String,
}

impl OrderedHost {
    fn deliver(&mut self, entity: Entity, name: &str) {
        let url = url::Url::parse(&format!("data:text/javascript,{name}")).unwrap();
        let response = elidex_net::data_url::response(&url).unwrap();
        let document = self.document;
        crate::settle(self, document, entity, Some(response));
    }
}

impl crate::ScriptHost for OrderedHost {
    fn dom(&mut self) -> &mut EcsDom {
        &mut self.dom
    }
    fn run_classic(&mut self, script: crate::ClassicScript<'_>) {
        self.log.push_str(script.source);
        if script.source == "a" {
            let active = crate::current_script(&self.dom, self.document).unwrap();
            assert_eq!(
                self.dom
                    .world()
                    .get::<&elidex_ecs::ScriptLists>(self.document)
                    .unwrap()
                    .in_order
                    .front(),
                Some(&active)
            );
            assert!(self.dom.destroy_entity(active));
            self.deliver(self.second, "b");
            if self.retire_during_execution {
                crate::retire_scripts(&mut self.dom, self.document);
                let lists = self
                    .dom
                    .world()
                    .get::<&elidex_ecs::ScriptLists>(self.document)
                    .unwrap();
                assert!(lists.running_ordered);
                assert_eq!(lists.in_order.len(), 1);
                assert_eq!(lists.in_order.front(), Some(&active));
            }
            self.log.push('!');
        }
    }
    fn url_environment(&self) -> UrlEnvironment {
        (*environment("utf-8")).clone()
    }
    fn script_origin(&self) -> elidex_plugin::SecurityOrigin {
        elidex_plugin::SecurityOrigin::from_url(self.url_environment().base())
    }
    fn fetch_script(&mut self, _: Entity, request: elidex_net::Request) {
        assert_eq!(request.origin, Some(self.script_origin()));
        assert_eq!(request.mode, elidex_net::RequestMode::NoCors);
        assert_eq!(request.credentials, elidex_net::CredentialsMode::SameOrigin);
    }
    fn queue_error(&mut self, _: Entity) {
        unreachable!()
    }
    fn fire(&mut self, _: Entity, event: &'static str) {
        self.log.push(match event {
            "load" => 'L',
            "error" => 'E',
            _ => unreachable!(),
        });
    }
}

fn check_ordered_delivery(reply: FirstReply) {
    use elidex_ecs::ScriptLists;
    let attrs = &[("src", "script.js")];
    let (mut dom, document, first) = script(attrs, "");
    let second = detached(&mut dom, document, attrs, "");
    assert!(dom.append_child(document, second));
    dom.world_mut()
        .insert_one(document, ScriptLists::default())
        .unwrap();
    let mut host = OrderedHost {
        retire_during_execution: matches!(reply, FirstReply::DuringExecution),
        dom,
        document,
        second,
        log: String::new(),
    };
    start_ordered_script(&mut host, document, first);
    start_ordered_script(&mut host, document, second);
    match reply {
        FirstReply::Nested | FirstReply::DuringExecution => {
            host.deliver(first, "a");
            if host.retire_during_execution {
                assert_eq!(host.log, "a!L");
                assert!(!host.dom.world().satisfies::<&crate::ReadyScript>(second));
                assert_ordered_idle(&host);
                let third = detached(&mut host.dom, document, attrs, "");
                assert!(host.dom.append_child(document, third));
                start_ordered_script(&mut host, document, third);
                crate::settle(&mut host, document, third, None);
                assert_eq!(host.log, "a!LE");
            } else {
                assert_eq!(host.log, "a!LbL");
            }
        }
        FirstReply::Destroyed | FirstReply::Retired => {
            host.deliver(second, "b");
            assert!(host.log.is_empty());
            assert!(host.dom.destroy_entity(first));
            if matches!(reply, FirstReply::Destroyed) {
                host.deliver(first, "a");
                assert_eq!(host.log, "bL");
            } else {
                crate::retire_scripts(&mut host.dom, document);
                assert!(host.log.is_empty());
            }
        }
    }
    assert_ordered_idle(&host);
}

fn assert_ordered_idle(host: &OrderedHost) {
    let lists = host
        .dom
        .world()
        .get::<&elidex_ecs::ScriptLists>(host.document)
        .unwrap();
    assert!(lists.in_order.is_empty());
    assert!(!lists.running_ordered);
}
