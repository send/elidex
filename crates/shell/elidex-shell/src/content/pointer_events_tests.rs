//! CSS UI 4 §6.2. Exercise the input paths with cascaded styles.
use super::test_support::{build_test_content_state, entity, eval, in_process_entry, user_key};
use super::{event_handlers, scroll, ContentState};
use crate::ipc::{ModifierState, MouseClickEvent};
use elidex_layout::HitTestQuery;
use elidex_plugin::{Point, Vector};

fn check_hit(state: &mut ContentState, point: Point, id: &str) {
    let hit = state
        .pipeline
        .hit_test(&HitTestQuery {
            point,
            scroll: state.viewport_scroll.scroll_offset,
        })
        .unwrap();
    assert_eq!(hit.entity, entity(state, id), "{id} at {point:?}");
}

fn click(state: &mut ContentState, point: Point) {
    event_handlers::handle_click(
        state,
        &MouseClickEvent {
            point,
            client_point: point.to_f64(),
            button: 0,
            mods: ModifierState::default(),
            placement_seq: 0,
        },
    );
    event_handlers::handle_mouse_release(state);
}

const OVERLAP: &str = "body{margin:0} #back,#front{display:block;width:100px;height:100px;border:0;padding:0;margin:0} #front{margin-top:-100px;pointer-events:none;background:red}";

#[test]
fn pointer_events_skip_only_the_box() {
    for extra in ["", "#front{position:relative;z-index:1}"] {
        let (mut state, _browser) = build_test_content_state(
            "<!doctype html><button id=back></button><div id=front tabindex=0><div id=child><div id=inner></div></div></div>",
            &format!("{OVERLAP} #child{{height:80px}} #inner{{width:30px;height:30px;pointer-events:auto}} {extra}"));
        let pass = Point::new(60., 60.);
        let inside = Point::new(15., 15.);
        check_hit(&mut state, pass, "back");
        check_hit(&mut state, inside, "inner");
        eval(
            &mut state.pipeline,
            "globalThis.front=document.getElementById('front');
          globalThis.child=document.getElementById('child'); globalThis.seen='';
          document.addEventListener('click',e=>seen+=e.target.id);
          front.addEventListener('click',()=>seen+='!');
          if(getComputedStyle(child).pointerEvents!=='none') throw Error('inherit');",
        );
        click(&mut state, pass);
        user_key(&mut state, "Tab");
        eval(
            &mut state.pipeline,
            "if(document.activeElement!==front) throw Error('Tab');",
        );
        click(&mut state, inside);
        eval(
            &mut state.pipeline,
            "if(seen!=='back!inner') throw Error(seen);
          front.style.pointerEvents='AUTO';
          if(front.style.pointerEvents!=='auto') throw Error('inline');",
        );
        state.page_changed();
        check_hit(&mut state, pass, "child");
        eval(&mut state.pipeline, "child.style.visibility='hidden';");
        state.page_changed();
        check_hit(&mut state, inside, "front");
    }
}

#[test]
fn pointer_events_iframe_click_and_wheel() {
    let (mut state, _browser) = build_test_content_state(
      "<!doctype html><button id=back></button><iframe id=front srcdoc='<button>child</button>'></iframe><div style='height:3000px'></div>",
      OVERLAP);
    let _child = in_process_entry(&state);
    let point = Point::new(45., 45.);
    eval(
        &mut state.pipeline,
        "globalThis.clicked=false;document.getElementById('back').addEventListener('click',()=>globalThis.clicked=true);",
    );
    check_hit(&mut state, point, "back");
    click(&mut state, point);
    assert!(state.focused_iframe.is_none());
    eval(&mut state.pipeline, "if(!clicked) throw Error('click');");
    // The wheel chain currently only scrolls the viewport.
    check_hit(&mut state, point, "back");
    scroll::handle_wheel(&mut state, Vector::new(0., 10.), point);
    assert!(state.viewport_scroll.scroll_offset.y > 0.);
    eval(
        &mut state.pipeline,
        "document.getElementById('front').style.pointerEvents='auto';",
    );
    state.page_changed();
    check_hit(&mut state, point, "front");
    click(&mut state, point);
    assert_eq!(state.focused_iframe, Some(entity(&state, "front")));
}

#[test]
fn pointer_events_all_restores_clicks_under_none() {
    let (mut state, _browser) = build_test_content_state(
        "<!doctype html><div><button id=target></button></div>",
        "body{margin:0} div{pointer-events:none} button{display:block;width:80px;height:80px;pointer-events:ALL}",
    );
    eval(
        &mut state.pipeline,
        "var button=document.getElementById('target');
         if(getComputedStyle(button).pointerEvents!=='all') throw Error('computed all');
         globalThis.clicked=false;
         button.addEventListener('click',()=>globalThis.clicked=true);",
    );
    let point = Point::new(40., 40.);
    check_hit(&mut state, point, "target");
    click(&mut state, point);
    eval(
        &mut state.pipeline,
        "if(!globalThis.clicked) throw Error('click');",
    );
}

#[test]
fn pointer_events_grammar_and_cssom() {
    let (mut state, _browser) = build_test_content_state(
        "<!doctype html><div style='pointer-events:none'><div id=x style='pointer-events:initial'></div></div>",
        "",
    );
    eval(&mut state.pipeline, "globalThis.x=document.getElementById('x');
        if(!CSS.supports('pointer-events','auto') || !CSS.supports('(pointer-events: none)') ||
           !CSS.supports('pointer-events','visiblePainted') || CSS.supports('pointer-events','bogus') || CSS.supports('pointer-events','none auto')) throw Error('grammar');
        if(getComputedStyle(x).getPropertyValue('pointer-events')!=='auto') throw Error('initial');
        x.style.pointerEvents='visiblePainted';
        if(x.style.pointerEvents!=='visiblepainted') throw Error('serialization');
        x.style.pointerEvents='unset'; x.style.pointerEvents='bogus';
        if(x.style.getPropertyValue('pointer-events')!=='unset') throw Error('invalid');");
    state.page_changed();
    eval(
        &mut state.pipeline,
        "if(getComputedStyle(x).pointerEvents!=='none') throw Error('unset');",
    );
}

#[test]
fn pointer_events_anonymous_table_wrappers() {
    let (mut state, _browser) = build_test_content_state(
        "<!doctype html><button id=back></button><div id=front><div id=child></div></div>",
        &format!("{OVERLAP} #front{{display:table;border-spacing:0}} #child{{display:block;width:100px;height:100px}}"),
    );
    let point = Point::new(45., 45.);
    eval(
        &mut state.pipeline,
        "globalThis.seen='';
        document.addEventListener('click', e => seen += e.target.id);",
    );
    check_hit(&mut state, point, "back");
    click(&mut state, point);
    for (value, target) in [("auto", "child"), ("none", "back")] {
        eval(
            &mut state.pipeline,
            &format!("document.getElementById('front').style.pointerEvents='{value}';"),
        );
        state.page_changed();
        check_hit(&mut state, point, target);
        click(&mut state, point);
    }
    eval(
        &mut state.pipeline,
        "if(seen!=='backchildback') throw Error(seen);",
    );
}
