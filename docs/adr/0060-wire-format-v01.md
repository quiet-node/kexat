# ADR 0060: Wire format for release 0.1: one flat frame, the hello, and the courier job and reply

## Status

Proposed 2026-12-22. Answers, for release 0.1, the socket frame format that ADR 0044 left open at M0 and the core-courier frame format that ADR 0050 records as a recommendation. Carries dated amendments of 2026-12-22 to ADRs 0007, 0014, 0029, 0044, 0050 and 0056, proposed with this ADR and accepted only with it. The parts that rest on ADR 0057 (Proposed) hold only if that ADR is accepted, and the 2-second hello deadline and the one live owner connection hold only if the ADR 0007 amendment of 2026-12-11 (Proposed; PRD OQ-63) is accepted. The fields of the fixed lines rest on the Proposed amendments pending PRD OQ-149, OQ-165 and OQ-169. Admits no dependency. No new security claim; in SEC 11.3.1 one stated limit is reworded, since the reply-withheld code of 0.1 says that the request may have been sent (PRD OQ-175, open). Amended 2026-12-31 (see Amendment, sections 1 to 3 for Kexat 0.0.1; accepted by the CTO session, PRD PD-112, PD-186): these sections hold for 0.0.1 only, with new calls for the terminal; for 0.1 the ADR stays Proposed. Amended 2027-01-01 (see Amendment, the fuzz target of the decoder; accepted by the maintainers): the fuzz target may follow the code of the decoder, and is due before the first real secret. Amended 2027-01-01 (see Amendment, the code for a second setup; accepted by the CTO session, PRD PD-112, PD-144): in 0.0.1 setup answers code 2 when a vault is open. Amended 2027-01-01 (see Amendment, the first two programs; Proposed until the CTO session's approval comment, PRD PD-112): what state reason 4 and code 17 mean in 0.0.x, which state may stand beside which code, no reason leads to deleting a vault, and `stop` comes later. Amended 2027-01-01 (see Amendment, the answers to `create_secret` in 0.0.x; Proposed until the CTO session's approval comment, PRD PD-112): code 29 for a login that exists already, code 28 not used in 0.0.x, which state may stand beside which code, and what `kexat` says when nobody knows whether the login was saved. Amended 2027-01-01 (see Amendment, the answers to the list in 0.0.1; Proposed until the CTO session's approval comment, PRD PD-112): which state may stand beside which code of the list, and which parts of a list `kexat` refuses. Amended 2027-01-01 (see Amendment, the master password in the messages of 0.0.1; that each command sends the password and that no vault stays open is accepted 2027-01-01 by the maintainers, the rest is Proposed until the CTO session's approval comment, PRD PD-112, PD-188): the field of the password, codes 30 and 31, and new tables of codes and states. Amended 2027-01-02 (see Amendment, `reveal` in 0.0.1; its point 7 accepted by the maintainers' decision of that date, the rest Proposed until the CTO session's approval comment, PRD PD-112): in 0.0.1 `reveal` names the login by its name and, where needed, its username.

## Date

2026-12-22

## Context and problem

Release 0.1 (ADR 0059) has three programs that talk over local Unix sockets: `kexat` (the command and the MCP server), the core `kexatd`, and the courier. ADR 0059 item 12 fixes the principle: the core reads only flat, length-prefixed, fixed-field frames, through one decoder with a size cap, a depth cap and a typed error. No record says which bytes make a frame, what each side says first, or which fields a courier job and its reply carry. Without that, the three programs cannot be built apart and still fit together, and no fuzz harness or test vector can be written before the code.

This ADR fixes three things: the frame, the hello, and the courier job with its reply. It gives each call listed in section 2 a number and a size cap. The hand-over of `kexat run`, the staged import, the backup copier and the root steps get only a reserved range of numbers there, and the record that owns each of them sets its numbers and caps. This ADR does not list the fields of the single agent calls, the root steps, the staged import or the backup messages: each belongs to the record that owns the call, and each uses the frame of this ADR.

## Requirements and constraints

- One decoder per boundary with a size cap, a depth cap and a typed error; reject, never repair; no panic on hostile input; cap before allocation (AGENTS.md section 7.1 and 7.3; ADR 0005; ADR 0059 item 12).
- No CBOR library (ADR 0056), no async runtime (ADR 0055), no new crate (ADR 0044), no parser of agent-supplied structured data in the core (AGENTS.md section 7.3; ADR 0059 item 27).
- Headers reach the core as one length-capped opaque field, and path and query as another; the courier's request writer alone checks their content (ADR 0059 item 27, ADR 0057). The injected header name and prefix come from the record, not the request: the writer checks their form against the injected header rule of SA 4.9.1 at send, and under the ADR 0059 amendment of 2026-12-23 on the injected header rule (Proposed) the core checks that rule at record save too.
- An agent request carries a body of at most 1 MiB (SA 4.9.1), and a value is at most 64 KiB (PRD PD-38, ADR 0028).
- Secret bytes live only in the secret buffer type (AGENTS.md section 7.2).
- Peer admission by uid on both sides, and the client's own check of the core account uid before it sends any byte (ADR 0059 item 12; SA 4.1), stay as they are.
- Refusals that PD-10 makes indistinguishable have the same bytes on the wire.
- A session is identified by the root process rule of ADR 0029; no safety property depends on a session label.
- The courier's rules (AGENTS.md section 3 rule 3): the destination only from the record, or for the update check the one compiled-in address; the secret only in its one recorded header; no redirects; the reply scrubbed; one fresh process per job; no reach into the vault.

## Options considered

1. **One flat frame with a 16-byte header on every channel (chosen).** Length, protocol version, kind and operation id in a fixed header, then a flat list of tagged fields, with a cap for each kind.
2. **Reuse the helper frame of SA 4.3 unchanged.** `u32 length || u8 type || payload`, with one cap for all requests.
3. **CBOR or JSON messages.**
4. **Several requests in flight on one connection (pipelining).**

## Trade-off analysis

- Option 2 has no version in the frame and no id to match a reply to its request. Its single request cap of 256 KiB, set by the ssh-agent limit, cannot carry a 1 MiB request body. Option 1 keeps its field encoding and changes only the header and the caps.
- Option 3 needs either a crate that the allowlist does not hold, or a hand-written nested parser in the core. Both are ruled out (ADR 0056, AGENTS.md section 7.3), and nesting buys nothing here: every message is a short flat list.
- Option 4 saves connections, but the core would need reordering, a queue for each connection and a rule for a half-read frame behind a slow one. A client that wants parallel calls opens more connections instead, which the thread model of ADR 0055 already serves.
- A cap for each kind is stricter than one cap for each socket: a 4 KiB call cannot make the core allocate 1 MiB.

## Security and operational implications

Guards of AGENTS.md section 3 rule 3 that touch these bytes, one by one:

- **Peer admission and floors:** unchanged. The uid check runs first, on both sides, before any byte of a frame is read or sent. The build, protocol version and client kind in the hello are what the peer declares; they refuse an honest older client and admit nobody (ADR 0059 item 12).
- **Refusal indistinguishability (PD-10):** kept. A refusal in the PD-10 set is one reply frame with the same kind, length, fields and code for every cause, and carries no detail. The fields of the fixed lines depend on the state of the core, its backups, its update check and the free disk space, never on the request or its cause. Decoder errors are decided from the frame alone, before any vault lookup, so they reveal nothing about the vault.
- **Single-use request ids:** untouched. The operation id is a different thing: it only matches a reply to its request.
- **Write limits and token buckets, header allowlist, egress limits:** untouched; this ADR only carries their inputs. The frame has no field that turns a check off.
- **The courier's rules:** kept. The recorded host travels beside the request's host, so the courier can make the comparison of SA 3.14. The secret has one field, and its header name and prefix come from the record. The reply is scrubbed by the courier and again by the core. One connection carries one job. No field names a vault object.
- **The lock on restart, logout, crash and update, the Seal, the approval statement, Touch ID binding, passkey user verification, popup text:** not touched. A hello is answered while the core is locked. Every reply also carries the state of the core, its reason and the flags of the fixed lines (section 2), so an agent learns them; ADR 0059 and the ADR 0017 amendment pending PRD OQ-169 already put those lines in every `kexat` reply. They carry no vault content, and no reason names a record, a file name or a path.
- **Fail closed:** every deviation from this format ends the connection or the job. Nothing is repaired, defaulted or skipped.

Operational effects:

- The worst case for buffered agent requests is 32 connections (SA 3.2) times the largest agent request cap of 1,114,112 bytes, about 34 MiB for each socket.
- Kernel socket buffers hold secret bytes while a frame that carries one is in transit. That sink exists for any socket format; it is listed with the unavoidable sinks that F2/S-2 owns.

## Evidence

- VERIFIED (repository, 2026-12-22): the principle, admission and the split of request checks (ADR 0059 items 12 and 27); the open items this ADR answers (ADR 0044, Security and operational implications and Consequences; ADR 0050, Decision); the helper frame and its caps (SA 4.3); the courier job's contents and its core-side decoder rule (SA 4.3.1); the body cap (SA 4.9.1); the connection cap (SA 3.2); the pre-admission deadline (SA 4.1, itself Proposed) and the call deadlines (SA 4.1); the value cap (PRD PD-38).
- VERIFIED (RFC 9112 section 3, rfc-editor.org, read 2026-12-22): it recommends that senders and recipients support request lines of at least 8000 octets. This is the basis of the 8 KiB cap on path and query.
- Computed from the tables below: the fields of a `send` job other than the body, all at their caps, add up to under 108,000 bytes with their tags and lengths, which fits the 128 KiB (131,072 bytes) that the job cap leaves beside a 1 MiB body.
- UNVERIFIED: that a refusal frame written just before the core closes a connection always reaches the client on macOS. The design does not rely on it: a client that gets no frame reports `vault_unavailable`, or the reply-withheld code for an `http_request` whose whole frame it has written (section 1).
- UNVERIFIED: that the caps are large enough for real use. They are starting values; F2/S-6 records any request or reply that exceeds one.

## Decision

### 1. The frame

Every message on `run/agent.sock`, `run/owner.sock` and the courier's socket is one frame: a 16-byte header, then the payload. All integers are unsigned and big-endian.

| Offset | Size | Field | Meaning |
|---|---|---|---|
| 0 | 4 | `length` | Payload length in bytes, header not counted |
| 4 | 2 | `proto` | Protocol version of this channel |
| 6 | 2 | `kind` | Message kind; the high bit `0x8000` marks a reply |
| 8 | 8 | `op_id` | Operation id |

The payload is a flat list of fields, each `u16 tag || u32 len || bytes`, with no padding. Rules:

- Depth is 1: a field never contains fields.
- Tags never decrease. A tag appears once, unless its table marks it repeatable with a maximum count. A list of pairs is two repeatable tags, one for each column; the nth value of one belongs to the nth value of the other, and unequal counts are refused.
- A frame rule is a rule of this section, or a rule that a table or the text of a kind states about a field's presence, order, count or length, a total for a group of fields, the size or value of an integer, or the byte range of an ASCII field, whether it holds for the field alone or depends on another field; the peer floor of the hello and the writer's rules of section 4 on header lines, in the headers field or injected, their number and length included, are not. Breaking a frame rule is an error. Examples: an unknown tag, a tag out of order, a duplicate, a missing required field, a field under its least length or over its cap, a group of fields over its total, an integer field of the wrong size or outside its range, a field that the code forbids, a value that vault_state forbids, unequal counts in a list of pairs, a trailing byte, or a field that runs past the payload. Every other rule on a value, for example the form of a host or of a header line, or the peer floor, is checked after the decoder, as stated below and in section 3.
- Text fields hold bytes. A field that a table calls ASCII is refused if it holds a byte outside the stated range.
- There is no continuation: one request is one frame and one reply is one frame. An operation that moves more data than one frame uses several requests of its own kinds.
- Frames carry no file descriptors in 0.1. Readers pass no ancillary buffer.

