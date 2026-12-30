//! The CSP list of a frame's document (HTML §7.1.7), seen through the frozen base URL
//! of its `<base>` elements.

use elidex_ecs::DocumentCspList;
use elidex_plugin::CspList;

use super::iframe_about_base_url_tests::{Parent, PARENT};
use super::test_support::{
    build_test_content_state, build_test_content_state_with_url, eval, probe_body_attr, url,
};
use crate::net_test_support::page_with_headers;

const B: &str = "https://b.example/";

/// Inserts a `<base href>` for [`B`] at the start of the head.
const INSERT_B: &str = "{ const b = document.createElement('base');
    b.setAttribute('href', 'https://b.example/'); document.head.prepend(b); }";

/// Enforce `policy` in the document of `pipeline`.
fn enforce(pipeline: &crate::PipelineResult, policy: &str) {
    let world = pipeline.dom.world();
    let mut list = world
        .get::<&mut DocumentCspList>(pipeline.document)
        .unwrap();
    list.0.add_meta_policy(policy);
}

fn list_of(pipeline: &crate::PipelineResult) -> CspList {
    let world = pipeline.dom.world();
    let list = world.get::<&DocumentCspList>(pipeline.document).unwrap();
    list.0.clone()
}

/// The document base URL of the frame `id` after a script inserts a `<base>` for [`B`].
fn base_after_insert(parent: &mut Parent, id: &str) -> String {
    eval(parent.frame(id), INSERT_B);
    parent.read(id, "document.baseURI")
}

#[test]
fn a_page_with_a_base_that_the_response_refuses_resolves_on_its_url() {
    let page = url("https://parent.example/old/p");
    for (policy, expected) in [
        ("base-uri 'none'", "https://parent.example/old/x"),
        ("base-uri 'self'", "https://parent.example/b/x"),
    ] {
        let mut parent = Parent::new("<body></body>");
        parent.state.pipeline.network_handle = page_with_headers(
            &page,
            &[("Content-Security-Policy", policy)],
            "<base href='/b/'><p></p>",
        );
        parent.append("f", "f.src = '/old/p';");
        let request = "new Request('x').url";
        assert_eq!(parent.read("f", request), expected);
        eval(parent.frame("f"), "history.pushState(null, '', '/new/p');");
        assert_eq!(parent.read("f", "location.pathname"), "/new/p");
        assert_eq!(parent.read("f", request), expected);
    }
}

#[test]
fn a_local_document_takes_a_copy_of_the_list_of_its_parent() {
    let mut parent = Parent::new("<body></body>");
    enforce(&parent.state.pipeline, "base-uri 'none'");
    let given = list_of(&parent.state.pipeline);
    parent.append("blank", "");
    parent.append("srcdoc", "f.srcdoc = '<p></p>';");
    for id in ["blank", "srcdoc"] {
        assert_eq!(list_of(parent.frame(id)), given, "{id}");
        assert_eq!(base_after_insert(&mut parent, id), PARENT, "{id}");
        // A policy of the parent that comes later does not reach the frame, and one
        // of the frame does not reach the parent.
        enforce(parent.frame(id), "img-src 'none'");
        assert_eq!(list_of(&parent.state.pipeline), given, "{id}");
    }
}

#[test]
fn a_blank_document_by_a_link_takes_the_list_of_the_initiator() {
    let mut parent = Parent::new("<body></body>");
    parent.append("f", "f.srcdoc = '<p></p>';");
    enforce(&parent.state.pipeline, "base-uri 'none'");
    assert_eq!(base_after_insert(&mut parent, "f"), B);
    let element = super::test_support::entity(&parent.state, "f");
    super::iframe::navigate_iframe(&mut parent.state, element, &url("about:blank"));
    assert_eq!(parent.read("f", "location.href"), "about:blank");
    assert_eq!(base_after_insert(&mut parent, "f"), PARENT);
}

#[test]
fn a_frame_from_a_url_takes_the_policies_of_its_response_alone() {
    let page = url("https://parent.example/dir/f.html");
    let mut parent = Parent::new("<body></body>");
    enforce(&parent.state.pipeline, "base-uri 'none'");
    parent.state.pipeline.network_handle = page_with_headers(&page, &[], "<p></p>");
    parent.append("f", "f.src = 'f.html';");
    assert_eq!(base_after_insert(&mut parent, "f"), B);
}

#[test]
fn a_sandboxed_srcdoc_document_keeps_the_self_origin_of_the_list_it_took() {
    const SELF: &str =
        "<meta http-equiv=Content-Security-Policy content=\"base-uri &apos;self&apos;\">";
    for by_the_parent in [true, false] {
        for (href, expected) in [
            ("https://parent.example/b/", "https://parent.example/b/"),
            (B, PARENT),
        ] {
            let mut parent = Parent::new("<body></body>");
            let own = if by_the_parent {
                enforce(&parent.state.pipeline, "base-uri 'self'");
                ""
            } else {
                SELF
            };
            parent.append(
                "f",
                &format!(
                    "f.setAttribute('sandbox', 'allow-scripts');
                     f.srcdoc = `{own}<base href='{href}'><p></p>`;"
                ),
            );
            assert_eq!(parent.read("f", "origin"), "null");
            assert_eq!(
                parent.read("f", "document.baseURI"),
                expected,
                "{by_the_parent} {href}"
            );
        }
    }
}

const NONE: &str = "<meta http-equiv=content-security-policy content=\"base-uri 'none'\">";

/// The error document of a frame has an empty list of its own.
#[test]
fn an_error_document_takes_no_policy_of_the_parent() {
    let mut parent = Parent::new("<body></body>");
    enforce(&parent.state.pipeline, "base-uri 'none'");
    parent.append("f", "f.src = 'https://parent.example/no-response';");
    assert!(parent.frame("f").is_error_document());
    assert_eq!(base_after_insert(&mut parent, "f"), B);
}

#[test]
fn a_document_from_a_string_with_a_network_or_a_url_enforces_its_own_policies() {
    let markup = format!("{NONE}<base href='{B}'><p></p>");
    let page = "https://page.example/p";
    for expected in ["about:blank", page] {
        let (mut state, _browser) = if expected == page {
            build_test_content_state_with_url(&markup, url(page))
        } else {
            build_test_content_state(&markup, "")
        };
        eval(
            &mut state.pipeline,
            "document.body.setAttribute('data-r', document.baseURI);",
        );
        let read = probe_body_attr(&state.pipeline, "data-r");
        assert_eq!(read.as_deref(), Some(expected));
    }
}

#[test]
fn a_document_from_a_string_enforces_its_own_policies() {
    for (markup, expected) in [
        (format!("<base href='{B}'><p></p>"), B),
        (format!("{NONE}<base href='{B}'><p></p>"), "about:blank"),
    ] {
        let mut page = crate::build_pipeline_interactive(&markup, "");
        eval(
            &mut page,
            "document.body.setAttribute('data-r', document.baseURI);",
        );
        let read = probe_body_attr(&page, "data-r");
        assert_eq!(read.as_deref(), Some(expected));
    }
    let mut page = crate::build_pipeline_interactive(&format!("{NONE}<p></p>"), "");
    eval(&mut page, INSERT_B);
    eval(
        &mut page,
        "document.body.setAttribute('data-r', document.baseURI);",
    );
    let read = probe_body_attr(&page, "data-r");
    assert_eq!(read.as_deref(), Some("about:blank"));
}
