//! Vello GPU rendering backend.
//!
//! Converts a [`DisplayList`] into a Vello [`Scene`] and renders it to
//! a `wgpu::Texture` using Vello's GPU compute pipeline.

use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::Arc;

use vello::kurbo::{Affine, BezPath, Rect as VelloRect, Shape, Stroke};
use vello::peniko::{
    Blob, Color, Extend, Fill, FontData, Gradient, ImageAlphaType, ImageData as PenikoImageData,
    ImageFormat, Mix,
};
use vello::{AaConfig, AaSupport, Glyph, RenderParams, Renderer, RendererOptions, Scene};
use wgpu::{Device, Queue, Texture, TextureDescriptor, TextureFormat, TextureUsages};

use elidex_plugin::{CssColor, Point, Rect, Size, Vector};

use crate::display_list::{DisplayItem, DisplayList};

/// Convert an elidex [`Rect`] to a Vello [`kurbo::Rect`](VelloRect).
#[must_use]
fn to_vello_rect(r: &Rect) -> VelloRect {
    let (x0, y0, x1, y1) = r.to_f64_bounds();
    VelloRect::new(x0, y0, x1, y1)
}

/// Where, and at what scale, the content display list lands on the physical
/// surface — the compositor half of the shell's content-area placement SoT.
///
/// All fields are in **physical surface px** (already multiplied by the device
/// pixel ratio). `VelloRenderer::render` paints the display list under the base
/// transform `translate(offset) ∘ scale(scale)` (CSS px → physical surface),
/// clipped to the content-area rect `offset..offset+size`; the chrome-reserved
/// region outside the clip keeps the render `base_color` (the egui chrome draws
/// over it). `None` at the render call site = legacy identity full-surface paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContentPlacement {
    /// Content-area top-left in physical surface px.
    pub offset: Point,
    /// Content-area size in physical surface px (the clip extent).
    pub size: Size,
    /// CSS-px → device-px scale applied to the display list.
    pub scale: f32,
}

impl ContentPlacement {
    /// Base transform mapping a content CSS-px point to physical surface px:
    /// `translate(offset) ∘ scale(scale)` — a CSS point `p` maps to
    /// `p × scale + offset`. The exact inverse of the shell input mapper
    /// `(cursor ÷ scale) − origin`.
    #[must_use]
    pub fn base_transform(&self) -> Affine {
        Affine::scale(f64::from(self.scale)).then_translate(vello::kurbo::Vec2::new(
            f64::from(self.offset.x),
            f64::from(self.offset.y),
        ))
    }

    /// Content-area clip rect in physical surface px (`offset .. offset + size`).
    #[must_use]
    pub(crate) fn clip_rect(&self) -> VelloRect {
        VelloRect::new(
            f64::from(self.offset.x),
            f64::from(self.offset.y),
            f64::from(self.offset.x + self.size.width),
            f64::from(self.offset.y + self.size.height),
        )
    }
}

/// GPU renderer backed by Vello.
///
/// Holds the Vello `Renderer`, a reusable `Scene`, and a persistent font
/// cache to avoid per-frame allocations and preserve Vello's glyph cache
/// across frames.
pub struct VelloRenderer {
    renderer: Renderer,
    scene: Scene,
    /// Persistent font data cache keyed by `Arc<Vec<u8>>` pointer identity.
    /// Keeping the same `FontData` (with the same `Blob` ID) across frames
    /// allows Vello's internal glyph cache to hit.
    font_cache: HashMap<*const Vec<u8>, FontData>,
}

impl VelloRenderer {
    /// Create a new Vello renderer for the given wgpu device.
    ///
    /// Returns an error if Vello's GPU pipeline creation fails.
    pub fn new(device: &Device) -> Result<Self, vello::Error> {
        let renderer = Renderer::new(
            device,
            RendererOptions {
                use_cpu: false,
                antialiasing_support: AaSupport::area_only(),
                num_init_threads: NonZeroUsize::new(1),
                pipeline_cache: None,
            },
        )?;

        Ok(Self {
            renderer,
            scene: Scene::new(),
            font_cache: HashMap::new(),
        })
    }

