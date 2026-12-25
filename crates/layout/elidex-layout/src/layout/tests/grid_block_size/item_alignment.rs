//! Item positions with orthogonal writing modes, CSS Align 3 §§4.1–4.2,
//! Flexbox 1 §§5.2, 8.3 and Grid 2 §§11.3–11.4.
use super::*;

// Physical start coordinates of a 40px square within a 100px square.
#[test]
fn orthogonal_item_alignment_matrix() {
    let fonts = FontDatabase::new();
    let at = |css: &str| {
        let (mut page, nodes) = build(css);
        layout_tree(&mut page.dom, VIEWPORT, &fonts);
        let origin = get_layout(&page.dom, nodes[0]).content.origin;
        let child = get_layout(&page.dom, nodes[1]).content.origin;
        (child.x - origin.x, child.y - origin.y)
    };
    for (mode, dir, start, child_mode, own) in [
        ("horizontal-tb", "ltr", (0., 0.), "vertical-rl", (60., 60.)),
        ("horizontal-tb", "rtl", (60., 0.), "vertical-lr", (0., 60.)),
        ("vertical-rl", "rtl", (60., 60.), "horizontal-tb", (60., 0.)),
        ("vertical-lr", "ltr", (0., 0.), "horizontal-tb", (60., 0.)),
        ("vertical-rl", "ltr", (60., 0.), "horizontal-tb", (60., 0.)),
        ("vertical-lr", "rtl", (0., 60.), "horizontal-tb", (60., 0.)),
    ] {
        let box_css = format!("width:100px;height:100px;writing-mode:{mode};direction:{dir}");
        let child = format!("width:40px;height:40px;writing-mode:{child_mode};direction:rtl");
        let end = (60. - start.0, 60. - start.1);
        let own_end = (60. - own.0, 60. - own.1);
        for (value, grid) in [
            ("normal", start),
            ("stretch", start),
            ("start", start),
            ("end", end),
            ("flow-start", start),
            ("flow-end", end),
            ("flex-start", start),
            ("flex-end", end),
            ("center", (30., 30.)),
            ("self-start", own),
            ("self-end", own_end),
            ("baseline", own),
            ("last baseline", own_end),
        ] {
            for (parent, item) in [(value, "auto"), ("center", value)] {
                let css = format!("display:grid;{box_css};grid-template:100px / 100px;align-items:{parent};justify-items:{parent}{{{child};align-self:{item};justify-self:{item}}}");
                assert_eq!(at(&css), grid, "{css}");
                for direction in ["row", "column"] {
                    let horizontal = (mode == "horizontal-tb") == (direction == "row");
                    let cross = |p: (f32, f32)| if horizontal { p.1 } else { p.0 };
                    for wrap in ["wrap", "wrap-reverse"] {
                        let css = format!("display:flex;{box_css};flex-direction:{direction};flex-wrap:{wrap};align-items:{parent}{{{child};align-self:{item};justify-self:end}}");
                        let expected = match value {
                            "baseline" if horizontal => {
                                if wrap == "wrap-reverse" {
                                    60. - cross(start)
                                } else {
                                    cross(start)
                                }
                            }
                            "normal" | "stretch" | "flex-start" | "flow-start" | "flex-end"
                            | "flow-end"
                                if wrap == "wrap-reverse" =>
                            {
                                60. - cross(grid)
                            }
                            _ => cross(grid),
                        };
                        assert_eq!(cross(at(&css)), expected, "{css}");
                    }
                }
            }
        }
    }
}
