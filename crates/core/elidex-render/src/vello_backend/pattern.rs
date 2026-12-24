//! CSS Backgrounds 3 §2.4. A single brush covers the visible repeats of a small tile.
use super::{
    to_vello_radii, to_vello_rect, Affine, Extend, Fill, ImageAlphaType, ImageFormat, Mix,
    PenikoImageData, Scene, VelloRect,
};
use crate::TilePattern;
use vello::peniko::{Brush, ImageBrush};
use vello_cpu::{Pixmap, RenderContext};

/// At most 1 MiB of premultiplied RGBA per cached period. Larger periods
/// usually cover the viewport in a few vector draws and can stay sharp.
const MAX_PERIOD_SIDE: f64 = 512.;

#[derive(Clone, Copy)]
struct Axis {
    first: f64,
    length: f64,
    step: f64,
    end: f64,
}

impl Axis {
    fn visible(origin: f64, length: f64, step: f64, start: f64, end: f64) -> Option<Self> {
        if length <= 0.
            || step < 0.
            || end <= start
            || ![origin, length, step, start, end]
                .iter()
                .all(|v| v.is_finite())
        {
            return None;
        }
        let first = if step == 0. {
            origin
        } else {
            // Reduce the phase before adding it to a distant viewport origin.
            let phase = (origin % step - start % step).rem_euclid(step);
            start
                + if phase > step - length {
                    phase - step
                } else {
                    phase
                }
        };
        (first < end && first + length > start).then_some(Self {
            first,
            length,
            step,
            end,
        })
    }

    // For the vector fallback a very tall tile can have a subpixel width
    // (and vice versa). Sample at device resolution on the short axis
    // instead of enumerating an unbounded number of invisible periods.
    fn device_samples(self, pixel: f64) -> Self {
        if self.repeats() && self.step < pixel {
            Self {
                step: pixel,
                length: pixel * (self.length / self.step),
                ..self
            }
        } else {
            self
        }
    }

    fn repeats(self) -> bool {
        self.step > 0. && self.first + self.step < self.end
    }
    fn period(self) -> f64 {
        if self.step > 0. {
            self.step
        } else {
            self.length
        }
    }
    fn extend(self) -> Extend {
        if self.step > 0. {
            Extend::Repeat
        } else {
            Extend::Pad
        }
    }
    #[allow(clippy::cast_precision_loss)] // use the integer tile index, not accumulated f32 steps
    fn positions(self) -> impl Iterator<Item = f64> {
        std::iter::successors(Some(0_u64), move |&i| (self.step > 0.).then(|| i + 1))
            .map(move |i| self.first + i as f64 * self.step)
            .take_while(move |&x| x < self.end)
    }
}

fn rasterize(
    tile: VelloRect,
    period: (f64, f64),
    dims: (u16, u16),
    paint: &Brush,
    brush: Affine,
) -> PenikoImageData {
    let (w, h) = dims;
    let mut ctx = RenderContext::new(w, h);
    let map = Affine::scale_non_uniform(f64::from(w) / period.0, f64::from(h) / period.1)
        * Affine::translate((-tile.x0, -tile.y0));
    ctx.set_transform(map);
    ctx.set_paint_transform(brush);
    match paint {
        Brush::Gradient(grad) => ctx.set_paint(grad.clone()),
        Brush::Image(img) => ctx.set_paint(vello_cpu::Image {
            image: vello_cpu::ImageSource::from_peniko_image_data(&img.image),
            sampler: img.sampler,
        }),
        Brush::Solid(c) => ctx.set_paint(*c),
    }
    ctx.fill_rect(&tile);
    ctx.flush();
    let mut pixels = Pixmap::new(w, h);
    ctx.render_to_pixmap(&mut pixels);
    PenikoImageData {
        data: pixels.data_as_u8_slice().to_vec().into(),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::AlphaPremultiplied,
        width: w.into(),
        height: h.into(),
    }
}

