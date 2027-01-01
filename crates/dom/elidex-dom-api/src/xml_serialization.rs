//! Character escaping for XMLSerializer (HTML §8.5.9).
//! Work in DOMString code units so unchanged data passes through intact.

use crate::serialization_sink::Sink;
/// DOM Parsing §5.2.1.5 `#dfn-xml-serializing-a-text-node`, steps 3–5.
/// HTML §8.5.9 passes require well-formed = false, skipping step 2.
pub(crate) fn push_xml_text<S: Sink>(
    out: &mut S,
    units: impl Iterator<Item = u16>,
) -> Result<(), S::Error> {
    for unit in units {
        match unit {
            0x26 => out.units("&amp;".encode_utf16())?,
            0x3c => out.units("&lt;".encode_utf16())?,
            0x3e => out.units("&gt;".encode_utf16())?,
            _ => out.write(unit)?,
        }
    }
    Ok(())
}

/// DOM Parsing §5.2.1.1.3 `#dfn-serializing-an-attribute-value`, step 3.
/// HTML §8.5.9 passes require well-formed = false and the value is present.
/// The normative replacement list omits `>` despite the informative note.
pub(crate) fn push_xml_attribute_value<S: Sink>(
    out: &mut S,
    units: impl Iterator<Item = u16>,
) -> Result<(), S::Error> {
    for unit in units {
        match unit {
            0x26 => out.units("&amp;".encode_utf16())?,
            0x22 => out.units("&quot;".encode_utf16())?,
            0x3c => out.units("&lt;".encode_utf16())?,
            0x09 => out.units("&#9;".encode_utf16())?,
            0x0a => out.units("&#xA;".encode_utf16())?,
            0x0d => out.units("&#xD;".encode_utf16())?,
            _ => out.write(unit)?,
        }
    }
    Ok(())
}
