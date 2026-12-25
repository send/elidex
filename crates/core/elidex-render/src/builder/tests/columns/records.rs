//! What the records of layout do in painting and hit testing when they are old or missing, and
//! boxes that are broken in each other. All values are derived.

use super::*;
use elidex_ecs::{BoxFragment, InColumn};

impl Page {
    fn record(&mut self, name: &str, column: Option<u32>) {
        let entity = self.named(name);
        let _ = self.dom.world_mut().remove_one::<InColumn>(entity);
        if let Some(column) = column {
            let world = self.dom.world_mut();
            world.insert_one(entity, InColumn(column)).unwrap();
        }
    }

    fn has_record(&self, name: &str) -> bool {
        let world = self.dom.world();
        world.get::<&InColumn>(self.named(name)).is_ok()
    }
}

#[test]
fn a_record_that_fits_no_fragment() {
    let mut pages = Differences::default();
    let a = |name| atomic(name, "", Tree::new());
    let content = [
        text("1\n"),
        a("A"),
        text("\n1\n1\n1\n1\n"),
        a("B"),
        text("\n1\n1\n1"),
    ];
    let mut page = Page::laid_out(&filled(2), div("P", CLIPS, content.concat()));
    let before = [
        "no clip: P 0,0 200x100; P 200,0 200x100;",
        "in 0,0 200x100: t 0: 0 40 60 80;",
    ];
    let lines = "in 200,0 200x100: t 200: 0 40 60 80;";
    let want = [
        &before[..],
        &[
            lines,
            "in 0,0 200x100: A 0,20 20x20;",
            "in 200,0 200x100: B 200,20 20x20;",
        ],
    ];
    pages.laid_out("as recorded", &page, &want.concat());
    page.record("A", Some(9));
    page.record("B", None);
    let last = format!("{lines} A 0,20 20x20; B 200,20 20x20;");
    let want = [&before[..], &[&last]].concat();
    pages.laid_out("9 and none", &page, &want);
    pages.done();
}

#[test]
fn records_of_a_box_that_was_something_else() {
    let mut pages = Differences::default();
    // Once a block, now in a `span`: the layout of the run takes the old record away.
    let word = || div("D", "position:relative", text("123"));
    let broken = [span("S", "", word()), text("\n"), lines(7)].concat();
    let whole = [span("S", "", word()), blocks(9)].concat();
    for (name, content) in [("in a run that breaks", broken), ("in a whole run", whole)] {
        let css = "overflow:hidden;opacity:0.5";
        let mut page = Page::laid_out(&filled(2), div("C", css, content));
        let want = report(&page.paint());
        page.record("D", Some(9));
        page.lay_out();
        assert!(!page.has_record("D"));
        let want: Vec<_> = want.iter().map(String::as_str).collect();
        pages.laid_out(name, &page, &want);
    }

    // Once an atomic of a run that breaks, now a block between two runs.
    let atomic = atomic("X", "", Tree::new());
    let content = [text("1\n1"), atomic, lines(7)].concat();
    let mut page = Page::laid_out(&filled(2), div("C", CLIPS, content));
    assert!(page.has_record("X"));
    page.restyle("X", "display:block;height:20px");
    page.lay_out();
    assert!(!page.has_record("X"));
    let want = [
        "no clip: C 0,0 200x100; C 200,0 200x100;",
        // Blocks are painted before inline content (CSS 2 Appendix E).
        "in 200,0 200x100: X 200,40 200x20; t 200: 0 20;",
        "in 0,0 200x100: t 0: 60 80;",
        "in 200,0 200x100: t 200: 0 20 40 60 80;",
    ];
    pages.laid_out("a block", &page, &want);

    // Layout drops a fixed box in a float: it has no box.
    let fixed = div("N", "position:fixed;left:0;top:0", Tree::new());
    let float = div(
        "L",
        "float:left;position:relative;width:30px;height:20px",
        fixed,
    );
    let content = div("P", TURNED, [float, lines(10)].concat());
    let page = Page::laid_out(&filled(2), content);
    let painted = page.paint();
    let count = |what: &str| painted.iter().filter(|item| item.what == what).count();
    assert_eq!(["P", "L", "t", "N"].map(count), [2, 1, 10, 0]);
    let name = "a fixed box in a float";
    pages.check(name, &page.wrong_hits(&painted), &[]);
    pages.done();
}

