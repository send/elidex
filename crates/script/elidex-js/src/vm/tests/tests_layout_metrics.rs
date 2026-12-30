//! CSSOM View §§6–7 through the page's actual prototype chain.
#![cfg(feature = "engine")]

use super::super::test_helpers::{bind_vm, eval_str, with_bound_vm};
use super::super::Vm;
use elidex_css::media::{ColorScheme, ReducedMotion};
use elidex_ecs::{Attributes, EcsDom, Entity};
use elidex_plugin::{EdgeSizes, InlineClientRects, LayoutBox, Rect};

fn with_layout(setup: impl FnOnce(&mut Vm, &mut EcsDom, Entity), body: impl FnOnce(&mut Vm)) {
    with_bound_vm(
        |vm, session, dom, doc| {
            setup(vm, dom, doc);
            #[allow(unsafe_code)]
            // SAFETY: with_bound_vm unbinds before dropping session and dom.
            // The setup borrows end before binding and the body only receives the VM.
            unsafe {
                bind_vm(vm, session, dom, doc);
            }
        },
        body,
    );
}

#[test]
fn root_client_size_reads_the_viewport() {
    with_layout(
        |vm, dom, doc| {
            vm.set_media_environment(
                1280.0,
                720.0,
                1.0,
                ColorScheme::Light,
                ReducedMotion::NoPreference,
            );
            let html = dom.create_element_ownerless_fixture("html", Attributes::default());
            let body = dom.create_element_ownerless_fixture("body", Attributes::default());
            assert!(dom.append_child(doc, html));
            assert!(dom.append_child(html, body));
            dom.screen_layout_pass(|dom| {
                for entity in [html, body] {
                    assert!(dom.put_output(
                        entity,
                        LayoutBox {
                            content: Rect::new(24., 35., 80.75, 40.25),
                            padding: EdgeSizes::new(1., 2., 3., 4.),
                            border: EdgeSizes::new(5., 6., 7., 8.),
                            ..Default::default()
                        },
                        elidex_ecs::Placement::Definitive
                    ));
                }
            });
        },
        |vm| {
            assert_eq!(eval_str(vm, "window.innerWidth=1; var r=document.documentElement,b=document.body;
                 [r.clientWidth,r.clientHeight,b.clientWidth,b.clientHeight,b.clientTop,b.clientLeft].join(',')"),
                "1280,720,87,44,5,8");
            assert_eq!(
                eval_str(
                    vm,
                    "var e=document.createElement('div');
                [e.clientWidth,e.clientHeight,e.clientTop,e.clientLeft].join(',')"
                ),
                "0,0,0,0"
            );
        },
    );
}

#[test]
fn client_getters_require_an_element() {
    with_layout(
        |_, dom, doc| {
            let owner = dom.node_document_for_new_nodes(doc);
            let svg = dom.create_element_ns(
                "svg",
                elidex_ecs::Namespace::Svg,
                Attributes::default(),
                owner,
            );
            assert!(dom.append_child(doc, svg));
        },
        |vm| {
            assert_eq!(
                eval_str(
                    vm,
                    "var p=Object.getPrototypeOf(HTMLElement.prototype);
            var d=Object.getOwnPropertyDescriptor(p,'clientWidth');
            var error='';
            var svg=document.documentElement;
            var offset=Object.getOwnPropertyDescriptor(HTMLElement.prototype,'offsetLeft').get;
            for (var test of [()=>d.get.call(document),()=>d.get.call(p),()=>offset.call(svg),()=>offset.call(HTMLElement.prototype)]) {
                try { test() } catch(e) { error+=e.name }
            }
            error+=d.get.call(svg);
            [error,d.enumerable,d.configurable,typeof d.set].join(',')"
                ),
                "TypeErrorTypeErrorTypeErrorTypeError0,true,true,undefined"
            );
        },
    );
}

#[test]
fn offset_size_unions_line_fragments_and_counts_the_border() {
    with_layout(
        |_, dom, doc| {
            let html = dom.create_element_ownerless_fixture("html", Attributes::default());
            let span = dom.create_element_ownerless_fixture("span", Attributes::default());
            assert!(dom.append_child(doc, html));
            assert!(dom.append_child(html, span));
            dom.screen_layout_pass(|dom| {
                assert!(dom.put_output(
                    html,
                    LayoutBox {
                        content: Rect::new(0., 0., 45.75, 3_000_000_000.),
                        border: EdgeSizes::new(1., 2., 3., 4.),
                        ..Default::default()
                    },
                    elidex_ecs::Placement::Definitive
                ));
                assert!(dom.put_output(
                    span,
                    InlineClientRects(vec![
                        Rect::new(40., 10., 40., 8.),
                        Rect::new(5., 20., 15., 9.),
                    ]),
                    elidex_ecs::Placement::Definitive
                ));
            });
        },
        |vm| {
            assert_eq!(eval_str(vm, "var r=document.documentElement,s=r.firstChild,e=document.createElement('i');
                 [r.offsetWidth,r.offsetHeight,s.offsetWidth,s.offsetHeight,e.offsetWidth,e.offsetHeight].join(',')"), "52,2147483647,75,19,0,0");
        },
    );
}

#[test]
fn offsets_use_the_first_fragment_and_parent_padding_edge() {
    with_layout(
        |_, dom, doc| {
            let html = dom.create_element_ownerless_fixture("html", Attributes::default());
            let body = dom.create_element_ownerless_fixture("body", Attributes::default());
            let span = dom.create_element_ownerless_fixture("span", Attributes::default());
            assert!(dom.append_child(doc, html));
            assert!(dom.append_child(html, body));
            assert!(dom.append_child(body, span));
            dom.screen_layout_pass(|dom| {
                assert!(dom.put_output(
                    body,
                    LayoutBox {
                        content: Rect::new(20., 30., 100., 80.),
                        padding: EdgeSizes::new(3., 0., 0., 4.),
                        border: EdgeSizes::new(9., 0., 0., 8.),
                        ..Default::default()
                    },
                    elidex_ecs::Placement::Definitive
                ));
                assert!(dom.put_output(
                    span,
                    InlineClientRects(vec![
                        Rect::new(15.75, 32., 40., 8.),
                        Rect::new(5., 42., 15., 9.),
                    ]),
                    elidex_ecs::Placement::Definitive
                ));
            });
        },
        |vm| {
            assert_eq!(eval_str(vm, "var b=document.body,s=b.firstChild;
                [s.offsetParent===b,1/s.offsetLeft,s.offsetTop,b.offsetParent===null,b.offsetTop,b.offsetLeft].join(',')"),
                "true,Infinity,5,true,0,0");
            assert_eq!(
                eval_str(
                    vm,
                    "var n=document.createElement('i');b.appendChild(n);
                [n.offsetParent===null,n.offsetLeft,n.offsetTop].join(',')"
                ),
                "true,0,0"
            );
        },
    );
}

#[test]
fn retained_wrapper_reads_the_next_layout_after_rebinding() {
    with_bound_vm(
        |vm, session, dom, doc| {
            let html = dom.create_element_ownerless_fixture("html", Attributes::default());
            assert!(dom.append_child(doc, html));
            for (turn, width) in [10., 30.].into_iter().enumerate() {
                dom.screen_layout_pass(|dom| {
                    assert!(dom.put_output(
                        html,
                        LayoutBox {
                            content: Rect::new(0., 0., width, 10.),
                            ..Default::default()
                        },
                        elidex_ecs::Placement::Definitive
                    ));
                });
                #[allow(unsafe_code)]
                // SAFETY: the first turn unbinds below, the second in with_bound_vm.
                unsafe {
                    bind_vm(vm, session, dom, doc);
                }
                if turn == 1 {
                    break;
                }
                assert_eq!(
                    eval_str(
                        vm,
                        "var saved=document.documentElement; var before=saved.getBoundingClientRect(); String(saved.offsetWidth)"
                    ),
                    "10"
                );
                vm.unbind();
            }
        },
        |vm| {
            assert_eq!(
                eval_str(
                    vm,
                    "[saved===document.documentElement,saved.offsetWidth,before.width,saved.getBoundingClientRect().width].join(',')"
                ),
                "true,30,10,30"
            );
        },
    );
}

#[test]
fn bounding_rect_is_a_fresh_mutable_snapshot() {
    with_layout(
        |_, dom, doc| {
            let html = dom.create_element_ownerless_fixture("html", Attributes::default());
            assert!(dom.append_child(doc, html));
            dom.screen_layout_pass(|d| {
                assert!(d.put_output(
                    html,
                    LayoutBox {
                        content: Rect::new(1.25, 2.5, 10.75, 3.5),
                        ..Default::default()
                    },
                    elidex_ecs::Placement::Definitive
                ));
            });
        },
        |vm| {
            assert_eq!(eval_str(vm, "
            var e=document.documentElement, proto=DOMRect.prototype, f=e.getBoundingClientRect;
            e.getClientRects=function(){throw Error('unexpected')};
            window.DOMRect=function(){throw Error('unexpected')};
            var a=f.call(e), b=e.getBoundingClientRect();
            a.width=42;
            [f.length,Object.getPrototypeOf(a)===proto,a!==b,a.width,b.x,b.y,b.width,b.height,b.bottom,b.right].join(',')"),
            "0,true,true,42,1.25,2.5,10.75,3.5,6,12");
            vm.inner.collect_garbage();
            assert_eq!(eval_str(vm, "
            var errors='';
            for (var bad of [document, document.createTextNode('x'), {}, null]) {
                try { f.call(bad) } catch(ex) { errors+=ex.name }
            }
            [a.width,b.width,errors,document.createElement('i').getBoundingClientRect().width].join(',')"),
            "42,10.75,TypeErrorTypeErrorTypeErrorTypeError,0");
        },
    );
}
