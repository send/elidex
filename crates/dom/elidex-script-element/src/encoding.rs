//! HTML §4.12.1.1 prepare step 25 and §8.1.4.2 fetch a classic script.

use elidex_ecs::{EcsDom, Entity};
use encoding_rs::{Encoding, UTF_8};

/// A classic script's fallback encoding. Documents parsed from strings default to UTF-8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptEncoding(pub(crate) &'static Encoding);

impl ScriptEncoding {
    /// Preserve the parser's choice for scripts prepared later in this document.
    pub fn set_document(dom: &mut EcsDom, document: Entity, label: &'static str) {
        if let Some(encoding) = Encoding::for_label(label.as_bytes()) {
            let _ = dom.world_mut().insert_one(document, Self(encoding));
        }
    }

    pub(crate) fn prepare(dom: &EcsDom, document: Entity, charset: Option<&str>) -> Self {
        charset
            .and_then(|label| Encoding::for_label(label.as_bytes()))
            .map_or_else(
                || {
                    dom.world()
                        .get::<&Self>(document)
                        .map_or_else(|_| Self::default(), |encoding| *encoding)
                },
                Self,
            )
    }

    /// Fetch a classic script 5.3–5.5. Encoding Standard #decode sniffs
    /// and strips a BOM before decoding with replacement.
    #[must_use]
    pub fn decode(self, bytes: &[u8], response_charset: Option<&str>) -> String {
        let encoding = response_charset
            .and_then(|label| Encoding::for_label(label.as_bytes()))
            .unwrap_or(self.0);
        encoding.decode(bytes).0.into_owned()
    }
}

impl Default for ScriptEncoding {
    fn default() -> Self {
        Self(UTF_8)
    }
}

#[test]
fn classic_script_decode_honors_the_bom_and_replaces_invalid_sequences() {
    let fallback = ScriptEncoding(encoding_rs::WINDOWS_1252);
    assert_eq!(fallback.decode(&[0xe9], None), "é");
    assert_eq!(fallback.decode(&[0xe9], Some("bad")), "é");
    assert_eq!(fallback.decode(&[0x82, 0xa0], Some(" Shift_JIS ")), "あ");
    assert_eq!(fallback.decode(&[0xfe, 0xff, 0, 65], Some("utf-8")), "A");
    assert_eq!(fallback.decode(&[0xff, 0xfe, 65, 0], None), "A");
    assert_eq!(fallback.decode(&[0xe9], Some("utf-8")), "�");
    assert_eq!(fallback.decode(&[], None), "");
}
