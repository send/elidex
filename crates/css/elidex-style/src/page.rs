//! Cascade and resolve page-context declarations before paginated layout.
use crate::{
    cascade::{push_page_block, CascadeEntry},
    resolve::{resolve_font_size, resolve_in_context},
};
use elidex_css::{media::MediaEnvironment, page::content_value_from_css_value, Stylesheet};
use elidex_plugin::{
    ComputedStyle, CssValue, EdgeSizes, LengthUnit, MarginBoxContent, NamedPageSize, PageGeometry,
    PreparedPage, PreparedPages, PropertyDeclaration, ResolveContext, Size,
};
use std::collections::BTreeMap;

fn length(value: &CssValue, base: f32, ctx: &ResolveContext) -> Option<f32> {
    match value {
        CssValue::Length(n, u) => Some(elidex_plugin::css_resolve::resolve_length(*n, *u, ctx)),
        CssValue::Calc(e) => Some(elidex_plugin::css_resolve::resolve_calc_expr(e, base, ctx)),
        CssValue::Percentage(n) => Some(elidex_plugin::css_resolve::percentage_of(base, *n)),
        _ => None,
    }
}

fn sheet_size(value: Option<&&CssValue>, device: Size, ctx: &ResolveContext) -> Size {
    let Some(CssValue::List(items)) = value else {
        return device;
    };
    match items.as_slice() {
        [w, rest @ ..] if !matches!(w, CssValue::Keyword(_)) => {
            let w = length(w, 0., ctx).unwrap_or_default().max(0.);
            let h = rest
                .first()
                .and_then(|v| length(v, 0., ctx))
                .unwrap_or(w)
                .max(0.);
            Size::new(w, h)
        }
        _ => {
            let mut sheet = device;
            for item in items {
                if let CssValue::Keyword(k) = item {
                    if let Some(named) = NamedPageSize::from_keyword(k) {
                        let (w, h) = named.dimensions();
                        sheet = Size::new(w, h);
                    } else if (k == "landscape" && sheet.width < sheet.height)
                        || (k == "portrait" && sheet.width > sheet.height)
                    {
                        std::mem::swap(&mut sheet.width, &mut sheet.height);
                    }
                }
            }
            sheet
        }
    }
}

/// Conditional page rules use the device sheet, even after @page changes the area.
fn print_rules(
    sheet: &Stylesheet,
    media: MediaEnvironment,
) -> impl Iterator<Item = (usize, &elidex_css::AtRule<elidex_css::PageRule>)> {
    sheet
        .page_rules
        .iter()
        .enumerate()
        .filter(move |(_, leaf)| sheet.tree.active(leaf.parent, &media))
}

fn matching_specificity(
    rule: &elidex_css::PageRule,
    number: usize,
    blank: bool,
    matched_selectors: &mut Vec<elidex_plugin::PageSelector>,
) -> Option<elidex_css::Specificity> {
    let mut specificity = None;
    for alternative in rule
        .alternatives
        .iter()
        .filter(|a| a.matches(None, number, blank))
    {
        specificity = Some(alternative.specificity.max(specificity.unwrap_or_default()));
        for pseudo in &alternative.pseudos {
            if !matched_selectors.contains(pseudo) {
                matched_selectors.push(*pseudo);
            }
        }
    }
    specificity
}

// CSS Page 3 §6 and CSS Text 3 §6.1: the page is the inheritance
// parent of the margin box. Leave absent properties to the box defaults.
fn margin_property(name: &str, value: &CssValue, page: &ComputedStyle) -> CssValue {
    if let Some(computed) = crate::resolve::helpers::resolve_keyword(name, value, page) {
        return computed;
    }
    if name == "text-align" {
        if let Some(align) = value
            .as_keyword()
            .and_then(|key| elidex_plugin::TextAlign::from_specified(key, Some(page)))
        {
            return elidex_plugin::css_resolve::keyword_from(&align);
        }
    }
    value.clone()
}

// The same parsed rules may have two different owner conditions.
// Keep the flag on the occurrence, never on the shared stylesheet.
struct PageSheet<'a> {
    sheet: &'a Stylesheet,
    paper_dependent: bool,
}

