//! CSS Values 4 §4.5.4. The loader has already followed the redirect.
use super::{eval, SCREEN_PASSES};
use crate::{build_pipeline_interactive, re_render, PipelineResult};
use elidex_ecs::LinkStylesheet;
use std::fmt::Write;
use std::sync::Arc;

fn page(sheets: &[(&str, &str)]) -> PipelineResult {
    let mut html = String::from("<base href='https://example.test/doc/'>");
    for i in 0..sheets.len() {
        write!(html, "<link rel=stylesheet id=l{i} href='/a/t.css'>").unwrap();
    }
    html.push_str("<body><div id=x><span id=y></span></div>");
    let mut p = build_pipeline_interactive(&html, "");
    for (i, &(dir, css)) in sheets.iter().enumerate() {
        let owner = p.dom.find_by_id(p.document, format!("l{i}")).unwrap();
        p.dom
            .world_mut()
            .insert_one(
                owner,
                LinkStylesheet {
                    source: css.into(),
                    version: 1,
                    href: format!("https://example.test/{dir}/t.css"),
                },
            )
            .unwrap();
    }
    re_render(&mut p);
    eval(
        &mut p,
        r#"
        var target=document.getElementById('x'), held=getComputedStyle(target);
        function image(style) {return style.getPropertyValue('background-image')}
        function check(a,b){if(a!==b) throw Error(a+' != '+b)}
        function expected(path){return 'url("https://example.test/'+path+'")'}
    "#,
    );
    p
}

#[test]
fn final_location_invalidates_both_caches_without_changing_specified_text() {
    let mut p = page(&[(
        "c",
        "#x{background-image:url(x)} #y{background-image:url(y)}",
    )]);
    eval(
        &mut p,
        r#"
        var rules=document.styleSheets[0].cssRules, rule=rules[0].style, other=rules[1];
        check(image(rule),'url("x")');
        check(image(held),expected('c/x'));
    "#,
    );
    let owner = p.dom.find_by_id(p.document, "l0").unwrap();
    let parsed = |p: &PipelineResult| {
        Arc::clone(
            &p.dom
                .world()
                .get::<&elidex_dom_api::CollectedStylesheet>(owner)
                .unwrap()
                .parsed,
        )
    };
    let mut previous = parsed(&p);
    let passes = SCREEN_PASSES.get();
    for changed in [true, false] {
        p.dom
            .world_mut()
            .get::<&mut LinkStylesheet>(owner)
            .unwrap()
            .href = "https://example.test/b/t.css".into();
        eval(&mut p, "void held.width;check(image(held),expected('b/x'))");
        assert_eq!(SCREEN_PASSES.get(), passes + 1);
        let current = parsed(&p);
        assert_eq!(!Arc::ptr_eq(&previous, &current), changed);
        previous = current;
    }
    eval(
        &mut p,
        r#"
        // Rule declarations are read-only in this VM. Edit the held
        // selector so the later declaration wins on the same target.
        other.selectorText='#x';
        void held.width;
        check(image(other.style),'url("y")');
        check(image(held),expected('b/y'));
    "#,
    );
    let warm = SCREEN_PASSES.get();
    eval(
        &mut p,
        "check(image(held),expected('b/y'));check(image(held),expected('b/y'))",
    );
    assert_eq!(SCREEN_PASSES.get(), warm);
    eval(&mut p, "target.remove();check(image(held),'')");
}

#[test]
fn substitution_uses_the_consuming_sheet_and_inheritance_keeps_the_result() {
    let mut p = page(&[
        ("a", ":root{--tile:url(x)}"),
        (
            "b",
            "#x{background:var(--tile)} #y{background-image:var(--tile)}",
        ),
        ("c", "#x{color:red}"),
    ]);
    eval(
        &mut p,
        r"
        check(image(held),expected('b/x'));
        check(image(getComputedStyle(document.getElementById('y'))),expected('b/x'));
        check(held.getPropertyValue('--tile').trim(),'url(x)');
        check(held.getPropertyValue('background').includes(expected('b/x')),true);
    ",
    );
    let mut p = page(&[
        ("b", "#x{background:var(--missing,url(z))}"),
        ("a", "#y{background-image:inherit}"),
    ]);
    eval(
        &mut p,
        r"
        check(image(held),expected('b/z'));
        check(image(getComputedStyle(document.getElementById('y'))),expected('b/z'));
    ",
    );
}

#[test]
fn winning_sheet_follows_priority_and_group_activation() {
    let important = ("b", "@media screen {#x{background-image:url(x)!important}}");
    let normal = ("a", "#x{background-image:url(x)}");
    for pair in [[important, normal], [normal, important]] {
        let mut p = page(&pair);
        eval(&mut p, "check(image(held),expected('b/x'))");
    }
    let mut p = page(&[normal, ("b", "#x{background-image:var(--missing)}")]);
    eval(&mut p, "check(image(held),'none')");
}

#[test]
fn url_list_members_resolve_independently() {
    let mut p = page(&[(
        "b",
        r#"#x{background-image:url(""),url(#local),url("http://["),url(?q),url("a\"b"),url(雪),url("data:,雪"),url(https://other.test/q#f),none,url(x)}"#,
    )]);
    eval(
        &mut p,
        r##"
        check(image(held),['url("")','url("#local")','url("http://[")',expected('b/t.css?q'),
            expected('b/a%22b'),expected('b/%E9%9B%AA'),'url("data:,%E9%9B%AA")','url("https://other.test/q#f")','none',expected('b/x')].join(', '));
    "##,
    );
}

#[test]
fn generated_box_and_element_keep_the_same_layer_order() {
    let mut p = page(&[("b", "#x::before{content:'a'} #x,#x::before{background-image:url(x),none,linear-gradient(red,blue),url(z)}")]);
    for _ in 0..2 {
        let x = super::x(&p);
        let before = p.dom.get_first_child(x).unwrap();
        assert!(p
            .dom
            .world()
            .get::<&elidex_ecs::PseudoElementMarker>(before)
            .is_ok());
        let image = |e| {
            let style = p
                .dom
                .world()
                .get::<&elidex_plugin::ComputedStyle>(e)
                .unwrap();
            elidex_style::serialize_resolved_value("background-image", &style)
        };
        let actual = image(x);
        assert!(
            actual.starts_with("url(\"https://example.test/b/x\"), none, linear-gradient("),
            "{actual}"
        );
        assert!(
            actual.ends_with(", url(\"https://example.test/b/z\")"),
            "{actual}"
        );
        assert_eq!(image(before), actual);
        eval(&mut p, "target.setAttribute('class','changed')");
        re_render(&mut p);
    }
}

#[test]
fn cloned_link_does_not_supply_a_location_to_inline_style() {
    let mut p = page(&[("b", "#x{background-image:url(x)}")]);
    eval(
        &mut p,
        r#"
        check(image(held),expected('b/x'));
        var owner=document.getElementById('l0'), clone=owner.cloneNode(true);
        owner.parentNode.appendChild(clone);
        owner.remove();
        void held.width;
        check(image(held),'none');
        target.style.setProperty('background-image','url(x)');
        void held.width;
        check(image(held),'url("x")');
    "#,
    );
}
