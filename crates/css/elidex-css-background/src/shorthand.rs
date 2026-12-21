//! CSS Backgrounds 3 §2.10. Each longhand contributes one value per layer,
//! except for the single color on the final layer.

use cssparser::Parser;
use elidex_plugin::{CssPropertyHandler, CssValue, ParseError, PropertyDeclaration};

use crate::{parse, position, BackgroundHandler, BG_PROPERTIES};

pub(super) fn members() -> &'static [&'static str] {
    &BG_PROPERTIES[..BG_PROPERTIES.len() - 1]
}

pub(super) fn parse_background_shorthand(
    input: &mut Parser<'_, '_>,
) -> Result<Vec<PropertyDeclaration>, ParseError> {
    let mut columns: Vec<_> = members().iter().map(|_| Vec::new()).collect();
    loop {
        let layer = parse_layer(input)?;
        let more = input.try_parse(Parser::expect_comma).is_ok();
        if more && layer[0].is_some() {
            return Err(ParseError::simple("background color before final layer"));
        }
        for ((column, value), name) in columns.iter_mut().zip(layer).zip(members()) {
            if !more || *name != "background-color" {
                column.push(value.unwrap_or_else(|| BackgroundHandler.initial_value(name)));
            }
        }
        if !more {
            break;
        }
    }
    Ok(members()
        .iter()
        .zip(columns)
        .map(|(&name, values)| PropertyDeclaration::new(name, crate::layer_list(values)))
        .collect())
}

fn parse_layer(input: &mut Parser<'_, '_>) -> Result<[Option<CssValue>; 8], ParseError> {
    // Slots follow the declaration order in BG_PROPERTIES.
    let mut values = [const { None }; 8];
    let [color, image, position, size, repeat, origin, clip, attachment] = &mut values;
    let start = input.position();
    loop {
        if let Ok(value) = input.try_parse(parse::parse_bg_image) {
            set_once(image, value)?;
        } else if let Ok(value) = input.try_parse(parse::parse_bg_repeat) {
            set_once(repeat, value)?;
        } else if let Ok(value) = input.try_parse(parse::parse_attachment) {
            set_once(attachment, value)?;
        } else if let Ok(value) = input.try_parse(parse::parse_box_keyword) {
            if origin.is_none() {
                *origin = Some(value);
            } else {
                set_once(clip, value)?;
            }
        } else if let Ok(value) = input.try_parse(elidex_css::parse_color_with_currentcolor) {
            set_once(color, value)?;
        } else if let Ok(value) = input.try_parse(position::parse_bg_position) {
            set_once(position, value)?;
            if input.try_parse(|p| p.expect_delim('/')).is_ok() {
                *size = Some(parse::parse_bg_size(input)?);
            }
        } else {
            break;
        }
    }
    if input.position() == start {
        return Err(ParseError::simple("empty background layer"));
    }
    // The two visual boxes may be separated by other components.
    if clip.is_none() {
        clip.clone_from(origin);
    }
    Ok(values)
}

fn set_once(slot: &mut Option<CssValue>, value: CssValue) -> Result<(), ParseError> {
    if slot.replace(value).is_some() {
        return Err(ParseError::simple("duplicate background component"));
    }
    Ok(())
}

// CSSOM §6.7.2. Each comma-separated list must have the same length.
// A CSS parser skips nested blocks, including gradient and URL arguments.
fn layers(value: &str) -> Option<Vec<&str>> {
    let mut source = cssparser::ParserInput::new(value);
    let mut input = Parser::new(&mut source);
    input
        .parse_comma_separated(|p| {
            let start = p.position();
            while p.next().is_ok() {}
            let item = p.slice_from(start).trim();
            if item.is_empty() {
                return Err(p.new_custom_error::<(), ()>(()));
            }
            Ok(item)
        })
        .ok()
}

pub(super) fn serialize(pairs: &[(&str, &str)]) -> Option<String> {
    let [(_, color), rest @ ..] = pairs else {
        return None;
    };
    let columns = rest
        .iter()
        .map(|(_, value)| layers(value))
        .collect::<Option<Vec<_>>>()?;
    let [images, positions, sizes, repeats, origins, clips, attachments] = columns.as_slice()
    else {
        return None;
    };
    if columns.iter().any(|column| column.len() != images.len()) {
        return None;
    }
    // CSSOM §6.7.2 step 2: omit initial components unless required by
    // another component (size needs position, clip may need origin).
    let initial: Vec<_> = members()
        .iter()
        .map(|name| BackgroundHandler.initial_value(name).to_css_string())
        .collect();
    // Resolved colors and declared colors use different alpha precision.
    let initial_color = *color == initial[0]
        || *color == elidex_plugin::CssColor::TRANSPARENT.to_resolved_value_string();
    let mut result = Vec::new();
    for i in 0..images.len() {
        let mut layer = Vec::new();
        if images[i] != initial[1] {
            layer.push(images[i]);
        }
        if positions[i] != initial[2] || sizes[i] != initial[3] {
            layer.push(positions[i]);
            if sizes[i] != initial[3] {
                layer.extend(["/", sizes[i]]);
            }
        }
        if repeats[i] != initial[4] {
            layer.push(repeats[i]);
        }
        if attachments[i] != initial[7] {
            layer.push(attachments[i]);
        }
        if origins[i] != initial[5] || clips[i] != initial[6] {
            layer.push(origins[i]);
            if clips[i] != origins[i] {
                layer.push(clips[i]);
            }
        }
        if i + 1 == images.len() && !initial_color {
            layer.push(color);
        }
        if layer.is_empty() {
            layer.push("none");
        }
        result.push(layer.join(" "));
    }
    Some(result.join(", "))
}
