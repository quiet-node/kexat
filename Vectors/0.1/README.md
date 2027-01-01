# Test vectors of the 0.1 layouts

A second implementation of the byte layouts of release 0.1, written from the ADR texts alone (ADR 0042, amendment of 2026-12-30). It has no part in the product. Product code that writes or reads one of these layouts has to match the vectors.

Every value is made up for the tests or copied from a published RFC, except the payload of the canary item. That one is fixed and public, and every vault has it (ADR 0051). None is or was a real key or secret.

## Use

Python 3 and its standard library are enough.

```bash
python3 -B layouts.py check   # make every vector again, run every refusal, compare each byte with the files
python3 -B layouts.py write   # write the files again after a layout has changed
```

## Files

`codec.py` holds the encoding rules of ADR 0016, HKDF and the form of a vector file. `layouts.py` runs the modules, and `plain_text.py` writes the text form below. Each other module holds the layouts that its first line names. A JSON file holds one layout, a few related ones or a rule over them:

- `sources`: the ADR sections that the layout was written from.
- `vectors`: the `inputs`, the exact bytes in hexadecimal and, where there is one, the output. A case of a rule that takes no single byte string has no bytes. Three inputs stand beside `inputs`: `key`, the key of the HMAC over `bytes`; `row_type`, the item type of the row that holds a payload; and `address`, the `otpauth` address that a stored seed record comes from, with its UTF-8 form in `address_bytes`. The lists in `inputs` stand in the order in which the rows were read, which need not be the order of the bytes. In a refusal, `inputs` can hold one part alone, such as `place_65`, the 65th place of an item. In `import-set-hash.json` some sets are described. `row` with `changed` is a set of that one row with the named field replaced: by `repeated_byte` as often as `count` says, or by `repeated_text` as often as `count` says, followed by the text in `then`. Where `rows` is a sentence, it is the rule of the rows, and `count` is the number of rows. `rows_of_each_chunk`, `username_in_the_file` and `host_in_the_file` say how the set came about, and the output `fingerprint_values` holds the values that the import fingerprint of the row takes. None of these four is part of the bytes. In `update-manifest-body.json`, `core` is what the core knows before it reads the response: the compiled-in key, the running build with its build time, the clock, and the stored mark. A `clock` of null cannot be read, and a `stored_mark` of null is a first install, not a mark that was lost. `response` is a whole response, signature included, and `response_size` the size of the response that carries the body in `bytes`. `decoded` holds the fields read from the body. `update_available` says whether the mark in effect has a higher build number than the running build. `mark` is the mark in effect in a case without a response, and `issue_time_of_the_45_day_warning` the time from which that warning counts. `mark_after` is the mark in effect after a response. In a refusal nothing is written: where no mark is stored, or one of another key, `mark_after` is the fresh mark that the checks used.
- `refusals`: bytes or inputs that must be refused, and in `refused_by` the check that refuses them. `checks` explains the names. The names belong to this program: product code has to refuse the same input, not to use the same name. The names in `update-manifest-body.json` are the exception: they are the errors of ADR 0041, and product code uses them. Two names here can be one error of a record: ADR 0051 counts a length over its cap and one under its minimum as one error, and so an item type that is not allowed and one that differs from the row. Where a record gives the order of its checks, the first one that fails is the one shown, and product code keeps that order.
- `not_made`: a vector that a record asks for and that this program cannot make, with the reason.

Beside each JSON file stands `<name>.txt`, which holds the same cases as plain text for tests that have no JSON reader. The program makes both from one list of cases. `policy-digest`, `log-entry`, `log-chain`, `import-set-hash`, `update-manifest-body` and the files of the backup have no text form yet. The form:

