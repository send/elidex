//! Positioned descendants must retain their existing text paint route when
//! inline backgrounds are enabled. Compare the text commands independently.
use super::*;
use elidex_ecs::{NonAtomicInlineBox, Placement, PseudoElementMarker, TextContent};
use elidex_layout_block::{inline::layout_inline_context, LayoutEnv, NoProbe, BLOCK_ONLY};
use elidex_plugin::{ComputedStyle, CssColor, Display, LayoutBox};

#[derive(Clone, Copy, Debug)]
pub(super) enum Case {
    Legacy,
    Flow,
    Isolated,
    IsolatedZ,
    Contents,
    Generated,
    Atomic,
}

pub(super) fn paint(case: Case) -> crate::display_list::DisplayList {
    let (mut dom, parent) = setup_block_element(
        ComputedStyle {
            display: Display::Block,
            ..Default::default()
        },
        LayoutBox {
            content: Rect::new(0., 0., 100., 50.),
            ..Default::default()
        },
    );
    let mut child = |parent, display, position, background_color| {
        let e = dom.create_element_ownerless_fixture("span", Attributes::default());
        assert!(dom.append_child(parent, e));
        dom.world_mut()
            .insert_one(
                e,
                ComputedStyle {
                    display,
                    position,
                    background_color,
                    font_family: test_font_family_strings(),
                    ..Default::default()
                },
            )
            .unwrap();
        dom.put_output(
            e,
            LayoutBox {
                content: Rect::new(0., 0., 40., 20.),
                ..Default::default()
            },
            Placement::Definitive,
        );
        if display == Display::Inline {
            dom.put_output(e, NonAtomicInlineBox, Placement::Definitive);
        }
        e
    };
    use elidex_plugin::Position::{Relative, Static};

    let outer = child(parent, Display::Inline, Static, CssColor::TRANSPARENT);
    let display = if matches!(case, Case::Contents) {
        Display::Contents
    } else {
        Display::Inline
    };
    let positioned = child(outer, display, Relative, CssColor::TRANSPARENT);
    let inner = match case {
        Case::Atomic => child(
            positioned,
            Display::InlineBlock,
            Relative,
            CssColor::TRANSPARENT,
        ),
        Case::Generated => positioned,
        _ => child(positioned, Display::Inline, Static, CssColor::RED),
    };
    if matches!(case, Case::Isolated | Case::IsolatedZ | Case::Atomic) {
        dom.world_mut()
            .get::<&mut ComputedStyle>(outer)
            .unwrap()
            .opacity = 0.5;
    }
    if matches!(case, Case::IsolatedZ) {
        dom.world_mut()
            .get::<&mut ComputedStyle>(positioned)
            .unwrap()
            .z_index = Some(2);
    }
    if matches!(case, Case::Generated) {
        dom.world_mut()
            .insert_one(positioned, PseudoElementMarker::Before)
            .unwrap();
        dom.put_style_output(positioned, TextContent("B".into()));
    } else {
        if matches!(case, Case::Atomic) {
            let a = dom.create_text_ownerless_fixture("A");
            assert!(dom.insert_before(positioned, a, inner));
        }
        let text = dom.create_text_ownerless_fixture("B");
        assert!(dom.append_child(inner, text));
    }
    let fonts = elidex_text::FontDatabase::new();
    if matches!(case, Case::Flow | Case::Atomic) {
        let env = LayoutEnv {
            font_db: &fonts,
            dispatch: BLOCK_ONLY,
            depth: 0,
            scroll_limits: Default::default(),
            viewport: None,
            layout_generation: 0,
            is_probe: false,
            no_probe: NoProbe::Off,
            in_cell_question: false,
            measures_cell: false,
        };
        layout_inline_context(
            &mut dom,
            &[outer],
            100.,
            parent,
            elidex_plugin::Point::ZERO,
            &env,
        );
    }
    build_display_list(&dom, &fonts)
}

#[test]
fn positioned_text_commands() {
    use std::hash::{Hash, Hasher};
    for case in [
        Case::Legacy,
        Case::Flow,
        Case::Isolated,
        Case::IsolatedZ,
        Case::Contents,
        Case::Generated,
        Case::Atomic,
    ] {
        let dl = paint(case);
        let glyphs: usize = text_item_glyph_counts(&dl).iter().sum();
        let minimum = if matches!(case, Case::Atomic) { 2 } else { 1 };
        assert!(glyphs >= minimum, "{case:?}: {glyphs}");
        for item in &dl.0 {
            if let DisplayItem::Text {
                glyphs,
                font,
                font_size,
                color,
            } = item
            {
                let mut id = std::collections::hash_map::DefaultHasher::new();
                font.data.data().hash(&mut id);
                println!(
                    "inline-text {case:?} {glyphs:?} {:?} {} {font_size:?} {color:?}",
                    id.finish(),
                    font.index
                );
            }
        }
    }
}
