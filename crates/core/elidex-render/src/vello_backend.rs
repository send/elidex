//! Vello GPU rendering backend.
//!
//! Converts a [`Picture`] into a Vello [`Scene`] and renders it to
//! a `wgpu::Texture` using Vello's GPU compute pipeline.

use std::num::NonZeroUsize;

use vello::kurbo::{Affine, BezPath, Rect as VelloRect, Shape, Stroke};
use vello::peniko::{
    Color, Extend, Fill, Gradient, ImageAlphaType, ImageData as PenikoImageData, ImageFormat, Mix,
};
use vello::{AaConfig, AaSupport, Glyph, RenderParams, Renderer, RendererOptions, Scene};
use wgpu::{Device, Queue, Texture, TextureDescriptor, TextureFormat, TextureUsages};

#[cfg(test)]
use elidex_plugin::Vector;
use elidex_plugin::{CssColor, Point, Rect, Size, MAX_IFRAME_DEPTH};
use vello::peniko::{Brush, ImageBrush};

use crate::display_list::{DisplayItem, DisplayList};
use crate::picture::Picture;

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
/// Holds the Vello `Renderer` and a reusable `Scene` to avoid per-frame
/// allocations.
pub struct VelloRenderer {
    renderer: Renderer,
    scene: Scene,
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
        })
    }

    /// Render a picture to a newly created `Rgba8Unorm` texture.
    ///
    /// The returned texture has `STORAGE_BINDING | TEXTURE_BINDING` usage
    /// flags, suitable for blitting to a surface via [`wgpu::util::TextureBlitter`].
    ///
    /// Zero-size dimensions are clamped to 1 pixel.
    pub fn render(
        &mut self,
        device: &Device,
        queue: &Queue,
        picture: &Picture,
        width: u32,
        height: u32,
        content: Option<ContentPlacement>,
    ) -> Result<Texture, vello::Error> {
        // Clamp to 1×1 to avoid wgpu validation errors on zero-size textures.
        let width = width.max(1);
        let height = height.max(1);

        // Build the Vello scene from the picture. With a `ContentPlacement`,
        // the content is painted under `translate(offset) ∘ scale` and clipped to
        // the content-area physical rect — the offset/scale live in the scene
        // transform, not the blit (which stays full-surface). The chrome-reserved
        // region outside the clip keeps `base_color`. Without it (legacy/inline),
        // the list is painted full-surface at the identity transform.
        self.scene.reset();
        let surface = VelloRect::new(0., 0., f64::from(width), f64::from(height));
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
                build_picture(
                    &mut self.scene,
                    picture,
                    cp.base_transform(),
                    surface.intersect(cp.clip_rect()),
                );
                self.scene.pop_layer();
            }
            None => {
                build_picture(&mut self.scene, picture, Affine::IDENTITY, surface);
            }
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
            usage: TextureUsages::STORAGE_BINDING
                | TextureUsages::TEXTURE_BINDING
                | if cfg!(test) {
                    TextureUsages::COPY_SRC
                } else {
                    TextureUsages::empty()
                },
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

mod pattern;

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
    let cx = f64::from(ax) + f64::from(aw) / 2.0;
    let cy = f64::from(ay) + f64::from(ah) / 2.0;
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

#[cfg(test)]
pub(crate) fn build_scene(scene: &mut Scene, display_list: &DisplayList) {
    build_scene_with_transform(
        scene,
        display_list,
        &Picture::default(),
        Affine::IDENTITY,
        VelloRect::new(-1e9, -1e9, 1e9, 1e9),
        0,
    );
}

/// Build a Vello scene from a picture, the page's list first.
fn build_picture(scene: &mut Scene, picture: &Picture, transform: Affine, viewport: VelloRect) {
    build_scene_with_transform(scene, picture.page(), picture, transform, viewport, 0);
}

/// Transform for the list of a `Frame`: compose the iframe `offset`
/// (parent CSS px) **inside** the parent transform via `pre_translate`, so the
/// offset inherits the parent's scale. `then_translate` would add the offset in
/// physical-surface space *after* the parent scale, leaving the iframe at raw
/// CSS-px coordinates under a scaled content root — at scale 2 an iframe at
/// `x = 100` CSS px would paint at `x = 100` physical px instead of `x = 200`,
/// while normal items (`parent × local`) scale correctly. Both the clip layer and
/// the frame's list use this single transform, keeping them aligned.
fn iframe_sub_transform(current: Affine, offset: Point) -> Affine {
    current.pre_translate(vello::kurbo::Vec2::new(
        f64::from(offset.x),
        f64::from(offset.y),
    ))
}

