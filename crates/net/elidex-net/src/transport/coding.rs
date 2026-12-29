//! Fetch §2.2.4 (handle content codings) and §4.7 (HTTP-network fetch).
//! Each layer consumes a bounded slice and passes output straight to the
//! next layer. Only the final representation accumulates across frames.

use std::io::{self, BufRead, Read};

use bytes::{Buf, Bytes};
use flate2::{bufread::GzDecoder, Decompress, FlushDecompress, Status};

use crate::error::{NetError, NetErrorKind};

// Elidex resource limits. Bound both decoder state and work between yields.
const MAX_LAYERS: usize = 4;
const CHUNK: usize = 16 * 1024;

#[derive(Clone, Copy)]
enum Coding {
    Gzip,
    Deflate,
}

const SUPPORTED: &[(&str, Coding)] = &[("gzip", Coding::Gzip), ("deflate", Coding::Deflate)];

// Fetch §4.6 step 8.20. Advertise only the canonical decoder names.
pub(super) fn accept_encoding() -> &'static str {
    static VALUE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        SUPPORTED
            .iter()
            .map(|(name, _)| *name)
            .collect::<Vec<_>>()
            .join(", ")
    });
    &VALUE
}

fn codings(headers: &[(String, String)]) -> Result<Vec<Coding>, NetError> {
    let mut layers = Vec::new();
    for token in headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("content-encoding"))
        .flat_map(|(_, value)| value.split(','))
        .map(|s| s.trim_matches([' ', '\t']))
    {
        if token.is_empty() || token.eq_ignore_ascii_case("identity") {
            continue;
        }
        // RFC 9110 §8.4.1.3.
        let name = if token.eq_ignore_ascii_case("x-gzip") {
            "gzip"
        } else {
            token
        };
        let Some((_, coding)) = SUPPORTED.iter().find(|(s, _)| name.eq_ignore_ascii_case(s)) else {
            // Even an unknown *inner* coding rules out partial decoding.
            return Ok(Vec::new());
        };
        if layers.len() <= MAX_LAYERS {
            layers.push(*coding);
        }
    }
    if layers.len() > MAX_LAYERS {
        return Err(NetError::new(
            NetErrorKind::ResponseTooLarge,
            "too many content codings",
        ));
    }
    layers.reverse();
    Ok(layers)
}

// A frame boundary is not EOF. GzDecoder retains its header, CRC and
// trailer state on WouldBlock, including across split optional fields.
#[derive(Default)]
struct Input {
    bytes: Bytes,
    eof: bool,
}

impl BufRead for Input {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.bytes.is_empty() && !self.eof {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        Ok(&self.bytes)
    }

    fn consume(&mut self, n: usize) {
        self.bytes.advance(n);
    }
}

impl Read for Input {
    fn read(&mut self, dest: &mut [u8]) -> io::Result<usize> {
        let n = self.fill_buf()?.read(dest)?;
        self.consume(n);
        Ok(n)
    }
}

enum Decoder {
    // RFC 1952 §2.3.1.2. A fresh reader for each member checks reserved
    // FLG bits, FHCRC (including optional fields), CRC32 and ISIZE.
    // Elidex limits each optional header field to 65,535 bytes.
    // GzDecoder enforces this for FNAME and FCOMMENT (excluding NUL).
    Gzip(Box<GzDecoder<Input>>),
    // RFC 9110 §8.4.1.2 requires the zlib wrapper.
    Deflate(Decompress),
}

impl Decoder {
    fn new(coding: Coding) -> Self {
        match coding {
            Coding::Gzip => Self::Gzip(Box::new(GzDecoder::new(Input::default()))),
            Coding::Deflate => Self::Deflate(Decompress::new(true)),
        }
    }

    fn step(&mut self, bytes: &mut Bytes, dest: &mut [u8], eof: bool) -> io::Result<(usize, bool)> {
        match self {
            Self::Gzip(reader) => {
                *reader.get_mut() = Input {
                    bytes: std::mem::take(bytes),
                    eof,
                };
                let result = reader.read(dest);
                *bytes = std::mem::take(&mut reader.get_mut().bytes);
                match result {
                    Ok(n) => Ok((n, n == 0)),
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok((0, false)),
                    Err(e) => Err(e),
                }
            }
            Self::Deflate(decoder) => {
                let (input, output) = (decoder.total_in(), decoder.total_out());
                let flush = if eof {
                    FlushDecompress::Finish
                } else {
                    FlushDecompress::None
                };
                let status = decoder.decompress(bytes, dest, flush)?;
                bytes.advance(usize::try_from(decoder.total_in() - input).unwrap());
                let n = usize::try_from(decoder.total_out() - output).unwrap();
                Ok((n, status == Status::StreamEnd))
            }
        }
    }
}

