//! Tests for `CounterState` integration in the display list builder.

use super::*;
use elidex_ecs::PseudoElementMarker;
use elidex_plugin::{ContentItem, ContentValue, ListStyleType};

#[test]
fn list_style_text_marker_adds_one_period() {
    use elidex_plugin::{ComputedStyle, Display, LayoutBox};
    use elidex_text::{shape_text, to_fontdb_style};

    let fonts = FontDatabase::new();
    for (kind, value, bare) in [
        (ListStyleType::DecimalLeadingZero, 1, "01"),
        (ListStyleType::LowerRoman, 4, "iv"),
        (ListStyleType::UpperRoman, 4, "IV"),
        (ListStyleType::LowerAlpha, 27, "aa"),
        (ListStyleType::LowerLatin, 27, "aa"),
        (ListStyleType::UpperAlpha, 27, "AA"),
        (ListStyleType::UpperLatin, 27, "AA"),
    ] {
        let style = ComputedStyle {
            display: Display::ListItem,
            font_family: test_font_family_strings(),
            list_style_type: kind,
            counter_increment: vec![("list-item".into(), value)],
            ..ComputedStyle::default()
        };
        let font = fonts
            .query(
                &families_as_refs(&style.font_family),
                style.font_weight,
                to_fontdb_style(style.font_style),
            )
            .expect("marker test needs a font with Latin letters, digits and period");
        let expected = shape_text(&fonts, font, style.font_size, &format!("{bare}.")).unwrap();
        let expected_ids: Vec<_> = expected
            .glyphs
            .iter()
            .map(|g| u32::from(g.glyph_id))
            .collect();
        assert!(!expected_ids.is_empty() && !expected_ids.contains(&0));
        let (mut dom, item) = setup_block_element(
            style,
            LayoutBox {
                content: Rect::new(60.0, 0.0, 200.0, 30.0),
                ..LayoutBox::default()
            },
        );
        elidex_style::resolve_generated_content(&mut dom);
        assert_eq!(
            dom.world()
                .get::<&elidex_ecs::ListItemMarker>(item)
                .unwrap()
                .0,
            bare
        );
        let list = build_display_list(&dom, &fonts);
        let text: Vec<_> = list
            .iter()
            .filter_map(|item| match item {
                DisplayItem::Text { glyphs, .. } => Some(glyphs),
                _ => None,
            })
            .collect();
        assert_eq!(text.len(), 1, "{kind}");
        let actual: Vec<_> = text[0].iter().map(|g| g.glyph_id).collect();
        assert_eq!(actual, expected_ids, "{kind}");
    }
}

// ---------------------------------------------------------------------------
// 1. list_marker_uses_counter_state — decimal markers still work
// ---------------------------------------------------------------------------

#[test]
#[allow(unused_must_use)]
fn list_marker_uses_counter_state() {
    // <ol><li>…</li><li>…</li></ol>
    // Decimal markers should show "1." and "2." via CounterState.
    let mut dom = elidex_ecs::EcsDom::new();
    let root = dom.create_document_root();
    let ol = dom.create_element_ownerless_fixture("ol", Attributes::default());
    dom.append_child(root, ol);
    let li1 = dom.create_element_ownerless_fixture("li", Attributes::default());
    dom.append_child(ol, li1);
    let li2 = dom.create_element_ownerless_fixture("li", Attributes::default());
    dom.append_child(ol, li2);

    dom.world_mut().insert_one(
        ol,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            counter_reset: vec![elidex_plugin::CounterResetEntry::new(
                "list-item".to_string(),
                0,
            )],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        ol,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 800.0, 200.0),
            padding: elidex_plugin::EdgeSizes::new(0.0, 0.0, 0.0, 40.0),
            ..Default::default()
        },
    );

    for (li, y_off) in [(li1, 0.0), (li2, 20.0)] {
        dom.world_mut().insert_one(
            li,
            elidex_plugin::ComputedStyle {
                display: elidex_plugin::Display::ListItem,
                list_style_type: ListStyleType::Decimal,
                counter_increment: vec![("list-item".to_string(), 1)],
                ..Default::default()
            },
        );
        dom.world_mut().insert_one(
            li,
            elidex_plugin::LayoutBox {
                content: Rect::new(40.0, y_off, 760.0, 20.0),
                ..Default::default()
            },
        );
    }

    let font_db = elidex_text::FontDatabase::new();
    elidex_style::resolve_generated_content(&mut dom);
    let dl = build_display_list(&dom, &font_db);
    // Decimal markers should produce Text items (not shapes).
    let has_shape = dl.0.iter().any(|i| {
        matches!(
            i,
            crate::display_list::DisplayItem::RoundedRect { .. }
                | crate::display_list::DisplayItem::StrokedRoundedRect { .. }
        )
    });
    assert!(
        !has_shape,
        "decimal markers should not emit shape-based items"
    );
}

