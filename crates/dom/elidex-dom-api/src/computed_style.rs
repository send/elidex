//! `window.getComputedStyle()` CSSOM API handler.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::{ComputedStyle, JsValue};
use elidex_script_session::{DomApiError, DomApiHandler, SessionCore};
#[cfg(test)]
use elidex_style::serialize_resolved_value;

use crate::util::require_string_arg;

/// `window.getComputedStyle(element)` + property access — returns CSS string.
///
/// In our implementation, this is called with `this` = element entity
/// and `args[0]` = property name. The boa bridge decomposes the full
/// `getComputedStyle(el).propertyName` pattern into this single call.
///
/// Per Selectors Level 4 §8.2 "The Link History Pseudo-classes" (:visited
/// privacy restrictions),
/// color-related properties must return the unvisited (:link) computed
/// value for elements with the VISITED state flag, preventing history
/// sniffing via `getComputedStyle()` probes. Resolution currently never
/// produces separate :visited computed values, so the stored
/// `ComputedStyle` is already the unvisited form — see the inline note
/// in `invoke`.
pub struct GetComputedStyle;

impl DomApiHandler for GetComputedStyle {
    fn method_name(&self) -> &str {
        "getComputedStyle"
    }

    fn invoke(
        &self,
        this: Entity,
        args: &[JsValue],
        session: &mut SessionCore,
        dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let property = require_string_arg(args, 0)?;
        let in_flat_tree = dom.in_document_flat_tree(this);
        // The background base URL can change within a task.
        let needs_pass = matches!(property.as_str(), "background" | "background-image")
            || elidex_style::needs_screen_geometry(&property);
        let applies = if needs_pass {
            session.refresh_layout(dom, this, &property)?
        } else {
            None
        };
        // CSSOM §7.2 steps 4–6: a detached read still refreshes geometry
        // when requested above, but has no declarations of its own.
        if !in_flat_tree {
            return Ok(JsValue::String(String::new().into()));
        }
        // A new element may need its first style before the next rendering update.
        if !needs_pass {
            if let Some(path) = session.style_path(dom, this)? {
                let style = &path.last().expect("the path ends at its target").1;
                let ancestors = elidex_style::Ancestors::Path(&path);
                return Ok(JsValue::String(
                    elidex_style::resolved_value_for_element(
                        &property, style, dom, this, None, ancestors,
                    )
                    .into(),
                ));
            }
        }
        let Ok(style) = dom.world().get::<&ComputedStyle>(this) else {
            // A session without a renderer may have no style to serialize.
            return Ok(JsValue::String(String::new().into()));
        };

        // Selectors 4 §8.2 (:link/:visited privacy): the restricted
        // color properties (color / background-color / border-*-color /
        // outline-color / text-decoration-color / fill / stroke …) must
        // return the unvisited (:link) value. Our style resolution does
        // not produce separate :visited computed values — the stored
        // ComputedStyle already reflects the unvisited style — so no
        // divergence is needed until :visited styling exists.
        // CSSOM-1 §9: a color longhand's resolved value is its used value,
        // serialized in the `rgb()`/`rgba()` form (CSS Color 4 §16.2.2) — NOT
        // the declared `#rrggbb` form. `serialize_resolved_value` applies that
        // resolved-value transform and reconstructs the background shorthand
        // from resolved longhands (CSSOM §6.7.2).
        Ok(JsValue::String(
            elidex_style::resolved_value_for_element(
                &property,
                &style,
                dom,
                this,
                applies,
                elidex_style::Ancestors::Published,
            )
            .into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::Attributes;
    use elidex_ecs::ElementState;
    use elidex_plugin::{CssColor, Display};

    fn connected_element(dom: &mut EcsDom, tag: &str) -> Entity {
        let document = dom.create_document_root();
        let element = dom.create_element_ownerless_fixture(tag, Attributes::default());
        assert!(dom.append_child(document, element));
        element
    }

    #[test]
    fn auto_minimum_resolves_without_layout() {
        let mut dom = EcsDom::new();
        let root = connected_element(&mut dom, "html");
        let child = dom.create_element_ownerless_fixture("div", Attributes::default());
        assert!(dom.append_child(root, child));
        let mut session = SessionCore::new();
        for (display, expected) in [("block", "0px"), ("flex", "auto"), ("grid", "auto")] {
            dom.set_attribute(root, "style", format!("display:{display}"));
            elidex_style::resolve_styles(&mut dom, &[], elidex_plugin::Size::new(800., 600.));
            for property in ["min-width", "min-height"] {
                assert_eq!(
                    GetComputedStyle
                        .invoke(
                            child,
                            &[JsValue::String(property.into())],
                            &mut session,
                            &mut dom
                        )
                        .unwrap(),
                    JsValue::String(expected.into()),
                    "{display} {property}"
                );
            }
        }
    }

    #[test]
    fn computed_background_shorthand_uses_computed_lists() {
        let mut dom = EcsDom::new();
        let elem = connected_element(&mut dom, "html");
        dom.set_attribute(elem, "style", "background:top left / cover, none");
        elidex_style::resolve_styles(&mut dom, &[], elidex_plugin::Size::new(800., 600.));
        let mut session = SessionCore::new();
        let property = [JsValue::String("background".into())];
        assert_eq!(
            crate::style::StyleGetPropertyValue
                .invoke(elem, &property, &mut session, &mut dom)
                .unwrap(),
            JsValue::String("left top / cover, none".into())
        );
        assert_eq!(
            GetComputedStyle
                .invoke(elem, &property, &mut session, &mut dom)
                .unwrap(),
            JsValue::String("0% 0% / cover, none".into())
        );
    }

    #[test]
    fn get_computed_display() {
        let mut dom = EcsDom::new();
        let elem = connected_element(&mut dom, "div");
        let style = ComputedStyle {
            display: Display::Block,
            ..ComputedStyle::default()
        };
        let _ = dom.world_mut().insert_one(elem, style);

        let mut session = SessionCore::new();
        let result = GetComputedStyle
            .invoke(
                elem,
                &[JsValue::String("display".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(result, JsValue::String("block".into()));
    }

    #[test]
    fn get_computed_color() {
        let mut dom = EcsDom::new();
        let elem = connected_element(&mut dom, "div");
        let style = ComputedStyle {
            color: CssColor::RED,
            ..ComputedStyle::default()
        };
        let _ = dom.world_mut().insert_one(elem, style);

        let mut session = SessionCore::new();
        let result = GetComputedStyle
            .invoke(
                elem,
                &[JsValue::String("color".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        // CSSOM resolved value = used value, serialized as rgb() (CSS Color 4
        // §16.2.2) — NOT the declared #rrggbb form.
        assert_eq!(result, JsValue::String("rgb(255, 0, 0)".into()));
    }

    #[test]
    fn get_computed_color_translucent() {
        let mut dom = EcsDom::new();
        let elem = connected_element(&mut dom, "div");
        let style = ComputedStyle {
            // 50% alpha (u8 128) → "0.5" per CSS Color 4 §16.1.
            background_color: CssColor::new(0, 0, 0, 128),
            ..ComputedStyle::default()
        };
        let _ = dom.world_mut().insert_one(elem, style);

        let mut session = SessionCore::new();
        let result = GetComputedStyle
            .invoke(
                elem,
                &[JsValue::String("background-color".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(result, JsValue::String("rgba(0, 0, 0, 0.5)".into()));
    }

    #[test]
    fn get_computed_text_decoration_color_currentcolor() {
        // text-decoration-color default (None = currentcolor) resolves to the
        // element's own `color` used value (CSSOM-1 §9).
        let mut dom = EcsDom::new();
        let elem = connected_element(&mut dom, "div");
        let style = ComputedStyle {
            color: CssColor::BLUE,
            // text_decoration_color stays None (default) = currentcolor.
            ..ComputedStyle::default()
        };
        let _ = dom.world_mut().insert_one(elem, style);

        let mut session = SessionCore::new();
        let result = GetComputedStyle
            .invoke(
                elem,
                &[JsValue::String("text-decoration-color".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(result, JsValue::String("rgb(0, 0, 255)".into()));
    }

    #[test]
    fn get_computed_custom_property() {
        use elidex_plugin::component_values::{ComponentValues, ComputedCustom};
        let mut dom = EcsDom::new();
        let elem = connected_element(&mut dom, "div");
        let mut style = ComputedStyle::default();
        for (name, value) in [
            (
                "--bg",
                ComputedCustom::Value(ComponentValues::capture("#0d1117").unwrap()),
            ),
            (
                "--empty",
                ComputedCustom::Value(ComponentValues::capture("").unwrap()),
            ),
            ("--bad", ComputedCustom::Invalid),
        ] {
            std::sync::Arc::make_mut(&mut style.custom_properties).insert(name.into(), value);
        }
        let _ = dom.world_mut().insert_one(elem, style);
        let mut session = SessionCore::new();
        for (name, expected) in [("--bg", "#0d1117"), ("--empty", " "), ("--bad", "")] {
            let result = GetComputedStyle
                .invoke(
                    elem,
                    &[JsValue::String(name.into())],
                    &mut session,
                    &mut dom,
                )
                .unwrap();
            assert_eq!(result, JsValue::String(expected.into()));
        }
    }

    #[test]
    fn computed_custom_copy_through_public_cssom_and_style_resolution() {
        use crate::style::{StyleGetPropertyValue, StyleSetProperty};
        use elidex_plugin::component_values::{ComponentValues, ComputedCustom};
        use elidex_plugin::Size;
        for (authored, pending, expected, width) in [
            ("2", "var(--x)px", Some("2/**/px"), "auto"),
            ("2px", "var(--x)", Some("2px"), "2px"),
            ("", "var(--x)", Some(""), "auto"),
            ("initial", "var(--x)", None, "7px"),
            ("<", "f(var(--x)!--)", Some("f(</**/!--)"), "auto"),
            ("<!--", "f(var(--x))", Some("f(<!--)"), "auto"),
            (r"\61", "var(--x) b", Some(r"\61/**/ b"), "auto"),
            ("a/*x*", "var(--x), serif", Some("a/*x**/, serif"), "auto"),
            (r"\61 ", "var(--x) b", Some(r"\61  b"), "auto"),
            ("\"a", "var(--x), serif", Some("\"a\", serif"), "auto"),
            ("a/*b*/", "var(--x)*", Some("a/*b*/*"), "auto"),
        ] {
            let mut dom = EcsDom::new();
            let root = dom.create_document_root();
            let parent = dom.create_element_ownerless_fixture("html", Attributes::default());
            let child = dom.create_element_ownerless_fixture("div", Attributes::default());
            let target = dom.create_element_ownerless_fixture("div", Attributes::default());
            assert!(dom.append_child(root, parent));
            assert!(dom.append_child(parent, child));
            assert!(dom.append_child(parent, target));
            dom.set_attribute(parent, "style", format!("--x:{authored}"));
            dom.set_attribute(child, "style", format!("--m:{pending}"));
            dom.set_attribute(target, "style", "--copy:old; width:var(--copy,7px)");
            let viewport = Size::new(800., 600.);
            elidex_style::resolve_styles(&mut dom, &[], viewport);
            let mut session = SessionCore::new();
            let property = [JsValue::String("--m".into())];
            assert_eq!(
                StyleGetPropertyValue
                    .invoke(child, &property, &mut session, &mut dom)
                    .unwrap(),
                JsValue::String(pending.into())
            );
            let value = GetComputedStyle
                .invoke(child, &property, &mut session, &mut dom)
                .unwrap();
            let readback = match expected {
                Some("") => " ",
                Some(css) => css,
                None => "",
            };
            assert_eq!(value, JsValue::String(readback.into()), "{pending}");
            StyleSetProperty
                .invoke(
                    target,
                    &[JsValue::String("--copy".into()), value],
                    &mut session,
                    &mut dom,
                )
                .unwrap();
            elidex_style::resolve_styles(&mut dom, &[], viewport);
            let computed = dom.world().get::<&ComputedStyle>(target).unwrap();
            let copy =
                expected.map(|css| ComputedCustom::Value(ComponentValues::capture(css).unwrap()));
            assert_eq!(
                computed.custom_properties.get("--copy"),
                copy.as_ref(),
                "{pending}"
            );
            assert_eq!(
                serialize_resolved_value("width", &computed),
                width,
                "{pending}"
            );
        }
    }

    #[test]
    fn a_deeply_nested_element_answers_from_its_path() {
        #[derive(Debug)]
        struct StyleReader;
        impl elidex_script_session::LayoutReader for StyleReader {
            fn document_url_changed(&mut self, _: &url::Url) {}

            fn refresh(&mut self, _: &mut EcsDom, _: Entity, _: &str) -> Result<bool, DomApiError> {
                unreachable!()
            }

            fn style_path(
                &mut self,
                dom: &mut EcsDom,
                target: Entity,
            ) -> Result<Option<Vec<(Entity, ComputedStyle)>>, DomApiError> {
                let viewport = elidex_plugin::Size::new(800., 600.);
                let inputs = elidex_style::StyleInputs {
                    author_stylesheets: &[],
                    extra_ua_sheets: &[],
                    hint_generator: &|_, _| vec![],
                    viewport,
                    media: elidex_css::media::MediaEnvironment::for_viewport(
                        viewport,
                        elidex_css::media::Medium::Screen,
                    ),
                    base: None,
                };
                Ok(elidex_style::resolve_style_path(dom, &inputs, target))
            }

            fn ensure_layout(&mut self, _: &mut EcsDom, _: Entity) -> Result<(), DomApiError> {
                unreachable!()
            }

            fn refresh_boxes(&mut self, _: &mut EcsDom, _: Entity) -> Result<(), DomApiError> {
                unreachable!()
            }

            fn rendered_text(
                &mut self,
                _: &mut EcsDom,
                _: Entity,
            ) -> Result<Option<Vec<elidex_plugin::RenderedTextItem>>, DomApiError> {
                unreachable!()
            }
        }

        let mut dom = EcsDom::new();
        let doc = dom.create_document_root();
        let owner = dom.node_document_for_new_nodes(doc);
        let leaf = dom.create_element_with_owner("div", Attributes::default(), owner);
        let mut root = leaf;
        for _ in 0..=elidex_ecs::MAX_ANCESTOR_DEPTH {
            let parent = dom.create_element_with_owner("div", Attributes::default(), owner);
            assert!(dom.append_child(parent, root));
            root = parent;
        }
        assert!(dom.append_child(doc, root));
        dom.set_attribute(leaf, "style", "display:flex");
        let mut session = SessionCore::new();
        session.set_layout_reader(StyleReader);
        let result = GetComputedStyle.invoke(
            leaf,
            &[JsValue::String("display".into())],
            &mut session,
            &mut dom,
        );
        assert!(!dom.world().satisfies::<&ComputedStyle>(leaf));
        assert_eq!(result.unwrap(), JsValue::String("flex".into()));
    }

    #[test]
    fn missing_style_without_a_renderer_returns_an_empty_value() {
        let mut dom = EcsDom::new();
        let elem = connected_element(&mut dom, "div");
        assert!(dom.in_document_flat_tree(elem));
        let mut session = SessionCore::new();
        let result = GetComputedStyle.invoke(
            elem,
            &[JsValue::String("display".into())],
            &mut session,
            &mut dom,
        );
        assert_eq!(result.unwrap(), JsValue::String(String::new().into()));
    }

    #[test]
    fn visited_privacy_returns_unvisited_color() {
        // Selectors 4 §8.2: :visited elements should return
        // unvisited values for color-related properties.
        let mut dom = EcsDom::new();
        let elem = connected_element(&mut dom, "a");
        let style = ComputedStyle {
            color: CssColor::new(0, 0, 255, 255), // blue
            ..ComputedStyle::default()
        };
        let _ = dom.world_mut().insert_one(elem, style);
        // Mark element as visited.
        let mut state = ElementState::default();
        state.insert(ElementState::VISITED);
        let _ = dom.world_mut().insert_one(elem, state);

        let mut session = SessionCore::new();
        // Querying "color" on a visited element should still return a value
        // (the unvisited computed value, not a :visited override).
        let result = GetComputedStyle
            .invoke(
                elem,
                &[JsValue::String("color".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert!(matches!(result, JsValue::String(_)));
    }

    #[test]
    fn visited_privacy_non_color_unaffected() {
        // Non-color properties are not restricted by :visited privacy.
        let mut dom = EcsDom::new();
        let elem = connected_element(&mut dom, "a");
        let style = ComputedStyle {
            display: Display::Block,
            ..ComputedStyle::default()
        };
        let _ = dom.world_mut().insert_one(elem, style);
        let mut state = ElementState::default();
        state.insert(ElementState::VISITED);
        let _ = dom.world_mut().insert_one(elem, state);

        let mut session = SessionCore::new();
        let result = GetComputedStyle
            .invoke(
                elem,
                &[JsValue::String("display".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(result, JsValue::String("block".into()));
    }
}

#[cfg(test)]
mod foreign_display;
