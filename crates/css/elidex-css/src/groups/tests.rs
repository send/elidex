use super::{Child, GroupId};
use crate::{parse_stylesheet, serialize_stylesheet, Origin, RuleEditError, Stylesheet};

fn parse(css: &str) -> Stylesheet {
    parse_stylesheet(css, Origin::Author)
}

fn group(sheet: &Stylesheet, n: usize) -> u64 {
    sheet.tree.groups[n].rule_id
}

fn check_tree(sheet: &Stylesheet) {
    fn visit(sheet: &Stylesheet, list: &[Child], parent: Option<GroupId>, next: &mut [usize; 4]) {
        for child in list {
            match *child {
                Child::Style(i) => {
                    assert_eq!(i, next[0]);
                    assert_eq!(sheet.rules[i].source_order as usize, i);
                    assert_eq!(sheet.rules[i].parent, parent);
                    next[0] += 1;
                }
                Child::Page(i) => {
                    assert_eq!(i, next[1]);
                    assert_eq!(sheet.page_rules[i].parent, parent);
                    next[1] += 1;
                }
                Child::Keyframes(i) => {
                    assert_eq!(i, next[2]);
                    assert_eq!(sheet.keyframes_raw[i].parent, parent);
                    next[2] += 1;
                }
                Child::Group(id) => {
                    assert_eq!(id.0, next[3]);
                    next[3] += 1;
                    let g = sheet.tree.group(id);
                    assert_eq!(g.parent, parent);
                    visit(sheet, &g.children, Some(id), next);
                }
            }
        }
    }
    let mut next = [0; 4];
    visit(sheet, &sheet.tree.roots, None, &mut next);
    assert_eq!(
        next,
        [
            sheet.rules.len(),
            sheet.page_rules.len(),
            sheet.keyframes_raw.len(),
            sheet.tree.groups.len()
        ]
    );
    let mut ids = std::collections::HashSet::new();
    for id in sheet
        .rules
        .iter()
        .map(|r| r.rule_id)
        .chain(sheet.tree.groups.iter().map(|g| g.rule_id))
    {
        assert!(ids.insert(id));
    }
}

fn check_winners(sheet: &Stylesheet, selectors: &[&str], color: &str, opacity: &str) {
    let text = serialize_stylesheet(sheet);
    let again = parse(&text);
    assert_eq!(serialize_stylesheet(&again), text);
    for current in [sheet, &again] {
        check_tree(current);
        assert_eq!(
            current
                .rules
                .iter()
                .map(|r| r.selector_text.as_str())
                .collect::<Vec<_>>(),
            selectors
        );
        let winner = current.rules.iter().rev().find(|r| r.selector_text == "a");
        assert_eq!(winner.is_some(), !color.is_empty());
        if let Some(rule) = winner {
            assert!(rule.source_text.contains(color));
        }
        let k = current
            .keyframes_raw
            .iter()
            .rev()
            .find(|k| k.value.0 == "k")
            .unwrap();
        assert!(k.value.1.contains(opacity), "{text}");
    }
}

#[test]
fn grouping_edits_move_all_leaves_in_preorder() {
    let mut counter = 0;
    let mut sheet = crate::parser::parse_sheet(
        "@supports (display:grid){a{color:red}@page{size:A4}@keyframes k{to{opacity:0}} b{}}
        @media print{c{}@page{size:A5}@keyframes other{to{opacity:1}}}",
        Origin::Author,
        None,
        &mut counter,
    );
    let owner = Some(group(&sheet, 0));
    let other = group(&sheet, 1);
    let b = sheet.rules[1].rule_id;
    let added = "@media all{a{color:blue}@page{size:A3}@keyframes k{to{opacity:1}}}";
    sheet.insert_rule_at(owner, 1, added, &mut counter).unwrap();
    check_winners(&sheet, &["a", "a", "b", "c"], "blue", "opacity:1");
    assert!(sheet.page_rules[1].source.contains("A3"));
    assert_eq!(group(&sheet, 2), other);
    sheet.remove_rule_at(owner, 0).unwrap();
    check_winners(&sheet, &["a", "b", "c"], "blue", "opacity:1");
    let detached = sheet.remove_rule_at(owner, 0).unwrap();
    check_winners(&detached, &["a"], "blue", "opacity:1");
    check_winners(&sheet, &["b", "c"], "", "opacity:0");
    sheet.insert_rule_at(owner, 1, added, &mut counter).unwrap();
    check_winners(&sheet, &["b", "a", "c"], "blue", "opacity:1");
    assert_eq!(sheet.rules[0].rule_id, b);
    sheet
        .insert_rule_at(Some(other), 1, "@supports (unknown:x){d{}}", &mut counter)
        .unwrap();
    check_winners(&sheet, &["b", "a", "c", "d"], "blue", "opacity:1");
    assert!(serialize_stylesheet(&sheet).contains("@keyframes other{to{opacity:1}}\n@supports"));
}