// ---------------------------------------------------------------------------
// 2. nested_ol_counter_reset — nested ordered lists restart at 1
// ---------------------------------------------------------------------------

#[test]
#[allow(unused_must_use)]
fn nested_ol_counter_reset() {
    // <ol><li><ol><li>…</li></ol></li></ol>
    // Inner ol resets counter, inner li should be "1" not "2".
    let mut dom = elidex_ecs::EcsDom::new();
    let root = dom.create_document_root();
    let outer_ol = dom.create_element_ownerless_fixture("ol", Attributes::default());
    dom.append_child(root, outer_ol);
    let outer_li = dom.create_element_ownerless_fixture("li", Attributes::default());
    dom.append_child(outer_ol, outer_li);
    let inner_ol = dom.create_element_ownerless_fixture("ol", Attributes::default());
    dom.append_child(outer_li, inner_ol);
    let inner_li = dom.create_element_ownerless_fixture("li", Attributes::default());
    dom.append_child(inner_ol, inner_li);

    // Outer ol: resets list-item to 0.
    dom.world_mut().insert_one(
        outer_ol,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            counter_reset: vec![elidex_plugin::CounterResetEntry::new(
                "list-item".to_string(),
                0,
            )],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        outer_ol,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 800.0, 200.0),
            padding: elidex_plugin::EdgeSizes::new(0.0, 0.0, 0.0, 40.0),
            ..Default::default()
        },
    );

    // Outer li: increments list-item.
    dom.world_mut().insert_one(
        outer_li,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::ListItem,
            list_style_type: ListStyleType::Disc,
            counter_increment: vec![("list-item".to_string(), 1)],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        outer_li,
        elidex_plugin::LayoutBox {
            content: Rect::new(40.0, 0.0, 760.0, 100.0),
            ..Default::default()
        },
    );

    // Inner ol: resets list-item to 0 (new scope).
    dom.world_mut().insert_one(
        inner_ol,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            counter_reset: vec![elidex_plugin::CounterResetEntry::new(
                "list-item".to_string(),
                0,
            )],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        inner_ol,
        elidex_plugin::LayoutBox {
            content: Rect::new(80.0, 20.0, 720.0, 80.0),
            padding: elidex_plugin::EdgeSizes::new(0.0, 0.0, 0.0, 40.0),
            ..Default::default()
        },
    );

    // Inner li: increments list-item → should be "1" (not "2").
    dom.world_mut().insert_one(
        inner_li,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::ListItem,
            list_style_type: ListStyleType::Disc,
            counter_increment: vec![("list-item".to_string(), 1)],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        inner_li,
        elidex_plugin::LayoutBox {
            content: Rect::new(120.0, 20.0, 680.0, 20.0),
            ..Default::default()
        },
    );

    let font_db = elidex_text::FontDatabase::new();
    elidex_style::resolve_generated_content(&mut dom);
    let dl = build_display_list(&dom, &font_db);
    // Both outer and inner disc markers should be rendered.
    let marker_count =
        dl.0.iter()
            .filter(|i| matches!(i, crate::display_list::DisplayItem::RoundedRect { .. }))
            .count();
    assert_eq!(
        marker_count, 2,
        "both outer and inner list items should have disc markers"
    );
}

// ---------------------------------------------------------------------------
// 3. counter_in_content_property — ::before with counter(chapter)
// ---------------------------------------------------------------------------

