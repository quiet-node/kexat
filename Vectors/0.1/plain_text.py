"""The plain text form of a vector file, for tests that have no JSON reader.

README.md describes the form for its readers.
"""

import re
from typing import Any

# The fields that hold text. Their UTF-8 bytes are written, so that no text can hold a tab or a line end.
TEXT_FIELDS = frozenset({
    "address", "code", "core_floor", "first", "label", "name", "peer_floor", "place", "printed", "record", "second",
    "text", "typed", "username",
})
ABSENT, UNSTATED, NO_ELEMENT = "-", "?", "[]"
# Inputs of another type than the field, which would look like a right value in a row.
JSON_ONLY = frozenset({
    "rule 5: a floating-point number", "rule 5: a number as a text", "rule 5: a boolean for a number",
})
_HEX = re.compile(r"(?:[0-9a-f]{2})*")
_NOT_COLUMNS = frozenset({"name", "inputs", "bytes", "refused_by", "layout", "named_in", "note"})


def _fields(entry: dict[str, Any]) -> dict[str, Any]:
    """Return the input fields and then the outputs of an entry."""
    return entry.get("inputs", {}) | {key: value for key, value in entry.items() if key not in _NOT_COLUMNS}


def _cell(name: str, value: Any) -> str:
    """Return one value: a number in decimal, a boolean as 0 or 1, and everything else in hexadecimal."""
    if value is None:
        return ABSENT
    if isinstance(value, int):
        return str(int(value))
    if isinstance(value, list):
        if value in ([""], [None]):
            raise ValueError(f"{name}: a list with one empty value, which a row cannot tell from another value")
        return ",".join(_cell(name, element) for element in value) if value else NO_ELEMENT
    if name in TEXT_FIELDS:
        return value.encode().hex()
    if not _HEX.fullmatch(value):
        raise ValueError(f"{name} holds a text and is not in TEXT_FIELDS")
    return value


def _flat(fields: dict[str, Any]) -> dict[str, str]:
    """Return the cells of an entry. The parts of a compound field have columns of their own, `field.part`."""
    cells = {}
    for name, value in fields.items():
        if isinstance(value, dict):
            cells |= {f"{name}.{part}": _cell(part, inner) for part, inner in value.items()}
        elif isinstance(value, list) and value and isinstance(value[0], dict):
            cells |= {f"{name}.{part}": _cell(part, [element[part] for element in value]) for part in value[0]}
        else:
            cells[name] = _cell(name, value)
    return cells


def _is_plain(entry: dict[str, Any]) -> bool:
    """Return whether a row can hold an entry: every value is given in full and can be written as a cell."""
    values = [entry.get("bytes"), *_fields(entry).values()]
    shortened = any(isinstance(value, dict) and "sha256" in value for value in values)
    return not shortened and entry["name"] not in JSON_ONLY and "code_point" not in entry.get("inputs", {})


def plain_text(name: str, entries: list[dict[str, Any]]) -> str:
    """Return the text form of the entries of `name`.json."""
    plain = [entry for entry in entries if _is_plain(entry)]
    rows = [_flat(_fields(entry)) for entry in plain]
    with_layout = any("layout" in entry for entry in plain)
    # The input fields of all rows come first, then the outputs.
    inputs = [_flat(entry.get("inputs", {})) for entry in plain]
    names = dict.fromkeys(column for row in [*inputs, *rows] for column in row)
    # An absent or empty compound field has no parts of its own, so its columns come from the rows that have parts.
    columns = [
        column for field in dict.fromkeys(name.split(".")[0] for name in names)
        for column in [name for name in names if name.startswith(f"{field}.")] or [field]
    ]
    table = [["result", "bytes", *(["layout", "values"] if with_layout else columns), "case"]]
    for entry, row in zip(plain, rows):
        if with_layout:
            middle = [entry.get("layout", UNSTATED), ";".join(row.values()) if "inputs" in entry else UNSTATED]
        else:
            middle = [row.get(column, row.get(column.split(".")[0], UNSTATED)) for column in columns]
        data = _cell("bytes", entry.get("bytes"))
        table.append([entry.get("refused_by", "ok"), data, *middle, entry["name"]])
    only = [entry["name"] for entry in entries if not _is_plain(entry)]
    if not all(cell.isascii() and cell.isprintable() for line in [*table, only] for cell in line):
        raise ValueError(f"{name}: a cell or a case name with a character that is not printable ASCII")
    head, *lines = ["\t".join(line) for line in table]
    return "\n".join([f"# {head}", *(f"# Only in {name}.json: {case}" for case in only), *lines]) + "\n"


def prove_guards() -> None:
    """Show that every entry that a row cannot hold without doubt is refused."""
    for entry in (
        {"name": "a list with one empty text", "inputs": {"text": [""]}},
        {"name": "a list with one absent value", "inputs": {"text": [None]}},
        {"name": "a text in a field for bytes", "inputs": {"seed": "not hexadecimal"}},
        {"name": "a tab in\tthe name"},
        {"name": "a line end in\nthe name"},
        {"name": "a letter outside ASCII in the name: \u00e9"},
        {"name": "a line end in the name\nof a case that only the JSON file holds", "bytes": {"sha256": ""}},
        {"name": "a tab in the layout", "layout": "u64\tu64"},
        {"name": "a letter outside ASCII in the layout", "layout": "\u00e9"},
        {"name": "a line end in the check", "refused_by": "a\ncheck"},
        {"name": "a tab in the name of a field", "inputs": {"a\tfield": 1}},
    ):
        try:
            plain_text("guards", [entry])
        except ValueError:
            continue
        raise AssertionError(f"the text form takes {entry}")
