"""The one Rust scanner: where every comment, string literal and char literal in a source text lies.

`rust_spans(text)` returns `[(kind, start, end)]` in source order, `text[start:end]` being the span as written.
Kinds: `line_comment` (`//`, doc comments included, up to but not including the newline), `block_comment`
(`/* */`, nested), `string` (plain, byte and C strings; the span starts at the opening quote, a `b` / `c`
prefix lies outside it), `raw_string` (`r#"..."#`, `br`, `cr`; the span starts at the prefix) and `char`
(`'x'`, `'\\n'`, `'\\u{..}'`). A lifetime is none of them.

An unterminated block comment, plain string or raw string raises `UnterminatedSpan(kind, line, spans)`; `line` is
the 1-based line the span opens on and `spans` are the spans found before it. A caller that can live with the
text it has (`scripts/test_ci_paths_complement.py`'s `rust_literals`) catches it and uses `spans`; a caller that
needs the whole text scanned (`.claude/tools/render_constructs_ratchet.py`) lets it through.

Standard library only. Plan of record: docs/plans/2026-12-render-constructs-bx0-census-ratchet.md, 4.1 "One lexer".
"""

from __future__ import annotations

import re

_RS_TOKEN = re.compile(r"//[^\n]*|/\*|(?<![A-Za-z0-9_])(?:br|cr|r)(#*)\"|\"|'")
_RS_STRING = re.compile(r"\"((?:[^\"\\]|\\.)*)\"", re.S)
_RS_CHAR = re.compile(r"'(?:[^'\\\n]|\\(?:u\{[0-9A-Fa-f_]+\}|x[0-9A-Fa-f]{2}|.))'")


class UnterminatedSpan(Exception):
    """A comment, string or raw string with no end. `spans` are the spans found before it."""

    def __init__(self, kind, line, spans):
        super().__init__("unterminated %s opened on line %d" % (kind, line))
        self.kind = kind
        self.line = line
        self.spans = spans


def rust_spans(text):
    """[(kind, start, end)] of every comment, string and char literal of `text`; raises UnterminatedSpan."""
    out = []
    pos = 0
    n = len(text)
    while True:
        m = _RS_TOKEN.search(text, pos)
        if m is None:
            return out
        tok = m.group(0)
        if tok.startswith("//"):
            out.append(("line_comment", m.start(), m.end()))
            pos = m.end()
        elif tok == "/*":
            depth, i = 1, m.end()
            while depth:
                a, b = text.find("/*", i), text.find("*/", i)
                if b < 0:
                    raise UnterminatedSpan("block_comment", text.count("\n", 0, m.start()) + 1, out)
                if 0 <= a < b:
                    depth, i = depth + 1, a + 2
                else:
                    depth, i = depth - 1, b + 2
            out.append(("block_comment", m.start(), i))
            pos = i
        elif tok == "'":
            cm = _RS_CHAR.match(text, m.start())
            if cm:
                out.append(("char", cm.start(), cm.end()))
                pos = cm.end()
            else:
                pos = m.end()
        elif tok == '"':
            sm = _RS_STRING.match(text, m.start())
            if sm is None:
                raise UnterminatedSpan("string", text.count("\n", 0, m.start()) + 1, out)
            out.append(("string", sm.start(), sm.end()))
            pos = sm.end()
        else:  # a raw string: r#"..."#
            hashes = m.group(1)
            end = text.find('"' + hashes, m.end())
            if end < 0:
                raise UnterminatedSpan("raw_string", text.count("\n", 0, m.start()) + 1, out)
            out.append(("raw_string", m.start(), end + 1 + len(hashes)))
            pos = end + 1 + len(hashes)


def mask(text, spans):
    """`text` with every span replaced by spaces, newlines kept: offsets and line numbers do not move."""
    parts = []
    last = 0
    for _, s, e in spans:
        parts.append(text[last:s])
        parts.append(re.sub(r"[^\n]", " ", text[s:e]))
        last = e
    parts.append(text[last:])
    return "".join(parts)