**Protocol version.** Each channel (agent socket, owner socket, courier socket) has its own version number. All three are 1 in 0.1, and 1 is the only version supported. The reader checks `proto` on every frame, and refuses any other value; the one exception is the refusal frame below, which a client accepts with any `proto`. The side that serves requests answers a wrong value with `client_outdated` and closes; a client only closes. A later version follows the range policy of SA 4.1 rule 4 on the agent and owner sockets; the courier socket always needs an exact match, since the core and the courier are installed together.

**Parts that never change.** In every later version, these stay as they are here, so that two programs of different versions can always tell each other so: the header layout, the kind `0x8000` with its payload, and the numbers of the two codes it may carry, `client_outdated` and `invalid_request`.

**Refusal frame, kind `0x8000`.** It answers a frame that the decoder refused, or a hello that decoded and was then refused with `client_outdated` or `invalid_request`. Its payload is exactly one field, tag `0x0001`, the `u16` code, which is `client_outdated` or `invalid_request`; any other number, 0 included, is outside its range, so the frame does not decode. Its cap is 8 bytes and its length is always exactly 8; any other length is an error at step 4 below, before any allocation. It carries the sender's own `proto` and the `op_id` it received. A stream that ends or times out before a frame is complete gets no frame, only a close. The sender closes the connection after it. A client accepts this kind with any `proto`.

**Decoder order.** The reader works in this order and stops at the first error:

1. Read the 16 header bytes.
2. Check `proto`. A client skips this check when `kind` is `0x8000`.
3. Check that `kind` is one this socket accepts in this direction. Each socket accepts only its own kinds. On the agent and owner sockets the core accepts only the hello as the first frame and never accepts it later.
4. Check `length` against the cap of that kind, before any allocation. For the kind `0x8000`, `length` must be exactly 8.
5. Check `op_id`.
6. For each field: read tag and length, and check every frame rule on that field alone, or on a total for a group of fields, that the kind, the tag and the length settle, before any byte of the value is read: for example the tag, its order and count, the least length, the cap, the exact size of an integer field, a group total and the bytes left. No frame rule on a length depends on the value of another field. Then read the value straight into its destination and check every frame rule on that value alone, given the kind and the socket, for example the range of an integer or the byte range of an ASCII field. A field that a table marks secret is read straight into the secret buffer type and never into another buffer.
7. After the last field, check every frame rule that depends on another field, for example a field that the code requires or forbids, a value that vault_state bounds, and equal counts in a list of pairs; then check that every required field arrived and that no byte is left.

These frame checks run inside step 1 of SA 4.4, after the uid check has admitted the peer, and end before step 2; the order of that section is unchanged. They check the header and every frame rule. The checks of the hello that follow the decoder (section 3), the peer floor among them, also run in step 1. The other checks of a field's value run in the later steps of that section: its form and canonical encoding at step 3, for example a malformed host, and what it refers to from step 5 on; the courier's writer alone checks the content of the headers and of the path and query (section 4). Each step has its own typed error inside the program. What the side that serves requests then puts on the wire is one of these:

- **The stream ended, failed or passed its deadline** in step 1 or step 6: no frame, only a close.
- **Any other error of steps 2 to 7:** a refusal frame, with `client_outdated` for step 2 and `invalid_request` for the rest, then a close.
- **A hello that decoded in full and then fails a check of section 3:** a close in every case. `client_outdated` and `invalid_request` go in a refusal frame, and `owner_channel_busy` goes in the hello reply.
- **Any other request that decoded in full and then fails a check on its meaning,** such as a method that is not on the allowlist: an ordinary reply with its code. On the agent and owner sockets the connection stays open; the courier exits after its one reply, whatever the code (section 4).

**Operation id.** On the agent and owner sockets the hello has `op_id` 1 and each later request has the previous id plus 1; anything else is an error. A reply repeats the id of its request. The id matches a reply to its request and has no other use: it is not the single-use request id of the approval records.

**One request at a time.** A connection has one request open. The core reads the next frame only after it has written the reply. A client that wants parallel calls opens more connections, each with its own hello, within the caps of SA 3.2 and 4.1; they belong to one session by the root process rule of ADR 0029. Closing a connection does not undo an operation that was already committed or a request that was already sent.

**Deadlines.** Once the first byte of a frame is read, the rest must arrive within 10 seconds; a frame must be written within 10 seconds. A miss closes the connection. There is no limit on idle time between requests. The time a request takes between its frame and its reply follows SA 4.1.

**The client's side.** A client decodes replies with the same rules. It accepts only the reply kind of its open request or a refusal frame, each with the `op_id` of that request. Anything else, a close or a missed deadline is `vault_unavailable`, a code the client makes itself and that never travels. `http_request` is the exception: once the client has written the whole request frame, a close, a missed deadline or an answer that does not decode or does not match the open request is the reply-withheld code (number 20), which the client then makes itself. This is how the code of PRD PD-82 reaches an agent whose core restarted. In these cases the client cannot tell whether the request was sent, so it errs toward "may have been sent", and an agent does not blindly resend. A refusal frame that decodes is a valid answer to `http_request` too: the client reports its code as received, because the core sends that frame only for a frame it did not accept, so the request never reached step 2 of SA 4.4 and nothing was sent. When a write fails, the client reads once for a refusal frame before it reports `vault_unavailable`.

### 2. Kinds and caps on the agent socket

A cap is the largest allowed `length`. A reply has the kind of its request with the high bit set. The core never sends a reply over its cap; the record that owns a call says how it stays below it.

| Kind | Call | Request cap | Reply cap |
|---|---|---|---|
| `0x0001` | hello | 256 B | 2 KiB |
| `0x0010` | `find_secrets` | 4 KiB | 256 KiB |
| `0x0011` | `session` | 4 KiB | 64 KiB |
| `0x0012` | `http_request` | 1 MiB + 64 KiB | 1 MiB + 128 KiB |
| `0x0013` | `create_secret` | 256 KiB | 128 KiB |
| `0x0014` | `set_value` | 128 KiB | 4 KiB |
| `0x0015` | `edit_item` | 128 KiB | 4 KiB |
| `0x0016` | `delete_item` | 4 KiB | 4 KiB |
| `0x0017` | `restore_version` | 4 KiB | 4 KiB |
| `0x0018` | `reveal` | 4 KiB | 128 KiB |
| `0x0019` | `write_headroom` | 4 KiB | 4 KiB |

Reserved for the records that own them, and refused until those records define them: `0x0020` to `0x003F` for the hand-over of `kexat run` and the staged import, `0x0040` to `0x005F` for the backup copier, and `0x0080` to `0x00FF` for the root steps on the owner socket. No kind may have a cap above 1 MiB + 128 KiB. A number is used once across all channels and is never reused. A call that its own record drops or renames loses or keeps its number here by an amendment; this table does not decide which calls 0.1 has.

This ADR marks one field as secret: the value `0x0019` of the courier's `send` job (section 4). The record that owns each other call that carries a secret, `create_secret`, `set_value`, `edit_item`, `reveal`, a root step with a recovery key, the hand-over of `kexat run`, the staged import and any other call that carries a secret, marks its own secret fields, and the decoder reads each such field straight into the secret buffer type (AGENTS.md section 7.2).

**Fields common to every reply except the refusal frame.** Tags `0x0001` to `0x000F` are kept for these; the fields of a kind start at `0x0010`.

| Tag | Field | Type | Rule |
|---|---|---|---|
| `0x0001` | code | `u16` | Required. 0 means the operation succeeded |
| `0x0002` | detail | `u16` | Optional, only where the paragraph on `detail` below allows it |
| `0x0003` | retry_after_s | `u32` | Present with `rate_limited` and with no other code |
| `0x0004` | backup_stale | `u8`, 0 or 1 | 1 tells `kexat` to show the staleness banner, under the conditions of the ADR 0059 amendment pending PRD OQ-165. 0 while vault_state is not 6, because the line of vault_state takes the banner's place |
| `0x0005` | notice | `u8`, 0 or 1 | 1 while a notice for the owner is open, under the ADR 0059 amendment pending PRD OQ-149. It never says which notice |
| `0x0006` | vault_state | `u16`, 1 to 6 | A state of SA 7.1: 1 uninitialized, 2 degraded, 3 locked, 4 unlocking, 5 held, 6 unlocked |
| `0x0007` | state_reason | `u16`, 0 to 13 | The reason for `held` or `degraded`, from the list below; 0 in every other state |
| `0x0008` | state_detail | `u32` | The one number that a reason may need, from the list below; 0 otherwise |
| `0x0009` | backup_failed | `u16`, 0 to 4 | The reason that the failed-backup line of the amendment pending PRD OQ-165 names: 1 the last attempt to write a backup file failed, 2 it was paused or postponed, 3 free space is below the floor, 4 an accepted change has had no finished backup file for more than 10 minutes. 0 when none is true. When several are true, the smallest number is sent |
| `0x000A` | check_pending | `u8`, 0 or 1 | 1 while vault_state is 6 and the check of copy 1 has not finished since the last start (ADR 0017 amendment pending PRD OQ-169) |
| `0x000B` | copy2_stale | `u8`, 0 or 1 | 1 while copy 2 is set up and its status line is due after 7 days, under the ADR 0059 amendment pending PRD OQ-165. 0 while vault_state is not 6 |

**The fields of the fixed lines.** Tags `0x0004` to `0x000B` tell `kexat` which fixed lines to show with its reply. All eight are required in every reply on the agent and owner sockets except the refusal frame, those to the backup copier included, and none is allowed on the courier socket. They are the same for every request at a given moment, whatever its outcome, and their sizes never vary. The core sends numbers and `kexat` holds the texts. When `kexat` makes a code itself or receives a refusal frame, it shows the lines of the last reply on that connection, and none if there was no reply.

- **State reasons.** For `held` (ADR 0017 amendment pending PRD OQ-169): 1 the committed vault is below the high-water mark or has another head at the log count of the mark (ADR 0017, note of 2026-12-30, Proposed), 2 a newer backup name, 3 a supersession marker; when several are true, the smallest number is sent. For `degraded` (that amendment, SA 5.7 and SA 7.1): 4 data missing, 5 vault key or database damaged, 6 trust anchors do not match, 7 build too old, 8 migration failed, 9 cannot back up before upgrading, 10 this build cannot open your vault, 11 the SQLCipher runtime guard failed, 12 a cause that has no number of its own, a damaged crash-loop record included, also when SQLCipher did not start (point 2 of the ADR 0013 amendment that number 13 names), 13 SQLCipher did not start (ADR 0013 amendment "a failed first start of SQLCipher is final", accepted 2026-12-26).
- **State detail.** With reason 4 it is the check that the key file failed (ADR 0008 amendment of 2026-12-22), 0 when the file is absent or no key file was refused: 1 the open or a read of a file that is present failed, a symbolic link included, 2 not a regular file, 3 wrong owner, 4 wrong permission bits, 5 link count, 6 access control list, 7 too short, 8 magic, 9 format version, 10 length, 11 all-zero vault id, 12 a vault id that differs from the Vault row. With reasons 7, 8 and 10 it is the build number to install, 0 when the core cannot name one. With reason 13 it is 1 when the core did not try to start SQLCipher because the crash-loop counter had reached three, else 0.
- **Pending questions.** The amendments that define these lines are Proposed, except the ADR 0013 amendment that number 13 names. If one of the questions is ruled differently, this table changes with it before this ADR is accepted. If the reason for a state is not to reach an agent, the core sends on `run/agent.sock` vault_state 6 when it is unlocked and 3 in every other state, with state_reason and state_detail 0.

