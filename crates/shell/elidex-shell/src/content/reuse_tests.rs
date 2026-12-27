//! What a content state still does in a frame that reuses the published style and layout.
use super::iframe::{re_render_all_iframes, IframeHandle};
use super::test_support::{
    build_test_content_state, eval, iframe_entity, in_process_entry, Browser,
};
use super::ContentState;
use crate::ipc::ContentToBrowser;
use crate::screen::check::{check_off_and_on, rerun_frame, SCREEN_PASSES};
use crate::screen::{FrameDuties, Screen};
use elidex_render::{DisplayItem, Picture};

/// One frame, after which the next would reuse the pass.
#[track_caller]
fn ready(state: &mut ContentState) {
    state.re_render();
    let p = &state.pipeline;
    assert!(
        Screen::from(p).current(&p.dom, FrameDuties::Done),
        "control: a reusable pass"
    );
}

/// One frame that runs no pass of style and layout.
#[track_caller]
fn reused_frame(state: &mut ContentState) {
    let passes = SCREEN_PASSES.get();
    state.re_render();
    assert_eq!(SCREEN_PASSES.get(), passes, "a reused frame");
}

/// The lists of child documents in what the browser thread shows after the next send.
fn child_lists(state: &mut ContentState, browser: &Browser, shown: &mut Picture) -> Vec<String> {
    state.send_picture();
    while let Ok(message) = browser.try_recv() {
        if let ContentToBrowser::Picture(update) = message {
            shown.apply(update);
        }
    }
    let page = shown.page().iter();
    page.filter_map(|item| match item {
        DisplayItem::Frame { navigable, .. } => Some(format!("{:?}", shown.frame(navigable)?)),
        _ => None,
    })
    .collect()
}

/// U4: a child document repaints. The parent reuses its pass and shows the new list.
#[test]
fn a_parent_reuses_its_pass_when_a_child_repaints() {
    check_off_and_on(|| {
        let (mut state, browser) = build_test_content_state(
            "<body><iframe srcdoc='<div id=c style=height:20px>x</div>'></iframe>",
            "",
        );
        ready(&mut state);
        let mut shown = Picture::default();
        let before = child_lists(&mut state, &browser, &mut shown);
        assert_eq!(before.len(), 1, "control: one child list");

        let frame = iframe_entity(&state);
        let entry = state.iframes.get_mut(frame).expect("a loaded iframe");
        let IframeHandle::InProcess(child) = &mut entry.handle else {
            panic!("expected an in-process iframe entry");
        };
        eval(
            &mut child.pipeline,
            "document.getElementById('c').setAttribute('style','height:20px;background:red')",
        );
        child.needs_render = true;
        // The child's own pass, before the parent's frame is counted.
        re_render_all_iframes(&mut state);

        reused_frame(&mut state);
        let after = child_lists(&mut state, &browser, &mut shown);
        let child = &in_process_entry(&state).pipeline;
        assert_eq!(after, [format!("{:?}", child.display_list)]);
        assert_ne!(after, before, "control: the child repainted");
        // Compares with a full pass, and ends the process at a difference.
        rerun_frame(&mut state.pipeline);
    });
}

/// U5: a resize observer added between two equal frames fires once.
#[test]
fn a_reused_frame_delivers_layout_observations() {
    check_off_and_on(|| {
        let (mut state, _browser) =
            build_test_content_state("<body><div id=t style='width:40px;height:30px'></div>", "");
        ready(&mut state);
        eval(
            &mut state.pipeline,
            "globalThis.fired = 0; new ResizeObserver(() => { fired++ })\
             .observe(document.getElementById('t'))",
        );
        for name in ["the frame after observe()", "a further frame"] {
            reused_frame(&mut state);
            eval(
                &mut state.pipeline,
                &format!("if (fired !== 1) throw Error('{name}: ' + fired)"),
            );
        }
        // Compares with a full pass, and ends the process at a difference.
        rerun_frame(&mut state.pipeline);
    });
}
