//! WTF-16 string interner and utilities.

use std::hash::BuildHasher;

use hashbrown::HashTable;

/// WTF-16 string interner with contiguous buffer and span-based indexing.
#[derive(Debug)]
pub struct Wtf16Interner {
    /// The limits of this table, where a test lowers them.
    #[cfg(test)]
    limits: (usize, usize),
    buffer: Vec<u16>,
    spans: Vec<(u32, u32)>, // (offset, length) in u16 units
    table: HashTable<u32>,
    /// Reusable hasher state (foldhash via hashbrown::DefaultHashBuilder).
    hash_builder: hashbrown::DefaultHashBuilder,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // borrow from &self.hash_builder
fn hash_u16(s: &[u16], build: &hashbrown::DefaultHashBuilder) -> u64 {
    build.hash_one(s)
}

impl Wtf16Interner {
    pub const MAX_STRINGS: usize = 16 * 1024 * 1024;
    const MAX_BUFFER_UNITS: usize = 128 * 1024 * 1024; // 256 MiB worth of u16

    pub fn new() -> Self {
        let mut si = Self {
            #[cfg(test)]
            limits: (Self::MAX_STRINGS, Self::MAX_BUFFER_UNITS),
            buffer: Vec::with_capacity(4096),
            spans: Vec::with_capacity(256),
            table: HashTable::with_capacity(256),
            hash_builder: hashbrown::DefaultHashBuilder::default(),
        };
        // Index 0 = empty string
        si.spans.push((0, 0));
        si.table
            .insert_unique(hash_u16(&[], &si.hash_builder), 0, |_| {
                hash_u16(&[], &si.hash_builder)
            });
        si
    }

    /// Lower the limits to `strings` entries and `units` code units in all.
    #[cfg(test)]
    pub(crate) fn set_limits(&mut self, strings: usize, units: usize) {
        self.limits = (strings, units);
    }

    #[cfg(all(test, feature = "engine"))]
    pub(crate) fn reset_limits(&mut self) {
        self.limits = (Self::MAX_STRINGS, Self::MAX_BUFFER_UNITS);
    }

    /// The limits on the number of entries and on their code units in all.
    #[cfg(not(test))]
    #[allow(clippy::unused_self)] // a test reads them from the table
    fn limits(&self) -> (usize, usize) {
        (Self::MAX_STRINGS, Self::MAX_BUFFER_UNITS)
    }

    #[cfg(test)]
    fn limits(&self) -> (usize, usize) {
        self.limits
    }

    fn slice(&self, idx: u32) -> &[u16] {
        let (off, len) = self.spans[idx as usize];
        &self.buffer[off as usize..(off + len) as usize]
    }

    /// Intern from raw WTF-16 slice.  A caller that must know whether there is room
    /// uses [`Self::try_intern_wtf16`].
    pub fn intern_wtf16(&mut self, units: &[u16]) -> u32 {
        self.try_intern_wtf16(units).unwrap_or(0)
    }

    /// Intern from raw WTF-16 slice.  `None`: `units` is not in the table, and
    /// the table has no room for it.
    pub fn try_intern_wtf16(&mut self, units: &[u16]) -> Option<u32> {
        let h = hash_u16(units, &self.hash_builder);
        let spans = &self.spans;
        let buffer: &[u16] = &self.buffer;
        if let Some(&idx) = self.table.find(h, |&idx| {
            let (off, len) = spans[idx as usize];
            &buffer[off as usize..(off + len) as usize] == units
        }) {
            return Some(idx);
        }

        let (max_strings, max_units) = self.limits();
        if self.spans.len() >= max_strings || self.buffer.len() + units.len() > max_units {
            return None;
        }

        let idx = u32::try_from(self.spans.len()).ok()?;
        let offset = u32::try_from(self.buffer.len()).ok()?;
        let slen = u32::try_from(units.len()).ok()?;
        self.buffer.extend_from_slice(units);
        self.spans.push((offset, slen));

        let spans = &self.spans;
        let buffer: &[u16] = &self.buffer;
        self.table.insert_unique(h, idx, |&i| {
            let (off, len) = spans[i as usize];
            hash_u16(
                &buffer[off as usize..(off + len) as usize],
                &self.hash_builder,
            )
        });

        Some(idx)
    }

