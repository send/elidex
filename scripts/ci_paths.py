"""Reader and matcher for `.github/ci-paths.yml`, the one definition of the CI path filter.

The CI `changes` job hands that file to dorny/paths-filter; this module reads the same file with a
grammar so small that dorny's matcher and `matches` below agree on every name `irregular` does not
report (plan of record:
docs/plans/2026-12-scoped-local-ci-pr-a-filter-file-complement.md, 4.2 and 4.3). Not a set
member, no tests, no entry point; its controls are `scripts/test_ci_paths.py` and
`scripts/test_ci_paths_complement.py`.

Python 3.9 or later, standard library only, no process started: `scripts/ci_scope.py` (planned in PR-b) is to import
it and run under the same interpreter conditions as `scripts/ci_lock.py`. `scripts/test_ci_paths.py`
(S10) parses this file with the 3.9 grammar.

The grammar (everything `read_filters` accepts; anything else is a `FilterError` naming the line):

- a line is one of four kinds: blank; a `#` comment (spaces may precede it); a key line
  `^[a-z][a-z0-9-]*:$`; an entry line `^  - '<pattern>'$` (two spaces, single quotes). Tabs, CR,
  double quotes, unquoted entries, flow lists, anchors, nesting and trailing comments are refused.
- `<pattern>` is a complete path `seg(/seg)*` or a directory prefix `seg(/seg)*/**`, where `seg` is
  `[A-Za-z0-9._-]+` and is neither `.` nor `..`. No `*`, `?`, `[]`, `{}`, `!`, `()`, `|`, `+`, `@`,
  `\\`, space, leading or trailing `/`, or empty segment can be written.
- a file has at least one key, every key has at least one entry, no key and no entry within a key
  repeats.

A file in that grammar is also YAML (a mapping from key to a list of single-quoted strings), which is
how dorny reads it.
"""

from __future__ import annotations

import re

__all__ = ["FilterError", "read_filters", "read_filters_file", "matches", "outputs", "irregular"]


class FilterError(Exception):
    """The filter text is outside the grammar (or the file cannot be read as that text)."""

    def __init__(self, lineno, why, text="", path=None):
        where = "" if path is None else "%s: " % path
        super().__init__("%sline %d: %s: %r" % (where, lineno, why, text) if lineno else "%s%s" % (where, why))
        self.text = text
        self.lineno = lineno
        self.why = why
        self.path = path


_SEG = r"[A-Za-z0-9._-]+"
_KEY_LINE = re.compile(r"[a-z][a-z0-9-]*:")
_ENTRY_LINE = re.compile(r"  - '([^']*)'")


def _pattern_problem(pattern):
    """Why `pattern` is outside the two forms, or None."""
    body = pattern[:-3] if pattern.endswith("/**") else pattern
    if not body:
        return "empty pattern"
    for seg in body.split("/"):
        if seg in ("", ".", ".."):
            return "segment %r is not allowed" % seg
        if not re.fullmatch(_SEG, seg):
            return "segment %r has characters outside [A-Za-z0-9._-]" % seg
    return None


def read_filters(text):
    """Parse `text` (the whole file, newlines not converted) into {key: [pattern, ...]}.

    The one place the grammar lives. Order of keys and entries is the file's."""
    if "\r" in text:
        n = text[: text.index("\r")].count("\n") + 1
        raise FilterError(n, "CR is not allowed (CRLF or a lone CR)", text.split("\n")[n - 1])
    filters = {}
    key = None
    key_line = 0
    lines = text.split("\n")
    for lineno, line in enumerate(lines, 1):
        if "\t" in line:
            raise FilterError(lineno, "tab is not allowed", line)
        if line.strip(" ") == "" or line.lstrip(" ").startswith("#"):
            continue
        if _KEY_LINE.fullmatch(line):
            name = line[:-1]
            if key is not None and not filters[key]:
                raise FilterError(key_line, "key %r has no entry" % key, lines[key_line - 1])
            if name in filters:
                raise FilterError(lineno, "duplicate key %r" % name, line)
            filters[name] = []
            key, key_line = name, lineno
            continue
        m = _ENTRY_LINE.fullmatch(line)
        if m is None:
            raise FilterError(lineno, "not a blank, comment, key or `  - '<pattern>'` line", line)
        if key is None:
            raise FilterError(lineno, "entry before any key", line)
        pattern = m.group(1)
        problem = _pattern_problem(pattern)
        if problem is not None:
            raise FilterError(lineno, "pattern outside the two forms (%s)" % problem, line)
        if pattern in filters[key]:
            raise FilterError(lineno, "duplicate entry %r in key %r" % (pattern, key), line)
        filters[key].append(pattern)
    if key is not None and not filters[key]:
        raise FilterError(key_line, "key %r has no entry" % key, lines[key_line - 1])
    if not filters:
        raise FilterError(1, "no key")
    return filters


def read_filters_file(path):
    """`read_filters` on the file's text, read as UTF-8 without converting newlines.

    `newline=""` matters: the default would turn CRLF into LF before the grammar saw it. A missing,
    unreadable or non-UTF-8 file is a `FilterError` naming `path`. No grammar is decided here."""
    try:
        with open(path, encoding="utf-8", newline="") as f:
            text = f.read()
    except (OSError, UnicodeDecodeError) as e:
        raise FilterError(0, "cannot read the file (%s: %s)" % (type(e).__name__, e), path=str(path))
    try:
        return read_filters(text)
    except FilterError as e:
        raise FilterError(e.lineno, e.why, e.text, path=str(path)) from None


def matches(pattern, path):
    """Whether `pattern` (one of the two forms) matches the file name `path`.

    `<dir>/**` matches `<dir>/` followed by anything, and `<dir>` itself; anything else is an exact,
    case-sensitive comparison. Valid only for names `irregular` does not name."""
    if pattern.endswith("/**"):
        d = pattern[:-3]
        return path == d or path.startswith(d + "/")
    return path == pattern


def outputs(filters, paths):
    """{key: whether some path matches some entry of the key} -- dorny's `some` x `some`."""
    paths = list(paths)
    return {k: any(matches(p, f) for p in pats for f in paths) for k, pats in filters.items()}


_LINE_TERMINATORS = ("\n", "\r", "\u2028", "\u2029")


def irregular(path):
    """Whether `path` is a name on which `matches` is not known to agree with dorny.

    A JS line terminator, or a segment that is `.`, `..` or empty. For the first two, `<dir>/**`
    is false in picomatch 2.3.1 measured on its own (plan [C6]; inside dorny only the line feed was
    measured, `DORNY_E4_RUN["info_newline"]`) and true here; an empty segment agrees but git cannot make one, so it is
    named as a fail-safe (plan 4.3)."""
    if any(t in path for t in _LINE_TERMINATORS):
        return True
    return any(seg in ("", ".", "..") for seg in path.split("/"))