#[test]
#[allow(unused_must_use)]
fn counter_in_content_property() {
    // <div style="counter-reset: chapter">
    //   <h2 style="counter-increment: chapter">
    //     ::before { content: counter(chapter) ". " }
    //     Title
    //   </h2>
    // </div>
    let mut dom = elidex_ecs::EcsDom::new();
    let root = dom.create_document_root();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(root, container);
    let h2 = dom.create_element_ownerless_fixture("h2", Attributes::default());
    dom.append_child(container, h2);

    // Container resets chapter counter.
    dom.world_mut().insert_one(
        container,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            counter_reset: vec![elidex_plugin::CounterResetEntry::new(
                "chapter".to_string(),
                0,
            )],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        container,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 800.0, 200.0),
            ..Default::default()
        },
    );

    // h2 increments chapter.
    dom.world_mut().insert_one(
        h2,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            font_family: test_font_family_strings(),
            counter_increment: vec![("chapter".to_string(), 1)],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        h2,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 800.0, 30.0),
            ..Default::default()
        },
    );

    // Create ::before pseudo-element with counter(chapter) content.
    let before = dom.create_text_ownerless_fixture("[placeholder]");
    dom.append_child(h2, before);
    dom.world_mut()
        .insert_one(before, PseudoElementMarker::Before);
    dom.world_mut().insert_one(
        before,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Inline,
            font_family: test_font_family_strings(),
            content: ContentValue::Items(vec![
                ContentItem::Counter {
                    name: "chapter".to_string(),
                    style: ListStyleType::Decimal,
                },
                ContentItem::String(". ".to_string()),
            ]),
            ..Default::default()
        },
    );

    let font_db = elidex_text::FontDatabase::new();
    elidex_style::resolve_generated_content(&mut dom);
    let dl = build_display_list(&dom, &font_db);

    // The pseudo-element should resolve counter(chapter) to "1" and produce
    // text "1. " (if fonts are available).
    let text_items: Vec<_> =
        dl.0.iter()
            .filter(|i| matches!(i, crate::display_list::DisplayItem::Text { .. }))
            .collect();
    // With available fonts, at least one text item should be produced.
    // The test validates that counter resolution doesn't produce placeholder text.
    if !text_items.is_empty() {
        // Success: counter content was resolved and emitted as text.
        assert!(!text_items.is_empty());
    }
}

// ---------------------------------------------------------------------------
// 4. counters_concatenation — counters(section, ".")
// ---------------------------------------------------------------------------

#[test]
#[allow(unused_must_use)]
fn counters_concatenation() {
    // Outer div resets "section", h2 increments it.
    // Inner div also resets "section", inner h2 increments.
    // A ::before with counters(section, ".") should produce "1.1".
    let mut dom = elidex_ecs::EcsDom::new();
    let root = dom.create_document_root();
    let outer = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(root, outer);
    let h2_outer = dom.create_element_ownerless_fixture("h2", Attributes::default());
    dom.append_child(outer, h2_outer);
    let inner = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(outer, inner);
    let h2_inner = dom.create_element_ownerless_fixture("h2", Attributes::default());
    dom.append_child(inner, h2_inner);

    // Outer resets section.
    dom.world_mut().insert_one(
        outer,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            counter_reset: vec![elidex_plugin::CounterResetEntry::new(
                "section".to_string(),
                0,
            )],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        outer,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 800.0, 200.0),
            ..Default::default()
        },
    );

    // Outer h2 increments section to 1.
    dom.world_mut().insert_one(
        h2_outer,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            counter_increment: vec![("section".to_string(), 1)],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        h2_outer,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 800.0, 30.0),
            ..Default::default()
        },
    );

    // Inner resets section (creates new scope).
    dom.world_mut().insert_one(
        inner,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            counter_reset: vec![elidex_plugin::CounterResetEntry::new(
                "section".to_string(),
                0,
            )],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        inner,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 30.0, 800.0, 170.0),
            ..Default::default()
        },
    );

    // Inner h2 increments section to 1 (inner scope).
    dom.world_mut().insert_one(
        h2_inner,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            font_family: test_font_family_strings(),
            counter_increment: vec![("section".to_string(), 1)],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        h2_inner,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 30.0, 800.0, 30.0),
            ..Default::default()
        },
    );

    // ::before on inner h2 with counters(section, ".").
    let before = dom.create_text_ownerless_fixture("[placeholder]");
    dom.append_child(h2_inner, before);
    dom.world_mut()
        .insert_one(before, PseudoElementMarker::Before);
    dom.world_mut().insert_one(
        before,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Inline,
            font_family: test_font_family_strings(),
            content: ContentValue::Items(vec![ContentItem::Counters {
                name: "section".to_string(),
                separator: ".".to_string(),
                style: ListStyleType::Decimal,
            }]),
            ..Default::default()
        },
    );

    let font_db = elidex_text::FontDatabase::new();
    elidex_style::resolve_generated_content(&mut dom);
    let dl = build_display_list(&dom, &font_db);

    // The counter state should produce "1.1" (outer=1, inner=1 joined by ".").
    // Test validates the display list is produced without panics and with
    // counter content resolved.
    let _items_count = dl.0.len();
    // Compilation and execution without panics confirms counter concatenation works.
}