/// Build a Vello scene from one display list with an initial base transform.
///
/// `picture` has the lists of the frames that `display_list` refers to. `depth` is the
/// number of frames around this list, 0 for the page.
#[allow(clippy::too_many_lines)]
fn build_scene_with_transform(
    scene: &mut Scene,
    display_list: &DisplayList,
    picture: &Picture,
    base_transform: Affine,
    viewport: VelloRect,
    depth: usize,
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

    let mut clips = Vec::new();
    let mut viewport = viewport;
    let mut transform_stack: Vec<Affine> = vec![base_transform];
    let mut skipped_push_count: u32 = 0;

    let mut items = display_list.0.iter();
    while let Some(item) = items.next() {
        // Compositing 1 §8.3. For one solid fill, compositing over
        // transparent black and scaling that result is exactly scaling
        // the brush alpha. Keep the same fill command and never distribute
        // the group alpha across multiple paints.
        let (item, fill_alpha) = match (item, items.as_slice()) {
            (
                DisplayItem::PushOpacity { alpha },
                [fill @ DisplayItem::SolidRect { .. }, DisplayItem::PopOpacity, rest @ ..],
            ) => {
                items = rest.iter();
                (fill, *alpha)
            }
            _ => (item, 1.0),
        };
        let current_transform = *transform_stack
            .last()
            .expect("transform stack is never empty");
        match item {
            DisplayItem::SolidRect { rect, color } => {
                let vello_rect = to_vello_rect(rect);
                let vello_color = convert_color(*color).multiply_alpha(fill_alpha);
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
                pattern,
                pixels,
                image_width,
                image_height,
            } => {
                if *image_width > 0 && *image_height > 0 {
                    let image = PenikoImageData {
                        data: pixels.clone(),
                        format: ImageFormat::Rgba8,
                        alpha_type: ImageAlphaType::Alpha,
                        width: *image_width,
                        height: *image_height,
                    };
                    let tile = to_vello_rect(&pattern.tile);
                    let brush = Affine::translate((tile.x0, tile.y0))
                        * Affine::scale_non_uniform(
                            f64::from(pattern.tile.size.width) / f64::from(*image_width),
                            f64::from(pattern.tile.size.height) / f64::from(*image_height),
                        );
                    pattern::draw(
                        scene,
                        current_transform,
                        viewport,
                        to_vello_rect(painting_area),
                        pattern,
                        &Brush::Image(ImageBrush::new(image)),
                        brush,
                    );
                }
            }
            DisplayItem::LinearGradient {
                painting_area,
                pattern,
                angle,
                stops,
                repeating,
            } => {
                let rect = to_vello_rect(painting_area);
                let (start, end) = gradient_line_from_angle(*angle, &pattern.tile);
                let vello_stops: Vec<(f32, Color)> =
                    stops.iter().map(|(p, c)| (*p, convert_color(*c))).collect();
                let mut grad = Gradient::new_linear(start, end).with_stops(vello_stops.as_slice());
                if *repeating {
                    grad = grad.with_extend(Extend::Repeat);
                }
                pattern::draw(
                    scene,
                    current_transform,
                    viewport,
                    rect,
                    pattern,
                    &Brush::Gradient(grad),
                    Affine::IDENTITY,
                );
            }
            DisplayItem::RadialGradient {
                painting_area,
                pattern,
                center,
                radii,
                stops,
                repeating,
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
                // Apply aspect ratio transform for ellipse
                let aspect = ry / rx;
                let brush_transform = Affine::translate((cx, cy))
                    * Affine::scale_non_uniform(1.0, aspect)
                    * Affine::translate((-cx, -cy));
                pattern::draw(
                    scene,
                    current_transform,
                    viewport,
                    rect,
                    pattern,
                    &Brush::Gradient(grad),
                    brush_transform,
                );
            }
            DisplayItem::ConicGradient {
                painting_area,
                pattern,
                center,
                start_angle,
                end_angle,
                stops,
                repeating,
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
                pattern::draw(
                    scene,
                    current_transform,
                    viewport,
                    rect,
                    pattern,
                    &Brush::Gradient(grad),
                    Affine::IDENTITY,
                );
            }
            DisplayItem::PushOpacity { alpha } => {
                let bounds = opacity_bounds(items.as_slice(), current_transform, viewport);
                scene.push_layer(
                    Fill::NonZero,
                    Mix::Normal,
                    *alpha,
                    Affine::IDENTITY,
                    &bounds,
                );
            }
            DisplayItem::PopOpacity => scene.pop_layer(),
            DisplayItem::PushClip { rect, radii } => {
                let clip = to_vello_rect(rect);
                clips.push(viewport);
                viewport = viewport.intersect(current_transform.transform_rect_bbox(clip));
                let all_zero = radii.iter().all(|r| *r == 0.0);
                if all_zero {
                    scene.push_layer(Fill::NonZero, Mix::Normal, 1.0, current_transform, &clip);
                } else {
                    let rounded = clip.to_rounded_rect(to_vello_radii(radii));
                    scene.push_layer(Fill::NonZero, Mix::Normal, 1.0, current_transform, &rounded);
                }
            }
            DisplayItem::PopClip => {
                viewport = clips.pop().unwrap_or(viewport);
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
            DisplayItem::PushScrollOffset { scroll_offset, .. } => {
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
            DisplayItem::Frame {
                navigable,
                offset,
                clip,
            } => {
                // A frame without a list shows nothing. The loader puts an error document,
                // which has no frames, at depth `MAX_IFRAME_DEPTH`, so a deeper reference
                // is only in a table whose lists refer to each other.
                let list = picture
                    .frame(navigable)
                    .filter(|_| depth < MAX_IFRAME_DEPTH);
                let Some(list) = list else { continue };
                // Render iframe content: compose the iframe sub-transform
                // (`current_transform ∘ translate(offset)`, see
                // `iframe_sub_transform`), clip to the iframe box, then render the
                // frame's list under it.
                //
                // `push_layer` transforms the clip shape by the given transform, so
                // an iframe-local clip rect (0,0 to size) under the *sub-transform*
                // lands exactly at the iframe box without double-offsetting — the
                // clip and the frame's list share one transform, so they stay aligned
                // at every scale.
                let sub_transform = iframe_sub_transform(current_transform, *offset);
                let local_clip = vello::kurbo::Rect::new(
                    0.0,
                    0.0,
                    f64::from(clip.size.width),
                    f64::from(clip.size.height),
                );
                scene.push_layer(Fill::NonZero, Mix::Normal, 1.0, sub_transform, &local_clip);
                build_scene_with_transform(
                    scene,
                    list,
                    picture,
                    sub_transform,
                    viewport.intersect(sub_transform.transform_rect_bbox(local_clip)),
                    depth + 1,
                );
                scene.pop_layer();
            }
            DisplayItem::Text {
                glyphs,
                font,
                font_size,
                color,
            } => {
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
                    .draw_glyphs(font)
                    .font_size(*font_size)
                    .transform(current_transform)
                    .brush(vello_color)
                    .draw(Fill::NonZero, vello_glyphs.into_iter());
            }
        }
    }
}

/// Tighten the layer to its painted area, including visible overflow.
/// Flat fills and patterns have known extents. For glyphs, strokes and
/// changes of coordinate system keep the physical clip as a conservative
/// bound. Stop at a nested group so each command is examined at most once.
fn opacity_bounds(items: &[DisplayItem], transform: Affine, viewport: VelloRect) -> VelloRect {
    // Prior layers still impose the exact clip, including partial pixels.
    let viewport = viewport.expand();
    let mut area: Option<VelloRect> = None;
    for item in items {
        let rect = match item {
            DisplayItem::SolidRect { rect, .. }
            | DisplayItem::RoundedRect { rect, .. }
            | DisplayItem::RoundedBorderRing {
                outer_rect: rect, ..
            }
            | DisplayItem::Image {
                painting_area: rect,
                ..
            }
            | DisplayItem::LinearGradient {
                painting_area: rect,
                ..
            }
            | DisplayItem::RadialGradient {
                painting_area: rect,
                ..
            }
            | DisplayItem::ConicGradient {
                painting_area: rect,
                ..
            }
            | DisplayItem::Frame { clip: rect, .. } => to_vello_rect(rect),
            DisplayItem::PushClip { .. } | DisplayItem::PopClip => continue,
            DisplayItem::PopOpacity => {
                // Fractional layer edges would apply edge coverage twice.
                return area.map_or(viewport, |r| {
                    transform
                        .transform_rect_bbox(r)
                        .expand()
                        .intersect(viewport)
                });
            }
            DisplayItem::PushOpacity { .. }
            | DisplayItem::Text { .. }
            | DisplayItem::StyledBorderSegment { .. }
            | DisplayItem::StrokedRoundedRect { .. }
            | DisplayItem::PushTransform { .. }
            | DisplayItem::PopTransform
            | DisplayItem::PushScrollOffset { .. }
            | DisplayItem::PopScrollOffset => return viewport,
        };
        area = Some(area.map_or(rect, |r| r.union(rect)));
    }
    viewport
}

#[cfg(test)]
#[path = "vello_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "vello_frame_tests.rs"]
mod frame_tests;
