use super::check::SCREEN_PASSES;
use super::*;
use crate::{build_pipeline_interactive, re_render};
use elidex_ecs::Attributes;

fn read(p: &mut PipelineResult) {
    let result = p.eval_script("void getComputedStyle(document.getElementById('x')).width");
    assert!(result.error.is_none(), "{:?}", result.error);
}

#[test]
fn published_screen_survives_reads_and_rebinding_but_not_geometry_writes() {
    let mut p = build_pipeline_interactive("<div id=x>ok</div>", "div::before{content:'a'}");
    let screen = Screen::from(&p);
    re_render(&mut p);
    assert!(screen.current(&p.dom, FrameDuties::Done));
    let passes = SCREEN_PASSES.get();
    read(&mut p);
    read(&mut p);
    assert_eq!(SCREEN_PASSES.get(), passes);
    let x = p.dom.find_by_id(p.document, "x").unwrap();
    p.dom
        .take_output::<elidex_plugin::LayoutBox>(x, elidex_ecs::Placement::Definitive);
    assert!(!screen.current(&p.dom, FrameDuties::Open));
    read(&mut p);
    assert!(screen.current(&p.dom, FrameDuties::Open));
    p.viewport.width += 10.;
    assert!(!Screen::from(&p).current(&p.dom, FrameDuties::Open));
    p.dom
        .world_mut()
        .insert_one(p.document, elidex_style::ua::ScriptingDisabled)
        .unwrap();
    assert!(!screen.current(&p.dom, FrameDuties::Open));
    p.dom.create_document_root();
    assert!(!screen.current(&p.dom, FrameDuties::Open));
}

#[test]
fn defined_and_element_state_can_change_without_a_tree_edit() {
    let mut p = build_pipeline_interactive(
        "<x-box id=x></x-box>",
        "x-box{display:block;width:10px}x-box:defined{width:80px}",
    );
    let result=p.eval_script(r"
        var x=document.getElementById('x');
        function width(expected){if(getComputedStyle(x).width!==expected)throw Error(expected)}
        width('10px');
        customElements.define('x-box',class extends HTMLElement {constructor(){super();width('10px')}});
        width('80px');
    ");
    assert!(result.error.is_none(), "{:?}", result.error);
    let x = p.dom.find_by_id(p.document, "x").unwrap();
    read(&mut p);
    let screen = Screen::from(&p);
    assert!(screen.current(&p.dom, FrameDuties::Open));
    p.dom
        .world_mut()
        .insert_one(x, ElementState(ElementState::HOVER))
        .unwrap();
    assert!(!screen.current(&p.dom, FrameDuties::Open));
}

#[test]
fn same_version_replacement_sheet_reparses() {
    let mut p = build_pipeline_interactive("<link rel=stylesheet><div id=x></div>", "");
    let link = p.dom.query_by_tag("link")[0];
    for width in [17, 42] {
        p.dom
            .world_mut()
            .insert_one(
                link,
                LinkStylesheet {
                    origin_clean: true,
                    source: format!("div{{width:{width}px}}").into(),
                    href: "sheet.css".into(),
                    version: 1,
                },
            )
            .unwrap();
        let result=p.eval_script(&format!("if(getComputedStyle(document.getElementById('x')).width!=='{width}px')throw Error('width')"));
        assert!(result.error.is_none(), "{:?}", result.error);
    }
}

fn changed(edit: impl FnOnce(&mut EcsDom, Entity, Entity)) {
    let mut dom = EcsDom::new();
    let root = dom.create_element_ownerless_fixture("div", Attributes::default());
    let child = dom.create_text_ownerless_fixture("a");
    assert!(dom.append_child(root, child));
    dom.set_attribute(root, "id", "a");
    let before = dom.authored_revision();
    edit(&mut dom, root, child);
    assert!(dom.authored_revision() > before);
}

#[test]
fn insert_advances_revision() {
    changed(|dom, r, _| {
        let child = dom.create_text_ownerless_fixture("b");
        assert!(dom.append_child(r, child));
    });
}
#[test]
fn remove_advances_revision() {
    changed(|dom, r, c| {
        assert!(dom.remove_child(r, c));
    });
}
#[test]
fn move_advances_revision() {
    changed(|dom, _, c| {
        let other = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(other, c));
    });
}
#[test]
fn teardown_advances_revision() {
    changed(|dom, _, c| {
        assert!(dom.despawn_subtree(c));
    });
}
#[test]
fn attribute_set_advances_revision() {
    changed(|dom, r, _| {
        dom.set_attribute(r, "style", "width:10px");
    });
}
#[test]
fn attribute_remove_advances_revision() {
    changed(|dom, r, _| {
        dom.remove_attribute(r, "id");
    });
}
#[test]
fn text_set_advances_revision() {
    changed(|dom, _, c| {
        dom.set_text_data(c, "b").unwrap();
    });
}
#[test]
fn splice_advances_revision() {
    changed(|dom, _, c| {
        dom.replace_text_data(c, 0, 1, &"b".into()).unwrap();
    });
}