`detail` is allowed with two codes only. With `invalid_request` it is the tag of the field that failed, and it is set only by checks that run before step 5 of SA 4.4, which read no vault content. With `upstream_error` it is a reason from the table in section 4. A reply whose code is not 0 carries only the common fields, unless the record that owns the call says otherwise for a code outside the PD-10 set. So a field that SA 4.5.1 adds to the reply of a kind, such as `value_changed`, is sent only in a reply with code 0, and the change notice goes in the first such reply in which a session gets the record (ADR 0059 amendment of 2026-12-22 pending PRD OQ-160, item 6). No reply carries free error text: `kexat` turns the code into the fixed text of SA 4.12.

**Code numbers.** SA 4.12 owns the names and texts; this table owns the numbers. They are not exit codes, which are not unique.

| Number | Code | Number | Code |
|---|---|---|---|
| 0 | success | 11 | `invalid_token` |
| 1 | `client_outdated` | 12 | `forbidden_request` |
| 2 | `invalid_request` | 13 | `unscannable_response` |
| 3 | `vault_locked` | 14 | `rate_limited` |
| 4 | `nothing_available` | 15 | `agent_write_limit` |
| 5 | `wrong_place` | 16 | `vault_busy` |
| 6 | `ambiguous_secret` | 17 | `storage_error` |
| 7 | `unsupported` | 18 | `version_conflict` (ADR 0059 item 24) |
| 8 | `handover_not_enabled` | 19 | courier busy (name `courier_busy` recommended in SA 4.12) |
| 9 | `upstream_error` | 20 | reply withheld (name `reply_withheld` recommended in SA 4.12) |
| 10 | `bad_host` | 21 | private-address refusal (name `private_address` recommended in SA 4.12) |
| | | 22 | `owner_channel_busy` (SA 4.1, 4.12) |
| | | 23 | signup match (name `signup_match` recommended in SA 4.12; PRD AC-85) |

A new code takes the next free number, a number is never reused, and a reader that meets an unknown number treats the reply as malformed. Codes that only 0.2 can give (approvals, Touch ID) get numbers with 0.2; `invalid_token` keeps 11, though 0.1 never gives it. Four more names that SA 4.12 recommends for 0.1 take 24 `storage_full`, 25 `import_too_large`, 26 `remote_session` and 27 `clock_error`; 28 is `random_error` (SA 4.12, ADR 0052 amendment of 2026-12-27, Proposed); the free-disk floor answers 17.

### 3. The hello

The hello is the first frame on every connection to `run/agent.sock` and `run/owner.sock`, and appears only once. Before it sends the hello, the client checks the uid of the socket's peer against the core account uid recorded at install and sends nothing if they differ (SA 4.1). Where the client reads that uid from is for the record that owns the check. The core checks the client's uid before it reads.

Request, kind `0x0001`, `op_id` 1. The protocol version is in the header.

| Tag | Field | Type | Rule |
|---|---|---|---|
| `0x0010` | build | `u32` | Required. Build number of the client |
| `0x0011` | client_kind | `u16` | Required. 1 command line, 2 MCP server, 3 `kexat run`, 4 root step, 5 backup copier; any other value is refused with `invalid_request` |
| `0x0012` | session label | 1 to 64 bytes of ASCII 0x20 to 0x7E | Optional |

Reply, kind `0x8001`:

| Tag | Field | Type | Rule |
|---|---|---|---|
| `0x0001` | code | `u16` | 0, or `owner_channel_busy` on `run/owner.sock` |
| `0x0004` to `0x000B` | the fields of the fixed lines | | As in section 2; vault_state is the state of the core |
| `0x0010` | build | `u32` | Build number of the core |
| `0x0012` | peer_pid | `u32` | Only with `owner_channel_busy`: the process id of the live connection's peer |
| `0x0013` | peer_path | 1 to 1,024 bytes | Only with `owner_channel_busy`, and left out when the core could not read it: the executable path of that peer |

Rules:

- The whole hello must arrive within the 2-second pre-admission deadline of SA 4.1. A connection past it is closed without a reply.
- Any other first frame fails step 3 of the decoder order, so it gets a refusal frame with `invalid_request` and a close. A `proto` other than 1, or a build below the peer floor, is refused with `client_outdated` in a refusal frame and a close.
- A second connection to `run/owner.sock` while one is live gets `owner_channel_busy` as its hello reply, with the peer fields and without build, and a close (SA 4.1). The client shows the peer fields as reported, not as proof. With every other code the two peer fields are refused, and build is required.
- `client_kind` and the label are what the client says. They are used for display and the log, grant nothing and refuse nothing beyond their own format. The kinds that a connection may use depend on the socket and the peer's uid, never on `client_kind`.
- A label that breaks the rule is refused with `invalid_request`, not repaired. `kexat` leaves the label out when the name it was given does not conform.
- The hello is answered in every lock state. After it, while the core is not `unlocked`, each request is decoded in full and then answered under the unchanged order of SA 4.4, which gives an agent `vault_locked`. The messages of the backup copier are not agent requests: the core answers them in every state, as the ADR 0059 amendment pending PRD OQ-165 sets. The root steps of `run/owner.sock` that run before unlock are served as their own records set.
- The checks of the hello run in this order: the fields, the peer floor, then the live owner connection. So a build below the floor gets `client_outdated` even while another owner step is connected.
- After a core restart the client connects again, sends a new hello and gets a new session (SA 4.1).

Example, a command-line client of build 42 with the label `demo`: the header is `0000001c 0001 0001 0000000000000001`, and the payload of 28 bytes is `0010 00000004 0000002a`, `0011 00000002 0001`, `0012 00000004 64656d6f`.

### 4. The courier job and its reply

The core opens one connection for each job, and both sides check the peer's uid before any byte (SA 3.14, 4.3.1). The job is the first and only request frame, and there is no hello. The courier answers with one frame, wipes the value and exits. The `op_id` is always 1, since a connection carries one job, and any other value is an error. The courier learns no count of earlier jobs.

**`send`, kind `0x0100`, cap 1 MiB + 128 KiB.** Every field is required unless marked optional. The type and cap of each row are frame rules of the courier's decoder; the last column names each other check of the value and the program that makes it, or says that there is none.

| Tag | Field | Type and cap | Filled from | Checked by |
|---|---|---|---|---|
| `0x0010` | recorded host | ASCII 0x21 to 0x7E, 1 to 253 bytes | The record | Core, the strict host parser when the record is created or imported (`bad_host`, SA 4.5.1) and its length when the record is saved (ADR 0016 amendment of 2026-12-22); courier, equal to `0x0011` byte for byte (SA 3.14) |
| `0x0011` | request host | ASCII 0x21 to 0x7E, 1 to 253 bytes | The agent's request, after the core compared it with the record | Core, equal to the recorded host byte for byte before the job; courier, equal to `0x0010` byte for byte, and the `Host` value rule of the writer (ADR 0057) |
| `0x0012` | port | `u16`, 1 to 65535 | The record | None beyond the frame rules: the core copies the record's port, and the courier dials it |
| `0x0013` | recorded as private | `u8`, 0 or 1 | The record; never the request | Courier, in its private-address check of every resolved address (ADR 0050, SA 4.9.3 step 1) |
| `0x0014` | method | ASCII 0x21 to 0x7E, 1 to 32 bytes | The request | Core, against the method allowlist; courier's writer, an RFC 9110 token (ADR 0057) |
| `0x0015` | path and query | 1 to 8,192 bytes, opaque to the core | The request | Courier's writer: the origin-form and character rules of ADR 0057 and the path grammar of ADR 0059 item 27 |
| `0x0016` | headers | 0 to 32 KiB, opaque to the core | The request | Courier's writer: the form of the field and its limit of 100 lines, each name and value (ADR 0057), the dropped-header list, and no `Range` or `If-Range` (the list below) |
| `0x0017` | injected header name | 1 to 64 bytes | The record | Core, its length of 1 to 64 bytes and valid UTF-8 when the record is saved (ADR 0016 amendment of 2026-12-22), the injected header rule at save under the ADR 0059 amendment of 2026-12-23 on the injected header rule (Proposed), and the frame cap before the job; courier's writer, the injected header rule, the token rule of ADR 0057 and the injected header line of at most 8,192 bytes |
| `0x0018` | injected prefix | 0 to 64 bytes | The record | Core, its length of 0 to 32 bytes and valid UTF-8 when the record is saved (ADR 0016 amendment of 2026-12-22), the injected header rule at save under the ADR 0059 amendment of 2026-12-23 on the injected header rule (Proposed), and the frame cap before the job; courier's writer, the injected header rule, its limit of 32 bytes included, and the injected header line of at most 8,192 bytes |
| `0x0019` | secret value | 1 byte to 64 KiB, secret | The record | Core, at most 64 KiB when the value is saved (ADR 0028), and for an `api_key` at least 8 bytes when it is saved and again before the job (ADR 0020 amendment of 2026-12-22 on the exact forms the scrubber searches for, pending PRD OQ-154); courier's writer, inside the secret buffer: the value rule of ADR 0057 on the prefix followed by the value, and the injected header line of at most 8,192 bytes |
| `0x001A` | body | 0 to 1 MiB, optional | The request | Core, length only; courier, none beyond the frame rules |
| `0x001B` | total time left | `u32`, 1 to 55,000 ms | The core | None beyond the frame rules; the courier keeps it as its total deadline |
| `0x001C` | idle limit | `u32`, 1 to 20,000 ms | The core | None beyond the frame rules; the courier keeps it as its idle deadline |
| `0x001D` | response cap | `u32`, in 0.1 exactly 1 MiB for `send` and exactly 8 KiB for `update_check` | The core | None beyond the frame rules; the courier keeps it as its response cap |

- The scheme is always `https` and has no field, so no job can ask for anything else.
- The headers field is zero or more lines, each `name: value` followed by CRLF, with exactly one space after the colon, at most 100 lines, and nothing after the last CRLF. The courier's writer splits it, and applies the checks of ADR 0057 and ADR 0059 item 27: header names and values, the dropped-header list, the path grammar, and the injected header rule. They include the two refusals of ADR 0057 for every job: an injected header line of more than 8,192 bytes, CRLF included, and an agent header named `Range` or `If-Range`. A failed check is `forbidden_request`, before name resolution, with no detail, so the reply carries no length.
- The secret goes only into the header named by `0x0017`, after the prefix of `0x0018`.
- Before it writes a `send` job, the core checks the recorded header name and prefix against their frame caps: 1 to 64 bytes for the name and 0 to 64 bytes for the prefix. If one is out of range, it writes no job and the call ends as `forbidden_request`, with no detail. The core already checks their lengths when the record is saved, 1 to 64 bytes for the name and 0 to 32 bytes for the prefix, and that they are valid UTF-8 (ADR 0016 amendment of 2026-12-22), so a recorded name or prefix out of range at this point means a fault in the core. The frame caps are transport limits and not part of the injected header rule of SA 4.9.1. The courier's writer checks that rule at send time, its prefix limit of 32 bytes included, with a break of it as `forbidden_request`. Under the ADR 0059 amendment of 2026-12-23 on the injected header rule (Proposed) the core also checks that rule when the record is saved, and the writer's check at send stays the one relied on. A job that still breaks a frame cap means a fault in the core: the courier's decoder answers with the refusal frame, and the agent gets `upstream_error` with reason 8.
- A missing body means that the request has no body. A body of length 0 means an empty body.
- The two hosts must be equal. If they differ, the courier opens no connection and answers with an ordinary reply whose code is `invalid_request`. The core compared them first, so this means a fault in the core: the agent gets `upstream_error` with reason 8.
- Times are the time left when the core writes the job, since the two programs share no deadline value. The core keeps its own deadline and ends the job if the courier does not.
- The response cap is the courier's cap of SA 4.9.1, not the agent's `max_response_bytes`, which the core applies itself after its own scrub (ADR 0057).

