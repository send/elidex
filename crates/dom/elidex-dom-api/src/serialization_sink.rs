//! Streaming output for DOM serialization.
use std::convert::Infallible;

pub(crate) trait Sink {
    type Error;
    fn write(&mut self, unit: u16) -> Result<(), Self::Error>;
    fn name(&mut self, name: elidex_ecs::NameUnits<'_>) -> Result<(), Self::Error> {
        match name {
            elidex_ecs::NameUnits::Scalar(s) => self.units(s.encode_utf16()),
            elidex_ecs::NameUnits::Dom(s) => self.units(s.units()),
        }
    }
    fn units(&mut self, units: impl Iterator<Item = u16>) -> Result<(), Self::Error> {
        for unit in units {
            self.write(unit)?;
        }
        Ok(())
    }
}

impl Sink for Vec<u16> {
    type Error = Infallible;
    fn write(&mut self, unit: u16) -> Result<(), Self::Error> {
        self.push(unit);
        Ok(())
    }
    fn units(&mut self, units: impl Iterator<Item = u16>) -> Result<(), Self::Error> {
        self.extend(units);
        Ok(())
    }
}

/// Infra §4.7 convert, then Encoding §6 UTF-8 encode (XHR §3.5.6 step 4.2).
/// A pair can span adjacent text nodes, so only finish flushes a trailing lead.
pub(crate) struct Utf8 {
    pub(crate) bytes: Vec<u8>,
    limit: usize,
    lead: Option<u16>,
}

impl Utf8 {
    pub(crate) fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
            lead: None,
        }
    }
    fn scalar(&mut self, ch: char) -> Result<(), ()> {
        if ch.len_utf8() > self.limit - self.bytes.len() {
            return Err(());
        }
        self.bytes
            .extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
        Ok(())
    }
    pub(crate) fn finish(mut self) -> Option<Vec<u8>> {
        if self.lead.is_some() {
            self.scalar(char::REPLACEMENT_CHARACTER).ok()?;
        }
        Some(self.bytes)
    }
}

impl Sink for Utf8 {
    type Error = ();
    fn write(&mut self, unit: u16) -> Result<(), ()> {
        if let Some(lead) = self.lead.take() {
            if (0xdc00..=0xdfff).contains(&unit) {
                let scalar = 0x10000 + (u32::from(lead - 0xd800) << 10) + u32::from(unit - 0xdc00);
                return self.scalar(char::from_u32(scalar).expect("paired surrogates"));
            }
            self.scalar(char::REPLACEMENT_CHARACTER)?;
        }
        if (0xd800..=0xdbff).contains(&unit) {
            // Even an unpaired lead needs three bytes. A pair needs four.
            if self.limit - self.bytes.len() < char::REPLACEMENT_CHARACTER.len_utf8() {
                return Err(());
            }
            self.lead = Some(unit);
            return Ok(());
        }
        self.scalar(char::from_u32(u32::from(unit)).unwrap_or(char::REPLACEMENT_CHARACTER))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_and_isolated_surrogates() {
        for (units, expected) in [
            (&[0xd83d, 0xde00][..], "😀"),
            (&[0xd800], "�"),
            (&[0xdc00], "�"),
            (&[0xd800, 0xd83d, 0xde00], "�😀"),
            (&[0xd800, 65], "�A"),
        ] {
            for limit in [expected.len() - 1, expected.len()] {
                let mut sink = Utf8::new(limit);
                let bytes = units
                    .iter()
                    .try_for_each(|&unit| sink.write(unit))
                    .ok()
                    .and_then(|()| sink.finish());
                assert_eq!(
                    bytes.as_deref(),
                    (limit == expected.len()).then_some(expected.as_bytes())
                );
            }
        }
    }
}