- The first line names the columns, separated by tabs. Every other line that begins with `#` is a comment. Such a line names each case that only the JSON file holds, because a value of it is given by a rule and not in full, is a surrogate, or has another type than its field. A test makes the bytes of a long case from the rule in the JSON file and compares their size and SHA-256.
- `result` is `ok` or the check that refuses the row. `bytes` holds the bytes of the case, as in the JSON file: in `recovery-key` and `totp-otpauth` the stored form in an `ok` row and the typed text in a refused one, and in `label-registry` the encoded label in an `ok` row, more than one byte string where the case has a list of labels, and the label alone, without its end byte, where one label is refused for its length or its form. `case` is the name in the JSON file. Between them stands one column for each input field and each output, and a part of a compound field has a column of its own, `field.part`. Which of them are inputs stands in the JSON file.
- Numbers are decimal, booleans 0 or 1, and byte strings and texts hexadecimal. `-` is an absent value, an empty column a value of length 0, `[]` an empty list, and `?` a value that the row does not state. A refused row can hold a number that its field cannot hold, such as -1, or 2 for a boolean. The elements of a list are separated by commas.
- `encoding-rules.txt` has more than one layout. Its column `layout` describes the fields, and `values` holds them, separated by semicolons. A range such as 0 to 8 counts the bytes of a text, the bytes of a byte string or the elements of a list, without the length or count of 4 bytes before them; in `padded text 0 to 8 in 12` the 12 bytes hold that length, the text and the fill. Bytes that a row gives begin with the label `example/v1` in its encoded form, which the row `the label of this file` holds, except in the two `wrong_label` rows.

A case of `log-entry.json` that differs little from another vector names it in `as_in_vector` and lists what is `changed`.

The chain of `log-chain.json` does not show that entries are missing at its end: a log that is cut off after any entry passes.

In the JSON files, raw bytes are lower-case hexadecimal text. Texts are JSON text and stand for their UTF-8 bytes. Bytes that are too long to list are given by a rule that makes them, their size and their SHA-256. A refusal of the encoder alone has no bytes.

Fields that only the files of the backup have:

- `backup-names.json`: `file_name` is the whole name, and `tag` the 16 bytes at its end, which are the first half of `hmac`. A case whose name begins with `verified:` gives a name to the verifier, and `fields` holds what it reads from it. `live_epoch`, `current_k_name` and `retired_k_names` are what the verifier holds; one case lists them once for all cases that name no others.
- `backup-macs.json`, one file: `json` is the text of the JSON member, `hmac_member` the content of the `.hmac` member, and `database` the content of the database member, a made-up text and no database. `values` holds the fields that the reader returns. `size` is the length of `json` in bytes. `member` is the content of the JSON member in hexadecimal, as it enters the MAC; `byte` with `times` is a member of that one byte, repeated.
- `backup-macs.json`, the cases `delta chain:`: `reached` is the state of a restore before the delta, and `reached_after` the one after it. `hash_of_the_entry_reached` is the hash of the entry of the delta whose number is the `log_count` of `reached`, or null when the delta has no such entry.
- `backup-archive.json`: `members` holds the content of the members by name, and `member_sizes` only their sizes. `pad_size` is the size of the member `pad`, and `kind` the kind of the archive, named by its first member. `parts` gives the bytes of an archive: for each part its `bytes` and then as many zero bytes as `zeros` says. A refused archive has its own `parts`, or it is the one that `as_in_vector` names, with the `bytes` in each entry of `changed` put at that `offset`.

There is no cipher and no signature here. For the value seal and the wrap of K_val the vectors give the inputs of the seal and the order of the stored parts. The sealed bytes are in `../known-answers/seals.json`: libsodium makes them from these inputs. The known-answer test of ADR 0042, which compares them with the crate, is in `crates/kexat-crypto/tests/known_answers/`. For the update manifest the vectors end at the signed body: a case with a `core` whose response passes step 1 counts the signature of step 2 as valid. Its `compiled_in_key` is made up and is no point of the curve, so a test that also runs step 2 has to put a key of its own in its place. It does the same in `stored_mark` and `mark_after`: where they hold the same key, the new one, and where a stored key differs in one bit of one byte, the new key with that bit changed.

A layout of 0.1 that has no file here is not built yet.
