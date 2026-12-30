use super::*;

/// Rows in which the entries of two lists of positions would come in another order, or twice.
/// `collect_matching_rules` itself compares them with those of every rule.
#[test]
fn candidates_give_the_entries_of_every_rule() {
    let sheet = parse_stylesheet(
        ".a, #x {color: red} .miss, * {color: blue} :not(.miss) {width: 1px} \
         :is(.a) {height: 1px} .A {top: 1px} p.a.b, .a {left: 1px} .miss p {right: 1px}",
        Origin::Author,
    );
    let mut dom = EcsDom::new();
    let mut attrs = Attributes::default();
    attrs.set("id", "x");
    attrs.set("class", "b a a");
    let entity = elem_with_attrs(&mut dom, "p", attrs);
    let sheets = [&sheet];
    let mut entries = Vec::new();
    collect_matching_rules(
        &mut entries,
        entity,
        &dom,
        ElementSheets::document(&sheets),
        None,
        0,
        &test_env(),
    );
    let properties: Vec<_> = entries
        .iter()
        .map(|entry| entry.declaration.property.as_str())
        .collect();
    assert_eq!(properties, ["color", "color", "width", "height", "left"]);
}
