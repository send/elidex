//! CSS Media Queries Level 4/5 — engine-independent parse + evaluate.
//!
//! A pure `parse + evaluate` library for media queries — no JS, no DOM, no
//! engine state. Consumers build a [`MediaEnvironment`] and call in:
//!
//! - [`parse_media_query_list`] applies the MQ4 §3 grammar. A malformed top-level
//!   query becomes `not all` under §3.2. An unknown feature produces unknown.
//! - [`evaluate`] — Kleene 3-valued evaluation (mediaqueries-4 §3.1), with the
//!   `Unknown → false` coercion applied once at the public boundary.
//!
//! This is the single SSoT media-query evaluator: the VM `matchMedia` (Slice
//! 2) and the CSS `@media` cascade (Slice 3) both consume it, replacing boa's
//! `evaluate_media_query_raw` string-splitter.
//!
//! Scope = Slice 1 (the evaluator skeleton + common feature/value cases). Carved
//! follow-ups (registered defer slots): full CSS-Values unit/math fidelity
//! (resolution-unit `calc()`, `ch`/`ex`/`lh`/`vi`/`svi` units, `min`/`max`/
//! `clamp`) → `#11-media-css-values-fidelity`; the extended MQ5 feature set →
//! `#11-media-extended-features` / `#11-media-prefers-features`; the `@media`
//! cascade wiring → `#11-css-at-media-cascade`.

mod eval;
mod parse;
mod serialize;
mod types;