    /// Render a display list to a newly created `Rgba8Unorm` texture.
    ///
    /// The returned texture has `STORAGE_BINDING | TEXTURE_BINDING` usage
    /// flags, suitable for blitting to a surface via [`wgpu::util::TextureBlitter`].
    ///
    /// Zero-size dimensions are clamped to 1 pixel.
    pub fn render(
        &mut self,
        device: &Device,
        queue: &Queue,
        display_list: &DisplayList,
        width: u32,
        height: u32,
        content: Option<ContentPlacement>,
    ) -> Result<Texture, vello::Error> {
        // Clamp to 1×1 to avoid wgpu validation errors on zero-size textures.
        let width = width.max(1);
        let height = height.max(1);

        // Build the Vello scene from the display list. With a `ContentPlacement`,
        // the content is painted under `translate(offset) ∘ scale` and clipped to
        // the content-area physical rect — the offset/scale live in the scene
        // transform, not the blit (which stays full-surface). The chrome-reserved
        // region outside the clip keeps `base_color`. Without it (legacy/inline),
        // the list is painted full-surface at the identity transform.
        self.scene.reset();
        match content {
            Some(cp) => {
                // The clip rect is in physical surface coordinates, so the clip
                // layer uses the identity transform; the content subtree below it
                // carries the `base_transform` (offset+scale).
                self.scene.push_layer(
                    Fill::NonZero,
                    Mix::Normal,
                    1.0,
                    Affine::IDENTITY,
                    &cp.clip_rect(),
                );
                build_scene_with_transform(
                    &mut self.scene,
                    display_list,
                    &mut self.font_cache,
                    cp.base_transform(),
                );
                self.scene.pop_layer();
            }
            None => build_scene(&mut self.scene, display_list, &mut self.font_cache),
        }

        // Create the render target texture.
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("vello_render_target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        self.renderer.render_to_texture(
            device,
            queue,
            &self.scene,
            &view,
            &RenderParams {
                base_color: Color::from_rgb8(255, 255, 255),
                width,
                height,
                antialiasing_method: AaConfig::Area,
            },
        )?;

        Ok(texture)
    }
}

/// Convert a [`CssColor`] to a Vello [`Color`].
#[must_use]
fn convert_color(c: CssColor) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, c.a)
}

/// Convert per-corner radii `[tl, tr, br, bl]` to a Vello-compatible tuple.
#[must_use]
fn to_vello_radii(radii: &[f32; 4]) -> (f64, f64, f64, f64) {
    (
        f64::from(radii[0]),
        f64::from(radii[1]),
        f64::from(radii[2]),
        f64::from(radii[3]),
    )
}

/// Maximum number of tiles to prevent excessive rendering.
const MAX_TILES: usize = 10_000;

/// Compute tile positions for background-image repeat modes.
///
/// Returns a list of `(x, y)` offsets relative to the painting area origin.
/// CSS Backgrounds Level 3 §2.4:
/// - `no-repeat`: single placement at `position`
/// - `repeat`: tile from `position`, covering the painting area
/// - `space`: whole tiles only, excess space distributed evenly
/// - `round`: adjust tile size so tiles fill exactly
#[must_use]
#[allow(clippy::trivially_copy_pass_by_ref)]
fn compute_tile_positions(
    painting_area: &Rect,
    position: &Point,
    size: &Size,
    gap: &Size,
    repeat: &elidex_plugin::background::BgRepeat,
) -> Vec<Vector> {
    use elidex_plugin::background::BgRepeatAxis;

    let pw = painting_area.size.width;
    let ph = painting_area.size.height;

    // Compute tile size, adjusting for `round`
    let tile_w = match repeat.x {
        BgRepeatAxis::Round if size.width > 0.0 => {
            let n = (pw / size.width).round().max(1.0);
            pw / n
        }
        _ => size.width,
    };
    let tile_h = match repeat.y {
        BgRepeatAxis::Round if size.height > 0.0 => {
            let n = (ph / size.height).round().max(1.0);
            ph / n
        }
        _ => size.height,
    };

    if tile_w <= 0.0 || tile_h <= 0.0 {
        return vec![];
    }

    // Compute x positions
    let xs = axis_tile_positions(repeat.x, position.x, tile_w, gap.width, pw);
    // Compute y positions
    let ys = axis_tile_positions(repeat.y, position.y, tile_h, gap.height, ph);

    // Cartesian product, capped at MAX_TILES
    let cap = xs.len().saturating_mul(ys.len()).min(MAX_TILES);
    let mut positions = Vec::with_capacity(cap);
    for &y in &ys {
        for &x in &xs {
            positions.push(Vector::new(x, y));
            if positions.len() >= MAX_TILES {
                return positions;
            }
        }
    }
    positions
}

