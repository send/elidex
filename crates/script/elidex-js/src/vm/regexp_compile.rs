//! Guarded RegExp compilation. See docs/plans/2026-11-vm-stack-safety-guard-pr1.md §6.2.
use super::value::VmError;
use crate::regexp::MAX_REGEXP_DEPTH;

// §6.2 measured per-level byte costs, including the safety margin.
const REGEXP_GROUP_COST: usize = if cfg!(debug_assertions) { 6592 } else { 1664 };
const REGEXP_ALT_COST: usize = if cfg!(debug_assertions) { 1088 } else { 256 };

#[derive(Default)]
struct Frame {
    alternatives: usize,
    best: usize,
}

impl Frame {
    fn cost(&self) -> usize {
        self.best.max(self.alternatives)
    }

    // Alternatives nest to the right. Only the preceding branches of a
    // parent and the deepest child on that path contribute simultaneously.
    fn close(&mut self, child: &Self) {
        let cost = self
            .alternatives
            .saturating_add(REGEXP_GROUP_COST)
            .saturating_add(child.cost());
        self.best = self.best.max(cost);
    }
}

fn weight(pattern: &[u16]) -> Result<usize, VmError> {
    let mut parents = Vec::new();
    let mut current = Frame::default();
    let mut class = false;
    let mut units = pattern.iter().copied();
    while let Some(unit) = units.next() {
        let Ok(c) = u8::try_from(unit) else { continue };
        match c {
            b'\\' => {
                units.next();
            }
            b']' => class = false,
            _ if class => {}
            b'[' => class = true,
            b'(' => {
                if parents.len() >= MAX_REGEXP_DEPTH as usize {
                    return Err(VmError::range_error(
                        "Maximum regular expression nesting depth exceeded",
                    ));
                }
                parents.push(std::mem::take(&mut current));
            }
            b'|' => current.alternatives = current.alternatives.saturating_add(REGEXP_ALT_COST),
            b')' => {
                if let Some(mut parent) = parents.pop() {
                    parent.close(&current);
                    current = parent;
                }
            }
            _ => {}
        }
    }
    // Even a malformed pattern must have room to parse before reporting syntax.
    while let Some(mut parent) = parents.pop() {
        parent.close(&current);
        current = parent;
    }
    Ok(current.cost())
}

impl super::VmInner {
    /// ECMA-262 §22.2.3.3 steps 14–15 and 22. All VM pattern compilation
    /// passes the depth and available stack checks before parsing.
    /// Keep Unicode sets disabled until nested class sets are covered by that
    /// guard (#11-vm-regexp-v-flag-dropped).
    #[cfg_attr(not(feature = "engine"), allow(clippy::unused_self))] // Only engine builds have a realm policy.
    pub(super) fn compile_regexp(
        &self,
        pattern: &[u16],
        flags: &[u16],
    ) -> Result<regress::Regex, VmError> {
        let extra = weight(pattern)?;
        crate::stack_guard::ensure_stack_with_extra(extra)
            .map_err(|_| VmError::resource_limit())?;
        let mut options = regress::Flags::default();
        for &unit in flags {
            match u8::try_from(unit) {
                Ok(b'i') => options.icase = true,
                Ok(b'm') => options.multiline = true,
                Ok(b's') => options.dot_all = true,
                Ok(b'u') => options.unicode = true,
                _ => {}
            }
        }
        // §22.2.1 and B.1.2. The matcher admits Annex B extensions in
        // non-Unicode mode. A standalone VM has no compatibility policy.
        #[cfg(feature = "engine")]
        let annex_b = self
            .spec_level_policy
            .installs_es(elidex_plugin::EsSpecLevel::AnnexB);
        #[cfg(not(feature = "engine"))]
        let annex_b = false;
        if !annex_b && !code_points(flags) {
            use crate::regexp::ValidationError;
            crate::regexp::validate_non_unicode(pattern).map_err(|err| match err {
                ValidationError::Syntax(e) => VmError::syntax_error(e.message),
                ValidationError::ResourceLimit => VmError::resource_limit(),
            })?;
        }
        // §22.2.3.3 steps 12–13. Preserve lone surrogates in either mode.
        // Existing v literals retain their decoder without enabling set syntax.
        let result = if code_points(flags) {
            let points = char::decode_utf16(pattern.iter().copied())
                .map(|c| c.map_or_else(|e| u32::from(e.unpaired_surrogate()), u32::from));
            regress::Regex::from_unicode(points, options)
        } else {
            regress::Regex::from_unicode(pattern.iter().copied().map(u32::from), options)
        };
        // Step 15 specifies SyntaxError. The diagnostic text is VM-defined.
        result.map_err(|e| VmError::syntax_error(format!("Invalid RegExp: {e}")))
    }
}

pub(super) fn code_points(flags: &[u16]) -> bool {
    flags.contains(&u16::from(b'u')) || flags.contains(&u16::from(b'v'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cost(s: &str) -> usize {
        weight(&s.encode_utf16().collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn only_group_names_decode_pairs_in_the_core_grammar() {
        for pattern in [r"(?<𝒜>x)\k<𝒜>", r"(?<a𝒜>x)\k<a𝒜>", r"\𝒜"] {
            assert!(
                crate::regexp::validate_non_unicode(&pattern.encode_utf16().collect::<Vec<_>>())
                    .is_ok(),
                "{pattern}"
            );
        }
    }

    #[test]
    fn skips_classes_and_escaped_delimiters() {
        assert_eq!(cost(r"[\](|)]\(\|\)"), 0);
        assert_eq!(cost(r"\\(x)"), REGEXP_GROUP_COST);
        assert_eq!(cost("ĨĬż"), 0);
    }

    #[test]
    fn cost_tracks_a_single_path() {
        let g = REGEXP_GROUP_COST;
        let a = REGEXP_ALT_COST;
        assert_eq!(cost("(a|b)(c|d)"), g + a);
        assert_eq!(cost("a|(b|(c|d))"), 2 * g + 3 * a);
        assert_eq!(cost("((x))|y|z"), 2 * g);
        assert_eq!(cost("a|(b|(c|d"), 2 * g + 3 * a);
    }
}
