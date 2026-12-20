//! `CSS.escape` (CSSOM) and two-argument `CSS.supports` (CSS Conditional 3 §7.5).
//!
//! Both handlers ignore `this` (CSS namespace methods are pure functions on a
//! namespace object).  The dispatch contract uses a sentinel root entity for
//! `this` since [`elidex_script_session::DomApiHandler::invoke`] requires
//! one; the body never reads it.
//!
//! ## `CSS.supports(condition)` — 1-arg form deferred
//!
//! The single-argument `supports(<supports-condition>)` form requires a
//! recursive-descent parser over the CSS supports grammar
//! (`<supports-condition>` → `not <s-cond>` / `<s-cond> and <s-cond>` /
//! `<s-cond> or <s-cond>` / `<supports-feature>`).  Out of scope for PR-A
//! (deferred to slot `#11-css-supports-condition`).  PR-A returns `false`
//! for any 1-arg call so framework feature-detect calls fail closed rather
//! than throwing.

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::JsValue;
use elidex_script_session::{DomApiError, DomApiHandler, SessionCore};

use crate::util::require_string_arg;

// ---------------------------------------------------------------------------
// CSS.escape(ident)
// ---------------------------------------------------------------------------

/// `CSS.escape(ident)` — CSSOM §6.7.2 "serialize an identifier" wrapper.
/// Pure string transformation; ignores `this` and `dom`.
pub struct CssEscape;

impl DomApiHandler for CssEscape {
    fn method_name(&self) -> &str {
        "CSS.escape"
    }

    fn invoke(
        &self,
        _this: Entity,
        args: &[JsValue],
        _session: &mut SessionCore,
        _dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        let ident = require_string_arg(args, 0)?;
        Ok(JsValue::String(elidex_css::escape_ident(&ident).into()))
    }
}

// ---------------------------------------------------------------------------
// CSS.supports(property, value)
// ---------------------------------------------------------------------------

/// `CSS.supports(property, value)` — 2-argument feature query.  Returns
/// `true` when the engine recognises the `(property, value)` pair (the
/// declaration parser produces a non-empty result), `false` otherwise.
///
/// 1-argument `<supports-condition>` form is deferred (returns `false`
/// pending the dedicated parser).  Detected via `args.len() < 2`.
pub struct CssSupports;

impl DomApiHandler for CssSupports {
    fn method_name(&self) -> &str {
        "CSS.supports"
    }

    fn invoke(
        &self,
        _this: Entity,
        args: &[JsValue],
        _session: &mut SessionCore,
        _dom: &mut EcsDom,
    ) -> Result<JsValue, DomApiError> {
        // WebIDL: `CSS.supports()` with zero arguments throws TypeError
        // (the first parameter is required in both the 1-arg
        // `<supports-condition>` and 2-arg `(property, value)` overloads).
        // Match the VM-side `native_css_supports` shape so the standalone
        // handler stays consistent with the engine binding.
        if args.is_empty() {
            return Err(elidex_script_session::DomApiError {
                kind: elidex_script_session::DomApiErrorKind::TypeError,
                message:
                    "Failed to execute 'supports' on 'CSS': 1 argument required, but 0 present."
                        .into(),
            });
        }
        if args.len() < 2 {
            // 1-arg <supports-condition> form deferred — see module docs.
            return Ok(JsValue::Bool(false));
        }
        let property = require_string_arg(args, 0)?;
        let value = require_string_arg(args, 1)?;
        Ok(JsValue::Bool(supports_property(&property, &value)))
    }
}