struct Layer {
    decoder: Decoder,
    done: bool,
    produced: usize,
    scratch: Box<[u8]>,
}

pub(super) struct Body {
    pub(super) encoded: usize,
    pub(super) bytes: Bytes,
}

pub(super) struct Collector {
    encoded: usize,
    layers: Vec<Layer>,
    sink: Sink,
}

impl Collector {
    pub(super) fn new(max: usize) -> Self {
        Self {
            encoded: 0,
            layers: Vec::new(),
            sink: Sink {
                data: Vec::new(),
                max,
                work: 0,
            },
        }
    }

    // A network suspension already yielded the task. Only consecutive
    // ready frames share the work budget within a single poll.
    pub(super) fn network_pending(&mut self) {
        self.sink.work = 0;
    }

    pub(super) async fn push(
        &mut self,
        headers: &[(String, String)],
        mut bytes: Bytes,
    ) -> Result<(), NetError> {
        if bytes.is_empty() {
            return Ok(());
        }
        if self.encoded == 0 {
            self.layers = codings(headers)?
                .into_iter()
                .map(|coding| Layer {
                    decoder: Decoder::new(coding),
                    done: false,
                    produced: 0,
                    scratch: vec![0; CHUNK].into_boxed_slice(),
                })
                .collect();
        }
        self.encoded = self
            .encoded
            .checked_add(bytes.len())
            .filter(|&v| v <= self.sink.max)
            .ok_or_else(too_large)?;
        while !bytes.is_empty() {
            let part = bytes.split_to(CHUNK.min(bytes.len()));
            self.sink.feed(&mut self.layers, part, false).await?;
        }
        Ok(())
    }

    pub(super) async fn finish(mut self) -> Result<Body, NetError> {
        self.sink.feed(&mut self.layers, Bytes::new(), true).await?;
        Ok(Body {
            encoded: self.encoded,
            bytes: self.sink.data.into(),
        })
    }
}

struct Sink {
    data: Vec<u8>,
    max: usize,
    work: usize,
}

fn too_large() -> NetError {
    NetError::new(
        NetErrorKind::ResponseTooLarge,
        "response body exceeded size limit",
    )
}

fn invalid() -> NetError {
    NetError::new(NetErrorKind::Other, "invalid encoded response body")
}

impl Sink {
    fn append(&mut self, bytes: &[u8]) {
        // Input and layer limits already bound the length. Cap geometric
        // growth too, so the last allocation stays within the body limit.
        let needed = self.data.len() + bytes.len();
        if needed > self.data.capacity() {
            let target = self
                .data
                .capacity()
                .saturating_mul(2)
                .min(self.max)
                .max(needed);
            self.data.reserve_exact(target - self.data.len());
        }
        self.data.extend_from_slice(bytes);
    }

    async fn feed(
        &mut self,
        layers: &mut [Layer],
        mut bytes: Bytes,
        eof: bool,
    ) -> Result<(), NetError> {
        let Some((layer, rest)) = layers.split_first_mut() else {
            self.append(&bytes);
            return Ok(());
        };
        while !bytes.is_empty() || (eof && !layer.done) {
            if layer.done {
                if !matches!(layer.decoder, Decoder::Gzip(_)) {
                    return Err(invalid());
                }
                layer.decoder = Decoder::new(Coding::Gzip);
                layer.done = false;
            }
            // Check immediate EOF in the completing poll, even at the deadline.
            if !bytes.is_empty() && self.work >= CHUNK {
                tokio::task::yield_now().await;
                self.work = 0;
            }
            let before = bytes.len();
            let output =
                &mut layer.scratch[..CHUNK.min((self.max - layer.produced).saturating_add(1))];
            let (n, done) = layer
                .decoder
                .step(&mut bytes, output, eof)
                .map_err(|_| invalid())?;
            let consumed = before - bytes.len();
            if consumed == 0 && n == 0 && !done {
                return Err(invalid());
            }
            layer.done = done;
            layer.produced = layer
                .produced
                .checked_add(n)
                .filter(|&v| v <= self.max)
                .ok_or_else(too_large)?;
            self.work += consumed + n;
            if n > 0 {
                if rest.is_empty() {
                    self.append(&output[..n]);
                } else {
                    Box::pin(self.feed(rest, Bytes::copy_from_slice(&output[..n]), false)).await?;
                }
            }
        }
        if eof {
            Box::pin(self.feed(rest, Bytes::new(), true)).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
