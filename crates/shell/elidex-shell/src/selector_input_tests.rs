//! The direction and the selectors read what the document says, not what an earlier cascade left
//! on it. `::before` and `::after` text is not in the document tree, and it stays on its element
//! until the next cascade reaches that element. Whether an element is a link follows its `href`.

use elidex_plugin::{ComputedStyle, Direction, Display};

use super::{build_pipeline_interactive, re_render, PipelineResult};

fn frame(p: &mut PipelineResult, script: &str) {
    let result = p.eval_script(script);
    assert!(result.error.is_none(), "{:?}", result.error);
    re_render(p);
}

fn style<T>(p: &PipelineResult, id: &str, read: impl Fn(&ComputedStyle) -> T) -> T {
    let entity = p.dom.find_by_id(p.document, id).unwrap();
    read(&p.dom.world().get::<&ComputedStyle>(entity).unwrap())
}

#[test]
fn dir_auto_reads_no_generated_text() {
    for class in ["", "on"] {
        let mut p = build_pipeline_interactive(
            &format!("<div id=d dir=auto><span id=s class='{class}'>abc</span></div>"),
            ".on::before{content:'\u{5d0}'}",
        );
        let other = if class.is_empty() { "on" } else { "" };
        assert_eq!(style(&p, "d", |s| s.direction), Direction::Ltr, "load");
        for class in [other, class, class] {
            frame(
                &mut p,
                &format!("document.getElementById('s').className='{class}'"),
            );
            assert_eq!(style(&p, "d", |s| s.direction), Direction::Ltr, "{class:?}");
        }
    }
}

#[test]
fn dir_auto_reads_authored_text_and_no_shadow_text() {
    let mut p = build_pipeline_interactive(
        "<div id=r dir=auto><i>\u{5d0}</i></div><div id=h dir=auto>abc</div>",
        "",
    );
    frame(
        &mut p,
        "document.getElementById('h').attachShadow({mode:'open'}).append('\u{5d0}')",
    );
    assert_eq!(style(&p, "r", |s| s.direction), Direction::Rtl);
    assert_eq!(style(&p, "h", |s| s.direction), Direction::Ltr);
}

#[test]
fn empty_counts_no_generated_text() {
    // `a` is the second empty child from the end, whatever `b` generates.
    let mut p = build_pipeline_interactive(
        "<p><b id=a></b><b id=b class=on></b></p>",
        ".on::before,.on::after{content:'x'} b:nth-last-child(1 of :empty){display:block}",
    );
    let displays = |p: &PipelineResult| ["a", "b"].map(|id| style(p, id, |s| s.display));
    assert_eq!(displays(&p), [Display::Inline, Display::Block], "load");
    for class in ["on", "", "on"] {
        frame(
            &mut p,
            &format!("document.getElementById('b').className='{class}'"),
        );
        assert_eq!(displays(&p), [Display::Inline, Display::Block], "{class:?}");
    }
    frame(
        &mut p,
        "if (document.querySelectorAll('b:empty').length !== 2) throw Error('generated');
         document.getElementById('b').append('x');
         if (document.querySelectorAll('b:empty').length !== 1) throw Error('authored')",
    );
    assert_eq!(displays(&p), [Display::Block, Display::Inline], "text");
}

#[test]
fn link_follows_the_href_attribute() {
    let mut p = build_pipeline_interactive(
        "<a id=a href=x>a</a><a id=b>b</a>",
        "a{display:inline} a:link{display:block}",
    );
    let displays = |p: &PipelineResult| ["a", "b"].map(|id| style(p, id, |s| s.display));
    assert_eq!(displays(&p), [Display::Block, Display::Inline], "load");
    frame(
        &mut p,
        "const [a, b] = ['a', 'b'].map((id) => document.getElementById(id));
         a.removeAttribute('href'); b.setAttribute('href', 'x');
         const links = document.querySelectorAll(':link');
         if (links.length !== 1 || links[0] !== b) throw Error('before a cascade')",
    );
    assert_eq!(displays(&p), [Display::Inline, Display::Block], "swapped");
}
