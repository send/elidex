//! CSS Values 4 §4.5.4. The loader has already followed the redirect.
use super::{eval, SCREEN_PASSES};
use crate::{build_pipeline_interactive, re_render, PipelineResult};
use elidex_ecs::LinkStylesheet;
use elidex_script_session::HostDriver;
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
                    origin_clean: true,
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
        r"
        check(image(held),expected('b/x'));
        var owner=document.getElementById('l0'), clone=owner.cloneNode(true);
        owner.parentNode.appendChild(clone);
        owner.remove();
        void held.width;
        check(image(held),'none');
        target.style.setProperty('background-image','url(x)');
        void held.width;
        check(image(held),expected('doc/x'));
    ",
    );
}

#[test]
fn history_rebases_inline_but_not_linked_images_in_the_same_callback() {
    let mut p = build_pipeline_interactive(
        "<link rel=stylesheet id=l href='/linked/t.css'><div id=x style='background-image:url(tile)'></div><div id=y></div>",""
    );
    p.runtime.set_current_url(Some(
        url::Url::parse("https://example.test/old/doc").unwrap(),
    ));
    let owner = p.dom.find_by_id(p.document, "l").unwrap();
    p.dom
        .world_mut()
        .insert_one(
            owner,
            LinkStylesheet {
                origin_clean: true,
                source: "#y{background-image:url(icon)}".into(),
                version: 1,
                href: "https://example.test/linked/t.css".into(),
            },
        )
        .unwrap();
    re_render(&mut p);
    let inputs = p.render_inputs();
    let authored = p.dom.authored_revision();
    eval(
        &mut p,
        r#"
        var inlineStyle=getComputedStyle(document.getElementById('x'));
        var linkedStyle=getComputedStyle(document.getElementById('y'));
        function check(style,path) {
            var image=style.getPropertyValue('background-image');
            if(image!=='url("https://example.test/'+path+'")') throw Error(image);
        }
        check(inlineStyle,'old/tile');
        history.pushState(null,'','/new/doc');
        check(inlineStyle,'new/tile');
        check(linkedStyle,'linked/icon');
        history.replaceState(null,'','/last/doc');
        check(inlineStyle,'last/tile');
    "#,
    );
    assert_eq!(p.dom.authored_revision(), authored);
    assert!(p.render_changed(&inputs));
}

#[test]
fn absolute_base_edits_update_a_retained_background_shorthand() {
    let mut p = build_pipeline_interactive(
        "<html><head><style>body{background-image:url(tile)}</style></head><body><div id=x style='background:url(tile#part)'></div></body></html>",
        "",
    );
    p.runtime.set_current_url(Some(
        url::Url::parse("https://example.test/start/doc").unwrap(),
    ));
    re_render(&mut p);
    eval(
        &mut p,
        r#"
        var held=getComputedStyle(document.getElementById('x'));
        var sheet=getComputedStyle(document.body);
        function verify(dir) {
            var tile=sheet.getPropertyValue('background-image');
            if(tile!=='url("https://example.test/'+dir+'/tile")') throw Error(tile);
            var image=held.getPropertyValue('background-image');
            if(image!=='url("https://example.test/'+dir+'/tile#part")') throw Error(image);
        }
        verify('start');
        var base=document.createElement('base');
        base.setAttribute('href','https://example.test/first/');
        document.head.appendChild(base);
        verify('first');
        base.setAttribute('href','https://example.test/second/');
        verify('second');
        base.remove();
        verify('start');
        history.replaceState(null,'','/moved/doc');
        verify('moved');
    "#,
    );
    re_render(&mut p);
    let inputs = p.render_inputs();
    eval(&mut p, "history.replaceState(null,'','/next/doc')");
    assert!(p.render_changed(&inputs));
    re_render(&mut p);
    eval(&mut p, "verify('next')");
    let before = SCREEN_PASSES.get();
    let inputs = p.render_inputs();
    eval(
        &mut p,
        "history.replaceState(null,'','/next/doc#location'); verify('next')",
    );
    assert!(!p.render_changed(&inputs));
    re_render(&mut p);
    assert_eq!(before, SCREEN_PASSES.get());
}

#[test]
fn history_alone_does_not_relayout_a_page_without_images() {
    let mut p = build_pipeline_interactive("<div id=x></div>", "");
    p.runtime.set_current_url(Some(
        url::Url::parse("https://example.test/old/doc").unwrap(),
    ));
    re_render(&mut p);
    for path in ["/new/doc", "/new/doc#fragment"] {
        let inputs = p.render_inputs();
        let before = SCREEN_PASSES.get();
        eval(&mut p, &format!("history.replaceState(null,'','{path}')"));
        assert!(!p.render_changed(&inputs));
        eval(&mut p, super::READ);
        re_render(&mut p);
        assert_eq!(before, SCREEN_PASSES.get());
    }
}
