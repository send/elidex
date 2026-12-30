//! The tests of the intrinsic-contribution producer's PR 1 (plan
//! `docs/plans/2026-12-intrinsic-contribution-producer.md`, §7.7 and §7.8): the measure's
//! values, its counts, and the cases that build a `FormControlState`. Each test asserts PR 1's
//! expected value. The values are font-independent: text is compared with `w(t)`, the measured
//! width of `t` in the tests' font, never with a number.
//!
//! The fixtures follow the fixed conditions of §7.7. `D` is a `<div>` with `display: block`,
//! `ib(W)` is an `inline-block` `<i>` with `width: Wpx; height: 10px`, and `img` is an `<img>`
//! with a decoded 60×30 picture and `display: inline-block`. Cases marked ≡ also lay `D` out at a
//! zero and at a very large width and compare the widest line with the measured value
//! (invariant A of the plan).
//!
//! Layout here dispatches every child to block layout, as `layout_block_only` does, and fits an
//! auto-width atomic inline on its inline axis first (CSS 2 §10.3.9, shrink-to-fit, through
//! `fit_inline_content`), as the orchestrator's `shrink_to_fit_input` does. The block crate
//! cannot call the orchestrator, so the fit is repeated here; it is test code only.

use super::*;
use crate::intrinsic::{compute_block_intrinsic, compute_intrinsic_sizes, content_sizes};
use crate::{FitTarget, FormattingDispatch, IntrinsicSizes, LayoutEnv, LayoutInput, LayoutOutcome};
use elidex_ecs::InlineFlow;
use elidex_plugin::{Position, Size, WhiteSpace, WritingMode};
use elidex_text::{ShapeAxis, TextMeasureParams};
use std::cell::{Cell, RefCell};

mod checks;
mod counts;
mod grid_item;
mod indent;
mod no_wrap;
mod no_wrap_ancestor;
mod values_a;
mod values_b;

const FAMILIES: &[&str] = &[
    "Arial",
    "Helvetica",
    "Liberation Sans",
    "DejaVu Sans",
    "Noto Sans",
    "Hiragino Sans",
];

/// A practically unbounded width for the max-content layout of a ≡ case.
const WIDE: f32 = 100_000.0;

thread_local! {
    /// Entities whose dispatches are counted by [`test_layout`].
    static TRACKED: RefCell<Vec<Entity>> = const { RefCell::new(Vec::new()) };
    /// Dispatches of a tracked entity with `is_probe` set.
    static TRACKED_PROBES: Cell<usize> = const { Cell::new(0) };
    /// Every dispatch through [`test_layout`].
    static DISPATCHES: Cell<usize> = const { Cell::new(0) };
}

/// The style every fixture element starts from: the tests' font, `display` as given.
/// A fixture's edit of an element's style.
type Edit = fn(&mut ComputedStyle);

/// A form-control fixture: what, tag, `type`, text content, expected sizes.
type ControlFixture = (
    &'static str,
    &'static str,
    Option<&'static str>,
    Option<&'static str>,
    (f32, f32),
);

fn st(display: Display) -> ComputedStyle {
    ComputedStyle {
        display,
        font_family: FAMILIES.iter().map(|&s| s.to_string()).collect(),
        ..Default::default()
    }
}

fn px(v: f32) -> Dimension {
    Dimension::Length(f64::from(v))
}

fn pct(v: f32) -> Dimension {
    Dimension::Percentage(f64::from(v))
}

fn solid(width: f32) -> BorderSide {
    BorderSide {
        width,
        style: BorderStyle::Solid,
        ..Default::default()
    }
}

