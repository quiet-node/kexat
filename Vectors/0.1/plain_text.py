"""The plain text form of a vector file, for tests that have no JSON reader.

The first line names the columns, separated by tabs, and every other line that begins with `#` is a comment. `result` is
`ok` or the check that refuses the row, `bytes` the byte string, `case` the name in the JSON file. Between them stands
one column for each input field and output. A layout that a rule vector uses is a column too, and its fields then stand
in one column `values`, separated by semicolons.
"""

import re
from typing import Any

# The fields that hold text. Their UTF-8 bytes are written, so that no text can hold a tab or a line end.
TEXT_FIELDS = frozenset({
    "address", "code", "core_floor", "first", "label", "peer_floor", "place", "printed", "second", "text", "typed",
})
ABSENT, UNSTATED, NO_ELEMENT = "-", "?", "[]"
# A number or a boolean of another type than the field, which a typed test cannot write.
JSON_ONLY = frozenset({
    "rule 5: a floating-point number", "rule 5: a number as a text", "rule 5: a boolean for a number",
})
LISTED_MAX = 1024
_HEX = re.compile(r"(?:[0-9a-f]{2})*")
_NOT_COLUMNS = frozenset({"name", "inputs", "bytes", "refused_by", "layout", "named_in"})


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
        return ",".join(_cell(name, element) for element in value) or NO_ELEMENT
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
    """Return whether the text form can hold an entry: short bytes, and inputs that a field of the layout can hold."""
    data, inputs = entry.get("bytes", ""), entry.get("inputs", {})
    if not isinstance(data, str) or not isinstance(inputs, dict) or "note" in entry or entry["name"] in JSON_ONLY:
        return False
    shortened = any(isinstance(value, dict) and "sha256" in value for value in _fields(entry).values())
    return len(data) <= 2 * LISTED_MAX and not shortened and "code_point" not in inputs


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
    lines = ["# " + "\t".join(["result", "bytes", *(["layout", "values"] if with_layout else columns), "case"])]
    lines += [f"# Only in {name}.json: {entry['name']}" for entry in entries if not _is_plain(entry)]
    for entry, row in zip(plain, rows):
        if with_layout:
            middle = [entry["layout"], ";".join(row.values()) if "inputs" in entry else UNSTATED]
        else:
            middle = [row.get(column, row.get(column.split(".")[0], UNSTATED)) for column in columns]
        lines.append("\t".join([entry.get("refused_by", "ok"), entry.get("bytes", ABSENT), *middle, entry["name"]]))
    text = "\n".join(lines) + "\n"
    if not text.isascii():
        raise ValueError(f"{name}: a case name outside ASCII")
    return text
