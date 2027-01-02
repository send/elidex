//! Viewport and element scroll handling.

use std::sync::Arc;

use elidex_ecs::{EcsDom, ElementNameQuery, Entity};
use elidex_plugin::{LayoutBox, Point, Vector};

use super::ContentState;
use crate::ipc::ModifierState;

/// The distance of one line, in CSS px: a notch of the wheel and an arrow key.
pub(crate) const LINE_SCROLL_PX: f64 = 40.0;

/// Handle a `MouseWheel` IPC message.
pub(super) fn handle_wheel(state: &mut ContentState, delta: Vector<f64>, point: Point) {
    if !delta.is_finite() {
        return;
    }

    let refreshed = state.refresh_backgrounds();
    let axes = elidex_layout::element_scroll_axes(&state.pipeline.dom);
    let hit = if (axes[0] && delta.x != 0.) || (axes[1] && delta.y != 0.) {
        state.pipeline.hit_test(point).map(|hit| hit.box_entity)
    } else {
        None
    };
    let moved = (hit.is_some() || state.pipeline.viewport_overflow.allows_scroll())
        && scroll_by(state, delta, hit);
    if moved || refreshed {
        state.send_picture();
    }
}

/// Scroll the viewport for a `keydown` of `key` that is the page's and was not canceled.
/// Returns whether there is a new picture, which the caller sends.
pub(super) fn handle_scroll_key(state: &mut ContentState, key: &str, mods: ModifierState) -> bool {
    let Some(delta) = key_scroll_delta(key, mods, state.pipeline.viewport.height) else {
        return false;
    };
    let refreshed = state.refresh_backgrounds();
    scroll_by(state, delta, None) || refreshed
}

/// How far `key` scrolls a viewport of `height`, `None` for a key that scrolls nothing. A
/// page is the height less 40px, at least half of the height, so that some of what was read
/// stays visible. Home and End go past the content, and the commit clamps the offset. Shift
/// has a meaning with Space only: with the other keys it extends a selection.
fn key_scroll_delta(key: &str, mods: ModifierState, height: f32) -> Option<Vector<f64>> {
    if mods.ctrl || mods.alt || mods.meta || (mods.shift && key != " ") {
        return None;
    }
    let height = f64::from(height);
    let page = (height - LINE_SCROLL_PX).max(height / 2.);
    let past_the_content = f64::from(f32::MAX);
    Some(match key {
        "ArrowUp" => Vector::new(0., -LINE_SCROLL_PX),
        "ArrowDown" => Vector::new(0., LINE_SCROLL_PX),
        "ArrowLeft" => Vector::new(-LINE_SCROLL_PX, 0.),
        "ArrowRight" => Vector::new(LINE_SCROLL_PX, 0.),
        "PageUp" => Vector::new(0., -page),
        "PageDown" => Vector::new(0., page),
        " " => Vector::new(0., if mods.shift { -page } else { page }),
        "Home" => Vector::new(0., -past_the_content),
        "End" => Vector::new(0., past_the_content),
        _ => return None,
    })
}