**`update_check`, kind `0x0101`, cap 16 KiB.** The job uses the tags above for request host, port, path and query, total time left, idle limit and response cap, and no other field. The core fills host, port and path from the one address compiled into it (PRD PD-71), so the courier holds no destination of its own. The method is always `GET`, there are no agent headers and no secret, and nothing in the job comes from an agent or the vault. The response cap is 8 KiB.

**`send` reply, kind `0x8100`, cap 1 MiB + 128 KiB.** With a code other than 0 it holds only the common fields.

| Tag | Field | Type and cap | Rule |
|---|---|---|---|
| `0x0001` | code | `u16` | 0, `upstream_error`, `unscannable_response`, `forbidden_request`, `invalid_request` (the two hosts differ) or the private-address refusal |
| `0x0002` | detail | `u16` | Required with `upstream_error`, absent otherwise |
| `0x0010` | status | `u16`, 200 to 999, never 206 | Required with code 0 |
| `0x0011` | truncated | `u8`, 0 or 1 | Required with code 0 |
| `0x0012` | scrubbed | `u8`, 0 or 1 | Required with code 0 |
| `0x0013` | redirect location | 1 to 8,192 bytes | Optional, only with a status of 300 to 399 |
| `0x0014` | header name | 1 byte to 64 KiB, repeatable, at most 100 | Optional; same count as `0x0015` |
| `0x0015` | header value | 0 to 64 KiB, repeatable, at most 100 | Optional; all names and values together at most 64 KiB |
| `0x0016` | body | 0 to 1 MiB | Required with code 0 |

**`update_check` reply, kind `0x8101`, cap 16 KiB.** The code is 0, `upstream_error`, `unscannable_response` (a `Content-Encoding` other than identity, ADR 0057), `forbidden_request` (the writer refused the path, which means a fault in the core) or the private-address refusal; `detail` is required with `upstream_error` and absent otherwise; the core treats every code other than 0 as a failed check for updates; with code 0 the body field `0x0016` of at most 8 KiB is required: the raw bytes, which the core treats as hostile (SA 6.23). The reply carries no other field. Only status 200 gives code 0. Any other status, a redirect included, is `upstream_error` with reason 9, and a body over the cap is `upstream_error` with reason 10, never cut.

**Reasons for `upstream_error`:** 1 name resolution, 2 connect, 3 TLS, 4 deadline, 5 closed early, 6 malformed response (a status below 200 that is not a skipped interim response included), 7 response head too large, 8 courier failed, 9 unexpected status, 10 body too large. A `send` reply may carry 1 to 7, and an `update_check` reply 1 to 7, 9 or 10. A courier reply with any other reason, 8 included, did not decode.

The two deadlines end differently. At the idle deadline the courier closes the upstream connection, wipes the value, sends reason 4 and exits. At the total deadline it exits without a reply (ADR 0057), so the core makes reason 4 itself when a job ends without a reply at or after the core's own total deadline. The core accepts only the reply kind of the job it sent, with `op_id` 1, and makes reason 8 for every other end without such a reply that decodes: a crash, a refusal frame, a reply of another kind or with another `op_id`, or a reply that did not decode. This rule is for the courier socket only; what a client makes of a refusal frame is in section 1.

Rules for the reply:

- The caps of the reply apply after the courier's scrub. A marker makes a reply longer only when it replaces fewer than its 8 bytes, which the 8-byte minimum for an API key rules out once the ADR 0020 amendment of 2026-12-22 on the exact forms (Proposed, PRD OQ-154) is accepted. When the courier stops reading a `send` body at its 1 MiB cap, a body of exactly 1 MiB included, it follows the cut rule of ADR 0057 (PRD OQ-112): it scrubs all the bytes it holds, then drops the constant 49,152 bytes of decoded body, without condition and without setting `scrubbed`, and marks the reply `truncated`. The cut below does not rely on that: a body that is over 1 MiB after the scrub is cut to 1 MiB and marked `truncated` too; this is safe because every whole form of the value is already replaced. An `update_check` body is never cut. Headers or a redirect location over their caps give `upstream_error` with reason 7.
- A `send` reply from the server that is a byte range (status 206, or a `Content-Range` header) is refused, as ADR 0057 requires; the code recommended here is `unscannable_response`, because a slice can hold a part of the value that no scrub finds. For `update_check`, a `Content-Range` header with status 200 gives the same code, and status 206 gives reason 9 like any other status.
- The redirect location is scrubbed like a header. The courier never follows it.
- The core decodes the reply as hostile input. It then removes `Set-Cookie` and `Vault-*` headers, scrubs again, headers as the line `name: value`, and only then cuts the body to the agent's `max_response_bytes` (SA 4.3.1, 4.9.4).
- A bad reply ends that job only. It never ends the core.

### 5. Tests that come first

The decoder is on the test-first list of TESTING_STRATEGY section 1. Before the code: a byte vector for each kind of this ADR, one rejecting vector for each rule of the decoder, a field of the wrong length for each integer type among them, each cap tested at the cap and one byte over it, each least length tested at that length and, above zero, one byte under it, a header name of 0 and of 65 bytes and a prefix of 33 bytes, each refused when the record is saved, a header name and a prefix of allowed length that break the injected header rule, each refused when the record is saved under the ADR 0059 amendment of 2026-12-23 on the injected header rule (Proposed), a recorded header name of 0 and of 65 bytes and a recorded prefix of 65 bytes, each given to the core's job builder as a record that did not pass the save check and ending as `forbidden_request` with no job written, a prefix of 33 bytes, handed to the courier in a job that the test builds without the core and refused by the writer with `forbidden_request`, and a fuzz harness for each channel in the 24-hour gate: FZ-09 feeds raw hostile frames to the core's frame decoder on the agent and owner sockets and to the client's decoder of replies, and FZ-14 covers both directions of the courier socket. The rejecting tests of the courier's writer, for each rule that the `send` table and the list below it give the writer, are required before the code by TESTING_STRATEGY section 6.8.

## Consequences and accepted compromises

- One decoder with one table for each kind serves every channel; the table is the only thing that differs.
- The helper frame of SA 4.3 is not changed. 0.1 has no parser helper; whether the helper takes this frame in 0.2 is decided then.
- A client that sends one malformed frame loses its connection. That is meant: a stream that is out of step cannot be trusted to find the next frame.
- Two copies of the host travel in a job so that the courier can compare them. The cost is at most 253 bytes.
- The agent learns only `invalid_request` for a malformed frame, not which rule failed. The exact rule is in the core's own typed error.
- The reply-withheld code that `kexat` makes itself also covers a request that was never sent, because the client cannot tell. PRD PD-82 and the PRD texts that follow it (OQ-175 lists them) word the code as "sent"; the 0.1 text of SA 4.12 says "may have been sent". Whether they take the 0.1 wording is raised as PRD OQ-175, and they stay as they are until it is ruled. The cost is that an agent sometimes checks an outcome that never happened; the other choice, `vault_unavailable`, would not give the code that PD-82 requires after a core restart.
- An agent whose path, headers or response head exceeds a cap cannot make that request through Kexat.
- ADR 0044 still leaves JSON handling and the MCP layer open; `kexat` handles both outside the core.

## Revisit conditions

- F2/S-6 records a real request or reply that exceeds a cap.
- 0.2 adds the app, whose messages are pushed by the core and may carry file descriptors (SA 4.2): this ADR has neither.
- ADR 0057 is rejected, or changes who checks the header lines or how the response is cut.
- A call needs more than one frame for one reply.
- F2/S-1 finds a crash or a hang that comes from the format rather than from a mistake in the code.

## Amendment (2026-12-31): sections 1 to 3 for Kexat 0.0.1

**Status of this amendment: Accepted** 2026-12-31 by the CTO session as an engineering matter (PRD PD-112, PD-186), for Kexat 0.0.1 only (ADR 0059, amendment of 2026-12-31). For 0.1 this ADR stays Proposed as a whole, and so do the amendments of other ADRs that it carries.

**Context.** Kexat 0.0.1 needs a way for `kexat` to talk to `kexatd`. Section 4, on the courier, does not concern it. Sections 1 to 3 rest on open questions in two places, which this amendment settles for 0.0.1 alone.

**Decision.** `kexat` and `kexatd` of 0.0.1 use sections 1 to 3 on `run/agent.sock`, with these additions.

1. **Calls.** 0.0.1 has the hello, six calls of section 2 (`create_secret`, `set_value`, `edit_item`, `delete_item`, `restore_version`, `reveal`) and four new ones. Any other kind is refused like an unknown one.

   | Kind | Call | Request cap | Reply cap |
   |---|---|---|---|
   | `0x0060` | setup | 0 | 4 KiB |
   | `0x0061` | list | 4 KiB | 128 KiB |
   | `0x0062` | stop | 0 | 4 KiB |
   | `0x0063` | versions | 4 KiB | 8 KiB |

   The four numbers belong to 0.0.1. A later version may drop the calls, but it does not use the numbers for anything else. The code comes in two steps, first the calls and fields of the first table in point 2, then those of the second. Between the two steps `kexatd` refuses a field or a call of the second table like an unknown one. The calls for TOTP codes are not in here; they come with an amendment of their own (ADR 0059, amendment of 2026-12-31, item 1).

