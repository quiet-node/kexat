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

`codec.py` holds the encoding rules of ADR 0016, HKDF and the form of a vector file. Each other module holds the layouts that its first line names. There is one JSON file for each layout:

- `sources`: the ADR sections that the layout was written from.
- `vectors`: the inputs, the exact bytes in hexadecimal and, where there is one, the output.
- `refusals`: bytes or inputs that must be refused, and in `refused_by` the check that refuses them. `checks` explains the names. The names belong to this program: product code has to refuse the same input, not to use the same name. Where a record gives the order of its checks, the first one that fails is the one shown, and product code keeps that order.
- `not_made`: a vector that a record asks for and that this program cannot make, with the reason.

Raw bytes are lower-case hexadecimal text. Texts are JSON text and stand for their UTF-8 bytes. Bytes that are too long to list are given by a rule that makes them, their size and their SHA-256. A refusal of the encoder alone has no bytes.

There is no cipher and no signature here.

A layout of 0.1 that has no file here is not built yet.