    /// Intern from UTF-8 &str.  A caller that must know whether there is room uses
    /// [`Self::try_intern`].
    pub fn intern(&mut self, s: &str) -> u32 {
        self.try_intern(s).unwrap_or(0)
    }

    /// Intern from UTF-8 &str (convenience — converts to WTF-16 internally).
    /// Uses a stack buffer for short strings (≤64 code units) to avoid heap allocation.
    /// `None`: `s` is not in the table, and the table has no room for it.
    pub fn try_intern(&mut self, s: &str) -> Option<u32> {
        // Most interned strings (property names, keywords) are short ASCII.
        // Stack buffer avoids heap allocation for the common case.
        let mut stack_buf = [0u16; 64];
        let mut i = 0;
        let mut needs_heap = false;
        for u in s.encode_utf16() {
            if i >= stack_buf.len() {
                needs_heap = true;
                break;
            }
            stack_buf[i] = u;
            i += 1;
        }
        if needs_heap {
            let units: Vec<u16> = s.encode_utf16().collect();
            self.try_intern_wtf16(&units)
        } else {
            self.try_intern_wtf16(&stack_buf[..i])
        }
    }

    /// Get WTF-16 content for an interned string.
    #[inline]
    pub fn get(&self, id: u32) -> &[u16] {
        debug_assert!(
            (id as usize) < self.spans.len(),
            "Wtf16Interner::get: id {} out of bounds (len={})",
            id,
            self.spans.len()
        );
        self.slice(id)
    }

    /// Get as UTF-8 String (lossy for lone surrogates).
    pub fn get_utf8(&self, id: u32) -> String {
        String::from_utf16_lossy(self.get(id))
    }

    /// Look up an already-interned WTF-16 string without inserting.
    pub fn lookup_wtf16(&self, units: &[u16]) -> Option<u32> {
        let h = hash_u16(units, &self.hash_builder);
        let spans = &self.spans;
        let buffer: &[u16] = &self.buffer;
        self.table
            .find(h, |&idx| {
                let (off, len) = spans[idx as usize];
                &buffer[off as usize..(off + len) as usize] == units
            })
            .copied()
    }

    /// Number of interned strings.
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.spans.len()
    }
}

impl Default for Wtf16Interner {
    fn default() -> Self {
        Self::new()
    }
}

// -- UTF-16 string operation helpers ------------------------------------------

/// Naive substring search on WTF-16 slices.
pub fn find_u16(haystack: &[u16], needle: &[u16]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Reverse substring search on WTF-16 slices (last occurrence).
pub fn rfind_u16(haystack: &[u16], needle: &[u16]) -> Option<usize> {
    if needle.is_empty() {
        return Some(haystack.len());
    }
    if needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).rposition(|w| w == needle)
}

/// Check if haystack starts with needle at the given UTF-16 offset.
pub fn starts_with_u16(haystack: &[u16], needle: &[u16], offset: usize) -> bool {
    haystack
        .get(offset..offset + needle.len())
        .is_some_and(|s| s == needle)
}

/// Check if haystack[..end] ends with needle.
pub fn ends_with_u16(haystack: &[u16], needle: &[u16], end: usize) -> bool {
    end >= needle.len()
        && haystack
            .get(end - needle.len()..end)
            .is_some_and(|s| s == needle)
}

/// ES2020 whitespace check on a single UTF-16 code unit.
pub fn is_js_whitespace(u: u16) -> bool {
    matches!(
        u,
        0x0009 | 0x000A | 0x000B | 0x000C | 0x000D | 0x0020 | 0x00A0 | 0x1680 | 0x2000
            ..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000 | 0xFEFF
    )
}

/// Trim leading and trailing JS whitespace from a WTF-16 slice.
pub fn trim_u16(s: &[u16]) -> &[u16] {
    let start = s
        .iter()
        .position(|&u| !is_js_whitespace(u))
        .unwrap_or(s.len());
    let end = s
        .iter()
        .rposition(|&u| !is_js_whitespace(u))
        .map_or(start, |i| i + 1);
    &s[start..end]
}

