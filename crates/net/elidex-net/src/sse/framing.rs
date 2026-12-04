//! HTML §9.2.5 event-stream line endings.

use super::{SseEvent, SseParserState, MAX_SSE_LINE_SIZE};

#[derive(Default)]
pub(super) struct EventStreamLines {
    line: Vec<u8>,
    skip_lf: bool,
    oversized: bool,
    checked_bom: bool,
}

impl EventStreamLines {
    pub(super) fn push(
        &mut self,
        byte: u8,
        parser: &mut SseParserState,
    ) -> Result<Option<SseEvent>, std::str::Utf8Error> {
        // A CR ends the line immediately. Only an immediately following LF
        // belongs to that same delimiter, including across transport reads.
        if std::mem::take(&mut self.skip_lf) && byte == b'\n' {
            return Ok(None);
        }
        if !matches!(byte, b'\r' | b'\n') {
            if self.line.len() < MAX_SSE_LINE_SIZE {
                self.line.push(byte);
                if !self.checked_bom && self.line.len() == 3 {
                    self.checked_bom = true;
                    if self.line == b"\xef\xbb\xbf" {
                        self.line.clear();
                    }
                }
            } else {
                self.oversized = true;
            }
            return Ok(None);
        }

        self.skip_lf = byte == b'\r';
        self.checked_bom = true;
        let event = if std::mem::take(&mut self.oversized) {
            None
        } else {
            let line = std::str::from_utf8(&self.line)?;
            parser.process_line(line)
        };
        self.line.clear();
        Ok(event)
    }
}
