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
    rf"|\.\s*(?:insert(?:_one)?|spawn)\s*\(\s*(?:[^,;()]+,\s*)?\(?\s*"
    rf"(?!ContentTarget::)(?:{QUALIFIED}|\w*attrs\b)"
    rf"|\.\s*despawn\s*\("
    rf"|\b{COMPONENT}\s+as\s+\w+|\btype\s+\w+\s*=\s*{QUALIFIED}"
)
FUNCTION = re.compile(r"\bfn\s+(\w+)")


def inventory(path, source):
    if not re.search(r"Attributes|TreeRelation|ShadowHost|ShadowRoot|attrs|despawn", source):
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
        operation = "".join(match[0].split())
        result[f"{path} {name} {operation}"] += 1
    return result


def main():
    positive = """fn probe() {
        w.get::<&mut elidex_ecs::Attributes>(n);
        w.remove_one::<TreeRelation>(n);
        w.insert_one(n, bogus_attrs);
        w.insert(n, (ShadowHost(s),));
        w.despawn(n);
        w.get::<& /* block */ mut ShadowRoot>(n);
        use elidex_ecs::Attributes as Raw;
    }"""
    negative = """// &mut Attributes
        w.get::<&Attributes>(n);
        let s = r#"w.despawn(n)"#;
        /* w.remove_one::<TreeRelation>(n); */
    """
    if sum(inventory("probe", positive).values()) != 7 or inventory("probe", negative):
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