/// CSS Conditional 3 §7.5 #dom-css-supports checks a property name and one value.
/// Priority and declaration separators are outside this grammar.
#[must_use]
pub fn supports_property(property: &str, value: &str) -> bool {
    let name = if property.starts_with("--") {
        property.to_owned()
    } else {
        property.to_ascii_lowercase()
    };
    elidex_css::parse_value_for_property(
        &name,
        value,
        Some(elidex_style::default_css_property_registry()),
    )
    .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use elidex_ecs::Attributes;

    fn setup() -> (EcsDom, Entity, SessionCore) {
        let mut dom = EcsDom::new();
        let elem = dom.create_element_ownerless_fixture("div", Attributes::default());
        let session = SessionCore::new();
        (dom, elem, session)
    }

    #[test]
    fn escape_basic_ident() {
        let (mut dom, this, mut session) = setup();
        let result = CssEscape
            .invoke(
                this,
                &[JsValue::String("foo".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(result, JsValue::String("foo".into()));
    }

    #[test]
    fn escape_special_chars() {
        let (mut dom, this, mut session) = setup();
        let result = CssEscape
            .invoke(
                this,
                &[JsValue::String("foo bar".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(result, JsValue::String("foo\\ bar".into()));
    }

    #[test]
    fn supports_known_property() {
        let (mut dom, this, mut session) = setup();
        let result = CssSupports
            .invoke(
                this,
                &[
                    JsValue::String("color".into()),
                    JsValue::String("red".into()),
                ],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(result, JsValue::Bool(true));
        let mut check = |value: &str, expected: bool| {
            let result = CssSupports
                .invoke(
                    this,
                    &[
                        JsValue::String("width".into()),
                        JsValue::String(value.into()),
                    ],
                    &mut session,
                    &mut dom,
                )
                .unwrap();
            assert_eq!(result, JsValue::Bool(expected), "{value}");
        };
        check("1in", true);
        for unit in "svw svh svmin svmax dvw dvh dvmin dvmax".split_whitespace() {
            check(&format!("1{unit}"), true);
            check(&format!("calc(1{unit})"), true);
        }
        check("var(--x)", true);
        for unit in
            "ex rex cap rcap ch rch ic ric lh rlh vi vb lvi lvb svi svb dvi dvb".split_whitespace()
        {
            check(&format!("1{unit}"), false);
            check(&format!("calc(1{unit})"), false);
        }
    }

    #[test]
    fn supports_one_arg_returns_false() {
        let (mut dom, this, mut session) = setup();
        let result = CssSupports
            .invoke(
                this,
                &[JsValue::String("(display: flex)".into())],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(result, JsValue::Bool(false));
    }

    #[test]
    fn supports_uses_author_sheet_grammar() {
        let (mut dom, this, mut session) = setup();
        for (name, value, expected) in [
            ("--", "1", false),
            ("--x", "1", true),
            ("BACKGROUND-IMAGE", "url(a.png)", true),
            ("background-image", "bogus", false),
            ("column-count", "3", true),
            ("transform", "rotate(45deg)", true),
            ("transition-duration", "1s", true),
            ("animation-name", "pulse", true),
            ("empty-cells", "hide", true),
            ("break-before", "page", true),
        ] {
            let sheet = elidex_css::parse_stylesheet_with_registry(
                &format!("div {{ {name}: {value} }}"),
                elidex_css::Origin::Author,
                elidex_style::default_css_property_registry(),
            );
            assert_eq!(
                sheet.rules.iter().any(|rule| !rule.declarations.is_empty()),
                expected,
                "{name}"
            );
            let args = [JsValue::String(name.into()), JsValue::String(value.into())];
            assert_eq!(
                CssSupports
                    .invoke(this, &args, &mut session, &mut dom)
                    .unwrap(),
                JsValue::Bool(expected),
                "{name}"
            );
        }
        assert!(!supports_property(" width", "5px"));
        assert!(!supports_property("color", "red !important"));
        assert!(!supports_property("color", "red; width: 2px"));
    }

    #[test]
    fn supports_unknown_property() {
        let (mut dom, this, mut session) = setup();
        // The registered value parser rejects unknown properties.
        let result = CssSupports
            .invoke(
                this,
                &[
                    JsValue::String("definitely-not-a-real-css-property-xyz".into()),
                    JsValue::String("anything".into()),
                ],
                &mut session,
                &mut dom,
            )
            .unwrap();
        assert_eq!(result, JsValue::Bool(false));
    }
}
