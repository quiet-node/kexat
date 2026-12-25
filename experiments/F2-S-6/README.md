# F2/S-6: the courier's HTTP and TLS client

**Not run.** The fields in angle brackets are filled in when the row runs. The code here has no TLS yet, so no result of it can be a pass of this row.

## Purpose

Why this experiment exists, in words a reader new to the project can follow.

- **Question it answers:** Does the courier's own HTTP and TLS client send the injected header byte for byte and nothing else, connect only to the checked address of the recorded host, and give nothing of the value back?
- **Why it matters:** It decides the HTTP and TLS client of the courier (ADR 0020, ADR 0050, ADR 0057) and gates the courier (WP-13), the API key row of SEC 11.1 and the acceptance criteria AC-15, AC-17 and AC-57. The first candidate that passes is chosen by an amendment of ADR 0020. If none passes, that work stops and goes to the maintainers.
- **Qualified ID (the ID of record, with its slash):** F2/S-6
- **Aliases:** TM/SP-09 (`http_request` part), TR/SP-09 (`http_request` part), TR/SP-37 (`Authorization` part)
- **Row type:** Gate, in a guest
- **Plan reference:** IMPLEMENTATION_PLAN section 2, row F2/S-6, line `<line number>` at the commit `<short hash>` of the plan used for this run.

### Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"):

> Header exact on macOS 15, 26, 27; request to a recorded host succeeds with system roots only and no added certificate (PD-25); the client connects only to the address the courier checked, with the recorded host name validated, or the candidate fails; no cookies, cache or credential storage written; no redirect followed (a 3xx is returned with `redirect_location`); the courier's private-address check runs on every resolved address (SA 4.9.3 step 1, ADR 0050); non-identity encodings refused (SA 4.9.2, SEC 7); the update-check job carries no header value, no vault id and no vault data. Proposed with ADR 0057, pending maintainers, added to the criteria above, which stay in force: (1) trust evaluation: from the courier's role account with no user session, inside its sandbox, with intermediate fetching and network revocation checking off, a request to a recorded host that sends its full chain succeeds; during the job, 0 connections to any host other than the recorded one and 0 name lookups of any name other than the recorded host, by the courier or by any system service acting for it, name resolution of the recorded host through the system resolver excepted; an idle baseline of the guest only identifies the traffic of processes unrelated to the job and never excludes a host, and any connection by `trustd` or `ocspd` during the job counts as a failure; against a server that does not send its intermediates, the same 0 counts hold, and whether evaluation succeeded from data the system already held is recorded; (2) a candidate that speaks only HTTP/1.1 refuses every HTTP/2 and upgrade case of the Method; (3) every request-writer injection case is refused with a typed error, with 0 connections opened and 0 bytes sent to the upstream; (4) a job stalled in name resolution, in `connect` or in trust evaluation, or whose core side stops reading the reply, has ended within the 55-second total deadline plus 1 second, and a job whose connection the core closes while it is stalled in name resolution or in trust evaluation has ended within 1 second of the close, on macOS 15, 26 and 27, and in each case a spike build's watcher has recorded on a test channel the wipe of the buffers it still held before its exit: for every stall in name resolution, in `connect` or in trust evaluation, and for the core closing the job connection during one, the records include the value buffer and its scrub patterns, and the request-head buffer once it exists; for a core side that stops reading the reply, they show that the value and request-head buffers were wiped before the reply was sent; (5) 0 writes to the role account's trust settings or keychains succeed; (6) every straddle case returns no prefix of the value or of the injected header line, in any scrubbed form; for a tail that ends at the 1 MiB cap, the replies to a matching guess (a proper prefix of a scrubbed form of the value or of the injected header line that contains no whole scrubbed form) and a non-matching guess of equal length are identical in bytes and flags, and the drop sets no `scrubbed`; for a guess pair at the end of a body or of a header value, both replies are the upstream's bytes unchanged with `scrubbed` not set, differing only in the guess bytes; (7) with a good staple and with a revoked staple, the 0 counts of criterion (1) hold

## Method

What was done, in enough detail that a maintainer can repeat the run.

### What the code covers so far

| Criterion | Covered here | Not covered yet |
|---|---|---|
| Header exact, no added header, redirect returned, encodings refused | Sets `writer` and `decode` over plain TCP | The same over TLS, on macOS 15, 26 and 27 |
| Only the checked address, no private address | Set `address` and the unit tests of the ranges | A public address, and an answer with a private and a public address: both need the guest |
| Update check | Unit tests of its request and response; the set `address` shows only that a loopback answer is refused | The whole job, which needs a public address. The scripts of SA/S-12 run it |
| (1), (5), (7) Trust evaluation, trust settings, staples | Nothing | All of it comes with TLS |
| (2) HTTP/2 and upgrades | A server that starts with HTTP/2 bytes, a 101 and a 200 that offers `h2c` | A server that selects `h2` in ALPN comes with TLS |
| (3) Injection | The generated cases from `writer-101` on. CR, LF and NUL in the method or `Host` have only unit tests, because the frame decoder of the job refuses them before the writer sees them | |
| (4) Stalls | Name lookup, silent and slow server, core that closes and core that never reads | A dropped SYN needs a packet filter rule in the guest. A stall in trust evaluation comes with TLS |
| (6) Scrub at the cap | The generated set `scrub`: each length form with each encoding and alignment, and the paired guesses | The same over TLS |

