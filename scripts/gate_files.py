"""The files of the three exit gates (security `G1`, WPT `G2`, 100 sites `G3`) and their form rules.
Plan of record: docs/plans/2026-12-gc1-gate-table-and-known-failures.md (§4.1, §4.2).

Each file holds only the lists named here; a list without an entry is left out.
  gates/table.toml
    [[job]]  `name`, `legs`: the runner's name of a system (`Linux`, `macOS`, `Windows`) to its image.
    [[row]]  one declared property: `gate`, `id` (G1: the invariant's number; G2: the crate; G3: the
             problem), optional `facet`, `state`, `slot`, `checks` (a list of `{ job, test }`; the test
             must pass on every leg of the job). A test is nextest's binary ID, one space, its name.
  gates/known-failures.toml
    [[failure]]  `gate`, `id`, optional `facet`, `slot`, `reason`.
  gates/declarations.toml
    [[declaration]]  the subject of a weakening (`gate`, `id` and optional `facet`, or `job` alone),
             `change` (the text `scripts/gate_changes.py` prints), `reason`, `basis`.

The rules. Each problem starts with its rule's ID.
  F1  a file is missing, is not UTF-8 or TOML, has a key other than its lists, or an entry has an
      unknown key or a value of the wrong type.
  F2  `gate` is not one of the three; `id` or `reason` is empty, has a line break or outer spaces;
      `facet` (lower-case words joined by `-`) or `slot` (`#11-...`) has another form.
  F3  `state` is not `live`, `pending` or `unguarded`.
  F4  a `live` row has no check; an `unguarded` row is not G2's, has a check, or has no slot. A
      `pending` row may have checks, a slot, both or neither.
  F5  a check's `job` has no `[[job]]`; its `test` is not two parts joined by one space.
  F6  two rows have the same `gate`, `id` and `facet`; a row names the same job and test twice.
  F7  a failure's `gate` is not in `KNOWN_FAILURE_GATES`; it has no `slot` or `reason`; two failures
      have the same key; a row has the same `gate` and `id`.
  F8  a declaration names both a job and a row, or neither; it lacks `change`, `reason` or `basis`;
      `basis` is not a slot or `PM` and a decision number.
  F9  a `[[job]]` has no name or the name of another one; it has no leg; a leg is not one of the
      three, or its image does not start with that system's `ubuntu-`, `macos-` or `windows-`.
"""

import re
import tomllib

TABLE = "gates/table.toml"
FAILURES = "gates/known-failures.toml"
DECLARATIONS = "gates/declarations.toml"
# The gates whose known-failure lines something watches for staleness. A line of another gate would
# exempt what nothing watches. G1 stays out for good.
KNOWN_FAILURE_GATES = ()

GATES = ("G1", "G2", "G3")
STATES = ("live", "pending", "unguarded")
# States of the umbrella that no row carries, with their home.
ELSEWHERE = {"known-failure": "its home is " + FAILURES, "not-offered": "its home is the definition document of G1-1"}
IMAGES = {"Linux": "ubuntu-", "macOS": "macos-", "Windows": "windows-"}
FACET = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")
SLOT = re.compile(r"#11-[A-Za-z0-9-]+")
BASIS = re.compile(SLOT.pattern + r"|PM [0-9]+")
TEST = re.compile(r"\S+ \S+")


class FormError(Exception):
    """A file that breaks F1."""


def _text(value):
    return isinstance(value, str)


def _entry(value, keys):
    return isinstance(value, dict) and all(k in keys and keys[k](v) for k, v in value.items())


def _legs(value):
    return isinstance(value, dict) and all(map(_text, value.values()))


def _checks(value):
    return isinstance(value, list) and all(_entry(c, {"job": _text, "test": _text}) for c in value)


def _keys(names, **others):
    return {**dict.fromkeys(names.split(), _text), **others}


def _read(path, data, lists):
    """The lists of the file `path` with the bytes `data` (None: there is no file)."""
    if data is None:
        raise FormError(f"F1: {path} is missing")
    try:
        document = tomllib.loads(data.decode("utf-8"))
    except (UnicodeDecodeError, tomllib.TOMLDecodeError) as e:
        raise FormError(f"F1: {path} is not UTF-8 TOML: {e}")
    if set(document) - set(lists):
        raise FormError(f"F1: {path} has a key other than {', '.join(lists)}: {sorted(set(document) - set(lists))}")
    for name, keys in lists.items():
        entries = document.get(name, [])
        if not isinstance(entries, list) or not all(_entry(e, keys) for e in entries):
            raise FormError(f"F1: {path}: [[{name}]] has an unknown key or a value of the wrong type")
    return {name: document.get(name, []) for name in lists}


def read_table(data):
    return _read(TABLE, data, {
        "job": _keys("name", legs=_legs),
        "row": _keys("gate id facet state slot", checks=_checks),
    })


def read_failures(data):
    return _read(FAILURES, data, {"failure": _keys("gate id facet slot reason")})


def read_declarations(data):
    return _read(DECLARATIONS, data, {"declaration": _keys("gate id facet job change reason basis")})


