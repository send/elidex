//! HTML §9.2.5 event-stream line endings.

use super::{SseEvent, SseParserState, MAX_SSE_LINE_SIZE};

#[derive(Default)]
pub(super) struct EventStreamLines {
    line: Vec<u8>,
    skip_lf: bool,
    oversized: bool,
    saw_first_line: bool,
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
            } else {
                self.oversized = true;
            }
            return Ok(None);
        }

        self.skip_lf = byte == b'\r';
        let first = !std::mem::replace(&mut self.saw_first_line, true);
        let event = if std::mem::take(&mut self.oversized) {
            None
        } else {
            let line = std::str::from_utf8(&self.line)?;
            let line = if first {
                line.strip_prefix('\u{feff}').unwrap_or(line)
            } else {
                line
            };
            parser.process_line(line)
        };
        self.line.clear();
        Ok(event)
    }
}
