# Test vectors of the 0.1 layouts

A second implementation of the byte layouts of release 0.1, written from the ADR texts alone (ADR 0042, amendment of 2026-12-30). It has no part in the product. Product code that writes or reads one of these layouts has to match the vectors.

Every value is made up for the tests or copied from a published RFC. None is or was a real key or secret.

## Use

Python 3 and its standard library are enough.

```bash
python3 -B layouts.py check   # make every vector again, run every refusal, compare each byte with the files
python3 -B layouts.py write   # write the files again after a layout has changed
```

## Files

`codec.py` holds the encoding rules of ADR 0016, HKDF and the form of a vector file. `layouts.py` runs the modules, and `plain_text.py` writes the text form below. Each other module holds the layouts that its first line names. A JSON file holds one layout, a few related ones or a rule over them:

- `sources`: the ADR sections that the layout was written from.
- `vectors`: the inputs, the exact bytes in hexadecimal and, where there is one, the output. A case of a rule that takes no single byte string has no bytes.
- `refusals`: bytes or inputs that must be refused, and in `refused_by` the check that refuses them. `checks` explains the names. The names belong to this program: product code has to refuse the same input, not to use the same name. Where a record gives the order of its checks, the first one that fails is the one shown, and product code keeps that order.
- `not_made`: a vector that a record asks for and that this program cannot make, with the reason.

Beside each JSON file stands `<name>.txt`, which holds the same cases as plain text for tests that have no JSON reader. The program makes both from one list of cases. `log-entry` and the files of the backup and the restore have no text form yet. The form:

- The first line names the columns, separated by tabs. Every other line that begins with `#` is a comment. Such a line names each case that only the JSON file holds, because a value of it is given by a rule and not in full, is a surrogate, or has another type than its field.
- `result` is `ok` or the check that refuses the row. `bytes` holds the bytes of the case, as in the JSON file: in `recovery-key` and `totp-otpauth` the stored form in an `ok` row and the typed text in a refused one, and in `label-registry` more than one byte string where the case has a list of labels. `case` is the name in the JSON file. Between them stands one column for each input field and each output, and a part of a compound field has a column of its own, `field.part`. Which of them are inputs stands in the JSON file, under `inputs`.
- Numbers are decimal, booleans 0 or 1, and byte strings and texts hexadecimal. `-` is an absent value, an empty column a value of length 0, `[]` an empty list, and `?` a value that the row does not state. A refused row can hold a number that its field cannot hold, such as -1, or 2 for a boolean. The elements of a list are separated by commas.
- `encoding-rules.txt` has more than one layout. Its column `layout` describes the fields, and `values` holds them, separated by semicolons. Bytes that a row gives begin with the label `example/v1` in its encoded form, which the row `the label of this file` holds, except in the two `wrong_label` rows.

A case of a JSON file that differs little from another vector names it in `as_in_vector` and lists what is `changed`.

In the JSON files, raw bytes are lower-case hexadecimal text. Texts are JSON text and stand for their UTF-8 bytes. Bytes that are too long to list are given by a rule that makes them, their size and their SHA-256. A refusal of the encoder alone has no bytes.

There is no cipher and no signature here.

A layout of 0.1 that has no file here is not built yet.
