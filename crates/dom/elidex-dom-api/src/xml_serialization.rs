//! Character escaping for XMLSerializer (HTML §8.5.9).
//! Work in DOMString code units so unchanged data passes through intact.

/// DOM Parsing §5.2.1.5 `#dfn-xml-serializing-a-text-node`, steps 3–5.
/// HTML §8.5.9 passes require well-formed = false, skipping step 2.
pub(crate) fn push_xml_text(out: &mut Vec<u16>, units: impl Iterator<Item = u16>) {
    for unit in units {
        match unit {
            0x26 => out.extend("&amp;".encode_utf16()),
            0x3c => out.extend("&lt;".encode_utf16()),
            0x3e => out.extend("&gt;".encode_utf16()),
            _ => out.push(unit),
        }
    }
}

/// DOM Parsing §5.2.1.1.3 `#dfn-serializing-an-attribute-value`, step 3.
/// HTML §8.5.9 passes require well-formed = false and the value is present.
/// The normative replacement list omits `>` despite the informative note.
pub(crate) fn push_xml_attribute_value(out: &mut Vec<u16>, units: impl Iterator<Item = u16>) {
    for unit in units {
        match unit {
            0x26 => out.extend("&amp;".encode_utf16()),
            0x22 => out.extend("&quot;".encode_utf16()),
            0x3c => out.extend("&lt;".encode_utf16()),
            0x09 => out.extend("&#9;".encode_utf16()),
            0x0a => out.extend("&#xA;".encode_utf16()),
            0x0d => out.extend("&#xD;".encode_utf16()),
            _ => out.push(unit),
        }
    }
}