/// More columns than there can be.
#[test]
fn lines_past_the_last_column() {
    let atomic = atomic("A", "position:relative", Tree::new());
    let content = [lines(1004), text("\n"), atomic, text("\n"), lines(5)].concat();
    let columns = |height: u32| columns(2, &format!("column-fill:auto;height:{height}px"));
    let mut pages = Differences::default();
    // One line may stay alone in a column.
    let css = format!("{IN_FRONT};orphans:1;widows:1");
    let mut page = Page::laid_out(&columns(40), div("P", &css, content));
    for (height, count, column) in [(40, 1009, 502.0), (20, 1000, 999.0)] {
        page.restyle("M", &columns(height));
        page.lay_out();
        let painted = page.paint();
        let lines = painted.iter().filter(|item| item.what == "t");
        let mut places: Vec<_> = lines.map(|item| rect(item.rect)).collect();
        let emitted = places.len();
        places.sort();
        places.dedup();
        let atomics: Vec<_> = painted.iter().filter(|item| item.what == "A").collect();
        let clips: Vec<_> = atomics
            .iter()
            .map(|item| item.clip.unwrap().origin.x)
            .collect();
        let got = format!(
            "{emitted} lines at {} places; A under {clips:?}",
            places.len()
        );
        let want = format!(
            "{count} lines at {count} places; A under [{:?}]",
            column * 200.0
        );
        pages.check(&format!("{height}"), &[got], &[&want]);
    }
    pages.done();
}

/// Three boxes in each other, each broken over the same columns. Layout does not record that
/// yet, so the test does.
#[test]
fn boxes_that_are_broken_in_each_other() {
    let css = "position:absolute;width:20px;height:20px";
    let inner = [blocks(15), div("A", css, Tree::new())].concat();
    let turned_clip = format!("{TURNED};{CLIPS}");
    let content = div(
        "C",
        &turned_clip,
        div("V", "", div("W", "width:100px;overflow:hidden", inner)),
    );
    let mut page = Page::laid_out(&filled(3), content);
    let [container, absolute] = ["M", "A"].map(|name| page.named(name));
    let broken = ["C", "V", "W"].map(|name| page.named(name));
    let place = |page: &mut Page, entity, x: f32, y: f32| {
        let mut layout_box = LayoutBox::clone(&page.dom.world().get::<&LayoutBox>(entity).unwrap());
        layout_box.content.origin = Point::new(x, y);
        assert!(page.dom.put_output(
            entity,
            layout_box.clone(),
            elidex_ecs::Placement::Definitive
        ));
        layout_box
    };
    for column in 0..3_u8 {
        for entity in broken {
            let layout_box = place(&mut page, entity, f32::from(column) * 200.0, 0.0);
            let fragment = BoxFragment::from(&layout_box);
            let store = page.dom.fragment_tree_mut();
            store.push_box(entity, container, column.into(), fragment, true);
        }
    }
    let nodes = page.nodes.iter().filter(|node| node.0 == "b");
    let blocks: Vec<_> = nodes.map(|node| node.1).collect();
    for (index, &entity) in (0_u8..).zip(&blocks) {
        let (column, row) = (index / 5, index % 5);
        place(
            &mut page,
            entity,
            f32::from(column) * 200.0,
            f32::from(row) * 20.0,
        );
        let world = page.dom.world_mut();
        world.insert_one(entity, InColumn(column.into())).unwrap();
    }
    // `A` is in `W`, but `C` contains it: it is turned by `C`, and not under the clip of `W`.
    place(&mut page, absolute, 400.0, 0.0);

    let mut pages = Differences::default();
    let want = [
        "no clip: C 0,0 200x100; C 200,0 200x100; C 400,0 200x100;",
        "in 0,0 200x100: V 0,0 200x100;",
        "in 200,0 200x100: V 200,0 200x100;",
        "in 400,0 200x100: V 400,0 200x100;",
        "in 0,0 200x100: W 100,0 100x100;",
        "in 200,0 200x100: W 300,0 100x100;",
        "in 400,0 200x100: W 500,0 100x100;",
        "in 100,0 100x100: b 100: 80 60 40 20 0;",
        "in 300,0 100x100: b 300: 80 60 40 20 0;",
        "in 500,0 100x100: b 500: 80 60 40 20 0;",
        "in 400,0 200x100: A 580,80 20x20;",
    ];
    pages.laid_out("nested", &page, &want);
    pages.done();
}