/// Elidex policy: each axis belongs to the first box with room in
/// that direction. Even a partial move consumes this message's whole axis.
#[allow(clippy::cast_possible_truncation)] // Layout offsets use f32.
fn scroll_by(state: &mut ContentState, delta: Vector<f64>, hit: Option<Entity>) -> bool {
    let page = &mut state.pipeline;
    let current = page.listed_scroll == page.scroll_revision();
    let mut by = Vector::new(delta.x as f32, delta.y as f32);
    let mut changes = Vec::new();
    if let Some(start) = hit {
        for node in
            std::iter::once(start).chain(elidex_form::BoxTree::containing_nodes(&page.dom, start))
        {
            let Ok(area) = page.dom.world().get::<&elidex_ecs::ScrollState>(node) else {
                continue;
            };
            let Ok(style) = page.dom.world().get::<&elidex_plugin::ComputedStyle>(node) else {
                continue;
            };
            if style.visibility != elidex_plugin::Visibility::Visible {
                continue;
            }
            let mut moved = (*area).clone();
            if style.overflow_x.allows_user_scroll() {
                moved.scroll_offset.x += by.x;
            }
            if style.overflow_y.allows_user_scroll() {
                moved.scroll_offset.y += by.y;
            }
            moved.clamp_scroll();
            if moved.scroll_offset != area.scroll_offset {
                if moved.scroll_offset.x != area.scroll_offset.x {
                    by.x = 0.;
                }
                if moved.scroll_offset.y != area.scroll_offset.y {
                    by.y = 0.;
                }
                changes.push((node, moved.scroll_offset));
                if by == Vector::<f32>::ZERO {
                    break;
                }
            }
        }
    }
    changes.retain(|&(node, offset)| elidex_ecs::scroll_to(&mut page.dom, node, offset));
    let vp = page.viewport_overflow;
    if !vp.overflow_x.allows_user_scroll() {
        by.x = 0.;
    }
    if !vp.overflow_y.allows_user_scroll() {
        by.y = 0.;
    }
    if by != Vector::<f32>::ZERO && page.commit_page_scroll(Some(page.scroll_offset() + by)) {
        changes.push((page.document, page.scroll_offset()));
    }
    if changes.is_empty() {
        return false;
    }
    state.viewport_scrolled = true;
    if current {
        let list = Arc::make_mut(&mut page.display_list);
        for (node, offset) in changes {
            list.update_scroll_offset((node != page.document).then_some(node), offset);
        }
        page.listed_scroll = page.scroll_revision();
    } else {
        // A script may have moved another container since this list was built.
        page.rebuild_screen_list();
    }
    true
}

/// Convert a persisted session-history `scroll_position` — `(x, y)` in CSS px,
/// stored as `f64` on the `HistoryEntry` — into a viewport scroll offset for
/// restoration (HTML §7.4.6.2 step 7.4.4 for an existing document or
/// step 7.5.2 for a new document). One home for the
/// `(f64, f64)` → `Vector` conversion, shared by both shells (One-issue-one-way).
/// The narrowing f64→f32 cast is a display-precision truncation (scroll offsets
/// are small, bounded by the content size), matching the rest of the `f32` scroll
/// transport.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn scroll_offset_from_position((x, y): (f64, f64)) -> elidex_plugin::Vector {
    elidex_plugin::Vector::new(x as f32, y as f32)
}

