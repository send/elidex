//! CSS Animations 1 §§3, 3.1: offsets and interval timing belong to each animated property.
use crate::{
    instance::KeyframeSample,
    parse::{IntervalTiming, KeyframesRule},
    timing::TimingFunction,
};
use elidex_plugin::{CssPropertyRegistry, CssValue, LengthUnit};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
struct Entry {
    frame: usize,
    declaration: usize,
}

#[derive(Debug)]
pub(super) struct IndexedRule {
    pub(super) rule: KeyframesRule,
    tracks: BTreeMap<String, Vec<Entry>>,
}

impl IndexedRule {
    pub(super) fn new(rule: KeyframesRule, registry: Option<&CssPropertyRegistry>) -> Self {
        let mut tracks = BTreeMap::<String, Vec<Entry>>::new();
        for (frame, block) in rule.keyframes.iter().enumerate() {
            for (declaration, decl) in block.declarations.iter().enumerate() {
                let members = if matches!(decl.value, CssValue::Pending(_)) {
                    elidex_css::declaration_members(&decl.property, registry)
                } else {
                    vec![decl.property.clone()]
                };
                for property in members {
                    let track = tracks.entry(property).or_default();
                    let entry = Entry { frame, declaration };
                    if let Some(last) = track.last_mut().filter(|last| last.frame == frame) {
                        *last = entry;
                    } else {
                        track.push(entry);
                    }
                }
            }
        }
        Self { rule, tracks }
    }

    // CSS Multicol 1 §§4.2, 4.4. Only explicit lengths need snapping.
    // Implicit and defaulted endpoints already come from computed style.
    fn endpoint_value<'a>(
        &'a self,
        name: &str,
        entry: Option<Entry>,
        target: &'a super::KeyframeTarget<'_>,
    ) -> Option<std::borrow::Cow<'a, CssValue>> {
        use std::borrow::Cow::{Borrowed, Owned};
        let value = if let Some(entry) = entry {
            let frame = &self.rule.keyframes[entry.frame];
            let specified = &frame.declarations[entry.declaration].value;
            match (name, specified) {
                (_, CssValue::Initial | CssValue::Inherit | CssValue::Unset) => {
                    Owned((target.defaulted)(name, specified))
                }
                ("background-position" | "background-size", _)
                    if !matches!(specified, CssValue::Pending(_)) =>
                {
                    Owned(crate::interpolate::layers::computed(
                        name,
                        specified,
                        target.lengths,
                    ))
                }
                ("column-rule-width", CssValue::Length(..) | CssValue::Calc(_)) => {
                    Owned(CssValue::Length(
                        elidex_plugin::css_resolve::line_width::compute(specified, target.lengths),
                        LengthUnit::Px,
                    ))
                }
                _ => Borrowed(specified),
            }
        } else {
            Borrowed(target.underlying?.get(name)?)
        };
        // CSS Color 4 §6.4. The shell snapshots color for every styled
        // target. A caller with a partial snapshot can still supply the
        // inherited color, which is also the basis for color itself.
        if matches!(value.as_ref(), CssValue::Keyword(k) if k == "currentcolor") {
            if name != "color" {
                if let Some(color @ CssValue::Color(_)) =
                    target.underlying.and_then(|map| map.get("color"))
                {
                    return Some(Borrowed(color));
                }
            }
            return Some(Owned((target.defaulted)("color", &CssValue::Inherit)));
        }
        Some(value)
    }

    pub(super) fn sample(
        &self,
        sample: KeyframeSample,
        timing: Option<&TimingFunction>,
        target: &super::KeyframeTarget<'_>,
    ) -> Vec<(String, CssValue)> {
        let p = match sample {
            KeyframeSample::FillFrom => 0.0,
            KeyframeSample::FillTo => 1.0,
            KeyframeSample::Progress(p) => p.clamp(0.0, 1.0),
        };
        self.tracks
            .iter()
            .filter_map(|(name, entries)| {
                let offset = |entry: Entry| f64::from(self.rule.keyframes[entry.frame].offset);
                let reference = if name == "font-size" {
                    target.font_lengths
                } else {
                    target.lengths
                };
                let endpoint = |entry: Option<Entry>| {
                    let endpoint = self.endpoint_value(name, entry, target)?;
                    let value = endpoint.as_ref();
                    if let (Some(range), CssValue::Length(..) | CssValue::Calc(_)) =
                        (crate::apply::dimension_range(name), value)
                    {
                        use elidex_plugin::css_resolve::{
                            dimension_to_css_value, dimension_with_range,
                        };
                        return Some(dimension_to_css_value(dimension_with_range(
                            value, reference, range,
                        )));
                    }
                    Some(match value {
                        CssValue::Length(v, unit) => CssValue::Length(
                            elidex_plugin::css_resolve::resolve_length(*v, *unit, reference),
                            LengthUnit::Px,
                        ),
                        CssValue::TransformList(functions) => CssValue::TransformList(
                            functions
                                .iter()
                                .map(|f| {
                                    elidex_plugin::css_resolve::resolve_transform_func(f, reference)
                                })
                                .collect(),
                        ),
                        CssValue::Number(_) | CssValue::Calc(_)
                            if matches!(name.as_str(), "flex-grow" | "flex-shrink") =>
                        {
                            CssValue::Number(elidex_plugin::css_resolve::resolve_flex_factor(
                                value, reference,
                            )?)
                        }
                        CssValue::Calc(expr) => {
                            computed_math(name, expr, reference, target.line_height)
                                .unwrap_or_else(|| value.clone())
                        }
                        _ => value.clone(),
                    })
                };
                // CSS Animations 1 §§4.3, 4.8: backwards fill samples the
                // starting keyframe directly, including an implicit endpoint.
                let index = entries.partition_point(|entry| offset(*entry) <= p);
                let before = index.checked_sub(1).map(|i| entries[i]);
                if !matches!(sample, KeyframeSample::Progress(_)) {
                    let entry = before.filter(|entry| offset(*entry) == p);
                    return Some((name.clone(), endpoint(entry)?));
                }
                let after = entries.get(index).copied();
                let start = before.map_or(0., offset);
                let end = after.map_or(1., offset);
                let from = endpoint(before);
                let to = endpoint(after);
                let value = match (from, to) {
                    (Some(a), Some(b)) if end > start => {
                        let interval = before
                            .and_then(|e| self.rule.keyframes[e.frame].timing_function.as_ref())
                            .and_then(IntervalTiming::resolved)
                            .or(timing);
                        let t = (p - start) / (end - start);
                        crate::interpolate::interpolate(
                            &a,
                            &b,
                            interval.map_or(t, |f| f.sample(t)),
                            name,
                        )?
                    }
                    (Some(value), _) | (None, Some(value)) => value,
                    (None, None) => return None,
                };
                Some((name.clone(), value))
            })
            .filter(|(_, value)| !matches!(value, CssValue::Pending(_)))
            .collect()
    }
}