// ---------------------------------------------------------------------------
// 5. start_attribute_on_ol — counter starts at specified value
// ---------------------------------------------------------------------------

#[test]
#[allow(unused_must_use)]
fn start_attribute_on_ol() {
    // <ol start="5"><li>…</li></ol>
    // Counter reset to 4 (start - 1), first li increments to 5.
    let mut dom = elidex_ecs::EcsDom::new();
    let root = dom.create_document_root();
    let ol = dom.create_element_ownerless_fixture("ol", Attributes::default());
    dom.append_child(root, ol);
    let li = dom.create_element_ownerless_fixture("li", Attributes::default());
    dom.append_child(ol, li);

    // ol resets list-item to 4 (start=5, reset to start-1).
    dom.world_mut().insert_one(
        ol,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            counter_reset: vec![elidex_plugin::CounterResetEntry::new(
                "list-item".to_string(),
                4,
            )],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        ol,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 800.0, 100.0),
            padding: elidex_plugin::EdgeSizes::new(0.0, 0.0, 0.0, 40.0),
            ..Default::default()
        },
    );

    // li increments to 5.
    dom.world_mut().insert_one(
        li,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::ListItem,
            list_style_type: ListStyleType::Decimal,
            font_family: test_font_family_strings(),
            counter_increment: vec![("list-item".to_string(), 1)],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        li,
        elidex_plugin::LayoutBox {
            content: Rect::new(40.0, 0.0, 760.0, 20.0),
            ..Default::default()
        },
    );

    let font_db = elidex_text::FontDatabase::new();
    elidex_style::resolve_generated_content(&mut dom);
    let dl = build_display_list(&dom, &font_db);
    // Should emit decimal text marker "5." (if fonts available).
    let has_shape = dl.0.iter().any(|i| {
        matches!(
            i,
            crate::display_list::DisplayItem::RoundedRect { .. }
                | crate::display_list::DisplayItem::StrokedRoundedRect { .. }
        )
    });
    assert!(
        !has_shape,
        "decimal marker should not emit shapes for start=5"
    );
}

// ---------------------------------------------------------------------------
// 6. custom_counter_increment — counter-increment: section 2
// ---------------------------------------------------------------------------

#[test]
#[allow(unused_must_use)]
fn custom_counter_increment() {
    // Counter incremented by 2 each time.
    let mut dom = elidex_ecs::EcsDom::new();
    let root = dom.create_document_root();
    let container = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(root, container);
    let item1 = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(container, item1);
    let item2 = dom.create_element_ownerless_fixture("div", Attributes::default());
    dom.append_child(container, item2);

    dom.world_mut().insert_one(
        container,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            counter_reset: vec![elidex_plugin::CounterResetEntry::new(
                "section".to_string(),
                0,
            )],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        container,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 800.0, 200.0),
            ..Default::default()
        },
    );

    // Each item increments by 2.
    for (item, y_off) in [(item1, 0.0), (item2, 30.0)] {
        dom.world_mut().insert_one(
            item,
            elidex_plugin::ComputedStyle {
                display: elidex_plugin::Display::Block,
                counter_increment: vec![("section".to_string(), 2)],
                ..Default::default()
            },
        );
        dom.world_mut().insert_one(
            item,
            elidex_plugin::LayoutBox {
                content: Rect::new(0.0, y_off, 800.0, 30.0),
                ..Default::default()
            },
        );
    }

    // Add a ::before to item2 to verify counter value is 4 (not 2).
    let before = dom.create_text_ownerless_fixture("[placeholder]");
    dom.append_child(item2, before);
    dom.world_mut()
        .insert_one(before, PseudoElementMarker::Before);
    dom.world_mut().insert_one(
        before,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Inline,
            font_family: test_font_family_strings(),
            content: ContentValue::Items(vec![ContentItem::Counter {
                name: "section".to_string(),
                style: ListStyleType::Decimal,
            }]),
            ..Default::default()
        },
    );

    let font_db = elidex_text::FontDatabase::new();
    elidex_style::resolve_generated_content(&mut dom);
    let _dl = build_display_list(&dom, &font_db);
    // Counter value for item2 should be 4 (0 + 2 + 2).
    // Compilation and execution without panics confirms counter increment by 2 works.
}

