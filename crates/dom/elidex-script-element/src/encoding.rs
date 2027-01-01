//! HTML §4.12.1.1 prepare step 25 and §8.1.4.2 fetch a classic script.

use elidex_ecs::DocumentEncoding;
use encoding_rs::Encoding;

/// The encoding that a classic script falls back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScriptEncoding(pub(crate) &'static Encoding);

impl ScriptEncoding {
    /// The encoding that the `charset` attribute names, or else that of the document.
    pub(crate) fn prepare(document: DocumentEncoding, charset: Option<&str>) -> Self {
        let named = charset.and_then(|label| Encoding::for_label(label.as_bytes()));
        Self(named.unwrap_or(document.encoding()))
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