pub use eval::evaluate;
pub use parse::parse_media_query_list;
pub use types::{
    BooleanFeature, ColorScheme, DiscreteFeature, DiscreteValue, MediaCondition, MediaEnvironment,
    MediaFeature, MediaQuery, MediaQueryList, MediaType, Medium, Qualifier, RangeConstraint,
    RangeFeature, RangeOp, RangeSyntax, RangeValue, ReducedMotion,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// 1024×768 screen, 1dppx, no preference.
    fn landscape() -> MediaEnvironment {
        MediaEnvironment::default()
    }

    #[test]
    fn comparison_uses_the_current_query_environment() {
        let q = parse_media_query_list("(min-width: max(50em, 75vw))");
        assert!(evaluate(&q, &landscape()));
        assert!(!evaluate(&q, &portrait()));
        assert!(evaluate(
            &q,
            &MediaEnvironment {
                root_font_size_px: 12.,
                ..portrait()
            }
        ));
    }

    fn portrait() -> MediaEnvironment {
        MediaEnvironment {
            viewport_width: 768.0,
            viewport_height: 1024.0,
            ..MediaEnvironment::default()
        }
    }

    /// Parse + evaluate against an environment.
    fn matches(query: &str, env: &MediaEnvironment) -> bool {
        evaluate(&parse_media_query_list(query), env)
    }

    // MQ4 §3 permits an empty list, which matches under §2.1.

    #[test]
    fn empty_list_is_true() {
        assert_eq!(parse_media_query_list(""), MediaQueryList(Vec::new()));
        assert!(matches("", &landscape()));
        assert!(matches("   ", &landscape()));
    }

    // --- §2.3 / §3.2 media types + negation asymmetry ----------------------

    #[test]
    fn media_types_screen_ua() {
        assert!(matches("all", &landscape()));
        assert!(matches("screen", &landscape()));
        assert!(!matches("print", &landscape()));
        assert!(!matches("not screen", &landscape()));
        assert!(matches("not print", &landscape()));
        assert!(matches("only screen", &landscape()));
    }

    #[test]
    fn unknown_media_type_is_negatable_false() {
        // MQ4 §§2.2.1, 2.3 and 3.2 define negation and nonmatching deprecated and unknown types.
        assert!(!matches("aural", &landscape()));
        assert!(matches("not aural", &landscape()));
        assert!(!matches("tty", &landscape()));
        assert!(matches("not tty", &landscape()));
    }

    #[test]
    fn reserved_keyword_as_type_is_not_all() {
        // `or`/`and` cannot be a media type → grammar fail → not all → false,
        // and `not all` is false even under a leading `not`.
        assert!(!matches("or", &landscape()));
        assert!(!matches("and", &landscape()));
    }

    // --- §3.2/§3.1 unknown feature → general-enclosed (Kleene unknown) ------

    #[test]
    fn unknown_feature_name_is_general_enclosed() {
        // §3.2/§3.1: an unknown `<mf-name>` inside `( … )` matches
        // `( <any-value> )` → `<general-enclosed>` → Kleene unknown, which
        // coerces to false at the 2-valued boundary. `not (unknown)` is
        // `not unknown` = unknown → false too (NOT true).
        assert!(!matches("(max-weight: 3kg)", &landscape()));
        assert!(!matches("not (max-weight: 3kg)", &landscape()));
        assert!(!matches("(unknownboolfeature)", &landscape()));
        // MQ4 §3.1 makes a disjunction true when either operand is true.
        assert!(matches("(color) or (max-weight: 3kg)", &landscape()));
    }

    #[test]
    fn unknown_feature_nukes_only_its_own_query_in_a_list() {
        // MQ4 §2.1 makes the list match if the second query matches.
        assert!(matches(
            "(max-weight: 3kg), (min-width: 500px)",
            &landscape()
        ));
        assert!(matches("(max-weight: 3kg), screen", &landscape()));
        assert!(!matches(
            "(max-weight: 3kg), (min-width: 5000px)",
            &landscape()
        ));
    }

    #[test]
    fn unknown_value_for_known_feature_is_general_enclosed() {
        // `(width: foo)` matches `<mf-plain>` grammar but `foo` is not a valid
        // `<length>` → the block is not a recognized feature → general-enclosed
        // → Kleene unknown → false standalone, but `true OR unknown` = true.
        assert!(!matches("(width: foo)", &landscape()));
        assert!(matches("(color) or (width: foo)", &landscape()));
    }

    // --- §2.4.4 min-/max- gating ------------------------------------------

    #[test]
    fn min_max_on_discrete_is_general_enclosed() {
        // §2.4.4: `orientation` does not accept `min-`/`max-` → unknown feature
        // → general-enclosed → unknown → false (and rescuable by a sibling OR).
        assert!(!matches("(min-orientation: portrait)", &landscape()));
        assert!(!matches("(max-orientation: landscape)", &landscape()));
        assert!(matches(
            "(color) or (min-orientation: portrait)",
            &landscape()
        ));
    }

    #[test]
    fn min_max_in_boolean_context_is_general_enclosed() {
        // §2.4.4: `min-`/`max-` in boolean context is a syntax error → unknown →
        // general-enclosed → false.
        assert!(!matches("(min-width)", &landscape()));
        assert!(!matches("(max-height)", &landscape()));
    }

    // --- §3.1 Kleene 3-valued logic ---------------------------------------

    #[test]
    fn general_enclosed_is_unknown_not_false() {
        // `not <general-enclosed>` must NOT become true (the whole point of
        // Kleene logic); at the boundary it coerces to false.
        assert!(!matches("not (weird-fn(x))", &landscape()));
        assert!(!matches("(weird-fn(x))", &landscape()));
    }

    #[test]
    fn kleene_or_and_with_unknown() {
        // true OR unknown = true; false AND unknown = false.
        assert!(matches("(color) or (weird-fn(x))", &landscape()));
        assert!(!matches(
            "(min-width: 999999px) and (weird-fn(x))",
            &landscape()
        ));
        // unknown OR false-feature stays unknown → boundary false.
        assert!(!matches(
            "(weird-fn(x)) or (min-width: 999999px)",
            &landscape()
        ));
    }

    #[test]
    fn unknown_feature_truth_is_environment_dependent() {
        // MQ4 §3.2 gives the unknown feature its unknown value. Under §3.1,
        // a true color operand makes the disjunction true, while a false one leaves it unknown.
        let color = landscape(); // color_bits = 8
        let mono = MediaEnvironment {
            color_bits: 0,
            ..landscape()
        };
        assert!(matches("(color) or (unknown-feature)", &color)); // true OR unknown
        assert!(!matches("(color) or (unknown-feature)", &mono)); // false OR unknown → false
                                                                  // AND mirrors it: false AND unknown = false; true AND unknown = unknown.
        assert!(!matches("(color) and (unknown-feature)", &color)); // true AND unknown → false
        assert!(!matches("(color) and (unknown-feature)", &mono)); // false AND unknown → false
    }

    // --- §2.4.3 range features + boundaries --------------------------------

    #[test]
    fn width_height_boundaries_inclusive() {
        let env = landscape(); // 1024×768
        assert!(matches("(min-width: 1024px)", &env));
        assert!(matches("(max-width: 1024px)", &env));
        assert!(!matches("(min-width: 1025px)", &env));
        assert!(matches("(width: 1024px)", &env));
        assert!(matches("(min-height: 768px)", &env));
        assert!(!matches("(min-height: 769px)", &env));
    }

    #[test]
    fn l4_range_syntax_both_sides() {
        let env = landscape(); // width 1024
        assert!(matches("(width >= 500px)", &env));
        assert!(!matches("(width < 500px)", &env));
        assert!(!matches("(400px <= width <= 700px)", &env));
        assert!(matches("(400px <= width <= 2000px)", &env));
        // value-first single side: `500px < width` ≡ `width > 500px`.
        assert!(matches("(500px < width)", &env));
        assert!(!matches("(2000px < width)", &env));
    }

    #[test]
    fn malformed_two_sided_range_is_general_enclosed() {
        // §3 `<mf-range>`: a two-sided form requires both ops same-direction and
        // forbids `=`. A mixed-direction / `=` form does not match any feature
        // production, so the block falls to `( <any-value> )` =
        // `<general-enclosed>` → Kleene unknown (§3.1/§3.2) — NOT `not all`.
        // MQ4 §3.1 lets a matching sibling determine the disjunction.
        let env = landscape(); // width 1024
        assert!(!matches("(400px < width > 700px)", &env)); // mixed → unknown → false
        assert!(!matches("not (400px = width = 700px)", &env)); // not unknown → false
        assert!(matches("(400px < width > 700px) or (min-width: 1px)", &env));
        // single-sided `=` value-first stays a valid feature (§ allows `<mf-eq>`).
        assert!(matches("(1024px = width)", &env));
    }

    #[test]
    fn range_without_operator_is_general_enclosed() {
        // `(width 500px)` has no `:` or comparison → not a recognized feature →
        // `<general-enclosed>` (Kleene unknown), so it does not poison a sibling
        // `or` term. (WPT mq-range-001: `range syntax without operator isn't
        // valid syntax`.)
        let env = landscape();
        assert!(matches("(width 500px) or (min-width: 1px)", &env)); // unknown OR true
        assert!(!matches("(width 500px)", &env)); // unknown → false at boundary
    }

    #[test]
    fn aspect_ratio_and_resolution() {
        let env = landscape(); // 1024/768 ≈ 1.333
        assert!(matches("(min-aspect-ratio: 1/1)", &env));
        assert!(!matches("(min-aspect-ratio: 2/1)", &env));
        assert!(matches("(min-resolution: 1dppx)", &env));
        assert!(!matches("(min-resolution: 2dppx)", &env));
        assert!(matches("(resolution: 96dpi)", &env)); // 96dpi == 1dppx
    }

    #[test]
    fn negative_ratio_components_are_general_enclosed() {
        // `<ratio>` is `[0,∞]` (css-values-4 §5.7) — a negative component is
        // outside the value syntax → unknown value → general-enclosed → unknown
        // → false standalone (rescuable by a true sibling OR). (I1 regression.)
        let env = landscape();
        assert!(!matches("(min-aspect-ratio: -1/1)", &env));
        assert!(!matches("(aspect-ratio: -2)", &env));
        assert!(!matches("(min-aspect-ratio: 1/-1)", &env));
        assert!(matches("(color) or (aspect-ratio: -2)", &env));
    }

    #[test]
    fn value_first_range_with_ident_value() {
        // R7-1: `(infinite > resolution)` is value-first — value `infinite`
        // (the §5.1 resolution keyword), name `resolution` — i.e.
        // `resolution < infinite`. A leading ident that is not itself a
        // recognized feature must be retried as a value-first value, not
        // mis-read as an unknown `infinite` feature.
        let env = landscape(); // 1dppx
        assert!(matches("(infinite > resolution)", &env)); // resolution < ∞ → true
        assert!(!matches("(infinite < resolution)", &env)); // resolution > ∞ → false
                                                            // both sides idents that are not valid values for each other → unknown.
        assert!(!matches("(width > height)", &env)); // general-enclosed → false
        assert!(matches("(color) or (width > height)", &env)); // …rescuable by OR
    }

    // --- §4.4 orientation + MQ5 §12 prefers-* -----------------------------

    #[test]
    fn orientation_flips_with_viewport() {
        assert!(matches("(orientation: landscape)", &landscape()));
        assert!(!matches("(orientation: portrait)", &landscape()));
        assert!(matches("(orientation: portrait)", &portrait()));
        assert!(!matches("(orientation: landscape)", &portrait()));
    }

    #[test]
    fn prefers_color_scheme_and_reduced_motion() {
        let dark = MediaEnvironment {
            color_scheme: ColorScheme::Dark,
            ..landscape()
        };
        assert!(matches("(prefers-color-scheme: dark)", &dark));
        assert!(!matches("(prefers-color-scheme: light)", &dark));
        // §12.5: no separate no-preference — the default UA value is `light`,
        // so default users match `light` and not `dark`.
        assert!(matches("(prefers-color-scheme: light)", &landscape()));
        assert!(!matches("(prefers-color-scheme: dark)", &landscape()));

        let reduce = MediaEnvironment {
            reduced_motion: ReducedMotion::Reduce,
            ..landscape()
        };
        assert!(matches("(prefers-reduced-motion: reduce)", &reduce));
        assert!(matches(
            "(prefers-reduced-motion: no-preference)",
            &landscape()
        ));
        assert!(!matches("(prefers-reduced-motion: reduce)", &landscape()));
    }

    // --- Codex R1 regressions ---------------------------------------------

    #[test]
    fn color_is_a_range_feature() {
        // §6.1: color is a range feature; `(color)` and `(min-color: 1)` are
        // equivalent on a color device. (F2 regression.)
        let env = landscape(); // color_bits = 8
        assert!(matches("(color)", &env));
        assert!(matches("(min-color: 1)", &env));
        assert!(matches("(color: 8)", &env));
        assert!(matches("(color >= 8)", &env));
        assert!(!matches("(min-color: 9)", &env));
        let mono = MediaEnvironment {
            color_bits: 0,
            ..landscape()
        };
        assert!(!matches("(color)", &mono));
        assert!(!matches("(min-color: 1)", &mono));
    }

    #[test]
    fn whitespace_inside_comparison_operator_fails() {
        // §3: no whitespace between `<`/`>` and `=`; `(width < = 2000px)` is not
        // a recognized feature → general-enclosed → unknown → false, while
        // `(width <= 2000px)` is valid. (F3.)
        let env = landscape(); // width 1024
        assert!(matches("(width <= 2000px)", &env));
        assert!(!matches("(width < = 2000px)", &env));
        assert!(!matches("(width > = 1px)", &env));
    }

    #[test]
    fn grouped_unknown_feature_is_general_enclosed() {
        // §3.2/§3.1: an unknown feature inside a group is general-enclosed
        // (Kleene unknown), NOT a `not all` poison — so the unknown propagates
        // through the group's Kleene logic and a true sibling rescues it.
        // (F4, corrected per R7-3.)
        // ((unknown OR true)) OR true = true.
        assert!(matches(
            "((max-weight: 3kg) or (min-width: 1px)) or (color)",
            &landscape()
        ));
        // ((unknown)) OR true = true.
        assert!(matches("((max-weight: 3kg)) or (color)", &landscape()));
        // a function-token general-enclosed group behaves identically.
        assert!(matches("(color) or (weird-fn(x))", &landscape()));
        // but a standalone group that is all-unknown still coerces to false.
        assert!(!matches("((max-weight: 3kg))", &landscape()));
    }

    #[test]
    fn absolute_length_units_in_features() {
        // §4.1/§1.3: width/height accept CSS absolute lengths (96dpi). (F5.)
        let env = landscape(); // width 1024px
        assert!(matches("(min-width: 10in)", &env)); // 10in = 960px ≤ 1024
        assert!(!matches("(min-width: 11in)", &env)); // 11in = 1056px > 1024
        assert!(matches("(min-width: 20cm)", &env)); // 20cm ≈ 756px ≤ 1024
        assert!(matches("(min-width: 100pt)", &env)); // 100pt ≈ 133px ≤ 1024
    }

    #[test]
    fn abs_unit_conversion_matches_integer_px_within_tolerance() {
        // R7-2: `<mf-value>` dimensions are cssparser f32, so `2.54cm` converts
        // to ~95.9999986px, not exactly 96px. The magnitude-relative tolerance
        // (`approx_eq`) absorbs that f32 quantization, so `(width: 2.54cm)`
        // matches a 96px viewport. (cm/mm/q all share the `96/2.54` factor.)
        let px96 = MediaEnvironment {
            viewport_width: 96.0,
            ..landscape()
        };
        assert!(matches("(width: 2.54cm)", &px96)); // ~96px ≈ 96px
        assert!(matches("(width: 25.4mm)", &px96));
        assert!(matches("(min-width: 2.54cm)", &px96)); // 96 ≥ ~96 (boundary)
        assert!(matches("(max-width: 2.54cm)", &px96)); // 96 ≤ ~96 (boundary)
                                                        // …but the tolerance is far below a 1px gap, so distinct integer
                                                        // breakpoints never alias: 2.54cm (~96px) does not match a 95 or 97 px
                                                        // viewport.
        let px95 = MediaEnvironment {
            viewport_width: 95.0,
            ..landscape()
        };
        let px97 = MediaEnvironment {
            viewport_width: 97.0,
            ..landscape()
        };
        assert!(!matches("(width: 2.54cm)", &px95));
        assert!(!matches("(width: 2.54cm)", &px97));
        // adjacent integer px stay strictly ordered under the tolerance.
        let env = landscape(); // width 1024
        assert!(!matches("(width: 1023px)", &env));
        assert!(!matches("(width: 1025px)", &env));
        assert!(matches("(width: 1024px)", &env));
    }

    #[test]
    fn infinite_resolution_keyword() {
        // §5.1: `resolution = <resolution> | infinite`. (F6.)
        let env = landscape(); // 1dppx
        assert!(matches("(max-resolution: infinite)", &env));
        assert!(!matches("(min-resolution: infinite)", &env));
    }

    // --- Codex R2 regressions ---------------------------------------------

    #[test]
    fn color_accepts_negative_integers() {
        // §2.4.3: `color` is false in the negative range, but negative values
        // must parse and reach `compare`. (R2-1.)
        let env = landscape(); // color_bits = 8
        assert!(matches("(color > -1)", &env)); // 8 > -1
        assert!(matches("(min-color: -1)", &env)); // 8 >= -1
        assert!(!matches("(max-color: -1)", &env)); // 8 <= -1 is false
        assert!(matches("not (color <= -1)", &env));
    }

    #[test]
    fn infinite_resolution_boolean_is_true() {
        // §2.4.2/§5.1: an infinite (non-zero) resolution satisfies `(resolution)`.
        // (R2-2.)
        let inf = MediaEnvironment {
            resolution_dppx: f64::INFINITY,
            ..landscape()
        };
        assert!(matches("(resolution)", &inf));
        assert!(matches("(max-resolution: infinite)", &inf));
    }

    #[test]
    fn malformed_known_feature_value_is_general_enclosed() {
        // §3.2/§3.1: a known feature with trailing junk (`width: 1px 2px`) is
        // not a recognized `<mf-plain>` (the value is a single `<mf-value>`), so
        // the block falls to `( <any-value> )` = general-enclosed → unknown →
        // false standalone, but rescuable by a true sibling OR. (R2-3, corrected
        // per R7-3 — previously wrongly poisoned to `not all`.)
        let env = landscape();
        assert!(!matches("(width: 1px 2px)", &env));
        assert!(matches("(color) or (width: 1px 2px)", &env));
    }

    #[test]
    fn degenerate_ratios_parse() {
        // css-values-4 §5.7: `<ratio>` is `[0,∞]` on both sides; a zero
        // denominator is a valid degenerate ratio (→ ±inf). (R2-4.)
        let env = landscape(); // 1024/768 ≈ 1.333
        assert!(matches("(aspect-ratio < 1/0)", &env)); // 1.333 < inf
        assert!(matches("not (aspect-ratio: 1/0)", &env)); // 1.333 == inf is false
    }

    #[test]
    fn whitespace_around_ratio_slash_parses() {
        // css-values-4 §2.5/§5.7: whitespace around the `/` is allowed. (R2-6.)
        let env = landscape(); // 1.333
        assert!(matches("(min-aspect-ratio: 1 / 1)", &env)); // 1.333 >= 1
        assert!(!matches("(min-aspect-ratio: 2 / 1)", &env)); // 1.333 >= 2 is false
    }

    #[test]
    fn zero_height_aspect_ratio_is_infinite() {
        // §4.3: width/height with zero height → ∞, not 0. (R2-7.)
        let env = MediaEnvironment {
            viewport_height: 0.0,
            ..landscape()
        };
        assert!(matches("(min-aspect-ratio: 1/1)", &env)); // inf >= 1
        assert!(matches("(aspect-ratio > 100/1)", &env)); // inf > 100
    }

    // --- Codex R3 regressions ---------------------------------------------

    #[test]
    fn calc_in_width_resolves_via_css_values() {
        // MQ4 §1.2/§1.3 delegates numeric `<mf-value>` to CSS Values, so `calc()`
        // works for width/height — parsed by the canonical `crate::values::
        // parse_length`, resolved against the environment at eval. (R3-1.)
        let env = landscape(); // 1024×768, root font 16px
        assert!(matches("(min-width: calc(40em + 1px))", &env)); // 40*16+1=641 ≤ 1024
        assert!(!matches("(min-width: calc(700px + 700px))", &env)); // 1400 > 1024
                                                                     // a viewport unit inside calc() resolves against the queried viewport.
        assert!(matches("(width: calc(50vw + 512px))", &env)); // 512+512 == 1024
                                                               // a number-typed calc() is not a `<length>` → invalid value →
                                                               // general-enclosed → unknown → false.
        assert!(!matches("(width: calc(40))", &env));
        // calc() is not accepted for non-length features this slice → invalid
        // value → general-enclosed → unknown → false.
        assert!(!matches("(min-color: calc(2 + 6))", &env));
    }

    #[test]
    fn flex_unit_is_not_a_media_length() {
        // `fr` is a grid flex fraction, not a `<length>` — `crate::values` rejects
        // it, so width/height `fr` values never resolve as px; they are an invalid
        // value → general-enclosed → unknown → false standalone. (R3-3: Codex
        // flagged this as accepted; confirmed not-a-length, locked.)
        let env = landscape();
        assert!(!matches("(width: 1fr)", &env));
        assert!(!matches("(min-width: 1fr)", &env));
        // invalid value → general-enclosed → Kleene unknown, so a true sibling
        // OR rescues it (§3.1) — corrected per R7-3.
        assert!(matches("(min-width: 1024fr) or (color)", &env));
    }

    #[test]
    fn color_requires_an_integer_token() {
        // MQ4 §6.1 requires an integer. In CSS Values 4 §5.2, the decimal point
        // in `8.0` excludes it from the literal integer grammar.
        let env = landscape(); // color_bits = 8
        assert!(matches("(color: 8)", &env));
        assert!(!matches("(color: 8.0)", &env));
        assert!(!matches("(color >= 1.0)", &env));
        // invalid value → general-enclosed → unknown, so `or true` rescues it
        // (corrected per R7-3).
        assert!(matches("(color: 8.0) or (min-width: 1px)", &env));
    }

    #[test]
    fn malformed_range_with_trailing_junk_is_general_enclosed() {
        // Trailing tokens after a range feature mean the block is not a
        // recognized `<media-feature>` (which is the *whole* parens content), so
        // it falls to `( <any-value> )` = general-enclosed → Kleene unknown
        // (§3.1/§3.2) — false standalone, rescuable by a true sibling OR.
        // (Reverts R3-5, which wrongly poisoned these to `not all`.)
        let env = landscape();
        // name-first range with trailing junk.
        assert!(!matches("(width > 1px 2px)", &env));
        assert!(matches("((width > 1px 2px) or (color))", &env)); // (unknown OR true)
                                                                  // two-sided range with trailing junk.
        assert!(!matches("(400px < width < 700px 800px)", &env));
        assert!(matches("(400px < width < 700px 800px) or (color)", &env));
    }

    #[test]
    fn aspect_ratio_boolean_matches_range_value() {
        // §2.4.2: `(aspect-ratio)` boolean must agree with the range value
        // (width/height, §4.3). A zero-height viewport gives ratio +∞ (non-zero)
        // → true, mirroring `(aspect-ratio > 0/1)`; a zero-width viewport gives
        // ratio 0 → false. (R3-2.)
        let zero_h = MediaEnvironment {
            viewport_height: 0.0,
            ..landscape()
        };
        assert!(matches("(aspect-ratio)", &zero_h)); // ∞ is non-zero
        assert!(matches("(aspect-ratio) and (min-width: 1px)", &zero_h));
        let zero_w = MediaEnvironment {
            viewport_width: 0.0,
            ..landscape()
        };
        assert!(!matches("(aspect-ratio)", &zero_w)); // ratio 0
    }

    #[test]
    fn em_resolves_against_environment_root_font_size() {
        // §1.3: MQ relative lengths use the environment's initial font-size, not a
        // baked-in 16px. With a 20px root, `50em` = 1000px. (R3-6.)
        let big_font = MediaEnvironment {
            root_font_size_px: 20.0,
            ..landscape()
        };
        assert!(matches("(min-width: 50em)", &big_font)); // 1000 ≤ 1024
        assert!(!matches("(min-width: 52em)", &big_font)); // 1040 > 1024
                                                           // the default 16px root still holds (regression).
        assert!(matches("(min-width: 50em)", &landscape())); // 800 ≤ 1024
        assert!(matches("(min-width: 64em)", &landscape())); // 1024 == 1024
    }

    // --- Codex R4 regressions ---------------------------------------------

    #[test]
    fn deeply_nested_parens_does_not_panic() {
        // The parser's nesting limit bounds recursion. The over-limit block
        // evaluates to unknown, which becomes false in this boolean context (MQ4 §3.1).
        let env = landscape();
        let deep = format!(
            "{}(min-width: 1px){}",
            "(".repeat(20_000),
            ")".repeat(20_000)
        );
        assert!(!matches(&deep, &env)); // does not panic; over the cap → unknown → false
                                        // sane nesting depths still parse + evaluate.
        assert!(matches("(((min-width: 1px)))", &env));
        assert!(matches("((min-width: 1px) and (max-width: 5000px))", &env));
    }

    // --- Codex R8 regressions ---------------------------------------------

    #[test]
    fn direct_px_breakpoints_are_not_widened_by_tolerance() {
        // R8-1: the conversion tolerance is scoped to lossy unit conversions, so
        // a *direct* px `<length>` compares EXACTLY — a fractional px breakpoint
        // within the old ~0.001px tolerance of the viewport must NOT spuriously
        // match (it would select the wrong `@media` branch). §2.4.3 is ordinary
        // mathematical comparison.
        let env = landscape(); // width 1024
        assert!(!matches("(min-width: 1024.0005px)", &env)); // 1024 < 1024.0005 → false
        assert!(!matches("(max-width: 1023.9995px)", &env)); // 1024 > 1023.9995 → false
        assert!(!matches("(width: 1024.0005px)", &env)); // 1024 ≠ 1024.0005 → false
                                                         // fractional breakpoints still resolve correctly on either side.
        let env600 = MediaEnvironment {
            viewport_width: 600.0,
            ..landscape()
        };
        let env601 = MediaEnvironment {
            viewport_width: 601.0,
            ..landscape()
        };
        assert!(!matches("(min-width: 600.5px)", &env600)); // 600 < 600.5
        assert!(matches("(min-width: 600.5px)", &env601)); // 601 ≥ 600.5
    }

    #[test]
    fn negative_length_operands_keep_their_sign() {
        // MQ4 §§2.4.3, 4.1–4.2: a zero viewport is strictly above a negative
        // operand, even inside the conversion tolerance for tiny lengths.
        let zero = MediaEnvironment {
            viewport_width: 0.0,
            viewport_height: 0.0,
            ..landscape()
        };
        for axis in ["width", "height"] {
            for literal in ["-1px", "-2.54cm", "-0.00000001cm"] {
                for value in [literal.to_owned(), format!("calc({literal})")] {
                    for (query, expected) in [
                        (format!("({axis}: {value})"), false),
                        (format!("({axis} = {value})"), false),
                        (format!("({axis} < {value})"), false),
                        (format!("({axis} <= {value})"), false),
                        (format!("({axis} > {value})"), true),
                        (format!("({axis} >= {value})"), true),
                        (format!("({value} < {axis})"), true),
                        (format!("(max-{axis}: {value})"), false),
                        (format!("(min-{axis}: {value})"), true),
                    ] {
                        assert_eq!(matches(&query, &zero), expected, "{query}");
                    }
                }
            }
            assert!(matches(&format!("not ({axis} <= calc(1px - 2px))"), &zero));
            assert!(matches(&format!("({axis}: calc(0px))"), &zero));
            assert!(matches(&format!("({axis} < calc(1px))"), &zero));
        }
    }

    // --- Codex R9 regressions ---------------------------------------------

    #[test]
    fn calc_nan_is_censored_to_zero() {
        // CSS Values 4 §10.9.2: a top-level calc() NaN is censored to zero.
        let zero_w = MediaEnvironment {
            viewport_width: 0.0,
            ..landscape()
        };
        assert!(matches("(width: calc(0px / 0))", &zero_w)); // NaN→0, 0 == 0
        assert!(matches("(max-width: calc(0px / 0))", &zero_w)); // 0 ≤ 0
        assert!(matches("(min-width: calc(0px / 0))", &landscape())); // 1024 ≥ 0
        assert!(!matches("(width: calc(0px / 0))", &landscape())); // 1024 ≠ 0
    }

    #[test]
    fn media_type_matches_environment_medium() {
        // R9-2 / §2.3: `screen`/`print` match the device's actual output medium,
        // read from the environment — not hard-coded to screen. `@media print`
        // applies in paged output and not on screen, and vice versa; `all`
        // matches either.
        let print = MediaEnvironment {
            medium: Medium::Print,
            ..landscape()
        };
        assert!(matches("print", &print));
        assert!(!matches("screen", &print));
        assert!(matches("all", &print));
        assert!(matches("print and (min-width: 500px)", &print)); // medium + width
        assert!(!matches("screen and (min-width: 500px)", &print));
        // a screen environment is the mirror image.
        assert!(matches("screen", &landscape()));
        assert!(!matches("print", &landscape()));
        assert!(matches("not print", &landscape())); // negatable
    }

    // --- §2.5 combining ----------------------------------------------------

    #[test]
    fn and_or_not_combining() {
        let env = landscape();
        assert!(matches("screen and (min-width: 500px)", &env));
        assert!(!matches("screen and (min-width: 5000px)", &env));
        assert!(matches(
            "(min-width: 500px) and (orientation: landscape)",
            &env
        ));
        assert!(matches(
            "(min-width: 5000px) or (orientation: landscape)",
            &env
        ));
        assert!(matches("not (min-width: 5000px)", &env));
    }

    #[test]
    fn mixed_and_or_is_not_all() {
        // §3.2: mixing `and` + `or` at one level is a grammar error → not all.
        assert!(!matches(
            "(min-width: 1px) and (min-height: 1px) or (color)",
            &landscape()
        ));
    }

    // --- VM ≥ boa parity-superset (boa's 4 features: max/min width/height) --

    #[test]
    fn boa_parity_superset() {
        let env = landscape(); // 1024×768
                               // Each of boa's 4 features yields the same boolean a min/max string
                               // splitter would: actual vs threshold.
        assert!(matches("(min-width: 1024px)", &env));
        assert!(!matches("(min-width: 1025px)", &env));
        assert!(matches("(max-width: 1024px)", &env));
        assert!(!matches("(max-width: 1023px)", &env));
        assert!(matches("(min-height: 768px)", &env));
        assert!(!matches("(min-height: 769px)", &env));
        assert!(matches("(max-height: 768px)", &env));
        assert!(!matches("(max-height: 767px)", &env));
    }
}

