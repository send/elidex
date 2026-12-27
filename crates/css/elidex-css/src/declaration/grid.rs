//! CSS Grid track list and line value parsers.
//!
//! Handles `grid-template-columns/rows` track list parsing, `repeat()`, line names,
//! and `<grid-line>` value parsing.
//!
//! Other grid properties (longhands and shorthands) are in the sibling
//! `grid_shorthand` module.

use cssparser::Parser;
use elidex_plugin::CssValue;

pub(crate) use elidex_plugin::css_resolve::grid::parse_track_size;

use super::{single_decl, Declaration};

// ---------------------------------------------------------------------------
// Track list parsing (grid-template-columns / grid-template-rows)
// ---------------------------------------------------------------------------

pub(crate) use elidex_plugin::css_resolve::grid::{parse_line_names, push_names};

/// Parse an explicit track list or the initial value.
pub(crate) fn parse_grid_template(input: &mut Parser, name: &str) -> Vec<Declaration> {
    if input.try_parse(|i| i.expect_ident_matching("none")).is_ok() {
        return single_decl(name, CssValue::Keyword("none".into()));
    }
    elidex_plugin::css_resolve::grid::parse_template_tracks(input)
        .map(|value| single_decl(name, value))
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Grid line placement
// ---------------------------------------------------------------------------

pub(crate) use elidex_plugin::css_resolve::grid::parse_grid_line_value;

#[cfg(test)]
mod tests {
    use super::*;
    use cssparser::ParserInput;

    fn parse_template(css: &str) -> Vec<Declaration> {
        let mut input = ParserInput::new(css);
        let mut parser = Parser::new(&mut input);
        parse_grid_template(&mut parser, "grid-template-columns")
    }

    #[test]
    fn repeat_count_capped_at_max() {
        // Cap the expansion even when the author requests more repetitions.
        let decls = parse_template("repeat(99999, 1fr)");
        assert_eq!(decls.len(), 1);
        if let CssValue::SpaceList(tracks) = &decls[0].value {
            assert_eq!(tracks.len(), 10_000);
        } else {
            panic!("expected List");
        }
    }

    #[test]
    fn repeat_small_count_works() {
        let decls = parse_template("repeat(3, 100px)");
        assert_eq!(decls.len(), 1);
        if let CssValue::SpaceList(tracks) = &decls[0].value {
            assert_eq!(tracks.len(), 3);
        } else {
            panic!("expected List");
        }
    }

    #[test]
    fn automatic_repeat_serialization() {
        for value in [
            "repeat(auto-fill, 200px)",
            "repeat(auto-fit, 100px 200px)",
            "100px repeat(auto-fill, 200px) 50px",
        ] {
            assert_eq!(parse_template(value)[0].value.to_css_string(), value);
        }
    }

    #[test]
    fn repeat_accepts_fixed_math() {
        for mode in ["auto-fill", "auto-fit"] {
            for track in ["max(10px,2em)", "minmax(max(10px,2em),1fr)"] {
                assert!(
                    !parse_template(&format!("repeat({mode},{track})")).is_empty(),
                    "{track}"
                );
            }
            assert!(parse_template(&format!("repeat({mode},min(10%,2em))")).is_empty());
        }
    }

    #[test]
    fn auto_repeat_rejects_non_fixed_tracks() {
        // repeat(auto-fill, 1fr) should be rejected — fr is not a fixed size.
        let decls = parse_template("repeat(auto-fill, 1fr)");
        assert!(
            decls.is_empty(),
            "repeat(auto-fill, 1fr) should be rejected, got {decls:?}"
        );

        // repeat(auto-fit, auto) should also be rejected.
        let decls = parse_template("repeat(auto-fit, auto)");
        assert!(
            decls.is_empty(),
            "repeat(auto-fit, auto) should be rejected, got {decls:?}"
        );

        // repeat(auto-fill, minmax(100px, 1fr)) is valid: min is <fixed-breadth>.
        let decls = parse_template("repeat(auto-fill, minmax(100px, 1fr))");
        assert_eq!(
            decls.len(),
            1,
            "repeat(auto-fill, minmax(100px, 1fr)) should be accepted (fixed min)"
        );

        // repeat(auto-fill, minmax(min-content, 200px)) is valid: max is <fixed-breadth>.
        let decls = parse_template("repeat(auto-fill, minmax(min-content, 200px))");
        assert_eq!(
            decls.len(),
            1,
            "repeat(auto-fill, minmax(min-content, 200px)) should be accepted"
        );

        // repeat(auto-fill, minmax(1fr, 200px)) is invalid: min is fr (flexible).
        let decls = parse_template("repeat(auto-fill, minmax(1fr, 200px))");
        assert!(
            decls.is_empty(),
            "repeat(auto-fill, minmax(1fr, 200px)) should be rejected (fr min), got {decls:?}"
        );

        // repeat(auto-fill, 100px) should still work.
        let decls = parse_template("repeat(auto-fill, 100px)");
        assert_eq!(
            decls.len(),
            1,
            "repeat(auto-fill, 100px) should be accepted"
        );

        // repeat(auto-fit, minmax(100px, 200px)) should work (both bounds fixed).
        let decls = parse_template("repeat(auto-fit, minmax(100px, 200px))");
        assert_eq!(
            decls.len(),
            1,
            "repeat(auto-fit, minmax(100px, 200px)) should be accepted"
        );
    }

    #[test]
    fn named_lines_serialize_in_brackets() {
        for (value, expected) in [
            ("[a] 1fr [b]", "[a] 1fr [b]"),
            ("[a b] 1fr [c]", "[a b] 1fr [c]"),
            ("[] 1fr", "1fr"),
            ("1fr 2fr", "1fr 2fr"),
            ("repeat(2, [a] 100px [b])", "[a] 100px [b a] 100px [b]"),
        ] {
            assert_eq!(parse_template(value)[0].value.to_css_string(), expected);
        }
    }
}
