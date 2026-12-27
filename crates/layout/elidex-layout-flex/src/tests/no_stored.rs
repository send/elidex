//! A baseline is in the answer to a request of the same call, or worked out from sizes: the crate
//! reads no layout output of an item.

use super::*;

/// The production files. [`every_file_is_searched`] compares them with the modules of the crate.
const FILES: [(&str, &str); 9] = [
    ("lib", include_str!("../lib.rs")),
    ("algo", include_str!("../algo.rs")),
    ("align", include_str!("../align.rs")),
    ("baseline", include_str!("../baseline.rs")),
    ("flexible_lengths", include_str!("../flexible_lengths.rs")),
    ("fragment", include_str!("../fragment.rs")),
    ("helpers", include_str!("../helpers.rs")),
    ("main_size", include_str!("../main_size.rs")),
    ("rounds", include_str!("../rounds.rs")),
];

/// The lines that read a layout output: a call of `output`, `output_mut` or `take_output`, with or
/// without a type argument, or a borrowed `LayoutBox`, the way to ask the world for the component.
fn reads(source: &str) -> Vec<&str> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let calls = |line: &str| {
        ["output", "output_mut", "take_output"].iter().any(|name| {
            line.match_indices(name).any(|(at, _)| {
                let after = line[at + name.len()..].trim_start();
                !line[..at].ends_with(is_word)
                    && (after.starts_with("::<") || after.starts_with('('))
            })
        })
    };
    let borrows = |line: &str| {
        line.split('&').skip(1).any(|rest| {
            let rest = rest.trim_start();
            let rest = rest.strip_prefix("mut ").unwrap_or(rest).trim_start();
            let end = rest.find(|c| !is_word(c) && c != ':');
            rest[..end.unwrap_or(rest.len())].rsplit("::").next() == Some("LayoutBox")
        })
    };
    source
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//") && (calls(line) || borrows(line)))
        .collect()
}

#[test]
fn no_layout_output_is_read() {
    for (name, source) in FILES {
        assert_eq!(reads(source), [""; 0], "{name}.rs");
    }
}

/// The control of the search.
#[test]
fn a_read_of_a_layout_output_is_found() {
    for line in [
        "dom.output::<LayoutBox>(first_item.entity).and_then(|lb| {",
        "if let Some(child_lb) = dom.output::<elidex_plugin::LayoutBox>(item.entity) {",
        "let lb: LayoutBox = dom.output(item.entity)?.clone();",
        "EcsDom::output_mut(dom, entity, placement);",
        "dom.take_output::<LayoutBox>(entity, placement);",
        "dom.world().get::<&LayoutBox>(entity)",
        "dom.world().query::<(Entity, &mut elidex_plugin::LayoutBox)>()",
    ] {
        assert_eq!(reads(line), [line]);
    }
    for line in [
        "dom.put_output(entity, lb.clone(), input.placement());",
        "let layout_box = elidex_layout_block::empty_container_box(",
        "let lb = LayoutBox {",
    ] {
        assert!(reads(line).is_empty(), "{line}");
    }
}

#[test]
fn every_file_is_searched() {
    let modules: Vec<_> = FILES[0]
        .1
        .lines()
        .filter_map(|line| line.strip_prefix("mod ")?.strip_suffix(';'))
        .filter(|&name| name != "tests")
        .collect();
    let searched: Vec<_> = FILES[1..].iter().map(|&(name, _)| name).collect();
    assert_eq!(modules, searched);
}

/// The second layout has another size of an item, and no baseline of the first.
#[test]
fn a_second_layout_uses_its_own_baselines() {
    let fonts = FontDatabase::new();
    let row = ComputedStyle {
        align_items: AlignItems::Baseline,
        ..flex_container()
    };
    let (mut dom, c, items) = make_flex_dom(row, &[flex_item(100., 20.), flex_item(100., 40.)]);
    for (height, tops, baseline) in [(20., [20., 0.], 40.), (70., [0., 30.], 70.)] {
        dom.world_mut()
            .insert_one(items[0], flex_item(100., height));
        let lb = do_layout_flex(&mut dom, c, 400., None, Point::ZERO, &fonts, 0, BLOCK_ONLY);
        let found = [items[0], items[1]].map(|item| get_lb(&dom, item).content.origin.y);
        assert_eq!((found, lb.first_baseline), (tops, Some(baseline)));
    }
}