2. **Fields.** Text is UTF-8 without control characters; `kexatd` checks this after the decoder. A secret field is read straight into the secret buffer. It has the highest tag of its request, so the frame rules (tags, types, lengths and caps) of every other field have been checked by then. The checks of the content, those of the text, the website and the version number, follow when the whole request is there, so a request that they refuse has had its secret in the buffer, which is wiped. An item id has 16 bytes and a version number is a `u64`.

   First step:

   | Call | Direction | Tag | Field | Rule |
   |---|---|---|---|---|
   | `create_secret` | request | `0x0010` | name | Required, 1 to 256 bytes |
   | `create_secret` | request | `0x0011` | username | Required, 0 to 256 bytes |
   | `create_secret` | request | `0x0015` | value, secret | Required, 1 to 1,024 bytes |
   | `create_secret` | reply | `0x0010` | item id | |
   | `reveal` | request | `0x0010` | item id | Required |
   | `reveal` | reply | `0x0010` | value, secret | 1 to 1,024 bytes |
   | list | request | `0x0010` | item id after which the list goes on | Optional |
   | list | reply | `0x0010` | item id | Up to 100 times |
   | list | reply | `0x0011` | name | As often as the item id |
   | list | reply | `0x0012` | username | As often as the item id |
   | list | reply | `0x0013` | more | `u8`, 1 when the list goes on, else 0 |

   Added in the second step:

   | Call | Direction | Tag | Field | Rule |
   |---|---|---|---|---|
   | `create_secret` | request | `0x0012` | kind | Required, `u8`: 1 API key or 3 login, the numbers of ADR 0016. An API key has an empty username and an empty website |
   | `create_secret` | request | `0x0013` | website | Required, 0 to 253 bytes; empty means none |
   | `create_secret` | request | `0x0014` | generate | `u8`, always 1, for a login only |
   | `create_secret` | request | `0x0015` | value, secret | Now optional: either this field or `0x0014` is there |
   | `create_secret` | reply | `0x0011` | version number | |
   | `set_value`, `edit_item`, `delete_item`, `restore_version` | request | `0x0010` | item id | Required |
   | the same four | request | `0x0011` | expected version number | Required. It has to be the current one, otherwise the answer is `version_conflict` |
   | the same four | reply | `0x0010` | current version number after the call | |
   | `set_value` | request | `0x0012` | generate | `u8`, always 1, for a login only |
   | `set_value` | request | `0x0013` | new value, secret | 1 to 1,024 bytes; either this field or `0x0012` is there |
   | `edit_item` | request | `0x0012` | new name | 1 to 256 bytes; at least one of this field and the next is there |
   | `edit_item` | request | `0x0013` | new username | 0 to 256 bytes, for a login only |
   | `restore_version` | request | `0x0012` | number of the version to bring back | Required |
   | `reveal` | request | `0x0011` | version number | Optional; without it the current version is meant |
   | list | request | `0x0011` | deleted | `u8`: 1 lists the deleted records, 0 or no field the others |
   | list | reply | `0x0014` | kind | `u8`, as often as the item id |
   | list | reply | `0x0015` | website | 0 to 253 bytes, as often as the item id |
   | list | reply | `0x0016` | version number | As often as the item id |
   | versions | request | `0x0010` | item id | Required; a deleted record is answered too |
   | versions | request | `0x0011` | version number after which the reply goes on | Optional |
   | versions | reply | `0x0010` | version number | Up to 100 times, rising |
   | versions | reply | `0x0011` | time of the save | `u64`, seconds since 1970 in UTC, as often as the version number |
   | versions | reply | `0x0012` | more | `u8`, 1 when there are further ones, else 0 |

   A request that breaks a rule of these tables gets `invalid_request`, and a website that is no plain host name (ADR 0059, amendment of 2026-12-31, item 5) gets `bad_host`. `reveal` of a deleted record gets `nothing_available`: the record has to be restored first. When the system gives no random bytes, `create_secret` and the calls that save a new version answer `random_error` and save nothing. A generated value is never in a reply of `create_secret` or `set_value`; `reveal` shows it. Setup and stop have no field of their own. These field tables bind 0.0.1 only. The records that own the six calls in 0.1 set theirs.

   **A generated value for a record that exists.** `set_value` of SA 4.5 has no such input, and PRD OQ-84 asks whether an agent may do this without a popup. 0.0.1 has no interface for agents. Here the owner gives the command in the terminal, the new password is the current one at once, and the old one stays as an earlier version. That answers nothing in OQ-84 and changes no text of SA 4.5.

3. **Hello.** The whole hello has to arrive within 2 seconds, as section 3 says. For 0.0.1 this does not wait for PRD OQ-63. The only client kind is 1, and no session label is sent; `kexatd` refuses any other kind and a label. The build numbers of both programs have to be equal, otherwise the answer is `client_outdated`. That is stricter than a peer floor. There is no owner socket, so the rules on a second owner connection do not apply.
4. **Fixed lines.** All eight fields are sent. The vault state is 1, 2 or 6, and the five fields beside the state, its reason and its detail are 0, because 0.0.1 has no backup and no notice. So nothing here depends on PRD OQ-149, OQ-165 or OQ-169.

   | State | When | Reason and detail |
   |---|---|---|
   | 1 uninitialized | The folder has no vault under its final name. The rest of a setup that was cut off, which has a name of its own, may be there | 0, 0 |
   | 2 degraded | Something is there under the final name of a vault, and it does not open | 4 with the detail of the list above: `CURRENT`, the generation, the key file or the database is missing, or the key file fails a check. 5: the database does not open with that key, or it is damaged. 10: the vault has a format that this build does not know. 11: the runtime guard of SQLCipher failed. 13: SQLCipher did not start. 12: any other cause. The detail is 0 for all but reason 4 |
   | 6 unlocked | The vault is open | 0, 0 |

   In state 2 `kexatd` keeps running and answers the hello and stop. It refuses every other call with `vault_locked`, setup included, so a vault that is there is never taken for a missing one and never written over. Stop stays allowed, because otherwise the owner could not end `kexatd` and remove the trial folder. A setup that was cut off leaves no vault, so the state is 1: `kexatd` builds a new vault under another name in the trial folder and gives it its own name as the last step. The next setup removes the unfinished rest by itself: only the folder with that one name, and only if it holds nothing but what a setup makes. For reason 10 the way out is to install the newer build again. For every other reason it is to stop `kexatd`, delete the vault in the trial folder and set up again, which loses everything saved in it; for the owner that is made-up secrets only.

**Security implications.** The frame, its caps and the order of its checks are those of sections 1 to 3; nothing is loosened. The check of the user id keeps other accounts out and nothing else: every program of the owner's account can connect, read every password and API key, and change or delete every record (ADR 0059, amendment of 2026-12-31, item 3). The decoder gets its corpus and its fuzz target with its code. No security claim is added.

**Revisit conditions.** A version after 0.0.1 is to use one of the four new calls.

## Amendment (2027-01-01): the fuzz target of the decoder

**Status of this amendment: Accepted** 2027-01-01 by the maintainers. It changes one sentence of the amendment of 2026-12-31, which asks for the fuzz target of the decoder together with its code.

**Context.** A fuzz target feeds the decoder with random input until something breaks. It needs the package `fuzz/` and with it an outside package, which is not admitted yet. The code of the decoder needs no outside package.

**Decision.** The fuzz target may come after the code of the decoder in `kexat-ipc`. It has to be there before the first real secret goes into a vault. Everything else stays as it was: the corpus, which is the tests with valid, damaged and cut messages, comes with the code; and the fuzz runs of row `SA/S-26`, which covers this decoder, still have to pass before the first real secret (ADR 0059, amendment of 2026-12-30, items 1 and 6).

**Security implications.** Until the target exists, a fault that only random input finds can stay in the decoder unnoticed. Kexat 0.0.1 holds made-up secrets only, so such a fault puts no real one at risk. No limit and no check of the decoder changes, and no security claim is added.

**Revisit conditions.** None: the limit above ends this amendment.

## Amendment (2027-01-01): the code for a second setup

**Status of this amendment: accepted** 2027-01-01 by the CTO session (an engineering matter, PRD PD-112, PD-144). It adds one meaning of a code to the amendment of 2026-12-31 and holds for 0.0.1 only.

**Context.** Setup can be asked for while a vault is open, state 6. The amendment of 2026-12-31 says what setup answers in state 2, but not in state 6.

**Options considered.** A new code number, or `invalid_request` (2), which the table in section 2 has already.

**Decision.** In state 6 setup answers code 2 in its reply, with state 6 beside it, and changes nothing. Setup has no field that could be wrong, so code 2 has this one meaning there, and `kexat` can tell the owner that a vault exists already. The connection stays open. A refusal frame with code 2 keeps its own meaning: the frame broke a rule of the format.

**Security implications.** A vault that is there is never written over. No limit and no check changes, and no security claim is added.

**Revisit conditions.** Setup gets a field, or a version after 0.0.1 keeps the call.

## Amendment (2027-01-01): the first two programs

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It corrects and completes the amendment of 2026-12-31, and holds for 0.0.x only. It takes effect with the merge of the programs `kexat` and `kexatd`.

**Context.** The first `kexatd` answers the hello and setup. Two things changed after the amendment of 2026-12-31: 0.0.x has neither `CURRENT` nor generations (ADR 0016, amendment of 2027-01-01), and a setup can meet an entry that is not from Kexat, for which no code was named.

**Options considered.** For the foreign entry: a code of its own, or `storage_error` (17). Chosen is 17, because only the owner can act on either cause, and one sentence of `kexat` can name both.

**Decision.**

1. **Reason 4.** It means that the key file or the database is missing, or that the key file fails a check. `CURRENT` and the generation fall away as causes; the numbers of the details stay.
2. **Code 17.** Setup answers it when it leaves no working vault and no other code fits. The two likely causes are a write that fails, and an entry `vault.new` that did not come from a setup. When there is no vault after it, `kexat` first advises to free disk space, close other programs and try again. Only if the problem comes back does it advise to move an entry `vault.new` out of the folder of Kexat, which itself leaves that entry alone. Beside state 2 the advice follows the reason (point 7).
3. **Stop.** The programs of this change do not have it yet. `kexatd` refuses it as it refuses every kind it does not know, in state 2 too. The call comes at the latest with the change that starts Kexat again after a restart of the Mac. Until then the owner ends the process `kexatd` or restarts the Mac wherever the amendment of 2026-12-31 says to stop `kexatd`.
4. **State 2 without a vault.** When SQLCipher fails its check or does not start, the state is 2 with reason 11 or 13 whatever the folder holds, an empty one included (ADR 0013, amendments of 2026-12-26, point 2, and of 2026-12-28, point 4). Setup then answers `vault_locked` (3).
5. **Codes and states of the setup reply.** The reply carries the state after the call, and only these pairs exist. `kexatd` sends no other pair, and `kexat` refuses any other one as an invalid value (section 1, step 7).

   | Code | State beside it |
   |---|---|
   | 0, done | 6 |
   | 2, a vault is open | 6 |
   | 3, `vault_locked` | 2 |
   | 17, `storage_error` | 1 when nothing has the name of the vault, else 2. Never 6: after an error `kexatd` opens the folder again, and if a vault opens, the answer is 0 |

   Code 28 is not in use here: `kexat-store` reports missing random bytes as a storage error. When the folder of the vault has gone while `kexatd` runs, the next setup makes a new vault.
6. **Exit codes of `kexatd`.** 1: a reason without a code of its own, such as a failed call of the system. 3: another `kexatd` holds the folder, and `kexat` goes on waiting for that one. 4: the folder, or what lies in the place of the socket, was refused and left as it is. 5: `accept` failed, which is not tried again.
7. **No reason leads to deleting a vault.** The last two sentences of point 4 of the amendment of 2026-12-31 no longer hold: a vault in good order can end in state 2 too. Each way out now starts with a restart of the Mac, and `kexat` says the rest:
   - Reasons 4 and 5: only if the restart did not help, rename the folder of the vault and keep it, then set up an empty one.
   - Reason 10: install a newer Kexat.
   - Reasons 11 and 13: these concern SQLCipher and not the vault. If they come back, install the newest Kexat.
   - Reason 12 and any other: leave the vault where it is. Free disk space, and make sure that only the owner can open the folder.

**Security implications.** One check is added, none is loosened, and no security claim is added. Ending the process loses no finished vault: the rename is the last step of a setup.

**Evidence.** Read on 2027-01-01 in the source of macOS and not shown by a run: `accept` gives `ECONNABORTED` only for the state of the listening socket itself, never because a peer has gone (XNU, commit f6217f891ac0, `bsd/kern/uipc_syscalls.c`, `accept_nocancel`). So a second try would not help.

**Revisit conditions.** `stop` is built.

## Amendment (2027-01-01): the answers to `create_secret` in 0.0.x

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It completes the amendments of 2026-12-31 and of 2027-01-01 on the first two programs, replaces one sentence of the former (point 6), and holds for 0.0.x only. It takes effect with the merge of the command `kexat add`.

**Context.** `create_secret` (kind 0x0013) is the first call that carries a secret. The fields of its first step are settled since 2026-12-31. Open were the answer for a login that exists already, the states that may stand beside each answer, and what `kexat` may say when nobody can tell whether the login was saved.