#[cfg(test)]
mod conversion_tests {
    use super::*;

    #[test]
    fn viewport_families_resolve_in_media_queries() {
        let env = MediaEnvironment {
            viewport_width: 800.,
            viewport_height: 600.,
            ..MediaEnvironment::default()
        };
        for prefix in ["s", "l", "d"] {
            for (feature, axis) in [
                ("width", "w"),
                ("height", "h"),
                ("width", "max"),
                ("height", "min"),
            ] {
                let value = format!("100{prefix}v{axis}");
                for operand in [value.clone(), format!("calc({value})")] {
                    let query = parse_media_query_list(&format!("({feature}: {operand})"));
                    assert!(evaluate(&query, &env), "{operand}");
                }
            }
        }
    }

    #[test]
    fn absent_reference_units_do_not_become_pixel_thresholds() {
        for unit in
            "ex rex cap rcap ch rch ic ric lh rlh vi vb lvi lvb svi svb dvi dvb".split_whitespace()
        {
            for operand in [format!("1{unit}"), format!("calc(1{unit})")] {
                let query = parse_media_query_list(&format!("(width >= {operand})"));
                assert!(!evaluate(&query, &MediaEnvironment::default()), "{operand}");
            }
        }
    }

    #[test]
    fn physical_and_exact_thresholds_keep_comparison_policy_after_serialization() {
        for (operand, physical) in [
            ("96px", false),
            ("calc(96px)", false),
            ("2.54cm", true),
            ("calc(2.54cm)", true),
        ] {
            for width in [
                96.0_f64.next_down(),
                96.,
                96.0_f64.next_up(),
                95.99995,
                96.00005,
                95.9998,
                96.0002,
            ] {
                let env = MediaEnvironment {
                    viewport_width: width,
                    ..MediaEnvironment::default()
                };
                let equal = if physical {
                    (width - 96.).abs() <= 0.000_096
                } else {
                    width == 96.
                };
                for (op, expected) in [
                    ("=", equal),
                    (">", !equal && width > 96.),
                    ("<", !equal && width < 96.),
                    (">=", equal || width > 96.),
                    ("<=", equal || width < 96.),
                ] {
                    let source = format!("(width {op} {operand})");
                    let parsed = parse_media_query_list(&source);
                    let serialized = parsed.to_string();
                    assert!(serialized.contains(operand), "{source} -> {serialized}");
                    for query in [parsed, parse_media_query_list(&serialized)] {
                        assert_eq!(evaluate(&query, &env), expected, "{source} at {width}");
                    }
                }
            }
        }
    }
}
