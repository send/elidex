//! CSS Syntax 3 §6. Parse a formula prefix and test a one-based position.

use cssparser::{Parser, ParserInput, Token};

use super::AnPlusB;

impl AnPlusB {
    pub(super) const IDENTITY: Self = Self { a: 1, b: 0 };
    pub(super) const FIRST: Self = Self { a: 0, b: 1 };

    /// The caller owns any remaining tokens, including argument exhaustion.
    pub(super) fn parse<'i>(
        input: &mut Parser<'i, '_>,
    ) -> Result<Self, cssparser::ParseError<'i, ()>> {
        let start = input.position();
        let (a, mut b) = cssparser::parse_nth(input)?;
        // cssparser 0.37 clamps integers to i32. With a separate minus it
        // clamps the unsigned magnitude *before* negation. Restore the
        // signed limit so 2n - 2147483648 and 2n-2147483648 agree.
        if b == -i32::MAX && oversized_signless_offset(input.slice_from(start)) {
            b = i32::MIN;
        }
        Ok(Self { a, b })
    }

    pub(super) fn matches(self, index: usize) -> bool {
        if index == 0 {
            return false;
        }
        // i = An + B with n >= 0. Widen before subtraction, even for
        // i32::MIN coefficients and positions beyond the signed range.
        let delta = index as i128 - i128::from(self.b);
        let step = i128::from(self.a);
        if step == 0 {
            return delta == 0;
        }
        delta % step == 0 && delta / step >= 0
    }
}

// Inspect only the final token consumed by parse_nth. Signed numbers and
// negative suffixes in identifiers or dimensions already include their sign.
fn oversized_signless_offset(formula: &str) -> bool {
    let mut input = ParserInput::new(formula);
    let mut tokens = Parser::new(&mut input);
    let mut oversized = false;
    loop {
        let start = tokens.position();
        let Ok(token) = tokens.next_including_whitespace_and_comments() else {
            return oversized;
        };
        oversized = matches!(
            token,
            Token::Number {
                has_sign: false,
                int_value: Some(i32::MAX),
                ..
            }
        ) && {
            let digits = tokens.slice_from(start).trim_start_matches('0');
            digits.len() > 10 || (digits.len() == 10 && digits > "2147483647")
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_positions_against_enumerated_nonnegative_n() {
        for a in -5..=5 {
            for b in -5..=5 {
                let formula = AnPlusB { a, b };
                assert!(!formula.matches(0));
                for index in 1..=20 {
                    let expected = (0..=25).any(|n| a * n + b == index);
                    assert_eq!(
                        formula.matches(usize::try_from(index).unwrap()),
                        expected,
                        "{formula:?} at {index}"
                    );
                }
            }
        }
        assert!(AnPlusB { a: 2, b: 1 }.matches(usize::MAX));
        assert!(!AnPlusB { a: -1, b: i32::MAX }.matches(usize::MAX));
        assert!(AnPlusB { a: 1, b: i32::MIN }.matches(usize::MAX));
    }

    #[test]
    fn typed_positions_saturate_only_outside_signed_range() {
        let long = "9".repeat(400);
        for (argument, a, b) in [
            ("2n - 2147483647", 2, -i32::MAX),
            ("2n -2147483647", 2, -i32::MAX),
            ("2n-2147483647", 2, -i32::MAX),
            (r"2n-\32 147483647", 2, -i32::MAX),
            ("2n - /*2147483648*/0002147483647", 2, -i32::MAX),
            ("2n - 0002147483648", 2, i32::MIN),
            ("2n-/**/2147483649", 2, i32::MIN),
            ("-2147483648n+2147483647", i32::MIN, i32::MAX),
            (&format!("-{long}n+{long}"), i32::MIN, i32::MAX),
            (&format!("{long}n - {long}"), i32::MAX, i32::MIN),
            (&format!("n-{long}"), 1, i32::MIN),
        ] {
            let css = format!("{argument} of .x2147483648");
            let mut input = ParserInput::new(&css);
            let mut parser = Parser::new(&mut input);
            assert_eq!(
                AnPlusB::parse(&mut parser).unwrap(),
                AnPlusB { a, b },
                "{argument}"
            );
            parser.expect_ident_matching("of").unwrap();
        }
    }
}