#[test]
fn intrinsic_inputs_are_compared_even_without_a_tree_edit() {
    let mut p = build_pipeline_interactive("<textarea id=x></textarea><img>", "");
    let x = p.dom.find_by_id(p.document, "x").unwrap();
    let image = p.dom.query_by_tag("img")[0];
    let screen = Screen::from(&p);
    read(&mut p);
    let revision = p.dom.authored_revision();
    p.dom
        .world_mut()
        .get::<&mut FormControlState>(x)
        .unwrap()
        .rows += 1;
    assert!(!screen.current(&p.dom, FrameDuties::Open));
    read(&mut p);
    assert!(screen.current(&p.dom, FrameDuties::Open));
    p.dom.set_image_fixture(
        image,
        Some(ImageData {
            width: 1,
            height: 1,
            pixels: vec![0; 4].into(),
        }),
    );
    assert!(!screen.current(&p.dom, FrameDuties::Open));
    read(&mut p);
    assert!(screen.current(&p.dom, FrameDuties::Open));
    p.dom.set_image_fixture(image, None);
    assert!(!screen.current(&p.dom, FrameDuties::Open));
    assert_eq!(revision, p.dom.authored_revision());
}

#[test]
fn iframe_dimensions_and_registry_identity_participate_in_reuse() {
    let mut p = build_pipeline_interactive("<iframe id=x></iframe>", "");
    let x = p.dom.find_by_id(p.document, "x").unwrap();
    read(&mut p);
    let screen = Screen::from(&p);
    assert!(screen.current(&p.dom, FrameDuties::Open));
    p.dom.world_mut().get::<&mut IframeData>(x).unwrap().width += 1;
    assert!(!screen.current(&p.dom, FrameDuties::Open));
    read(&mut p);
    p.registry = Arc::new(crate::create_css_property_registry());
    assert!(!Screen::from(&p).current(&p.dom, FrameDuties::Open));
}

#[test]
fn generated_style_text_never_enters_the_cascade_or_cssom() {
    let mut p = build_pipeline_interactive(
        r##"<!doctype html><style>#x{width:10px} #s{display:block} .on::after{content:"#x{width:80px}"}</style>
        <body><style id=s class=on></style><div id=x></div>"##,
        "",
    );
    let x = p.dom.find_by_id(p.document, "x").unwrap();
    let fragment = p
        .dom
        .screen_geometry()
        .unwrap()
        .principal_fragment(x)
        .unwrap();
    assert_eq!(fragment.content.size.width, 10.);
    let result = p.eval_script(
        r"
        var s = document.getElementById('s');
        var x = document.getElementById('x');
        if (s.sheet.cssRules.length !== 0) throw Error('generated rule');
        s.removeAttribute('class');
        if (getComputedStyle(x).width !== '10px') throw Error('first read');
        if (getComputedStyle(x).width !== '10px') throw Error('second read');
        var nested = document.createElement('span');
        nested.textContent = '#x{width:90px}';
        s.appendChild(nested);
        if (s.sheet.cssRules.length !== 0) throw Error('nested rule');
    ",
    );
    assert!(result.error.is_none(), "{:?}", result.error);
}

