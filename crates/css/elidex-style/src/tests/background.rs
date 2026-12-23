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
        let layers = style.backgrounds().layers().collect::<Vec<_>>();
        let layers = layers.as_slice();
        let expected = match value {
            "none" => {
                matches!(layers,[layer] if *layer.image==BackgroundImage::None)
                    && style.background_color == CssColor::TRANSPARENT
            }
            "none none" | "red url(a.png), none" => {
                matches!(layers, [layer] if *layer.image == BackgroundImage::Url("prior.png".into()))
                    && style.background_color == CssColor::RED
            }
            "#fff url(a.png)" => {
                matches!(layers, [layer] if *layer.image == BackgroundImage::Url("a.png".into()))
                    && style.background_color == CssColor::WHITE
            }
            "url(a.png) no-repeat" => {
                matches!(layers, [layer] if *layer.image == BackgroundImage::Url("a.png".into())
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

#[test]
fn background_registered_members_and_csswide() {
    let registry = Some(default_css_property_registry());
    let members = elidex_css::declaration_members("background", registry);
    assert_eq!(members.len(), 8);
    for text in ["red", "#ff0000", "inherit", "currentcolor"] {
        let decls = elidex_css::parse_value_for_property("background", text, registry).unwrap();
        assert!(decls.iter().map(|d| &d.property).eq(&members));
        match text {
            "inherit" => assert!(decls.iter().all(|d| d.value == CssValue::Inherit)),
            "currentcolor" => assert_eq!(decls[0].value, CssValue::Keyword("currentcolor".into())),
            _ => assert_eq!(decls[0].value, CssValue::Color(CssColor::RED)),
        }
    }
    for invalid in [
        "red blue",
        "fixed local",
        "center / cover / auto",
        "repeat-x repeat-y",
        "border-box padding-box content-box",
        "none,",
        ",none",
        "none,,none",
        "red, none",
        "none url(a)",
        "center center center",
        "left right",
    ] {
        assert!(
            elidex_css::parse_value_for_property("background", invalid, registry).is_none(),
            "{invalid}"
        );
    }
}

#[test]
fn background_layers_keep_pairs_and_nested_commas() {
    use elidex_plugin::background::{BgPositionAxis, BgSize, BoxArea};
    let text = "linear-gradient(red, blue) center / cover content-box no-repeat repeat border-box, url(b.png) top / 20px auto repeat-x #fff";
    let style = resolve_background(text);
    assert_eq!(style.background_color, CssColor::WHITE);
    let layers = style.backgrounds().layers().collect::<Vec<_>>();
    assert_eq!(layers.len(), 2);
    assert_eq!(*layers[0].size, BgSize::Cover);
    assert_eq!(layers[0].position.y, BgPositionAxis::Percentage(50.0));
    assert_eq!(layers[0].repeat.x, BgRepeatAxis::NoRepeat);
    assert_eq!(layers[0].repeat.y, BgRepeatAxis::Repeat);
    assert_eq!(layers[0].origin, BoxArea::ContentBox);
    assert_eq!(layers[0].clip, BoxArea::BorderBox);
    assert_eq!(layers[1].position.x, BgPositionAxis::Percentage(50.0));
    assert_eq!(layers[1].position.y, BgPositionAxis::Percentage(0.0));
    assert_eq!(layers[1].repeat.y, BgRepeatAxis::NoRepeat);
    let registry = default_css_property_registry();
    let inline =
        elidex_css::parse_inline_style(&format!("background: {text} !important"), Some(registry));
    let read = |mixed: bool| {
        serialize_shorthand_value(registry, "background", |name| {
            inline.get(name).map(|s| {
                (
                    s.to_owned(),
                    inline.is_important(name) && !(mixed && name == "background-size"),
                )
            })
        })
    };
    assert!(read(true).is_none());
    let value = read(false).unwrap();
    let parse = |s| elidex_css::parse_value_for_property("background", s, Some(registry)).unwrap();
    assert_eq!(parse(text), parse(&value));
    let stored = elidex_css::parse_inline_style(&inline.css_text(), Some(registry));
    assert_eq!(inline.css_text(), stored.css_text());
}

#[test]
fn background_substitution_and_recovery_preserve_image() {
    let registry = default_css_property_registry();
    let sheet = parse_stylesheet_with_registry(
        "body { --bg: url(x.png) center / cover no-repeat; background: var(--bg); background: red, none; color: blue }",
        Origin::Author,
        registry,
    );
    let (mut dom, _, _, body) = build_simple_dom();
    resolve_styles(&mut dom, &[&sheet], Size::new(800., 600.));
    let style = get_style(&dom, body);
    assert_eq!(style.color, CssColor::BLUE);
    let layers = style.backgrounds().layers().collect::<Vec<_>>();
    assert_eq!(*layers[0].image, BackgroundImage::Url("x.png".into()));
    assert_eq!(*layers[0].size, elidex_plugin::background::BgSize::Cover);
}

#[test]
fn background_omits_initial_components_and_round_trips_all_members() {
    let registry = default_css_property_registry();
    for (input, expected) in [
        ("red", "{color}"),
        ("#f00", "{color}"),
        ("none", "none"),
        ("none, none red", "none, {color}"),
        ("padding-box border-box", "none"),
        ("border-box border-box", "border-box"),
        ("content-box padding-box", "content-box padding-box"),
        ("0% 0% / 10px", "0% 0% / 10px auto"),
        ("center / cover", "center center / cover"),
        ("url(x.png) no-repeat", "url(\"x.png\") no-repeat"),
    ] {
        let style = elidex_css::parse_inline_style(&format!("background: {input}"), Some(registry));
        let value = serialize_shorthand_value(registry, "background", |key| {
            style.get(key).map(|s| (s.to_owned(), false))
        })
        .unwrap();
        let color = style.get("background-color").unwrap();
        assert_eq!(value, expected.replace("{color}", color), "{input}");
        let parse = |text| {
            elidex_css::parse_value_for_property("background", text, Some(registry)).unwrap()
        };
        let original = parse(input);
        assert_eq!(original.len(), 8);
        assert_eq!(original, parse(&value));
    }
}

#[test]
fn background_size_rejects_non_lengths() {
    let registry = Some(default_css_property_registry());
    for value in ["1s", "2deg", "1bogus", "-1px", "-10%"] {
        assert!(elidex_css::parse_value_for_property(
            "background-size",
            &format!("20px, {value}"),
            registry
        )
        .is_none());
        assert_eq!(
            resolve_background(&format!("0 / {value} blue")).background_color,
            CssColor::RED
        );
    }
}

fn background_sheet(css: &str) -> ComputedStyle {
    let sheet =
        parse_stylesheet_with_registry(css, Origin::Author, default_css_property_registry());
    let (mut dom, _, _, body) = build_simple_dom();
    resolve_styles(&mut dom, &[&sheet], Size::new(800., 600.));
    get_style(&dom, body)
}

#[test]
fn computed_background_none_layers_and_shorthand() {
    let style =
        resolve_background("none center / cover, none right bottom no-repeat content-box red");
    let read = |name| serialize_resolved_value(name, &style);
    assert_eq!(read("background-image"), "none, none");
    assert_eq!(read("background-position"), "50% 50%, 100% 100%");
    assert_eq!(read("background-size"), "cover, auto auto");
    assert_eq!(read("background-clip"), "border-box, content-box");
    assert_eq!(
        read("background"),
        format!(
            "50% 50% / cover, 100% 100% no-repeat content-box {}",
            read("background-color")
        )
    );
}

#[test]
fn computed_background_keeps_unmatched_lists() {
    for images in ["none", "none, none, none"] {
        let style = background_sheet(&format!("body {{background-image:{images};background-size:10px, cover; background-clip:content-box, padding-box; background-repeat:space}}"));
        let read = |name| serialize_resolved_value(name, &style);
        assert_eq!(read("background-size"), "10px auto, cover");
        assert_eq!(read("background-clip"), "content-box, padding-box");
        assert_eq!(read("background-repeat"), "space");
        assert_eq!(read("background"), "");
    }
}

#[test]
fn computed_background_inherits_resolved_units_without_images() {
    let style = background_sheet("html {font-size:20px; background-position:1em 2em; background-size:3em 4em} body {font-size:10px; background-position:inherit; background-size:inherit}");
    assert_eq!(
        serialize_resolved_value("background-position", &style),
        "20px 40px"
    );
    assert_eq!(
        serialize_resolved_value("background-size", &style),
        "60px 80px"
    );
}

#[test]
fn computed_background_deferred_percentages_and_specified_keywords() {
    let inline = elidex_css::parse_inline_style(
        "background:top left / 10px",
        Some(default_css_property_registry()),
    );
    assert_eq!(inline.get("background-position"), Some("left top"));
    let style = background_sheet(
        "body {font-size:20px; background:calc(50% - 1em) top / calc(25% + 2em) auto}",
    );
    assert_eq!(
        serialize_resolved_value("background-position", &style),
        "calc(50% - 20px) 0%"
    );
    assert_eq!(
        serialize_resolved_value("background-size", &style),
        "calc(25% + 40px) auto"
    );
}

#[test]
fn calc_unknown_basis_preserves_zero_terms() {
    let style=background_sheet("body {background-position:calc(100% - 100% + 1px) calc(0%);background-size:calc(50% + 0px) calc(0% - 5px)}");
    assert_eq!(
        serialize_resolved_value("background-position", &style),
        "calc(0% + 1px) 0%"
    );
    assert_eq!(
        serialize_resolved_value("background-size", &style),
        "calc(50% + 0px) calc(0% - 5px)"
    );
}

#[test]
fn background_comparisons_use_signed_image_differences() {
    let style=background_sheet("body {background-position:calc(min(50%, 40px) + 2px) min(25%,75%);background-size:calc(max(-8px,-4px) + 6px) auto}");
    let p = &style.backgrounds().positions.values()[0];
    let (
        elidex_plugin::background::BgPositionAxis::Deferred(x),
        elidex_plugin::background::BgPositionAxis::Deferred(y),
    ) = (&p.x, &p.y)
    else {
        panic!("{p:?}")
    };
    for (basis, expected) in [(200., 42.), (40., 22.), (-40., -18.), (0., 2.)] {
        assert_eq!(x.used_value(Some(basis)), Some(expected));
    }
    assert_eq!(x.used_value(None), None);
    assert_eq!(y.used_value(Some(-40.)), Some(-30.));
    assert_eq!(
        serialize_resolved_value("background-size", &style),
        "2px auto"
    );
}
