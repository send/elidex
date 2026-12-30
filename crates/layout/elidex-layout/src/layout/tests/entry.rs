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