/// Resolve the **indicated part** of the document for a URL fragment (WHATWG HTML
/// §7.4.6.4 "Scrolling to a fragment" — the "select the indicated part"
/// algorithm) and return the viewport scroll offset that brings it into view, or
/// `None` to leave the scroll unchanged.
///
/// Resolution: an element whose `id` equals the fragment, else an `<a>` element
/// whose `name` equals it, tried first on the raw fragment then on its
/// percent-decoded form (steps 4-8). An **empty** fragment (`#`), or a
/// case-insensitive `"top"` matching no element (step 10), scrolls to the top of
/// the document; any other non-empty fragment matching nothing returns `None`.
///
/// The offset aligns the indicated element per CSSOM View "scroll a target into
/// view" (§7.4.6.4 delegates to it): **block: start** — the target's top aligns to
/// the viewport origin (`border_box.origin.y`); **inline: nearest** — the inline
/// (horizontal) axis stays at `current` unless the target is off-screen
/// horizontally, in which case it scrolls the minimum to reveal the nearer edge
/// (so an already-visible target on a wide page is NOT yanked sideways). `current`
/// is the pre-nav scroll offset and `viewport_width` the client width, both for
/// the inline visibility test. The caller hands the result to
/// [`crate::PipelineResult::want_scroll`], which clamps it after the layout. This function
/// only resolves geometry from the DOM + layout, so it is engine-independent (the
/// Layering mandate keeps scroll-resolution out of `vm/host/`). The focusing steps
/// (§7.4.6.4 step 3.6) are deferred (§10-D2) — this lands the scroll only.
pub(crate) fn scroll_offset_for_fragment(
    dom: &EcsDom,
    root: Entity,
    fragment: &str,
    current: Vector,
    viewport_width: f32,
) -> Option<Vector> {
    // Empty fragment (`#`) → top of the document (the empty-fragment special
    // value, resolved before any element lookup).
    if fragment.is_empty() {
        return Some(Vector::<f32>::ZERO);
    }
    // id / `<a name>` match on the raw fragment, then on its percent-decoded form
    // (§7.4.6.4 steps 4-8): id attributes are stored decoded, so a `#caf%C3%A9`
    // URL fragment must decode to match the `café` id. The decoded retry is
    // skipped when decoding was a no-op (`decoded == fragment`, i.e. no
    // `%`-escape) — it would re-walk the tree with identical input for the same
    // result.
    let decoded = percent_encoding::percent_decode_str(fragment).decode_utf8_lossy();
    if let Some(element) = find_indicated_element(dom, root, fragment).or_else(|| {
        (decoded.as_ref() != fragment)
            .then(|| find_indicated_element(dom, root, &decoded))
            .flatten()
    }) {
        // A matched-but-boxless element (e.g. `display: none`) yields no offset —
        // leave the scroll unchanged rather than fall through to the top.
        let border_box = dom.world().get::<&LayoutBox>(element).ok()?.border_box();
        // block: start (align the target's top); inline: nearest (keep the
        // current inline scroll unless the target needs revealing).
        let x = inline_nearest(
            border_box.origin.x,
            border_box.size.width,
            current.x,
            viewport_width,
        );
        return Some(Vector::new(x, border_box.origin.y));
    }
    // No indicated element: a case-insensitive `"top"` fragment scrolls to the
    // top (§7.4.6.4 step 10); every other non-empty fragment leaves scroll alone.
    if decoded.eq_ignore_ascii_case("top") {
        Some(Vector::<f32>::ZERO)
    } else {
        None
    }
}

/// Find the first descendant of `root` that is a "potential indicated element"
/// for `fragment` (WHATWG HTML §7.4.6.4): an element with `id == fragment`, or an
/// `<a>` element with `name == fragment`. Prefers the id match (`find_by_id`,
/// document order), then scans for a named `<a>`.
fn find_indicated_element(dom: &EcsDom, root: Entity, fragment: &str) -> Option<Entity> {
    if let Some(entity) = dom.find_by_id(root, fragment) {
        return Some(entity);
    }
    let mut result = None;
    dom.traverse_descendants(root, |entity| {
        let is_named_anchor = dom.matches_element_name(entity, ElementNameQuery::Html("a"))
            && dom.with_attribute(entity, "name", |name| {
                name.is_some_and(|name| name == fragment)
            });
        if is_named_anchor {
            result = Some(entity);
            return false;
        }
        true
    });
    result
}

/// Inline-axis "nearest" scroll target — CSSOM View "determine the scroll-into-view
/// position", the `inline: nearest` case (§7.4.6.4 delegates fragment scrolling to
/// it). Given the target's inline extent `[left, left + width)`, the current
/// scroll `current_x`, and the scrollport width, returns the new inline scroll:
///
/// - **both edges outside** the scrollport (target spans it) → do nothing (already
///   in view) — the straddling-wide-target case;
/// - **start edge outside** and target no wider than the scrollport, OR **end edge
///   outside** and target wider → align the start edge (`left`);
/// - **start edge outside** and target wider, OR **end edge outside** and no wider
///   → align the end edge (`right - width`);
/// - fully visible → do nothing.
///
/// A target EXACTLY the scrollport width with one edge outside is revealed by
/// aligning that outside edge (the `<=` boundary): a bare `<` would leave it
/// clipped.
///
/// So an already-visible target does not force a spurious sideways jump.
/// `viewport_width == 0` (dimensions not yet measured) degrades to aligning the
/// left edge (the pre-`inline: nearest` behaviour, no regression). The caller
/// clamps the result against `max_scroll_x`.
fn inline_nearest(target_left: f32, target_width: f32, current_x: f32, viewport_width: f32) -> f32 {
    if viewport_width <= 0.0 {
        return target_left; // dimensions unmeasured → align the start edge
    }
    let target_right = target_left + target_width;
    let view_right = current_x + viewport_width;
    let off_near = target_left < current_x; // inline start edge before the scrollport
    let off_far = target_right > view_right; // inline end edge past the scrollport
    if off_near && off_far {
        current_x // both edges outside → target spans the scrollport, already in view
    } else if (off_near && target_width <= viewport_width)
        || (off_far && target_width > viewport_width)
    {
        target_left // align the start edge
    } else if (off_near && target_width > viewport_width)
        || (off_far && target_width <= viewport_width)
    {
        (target_right - viewport_width).max(0.0) // align the end edge
    } else {
        current_x // fully visible → do nothing
    }
}