/// Compute tile positions along a single axis.
fn axis_tile_positions(
    mode: elidex_plugin::background::BgRepeatAxis,
    origin: f32,
    tile_size: f32,
    gap: f32,
    area_size: f32,
) -> Vec<f32> {
    use elidex_plugin::background::BgRepeatAxis;

    if !origin.is_finite()
        || !gap.is_finite()
        || gap < 0.0
        || !tile_size.is_finite()
        || !area_size.is_finite()
        || tile_size <= 0.0
        || area_size <= 0.0
    {
        return vec![];
    }
    match mode {
        BgRepeatAxis::NoRepeat => vec![origin],
        BgRepeatAxis::Repeat | BgRepeatAxis::Round => {
            // CSS Backgrounds 3 §2.4. Start with the tile intersecting
            // zero. Adding a small tile to a large f32 can make no progress,
            // so limit the integer index before allocating either axis.
            let step = f64::from(tile_size) + f64::from(gap);
            let phase = f64::from(origin) % step;
            // Keep a negative phase when its tile still crosses zero.
            let first = if phase > f64::from(gap) {
                phase - step
            } else if phase <= -f64::from(tile_size) {
                phase + step
            } else {
                phase
            };
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            (0..MAX_TILES)
                .map(|index| (first + index as f64 * step) as f32)
                .take_while(|&pos| pos < area_size)
                .collect()
        }
        BgRepeatAxis::Space => {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let count = (area_size / tile_size).floor().min(10_000.0) as usize;
            if count == 0 {
                return vec![];
            }
            if count == 1 {
                // Single tile: use background-position (CSS Backgrounds L3 §2.4).
                return vec![origin];
            }
            #[allow(clippy::cast_precision_loss)]
            let spacing = (area_size - tile_size * count as f32) / (count - 1) as f32;
            #[allow(clippy::cast_precision_loss)]
            (0..count)
                .map(|i| i as f32 * (tile_size + spacing))
                .collect()
        }
    }
}

/// Compute gradient line start and end points from an angle and painting area.
///
/// CSS Images Level 3 §3.4.1: The gradient line passes through the center of
/// the painting area at the given angle, extending to the corners.
#[must_use]
fn gradient_line_from_angle(
    angle_deg: f32,
    area: &Rect,
) -> (vello::kurbo::Point, vello::kurbo::Point) {
    use std::f64::consts::PI;
    let aw = if area.size.width.is_finite() {
        area.size.width
    } else {
        0.0
    };
    let ah = if area.size.height.is_finite() {
        area.size.height
    } else {
        0.0
    };
    let ax = if area.origin.x.is_finite() {
        area.origin.x
    } else {
        0.0
    };
    let ay = if area.origin.y.is_finite() {
        area.origin.y
    } else {
        0.0
    };
    let cx = f64::from(ax + aw / 2.0);
    let cy = f64::from(ay + ah / 2.0);
    let w = f64::from(aw);
    let h = f64::from(ah);

    // CSS angle: 0deg = to top, 90deg = to right (clockwise from top)
    let angle_deg = if angle_deg.is_finite() {
        angle_deg
    } else {
        0.0
    };
    let rad = f64::from(angle_deg) * PI / 180.0;
    let sin = rad.sin();
    let cos = rad.cos();

    // Half-length of gradient line (extends to box corners)
    let half_len = f64::midpoint(w * sin.abs(), h * cos.abs());

    let start = vello::kurbo::Point::new(cx - sin * half_len, cy + cos * half_len);
    let end = vello::kurbo::Point::new(cx + sin * half_len, cy - cos * half_len);
    (start, end)
}

