use cssparser::{Parser, ParserInput};

/// Map the original source slices between top-level comma tokens (CSS Syntax
/// §5.4.10), including empty items. The caller owns the cap and item grammar.
pub fn map_comma_list<'i, T>(
    source: &'i str,
    limit: usize,
    mut convert: impl FnMut(&'i str) -> T,
) -> Vec<T> {
    let mut values = Vec::new();
    visit_comma_list(source, limit, |slice| values.push(convert(slice)));
    values
}

/// Visit at most `limit` outer segments, including tokenless segments.
pub fn visit_comma_list<'i>(source: &'i str, limit: usize, mut visit: impl FnMut(&'i str)) {
    let mut input = ParserInput::new(source);
    let mut parser = Parser::new(&mut input);
    for index in 0..limit {
        let start = parser.position();
        // cssparser skips a function or block's contents on the next read.
        // The bounded parser therefore ends only at EOF or an outer comma.
        let slice = parser
            .parse_until_before(cssparser::Delimiter::Comma, |item| {
                while item.next_including_whitespace_and_comments().is_ok() {}
                Ok::<_, cssparser::ParseError<'_, ()>>(item.slice_from(start))
            })
            .expect("draining the segment consumes every token");
        visit(slice);
        if index + 1 == limit || parser.expect_comma().is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_component_source_and_empty_segments() {
        let source = r#",a\,b,"c,d",f([e,f],g), /*,*/ x,,"#;
        assert_eq!(
            map_comma_list(source, 10, |s| s),
            ["", r"a\,b", r#""c,d""#, "f([e,f],g)", " /*,*/ x", "", ""]
        );
        assert_eq!(map_comma_list(source, 2, |s| s), ["", r"a\,b"]);
        assert!(map_comma_list(source, 0, |s| s).is_empty());
    }
}
