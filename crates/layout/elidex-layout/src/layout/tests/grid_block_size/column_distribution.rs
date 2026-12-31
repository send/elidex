use super::*;

/// CSS Grid 2 §12.5.1. Absolutely positioned children expose track widths
/// without contributing to the sizes of the tracks.
#[test]
fn grid_column_distribution() {
    for (case, source, expected) in [
        (
            "limits",
            concat!(
                "~display:grid;position:relative;width:100px;",
                "grid-template-columns:repeat(2,minmax(0,max-content))",
                "{~width:10px}",
                "{~width:10px}",
                "{~width:100px;grid-column:span 2}",
                "{ABS;grid-column:1/2}",
                "{ABS;grid-column:2/3}",
            ),
            &[50., 50.][..],
        ),
        (
            "other",
            concat!(
                "~display:grid;position:relative;width:100px;",
                "grid-template-columns:minmax(auto,20px) minmax(0,100px)",
                "{~width:100px;grid-column:span 2}",
                "{ABS;grid-column:1/2}",
                "{ABS;grid-column:2/3}",
            ),
            &[20., 80.],
        ),
        (
            "fit",
            concat!(
                "~display:grid;position:relative;width:100px;",
                "grid-template-columns:fit-content(20px) auto",
                "{~width:100px;grid-column:span 2}",
                "{ABS;grid-column:1/2}",
                "{ABS;grid-column:2/3}",
            ),
            &[20., 80.],
        ),
        (
            "limited",
            concat!(
                "display:inline-grid;",
                "grid-template-columns:repeat(2,minmax(auto,30px))",
                "{~min-width:0;grid-column:span 2",
                "{~width:100px}}",
            ),
            &[60.],
        ),
        (
            "zero",
            concat!(
                "~display:grid;position:relative;width:90px;",
                "grid-template-columns:auto auto auto",
                "{~width:10px;grid-column:1/3}",
                "{~width:90px;grid-column:1/4}",
                "{ABS;grid-column:1/2}",
                "{ABS;grid-column:2/3}",
                "{ABS;grid-column:3/4}",
            ),
            &[5., 5., 80.],
        ),
    ] {
        let (mut page, shown) = build(source);
        layout_tree(&mut page.dom, VIEWPORT, &FontDatabase::new());
        let widths: Vec<_> = shown
            .iter()
            .map(|&e| get_layout(&page.dom, e).border_box().size.width)
            .collect();
        assert_eq!(widths, expected, "{case}");
    }
}

/// CSS Grid 2 §6.6, §7.2.3.2 and §12.1 step 1. The specified
/// 50px beats the transferred 20px. Only auto-fit collapses the
/// three empty rows, leaving 60px between the occupied rows.
#[test]
fn grid_column_image_basis() {
    for (case, source, w, h, expected) in [
        (
            "cyclic",
            concat!(
                "~display:grid;position:relative;width:20px;",
                "grid-template-columns:auto",
                "{height:10px;width:calc(50% + 50px)}",
                "{ABS;grid-column:1/2}",
            ),
            40,
            20,
            50.,
        ),
        (
            "fit-rows",
            concat!(
                "~display:grid;position:relative;width:200px;height:100px;",
                "justify-content:start;align-content:space-between;",
                "grid-template-rows:repeat(auto-fit,20px)",
                "{height:100%;grid-row:1/3}",
                "{ABS;grid-column:1/2}",
            ),
            20,
            20,
            100.,
        ),
        (
            "fill-rows",
            concat!(
                "~display:grid;position:relative;width:200px;height:100px;",
                "justify-content:start;align-content:space-between;",
                "grid-template-rows:repeat(auto-fill,20px)",
                "{height:100%;grid-row:1/3}",
                "{ABS;grid-column:1/2}",
            ),
            20,
            20,
            40.,
        ),
    ] {
        let (mut page, shown) = build(source);
        page.dom.set_image_fixture(
            shown[0],
            Some(elidex_ecs::ImageData {
                width: w,
                height: h,
                pixels: vec![0; usize::try_from(4 * w * h).unwrap()].into(),
            }),
        );
        layout_tree(&mut page.dom, VIEWPORT, &FontDatabase::new());
        let width = get_layout(&page.dom, shown[1]).border_box().size.width;
        assert_eq!(width, expected, "{case}");
    }
}

/// CSS Sizing 3 §5.2.1 rules 2–3 and CSS Grid 2 §§6.6, 12.5–12.6.
/// The cyclic percentage resolves against zero for the minimum. A 10px
/// minimum on the other axis still transfers through the 2:1 ratio.
#[test]
fn grid_column_orthogonal_image() {
    for (case, style, expected) in [
        (
            "orthogonal",
            "writing-mode:vertical-rl;width:100%;height:10px",
            10.,
        ),
        ("parallel", "width:100%;height:10px", 10.),
        (
            "minimum",
            "writing-mode:vertical-rl;width:100%;min-height:10px",
            20.,
        ),
        (
            "maximum",
            "writing-mode:vertical-rl;max-width:100%;height:10px",
            10.,
        ),
    ] {
        let source = format!("~display:grid;position:relative;width:10px;grid-template-columns:auto{{{style}}}{{ABS;grid-column:1/2}}");
        let (mut page, shown) = build(&source);
        page.dom.set_image_fixture(
            shown[0],
            Some(elidex_ecs::ImageData {
                width: 40,
                height: 20,
                pixels: vec![0; 3200].into(),
            }),
        );
        layout_tree(&mut page.dom, VIEWPORT, &FontDatabase::new());
        let width = get_layout(&page.dom, shown[1]).border_box().size.width;
        assert_eq!(width, expected, "{case}");
    }
}