**Options considered.**

- For a login that exists: `invalid_request` (2), or a code of its own. Chosen is the new code, because the owner can do something else about it than about a wrong entry, and because a command repeated with the same password then does no harm (point 5).
- For missing random bytes: `random_error` (28), or `storage_error` (17), which setup uses for them already. Chosen is 17, because `kexat-store` reports both causes as one error, and because "not known" is never wrong there, only less exact.

**Decision.**

1. **Code 29, `login_exists`.** It is the next free number. A login with the same name and the same username is in the vault (ADR 0059, amendment of 2027-01-01 on saved logins, point 1). Nothing was saved, and the saved login was not changed. The code says nothing about the password: the saved one can be another than the one in the request.
2. **No open vault.** `create_secret` answers `vault_locked` (3) in state 1 too, when no vault exists. By section 3 the request is decoded first and then refused with this code, so a name that `kexatd` would refuse gets code 3 as well while no vault is open.
3. **Codes and states of the reply.** The reply carries the state after the call, and only these pairs exist. `kexatd` sends no other pair, and `kexat` refuses any other one as an invalid value (section 1, step 7).

   | Code | State beside it |
   |---|---|
   | 0, saved | 6 |
   | 2, `invalid_request`: `kexatd` refuses the name or the username | 6 |
   | 3, `vault_locked` | 1 or 2 |
   | 17, `storage_error` | 6, 2 or 1 |
   | 29, `login_exists` | 6 |

   An error that shows a damaged vault gets code 3 with state 2 and not code 17: that save did not take place.
4. **Code 17.** Here it means that nobody knows whether the login was saved. `kexatd` answers it in two cases. In the first, the store reports a storage error, which can come from the commit itself. In the second, the vault is no longer in its place, because somebody has deleted, moved or replaced its folder, its key file or its database while it was open. SQLite goes on writing into the file that it has open, and the key is in memory, so a commit alone does not show that the next start finds the login and can open it. So `kexatd` notes the device and the number of all three before it opens the vault, and the time of the last write to the key file, because it does not keep that file open. It compares them before the save and again after it, and answers code 0 only when both looks find the same. When the first look finds something else, nothing is written. A link in the place of the folder or of a file counts as itself and not as what it leads to. Not noticed here is a database that somebody overwrites in place, under the same number; that shows only if SQLCipher finds a page that does not pass its check. `kexatd` does not look at the write-ahead log `vault.db-wal` either (see Consequences). In both cases it then opens the folder again, and the state beside the code is what it finds: 6, 2, or 1 when nothing has the name of the vault.
5. **A lost answer.** When the request may have been sent and no valid answer comes back, `kexat` does not know more than with code 17 and says so. It makes no second try by itself. The owner can repeat the command without harm, but only with the same password: a login that was saved after all gives code 29, and nothing is written over. Somebody who makes a new password for each try, a script for example, can end with a wrong one. The first try was saved, the second gives code 29 and exit code 3, and the vault holds the first password, not the last one. This is more exact than `vault_unavailable` in "The client's side" of section 1, which says nothing about the save. A refusal frame means that nothing was saved, but `kexat` gives the same message for it: it only comes when one of the two programs breaks the format, and "not known" is then the careful answer.
6. **Code 28 is not used.** The sentence of the amendment of 2026-12-31 by which `create_secret` answers `random_error` does not hold in 0.0.x. Missing random bytes give code 17, as in setup. For 0.1 the code stays as it is.
7. **Exit codes of `kexat add`.**

   | Exit code | Meaning |
   |---|---|
   | 0 | Saved |
   | 1 | Nothing was saved, for a reason without a code of its own here |
   | 2 | The command was wrong, it has to ask and there is no terminal, or `--password-stdin` was given and the standard input is a terminal, which would show the password; nothing was saved |
   | 3 | The login exists already, perhaps with another password (point 5); nothing was saved |
   | 4 | Not known whether the login was saved (points 4 and 5) |

   `kexat setup` keeps its own. The exit codes of SA 4.12 belong to 0.1.

**Security implications.** Code 29 tells whoever may connect that a login with this name and username is saved. In 0.0.x every program of the owner's account may connect, there are no guard levels and no record that has to stay unnoticed, and the vault holds made-up secrets only. 0.1 settles on its own what a create may reveal (PRD PD-10). No limit and no check is loosened, and no security claim is added.

**Consequences.** After code 17 the owner may have to repeat a command that had already worked. When the vault is deleted right after the second look of point 4, the owner has been told that the login is saved, and it is gone with the vault.

A login that was answered with code 0 can also be lost without the vault. Three things have to come together. First, somebody deletes `vault.db-wal` while the vault is open; SQLite goes on writing into the deleted file. Second, the emptying of the log right after the commit ends before all pages of the login are in the database file, because another process has been reading an older state of the database for longer than the 200 ms that SQLite waits, or because the disk is full or fails. The store ignores this error, since the login is normally still in the log. Third, no later save empties the log before `kexatd` ends or closes the vault, which moves nothing. The next open then does not find the login. When the emptying works, the deleted log does no harm, because SQLite still has it open and copies from it. This is a stated limit of 0.0.x, and no code deals with it.

**Revisit conditions.** A list command can show what is saved; a second program than `kexat` sends the request; `kexat-store` reports missing random bytes as an error of their own.

## Amendment (2027-01-01): the answers to the list in 0.0.1

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It completes the amendment of 2026-12-31, which holds the kind (0x0061), the fields and the caps of this call, and it holds for 0.0.1 only.

**Context.** Two things were open: which code may stand beside which state in the reply, and what each side does with a part of the list that makes no sense.

**Decision.**

1. **Codes and states of the reply.** Only these pairs exist, with the state after the call. `kexatd` sends no other pair, and `kexat` refuses any other one as an invalid value.

   | Code | State beside it |
   |---|---|
   | 0, a part of the list | 6 |
   | 3, `vault_locked` | 1 or 2 |
   | 17, `storage_error` | 1, 2 or 6 |

   Code 3 with state 2 is also the answer when the list finds a page or a login that does not pass its check. `kexatd` then closes the vault, as after a save that finds one. Code 17 means that a read failed, that the vault is not in its place before or after the read, or that the part would be from another open of the vault than the parts before it (point 2).
2. **Parts.** The ids in a part rise, and the first one is higher than the id in the request. A part that says that more follows has at least one login. `kexat` refuses every other part as an invalid value, so it never asks twice from the same place. It asks for at most 1,000 parts, which is 100,000 logins, so that a program in the place of `kexatd` cannot fill its memory. The id in a request can be any 16 bytes, and no login needs to have it. All parts that one connection asks for, from a request without an id up to the next such request, come from one open of the vault. When `kexatd` has closed that vault in between and opened it again, or another one in its place, it answers the next part with code 17, and `kexat` shows no list.
3. **All or nothing.** After an error, a missing reply or an invalid one, `kexat` shows none of the logins that it has received.

**Consequences.** A login that is saved between two parts is missing from that list when its id, which is random, comes before the place that the list has reached. No login is there twice. A vault with more than 100,000 logins cannot be listed; long before that, a save takes too long, because it opens every login.

**Revisit conditions.** The list of 0.1, with its further fields and its deleted records.

## Amendment (2027-01-01): the master password in the messages of 0.0.1

**Status of this amendment.** That setup, `create_secret` and the list each carry the master password, and that `kexatd` closes the vault after each of them, is **accepted** 2027-01-01 by the maintainers' decision of 2027-01-01, recorded on ticket #744 (PRD PD-188). Everything else here is an engineering matter and **Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It holds for 0.0.1 and the builds that correct it, and takes effect with the merge of the code that asks for the password. It replaces what point 12 names.

**Context.** Until now `kexatd` opened the vault at its start and kept it open. The bytes of the new key file and the order of its checks are in ADR 0008, "the key file under a master password"; the parameters of Argon2id are in ADR 0045, "Argon2id for the master password".

**Options considered.**

- A call of its own that hands over the password once for each connection: not chosen, because `kexatd` would have to keep the password or the open vault between two requests.
- For the parts of a list, to keep only the vault id of the first part, or what the looks of `create_secret` compare already. Chosen is the second: it needs no new kind of check, and it also notices an older copy of the same vault, which has the same id.
- For the state of a vault that is there and not open: 6 as before, or 3. Chosen is 3, `locked`, because it is true.

**Decision.**

1. **The password.** The rules are here and nowhere else. It has 15 to 128 characters, each one byte from 0x20 to 0x7E. It is used as typed: nothing is cut off, added or changed, spaces at either end included. There is no rule on which characters it mixes and no rating, and it is not compared with a list of common passwords: that gap is closed before the first real secret. Other characters are refused because one letter can have several byte forms in Unicode, and a password typed in another form would not open the vault again, for which 0.0.1 has no way out. At setup `kexat` shows one line before it asks, "Choose several random words that you use nowhere else, 15 to 128 characters in all: if you forget them, the vault is lost.", and asks twice. `kexat` checks the characters and the length of each entry and sends nothing when one breaks a rule; it does not compare the two. `kexatd` checks the characters and the length again, as frame rules, so a break gets a refusal frame with code 2 and a close. Only `kexatd` compares the two entries (point 6). Each command asks for it once more, and after a wrong one it ends and does not ask again.

2. **The field.**

   | Call | Tag | Field | Rule |
   |---|---|---|---|
   | setup, `0x0060` | `0x0020` | master password, secret | Required, ASCII 0x20 to 0x7E, 15 to 128 bytes |
   | setup | `0x0021` | the second entry of the master password, secret | The same |
   | `create_secret`, `0x0013` | `0x0020` | master password, secret | The same |
   | list, `0x0061` | `0x0020` | master password, secret | The same |

   The request cap of setup is 512 B instead of 0. The other caps stay. The replies get no new field. Every further call of 0.0.1 that needs the vault uses this tag for the password too, and no other field of a request gets this number.

3. **Two secrets in one request.** The rule that a secret field has the highest tag now reads: in a request every secret field has a higher tag than every field that is not secret, and the master password comes after every other secret. So in `create_secret` the value (`0x0015`) comes first and the password (`0x0020`) after it, each straight into a secret buffer of its own. When a frame rule fails at the password, the value is in its buffer already; both buffers are wiped. In setup each entry has a buffer of its own too. `kexatd` wipes every secret of a request before it sends the answer.

4. **Look and open.** `kexatd` keeps no state of the vault between two requests, except that a failed check or start of SQLCipher is final for the process (ADR 0013). For every hello and every request it takes a **look**, which needs neither the password nor a key. The first line that applies gives the state:

   | The look finds | State, reason, detail |
   |---|---|
   | SQLCipher failed its check, or did not start | 2, 11 or 13, 0 |
   | Nothing has the name of the vault | 1, 0, 0 |
   | The system refuses to say what is there, or the folder fails its checks | 2, 12, 0 |
   | The key file is missing | 2, 4, 0 |
   | The key file fails a check before Argon2id | 2, 4, 1 to 11; a key file of version 1 gives 9 |
   | The database is missing | 2, 4, 0 |
   | The database or a file of SQLite beside it fails the checks for private files | 2, 12, 0 |
   | A rollback journal lies beside the database | 2, 5, 0 |
   | None of these | 3, 0, 0 |

   State 3 means that a vault is there and closed. It does not mean that it is in good order, and in 0.0.1 it refuses no request by itself, unlike section 3. State 6 is no longer sent, and both sides refuse it, as they refuse 4 and 5.

   The **open** comes only after a look with state 3. It runs Argon2id and opens the key file, then the database, compares the two vault ids and checks the database. Only the open can find these: code 30 (point 5); reason 5, the database does not open with the right key or is damaged; reason 10, an unknown format of the database; reason 4 with detail 12, two different vault ids; and reason 12, the system refused a step, the memory for Argon2id included. Reasons found by the open go into the reply to that request only. The next hello takes a look and can say 3 again. When something changes between the look and the open, so that a check of the look fails only now, the result counts as that of the look.