// CSS Values 4 §§10.11–12: compute endpoints before interpolation. Only
// font-relative percentages have their basis here.
fn computed_math(
    name: &str,
    expr: &elidex_plugin::CalcExpr,
    reference: &elidex_plugin::ResolveContext,
    line_height: f32,
) -> Option<CssValue> {
    use elidex_plugin::css_resolve::{absolute_calc, resolve_calc_expr};
    let px = if name == "vertical-align" {
        resolve_calc_expr(expr, line_height, reference)
    } else if matches!(name, "font-size" | "line-height") {
        resolve_calc_expr(expr, reference.em_base, reference)
    } else {
        absolute_calc(expr, reference)?
    };
    let signed = name.starts_with("margin-")
        || matches!(
            name,
            "top"
                | "right"
                | "bottom"
                | "left"
                | "vertical-align"
                | "letter-spacing"
                | "word-spacing"
                | "background-position"
        );
    Some(CssValue::Length(
        if signed { px } else { px.max(0.) },
        LengthUnit::Px,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::AnimationEngine, parse::parse_keyframes};

    #[test]
    fn backwards_fill_uses_last_declaration_at_start_offset() {
        let mut rule = parse_keyframes("fade", "from {opacity:0} to {opacity:1}");
        let mut later = rule.keyframes[0].clone();
        later.declarations[0].value = CssValue::Number(0.75);
        rule.keyframes.insert(1, later);
        let mut engine = AnimationEngine::new();
        engine.register_keyframes(rule);

        for sample in [KeyframeSample::FillFrom, KeyframeSample::Progress(0.0)] {
            assert_eq!(
                engine.keyframe_values("fade", sample, None, None),
                vec![("opacity".into(), CssValue::Number(0.75))]
            );
        }
    }

    #[test]
    fn currentcolor_uses_the_target_or_inherited_color_before_sampling() {
        use crate::engine::KeyframeTarget;
        use elidex_plugin::{CssColor, ResolveContext};
        use std::collections::HashMap;
        let mut engine = AnimationEngine::new();
        engine.register_keyframes(parse_keyframes("colors",
            "from {color:currentcolor; border-top-color:currentcolor; text-decoration-color:currentcolor}
             to {color:red; border-top-color:red; text-decoration-color:red}"));
        let ctx = ResolveContext::default();
        let blue = CssValue::Color(CssColor::BLUE);
        let black = CssValue::Color(CssColor::BLACK);
        let underlying = HashMap::from([("color".into(), blue)]);
        for snapshot in [Some(&underlying), None] {
            let target = KeyframeTarget {
                line_height: 16.,
                lengths: &ctx,
                font_lengths: &ctx,
                underlying: snapshot,
                defaulted: &|name, keyword| {
                    assert_eq!((name, keyword), ("color", &CssValue::Inherit));
                    black.clone()
                },
            };
            let values = engine.keyframe_values_for_target("colors", 0.5, None, &target);
            let inherited = CssValue::Color(CssColor::rgb(128, 0, 0));
            assert!(
                values.contains(&("color".into(), inherited.clone())),
                "{values:?}"
            );
            let expected = if snapshot.is_some() {
                CssValue::Color(CssColor::rgb(128, 0, 128))
            } else {
                inherited
            };
            for name in ["border-top-color", "text-decoration-color"] {
                assert!(
                    values.contains(&(name.into(), expected.clone())),
                    "{values:?}"
                );
            }
        }
    }
}