/// Convert a [`DisplayList`] into a Vello [`Scene`].
///
/// The `font_cache` maps `Arc<Vec<u8>>` pointer identity to Vello `FontData`.
/// Keeping this cache across frames preserves Vello's internal glyph cache,
/// which keys on `Blob` ID.
///
/// # Safety of raw pointer keys
///
/// The `Arc<Vec<u8>>` references in `display_list` must outlive the returned
/// `FontData` entries (they do, since `FontData` clones the data into its own
/// `Blob`).
#[allow(clippy::too_many_lines)]
// Single match dispatcher over display list item variants.
pub(crate) fn build_scene(
    scene: &mut Scene,
    display_list: &DisplayList,
    font_cache: &mut HashMap<*const Vec<u8>, FontData>,
) {
    build_scene_with_transform(scene, display_list, font_cache, Affine::IDENTITY);
}

/// Sub-transform for an iframe `SubDisplayList`: compose the iframe `offset`
/// (parent CSS px) **inside** the parent transform via `pre_translate`, so the
/// offset inherits the parent's scale. `then_translate` would add the offset in
/// physical-surface space *after* the parent scale, leaving the iframe at raw
/// CSS-px coordinates under a scaled content root — at scale 2 an iframe at
/// `x = 100` CSS px would paint at `x = 100` physical px instead of `x = 200`,
/// while normal items (`parent × local`) scale correctly. Both the clip layer and
/// the recursive sub-list use this single transform, keeping them aligned.
fn iframe_sub_transform(current: Affine, offset: Point) -> Affine {
    current.pre_translate(vello::kurbo::Vec2::new(
        f64::from(offset.x),
        f64::from(offset.y),
    ))
}

