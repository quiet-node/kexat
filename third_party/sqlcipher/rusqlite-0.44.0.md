# The `unsafe` code of `rusqlite` 0.44.0

This record is a reading of source code by an AI agent on 2026-12-27, made for ticket [#429](https://github.com/quiet-node/kexat/issues/429). It belongs to [the audit record of the SQLCipher packages](AUDIT.md). It is not an independent audit, and it admits no crate. Nothing was built, run or tested, so every statement about behaviour is a conclusion from the text.

| Item | Value |
|---|---|
| Package | `rusqlite` 0.44.0, published crate file, SHA-256 `18c59678a9392184cbb205d0b162dd5a96950101ed44679c7afbe676dd6e2cb9`; the hash was computed again, and the 76 unpacked files match the archive byte for byte |
| Declared features | `default-features = false`, `bundled-sqlcipher` (ADR 0013, amendments of 2026-12-27 on the features of `rusqlite` and of 2026-12-31). `serialize` stays off until the backup export is built; the review below also covers it, and its counts and its list of compiled files were made with it on |
| Features on in the package | `bundled-sqlcipher`, `bundled`, `modern_sqlite`, `codec` (`Cargo.toml:79`, `:87`, `:98`, `:151`); `default` would add `cache` and `ffi-sqlite-wasm-rs` (`Cargo.toml:106`) |
| Target | `aarch64-apple-darwin`; the package has no build script (`build = false`) |

Statements marked UNVERIFIED are about SQLite, SQLCipher or the Rust standard library and come from memory of their documentation or source, not from a source read for this record.

## Result

**No finding requires a change of the pinned version or of the feature set.** Two safe functions can reach undefined behaviour (findings 1 and 2). Both can be avoided completely by not calling them. One safe binding stores wrong data without an error (finding 7): `CString` and `&CStr` values must not be bound. No way to undefined behaviour was found in the paths for opening, keying, preparing, binding, stepping, reading columns, serializing and closing, as long as SQLite keeps its documented contracts and the rules under "What the calling code must do" are followed. Whether a later version of the crate changes any of this was not checked.

## Count

A script counted the lines of all 53 `.rs` files under `src/` that match the regular expression `\bunsafe\b`. A line counts once, however often the word stands in it. The result is **544 lines in 42 files**, the same as the earlier count and as `grep -rwc`. A second script blanked comments and string literals to tell code from comments, and evaluated every `#[cfg(...)]` attribute and every arm of `cfg_select!` for the features and target above.

| Group | Files | Lines | Comment only | Test code | Gated out inside the file | Compiled code |
|---|---|---|---|---|---|---|
| Files this build compiles | 22 | 250 | 17 | 19 | 44 | 170 |
| Files this build does not compile | 20 | 294 | 10 | 18 | not counted | 0 |
| Total | 42 | 544 | 27 | 37 | | 170 |

Of the 37 test lines, 29 stand in test modules and 8 are the file `src/vtab/vtablog.rs`, which is itself a test module. No line holds the word only in a string.

Outside `src/`, eight files of the published package hold the word, on 20 lines, so the whole package has 50 such files with 564 lines. They are listed under "Files that this build does not compile".

The eleven files without the word are `params.rs`, `transaction.rs`, `util/param_cache.rs` and, under `types/`, `chrono.rs`, `from_sql.rs`, `jiff.rs`, `mod.rs`, `serde_json.rs`, `time.rs`, `url.rs` and `value.rs`.

The lists of files in this record come from two commands, run in the unpacked package: `grep -rlw unsafe . | sort` gives the 50 files that hold the word, and `find . -name '*.rs' | sort` gives all 65 Rust files. "What was not read" says for each of the 65 whether it was read.

## Findings

Severity is the judgement of the reader for a process that holds a database key and decrypted pages. None needs another version or other features.

| No. | Severity | Place | Short form |
|---|---|---|---|
| 1 | Medium; none if not called | `src/serialize.rs:139` | `deserialize_read_exact` gives uninitialized memory to a caller's reader |
| 2 | Medium; none if not called | `src/busy.rs:24`, `:55` | A busy handler can free itself while it runs |
| 3 | Medium | `src/inner_connection.rs:405` | A failed close on drop is silent and keeps the connection, with its key, in memory |
| 4 | Medium | several | The crate wipes no buffer that it copies or frees |
| 5 | Medium | `src/row.rs:382`, `src/error.rs:351` | Debug and error text can carry stored values and SQL |
| 6 | Low | several | Panics when memory is short or data is unexpected |
| 7 | Medium; none if not bound | `src/types/to_sql.rs:343`, `:361`, `:371` | A bound `CString` or `&CStr` is stored as other text, without an error |
| 8 | Low | `src/auto_extension.rs:26`, `src/lib.rs:953`, `:1109` | Public `unsafe` functions with incomplete contracts |
| 9 | Low; closed by the build flags of ADR 0013 | `src/config.rs:24`, `:126` | A safe switch opens a SQL function that takes a raw pointer |
| 10 | Informational | several | Fragile internals without a reachable fault in this build |

**1. Uninitialized memory in `Connection::deserialize_read_exact`.** The function takes `sz` bytes from `sqlite3_malloc64` (`src/serialize.rs:146`), which does not clear them, makes a `&mut [u8]` over them (`:80`, `:152`) and passes it to `read_exact` of any type that implements `Read`. A slice over uninitialized bytes is already outside the contract of `slice::from_raw_parts_mut`, and `Read` is a safe trait, so a safe implementation may read the buffer. It would then see old contents of the SQLite heap, which in this process can be decrypted data. A reader that only writes is unlikely to show an effect in practice. The calling code must not use this function. The other ways in, `deserialize` with a buffer that `serialize` returned and `deserialize_bytes` with static data, do not have the fault.

**2. A busy handler can be freed or entered twice while it runs.** `busy_handler` stores the closure in a box owned by SQLite, and the callback calls it through a raw pointer as `FnMut` (`src/busy.rs:59` to `:72`). `busy_timeout` takes `&self` and frees that box (`src/busy.rs:88` to `:97`, `src/inner_connection.rs:364`). While a statement is stepped, the `RefCell` around the connection is not borrowed (`src/raw_statement.rs:148`). A handler that reaches its own connection, for example through a `thread_local!`, can therefore call `busy_timeout` and free its own captured state, or run a statement that enters the same `FnMut` a second time. Both are undefined behaviour from safe code. SQLite itself forbids a busy handler to change its connection (UNVERIFIED), but the documentation of `busy_handler` does not say so. The calling code must use `busy_timeout` only and never `busy_handler`. The default timeout of 5000 ms (`src/inner_connection.rs:91`) uses SQLite's own handler and is not affected.

**3. A failed close on drop is not reported.** `Drop` calls `close` and ignores the result (`src/inner_connection.rs:405` to `:410`). `close` uses `sqlite3_close`, which refuses while a statement is not finalized (UNVERIFIED), and then leaves the handle open (`:126` to `:134`). Safe code can cause this with `std::mem::forget` on a `Statement`. The memory stays valid, so this is no undefined behaviour, but the connection, its key and its page cache then stay in the process and nothing can reach them any more. Code that must end access to the key has to call `Connection::close` (`src/lib.rs:798`), check the result and treat an error as a failed closing.

**4. No wiping.** Nothing in the compiled code overwrites memory before it is freed. The places where this matters are listed here.

- `Connection::serialize` returns a copy of the whole database (`src/serialize.rs:118`), and its drop only calls `sqlite3_free` (`:41`). For an encrypted database that copy is expected to be plaintext (UNVERIFIED). `Data::Owned` can be overwritten through `DerefMut` (`:78`); `Data::Shared` cannot.
- `deserialize` gives up ownership of the buffer (`:182`) before it checks the schema name (`:210`). A name with a NUL byte returns an error and leaks the buffer. `MAIN_DB` cannot cause this.
- Bound text and blobs are copied into SQLite memory (`src/types/assign.rs:200`, `:266`). Reading a column as `Vec<u8>` or `String` makes a normal heap copy (`src/types/from_sql.rs:204`, `:232`).
- `Connection::key` passes the caller's bytes on without a copy of its own (`src/codec.rs:17` to `:29`), but it takes the key argument by value, so an owned array or vector is dropped without wiping. `pragma_update` with `key` would build the key into a `String` (`src/pragma.rs:245`).

ADR 0013 also has every `ATTACH` of a file under the database key state the key: a key written into SQL text stays in that text, and a key bound as a parameter is copied by SQLite and is shown by `expanded_sql`.

SQLCipher's `cipher_memory_security`, which ADR 0013 sets on unless spike F5/SP-3 shows an unacceptable cost, is expected to wipe memory that goes through SQLite's allocator (UNVERIFIED). It does not reach Rust's own heap.

**5. Values in text output.** `Debug` of a `Row` prints the column names, integers, real numbers and text in full, and of a blob only its type and length (`src/row.rs:382` to `:417`). `Debug` of `ValueRef` and of `Value` prints whole blobs as well as text (`src/types/value_ref.rs:8`, `src/types/value.rs:8`). `Debug` of a `Statement` prints its SQL (`src/statement.rs:711`), and so does `Debug` of `Batch` (`src/lib.rs:1184`). `Error::SqlInputError` holds the full SQL and `Display` prints it (`src/error.rs:507`, `:351`). `expanded_sql` puts the bound values into two unwiped strings (`src/statement.rs:655`). None of these may reach a log or a reply, and no secret may be written into SQL text.

**6. Panics.** The busy callback catches panics (`src/busy.rs:65`). A panic in a destructor called by SQLite (`src/util/mod.rs:26`) ends the process, because an `extern "C"` function does not unwind (UNVERIFIED for the toolchain). A normal caller can meet a panic in these cases: SQLite returns NULL, usually because memory is short (`src/statement.rs:755`, `:777`, `src/raw_statement.rs:108`); a column or parameter name is not UTF-8 (`src/column.rs:146`, `src/statement.rs:468`); a timeout does not fit in 32 bits of milliseconds (`src/busy.rs:30`); `Assign::write_text`, which no type of this build calls, is used with a pragma (`src/types/assign.rs:336`) or runs out of memory or over the length limit (`src/util/sqlite3_str.rs:63` to `:66`; that SQLite then resets the length to zero is UNVERIFIED). A transaction or savepoint with `DropBehavior::Panic` panics when it is dropped (`src/transaction.rs:226`, `:352`). `Row::get_unwrap` and `Row::get_ref_unwrap` panic where `get` and `get_ref` return an error, for example on a stored value of another type (`src/row.rs:264`, `:345`).

**7. Text bound as `CString` or `&'static CStr` is stored as other text.** With `modern_sqlite`, which this build turns on, these types pass the encoding `SQLITE_UTF8 | SQLITE_UTF8_ZT`, which is 17 (`src/types/to_sql.rs:343`, `:361`, `:371`). `sqlite3_bind_text64` takes only 1 or 16 as UTF-8: for the value 17 it cuts the length to an even number, and the conversion to the encoding of the database then reads the bytes as UTF-16 big-endian (`sqlcipher.c` of `sqlcipher-src` 421.0.0: `sqlite3_bind_text64` at :95585, `bindText` at :95416, `sqlite3VdbeMemTranslate` at :36607). A non-empty value is stored as other text without an error, and a value of one byte becomes empty. This was found by reading and has not been run: no test binds these types. By reading, memory stays valid. The plain SQLite 3.55.0 that `libsqlite3-sys` 0.41.0 also carries, which this build does not compile, takes the same two values only and converts in the same way (`sqlite3/sqlite3.c`, `sqlite3_bind_text64`, `sqlite3VdbeMemSetStr`, `sqlite3VdbeMemTranslate`), so this is a fault of `rusqlite` and not a gap between the two SQLite versions. On 2026-12-27 the default branch of `rusqlite` had the same three lines, 0.44.0 was its latest release, and a search of its issues and pull requests for `UTF8_ZT` found nothing. The calling code must bind `&str` for text and `&[u8]` for bytes, and never a `CString` or `&CStr`. A smaller point stands beside it: `ValueRef::Text` is bound with the UTF-8 flag and without a check, although the contract stated at `src/types/assign.rs:163` asks for well-formed UTF-8; SQLite is documented to stay memory safe with such text (UNVERIFIED), and on the way back the crate checks UTF-8 before it makes a `str` (`src/types/value_ref.rs:87`).

**8. Contracts of public `unsafe` functions.** `init_auto_extension` gives a safe callback a `Connection` that does not own its handle and has no lifetime (`src/auto_extension.rs:33`). The callback can keep it after the real connection is closed; the text does not warn of this. The same duty holds for `from_handle` (`src/lib.rs:953`): the value must not outlive the handle and must not be used from another thread at the same time. The reference from `get_clientdata` (`:1109`) is freed by a later `set_clientdata` for the same name, which needs only `&self` (`:1096`). `OwnedData::from_raw_nonnull` (`src/serialize.rs:28`) names the allocator but not that `sz` bytes must be allocated and initialized. Code that forbids `unsafe` cannot call any of these.

**9. The FTS3 tokenizer switch.** `set_db_config` is safe and can turn on `fts3_tokenizer()`, a SQL function that accepts a pointer as a blob (UNVERIFIED), and SQLite is said to accept a bound parameter there even when the switch is off (UNVERIFIED). SQL text would then be enough to reach arbitrary memory. ADR 0013 requires a build without FTS3 and a check of the built program for it, which closes the path; nothing has been built yet. That requirement must stay, and SQL text must never come from outside the program.

**10. Fragile internals.** None of these is a memory-safety fault that safe code can reach in this build, although safe code can meet the behaviour of the last point. They matter when the pin or the features change.

- `cstr_from_ptr` and `to_string_lossy` (`src/util/mod.rs:16`, `:22`), `destroy` (`src/types/assign.rs:347`) and `Sqlite3Str::new` (`src/util/sqlite3_str.rs:25`) take raw pointers but are not marked `unsafe`; the first two also return a lifetime that the caller chooses. All are private to the crate.
- `RawStatement::sql` would dereference NULL if SQLite had no text for a statement (`src/raw_statement.rs:187`). Only `Debug` of `Statement` calls it, on a statement that is not NULL.
- `Assign::assign_text_slice` calls `as_ref()` twice and takes the pointer from one call and the length from the other (`src/types/assign.rs:214`, `:215`). The safe callers pass a plain slice.
- `Statement::column_name` allows two live strings for one column, while SQLite ends the validity of the first at the second call (UNVERIFIED). For UTF-8 names SQLite is expected to return the same pointer.
- Parameter indexes are cut from `usize` to 32 bits (`src/statement.rs:466`, `:614`). A huge index can address the wrong parameter, but not memory. A `CString` passed to a pragma leaks (`src/types/assign.rs:184`).

## What the calling code must do

These are the conditions that the findings put on product code. No decision record of the project has made them rules yet.

| Rule | Reason |
|---|---|
| Never call `deserialize_read_exact` or `busy_handler`; a lint for disallowed methods can enforce it | Findings 1 and 2 |
| Call `Connection::close` and check its result wherever the key must leave memory | Finding 3 |
| Pass the key by reference to `Connection::key`, from a buffer that is wiped; do not set it with a pragma | Finding 4 |
| In an `ATTACH` with a key, bind the key as a parameter, never write it into the SQL text, and never call `expanded_sql` on that statement | Finding 4 |
| Bind `&str` for text and `&[u8]` for bytes; never bind a `CString` or `&CStr` | Finding 7 |
| Overwrite `Data::Owned` before it is dropped, also on error paths; treat `Data::Shared` as an error for an export | Finding 4 |
| Read secret columns with `Row::get_ref` and copy them once into a wiped buffer | Finding 4 |
| Use `get` and `get_ref`, never `get_unwrap` or `get_ref_unwrap` | Finding 6 |
| Do not format rows, values (`Value`, `ValueRef`), statements, batches, expanded SQL or raw errors of the crate into logs or replies | Finding 5 |
| Use fixed SQL text only; text after a NUL byte in SQL is ignored without an error in `execute_batch` (`src/lib.rs:538`; UNVERIFIED for the C side) | Findings 5 and 9 |
| Do not change the key with `rekey` while a statement of the connection is active; `key` takes only `&self`, so the compiler does not prevent it | `src/codec.rs:11`; the effect is UNVERIFIED |
| Keep `unsafe` forbidden in the calling crates; every `unsafe` function of `rusqlite::ffi` (`src/lib.rs:60`) then stays out of reach | Finding 8 |

## Files that this build compiles

All compiled `unsafe` code of these files was read, with the safe code around it. Lines are given as total / compiled code. A module without a condition has its declaration as the gating line.

| File | Declared or gated at | Lines | What was read and found |
|---|---|---|---|
| `src/auto_extension.rs` | `src/lib.rs:105`, on because `loadable_extension` is off | 7 / 7 | The bridge catches a panic of the callback; the conversion of the error after it (`:38`) is not covered. Finding 8 |
| `src/bind.rs` | `src/lib.rs:109` | 1 / 1 | Parameter lookup by a C string that lives through the call. Nothing found |
| `src/busy.rs` | `src/lib.rs:112` | 5 / 4 | Callback, ownership of the closure. Findings 2 and 6 |
| `src/codec.rs` | `src/lib.rs:115`, feature `codec` | 1 / 1 | Key length is checked against `c_int`; the slice and the name live through the call. Finding 4 |
| `src/column.rs` | `src/lib.rs:119` | 2 / 2 | Output pointers are copied before the call returns; NULL is accepted for unused outputs. Nothing found in the `unsafe` code; finding 6 for names |
| `src/config.rs` | `src/lib.rs:120` | 2 / 2 | Two variable-argument calls; all listed options take an `int` and an `int *` (UNVERIFIED). Finding 9 |
| `src/error.rs` | `src/lib.rs:103` | 15 / 13 | A NULL handle is handled; messages are copied at once. Finding 5 |
| `src/inner_connection.rs` | `src/lib.rs:125` | 38 / 30 | Open, close, `Send`, interrupt lock, prepare, client data. SQL length is checked; the tail is clamped; an interrupt and a close cannot overlap. Findings 2 and 3 |
| `src/lib.rs` | crate root | 44 / 17 | `Send` for `Connection`, `Send` and `Sync` for `InterruptHandle`, handles, client data, `file_control`. The path string is bound to the connection. Finding 8 |
| `src/pragma.rs` | `src/lib.rs:131` | 1 / 1 | Pointer and length of one string. Nothing found |
| `src/raw_statement.rs` | `src/lib.rs:132` | 26 / 21 | Finalize sets the pointer to NULL, so a second finalize does nothing. Findings 6 and 10 |
| `src/row.rs` | `src/lib.rs:133` | 3 / 0 | Its `unsafe` code needs the feature `pointer`. The lifetimes of rows and values were read: a value cannot outlive the next step. Finding 5 |
| `src/serialize.rs` | `src/lib.rs:134`, feature `serialize` | 13 / 12 | Ownership passes to SQLite once; shared data borrows the connection mutably. Findings 1 and 4 |
| `src/statement.rs` | `src/lib.rs:138` | 13 / 10 | Column values: pointer first, then length, NULL and empty values handled; index checked by `RowIndex`. Findings 6 and 10 |
| `src/version.rs` | `src/lib.rs:145` | 2 / 2 | Static string and integer. Nothing found |
| `src/types/assign.rs` | `src/lib.rs:142`, `src/types/mod.rs:85` | 38 / 23 | Destructors run once also for empty values, given that SQLite runs them when a bind fails (UNVERIFIED). Findings 4, 7 and 10 |
| `src/types/to_sql.rs` | `src/lib.rs:142`, `src/types/mod.rs:98` | 12 / 6 | Copying flag for borrowed data, static flag for static data, matching destructor for `CString`. Finding 7 |
| `src/types/value_ref.rs` | `src/lib.rs:142`, `src/types/mod.rs:102` | 2 / 0 | Its `unsafe` code needs `functions`, `session`, `vtab` or `preupdate_hook` (`src/types/value_ref.rs:205`) |
| `src/util/mod.rs` | `src/lib.rs:149` | 8 / 5 | A length of zero or less gives an empty slice without use of the pointer. Finding 10 |
| `src/util/small_cstr.rs` | `src/lib.rs:149`, `src/util/mod.rs:3` | 2 / 2 | The constructor checks for NUL and appends one; the inner buffer is private. Nothing found |
| `src/util/sqlite3_str.rs` | `src/lib.rs:149`, `src/util/mod.rs:7` | 8 / 6 | The string is finished exactly once on each path. Findings 6 and 10 |
| `src/util/sqlite_string.rs` | `src/lib.rs:149`, `src/util/mod.rs:10` | 7 / 5 | One owner, freed once, not `Send`. Nothing found |

The 44 gated lines inside these files need `load_extension`, `loadable_extension`, `unlock_notify`, `column_metadata`, `column_decltype`, `cache`, `functions`, `vtab`, `session`, `preupdate_hook` or `pointer`. They were not judged.

`Connection` is `Send` and, because of its `RefCell`, not `Sync`. The crate refuses to open a connection when SQLite reports a build without thread safety or runs in single-thread mode (`src/inner_connection.rs:421`), which the `Send` implementation depends on. Statements and rows hold raw pointers and are neither.

## Files that this build does not compile

None of these files was read, apart from the gating lines that the table cites. Turning on any of the features needs a new reading.

| File | Lines | Gate |
|---|---|---|
| `src/backup.rs` | 8 | `src/lib.rs:107`, `backup` |
| `src/blob/mod.rs`, `src/blob/pos_io.rs` | 6, 4 | `src/lib.rs:110`, `blob` |
| `src/cache.rs` | 2 | `src/lib.rs:113`, `cache` |
| `src/collation.rs` | 8 | `src/lib.rs:117`, `collation` |
| `src/functions.rs` | 36 | `src/lib.rs:121`, `functions` |
| `src/hooks/mod.rs` | 21 | `src/lib.rs:123`, `hooks` |
| `src/hooks/preupdate_hook.rs` | 9 | `src/lib.rs:123`, `src/hooks/mod.rs:16`, `preupdate_hook` |
| `src/limits.rs` | 2 | `src/lib.rs:126`, `limits` |
| `src/load_extension_guard.rs` | 3 | `src/lib.rs:128`, `load_extension` |
| `src/session.rs` | 48 | `src/lib.rs:136`, `session` |
| `src/trace.rs` | 13 | `src/lib.rs:139`, `trace` |
| `src/unlock_notify.rs` | 6 | `src/lib.rs:143`, `unlock_notify` |
| `src/wal.rs` | 1 | `src/lib.rs:150`, `wal` |
| `src/types/raw_value.rs` | 18 | `src/types/mod.rs:92`, `functions` or `vtab` |
| `src/vtab/mod.rs` | 89 | `src/lib.rs:146`, `vtab` |
| `src/vtab/array.rs`, `src/vtab/csvtab.rs`, `src/vtab/series.rs` | 4, 4, 4 | `src/lib.rs:146`, then `src/vtab/mod.rs:1609`, `:1611`, `:1613` |
| `src/vtab/vtablog.rs` | 8 | `src/lib.rs:146`, `src/vtab/mod.rs:1615`, tests only |

The eight files outside `src/` are example and test programs (`Cargo.toml`, the `[[example]]` and `[[test]]` sections). Cargo does not compile them when another package builds `rusqlite`. None of them was read.

| File | Lines |
|---|---|
| `examples/load_extension.rs` | 1 |
| `examples/loadable_extension.rs` | 3 |
| `examples/persons/main.rs` | 1 |
| `tests/auto_ext.rs` | 6 |
| `tests/config_log.rs` | 2 |
| `tests/deny_single_threaded_sqlite_config.rs` | 1 |
| `tests/hook_no_mem.rs` | 3 |
| `tests/vtab.rs` | 3 |

## What reading could not settle

- **The C side.** Whether SQLite and SQLCipher keep the contracts used here was not checked: who frees client data when `sqlite3_set_clientdata` fails, who frees the buffer when `sqlite3_deserialize` fails, that read-only static data is never written, and that column pointers stay valid until the next step. An error in any of these would turn sound Rust code into a double free or a use after free.
- **Page errors in `sqlite3_serialize`.** From memory of its source, a page that cannot be read is replaced by zeros without an error (UNVERIFIED). If that holds, a direct serialization of a damaged encrypted database can succeed with missing data. An export should be checked after it is made.
- **The declarations.** The types, constants and variable-argument declarations of `libsqlite3-sys` were not compared with this code. On `aarch64-apple-darwin` a variable-argument function that is declared as an ordinary one would get wrong arguments (`src/config.rs:101`, `:130`).
- **Undefined behaviour in practice.** Findings 1 and 2 were not reproduced. No tool such as Miri or a sanitizer was used.

## What was not read

The package has 65 `.rs` files. The 22 files of the table "Files that this build compiles" were read as that section says, apart from their test code. Five more were read only in part: `src/transaction.rs` and `src/types/value.rs` in the lines cited above, `src/types/mod.rs` in its module lines, and `src/params.rs` and `src/types/from_sql.rs` in places. The other 38 were not read, apart from the gating lines that the table above cites:

- the 20 files of that table;
- `src/util/param_cache.rs`, which this build compiles;
- `src/types/chrono.rs`, `src/types/jiff.rs`, `src/types/serde_json.rs`, `src/types/time.rs` and `src/types/url.rs`, whose features are off (`src/types/mod.rs:87` to `:100`);
- the 12 files outside `src/`: `benches/cache.rs`, `benches/exec.rs`, `examples/load_extension.rs`, `examples/loadable_extension.rs`, `examples/owning_rows.rs`, `examples/owning_statement.rs`, `examples/persons/main.rs`, `tests/auto_ext.rs`, `tests/config_log.rs`, `tests/deny_single_threaded_sqlite_config.rs`, `tests/hook_no_mem.rs` and `tests/vtab.rs`.

The `unsafe` code of the dependencies `libsqlite3-sys` and `smallvec` was not read either. `bitflags` has `unsafe` only in a macro of a feature that is off, and the two `fallible` iterator crates have none ([the audit record](AUDIT.md)).