/// Block layout for every child, with an auto-width atomic inline fitted first (see the module
/// doc). Counts dispatches, and the probes of a tracked entity.
fn test_layout(dom: &mut EcsDom, entity: Entity, input: &LayoutInput<'_>) -> LayoutOutcome {
    DISPATCHES.set(DISPATCHES.get() + 1);
    if input.is_probe && TRACKED.with_borrow(|t| t.contains(&entity)) {
        TRACKED_PROBES.set(TRACKED_PROBES.get() + 1);
    }
    let style = crate::get_style(dom, entity);
    let horizontal = style.writing_mode.is_horizontal();
    let inline_level = matches!(
        style.display,
        Display::InlineBlock | Display::InlineFlex | Display::InlineGrid | Display::InlineTable
    ) || (style.display == Display::Inline
        && crate::helpers::is_atomic_inline_element(dom, entity));
    let (preferred, assigned) = if horizontal {
        (&style.width, input.assigned.content.width)
    } else {
        (&style.height, input.assigned.content.height)
    };
    if inline_level
        && matches!(input.assigned.fit, FitTarget::None)
        && assigned.is_none()
        && preferred.is_auto()
    {
        let available = if horizontal {
            input.containing.width
        } else {
            input
                .available_height()
                .unwrap_or(input.basis.inline().unwrap_or(0.0))
        };
        let env = LayoutEnv::from_input(
            input,
            FormattingDispatch::new(test_layout, compute_block_intrinsic),
        );
        let inner = content_sizes(dom, entity, input.basis.size, &env);
        let extent = crate::block::fit_inline_content(&style, input, available, &inner);
        let mut fitted = *input;
        fitted.assigned.fit = FitTarget::ShrinkToFit(Size {
            width: horizontal.then_some(extent),
            height: (!horizontal).then_some(extent),
        });
        return crate::block::layout_block_inner(
            dom,
            entity,
            &fitted,
            FormattingDispatch::new(test_layout, compute_block_intrinsic),
        );
    }
    crate::block::layout_block_inner(
        dom,
        entity,
        input,
        FormattingDispatch::new(test_layout, compute_block_intrinsic),
    )
}

fn env(fonts: &FontDatabase) -> LayoutEnv<'_> {
    LayoutEnv {
        font_db: fonts,
        dispatch: FormattingDispatch::new(test_layout, compute_block_intrinsic),
        depth: 0,
        scroll_limits: crate::ScrollLimits::default(),
        viewport: None,
        layout_generation: 0,
        is_probe: false,
        no_probe: crate::NoProbe::Off,
        in_cell_question: false,
        max_only: false,
        measures_cell: false,
    }
}

/// A fixture: a DOM and the font database.
struct Fx {
    dom: EcsDom,
    fonts: FontDatabase,
}

impl Fx {
    fn new() -> Self {
        Self {
            dom: EcsDom::new(),
            fonts: FontDatabase::new(),
        }
    }

    fn el(&mut self, parent: Option<Entity>, tag: &str, style: ComputedStyle) -> Entity {
        let e = self
            .dom
            .create_element_ownerless_fixture(tag, Attributes::default());
        self.dom.world_mut().insert_one(e, style);
        if let Some(parent) = parent {
            self.dom.append_child(parent, e);
        }
        e
    }

    /// `D`: a `<div>` with `display: block`.
    fn d(&mut self) -> Entity {
        self.el(None, "div", st(Display::Block))
    }

    fn d_with(&mut self, edit: impl FnOnce(&mut ComputedStyle)) -> Entity {
        let mut s = st(Display::Block);
        edit(&mut s);
        self.el(None, "div", s)
    }

    fn block(&mut self, parent: Entity, edit: impl FnOnce(&mut ComputedStyle)) -> Entity {
        let mut s = st(Display::Block);
        edit(&mut s);
        self.el(Some(parent), "div", s)
    }

    fn text(&mut self, parent: Entity, t: &str) -> Entity {
        let e = self.dom.create_text_ownerless_fixture(t);
        self.dom.append_child(parent, e);
        e
    }

    /// `ib(W)`: `<i style="display:inline-block;width:Wpx;height:10px">`.
    fn ib(&mut self, parent: Entity, w: f32) -> Entity {
        self.ib_with(parent, w, |_| {})
    }

    fn ib_with(&mut self, parent: Entity, w: f32, edit: impl FnOnce(&mut ComputedStyle)) -> Entity {
        let mut s = st(Display::InlineBlock);
        s.width = px(w);
        s.height = px(10.0);
        edit(&mut s);
        self.el(Some(parent), "i", s)
    }