A server that never reads a large request body has no case.

### Choices where the records leave room

A choice here holds for this experiment only.

- `Host` carries the port only when it is not 443.
- The path rules are those of ADR 0057, with the longer list of its amendment of 2026-12-25, which is Proposed. No pass criterion of the row names a path form, so the `path` cases carry no criterion. If the amendment changes before it is accepted, the check and these cases change with it.
- The private ranges are a list in `crates/exchange/src/address.rs`. Addresses are tried in the order of the answer, with the time that is left.
- The idle limit starts again with each read or write after the connection is made.
- Refused as malformed: two `Content-Length` headers even when they are equal, control characters other than the tab in a header value or reason phrase, a line end without CR, and any response whose `Upgrade` header names `h2c`.
- `scrubbed` is also set when the only stretch that was replaced lies in the 49,152 bytes that are dropped at the cap.
- In a search for an encoding that mixes upper and lower case, a few bytes beside a match can be replaced too when they fit the pattern.
- The request head is wiped after it is sent. Without TLS, the copy that is being sent and the read buffer are outside the locked memory. Both are wiped when they are dropped.
- The event line after a wipe is written while the lock of the value is held. The product has no such line.
- A thread ends the process 500 ms after the total deadline if nothing else has.

### Code in this folder

- **Files:**
  - `Cargo.toml`, `Cargo.lock`, `.gitignore`: a Cargo workspace of its own, with each outside crate pinned exactly.
  - `crates/exchange`: the client. The request writer, the address check, the response decoder, the scrub, the reply, and the run of one job with its deadlines and wipes.
  - `crates/echo-forms`: for tests only. Generated values and each form in which a server can send a text back.
  - `crates/kit`: for tests only. The test servers for TCP and DNS, the driver that plays the core, the reader of the case files, the generated cases and the judge. Its programs are `run-cases`, `stand-in` (the courier's code without launchd, accounts and a sandbox), `test-server` and `dns-server`.
  - `cases/`: the sets `writer`, `decode`, `stall`, `address` and `path`, each with its table `cases.tsv`. The columns are explained in `crates/kit/src/cases.rs`. No file holds a value: each run generates its own.
  - `../SA-S-12`: the frames, the locked buffer, the event log, the job files and the outer part of the courier come from there by path. Both folders must be at the same commit: `<short hash>`.
  - Not written yet: the TLS part, its test server and certificates, the recorder of connections and lookups, and the scripts that prepare the guest.
- **How to build and run it:** in this folder, only on a GitHub-hosted runner or in the disposable macOS guest, and never on a development machine (PRD PD-152).
  - `CARGO_PROFILE_TEST_OPT_LEVEL=2 cargo test --locked` builds the crates and runs their tests and every case. The setting makes the search for the value fast enough. The tests shorten the 55 seconds of a stalled job to 1.5 seconds.
  - `cargo build --release --locked`, then `mkdir out`, then `target/release/run-cases target/release/stand-in names "<system and build>" <run> cases out` runs every case with its full times and writes `out/results.tsv` and one event log per case. `names` answers each lookup inside the process. `system` asks the resolver of the system, which must then use `dns-server` for names that end in `.test`.
  - `<the run commands with the installed courier in the guest>`
- **Imported by product code:** no. Nothing in `crates/` or `app/` depends on, builds or imports this folder (plan 2.1 "Throwaway code"). Once this report is written, the code stays here unchanged as the archive of what was run (ADR 0047, amendment of 2026-12-14).

### Environment

- **Date of the run:** `<YYYY-MM-DD>`
- **macOS version and build:** `<for example 15.x (build), one line per version of the matrix used (plan 2.1 "Matrix")>`
- **Hardware model:** `<model>`
- **Keyboard:** `<built-in Touch ID or Magic Keyboard with Touch ID, or not applicable>`
- **Where it ran:** `<host (the separate test account on the owner's Mac) or guest (a disposable local macOS guest, with the guest tool and its version and the output of csrutil status), as the plan row is marked (PD-98); or GitHub-hosted runners (PD-131), with the runner image and a link to each run>`
- **Account and spike identity used:** `<the type of account (a Standard account on the host, PD-98), never its name; spike identifier prefix, role accounts, install root, socket paths, keychain identifier; ad hoc signed (PD-47)>`
- **Guest created fresh and deleted after the run:** `<yes, with both dates, for a guest run (PD-98); not applicable on the host, where no backup is required (PD-98), or on GitHub>`
- **State of the Mac noted before the run:** `<yes, with the date: the private note of experiments/CLEANUP.md section 2 was written before the run; not applicable for a run on GitHub. The note itself stays out of the repository>`
- **Secrets used:** `<generated throwaway values only, or which low-value real secrets (PD-46 (b)); never the values>`
- **Tests passed before any real secret was used:** `<yes or no, with the date; real secrets only after yes (PD-46 (b), ADR 0042); not applicable if none used>`
- **Toolchain versions:** `<Rust (rust-toolchain.toml), Xcode and Swift, Go where used, and any other tool, each with its exact version>`

### Steps

The exact commands, in order, with the working directory of each:

1. `<command>`
2. `<command>`

## Result

What happened, first as observed, then as judged against the pass criteria.

### Raw outcome

The raw results of each step and of each attempt count the criteria ask for (for example "0 uses in 20 attempts"), as observed, before any judgment:

`<raw output, counts and observations>`

### Outcome

- **Result:** `<pass, fail with the named fallback taken, or fail, stop and escalate (plan 2.1 "Outcome"); or "no result yet", which is not a pass, so work that the row gates does not start: only when every other criterion is met and the rule on guest values in experiments/README.md ("Where and how a spike runs") does not allow a pass. A pass beside an open timing part covers the other criteria only>`
- **Timing part:** `<not applicable; or, for each value that PRD PD-134 (b) names for this row, "open until measured on the owner's Mac in the test account" with its guest value, or the result measured there. Every other guest value goes under the raw outcome, marked as a guest value>`
- **Fallback taken:** `<none, or the fallback from the row's Fallback cell>`
- **ADR amendment accepted (by the maintainers or, for an engineering matter, the CTO session) before the dependent work package starts:** `<not applicable, or the ADR, amendment date and acceptance (plan 2.1 "Outcome"; plan 2.7)>`
- **Pre-approved by:** `<the ADR or PD row that pre-approved the fallback; if none, the fallback is not taken and the work stops (AGENTS.md section 6); write the ADR or PRD section 21 entry raised instead>`
- **Cleanup done and verified:** `<yes or no, with the date; yes only if no line below says no (experiments/CLEANUP.md section 5)>`
- **Exit status of `verify-clean.sh`:** `<the number; 3 is the accepted one; not applicable only for a run on GitHub>`

One line for each row of the table in experiments/CLEANUP.md section 3 that names the place of the run (H, G or C), with no row left out and no "not applicable". A deleted guest is row 5 only: the other rows marked G still need their line.

| Row | Answer | Evidence |
|---|---|---|
| `<number and place>` | `<yes, nothing there, no, or no check possible>` | `<the check that was made and what it showed; what stays, and why; no account name, home path or secret>` |

## Impact

What this result confirms or changes in the design, and where the records now say so.

- **What it means for the design:** `<in plain words: the design holds as written, or what changes and why; the work it gates may now start, or stays stopped>`

### Facts re-labelled

UNVERIFIED facts that this spike resolves become VERIFIED with the date (AGENTS.md section 6):

| Fact | Document and section | Was | Now | Date |
|---|---|---|---|---|
| `<fact>` | `<document and section>` | UNVERIFIED | VERIFIED | `<YYYY-MM-DD>` |

### Claims affected

The claims in SEC section 11 that depend on this spike, and what happens to each (a claim is written only after the spike passes and, if it rests on an open timing part, after that part is met, AGENTS.md section 6):

| Claim in SEC 11 | Effect of this result |
|---|---|
| `<claim, or none>` | `<kept, narrowed or still not made>` |

### Documents updated

Tick each one changed in the same pull request, or write "none needed" with the reason (AGENTS.md section 5 step 5, section 6):

- [ ] The spike's row in IMPLEMENTATION_PLAN section 2 (status no longer "not run"), and any other table that lists it
- [ ] SA (section 14 and the affected section)
- [ ] SEC, and SEC 11 first if a claim is narrowed (AGENTS.md section 6)
- [ ] TM rows
- [ ] ADRs: the dated amendment, if a fallback was taken (plan 2.1 "Outcome")
- [ ] PRD, RISK_REGISTER, and PRD section 21 if the result is raised to maintainers

### Regression owner

For a passing gate, the named T2 or T3 regression case that keeps it passing, with its owner in TESTING_STRATEGY (plan 2.1 "Record per run", plan 2.7; TESTING_STRATEGY section 10):

- **Regression case ID:** `<ID in TESTING_STRATEGY>`
- **Owner:** `<the owner named there>`