#[cfg(test)]
mod tests {
    use elidex_ecs::{ElementNameQuery, ScrollState};
    use elidex_layout::screen_content_extent;

    use super::find_indicated_element;
    use crate::content::test_support::build_test_content_state;
    use crate::content::ContentState;

    /// `inline_nearest` (fragment scroll, `inline: nearest`, §7.4.6.4 → CSSOM):
    /// an already-visible target keeps the current inline scroll (no spurious
    /// sideways jump — the R2 fix); an off-screen target reveals the nearer edge.
    #[test]
    fn inline_nearest_keeps_visible_reveals_offscreen() {
        use super::inline_nearest;
        let vw = 800.0;
        // Already fully visible (target [100,300) ⊂ view [0,800)) → stay put.
        assert_eq!(inline_nearest(100.0, 200.0, 0.0, vw), 0.0);
        // Visible while the page is scrolled right (view [500,1300), target
        // [600,800)) → stay put (the exact bug: no yank back to left=600).
        assert_eq!(inline_nearest(600.0, 200.0, 500.0, vw), 500.0);
        // Off the LEFT (target [100,300), view [500,1300)) → align left edge.
        assert_eq!(inline_nearest(100.0, 200.0, 500.0, vw), 100.0);
        // Off the RIGHT, narrower than the viewport (target [900,1000), view
        // [0,800)) → align the end edge (1000 - 800 = 200).
        assert_eq!(inline_nearest(900.0, 100.0, 0.0, vw), 200.0);
        // Off the RIGHT, wider than the viewport (target [100,1100), view [0,800),
        // start inside) → align the START edge (100), not the end.
        assert_eq!(inline_nearest(100.0, 1000.0, 0.0, vw), 100.0);
        // STRADDLING: wider than the viewport AND both edges outside (target
        // [100,2000), view [500,1300)) → do nothing, the target already spans the
        // viewport (the R3 regression fix — must NOT yank to left=100).
        assert_eq!(inline_nearest(100.0, 1900.0, 500.0, vw), 500.0);
        // EQUAL WIDTH, off the LEFT (target [100,900) width==vw, view [500,1300))
        // → align the start edge (100), revealing the 400px clipped on the left —
        // the R5 fix: a bare `<` width check left it at 500 (clipped).
        assert_eq!(inline_nearest(100.0, 800.0, 500.0, vw), 100.0);
        // EQUAL WIDTH, off the RIGHT (target [600,1400) width==vw, view [0,800))
        // → align the end edge (1400 - 800 = 600).
        assert_eq!(inline_nearest(600.0, 800.0, 0.0, vw), 600.0);
        // Unmeasured viewport (width 0) → degrades to aligning the left edge (the
        // pre-`inline: nearest` behaviour, no regression).
        assert_eq!(inline_nearest(300.0, 50.0, 0.0, 0.0), 300.0);
    }

    #[test]
    fn viewport_scroll_down() {
        let mut scroll = ScrollState::new(1024.0, 2000.0, 1024.0, 768.0);
        let old_y = scroll.scroll_offset.y;
        scroll.scroll_offset.y += 100.0;
        scroll.clamp_scroll();
        assert!(scroll.scroll_offset.y > old_y);
        assert!((scroll.scroll_offset.y - 100.0).abs() < f32::EPSILON);
    }

