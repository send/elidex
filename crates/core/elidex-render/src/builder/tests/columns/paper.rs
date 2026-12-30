//! Broken boxes on paper: over pages, and over the columns of a container that is on one page.

use super::*;

impl Page {
    /// What is painted on each page, 400px wide without a margin.
    pub(super) fn printed(&mut self, height: f32) -> Vec<String> {
        elidex_style::resolve_styles(&mut self.dom, &[], VIEWPORT);
        let pages = elidex_style::page::fixture(400.0, height, 0.0, "");
        let lists = build_paged_display_lists_interleaved(&mut self.dom, &self.fonts, &pages);
        let mut out = Vec::new();
        for (number, list) in (1..).zip(&lists.pages) {
            out.push(format!("page {number}"));
            out.extend(report(&self.painted(list)));
        }
        out
    }
}

#[test]
fn boxes_on_paper() {
    let mut pages = Differences::default();
    let section = div("S", "", repeated(5, "height:40px"));
    let got = Page::new(&div("D", "", section)).printed(100.0);
    // Specified for pages 1 and 2: the blocks at 0 and 40. The one at 80 belongs only on the next
    // page (css-break-3 §2), but it is painted on both:
    // #11-paged-box-moved-to-next-page-also-painted-on-this-one.
    let two = "no clip: D 0,0 400x80; S 0,0 400x80; b 0: 0 40 80;";
    let last = "no clip: D 0,0 400x40; S 0,0 400x40; b 0: 0;";
    pages.check("20", &got, &["page 1", two, "page 2", two, "page 3", last]);
    let got = Page::new(&div("D", "height:600px", repeated(7, "height:50px"))).printed(320.0);
    let want = [
        "page 1",
        // Specified: the blocks at 0 to 250. The one at 300 belongs only on page 2, as above.
        "no clip: D 0,0 400x320; b 0: 0 50 100 150 200 250 300;",
        "page 2",
        "no clip: D 0,0 400x600; b 0: 0;",
    ];
    pages.check("39", &got, &want);

    // The multicol of the screen is a block on paper.
    let mut page = Page::laid_out(&filled(2), div("C", CLIPS, lines(10)));
    page.restyle("M", "");
    let want = [
        "page 1",
        "no clip: C 0,0 400x200;",
        "in 0,0 400x200: t 0: 0 20 40 60 80 100 120 140 160 180;",
    ];
    pages.check("21", &page.printed(320.0), &want);
    pages.done();
}

/// Derived: the same as on the screen.
#[test]
fn columns_on_paper() {
    let mut pages = Differences::default();
    let p = |css: &str| div("P", css, lines(10));
    let parts = "no clip: P 0,0 200x100; P 200,0 200x100;";
    let mut page = Page::new(&div("M", &filled(2), p(CLIPS)));
    let want = [
        "page 1",
        parts,
        "in 0,0 200x100: t 0: 0 20 40 60 80;",
        "in 200,0 200x100: t 200: 0 20 40 60 80;",
    ];
    pages.check("clipped", &page.printed(320.0), &want);
    let mut page = Page::new(&div("M", &filled(2), p(TURNED)));
    let want = format!("{parts} t 190: 80 60 40 20 0 390: 80 60 40 20 0;");
    pages.check("turned", &page.printed(320.0), &["page 1", &want]);
    // On the second page; the marker is beside the first part.
    let content = [
        div("A", "height:300px", Tree::new()),
        div(
            "M",
            &format!("{};break-before:page", filled(2)),
            p("display:list-item"),
        ),
    ];
    let mut page = Page::new(&content.concat());
    let want = [
        "page 1",
        "no clip: A 0,0 400x300;",
        "page 2",
        &format!(
            "no clip: marker -15: 0; P 0,0 200x100; P 200,0 200x100; {}",
            "t 0: 0 20 40 60 80 200: 0 20 40 60 80;"
        ),
    ];
    pages.check("second page", &page.printed(320.0), &want);
    pages.done();
}

/// Page 55, and with a containing block between two clips: the same as on the screen.
#[test]
fn clips_on_paper() {
    let mut pages = Differences::default();
    let outer = "width:100px;height:100px;overflow:hidden;opacity:0.5";
    let small = |css: &str| div("X", &format!("width:20px;height:20px;{css}"), Tree::new());
    let content = small("position:fixed;left:200px;top:5px");
    let mut page = Page::new(&div("M", outer, content));
    let want = ["page 1", "no clip: X 200,5 20x20;"];
    pages.check("fixed", &page.printed(320.0), &want);
    let inner = "width:40px;height:40px;overflow:hidden;opacity:0.5";
    let inner = div("I", inner, small("position:absolute;left:60px;top:5px"));
    let content = div("R", "position:relative;height:80px", inner);
    let mut page = Page::new(&div("M", outer, content));
    let want = [
        "page 1",
        "in 0,0 100x100: R 0,0 100x80; I 0,0 40x40; X 60,5 20x20;",
    ];
    pages.check("absolute", &page.printed(320.0), &want);
    pages.done();
}