fn prepare_geometry(
    sheets: &[PageSheet<'_>],
    device: PageGeometry,
    media: MediaEnvironment,
    root: &ComputedStyle,
    number: usize,
    blank: bool,
    viewport: Size,
) -> (PreparedPage, f32) {
    let ctx = ResolveContext {
        viewport,
        resolution_dppx: media.resolution_dppx,
        em_base: root.font_size,
        root_font_size: root.font_size,
    };
    let mut matched_selectors = Vec::new();
    let mut candidates = Vec::new();
    let mut boxes: BTreeMap<&str, Vec<CascadeEntry>> = BTreeMap::new();
    for (sheet_index, entry) in sheets.iter().enumerate() {
        let sheet = entry.sheet;
        let sheet_index = u32::try_from(sheet_index).unwrap_or(u32::MAX);
        for (order, leaf) in print_rules(sheet, media) {
            let rule = &leaf.value;
            let Some(specificity) =
                matching_specificity(rule, number, blank, &mut matched_selectors)
            else {
                continue;
            };
            let push = |entries: &mut Vec<_>, decls, margin| {
                push_page_block(
                    entries,
                    decls,
                    sheet,
                    sheet_index,
                    order,
                    margin,
                    specificity,
                );
            };
            let start = candidates.len();
            push(&mut candidates, &rule.declarations, None);
            // CSS Page 3 §7.1: ignore only this rule's size declarations
            // before choosing winners, leaving earlier sizes eligible.
            if entry.paper_dependent || sheet.tree.depends_on_paper_size(leaf.parent) {
                candidates
                    .extract_if(start.., |entry| entry.declaration.property == "size")
                    .for_each(drop);
            }
            for (index, (position, decls)) in rule.boxes.iter().enumerate() {
                push(
                    boxes.entry(position.as_str()).or_default(),
                    decls,
                    Some(index),
                );
            }
        }
    }
    let resolved = resolve_in_context(&candidates, root, true, None);
    let winners = resolved.ordinary();
    let mut parent = crate::resolve::build_computed_style(&winners, root, &ctx);
    let font = parent.font_size;
    let page_ctx = ctx.with_em_base(font);
    let sheet = sheet_size(winners.get("size"), device.sheet, &page_ctx);
    let margin = |name, base, default| {
        winners.get(name).map_or(default, |v| {
            let computed = crate::resolve::helpers::resolve_keyword(name, v, root);
            length(computed.as_ref().unwrap_or(v), base, &page_ctx).unwrap_or(0.0)
        })
    };
    let margins = EdgeSizes {
        top: margin("margin-top", sheet.height, device.margins.top),
        bottom: margin("margin-bottom", sheet.height, device.margins.bottom),
        left: margin("margin-left", sheet.width, device.margins.left),
        right: margin("margin-right", sheet.width, device.margins.right),
    };
    parent.custom_properties = resolved.custom;
    let boxes = elidex_css::page::MARGIN_BOX_NAMES
        .iter()
        .filter_map(|&name| boxes.remove(name).map(|entries| (name, entries)))
        .map(|(name, entries)| {
            let box_style = resolve_in_context(&entries, &parent, false, None);
            let mut winners = box_style.ordinary();
            let content = winners
                .remove("content")
                .map(content_value_from_css_value)
                .unwrap_or_default();
            let mut properties: Vec<_> = winners
                .into_iter()
                .map(|(k, v)| PropertyDeclaration::new(k, margin_property(k, v, &parent)))
                .collect();
            properties.sort_by(|a, b| a.property.cmp(&b.property));
            (
                name.to_owned(),
                MarginBoxContent {
                    content,
                    properties,
                },
            )
        })
        .collect();
    (
        PreparedPage {
            geometry: PageGeometry { sheet, margins },
            boxes,
            matched_selectors,
        },
        font,
    )
}

/// Compute the bounding area `(x, y, width, height)` for a margin box.
///
/// CSS Paged Media L3 §5, Table 1 defines 16 margin box positions:
///
/// ```text
/// ┌──────────┬──────────┬──────────┬──────────┬──────────┐
/// │ TL corner│ top-left │top-center│top-right │ TR corner│
/// ├──────────┼──────────┴──────────┴──────────┼──────────┤
/// │ left-top │                                │ right-top│
/// ├──────────┤                                ├──────────┤
/// │left-mid  │       content area             │ right-mid│
/// ├──────────┤                                ├──────────┤
/// │left-btm  │                                │right-btm │
/// ├──────────┼──────────┬──────────┬──────────┼──────────┤
/// │ BL corner│ bot-left │bot-center│bot-right │ BR corner│
/// └──────────┴──────────┴──────────┴──────────┴──────────┘
/// ```
#[must_use]
pub fn margin_box_area(
    position: &str,
    page_width: f32,
    page_height: f32,
    margins: &EdgeSizes,
) -> (f32, f32, f32, f32) {
    let content_x = margins.left;
    let content_y = margins.top;
    let content_w = (page_width - margins.left - margins.right).max(0.0);
    let content_h = (page_height - margins.top - margins.bottom).max(0.0);
    let third_w = content_w / 3.0;
    let third_h = content_h / 3.0;

    match position {
        // Top edge (3 boxes split content width into thirds)
        "top-left" => (content_x, 0.0, third_w, margins.top),
        "top-center" => (content_x + third_w, 0.0, third_w, margins.top),
        "top-right" => (content_x + 2.0 * third_w, 0.0, third_w, margins.top),

        // Bottom edge (3 boxes split content width into thirds)
        "bottom-left" => (content_x, content_y + content_h, third_w, margins.bottom),
        "bottom-center" => (
            content_x + third_w,
            content_y + content_h,
            third_w,
            margins.bottom,
        ),
        "bottom-right" => (
            content_x + 2.0 * third_w,
            content_y + content_h,
            third_w,
            margins.bottom,
        ),

        // Left edge (3 boxes split content height into thirds)
        "left-top" => (0.0, content_y, margins.left, third_h),
        "left-middle" => (0.0, content_y + third_h, margins.left, third_h),
        "left-bottom" => (0.0, content_y + 2.0 * third_h, margins.left, third_h),

        // Right edge (3 boxes split content height into thirds)
        "right-top" => (content_x + content_w, content_y, margins.right, third_h),
        "right-middle" => (
            content_x + content_w,
            content_y + third_h,
            margins.right,
            third_h,
        ),
        "right-bottom" => (
            content_x + content_w,
            content_y + 2.0 * third_h,
            margins.right,
            third_h,
        ),

        // 4 corner boxes (intersection of margin strips)
        "top-left-corner" => (0.0, 0.0, margins.left, margins.top),
        "top-right-corner" => (content_x + content_w, 0.0, margins.right, margins.top),
        "bottom-left-corner" => (0.0, content_y + content_h, margins.left, margins.bottom),
        "bottom-right-corner" => (
            content_x + content_w,
            content_y + content_h,
            margins.right,
            margins.bottom,
        ),

        _ => (0.0, 0.0, 0.0, 0.0),
    }
}

fn prepare_boxes(
    page: &mut PreparedPage,
    em_base: f32,
    root_font_size: f32,
    viewport: Size,
    resolution_dppx: f64,
) {
    let parent = ComputedStyle {
        font_size: em_base,
        ..ComputedStyle::default()
    };
    let page_ctx = ResolveContext {
        resolution_dppx,
        em_base,
        root_font_size,
        viewport,
    };
    for (position, slot) in &mut page.boxes {
        let sheet = page.geometry.sheet;
        let (_, _, width, height) =
            margin_box_area(position, sheet.width, sheet.height, &page.geometry.margins);
        let values = slot
            .properties
            .iter()
            .map(|d| (d.property.as_str(), &d.value))
            .collect();
        let font = resolve_font_size(&values, &parent, &page_ctx);
        let ctx = page_ctx.with_em_base(font);
        slot.properties.retain(|p| p.property != "font-size");
        slot.properties.push(PropertyDeclaration::new(
            "font-size",
            CssValue::Length(font, LengthUnit::Px),
        ));
        for decl in &mut slot.properties {
            let base = if decl.property == "height" {
                height
            } else {
                width
            };
            if let Some(px) = length(&decl.value, base, &ctx) {
                decl.value = CssValue::Length(px, LengthUnit::Px);
            }
        }
    }
}

/// Prepare page geometry, publish document styles against the first page area,
/// then finish margin-box lengths using the published root font.
/// Print media conditions use the device sheet. The UA sheet minus its default
/// margins supplies the preliminary root and first-page geometry viewport to
/// break their dependency cycle (PM 1001, print style preparation §1 step 4).
/// The selected first page area supplies the document viewport, subsequent
/// page viewport units, and margin-box viewport units (CSS Page 3 §§3, 7.1
/// and CSS Values 4 §6.1.2).
#[must_use]
pub fn prepare_print_style(
    dom: &mut elidex_ecs::EcsDom,
    authors: &[&Stylesheet],
    extra: &[&Stylesheet],
    hints: &dyn Fn(elidex_ecs::Entity, &elidex_ecs::EcsDom) -> Vec<elidex_css::Declaration>,
    device: PageGeometry,
) -> PreparedPages {
    prepare_print_style_at_scale(dom, authors, extra, hints, device, 1.)
}

/// Prepare print styles at the output density for both the preliminary and final walks.
#[must_use]
pub fn prepare_print_style_at_scale(
    dom: &mut elidex_ecs::EcsDom,
    authors: &[&Stylesheet],
    extra: &[&Stylesheet],
    hints: &dyn Fn(elidex_ecs::Entity, &elidex_ecs::EcsDom) -> Vec<elidex_css::Declaration>,
    device: PageGeometry,
    resolution_dppx: f64,
) -> PreparedPages {
    prepare_print(
        dom,
        PrintAuthors::Bare(authors),
        extra,
        hints,
        device,
        resolution_dppx,
    )
}

/// Evaluate each document owner's media list against the physical print device.
#[must_use]
pub fn prepare_owner_print_style(
    dom: &mut elidex_ecs::EcsDom,
    authors: &[crate::sheets::OwnerSheet],
    extra: &[&Stylesheet],
    hints: &dyn Fn(elidex_ecs::Entity, &elidex_ecs::EcsDom) -> Vec<elidex_css::Declaration>,
    device: PageGeometry,
    resolution_dppx: f64,
) -> PreparedPages {
    prepare_print(
        dom,
        PrintAuthors::Owners(authors),
        extra,
        hints,
        device,
        resolution_dppx,
    )
}

#[derive(Clone, Copy)]
enum PrintAuthors<'a> {
    Bare(&'a [&'a Stylesheet]),
    Owners(&'a [crate::sheets::OwnerSheet]),
}