5. **Code 30, `key_not_opened`.** It is the next free number. The encrypted key in the key file did not open: the password is wrong, or the key file is damaged. Nobody can tell which, so there is one code and one message. Nothing was read from the database and nothing was changed. `kexatd` counts no wrong tries and sets no pause, since whoever can connect can also copy the key file and try there.

   **Code 31, `entries_differ`.** The two entries of setup are not the same. It comes before Argon2id and before anything is written, and it has nothing to do with a vault that is there.

6. **Setup.** Its codes, with the state after the call:

   | Code | When | State |
   |---|---|---|
   | 0 | The vault is made | 3 |
   | 2, `invalid_request`, in a reply | A vault is there that this setup did not make. Nothing was changed | 3 |
   | 3, `vault_locked` | The look before the setup, or the one after it found the name taken at its last step, gave state 2; or SQLCipher failed | 2 |
   | 17, `storage_error` | Any other error that left no working vault | 1 or 2 |
   | 31, `entries_differ` | The two entries differ. Nothing was written | 1 |

   When the look gives 3 or 2, setup answers 2 or 3 at once. When it gives 1, `kexatd` compares the two entries in constant time with `ct_eq` of `subtle` (ADR 0045, "Argon2id for the master password"), and only then runs Argon2id or writes anything. The comparison can show that the lengths differ, and nothing else. When the name of the vault is taken at the last step, a new look decides between 2 and 3 in the same way, and if it gives 1, the answer is 17. After any other error `kexatd` looks again. State 1 or 2 gives code 17. With state 3 it opens the vault with the password of the request: if it opens, the answer is 0; with a key that does not open, 2; with any other error, 17 beside state 2 and the reason.

7. **`create_secret` and the list.** Both work in this order: look, the text rules of the name and the username (`create_secret` only), note of the place, open, the call between its two looks at the place, close, answer. The place is what point 4 of the amendment on `create_secret` names: the device and the number of the folder, the key file and the database, and the time of the last write to the key file. It is noted before the key file is read, compared right before the save or the read and again after it. A place that cannot be noted counts as another place, also when the vault went away after the look. From the note on, a change that the open finds counts as point 4 says, as a result of the look.

   | Code | `create_secret`: when | List: when | State |
   |---|---|---|---|
   | 0 | Saved | A part of the list | 3 |
   | 2 | `kexatd` refuses the name or the username; nothing was saved | Not used | 3 |
   | 3 | The look gave 1 or 2, or the open, or a page or login that fails its check, gave 2; nothing was saved | The same | 1 or 2 |
   | 17 | Not known whether it was saved: a storage error after the open, or another place | A read failed, or another place, also than in the first part, or a request with an id while no place is kept (point 8) | 1, 2 or 3, from a new look |
   | 29 | The login exists already; nothing was saved | Not used | 3 |
   | 30 | The key did not open; nothing was saved | The key did not open | 3 |

   These two tables hold all pairs. `kexatd` sends no other pair, and `kexat` refuses any other one as an invalid value.

8. **The parts of a list.** Every request for a part carries the password, and `kexatd` opens and closes the vault for it. `kexatd` keeps for the connection only one place: the one that it noted for a first part, which is a request without an id, and only once that part is answered with code 0. The next request without an id forgets it before anything else, and so does every answer to a list request with a code other than 0. So after code 3, 17 or 30 that list is over, and only a request without an id starts a new one. A request with an id starts with the look, as every request does, and state 1 or 2 gives code 3. With state 3, when no place is kept or the place noted now is another one, the answer is code 17 with the state from a new look: the password is not tried, Argon2id does not run, nothing is read from the database, and the connection stays open. `kexat` then shows no list. Another request between two parts neither sets nor clears the kept place: a save leaves the place as it is, so the list goes on, and a login saved meanwhile can be missing from it, as the amendment on the list says; a setup that changes nothing does no harm, and one that makes a new vault leaves another place, so the next part gets code 17. `kexat` keeps the password in its secret buffer until the last part is there. The price is one run of Argon2id and one check of the whole database for every 100 logins.

9. **The input.** What ADR 0045, amendment on the input of a password, says in points 1, 2 and 3 on core dumps, on the order and on arguments and the environment holds for the master password in all three commands, with one difference: it comes only from the terminal, with the echo off, never from standard input. The order is:
   1. Open the terminal. Without one the command ends with exit code 2, before it starts or asks `kexatd`.
   2. Forbid core dumps, connect, and start `kexatd` if need be. Only then make a secret buffer.
   3. Take the state from the hello. A state with which the command cannot go on ends it here, before anything is typed: 1 and 2 for add and list, 2 and 3 for setup.
   4. Read the name, the username and the password of the login, from the terminal or with `--password-stdin` to the end of standard input.
   5. Ask for the master password, last, so that it is in memory for the shortest time, and send the request.

   So `--password-stdin` still hands over the password of the login, but the master password is asked for at the terminal, and `kexat` offers a script no other way to hand it over. The questions are exactly these, each written by the call that has switched the echo off, with one space at the end and no line end:

   | When | Text |
   |---|---|
   | Setup, first entry; add and list | `Master password (not shown): ` |
   | Setup, second entry | `Master password again (not shown): ` |

   No other output of `kexat` holds one of these two texts.

   Without a terminal all three commands print: "Kexat asks for the master password in a terminal on macOS and has none here, so nothing was done: open a Terminal window and run the command there." The earlier advice to use `--password-stdin` in that case is gone.

10. **Time.** No deadline changes. `kexat` waits at most 10 seconds for a reply (SA 4.1), from the start of its request; the time that a person needs to type falls between the hello and the request, where section 1 sets no limit. All work on the vault stays on its one thread, a look included. So Argon2id runs once at a time and its memory is needed once, and every other request and hello waits. Setup runs it twice, for the seal and for the proof that the new file opens, and a third time only after an error. `create_secret` and a part of the list run it once, if they get as far as the open; a request that the look, a refused text or point 8 ends before runs none. With many requests at once the last ones can pass the 10 seconds, which then ends as before: not known whether the login was saved, or no list. The code of ticket #744 measures one run in the release build on a hosted Mac. If it takes more than 1 second, this point is decided anew before that code merges.

11. **What `kexat` says, and exit codes.** No exit code is new: codes 30 and 31 and a master password that breaks point 1 give 1, and a missing terminal gives 2, in all three commands. Nothing is deleted in any case, and after the rename no restart is needed, because `kexatd` holds no vault.

    | Case | Sentence |
    |---|---|
    | Setup: an entry that breaks point 1 | "A master password has 15 to 128 characters, and each one is an English letter without an accent, a digit, a space or a common sign such as ! or -. An entry did not keep to this, so no vault was made: run kexat setup again." |
    | Add and list: an entry that breaks point 1 | "A master password has 15 to 128 characters, and each one is an English letter without an accent, a digit, a space or a common sign such as ! or -. What was typed did not keep to this, so nothing was sent and nothing was changed: run the command again." |
    | Code 30, a forgotten password included | "The vault did not open, and nothing was changed: the master password is wrong or the file vault.key is damaged, and Kexat cannot tell which. Run the command again. Nobody can open a vault without its password, so if you have forgotten it, rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup to start with an empty vault." |
    | Code 31 | "The two entries of the master password are not the same, so no vault was made: run kexat setup again." |
    | State 2, reason 4, detail 9, an old or unknown key file | "This Kexat does not open the key file of your vault: if a newer Kexat made the vault, install the newest Kexat. If it comes from a build without a master password, no Kexat opens it any more: rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup to start with an empty vault." |
    | State 2, reason 4 with any other detail, or 5: a key file whose damage shows without the password, or a damaged database | The sentence for a damaged vault as it is |
    | Setup, code 2 or state 3 | "You have a vault already, so nothing was changed: if you have forgotten its master password, rename the folder vault in ~/Library/Application Support/kexat to vault-old, keep it, and run kexat setup again." |
    | The answer to setup was lost, and a new hello says 3 | "The answer to this setup was lost, but there is a vault: run kexat list to see whether your master password opens it." |

    An entry breaks point 1 when it is too short, empty included, too long, also for the terminal, or holds any other character. The sentence is the same for each of these, and no output holds the entry, its length or the character. Every other case, with exit code 1, 2, 3 or 4, keeps the sentence and the exit code that `kexat` has for it today: setup with code 3 or 17, or with a lost answer and a new hello that says 1 or 2 or does not come; `create_secret` with code 2, 3, 17 or 29 or a lost answer; the list with code 3 or 17 or a lost answer; and input that cannot be read or is stopped. Code 17 to a request with an id while no place is kept is the sentence for a list that did not arrive whole.

12. **What this replaces.** In the amendment of 2026-12-31: the cap 0 of setup, the sentence on the highest tag, "Setup and stop have no field of their own" for setup, and row 6 of the table in point 4 with the sentence that only 1, 2 and 6 are sent. In the one on a second setup: its decision. In the one on the first two programs: of point 5 the table and the sentence after it about opening the folder again, and of point 7 the restart as the first step, but only for state 2, reason 4 with detail 9, where a restart cannot help. In the one on `create_secret`: point 2, the table of point 3, and in point 4 the sentences by which the place is noted only at the one open and the folder is opened again. In the one on the list: the table and the paragraph below it in point 1, and in point 2 the two sentences on one open of the vault. Everything else in them stays, for example that no reason leads to deleting a vault, and what a lost answer means.

**Security implications.** The frame, the peer check and every deadline stay as they are, and no check is loosened. The peer check knows only the user id: another program of the owner's account can take the place of `kexat` or `kexatd` and catch the password. Code 30 tells whoever may connect whether a password is right, at the speed of Argon2id; a copy of the key file tells the same, so a weak password can be guessed. Such a program can also keep `kexatd` busy with requests. Up to 32 connections can each have a password in a secret buffer while they wait. No security claim is added.

**Consequences.** Every command takes as long as its runs of Argon2id. A login that was answered with code 0 can still be lost in the way that the amendment on `create_secret` describes. Its third condition, that no later save empties the log before the vault closes, is now always met, because the vault closes right after the save; the first, a log deleted while the vault is open, has only the time of one request.

**Evidence.** VERIFIED 2027-01-01 by reading the repository: the limit of 10 seconds (SA 4.1), the order of the checks of a folder (`crates/kexat-store/src/folder.rs`), and that the length, the magic and the version of a key file are checked in the order that gives a file of version 1 detail 9 (`crates/kexat-files/src/key_file.rs`). UNVERIFIED: the time of one run of Argon2id on a Mac.

**Revisit conditions.** One run takes more than 1 second; a way in without the password, such as Touch ID; a command that changes the password; a call of 0.0.1 needs more than one request besides the list.

## Amendment (2027-01-02): `reveal` in 0.0.1

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. Its point 7 follows from what the maintainers decided on 2027-01-02 on ticket #667, and is accepted with that decision. It holds for 0.0.1 and the builds that correct it, and takes effect with the merge of the command `kexat get`. What the command shows is in ADR 0059, "what `kexat get` shows".