#[test]
fn same_viewport_does_not_hide_media_mode_or_font_changes() {
    let p = build_pipeline_interactive("<div>ok</div>", "");
    let screen = Screen::from(&p);
    assert!(screen.current(&p.dom, FrameDuties::Open));
    let mut changed = screen.clone();
    changed.media.resolution_dppx += 1.;
    assert!(!changed.current(&p.dom, FrameDuties::Open));
    let mut changed = screen.clone();
    changed.mode = EngineMode::BrowserCore;
    assert!(!changed.current(&p.dom, FrameDuties::Open));
    let mut changed = screen;
    changed.fonts = Arc::new(FontDatabase::from_fixtures(&[], "fixture"));
    assert!(!changed.current(&p.dom, FrameDuties::Open));
}

#[test]
fn indexing_button_contents_runs_no_new_pass() {
    let mut page = build_pipeline_interactive(
        &"<button><span>x</span></button>".repeat(6),
        "button { display: block }",
    );
    re_render(&mut page);
    let passes = SCREEN_PASSES.get();
    let result = page.eval_script(
        r"
        var spans = document.querySelectorAll('span');
        if (spans.length !== 6) throw Error('expected six spans');
        for (var i = 0; i < spans.length; i++) {
            if (spans[i].innerText !== 'x') throw Error('button text');
        }
    ",
    );
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(SCREEN_PASSES.get(), passes);
}

#[test]
fn synchronous_reads_report_the_interpreter_error_before_layout() {
    let _off = super::check::check_off();
    let mut p = build_pipeline_interactive("<div id=x>ok</div>", "#x { width: 31px }");
    re_render(&mut p);
    let before = SCREEN_PASSES.get();
    let clean = elidex_stack::test_seam::with_extra_limit(0, || {
        p.eval_script(
            "
            const initial = document.getElementById('x');
            if (getComputedStyle(initial).width !== '31px') throw Error('current width');
            if (initial.innerText !== 'ok') throw Error('current text');
        ",
        )
    });
    assert!(clean.error.is_none(), "{:?}", clean.error);
    assert_eq!(SCREEN_PASSES.get(), before);
    let result = elidex_stack::test_seam::with_extra_limit(0, || {
        p.eval_script(r"
        const target = document.getElementById('x');
        target.style.width = '47px';
        function expectLimit(read) {
            try { read(); }
            catch (e) {
                if (e instanceof RangeError && e.message === 'Maximum call stack size exceeded') return;
                throw e;
            }
            throw Error('expected a stack exception');
        }
        expectLimit(() => getComputedStyle(target).width);
        expectLimit(() => target.innerText);
    ")
    });
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(SCREEN_PASSES.get(), before);
    let retry = p.eval_script("if (getComputedStyle(document.getElementById('x')).width !== '47px' || document.getElementById('x').innerText !== 'ok') throw Error('retry')");
    assert!(retry.error.is_none(), "{:?}", retry.error);
}

#[test]
fn a_style_path_leaves_the_stack_check_for_the_first_box_read() {
    let _off = super::check::check_off();
    let mut p = build_pipeline_interactive("<main></main>", "span { display: block; width: 47px }");
    re_render(&mut p);
    let before = SCREEN_PASSES.get();
    let result = elidex_stack::test_seam::with_extra_limit(0, || {
        p.eval_script(r"
            const leaf = document.createElement('span');
            leaf.id = 'new-box';
            document.body.append(leaf);
            if (getComputedStyle(leaf).display !== 'block') throw Error('style path');
            function expectLimit(read) {
                try { read(); }
                catch (e) {
                    if (e instanceof RangeError && e.message === 'Maximum call stack size exceeded') return;
                    throw e;
                }
                throw Error('expected a stack exception');
            }
            expectLimit(() => leaf.offsetWidth);
            expectLimit(() => leaf.offsetHeight);
        ")
    });
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(SCREEN_PASSES.get(), before);
    let retry = p.eval_script(
        "if (document.getElementById('new-box').offsetWidth !== 47) throw Error('retry box read')",
    );
    assert!(retry.error.is_none(), "{:?}", retry.error);
}