fn prepare_print(
    dom: &mut elidex_ecs::EcsDom,
    authors: PrintAuthors<'_>,
    extra: &[&Stylesheet],
    hints: &dyn Fn(elidex_ecs::Entity, &elidex_ecs::EcsDom) -> Vec<elidex_css::Declaration>,
    device: PageGeometry,
    resolution_dppx: f64,
) -> PreparedPages {
    let mut media = MediaEnvironment::for_viewport(device.sheet, elidex_css::media::Medium::Print);
    media.resolution_dppx = resolution_dppx;
    let mut page_sheets: Vec<_> = crate::ua_sheets(dom, extra)
        .map(|sheet| PageSheet {
            sheet,
            paper_dependent: false,
        })
        .collect();
    let first_author = page_sheets.len();
    match authors {
        PrintAuthors::Bare(sheets) => page_sheets.extend(sheets.iter().map(|sheet| PageSheet {
            sheet,
            paper_dependent: false,
        })),
        PrintAuthors::Owners(sheets) => page_sheets.extend(
            sheets
                .iter()
                .filter(|s| s.applies(&media))
                .map(|s| PageSheet {
                    sheet: &s.parsed,
                    paper_dependent: s.depends_on_paper_size(),
                }),
        ),
    }
    let sheets: Vec<_> = page_sheets.iter().map(|entry| entry.sheet).collect();
    let ctx = ResolveContext {
        viewport: device.area().size,
        resolution_dppx,
        ..ResolveContext::default()
    };
    let inputs = crate::StyleInputs {
        author_stylesheets: &sheets[first_author..],
        extra_ua_sheets: extra,
        hint_generator: hints,
        viewport: ctx.viewport,
        media,
        base: None,
    };
    let root = crate::walk::preliminary_root(dom, &sheets, &ctx, &media, hints);
    let (mut first, font) =
        prepare_geometry(&page_sheets, device, media, &root, 1, false, ctx.viewport);
    let viewport = first.geometry.area().size;
    let inputs = crate::StyleInputs { viewport, ..inputs };
    crate::resolve_styles_with_compat(dom, &inputs);
    let final_font = dom
        .document_root()
        .and_then(|r| dom.first_element_child(r))
        .and_then(|r| {
            dom.world()
                .get::<&ComputedStyle>(r)
                .ok()
                .map(|style| style.font_size)
        })
        .unwrap_or(ctx.root_font_size);
    prepare_boxes(&mut first, font, final_font, viewport, resolution_dppx);
    PreparedPages::from_first(first, |number, blank| {
        let geometry_viewport = if number == 1 { ctx.viewport } else { viewport };
        let (mut page, font) = prepare_geometry(
            &page_sheets,
            device,
            media,
            &root,
            number,
            blank,
            geometry_viewport,
        );
        prepare_boxes(&mut page, font, final_font, viewport, resolution_dppx);
        page
    })
}

/// Prepare an authored stylesheet against a fixed device for layout and render fixtures.
#[cfg(feature = "fixtures")]
#[must_use]
pub fn fixture(width: f32, height: f32, margin: f32, css: &str) -> PreparedPages {
    let sheet = elidex_css::parse_stylesheet_with_registry(
        css,
        elidex_css::Origin::Author,
        crate::default_css_property_registry(),
    );
    let mut dom = elidex_ecs::EcsDom::new();
    dom.create_document_root();
    prepare_print_style(
        &mut dom,
        &[&sheet],
        &[],
        &|_, _| Vec::new(),
        PageGeometry {
            sheet: Size::new(width, height),
            margins: EdgeSizes::uniform(margin),
        },
    )
}

#[cfg(test)]
mod tests;
