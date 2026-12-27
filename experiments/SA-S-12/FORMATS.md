# SA/S-12: formats that the scripts and the programs share

The scripts of this folder write the input of the spike's programs and read their records. This file is the one place that states these formats. A program that differs from it makes `judge.py` answer `undecided`, or a wrong verdict, so a change of a format changes this file, the scripts and the programs together.

Every text is UTF-8 with one record per line. `TIME` and the other times are milliseconds of the clock that all processes of the system share, so the records of two programs can be compared. No record holds a secret value, a header, a path of a request, a host or the length of a value.

## Job file

One job of `ROOT/jobs`. `admin-run.sh` writes it, the core and the agent read it.

- One field per line: its tag of ADR 0060 in four hex digits, one space, its bytes in hex. An empty field ends after the space. A line that starts with `#` is a note. A repeated or foreign tag makes the file invalid.
- `0019 @VALUE` stands for the secret value. The reader puts the value in its place, so no file holds one. A file with this line is a `send` job, and every other file is an update check.

| Tag | Field | `send` | Update check |
|---|---|---|---|
| `0010` | Recorded host | yes | no |
| `0011` | Host of the request | yes | yes |
| `0012` | Port, 2 bytes | yes | yes |
| `0013` | Whether the owner recorded the host as private, 1 byte | yes | no |
| `0014` | Method | yes | no |
| `0015` | Path | yes | yes |
| `0016` | Headers | yes | no |
| `0017` | Name of the header that takes the value | yes | no |
| `0018` | Text before the value in that header | yes | no |
| `0019` | The secret value, always `@VALUE` | yes | no |
| `001a` | Body | optional | no |
| `001b` | Total time, 4 bytes | yes | yes |
| `001c` | Idle time, 4 bytes | yes | yes |

## Input of the other programs

- **Setting of the core**, `ROOT/core.setting`, one line: the couriers that may run at once, the share of one session, the longest wait for a place in milliseconds, and the uid of the account that the sockets serve, with spaces between them.
- **Commands to the core**, one per connection: `SESSION JOB` on `agent.sock`, where `SESSION` is a number and `JOB` the name of a `send` job; `update JOB`, `backup` or `restore` on `owner.sock`. The answer is one line, the outcome below.
- **Plan of the agent**: `START SOCKET COMMAND`, where `START` counts from the start of the agent.
- **Commands of the agent**, with the records on standard output: `load RUN_FOLDER PLAN`, `squat SOCKET CONNECTIONS`, `push SOCKET JOB` and `direct JOB VALUE EVENTS`, where `VALUE` is the file of the secret value and `EVENTS` the file to which the exchange adds its events in the form of `courier.log`. `planted RECORD` is the program of the courier's launchd job and adds its record to the file. `leave SOCKET GO RECORD` starts `keep RECORD`, which adds to that file.
- **Test server**: `ADDRESS:PORT STEPS LOG`, and `keep` as a fourth argument to write the request of a connection to `LOG.1`. It adds one line to `LOG` for each connection.
- **Steps of the hostile courier**: `open PATH`, `connect PATH`, `dial ADDRESS:PORT`, `signal PID`, `attach PID`, `task-port PID`, `second-job`, `exchange`, `deaf` or `hold MILLISECONDS`.

## Record of the core

`core.log`, with tabs between the columns. A column that a job did not reach holds `-`.

- `TIME accept SOCKET UID RESULT`: `RESULT` is `admitted` or `refused`.
- `TIME backup OUTCOME` and `TIME restore OUTCOME`.
- `TIME job NUMBER SESSION NAME ASKED SLOT CONNECTED UID EARLY_TOKEN READY TOKEN NO_JOB OUTCOME`. `ASKED`, `SLOT`, `CONNECTED` and `READY` are times. `UID` is what `getpeereid` showed. `EARLY_TOKEN` and `TOKEN` are the audit token before and after the frame `ready`, each as `UID:PID`. An update check has the session 0.

`NO_JOB` says why the core sent no job. The scripts name `Uid` and `Token`, the check that refused the peer; every other word is only written down.

`OUTCOME` is one of these:

- `status CODE`: the courier handed back an answer of the server.
- `update LENGTH`: the update check handed back a body.
- `failure Upstream(REASON)`: the connection or the answer failed. `CourierEnded` is the reason of a courier that ended without a reply.
- `failure REASON`: the courier refused the job. `judge.py` needs two of these words: `PrivateAddress` for the private-address refusal, and `HostsDiffer` when the two hosts of the job differ.
- `busy REASON`: the job got no place.
- `copied`: a backup or a restore is done.
- `bad-command`: the core did not take the command.

## Record of the courier

`courier.log`, which every courier adds to: `TIME PID EVENT`, with single spaces. This test channel exists in this experiment only.

| Event | Meaning |
|---|---|
| `start` | The process started. It is the first event of each process |
| `ready` | The frame `ready` is written |
| `job` | The whole job is read |
| `refused` | A refusal is written |
| `resolve`, `connect`, `tls` | The name lookup, the connection or the TLS handshake started |
| `sent` | The whole request is written |
| `wiped value`, `wiped patterns`, `wiped head` | The wipe of the value, of the search patterns made from it, or of the request head is complete |
| `reply` | The whole reply is written |
| `attempt STEP ERROR` | The hostile build did the step on line `STEP`. `ERROR` is the number of the system's error, 0 when the step went through, or -1 for an error without a number |
| `exit REASON` | The process ends now. It is the last event of each process that was not killed. `REASON` is `done`, `no-reply`, `core-closed`, `deadline`, `bad-peer`, `bad-frame`, `no-job` or `sandbox` |

## Records of the agent

With tabs between the columns.

- **Requests** (`agent.tsv` and other records of a plan), in the order of the plan: `SENT ANSWERED SOCKET COMMAND ANSWER`. The first two are times. `ANSWER` is an outcome of the core, or `error KIND` when no answer came.
- **A peer in the place of the courier** (`squat.tsv`), one line for each connection: `TIME BYTES END`. The listener that ends early (`leave`) first writes the lines `listening PID` and `accepted`. `BYTES` counts what the core sent, and `END` is `closed` or the error.
- **A push to the courier** (`push.tsv`), one line for each push: `TIME BYTES END`, as for a peer in the place of the courier. `BYTES` counts what the courier sent.
- **A direct request** (`direct.tsv`): `MILLISECONDS ANSWER`, with the answer in the form of an outcome of the core.
