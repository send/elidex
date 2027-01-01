"""Inventory external DOM writes that can bypass ID and named-slot maintenance.

This is a lexical trip wire, not type analysis. Review inferred bundle variables,
aliases and changes inside exempt functions when auditing new writers.
"""
from collections import Counter
from pathlib import Path
import re
import subprocess
import sys

from rust_lex import mask, rust_spans

COMPONENT = r"(?:EcsShadowRoot|Attributes|TreeRelation|ShadowHost|ShadowRoot)\b"
QUALIFIED = rf"(?:(?:\w+)?::)*{COMPONENT}"
WRITE = re.compile(
    rf"&\s*(?:'\w+\s+)?mut\s+{QUALIFIED}"
    rf"|\.\s*remove(?:_one)?\s*::\s*<[^;>{{}}]*?\b{COMPONENT}"
    r"|\.\s*(?P<call>insert(?:_one)?|spawn)\s*\("
    rf"|\.\s*despawn\s*\("
    rf"|\b{COMPONENT}\s+as\s+\w+|\btype\s+\w+\s*=\s*{QUALIFIED}"
)
FUNCTION = re.compile(r"\bfn\s+(\w+)")


DELIMITER = re.compile(r"[(){}\[\],]")
BUNDLE_ITEM = re.compile(rf"(?!ContentTarget::)(?:{QUALIFIED}|\w*(?:attrs|attributes)\b)")


def arguments(code, start):
    """Split one masked call or tuple, ignoring commas in nested groups."""
    depth = 0
    for token in DELIMITER.finditer(code, start):
        ch = token[0]
        if ch in "([{":
            depth += 1
        elif ch in ")]}" and depth:
            depth -= 1
        elif not depth:
            item = code[start:token.start()].strip()
            if item:
                yield item
            if ch != ",":
                return
            start = token.end()


def bundle_writes(code, match):
    call = match["call"]
    args = arguments(code, match.end())
    if call != "spawn":
        next(args, None)  # destination entity
    value = next(args, "")
    items = arguments(value, 1) if value.startswith("(") else [value]
    for item in items:
        component = BUNDLE_ITEM.match(item)
        if component:
            yield f".{call} {component[0]}"


def inventory(path, source):
    if not re.search(r"Attributes|TreeRelation|ShadowHost|ShadowRoot|attrs|attributes|despawn", source):
        return Counter()
    code = mask(source, rust_spans(source))
    result = Counter()
    functions = iter(FUNCTION.finditer(code))
    upcoming = next(functions, None)
    name = "<module>"
    for match in WRITE.finditer(code):
        while upcoming and upcoming.start() < match.start():
            name = upcoming[1]
            upcoming = next(functions, None)
        operations = bundle_writes(code, match) if match["call"] else ["".join(match[0].split())]
        for operation in operations:
            result[f"{path} {name} {operation}"] += 1
    return result


def main():
    positive = """fn probe() {
        w.get::<&mut elidex_ecs::Attributes>(n);
        w.remove_one::<TreeRelation>(n);
        w.insert_one(n, bogus_attrs);
        w.insert(n, (ShadowHost(s),));
        w.insert(entity(x, y), (style, attrs));
        w.insert_one(e, attributes);
        w.spawn((NodeKind::Element, TagType(make(x, y)), Attributes::default()));
        w.despawn(n);
        w.get::<& /* block */ mut ShadowRoot>(n);
        use elidex_ecs::Attributes as Raw;
    }"""
    negative = """// &mut Attributes
        w.get::<&Attributes>(n);
        let s = r#"w.despawn(n)"#;
        w.insert(e, (style, other(x, attrs)));
        w.insert_one(e, Wrapper::new(attributes));
        /* w.remove_one::<TreeRelation>(n); */
    """
    if sum(inventory("probe", positive).values()) != 10 or inventory("probe", negative):
        sys.exit("DOM write inventory controls failed")
    files = subprocess.check_output(["git", "ls-files", "-z", "--", "crates"]).decode()
    actual = Counter()
    for path in files.split("\0"):
        if path.endswith(".rs") and not path.startswith("crates/core/elidex-ecs/"):
            actual.update(inventory(path, Path(path).read_text(encoding="utf-8")))
    expected = Counter(Path(__file__).with_suffix(".txt").read_text().splitlines())
    for label, changes in [("new", actual - expected), ("stale", expected - actual)]:
        for entry in sorted(changes.elements()):
            print(label, entry)
    if actual != expected:
        sys.exit("Review bypasses of ECS tree and attribute operations")


if __name__ == "__main__":
    main()