/// Apply a per-char case mapping to a WTF-16 slice.
/// Valid surrogate pairs are decoded to a code point, case-mapped, and re-encoded.
/// Lone surrogates are preserved unchanged.
fn case_map_u16<I: Iterator<Item = char>>(units: &[u16], map: impl Fn(char) -> I) -> Vec<u16> {
    let mut result = Vec::with_capacity(units.len());
    let mut i = 0;
    while i < units.len() {
        let u = units[i];
        if (0xD800..=0xDBFF).contains(&u) {
            if i + 1 < units.len() && (0xDC00..=0xDFFF).contains(&units[i + 1]) {
                // Valid surrogate pair — decode to code point, case map, re-encode.
                let hi = u32::from(u);
                let lo = u32::from(units[i + 1]);
                let cp = (hi - 0xD800) * 0x400 + (lo - 0xDC00) + 0x10000;
                if let Some(ch) = char::from_u32(cp) {
                    let mut buf = [0u16; 2];
                    for mapped in map(ch) {
                        let encoded = mapped.encode_utf16(&mut buf);
                        result.extend_from_slice(encoded);
                    }
                } else {
                    result.push(u);
                    result.push(units[i + 1]);
                }
                i += 2;
            } else {
                // Lone high surrogate — preserve
                result.push(u);
                i += 1;
            }
        } else if (0xDC00..=0xDFFF).contains(&u) {
            // Lone low surrogate — preserve
            result.push(u);
            i += 1;
        } else {
            // BMP character — case map via char
            if let Some(ch) = char::from_u32(u32::from(u)) {
                let mut buf = [0u16; 2];
                for mapped in map(ch) {
                    let encoded = mapped.encode_utf16(&mut buf);
                    result.extend_from_slice(encoded);
                }
            } else {
                result.push(u);
            }
            i += 1;
        }
    }
    result
}

/// toLowerCase on WTF-16. Surrogate pairs/lone surrogates are preserved.
pub fn to_lower_u16(units: &[u16]) -> Vec<u16> {
    case_map_u16(units, char::to_lowercase)
}

/// toUpperCase on WTF-16. Surrogate pairs/lone surrogates are preserved.
pub fn to_upper_u16(units: &[u16]) -> Vec<u16> {
    case_map_u16(units, char::to_uppercase)
}

#[cfg(test)]
mod tests {
    use super::Wtf16Interner;

    #[test]
    fn a_table_without_a_free_entry_still_finds_what_it_has() {
        let mut table = Wtf16Interner::new();
        let a = table.try_intern("a").unwrap();
        table.set_limits(3, usize::MAX);
        let b = table.try_intern("b").unwrap();
        assert_eq!(table.len(), 3);
        assert_eq!(table.try_intern("c"), None);
        assert_eq!(table.try_intern_wtf16(&[0xD800]), None);
        assert_eq!(table.len(), 3);
        assert_eq!(table.try_intern("a"), Some(a));
        assert_eq!(table.try_intern("b"), Some(b));
        assert_eq!(table.try_intern(""), Some(0));
        assert_eq!(table.intern("c"), 0);
        assert_eq!(table.intern("b"), b);
    }

    #[test]
    fn a_table_without_free_units_still_finds_what_it_has() {
        let mut table = Wtf16Interner::new();
        table.set_limits(usize::MAX, 4);
        let long = "x".repeat(65);
        assert_eq!(table.try_intern(&long), None);
        let abc = table.try_intern("abc").unwrap();
        assert_eq!(table.try_intern("de"), None);
        let d = table.try_intern("d").unwrap();
        assert_eq!(table.try_intern("e"), None);
        assert_eq!(table.try_intern("abc"), Some(abc));
        assert_eq!(table.try_intern("d"), Some(d));
        assert_eq!(table.try_intern(""), Some(0));
        assert_eq!(table.get_utf8(abc), "abc");
    }
}