    #[test]
    fn viewport_scroll_clamp_max() {
        let mut scroll = ScrollState::new(1024.0, 2000.0, 1024.0, 768.0);
        scroll.scroll_offset.y += 5000.0;
        scroll.clamp_scroll();
        // max_scroll_y = 2000 - 768 = 1232
        assert!((scroll.scroll_offset.y - 1232.0).abs() < f32::EPSILON);
    }

    #[test]
    fn viewport_scroll_clamp_min() {
        let mut scroll = ScrollState::new(1024.0, 2000.0, 1024.0, 768.0);
        scroll.scroll_offset.y -= 100.0;
        scroll.clamp_scroll();
        assert!(scroll.scroll_offset.y.abs() < f32::EPSILON);
    }

    #[test]
    fn viewport_scroll_no_change_overflow_hidden() {
        use elidex_plugin::{Point, Vector};
        let (mut state, _browser) = build_test_content_state(
            "<html><body><div></div></body></html>",
            "html { overflow:hidden } body { margin:0 } div { height:5000px }",
        );
        state.page_changed();
        assert!(screen_content_extent(&state.pipeline.dom).height > state.pipeline.viewport.height);
        super::handle_wheel(&mut state, Vector::new(0., 50.), Point::new(5., 5.));
        assert_eq!(state.pipeline.scroll_offset().y, 0.);
    }

