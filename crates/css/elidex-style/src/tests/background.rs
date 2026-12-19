//! Background shorthand through stylesheet parsing and the actual cascade.

use super::*;
use elidex_css::parse_stylesheet_with_registry;
use elidex_plugin::background::{BackgroundImage, BgRepeatAxis};

fn resolve_background(value: &str) -> ComputedStyle {
    let registry = default_css_property_registry();
    let seed = parse_stylesheet_with_registry(
        "body { background-color: red; background-image: url(prior.png) }",
        Origin::Author,
        registry,
    );
    let sheet = parse_stylesheet_with_registry(
        &format!("body {{ background: {value} }}"),
        Origin::Author,
        registry,
    );
    let (mut dom, _, _, body) = build_simple_dom();
    resolve_styles(&mut dom, &[&seed, &sheet], Size::new(800., 600.));
    get_style(&dom, body)
}

#[test]
fn background_shorthand_image_and_reset() {
    let mut failed = Vec::new();
    for value in [
        "url(a.png) no-repeat",
        "#fff url(a.png)",
        "linear-gradient(red, blue)",
        "none",
        "none none",
        "red url(a.png), none",
    ] {
        let style = resolve_background(value);
        let layers = style.background_layers.as_deref().unwrap_or_default();
        let expected = match value {
            "none" => layers.is_empty() && style.background_color == CssColor::TRANSPARENT,
            "none none" | "red url(a.png), none" => {
                matches!(layers, [layer] if layer.image == BackgroundImage::Url("prior.png".into()))
                    && style.background_color == CssColor::RED
            }
            "#fff url(a.png)" => {
                matches!(layers, [layer] if layer.image == BackgroundImage::Url("a.png".into()))
                    && style.background_color == CssColor::WHITE
            }
            "url(a.png) no-repeat" => {
                matches!(layers, [layer] if layer.image == BackgroundImage::Url("a.png".into())
                    && layer.repeat.x == BgRepeatAxis::NoRepeat && layer.repeat.y == BgRepeatAxis::NoRepeat)
                    && style.background_color == CssColor::TRANSPARENT
            }
            "linear-gradient(red, blue)" => {
                matches!(layers, [layer] if matches!(layer.image, BackgroundImage::LinearGradient(_)))
                    && style.background_color == CssColor::TRANSPARENT
            }
            _ => unreachable!(),
        };
        if !expected {
            failed.push(format!("{value}: {:?} {layers:?}", style.background_color));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
