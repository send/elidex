use super::{sanitize, util, FormControlKind, FormControlState};

impl FormControlState {
    /// Returns the current value.
    #[must_use]
    pub fn value(&self) -> std::borrow::Cow<'_, str> {
        let text = self.value.to_scalar();
        if self.kind == FormControlKind::TextArea && text.contains('\r') {
            return sanitize::normalize_newlines(&text).into();
        }
        text
    }

    /// HTML textarea API value with exact UTF-16 units and normalized newlines.
    pub fn api_value(&self) -> elidex_plugin::DomString {
        if self.kind != FormControlKind::TextArea || !self.value.units().any(|u| u == 13) {
            return self.value.clone();
        }
        let mut units = self.value.units().peekable();
        let mut normalized = Vec::new();
        while let Some(unit) = units.next() {
            if unit == 13 {
                units.next_if_eq(&10);
                normalized.push(10);
            } else {
                normalized.push(unit);
            }
        }
        elidex_plugin::DomString::from_units(normalized)
    }

    pub(super) fn edit_value(
        &mut self,
        bytes: std::ops::Range<usize>,
        replacement: &elidex_plugin::DomString,
    ) {
        let range = if self.kind == FormControlKind::TextArea {
            util::textarea_raw_range(&self.value, bytes)
        } else {
            let scalar = self.value.to_scalar();
            util::byte_offset_to_utf16(&scalar, bytes.start)
                ..util::byte_offset_to_utf16(&scalar, bytes.end)
        };
        self.value
            .replace(range.start, range.len(), replacement)
            .expect("mapped edit lies within raw value");
    }
}
