"""Audit element storage and general name projections, including Rust tests.

The compiler enforces payload privacy outside ECS. Inside ECS, inventory
tuple reads in every file mentioning the storage type, including inferred
bindings. This lexical check cannot resolve macros or follow arbitrary
data flow. Review each new projection and its consumers before updating
the ledger. Exact predicates remain available without registration.
"""
from collections import Counter
from difflib import unified_diff
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from rust_lex import mask, rust_spans

LEDGER = Path(__file__).with_suffix(".tsv")
OLD = re.compile(r"\b(?:has_tag|with_tag_name|get_tag_name|tag_matches_ascii_case|with_element_name)\b")
TOKEN = re.compile(
    r"\bfn\s+(?P<function>\w+)|"
    r"\b(?:TagType|classify_known_element|with_expanded_name|with_selector_index_name"
    r")\b"
    r"|\.\s*0\b"
)


def operations(path, text):
    code = mask(text, rust_spans(text))
    if OLD.search(code):
        raise ValueError(f"{path}: use an element name predicate")
    storage = re.search(r"\bTagType\b", code)
    function = "-"
    for match in TOKEN.finditer(code):
        if match["function"]:
            function = match["function"]
            continue
        op = match[0]
        if op.startswith("."):
            if not storage or (match.start() and code[match.start()-1].isdigit()):
                continue
            op = ".0"
        yield f"{path}\t{function}\t{op}"


def fixtures():
    path = "crates/example/src/tests.rs"
    for code in ('fn f(){ x.has_tag("a"); }', 'fn with_tag_name() {}'):
        try:
            list(operations(path, code))
        except ValueError:
            continue
        raise ValueError("obsolete entry point accepted")
    for code, expected in (
        ('fn f(){ get::<&TagType>().unwrap().0 == "a" }', ["TagType", ".0"]),
        ('fn f(){ use crate::TagType; tag.map(|t| t.0 == "a") }', ["TagType", ".0"]),
        ('fn f(){ dom /*...*/ .with_expanded_name(e, read) }', ["with_expanded_name"]),
        ('fn f(){ /* TagType */ let s = "has_tag"; }', []),
    ):
        if list(operations(path, code)) != [f"{path}\tf\t{x}" for x in expected]:
            raise ValueError(f"reader fixture failed: {code}")


def inventory():
    paths = subprocess.check_output(
        ["git", "ls-files", "-z", "--", "crates/**/*.rs"], cwd=ROOT
    ).decode().split("\0")
    counts = Counter()
    for path in paths:
        if path and (ROOT / path).is_file():
            text = (ROOT / path).read_text(encoding="utf-8")
            if any(key in text for key in ("TagType", "classify_known_element",
                                             "with_expanded_name", "with_selector_index_name")) or OLD.search(text):
                counts.update(operations(path, text))
    return [f"{row}\t{count}\n" for row, count in sorted(counts.items())]


if __name__ == "__main__":
    fixtures()
    delta = list(unified_diff(LEDGER.read_text().splitlines(True), inventory(),
                              fromfile="reviewed", tofile="current"))
    if delta:
        sys.stderr.writelines(delta)
        sys.exit(1)