**Context.** The amendment of 2026-12-31 lets `reveal` (`0x0018`) name a login by its item id. A person knows the name, not the id. And since each request now opens the vault by itself, a list that finds the id and a `reveal` after it would run Argon2id at least twice.

**Options considered.**

- The list first, then `reveal` with the id: not chosen. It costs a run of Argon2id and a check of the database more for every part of the list, and it hands every name and username to `kexat`.
- `reveal` with the name, and with the username where one is needed: chosen. It is one request with one open, and no build that uses the old fields has been published.

**Decision.**

1. **Fields.** These replace the three rows on `reveal` in the two tables of the amendment of 2026-12-31. The tags are those of `create_secret`, and the caps of section 2 stay.

   | Direction | Tag | Field | Rule |
   |---|---|---|---|
   | request | `0x0010` | name | Required, 1 to 256 bytes |
   | request | `0x0011` | username | Optional, 0 to 256 bytes. Empty means the login without a username; no field means any username |
   | request | `0x0020` | master password, secret | Required, as in the amendment on the master password, point 2 |
   | reply, code 0 | `0x0011` | username | Required, 0 to 256 bytes, empty for none |
   | reply, code 0 | `0x0015` | password, secret | Required, 1 to 1,024 bytes |
   | reply, code 6 | `0x0011` | username | 2 to 100 times, or not at all when more than 100 logins have the name. Each as above |

   A username in a reply has to be UTF-8, otherwise `kexat` refuses the reply as an invalid value. With every other code the reply has only the common fields. Section 2 leaves a reply with more fields to codes outside the PD-10 set. For this call code 6 is outside it: it hides no cause, and the usernames go only to a caller who has given the master password.

2. **What matches.** The name has to be equal byte for byte, and so does the username if the request has one (ADR 0059, "saved logins in 0.0.x", point 1). For this call `kexatd` does not check whether the two are texts that a login can have: one that no login can have matches none. So a reply has no code 2. This replaces, for `reveal` only, the check of the text and the code for it in point 2 of the amendment of 2026-12-31. A frame that breaks the rules of section 1 or of the table above is handled as in every other call.

3. **The work.** It goes as in point 7 of the amendment on the master password: look, note of the place, open, the search between two looks at the place, close, answer. The search opens one login after the other, each in a secret buffer that is wiped before the next one. With a username in the request it ends at the match, because no second login can have both. Without one it goes on to the last login, or to the 101st match. The password of the first match is copied into a secret buffer of its own, and that copy is wiped as soon as a second login matches. `kexatd` has closed the vault, and wiped its keys and the master password, before it answers; the copy of the password is wiped after the reply is written.

4. **Codes and states.** These pairs are all there are. `kexatd` sends no other one, and `kexat` refuses any other one as an invalid value.

   | Code | When | State |
   |---|---|---|
   | 0 | One login matches | 3 |
   | 3, `vault_locked` | The look gave 1 or 2, or the open, or a page or login that fails its check, gave 2 | 1 or 2 |
   | 4, `nothing_available` | No login matches | 3 |
   | 6, `ambiguous_secret` | The request has no username, and several logins have the name | 3 |
   | 17, `storage_error` | A read failed, the system gave no memory for a secret, or the vault is in another place | 1, 2 or 3, from a new look |
   | 30, `key_not_opened` | The key did not open | 3 |

   A login that matches and has no password counts as one that fails its check, and so does the one login to show when its password is longer than the field takes. No build of 0.0.1 saves either.

   One case gets no reply: a username that the reply would carry is longer than 256 bytes. No reply has room for it, so `kexatd` sends nothing and ends the connection, and `kexat` says that the login did not arrive whole. No build of 0.0.1 saves such a username.

5. **A damaged login.** The list reads every login and refuses at the first damaged one. `reveal` refuses in the same way when it meets one. With a username it can find its login before it gets to the damaged one, and then it answers with code 0. Both are right: the login that it shows has passed its own check. To read on would open logins that the request does not need, and would keep back a login that is whole.

6. **Calls that change or delete.** Their master password is settled by point 2 of the amendment on the master password. Nothing else about them is decided here.

7. **A question in a saved text.** Point 9 of the amendment on the master password says that `kexat` writes the text of its two questions nowhere else. The line with the password of `kexat get` is an exception, because the password is shown as it was saved (ADR 0059, "what `kexat get` shows", point 3). So a program that waits for a question must not take one from the output that follows its answer to `kexat get`. That command asks one question, before it shows anything. A name or username that holds a question by itself is still changed, as point 9 asks. But each of them is looked at alone: a name and the username beside it can show a question together, in `kexat list` too. This limit is accepted, because whoever saves a login chooses both texts. So for saved texts point 9 reaches no further than one name or one username.

**Security implications.** Until now no reply carried a secret. Whoever may connect and knows the master password can get a saved password, as ADR 0059, amendment of 2026-12-31, item 3 and "a master password in 0.0.1", point 4 say. The codes 4 and 6 come only after the key has opened. One rule is loosened: by point 7 a saved password, or a name and a username together, can put the text of a question on the screen. A person or a program that takes it for a real one could type the master password where it does not belong. No security claim is added.

**Consequences.** A name that fits several logins needs a second command, and with it a second run of Argon2id. An earlier version of a login cannot be asked for; the change that saves versions has to add the field.

**Evidence.** VERIFIED 2027-01-02 by reading the repository: codes 4 and 6 and the caps (section 2), and that a login is found only by opening it, because the table has no column for the name (ADR 0059, "saved logins in 0.0.x", point 2).

**Revisit conditions.** Versions or deleted records come to 0.0.1; a record of another kind than a login is saved.

## Amendment (2027-01-02): `set_value` and `delete_item` in 0.0.1

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It holds for 0.0.1 and the builds that correct it, and takes effect with the merge of the commands `kexat change` and `kexat delete`. What the commands do and say is in ADR 0059, "`kexat change` and `kexat delete`".

**Context.** The amendment of 2026-12-31 lets both calls name a record by its item id and carry the version number that the caller has seen. In 0.0.1 a person names a login by its name and username, and no earlier version is kept (PRD PD-189).

**Options considered.**

- `reveal` or the list first, then the change by item id: not chosen. It needs a second run of Argon2id, another change could come between the two requests, and `kexat` would receive a password that it does not need.
- One request that names the login as `reveal` does: chosen. The search and the change are one step in the database.
- A version number in the request: not chosen for 0.0.1. It protects a caller who has read a record and writes it back changed. Here the caller has read nothing, and the new password replaces whichever one is there.

**Decision.**

1. **Fields.** For these two calls the following rows replace those of the amendment of 2026-12-31. `edit_item` and `restore_version` are not built for 0.0.1, and their rows stay.

   | Call | Direction | Tag | Field | Rule |
   |---|---|---|---|---|
   | both | request | `0x0010` | name | Required, 1 to 256 bytes |
   | both | request | `0x0011` | username | Optional, 0 to 256 bytes. Empty means the login without a username; what no field means is in point 2 |
   | `set_value` | request | `0x0015` | new password, first entry, secret | Required, 1 to 1,024 bytes |
   | `set_value` | request | `0x0016` | new password, second entry, secret | Required, 1 to 1,024 bytes |
   | both | request | `0x0020` | master password, secret | Required, as in the amendment on the master password, point 2 |
   | both | reply, code 6 | `0x0011` | username | 1 to 100 times, or not at all when more than 100 logins have the name. Each 0 to 256 bytes, empty for none |

   With every other code, 0 included, the reply has only the common fields. A username in a reply has to be UTF-8, as for `reveal`. The caps of the two requests stay. The cap of both replies goes from 4 KiB to 128 KiB, because 100 usernames do not fit in 4 KiB. As for `reveal`, code 6 is outside the PD-10 set here. The field "generate" of `set_value` is not in this build, which refuses it like every unknown field. Each of the three secrets of `set_value` is read into a locked buffer of its own.

2. **Which login.** Name and username have to be equal byte for byte to those of one saved login. Without a username in the request, the name has to belong to one login only, and that login has to have no username. In every other case with a saved name the answer is code 6 with the usernames that the name has, also when there is only one, and also when the request has a username that none of them has. That is stricter than `reveal`, where a name alone is enough for the only login that has it: a wrong guess there shows a password, and here it destroys one. For a name that no login has, and for a name or username that is not UTF-8, which no login can have, the answer is code 4, so there is no code 2.

3. **The work.** For `set_value`, `kexatd` first compares the two entries of the new password in constant time (ADR 0045, "the passwords and the search of `kexat change` and `kexat delete`", point 2). When they differ, it only looks at the vault and answers: the master password is not tried, the vault is not opened and nothing is written. Otherwise, and for `delete_item` always, it goes as in point 7 of the amendment on the master password: look, note of the place, open, the call between two looks at the place, close, answer. The call is one transaction that holds the right to write from its start. It searches with the comparison that `reveal` uses and then changes or deletes the row with the item id that it has found. With a username in the request the search ends at the login that has both, and however many others have the name, it goes on until then or to the last login. Without a username it ends at the 101st login with the name, because the answer is then code 6 without usernames, whatever follows. When the change or the delete does not touch exactly one row, the transaction is taken back and the answer is that of a login that fails its check. `set_value` keeps the item id, draws a new random version id, and seals the name, the username and the new password again with a new random nonce. The format of the database and of the sealed bytes does not change. A new password that is equal to the old one is saved like any other. `kexatd` wipes both entries of the new password before it answers.

4. **Codes and states.** These pairs are all there are. `kexatd` sends no other one, and `kexat` refuses any other one as an invalid value.

   | Code | When | State |
   |---|---|---|
   | 0 | The login is changed or deleted | 3 |
   | 3, `vault_locked` | The look gave 1 or 2, or the open, or a page or login that fails its check, gave 2. Nothing was changed | 1 or 2 |
   | 4, `nothing_available` | No login has the name, or no login can have what the request names | 3 |
   | 6, `ambiguous_secret` | The name has saved logins, and the request does not name one login by the rule of point 2 | 3 |
   | 17, `storage_error` | A step of the system or the database failed, or the vault is in another place. Nobody knows whether the change was made | 1, 2 or 3, from a new look |
   | 30, `key_not_opened` | The key did not open | 3 |
   | 31, `entries_differ` | Only for `set_value`: the two entries of the new password differ. Nothing was changed | 3 |

   When the entries differ and the look gives 1 or 2, the answer is code 3. `kexatd` does not tell an error before the write from one after it, so code 17 always means "not known". A username over 256 bytes gets no reply, as for `reveal`. No build of 0.0.1 saves one.

5. **A damaged login.** The search refuses at a damaged login when it meets one, as `reveal` does, and then nothing is changed. With a username it can find its login before the damaged one. Then the change is made, and the damaged login stays as it was. Without a username it can end at the 101st login with the name before it gets to the damaged one. Then the answer is code 6, and nothing is changed.

**Security implications.** The two calls destroy data for whoever may connect and knows the master password. Codes 4 and 6 come only after the key has opened. Code 31 comes without the master password being tried, and says only whether two values that came in the same request are equal. No check is loosened, and no security claim is added.

**Consequences.** Two changes of the same login one after the other both succeed, and the later one stays. 0.0.2, which is to keep earlier versions, settles how a request names one.

**Evidence.** VERIFIED 2027-01-02 by reading the repository: the caps and codes (section 2), and that one process at a time writes to the database and one thread of it does the work. 100 usernames of 256 bytes, each with the header of its field, are over 25,600 bytes and under 128 KiB.

**Revisit conditions.** Earlier versions or deleted logins are kept; a name or username can be changed; a record of another kind than a login is saved.
