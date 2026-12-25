use super::*;

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-gen: passes once BX-3 lands"]
fn c_gen() {
    let mut p = generated("");
    let empty = |p: &mut PipelineResult| {
        assert_eq!(read(p,"[byId('p').childNodes.length,byId('p').firstChild===null,byId('p').textContent,byId('p').matches(':empty')].join('/')"),"0/true//true");
    };
    empty(&mut p);
    let expected = literal("x");
    twice(&mut p, |p| {
        assert_eq!(text(p), expected);
        empty(p);
    });
}

// C-attr: resolved text here. BX-3 checks the box links.
#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-attr: passes once BX-3 lands"]
fn c_attr() {
    for display in ["block", "contents"] {
        let mut p=fixture("<p data-x='x'></p>",&format!("body{{counter-reset:c 2}}p{{display:{display}}}p::before{{content:attr(data-x) counter(c)}}"));
        let expected = literal("x2");
        twice(&mut p, |p| assert_eq!(text(p), expected));
    }
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-range: passes once BX-3 lands"]
fn c_range() {
    let (a, b) = rows::range("G", false);
    assert_eq!(b, a);
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-hit: passes once BX-3 lands"]
fn c_hit() {
    let mut p = hit_fixture("G");
    assert_eq!(hit(&mut p, 4., 10.), Some(id(&p, "p")));
    twice(&mut p, |p| assert_eq!(hit(p, 4., 10.), Some(id(p, "p"))));
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-hit: passes once BX-3 lands"]
fn c_hit_stacking() {
    let mut p=fixture("<p id='p'></p><div></div>","body,p{margin:0}p::before{content:'x';position:relative;z-index:1;font-size:24px}div{position:absolute;top:0;left:0;width:40px;height:40px;background:red}");
    twice(&mut p, |p| assert_eq!(hit(p, 4., 10.), Some(id(p, "p"))));
}

// Wheel sub-case: #11-wheel-ignores-element-scroll-containers (PM 1918).
#[test]
fn c_hit_hover() {
    crate::content::render_constructs_content::input(false);
}
#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-hit: passes once BX-3 lands"]
fn c_hit_click() {
    crate::content::render_constructs_content::input(true);
}

fn forwarded(tag: &str, shadow: &str) -> PipelineResult {
    let mut p = fixture(
        &format!("<section id='outer'><{tag} id='leaf'>2</{tag}></section>"),
        "",
    );
    eval(&mut p,&format!("globalThis.leaf=byId('leaf');globalThis.a=byId('outer').attachShadow({{mode:'open'}});globalThis.b=document.createElement('section');a.appendChild(b);b.appendChild(document.createElement('slot'));var far=b.attachShadow({{mode:'open'}});far.innerHTML=\"<style>#far::slotted({tag}){{display:block}}#far::slotted({tag})::before{{content:'1'}}#far::slotted({tag})::after{{content:'3'}}</style><slot id='far'></slot>\";"));
    if !shadow.is_empty() {
        eval(
            &mut p,
            &format!("leaf.attachShadow({{mode:'open'}}).innerHTML='{shadow}'"),
        );
    }
    p
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-host-gen: passes once BX-3 lands"]
fn c_host_gen() {
    let expected = literal("123");
    for (tag, shadow) in [("li", ""), ("section", "<slot></slot>"), ("section", "2")] {
        let mut p = forwarded(tag, shadow);
        twice(&mut p, |p| assert_eq!(text(p), expected, "{tag} {shadow}"));
    }
}

// C-slot-gen: output multiplicity and inherited colour. BX-3 adds pair data.
#[test]
fn c_slot_gen() {
    let mut p = forwarded("li", "");
    eval(&mut p, "leaf.style.color='red'");
    let expected = literal("123");
    twice(&mut p, |p| {
        assert_eq!(text(p), expected);
        for item in p.display_list.ungrouped_items() {
            if let DisplayItem::Text { color, .. } = item {
                assert_eq!((color.r, color.g, color.b), (255, 0, 0));
            }
        }
    });
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-order-res: passes once BX-3 lands"]
fn c_order_res() {
    let mut p=fixture("<div id='host'><li data-x='x'><span></span></li></div>","body{counter-reset:c}li{display:contents}li::before{content:attr(data-x) counter(c)}span{counter-increment:c}li::after{content:counter(c)}");
    eval(
        &mut p,
        "byId('host').attachShadow({mode:'open'}).appendChild(document.createElement('slot'))",
    );
    let expected = literal("x01");
    twice(&mut p, |p| assert_eq!(text(p), expected));
}

// C-fallback-gen: visible text and counter. BX-3 owns links and pair outcomes.
#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-fallback-gen: passes once BX-3 lands"]
fn c_fallback_gen() {
    let mut p = fixture("<div id='host'></div>", "");
    eval(&mut p,"globalThis.host=byId('host');globalThis.root=host.attachShadow({mode:'open'});root.innerHTML=\"<style>section{counter-reset:c}span::before{content:'x';counter-increment:c}p::after{content:counter(c)}</style><section><slot><span></span></slot><p></p></section>\"");
    for (js, s) in [
        ("", "x1"),
        ("host.appendChild(document.createTextNode('a'))", "a0"),
        ("host.firstChild.remove()", "x1"),
    ] {
        eval(&mut p, js);
        let expected = literal(s);
        twice(&mut p, |p| assert_eq!(text(p), expected));
    }
}

// C-unassigned-gen: lifetime and DOM parent. BX-3 checks pair disappearance and restart.
#[test]
fn c_unassigned_gen() {
    let mut p=fixture("<section id='host'><div id='leaf'></div></section>","@keyframes a{to{opacity:0}}#leaf,#leaf::before{animation:a 1s infinite}#leaf::before{content:'x'}");
    eval(
        &mut p,
        "byId('host').attachShadow({mode:'open'}).appendChild(document.createElement('slot'))",
    );
    let leaf = id(&p, "leaf");
    for slot in ["", "unmatched", ""] {
        eval(
            &mut p,
            &format!("byId('leaf').setAttribute('slot','{slot}')"),
        );
        twice(&mut p, |p| {
            assert!(p.dom.contains(leaf));
            assert_eq!(p.dom.get_parent(leaf), Some(id(p, "host")));
        });
    }
}

// C-counter-nobox: text only. BX-3 adds the box and pair observations.
#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-counter-nobox: passes once BX-3 lands"]
fn c_counter_nobox() {
    for (rule, s) in [
        ("p::before{content:none}", "0"),
        ("section{display:none}p::before{content:'x'}", "0"),
        ("p::before{display:contents;content:'x'}", "x0"),
    ] {
        let mut p=fixture("<section><p></p></section><q></q>",&format!("body{{counter-reset:c}}p::before{{counter-increment:c}}q::after{{content:counter(c)}}{rule}"));
        let expected = literal(s);
        twice(&mut p, |p| assert_eq!(text(p), expected));
    }
}

// C-none-self: paint while hidden and after restoration. BX-3 adds the
// outcome, #11-get-computed-style-pseudo-element the resolved-style read.
#[test]
fn c_none_self() {
    let mut p = generated("");
    re_render(&mut p);
    assert_eq!(text(&p), literal("x"));
    eval(&mut p, "byId('p').style.display='none'");
    re_render(&mut p);
    assert!(text(&p).is_empty());
    eval(
        &mut p,
        "byId('rules').textContent=\"p::before{color:blue;content:'y'}\"",
    );
    twice(&mut p, |p| assert!(text(p).is_empty()));
    eval(&mut p, "byId('p').style.display='block'");
    let y = literal("y");
    twice(&mut p, |p| assert_eq!(text(p), y));
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-abs-gen: passes once BX-3 lands"]
fn c_abs_gen() {
    let mut control = fixture(
        "<p><span>x</span></p>",
        "p{position:relative}span{position:absolute;left:10px}",
    );
    re_render(&mut control);
    let expected = glyphs(&control);
    assert!(!expected.is_empty());
    let mut p = fixture(
        "<p></p>",
        "p{position:relative}p::before{content:'x';position:absolute;left:10px}",
    );
    twice(&mut p, |p| assert_eq!(glyphs(p), expected));
}

#[test]
fn c_scroll_gen() {
    use crate::content::render_constructs_content::height;
    let mut control = fixture("<p><span>x</span></p>", "span{display:block;height:3000px}");
    re_render(&mut control);
    let tall = height(&control);
    assert!(tall >= 3000.);
    let mut short = fixture("<p></p>", "");
    re_render(&mut short);
    let mut p = fixture(
        "<p></p>",
        "p::before{content:'x';display:block;height:3000px}",
    );
    twice(&mut p, |p| assert_eq!(height(p), tall));
    eval(&mut p, "byId('rules').textContent=''");
    twice(&mut p, |p| assert_eq!(height(p), height(&short)));
}

#[test]
fn c_root() {
    let html = "<section><div id='abs'>x</div></section>";
    let control = root_position(html, "section{margin:40px}");
    assert_eq!(
        root_position(
            html,
            "section::before{display:block;content:'x'}section{margin:40px}"
        ),
        control
    );
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-empty-cell: passes once BX-3 lands"]
fn c_empty_cell() {
    empty_cell(true);
}

#[test]
fn c_a11y_labelledby_hidden() {
    labelled(true);
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-a11y-gen: passes once BX-3 lands"]
fn c_a11y_gen() {
    let mut p=fixture("<span id='button' role='button'>y</span><p id='p'></p><span role='button' id='control'><span>a</span><span>b</span></span>",
        "#button::before,p::before{content:'x'}#button::after{content:'z'}");
    twice(&mut p, |p| {
        assert_eq!(label(p, "control"), "a b");
        assert!(text_under(p, "p", "x"));
        assert_eq!(label(p, "button"), "xyz");
        let tree = build_tree_update(&p.dom, p.document, None);
        for (e, _) in &mut p.dom.world().query::<(Entity, &PseudoElementMarker)>() {
            assert!(!tree.nodes.iter().any(|(k, _)| *k == entity_to_node_id(e)));
        }
    });
}

#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-a11y-gen: passes once plan:2026-09-inline-box-predicate lands"]
fn c_a11y_gen_button() {
    let mut p = fixture(
        "<button id='b'>y</button>",
        "button::before{content:'x'}button::after{content:'z'}",
    );
    twice(&mut p, |p| {
        // IBP will select the one branch when it classifies button.
        assert!(matches!(label(p, "b").as_str(), "xyz" | "y"));
    });
}

// C-idem: compare generation-bearing IDs after each stage. BX-3 adds
// relation order and the distinction between generated Text and pair boxes.
#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-idem: passes once BX-3 lands"]
fn c_idem() {
    let mut changes = Vec::new();
    for rule in [
        "",
        "section{display:none}",
        "p::before{content:none}",
        "p::before{display:none}",
        "p::before{display:contents}",
    ] {
        let mut p = fixture(
            "<section><p></p></section>",
            &format!("p::before{{content:'x'}}{rule}"),
        );
        pass(&mut p, Bound);
        let warmed = entities(&p);
        for styles in 0..=2 {
            for stage in 0..styles + 2 {
                let style = stage < styles;
                bound_pass(&mut p, style, !style);
                if entities(&p) != warmed {
                    changes.push((rule, styles, stage));
                }
                if !rule.is_empty()
                    && p.dom
                        .world()
                        .query::<&PseudoElementMarker>()
                        .iter()
                        .next()
                        .is_some()
                {
                    changes.push((rule, styles, stage));
                }
            }
        }
    }
    assert!(
        changes.is_empty(),
        "new generations or unexpected pseudo boxes (rule, styles, stage): {changes:?}"
    );
}

// C-replaced-gen includes the replaced C-idem case. BX-3 adds outcomes.
#[test]
#[ignore = "#11-render-constructs-in-dom-tree C-replaced-gen: passes once #11-pseudo-generation-on-replaced-originating-element lands"]
fn c_replaced_gen() {
    let mut p = fixture(
        "<img id='image' src='x' alt='image'>",
        "@keyframes a{to{opacity:0}}img::before{content:'x';animation:a 1s infinite}",
    );
    let mut violations = Vec::new();
    let mut check = |p: &PipelineResult| {
        let generated = text_under(p, "image", "x") || label(p, "image").contains('x');
        let boxes = p.dom.world().query::<&PseudoElementMarker>().iter().count();
        if generated || boxes != 0 {
            violations.push((generated, boxes));
        }
    };
    for n in 0..=2 {
        if n > 0 {
            bound_pass(&mut p, true, false);
        }
        check(&p);
        for _ in 0..2 {
            bound_pass(&mut p, false, true);
            check(&p);
        }
    }
    assert!(
        violations.is_empty(),
        "generated text, pseudo boxes: {violations:?}"
    );
}