fn texture(
    pattern: &TilePattern,
    transform: Affine,
    paint: &Brush,
    brush: Affine,
    x: Axis,
    y: Axis,
) -> Option<PenikoImageData> {
    if let Brush::Image(image) = paint {
        if x.period() == x.length && y.period() == y.length {
            return Some(image.image.clone());
        }
        if image.image.width > u32::from(u16::MAX) || image.image.height > u32::from(u16::MAX) {
            return None;
        }
    }
    let cache = pattern.raster.as_ref()?;
    let [xx, yx, xy, yy, _, _] = transform.as_coeffs();
    let w = (xx.hypot(yx) * x.period()).ceil().max(1.);
    let h = (xy.hypot(yy) * y.period()).ceil().max(1.);
    if w.max(h) > MAX_PERIOD_SIDE {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let dims = (w as u16, h as u16);
    let mut slot = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(image) = slot.as_ref() {
        if (image.width, image.height) == (dims.0.into(), dims.1.into()) {
            return Some(image.clone());
        }
    }
    let image = rasterize(
        to_vello_rect(&pattern.tile),
        (x.period(), y.period()),
        dims,
        paint,
        brush,
    );
    *slot = Some(image.clone());
    Some(image)
}

fn placement(x: Axis, y: Axis, image: &PenikoImageData) -> Affine {
    // Map the integer raster back to the exact CSS period. Never advance by rounded pixels.
    let scale = Affine::scale_non_uniform(
        x.period() / f64::from(image.width),
        y.period() / f64::from(image.height),
    );
    Affine::translate((x.first, y.first)) * scale
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    scene: &mut Scene,
    transform: Affine,
    viewport: VelloRect,
    clip: VelloRect,
    pattern: &TilePattern,
    opacity: f32,
    paint: &Brush,
    brush: Affine,
) {
    let tile = to_vello_rect(&pattern.tile);
    if !transform.is_finite()
        || viewport.is_zero_area()
        || transform.determinant() == 0.
        || clip.width() <= 0.
        || clip.height() <= 0.
    {
        return;
    }
    let visible = clip.intersect(transform.inverse().transform_rect_bbox(viewport));
    let Some(x) = Axis::visible(
        tile.x0,
        f64::from(pattern.tile.size.width),
        pattern.step.width.into(),
        visible.x0,
        visible.x1,
    ) else {
        return;
    };
    let Some(y) = Axis::visible(
        tile.y0,
        f64::from(pattern.tile.size.height),
        pattern.step.height.into(),
        visible.y0,
        visible.y1,
    ) else {
        return;
    };
    let rounded = pattern.radii.iter().any(|r| *r > 0.);
    if rounded || opacity < 1. {
        scene.push_layer(
            Fill::NonZero,
            Mix::Normal,
            opacity,
            transform,
            &clip.to_rounded_rect(to_vello_radii(&pattern.radii)),
        );
    }
    let image = if x.repeats() || y.repeats() {
        texture(pattern, transform, paint, brush, x, y)
    } else {
        None
    };
    if let Some(image) = image {
        let matrix = placement(x, y, &image);
        let tiled = ImageBrush::new(image)
            .with_x_extend(x.extend())
            .with_y_extend(y.extend());
        let mut bounds = visible;
        if x.step == 0. {
            bounds.x0 = bounds.x0.max(x.first);
            bounds.x1 = bounds.x1.min(x.first + x.length);
        }
        if y.step == 0. {
            bounds.y0 = bounds.y0.max(y.first);
            bounds.y1 = bounds.y1.min(y.first + y.length);
        }
        scene.fill(Fill::NonZero, transform, &tiled, Some(matrix), &bounds);
    } else {
        let [xx, yx, xy, yy, _, _] = transform.as_coeffs();
        let sx = x.device_samples(1. / xx.hypot(yx));
        let sy = y.device_samples(1. / xy.hypot(yy));
        let scale = Affine::scale_non_uniform(sx.length / x.length, sy.length / y.length);
        for top in sy.positions() {
            for left in sx.positions() {
                let at = Affine::translate((left, top))
                    * scale
                    * Affine::translate((-tile.x0, -tile.y0));
                let rect =
                    VelloRect::new(left, top, left + sx.length, top + sy.length).intersect(visible);
                scene.fill(Fill::NonZero, transform, paint, Some(at * brush), &rect);
            }
        }
    }
    if rounded || opacity < 1. {
        scene.pop_layer();
    }
}

#[cfg(test)]
mod tests;