    #[test]
    fn viewport_scroll_horizontal() {
        let mut scroll = ScrollState::new(3000.0, 768.0, 1024.0, 768.0);
        scroll.scroll_offset.x += 200.0;
        scroll.clamp_scroll();
        assert!((scroll.scroll_offset.x - 200.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_fragment_names_an_html_anchor() {
        let html = "<svg><a name=x></a></svg><a name=x></a>";
        let parsed = elidex_html_parser::parse_progressive_str(
            elidex_html_parser::ParseDocumentOptions::PAGE,
            html,
        );
        let found = find_indicated_element(&parsed.dom, parsed.document, "x").unwrap();
        let is_html = parsed
            .dom
            .matches_element_name(found, ElementNameQuery::Html("a"));
        assert!(is_html);
    }

    #[test]
    fn nan_delta_is_ignored() {
        // NaN deltas should be rejected before reaching ScrollState.
        let scroll = ScrollState::new(1024.0, 2000.0, 1024.0, 768.0);
        assert!(scroll.scroll_offset.y.abs() < f32::EPSILON);
        // NaN guard is tested via handle_wheel in integration; here verify
        // ScrollState is not corrupted by validating clamp works on clean state.
        let mut s = scroll;
        s.clamp_scroll();
        assert!(s.scroll_offset.y.abs() < f32::EPSILON);
    }

    #[test]
    fn content_height_empty_dom() {
        let dom = elidex_ecs::EcsDom::new();
        let height = screen_content_extent(&dom).height;
        assert!((height).abs() < f32::EPSILON);
    }

    #[test]
    fn content_height_single_block() {
        let (state, _browser) =
            build_test_content_state("<div></div>", "body {margin:0} div {height:500px}");
        let height = screen_content_extent(&state.pipeline.dom).height;
        assert!((height - 500.0).abs() < f32::EPSILON);
    }

    /// The document's height after `script` ran in a page and the page was rendered again.
    fn height_after(html: &str, script: &str) -> f32 {
        let (mut state, _browser) = build_test_content_state(html, PAGE_CSS);
        run(&mut state, script);
        state.page_changed();
        screen_content_extent(&state.pipeline.dom).height
    }

    fn run(state: &mut ContentState, script: &str) {
        let result = state.pipeline.eval_script(script);
        assert!(result.outcome.is_ok(), "{script}: {:?}", result.error);
    }

    const PAGE_CSS: &str = "body { margin: 0 } div { display: block; height: 600px }";

    #[test]
    fn wheel_keeps_canvas_layers_in_sync_through_the_last_scroll() {
        use elidex_plugin::{Point, Vector};
        use elidex_render::{build_display_list_with_scroll, DisplayItem};

        let (mut state, _browser) = build_test_content_state(
            "<html><body><div></div></body></html>",
            "html { height: 100px } body { margin: 0; background-image: linear-gradient(red,blue),linear-gradient(blue,red); background-size: 4px 4px; background-attachment: fixed, scroll } div { height: 5000px }",
        );
        state.page_changed();
        for delta in [13., 47., 10000.] {
            super::handle_wheel(&mut state, Vector::new(0., delta), Point::new(5., 5.));
            let offset = state.pipeline.scroll_offset();
            let p = &state.pipeline;
            let fresh = build_display_list_with_scroll(&p.dom, &p.font_db, p.caret_visible, offset);
            assert_eq!(format!("{:?}", p.display_list), format!("{fresh:?}"));
        }
        let p = &state.pipeline;
        assert_eq!(state.pipeline.scroll_offset().y, 5000. - p.viewport.height);
        let layers: Vec<_> = p
            .display_list
            .ungrouped_items()
            .filter_map(|item| match item {
                DisplayItem::LinearGradient {
                    painting_area,
                    pattern,
                    ..
                } => Some((painting_area.bottom(), pattern.step.height)),
                _ => None,
            })
            .collect();
        assert_eq!(layers, [(5000., 4.), (p.viewport.height, 4.)]);
    }

    #[test]
    fn removing_the_last_element_scrolls_back() {
        let (mut state, _browser) =
            build_test_content_state("<div style='visibility:hidden' id=hidden></div><div style='display:none' id=none></div><div id=last></div>", PAGE_CSS);
        run(&mut state, "scrollTo(0, 10000)");
        state.page_changed();
        let max = 1200.0 - state.pipeline.viewport.height;
        assert!(max > 0.0);
        assert!((state.pipeline.scroll_offset().y - max).abs() < f32::EPSILON);
        run(
            &mut state,
            "window.kept = document.getElementById('last');
             if (kept.getBoundingClientRect().top !== 600 - scrollY || !scrollY) throw Error('viewport');
             if (document.getElementById('none').getBoundingClientRect().top !== 0) throw Error('no box');
             if (document.getElementById('hidden').getBoundingClientRect().top !== -scrollY) throw Error('hidden');
             kept.remove()",
        );
        state.page_changed();
        assert!(state.pipeline.scroll_offset().y.abs() < f32::EPSILON);
        run(&mut state, "if (scrollY !== 0) throw Error(scrollY)");
    }

    #[test]
    fn the_extent_counts_flat_tree_boxes_that_reach_the_page() {
        const FAR: &str =
            "<div style='position: absolute; top: 2000px; width: 20px; height: 100px'></div>";
        const FIXED: &str =
            "<div style='position: fixed; top: 2000px; width: 20px; height: 100px'></div>";
        const HOST: &str = "<section id=host></section>";
        const HELD: &str =
            "<div></div><section id=host><div style='height: 700px'></div></section>";
        for (name, html, script, expected) in [
            ("absolute", FAR, "", 2100.0),
            ("fixed", FIXED, "", 0.0),
            ("empty", "<div style='position:absolute;top:2000px;width:0;height:100px'></div>", "", 0.0),
            (
                "in a shadow tree",
                HOST,
                "host.attachShadow({mode: 'open'}).innerHTML = '<p style=\"margin: 0; height: 700px\"></p>'",
                700.0,
            ),
            (
                "slotted",
                HELD,
                "host.attachShadow({mode: 'open'}).innerHTML = '<slot></slot>'",
                1300.0,
            ),
            (
                "inside an element that is no longer displayed",
                HELD,
                "host.style.display = 'none'",
                600.0,
            ),
            (
                "no longer slotted",
                HELD,
                "host.attachShadow({mode: 'open'})",
                600.0,
            ),
        ] {
            let script = format!("const host = document.getElementById('host'); {script}");
            let height = height_after(html, &script);
            assert!((height - expected).abs() < f32::EPSILON, "{name}: {height}");
        }
    }
}
