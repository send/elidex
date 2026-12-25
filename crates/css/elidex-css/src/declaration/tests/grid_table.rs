use super::*;

// --- Grid ---

#[test]
fn parse_grid_template_columns_px_fr() {
    let decls = parse_single("grid-template-columns", "100px 200px 1fr");
    assert_eq!(decls.len(), 1);
    assert_eq!(decls[0].property, "grid-template-columns");
    assert_eq!(
        decls[0].value,
        CssValue::SpaceList(vec![
            CssValue::Length(100.0, LengthUnit::Px),
            CssValue::Length(200.0, LengthUnit::Px),
            CssValue::Length(1.0, LengthUnit::Fr),
        ])
    );
}

#[test]
fn parse_grid_template_rows_minmax_auto() {
    let decls = parse_single("grid-template-rows", "minmax(100px, 1fr) auto");
    assert_eq!(decls.len(), 1);
    assert_eq!(
        decls[0].value,
        CssValue::SpaceList(vec![
            CssValue::GridMinMax(Box::new([
                CssValue::Length(100.0, LengthUnit::Px),
                CssValue::Length(1.0, LengthUnit::Fr)
            ])),
            CssValue::Auto,
        ])
    );
}

#[test]
fn parse_grid_template_columns_repeat() {
    let decls = parse_single("grid-template-columns", "repeat(3, 1fr)");
    assert_eq!(decls.len(), 1);
    assert_eq!(
        decls[0].value,
        CssValue::SpaceList(vec![
            CssValue::Length(1.0, LengthUnit::Fr),
            CssValue::Length(1.0, LengthUnit::Fr),
            CssValue::Length(1.0, LengthUnit::Fr),
        ])
    );
}

#[test]
fn parse_grid_template_columns_fr_units() {
    let decls = parse_single("grid-template-columns", "1fr 2fr");
    assert_eq!(decls.len(), 1);
    assert_eq!(
        decls[0].value,
        CssValue::SpaceList(vec![
            CssValue::Length(1.0, LengthUnit::Fr),
            CssValue::Length(2.0, LengthUnit::Fr),
        ])
    );
}

#[test]
fn parse_grid_column_start_span() {
    let decls = parse_single("grid-column-start", "span 2");
    assert_eq!(decls.len(), 1);
    assert_eq!(
        decls[0].value,
        CssValue::List(vec![
            CssValue::Keyword("span".into()),
            CssValue::Number(2.0),
        ])
    );
}

#[test]
fn parse_grid_column_shorthand() {
    let decls = parse_single("grid-column", "1 / 3");
    assert_eq!(decls.len(), 2);
    assert_eq!(decls[0].property, "grid-column-start");
    assert_eq!(decls[0].value, CssValue::Number(1.0));
    assert_eq!(decls[1].property, "grid-column-end");
    assert_eq!(decls[1].value, CssValue::Number(3.0));
}

#[test]
fn parse_grid_area_shorthand() {
    let decls = parse_single("grid-area", "1 / 2 / 3 / 4");
    assert_eq!(decls.len(), 4);
    assert_eq!(decls[0].property, "grid-row-start");
    assert_eq!(decls[0].value, CssValue::Number(1.0));
    assert_eq!(decls[1].property, "grid-column-start");
    assert_eq!(decls[1].value, CssValue::Number(2.0));
    assert_eq!(decls[2].property, "grid-row-end");
    assert_eq!(decls[2].value, CssValue::Number(3.0));
    assert_eq!(decls[3].property, "grid-column-end");
    assert_eq!(decls[3].value, CssValue::Number(4.0));
}

#[test]
fn parse_grid_column_inherit() {
    let decls = parse_single("grid-column", "inherit");
    assert_eq!(decls.len(), 2);
    assert_eq!(decls[0].property, "grid-column-start");
    assert_eq!(decls[0].value, CssValue::Inherit);
    assert_eq!(decls[1].property, "grid-column-end");
    assert_eq!(decls[1].value, CssValue::Inherit);
}

// --- Table: display variants ---

#[test]
fn parse_display_table_variants() {
    for kw in [
        "table",
        "inline-table",
        "table-caption",
        "table-row",
        "table-cell",
        "table-row-group",
        "table-header-group",
        "table-footer-group",
        "table-column",
        "table-column-group",
    ] {
        let decls = parse_single("display", kw);
        assert_eq!(decls.len(), 1, "display: {kw}");
        assert_eq!(
            decls[0].value,
            CssValue::Keyword(kw.into()),
            "display: {kw}"
        );
    }
}

// --- Table: border-spacing ---

#[test]
fn parse_border_spacing_one_value() {
    let decls = parse_single("border-spacing", "2px");
    assert_eq!(decls.len(), 2);
    assert_eq!(decls[0].property, "border-spacing-h");
    assert_eq!(decls[0].value, CssValue::Length(2.0, LengthUnit::Px));
    assert_eq!(decls[1].property, "border-spacing-v");
    assert_eq!(decls[1].value, CssValue::Length(2.0, LengthUnit::Px));
}

#[test]
fn parse_border_spacing_two_values() {
    let decls = parse_single("border-spacing", "2px 4px");
    assert_eq!(decls.len(), 2);
    assert_eq!(decls[0].property, "border-spacing-h");
    assert_eq!(decls[0].value, CssValue::Length(2.0, LengthUnit::Px));
    assert_eq!(decls[1].property, "border-spacing-v");
    assert_eq!(decls[1].value, CssValue::Length(4.0, LengthUnit::Px));
}

#[test]
fn parse_border_spacing_inherit() {
    let decls = parse_single("border-spacing", "inherit");
    assert_eq!(decls.len(), 2);
    assert_eq!(decls[0].property, "border-spacing-h");
    assert_eq!(decls[0].value, CssValue::Inherit);
    assert_eq!(decls[1].property, "border-spacing-v");
    assert_eq!(decls[1].value, CssValue::Inherit);
}

#[test]
fn implicit_track_patterns_round_trip_in_both_grid_axes() {
    let sizes = "minmax(100px, auto) fit-content(25%) 2fr";
    for (axis, grid) in [
        ("grid-auto-rows", format!("auto-flow {sizes} / 1fr")),
        ("grid-auto-columns", format!("1fr / auto-flow {sizes}")),
    ] {
        let parsed = parse_value_for_property(axis, sizes, None).unwrap();
        let stored = serialize_declaration_value_for_storage(axis, &parsed[0].value, None);
        assert_eq!(stored, sizes);
        let expanded = parse_value_for_property("grid", &grid, None).unwrap();
        assert_eq!(
            expanded.iter().find(|d| d.property == axis).unwrap().value,
            parsed[0].value
        );
        for invalid in [
            "minmax(1fr, auto)",
            "fit-content(-1px)",
            "fit-content(2fr)",
            "10px, 20px",
            "10px bogus",
            "repeat(2, 1fr)",
        ] {
            assert!(
                parse_value_for_property(axis, invalid, None).is_none(),
                "{invalid}"
            );
        }
    }
}

#[test]
fn grid_names_in_area_strings_can_be_keywords() {
    for name in ["revert", "revert-layer", "auto", "span", "initial"] {
        let row = format!(r#""{name}""#);
        let areas = parse_single("grid-template-areas", &row);
        assert_eq!(areas.len(), 1, "{name}");
        for property in ["grid-template", "grid"] {
            let expanded = parse_single(property, &format!("{row} 20px / 100px"));
            assert!(expanded.contains(&areas[0]), "{property}: {row}");
        }
        assert!(parse_single("grid-template-columns", &format!("[{name}] 100px")).is_empty());
    }
}