#[test]
fn grouping_rejects_invalid_edits_without_changing_ids_or_source() {
    let mut counter = 0;
    let mut sheet =
        crate::parser::parse_sheet("@media screen{a{}}", Origin::Author, None, &mut counter);
    let owner = Some(group(&sheet, 0));
    let before = serialize_stylesheet(&sheet);
    let next = counter;
    assert_eq!(
        sheet.insert_rule_at(owner, 2, "?", &mut counter),
        Err(RuleEditError::IndexSize)
    );
    assert_eq!(
        sheet.remove_rule_at(owner, 1).unwrap_err(),
        RuleEditError::IndexSize
    );
    assert_eq!(
        sheet.insert_rule_at(Some(next), 0, "a{}", &mut counter),
        Err(RuleEditError::MissingParent)
    );
    for css in [
        "@supports (display:grid) and {}",
        "@media print{} b{}",
        "@page{}",
        "@keyframes k{}",
        "p{} q{}",
        "p{}\u{a0}",
        "@media all{}\u{a0}",
    ] {
        assert_eq!(
            sheet.insert_rule_at(owner, 0, css, &mut counter),
            Err(RuleEditError::Syntax),
            "{css}"
        );
    }
    let deep = "@media all{".repeat(32) + "b{}" + &"}".repeat(32);
    assert_eq!(
        sheet.insert_rule_at(owner, 0, &deep, &mut counter),
        Err(RuleEditError::Syntax)
    );
    assert_eq!(serialize_stylesheet(&sheet), before);
    assert_eq!(counter, next);
    sheet.insert_rule_at(None, 0, &deep, &mut counter).unwrap();
    check_tree(&sheet);
}

#[test]
fn grouping_public_text_does_not_replace_owner_source() {
    let sheet = parse("@media PRINT{@page{}@supports (display:grid){p{color:red;bad:0}}}");
    let public = sheet
        .rule_css_text(group(&sheet, 0), |r| {
            assert_eq!(r.declarations.len(), 1);
            "color: red;".to_string()
        })
        .unwrap();
    assert_eq!(
        public,
        "@media print {\n  @supports (display:grid) {\n    p { color: red; }\n  }\n}"
    );
    let source = serialize_stylesheet(&sheet);
    assert!(source.contains("@page{}"));
    assert!(source.contains("bad:0"));
}

#[test]
fn media_type_ending_in_non_ascii_space_stays_unknown_after_writeback() {
    let mut original = parse("@media print{a{}}");
    let id = group(&original, 0);
    let list = crate::media::parse_media_query_list(r"screen\A0 ");
    assert!(original.tree.replace_media(id, &list));
    let again = parse(&serialize_stylesheet(&original));
    for sheet in [&original, &again] {
        assert!(!sheet.tree.active(
            sheet.rules[0].parent,
            &crate::media::MediaEnvironment::default()
        ));
    }
}

#[test]
fn grouping_unfinished_media_operand_cannot_swallow_a_sibling() {
    for text in [
        "future(",
        "future('x",
        "future(/*x",
        "future(url(x",
        "future([x",
    ] {
        let mut list = crate::media::parse_media_query_list(text);
        list.0
            .extend(crate::media::parse_media_query_list("print").0);
        let mut original = parse("@media screen{a{}} b{}");
        let id = group(&original, 0);
        assert!(original.tree.replace_media(id, &list));
        let joined = serialize_stylesheet(&original);
        let sheet = parse(&joined);
        let super::Condition::Media(queries) = &sheet.tree.groups[0].condition else {
            panic!("expected media")
        };
        assert_eq!(queries.0.len(), 2, "{joined}");
        assert_eq!(sheet.rules.len(), 2, "{joined}");
        assert!(sheet.rules[1].parent.is_none());
    }
}

#[test]
fn edits_and_reparse_share_ids_across_detached_and_cloned_trees() {
    let mut counter = 0;
    let mut sheet = crate::parser::parse_sheet("@media all{}", Origin::Author, None, &mut counter);
    let owner = group(&sheet, 0);
    let mut detached = sheet.remove_rule_at(None, 0).unwrap();
    sheet.insert_rule_at(None, 0, "a{}", &mut counter).unwrap();
    detached
        .insert_rule_at(Some(owner), 0, "b{}", &mut counter)
        .unwrap();
    let mut copy = sheet.clone();
    sheet.insert_rule_at(None, 1, "c{}", &mut counter).unwrap();
    copy.insert_rule_at(None, 1, "d{}", &mut counter).unwrap();
    let fresh = crate::parser::parse_sheet(
        &serialize_stylesheet(&sheet),
        Origin::Author,
        None,
        &mut counter,
    );
    let ids = [
        owner,
        sheet.rules[0].rule_id,
        detached.rules[0].rule_id,
        sheet.rules[1].rule_id,
        copy.rules[1].rule_id,
        fresh.rules[0].rule_id,
        fresh.rules[1].rule_id,
    ];
    assert_eq!(
        ids.into_iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        ids.len()
    );
}

#[test]
fn direct_children_preserve_order_and_skip_unsupported_leaves() {
    use crate::RuleKind::{Media, Style, Supports};
    let sheet=parse("div{} @page{} @media print{p{} @supports (display:grid){}} @keyframes k{to{opacity:0}} span{}");
    let top = sheet.visible_rules(None).collect::<Vec<_>>();
    assert_eq!(
        top,
        [
            (sheet.rules[0].rule_id, Style),
            (group(&sheet, 0), Media),
            (sheet.rules[2].rule_id, Style)
        ]
    );
    let children = sheet.visible_rules(Some(top[1].0)).collect::<Vec<_>>();
    assert_eq!(
        children,
        [
            (sheet.rules[1].rule_id, Style),
            (group(&sheet, 1), Supports)
        ]
    );
    assert_eq!(sheet.parent_rule(children[0].0), Some(top[1]));
    assert_eq!(sheet.parent_rule(children[1].0), Some(top[1]));
    assert_eq!(sheet.visible_rules(Some(u64::MAX)).count(), 0);
}