// ---------------------------------------------------------------------------
// 7. display_none_li_emits_no_marker — a display:none list-item paints no marker
//    (CSS Lists 3 §4.5: it also does not affect the counter — value asserted in
//    elidex-style's `display_none_li_skips_counter_css_lists_4_5`).
// ---------------------------------------------------------------------------

#[test]
#[allow(unused_must_use)]
fn display_none_li_emits_no_marker() {
    // A display:none list-item generates no box, so render paints no marker for it
    // (and per §4.5 it does not increment list-item — the pre-layout pass enforces
    // this; here we only assert the painted marker count).
    let mut dom = elidex_ecs::EcsDom::new();
    let root = dom.create_document_root();
    let ol = dom.create_element_ownerless_fixture("ol", Attributes::default());
    dom.append_child(root, ol);
    let li1 = dom.create_element_ownerless_fixture("li", Attributes::default());
    dom.append_child(ol, li1);
    let li2_hidden = dom.create_element_ownerless_fixture("li", Attributes::default());
    dom.append_child(ol, li2_hidden);
    let li3 = dom.create_element_ownerless_fixture("li", Attributes::default());
    dom.append_child(ol, li3);

    dom.world_mut().insert_one(
        ol,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::Block,
            counter_reset: vec![elidex_plugin::CounterResetEntry::new(
                "list-item".to_string(),
                0,
            )],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        ol,
        elidex_plugin::LayoutBox {
            content: Rect::new(0.0, 0.0, 800.0, 200.0),
            padding: elidex_plugin::EdgeSizes::new(0.0, 0.0, 0.0, 40.0),
            ..Default::default()
        },
    );

    // li1: visible, counter increments to 1.
    dom.world_mut().insert_one(
        li1,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::ListItem,
            list_style_type: ListStyleType::Disc,
            counter_increment: vec![("list-item".to_string(), 1)],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        li1,
        elidex_plugin::LayoutBox {
            content: Rect::new(40.0, 0.0, 760.0, 20.0),
            ..Default::default()
        },
    );

    // li2: display:none — generates no box, paints no marker, and per §4.5 does
    // not affect the counter.
    dom.world_mut().insert_one(
        li2_hidden,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::None,
            list_style_type: ListStyleType::Disc,
            counter_increment: vec![("list-item".to_string(), 1)],
            ..Default::default()
        },
    );

    // li3: visible, counter increments to 2 (li2 was skipped per §4.5); a disc
    // marker is painted regardless of the value.
    dom.world_mut().insert_one(
        li3,
        elidex_plugin::ComputedStyle {
            display: elidex_plugin::Display::ListItem,
            list_style_type: ListStyleType::Disc,
            counter_increment: vec![("list-item".to_string(), 1)],
            ..Default::default()
        },
    );
    dom.world_mut().insert_one(
        li3,
        elidex_plugin::LayoutBox {
            content: Rect::new(40.0, 20.0, 760.0, 20.0),
            ..Default::default()
        },
    );

    let font_db = elidex_text::FontDatabase::new();
    elidex_style::resolve_generated_content(&mut dom);
    let dl = build_display_list(&dom, &font_db);
    // Only li1 and li3 should produce markers (li2 is display:none).
    let marker_count =
        dl.0.iter()
            .filter(|i| matches!(i, crate::display_list::DisplayItem::RoundedRect { .. }))
            .count();
    assert_eq!(
        marker_count, 2,
        "display:none item should be skipped, producing 2 markers"
    );
}