def key(entry):
    """What tells the rows (and the failures) apart."""
    return entry.get("gate"), entry.get("id"), entry.get("facet")


def label(entry):
    return " ".join(str(part) for part in key(entry) if part is not None)


def _line(value):
    return bool(value) and value == value.strip() and len(value.splitlines()) == 1


def _value_problems(where, entry, subject):
    """F2; `subject`: the entry names a row or a failure, so it has a `gate` and an `id`."""
    bad = []
    if subject:
        if entry.get("gate") not in GATES:
            bad.append("gate")
        if not _line(entry.get("id")):
            bad.append("id")
    if "reason" in entry and not _line(entry["reason"]):
        bad.append("reason")
    bad += [name for name, form in (("facet", FACET), ("slot", SLOT)) if name in entry and not form.fullmatch(entry[name])]
    return [f"F2: {where}: `{name}` is missing or has another form" for name in bad]


def _job_problems(jobs):
    out, names = [], set()
    for job in jobs:
        name, legs = job.get("name"), job.get("legs", {})
        if not name or name in names:
            out.append(f"F9: [[job]] {name!r}: no name, or the name of another one")
        names.add(name)
        if not legs:
            out.append(f"F9: [[job]] {name!r} has no leg")
        out += [f"F9: [[job]] {name!r}: leg {leg!r} with image {image!r}" for leg, image in legs.items()
                if leg not in IMAGES or not image.startswith(IMAGES[leg])]
    return out


def _row_problems(rows, job_names):
    out, seen = [], set()
    for row in rows:
        where = f"row {label(row)}"
        out += _value_problems(where, row, True)
        state, checks = row.get("state"), row.get("checks", [])
        if state not in STATES:
            out.append(f"F3: {where}: state {state!r} is not one of {', '.join(STATES)}"
                       + (f"; {ELSEWHERE[state]}" if state in ELSEWHERE else ""))
        if state == "live" and not checks:
            out.append(f"F4: {where}: a live row has no check")
        if state == "unguarded" and (row.get("gate") != "G2" or checks or not row.get("slot")):
            out.append(f"F4: {where}: an unguarded row is G2's, has no check and has a slot")
        for check in checks:
            if check.get("job") not in job_names:
                out.append(f"F5: {where}: no [[job]] named {check.get('job')!r}")
            if not TEST.fullmatch(check.get("test", "")):
                out.append(f"F5: {where}: test {check.get('test')!r} is not a binary ID, one space and a name")
        if key(row) in seen:
            out.append(f"F6: {where}: a second row with this gate, id and facet")
        seen.add(key(row))
        pairs = [(c.get("job"), c.get("test")) for c in checks]
        if len(pairs) != len(set(pairs)):
            out.append(f"F6: {where}: names the same job and test twice")
    return out


def _failure_problems(failures, rows, known_failure_gates):
    out, seen = [], set()
    with_row = {key(row)[:2] for row in rows}
    for failure in failures:
        where = f"failure {label(failure)}"
        out += _value_problems(where, failure, True)
        if failure.get("gate") not in known_failure_gates:
            out.append(f"F7: {where}: the gate takes no known failure yet")
        if not failure.get("slot") or not failure.get("reason"):
            out.append(f"F7: {where}: no slot or no reason")
        if key(failure) in seen:
            out.append(f"F7: {where}: a second failure with this key")
        seen.add(key(failure))
        if key(failure)[:2] in with_row:
            out.append(f"F7: {where}: a row has the same gate and id")
    return out


def _declaration_problems(declarations):
    out = []
    for declaration in declarations:
        where = f"declaration {declaration.get('job') or label(declaration)}"
        row = any(name in declaration for name in ("gate", "id", "facet"))
        out += _value_problems(where, declaration, row)
        if row == ("job" in declaration):
            out.append(f"F8: {where}: names both a job and a row, or neither")
        if not declaration.get("change") or not declaration.get("reason"):
            out.append(f"F8: {where}: no change or no reason")
        if not BASIS.fullmatch(declaration.get("basis", "")):
            out.append(f"F8: {where}: basis is not a slot or `PM <number>`")
    return out


def problems(table, failures, declarations, known_failure_gates):
    """Every break of F1 to F9 in the bytes of the three files (None: a missing file)."""
    out = []

    def lists(reader, data, *names):
        try:
            document = reader(data)
        except FormError as e:
            out.append(str(e))
            return [[] for _ in names]
        return [document[name] for name in names]

    jobs, rows = lists(read_table, table, "job", "row")
    out += _job_problems(jobs)
    out += _row_problems(rows, {job.get("name") for job in jobs})
    out += _failure_problems(*lists(read_failures, failures, "failure"), rows, known_failure_gates)
    out += _declaration_problems(*lists(read_declarations, declarations, "declaration"))
    return out


def read_bytes(path):
    """The bytes of the file, or None when there is none."""
    try:
        with open(path, "rb") as f:
            return f.read()
    except FileNotFoundError:
        return None