/// Build a Vello scene from a display list with an initial base transform.
///
/// Used by `SubDisplayList` rendering to apply the iframe offset transform
/// so that all items in the sub-list are drawn at the correct position.
#[allow(clippy::too_many_lines)]
fn build_scene_with_transform(
    scene: &mut Scene,
    display_list: &DisplayList,
    font_cache: &mut HashMap<*const Vec<u8>, FontData>,
    base_transform: Affine,
) {
    debug_assert_eq!(
        display_list
            .iter()
            .filter(|i| matches!(i, DisplayItem::PushClip { .. }))
            .count(),
        display_list
            .iter()
            .filter(|i| matches!(i, DisplayItem::PopClip))
            .count(),
        "PushClip/PopClip must be balanced in display list"
    );
    debug_assert_eq!(
        display_list
            .iter()
            .filter(|i| matches!(i, DisplayItem::PushTransform { .. }))
            .count(),
        display_list
            .iter()
            .filter(|i| matches!(i, DisplayItem::PopTransform))
            .count(),
        "PushTransform/PopTransform must be balanced in display list"
    );
    debug_assert_eq!(
        display_list
            .iter()
            .filter(|i| matches!(i, DisplayItem::PushScrollOffset { .. }))
            .count(),
        display_list
            .iter()
            .filter(|i| matches!(i, DisplayItem::PopScrollOffset))
            .count(),
        "PushScrollOffset/PopScrollOffset must be balanced in display list"
    );

    let mut transform_stack: Vec<Affine> = vec![base_transform];
    let mut skipped_push_count: u32 = 0;

    for item in display_list.iter() {
        let current_transform = *transform_stack
            .last()
            .expect("transform stack is never empty");
        match item {
            DisplayItem::SolidRect { rect, color } => {
                let vello_rect = to_vello_rect(rect);
                let vello_color = convert_color(*color);
                scene.fill(
                    Fill::NonZero,
                    current_transform,
                    vello_color,
                    None,
                    &vello_rect,
                );
            }
            DisplayItem::RoundedRect { rect, radii, color } => {
                let vello_rect = to_vello_rect(rect);
                let rounded = vello_rect.to_rounded_rect(to_vello_radii(radii));
                let vello_color = convert_color(*color);
                scene.fill(
                    Fill::NonZero,
                    current_transform,
                    vello_color,
                    None,
                    &rounded,
                );
            }
            DisplayItem::StrokedRoundedRect {
                rect,
                radii,
                stroke_width,
                color,
            } => {
                let vello_rect = to_vello_rect(rect);
                let rounded = vello_rect.to_rounded_rect(to_vello_radii(radii));
                let vello_color = convert_color(*color);
                let stroke = Stroke::new(f64::from(*stroke_width));
                scene.stroke(&stroke, current_transform, vello_color, None, &rounded);
            }
            DisplayItem::StyledBorderSegment {
                start,
                end,
                width,
                dashes,
                round_caps,
                color,
            } => {
                let vello_color = convert_color(*color);
                let mut stroke = Stroke::new(f64::from(*width));
                if !dashes.is_empty() {
                    let dash_pattern: Vec<f64> = dashes.iter().map(|d| f64::from(*d)).collect();
                    stroke = stroke.with_dashes(0.0, &dash_pattern);
                }
                if *round_caps {
                    stroke = stroke.with_caps(vello::kurbo::Cap::Round);
                }
                let mut path = BezPath::new();
                path.move_to(start.to_f64().to_tuple());
                path.line_to(end.to_f64().to_tuple());
                scene.stroke(&stroke, current_transform, vello_color, None, &path);
            }
            DisplayItem::RoundedBorderRing {
                outer_rect,
                outer_radii,
                inner_rect,
                inner_radii,
                color,
            } => {
                let outer = to_vello_rect(outer_rect).to_rounded_rect(to_vello_radii(outer_radii));
                let inner = to_vello_rect(inner_rect).to_rounded_rect(to_vello_radii(inner_radii));
                let mut path = BezPath::new();
                // Outer path (clockwise)
                for el in outer.path_elements(0.1) {
                    path.push(el);
                }
                // Inner path — same winding direction as outer, but EvenOdd fill
                // treats the overlapping region as "outside", creating the ring.
                for el in inner.path_elements(0.1) {
                    path.push(el);
                }
                let vello_color = convert_color(*color);
                scene.fill(Fill::EvenOdd, current_transform, vello_color, None, &path);
            }
            DisplayItem::Image {
                painting_area,
                pixels,
                image_width,
                image_height,
                position,
                size,
                repeat,
                gap,
                opacity,
            } => {
                if *image_width > 0
                    && *image_height > 0
                    && size.width > 0.0
                    && size.height > 0.0
                    && size.width.is_finite()
                    && size.height.is_finite()
                {
                    let clip = to_vello_rect(painting_area);
                    // Always clip to painting area (tiled images must not overflow)
                    scene.push_layer(
                        Fill::NonZero,
                        Mix::Normal,
                        if *opacity < 1.0 { *opacity } else { 1.0 },
                        current_transform,
                        &clip,
                    );
                    let blob = Blob::from(pixels.as_ref().clone());
                    let image = PenikoImageData {
                        data: blob,
                        format: ImageFormat::Rgba8,
                        alpha_type: ImageAlphaType::Alpha,
                        width: *image_width,
                        height: *image_height,
                    };
                    let image_dims = Vector::new(f64::from(*image_width), f64::from(*image_height));
                    let scale = size.to_vector_f64() / image_dims;

                    let tile_positions =
                        compute_tile_positions(painting_area, position, size, gap, repeat);
                    for tp in tile_positions {
                        let draw_pt = (painting_area.origin + tp).to_f64();
                        let transform = current_transform
                            * Affine::translate(draw_pt.to_tuple())
                            * Affine::scale_non_uniform(scale.x, scale.y);
                        scene.draw_image(&image, transform);
                    }
                    scene.pop_layer();
                }
            }
            DisplayItem::LinearGradient {
                painting_area,
                angle,
                stops,
                repeating,
                opacity,
            } => {
                let rect = to_vello_rect(painting_area);
                let (start, end) = gradient_line_from_angle(*angle, painting_area);
                let vello_stops: Vec<(f32, Color)> =
                    stops.iter().map(|(p, c)| (*p, convert_color(*c))).collect();
                let mut grad = Gradient::new_linear(start, end).with_stops(vello_stops.as_slice());
                if *repeating {
                    grad = grad.with_extend(Extend::Repeat);
                }
                let needs_layer = *opacity < 1.0;
                if needs_layer {
                    scene.push_layer(
                        Fill::NonZero,
                        Mix::Normal,
                        *opacity,
                        current_transform,
                        &rect,
                    );
                }
                scene.fill(Fill::NonZero, current_transform, &grad, None, &rect);
                if needs_layer {
                    scene.pop_layer();
                }
            }
            DisplayItem::RadialGradient {
                painting_area,
                center,
                radii,
                stops,
                repeating,
                opacity,
            } => {
                let rect = to_vello_rect(painting_area);
                let cx = f64::from(if center.x.is_finite() { center.x } else { 0.0 });
                let cy = f64::from(if center.y.is_finite() { center.y } else { 0.0 });
                let rx = f64::from(if radii.width.is_finite() {
                    radii.width
                } else {
                    0.0
                })
                .max(0.001);
                let ry = f64::from(if radii.height.is_finite() {
                    radii.height
                } else {
                    0.0
                })
                .max(0.001);
                let vello_stops: Vec<(f32, Color)> =
                    stops.iter().map(|(p, c)| (*p, convert_color(*c))).collect();
                // Use circular gradient with aspect transform for ellipses
                #[allow(clippy::cast_possible_truncation)]
                let r = rx.clamp(0.001, f64::from(f32::MAX)) as f32;
                let mut grad = Gradient::new_radial((cx, cy), r).with_stops(vello_stops.as_slice());
                if *repeating {
                    grad = grad.with_extend(Extend::Repeat);
                }
                let needs_layer = *opacity < 1.0;
                if needs_layer {
                    scene.push_layer(
                        Fill::NonZero,
                        Mix::Normal,
                        *opacity,
                        current_transform,
                        &rect,
                    );
                }
                // Apply aspect ratio transform for ellipse
                let aspect = ry / rx;
                let brush_transform = Affine::translate((cx, cy))
                    * Affine::scale_non_uniform(1.0, aspect)
                    * Affine::translate((-cx, -cy));
                scene.fill(
                    Fill::NonZero,
                    current_transform,
                    &grad,
                    Some(brush_transform),
                    &rect,
                );
                if needs_layer {
                    scene.pop_layer();
                }
            }
            DisplayItem::ConicGradient {
                painting_area,
                center,
                start_angle,
                end_angle,
                stops,
                repeating,
                opacity,
            } => {
                let rect = to_vello_rect(painting_area);
                let cx = f64::from(if center.x.is_finite() { center.x } else { 0.0 });
                let cy = f64::from(if center.y.is_finite() { center.y } else { 0.0 });
                // Convert degrees to turns for vello sweep gradient
                let vello_stops: Vec<(f32, Color)> = stops
                    .iter()
                    .map(|(p, c)| {
                        // p is in degrees; normalize to 0.0-1.0 within start..end range.
                        // Guard: NaN/zero range → all stops at 0.
                        let range = end_angle - start_angle;
                        let t = if range.is_finite() && range > 0.0 {
                            (p - start_angle) / range
                        } else {
                            0.0
                        };
                        (t, convert_color(*c))
                    })
                    .collect();
                let mut grad = Gradient::new_sweep((cx, cy), *start_angle, *end_angle)
                    .with_stops(vello_stops.as_slice());
                if *repeating {
                    grad = grad.with_extend(Extend::Repeat);
                }
                let needs_layer = *opacity < 1.0;
                if needs_layer {
                    scene.push_layer(
                        Fill::NonZero,
                        Mix::Normal,
                        *opacity,
                        current_transform,
                        &rect,
                    );
                }
                scene.fill(Fill::NonZero, current_transform, &grad, None, &rect);
                if needs_layer {
                    scene.pop_layer();
                }
            }
            DisplayItem::PushClip { rect, radii } => {
                let clip = to_vello_rect(rect);
                let all_zero = radii.iter().all(|r| *r == 0.0);
                if all_zero {
                    scene.push_layer(Fill::NonZero, Mix::Normal, 1.0, current_transform, &clip);
                } else {
                    let rounded = clip.to_rounded_rect(to_vello_radii(radii));
                    scene.push_layer(Fill::NonZero, Mix::Normal, 1.0, current_transform, &rounded);
                }
            }
            DisplayItem::PopClip => {
                scene.pop_layer();
            }
            DisplayItem::PushTransform { affine } => {
                // Cap stack depth and reject non-finite transforms to prevent
                // unbounded growth and NaN propagation in the transform stack.
                if transform_stack.len() < 256 && affine.iter().all(|v| v.is_finite()) {
                    let parent = *transform_stack
                        .last()
                        .expect("transform stack is never empty");
                    let local = Affine::new(*affine);
                    transform_stack.push(parent * local);
                } else {
                    skipped_push_count += 1;
                }
            }
            DisplayItem::PopTransform => {
                if skipped_push_count > 0 {
                    skipped_push_count -= 1;
                } else {
                    debug_assert!(
                        transform_stack.len() > 1,
                        "PopTransform without matching PushTransform"
                    );
                    if transform_stack.len() > 1 {
                        transform_stack.pop();
                    }
                }
            }
            DisplayItem::PushScrollOffset { scroll_offset } => {
                debug_assert!(scroll_offset.is_finite(), "scroll offset must be finite");
                if transform_stack.len() < 256 {
                    let parent = *transform_stack
                        .last()
                        .expect("transform stack is never empty");
                    let scroll = Affine::translate((-*scroll_offset).to_f64().to_tuple());
                    transform_stack.push(parent * scroll);
                } else {
                    skipped_push_count += 1;
                }
            }
            DisplayItem::PopScrollOffset => {
                if skipped_push_count > 0 {
                    skipped_push_count -= 1;
                } else if transform_stack.len() > 1 {
                    transform_stack.pop();
                }
            }
            DisplayItem::SubDisplayList { offset, clip, list } => {
                // Render iframe content: compose the iframe sub-transform
                // (`current_transform ∘ translate(offset)`, see
                // `iframe_sub_transform`), clip to the iframe box, then render the
                // sub-list under it.
                //
                // `push_layer` transforms the clip shape by the given transform, so
                // an iframe-local clip rect (0,0 to size) under the *sub-transform*
                // lands exactly at the iframe box without double-offsetting — the
                // clip and the sub-list share one transform, so they stay aligned
                // at every scale.
                let sub_transform = iframe_sub_transform(current_transform, *offset);
                let local_clip = vello::kurbo::Rect::new(
                    0.0,
                    0.0,
                    f64::from(clip.size.width),
                    f64::from(clip.size.height),
                );
                scene.push_layer(Fill::NonZero, Mix::Normal, 1.0, sub_transform, &local_clip);
                build_scene_with_transform(scene, list, font_cache, sub_transform);
                scene.pop_layer();
            }
            DisplayItem::Text {
                glyphs,
                font_blob,
                font_index,
                font_size,
                color,
            } => {
                let ptr = Arc::as_ptr(font_blob);
                let font_data = font_cache
                    .entry(ptr)
                    .or_insert_with(|| {
                        let blob = Blob::from(font_blob.as_ref().clone());
                        FontData::new(blob, *font_index)
                    })
                    .clone();
                let vello_color = convert_color(*color);

                let vello_glyphs: Vec<Glyph> = glyphs
                    .iter()
                    .map(|g| Glyph {
                        id: g.glyph_id,
                        x: g.position.x,
                        y: g.position.y,
                    })
                    .collect();

                scene
                    .draw_glyphs(&font_data)
                    .font_size(*font_size)
                    .transform(current_transform)
                    .brush(vello_color)
                    .draw(Fill::NonZero, vello_glyphs.into_iter());
            }
        }
    }
}

#[cfg(test)]
#[path = "vello_tests.rs"]
mod tests;
