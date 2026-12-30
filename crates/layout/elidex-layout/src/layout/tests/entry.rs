use super::table_fixup::Page;
use super::*;
use elidex_stack::test_seam::with_rendering_space;

fn nested(kind: Display, columns: bool) {
    let mut p = Page::new();
    let sibling = p.add(p.body, Display::Block);
    let mut parent = p.body;
    let mut first = None;
    for _ in 0..if columns { 1 } else { 4 } {
        parent = p.add(parent, kind);
        first.get_or_insert(parent);
        if columns {
            p.dom
                .world_mut()
                .get::<&mut ComputedStyle>(parent)
                .unwrap()
                .column_count = Some(2);
        }
        if kind == Display::Table {
            let row = p.add(parent, Display::TableRow);
            parent = p.add(row, Display::TableCell);
        }
    }
    let leaf = p.add(parent, Display::Block);
    p.layout();
    let document = p.dom.document_root().unwrap();
    assert!(p.dom.world().satisfies::<&LayoutBox>(leaf));
    let sibling_box = p.dom.world().get::<&LayoutBox>(sibling).unwrap().content;
    // Require the formatter itself to have produced its box: a stop
    // in the enclosing block before dispatch cannot satisfy the test.
    let first = first.unwrap();
    for n in 1..64 {
        with_rendering_space(n, 0, || p.layout());
        if p.dom.world().satisfies::<&LayoutBox>(sibling)
            && p.dom.world().satisfies::<&LayoutBox>(first)
            && !p.dom.world().satisfies::<&LayoutBox>(leaf)
        {
            assert!(partial_layout(&p.dom, document));
            assert!(p.dom.published_screen_generation().is_some());
            assert_eq!(
                p.dom.world().get::<&LayoutBox>(sibling).unwrap().content,
                sibling_box
            );
            p.layout();
            assert!(!partial_layout(&p.dom, document));
            assert!(p.dom.world().satisfies::<&LayoutBox>(leaf));
            return;
        }
    }
    panic!("no partial layout for {kind:?}");
}

#[test]
fn nested_formatters_leave_siblings_readable() {
    const CHILD: &str = "ELIDEX_FORMATTER_TEST_CHILD";
    if std::env::var_os(CHILD).is_some() {
        for kind in [Display::Block, Display::Flex, Display::Grid, Display::Table] {
            nested(kind, false);
        }
        nested(Display::Block, true);
        println!("formatter checks complete");
        return;
    }
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["nested_formatters_leave_siblings_readable", "--nocapture"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stdout).contains("formatter checks complete"));
}

#[test]
fn table_entry_stops_before_laying_out_a_cell() {
    let mut p = Page::new();
    let table = p.add(p.body, Display::Table);
    let row = p.add(table, Display::TableRow);
    let cell = p.add(row, Display::TableCell);
    p.layout();
    let fonts = FontDatabase::new();
    let containing = CssSize::width_only(200.);
    let input = LayoutInput {
        available_height_if_indefinite: None,
        basis: elidex_layout_block::PercentageBasis::horizontal(containing),
        item_context: elidex_layout_block::ItemContext::NormalFlow,
        assigned: elidex_layout_block::UsedAssignment::default(),
        containing,
        offset: Point::ZERO,
        font_db: &fonts,
        depth: 0,
        float_ctx: None,
        scroll_limits: elidex_layout_block::ScrollLimits::default(),
        viewport: None,
        fragmentainer: None,
        break_token: None,
        subgrid: None,
        layout_generation: 0,
        is_probe: false,
    };

    p.dom.begin_layout_pass();
    let stops = elidex_layout_block::limit::Stops::now();
    let cut = with_rendering_space(0, 0, || {
        elidex_layout_table::layout_table(&mut p.dom, table, &input, DISPATCH)
    });
    assert!(stops.short_of_space());
    assert_eq!(cut.layout_box.content, LayoutBox::default().content);
    assert!(p.dom.output::<LayoutBox>(cell).is_none());

    p.dom.begin_layout_pass();
    let _ = elidex_layout_table::layout_table(&mut p.dom, table, &input, DISPATCH);
    assert!(p.dom.output::<LayoutBox>(cell).is_some());
}