    /// An auto-width `inline-block` `<span>`.
    fn auto_ib(&mut self, parent: Entity, edit: impl FnOnce(&mut ComputedStyle)) -> Entity {
        let mut s = st(Display::InlineBlock);
        edit(&mut s);
        self.el(Some(parent), "span", s)
    }

    /// `img`: an `<img>` with a decoded 60×30 picture, `display: inline-block` unless edited.
    fn img(&mut self, parent: Entity, edit: impl FnOnce(&mut ComputedStyle)) -> Entity {
        let mut s = st(Display::InlineBlock);
        edit(&mut s);
        let e = self.el(Some(parent), "img", s);
        self.dom.set_image_fixture(
            e,
            Some(ImageData {
                pixels: vec![0u8; 60 * 30 * 4].into(),
                width: 60,
                height: 30,
            }),
        );
        e
    }

    fn iframe(&mut self, parent: Entity, edit: impl FnOnce(&mut ComputedStyle)) -> Entity {
        let mut s = st(Display::Inline);
        edit(&mut s);
        let e = self.el(Some(parent), "iframe", s);
        self.dom
            .world_mut()
            .insert_one(e, elidex_ecs::IframeData::default());
        e
    }

    /// A form control `<tag type=ty>` with its `FormControlState`, as the form crate builds it.
    fn control(
        &mut self,
        parent: Entity,
        tag: &str,
        ty: Option<&str>,
        style: ComputedStyle,
    ) -> Entity {
        let mut attrs = Attributes::default();
        if let Some(ty) = ty {
            attrs.set("type", ty);
        }
        let state =
            elidex_form::FormControlState::from_element(tag, &attrs).expect("a form control");
        let e = self.dom.create_element_ownerless_fixture(tag, attrs);
        self.dom.world_mut().insert_one(e, style);
        self.dom.world_mut().insert_one(e, state);
        self.dom.append_child(parent, e);
        e
    }

    /// Min-content / max-content of `e` (border box), from `compute_intrinsic_sizes`.
    fn measure(&mut self, e: Entity) -> (f32, f32) {
        let s = compute_intrinsic_sizes(&mut self.dom, e, &env(&self.fonts));
        (s.min_content, s.max_content)
    }

    /// Lay `e` out in a containing block `width` wide (horizontal) or `width` tall (vertical
    /// `e`), 1000 on the other axis.
    fn layout(&mut self, e: Entity, width: f32) -> LayoutBox {
        let vertical = !crate::get_style(&self.dom, e).writing_mode.is_horizontal();
        let size = if vertical {
            elidex_plugin::CssSize::definite(1000.0, width)
        } else {
            elidex_plugin::CssSize::definite(width, 1000.0)
        };
        let mut input = base_input(&self.fonts);
        input.containing = size;
        input.basis = crate::PercentageBasis::horizontal(size);
        test_layout(&mut self.dom, e, &input).layout_box
    }

    fn width_of(&self, e: Entity) -> f32 {
        self.dom
            .world()
            .get::<&LayoutBox>(e)
            .map(|lb| lb.border_box().size.width)
            .expect("a LayoutBox")
    }

    /// `w(t)`: the measured width of `t` in the tests' font.
    fn w(&self, t: &str) -> f32 {
        self.advance(t, ShapeAxis::Horizontal)
    }

    /// The measured advance of `t` in the tests' font on the inline axis `axis`.
    fn advance(&self, t: &str, axis: ShapeAxis) -> f32 {
        let s = st(Display::Block);
        let params = TextMeasureParams {
            families: FAMILIES,
            font_size: s.font_size,
            weight: 400,
            style: elidex_text::FontStyle::Normal,
            letter_spacing: 0.0,
            word_spacing: 0.0,
        };
        elidex_text::measure_on_axis(&self.fonts, &params, t, axis).map_or(0.0, |m| m.width)
    }

    /// The precondition of every case that uses text: 5 < `w(x)` < 50 and `s` = `w(" ")` > 0.
    /// Returns `(w(x), s)`.
    fn font(&self) -> (f32, f32) {
        let (x, s) = (self.w("x"), self.w(" "));
        assert!(
            5.0 < x && x < 50.0,
            "w(x) = {x}: the tests' font is missing"
        );
        assert!(s > 0.0, "s = w(\" \") = {s}");
        (x, s)
    }

    /// The widest line of `d`'s inline content after layout: the furthest inline-axis end of
    /// any member of any `InlineFlow` on `d`'s children (a text member's end is its start plus
    /// the advance of its text without the trailing spaces, which hang (CSS Text 3 §4.1.3); an atomic
    /// member's is its margin box's end).
    fn widest_line(&self, d: Entity) -> f32 {
        let style = crate::get_style(&self.dom, d);
        let vertical = !style.writing_mode.is_horizontal();
        let axis = ShapeAxis::from_mode(style.writing_mode, style.text_orientation);
        let mut widest = 0.0_f32;
        for child in self.dom.composed_children(d) {
            let Ok(flow) = self.dom.world().get::<&InlineFlow>(child) else {
                continue;
            };
            for line in flow.fragments.iter().flat_map(|f| f.lines.iter()) {
                for run in &line.runs {
                    let end = match run {
                        elidex_ecs::InlineFlowRun::Text {
                            text, inline_start, ..
                        } => inline_start + self.advance(text.trim_end_matches(' '), axis),
                        elidex_ecs::InlineFlowRun::AtomicBox { entity, .. } => {
                            let mb = self
                                .dom
                                .world()
                                .get::<&LayoutBox>(*entity)
                                .map(|lb| lb.margin_box())
                                .expect("an atomic's LayoutBox");
                            if vertical {
                                mb.origin.y + mb.size.height
                            } else {
                                mb.origin.x + mb.size.width
                            }
                        }
                    };
                    widest = widest.max(end);
                }
            }
        }
        widest
    }

    /// The ≡ check: the widest line of `d` laid out at zero and at [`WIDE`].
    fn lines(&mut self, d: Entity) -> (f32, f32) {
        self.layout(d, 0.0);
        let narrow = self.widest_line(d);
        self.layout(d, WIDE);
        (narrow, self.widest_line(d))
    }
}

/// Soft assertions: every fixture of a case is run and printed before the case fails, so one
/// run gives the value of each.
struct Case {
    name: &'static str,
    lines: Vec<String>,
    failed: bool,
}

impl Case {
    fn new(name: &'static str) -> Self {
        Self {
            name,
            lines: Vec::new(),
            failed: false,
        }
    }

    fn eq(&mut self, what: &str, got: (f32, f32), want: (f32, f32)) {
        let ok = (got.0 - want.0).abs() < 0.05 && (got.1 - want.1).abs() < 0.05;
        self.record(what, &format!("{got:?}"), &format!("{want:?}"), ok);
    }

    fn eq1(&mut self, what: &str, got: f32, want: f32) {
        let ok = (got - want).abs() < 0.05;
        self.record(what, &format!("{got}"), &format!("{want}"), ok);
    }

    fn count(&mut self, what: &str, got: usize, want: usize) {
        self.record(what, &got.to_string(), &want.to_string(), got == want);
    }

    fn holds(&mut self, what: &str, got: impl std::fmt::Debug, ok: bool) {
        self.record(what, &format!("{got:?}"), "holds", ok);
    }

    fn record(&mut self, what: &str, got: &str, want: &str, ok: bool) {
        let mark = if ok { "green" } else { "RED" };
        let line = format!(
            "[{}] {what}: got {got}, expected {want} -> {mark}",
            self.name
        );
        eprintln!("{line}");
        self.failed |= !ok;
        self.lines.push(line);
    }

    /// The ≡ check of a measured `d`: the widest line at zero width is the min-content and at a
    /// very large width the max-content.
    fn lines_match(&mut self, fx: &mut Fx, d: Entity, measured: (f32, f32)) {
        let lines = fx.lines(d);
        self.eq("≡ widest line at 0 / at a large width", lines, measured);
    }

    fn done(self) {
        assert!(!self.failed, "{}", self.lines.join("\n"));
    }
}

fn reset_counts(tracked: &[Entity]) {
    TRACKED.with_borrow_mut(|t| *t = tracked.to_vec());
    TRACKED_PROBES.set(0);
    DISPATCHES.set(0);
}
