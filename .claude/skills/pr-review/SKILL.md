---
name: pr-review
description: Runs one review round of ADR 0047 on a pull request of quiet-node/kexat named by its number. Pins the head and base, refuses a pull request that changes the review rules, counts rounds, derives the class from the path-to-class table, starts the panel and the skeptic as fresh agents, and posts the round record. Use when a lead agent that did not author the change reviews a pull request.
argument-hint: <pr-number>
arguments: pr
---

# Review round for pull request #$pr

One run of this skill is one round. The rules are [ADR 0047](../../../docs/adr/0047-engineering-process-and-harness.md) items 2 to 7 and AGENTS.md sections 8, 10, 11 and 12, as they stand on `origin/main`. When this skill and those records disagree, the records win: read ADR 0047 in full with `git show origin/main:docs/adr/0047-engineering-process-and-harness.md` before the first round of a session. A line marked **Skill's own rule** is a mechanic of this skill, not a record's wording.

Placeholders: `<n>` is `$pr`. `<head>` and `<base>` are the full 40-character hashes pinned in step 2. `<d>` is the folder made in step 2, outside the repository. `<dir>` is the review checkout of step 8. `<N>` is the round number of step 5. Every `gh` command takes `--repo quiet-node/kexat`.

**Fail closed (ADR 0047 item 3, AGENTS.md section 3 rules 3 and 8).** When a step below cannot complete (a command fails, prints something other than the step expects, or its output looks shortened), the round ends with the result `stopped`, never `clean`. Before the reviewers start (step 9), a stop posts the comment "Review stopped" of [round-comment.md](round-comment.md), which is not a round; the stops of steps 1 and 3 (a lead that authored the change, a refused pull request, a lead checkout that differs from `origin/main`) and of step 5.3 (no round left) post nothing. Once they have started, a stop posts the round record with the result `stopped`, and that round counts toward the cap of 3.

**Skill's own rule: shortened output.** A user-level shell hook can rewrite what `git` and `gh` print: it can print `ok` for no output, shorten a diff, or drop lines. So every diff and path list below is written to a file with `--output` and read from that file, every check that must pass tests an exit code or reads `--json` output, and every range names pinned hashes. When a command's printed output still looks filtered, run it again prefixed with `rtk proxy ` (for example `rtk proxy git --no-pager diff --no-color ...`). Run each command as written.

Files of this skill, read when a step names them:

- [classes.md](classes.md): the class, the lenses, and their models and effort.
- [reviewer-prompt.md](reviewer-prompt.md): the prompt for each reviewer.
- [skeptic-prompt.md](skeptic-prompt.md): the prompt for the skeptic.
- [round-comment.md](round-comment.md): the round record and the comment for a stop before the round.
- [head-update-comment.md](head-update-comment.md): the comment for a push that only merges `main`.
- [crypto-review-record.md](crypto-review-record.md): the ADR 0042 cryptography review record.

## 1. Who leads the round

- The round record is posted by the reviewing lead, never by the author of the change (ADR 0047 item 5). If this session wrote, committed or pushed any part of the change, stop: a session that did none of those leads the round.
- The lead runs the steps and posts the record; it judges no finding (ADR 0047 item 5). It copies every finding and every verdict as the agents returned them: it drops none, changes no level, and adds no finding of its own.
- Every reviewer and the skeptic is a new agent with fresh context, started with the Agent tool, `subagent_type: general-purpose`, an explicit `model` and an explicit `effort` (AGENTS.md section 11), never a fork. Reviewers and the skeptic are read-only and never push to the branch (ADR 0047 item 5); step 11 checks that the branch did not move.

## 2. Pin the head and the base

1. `gh pr view <n> --repo quiet-node/kexat --json headRefOid,author,state --jq '.headRefOid, .author.login, .state'`. Write down the first line as `<head>`, all 40 characters, and the second as the author's login. The third must be `OPEN`; a closed or merged pull request is not reviewed, and the skill stops and posts nothing.
2. `git fetch origin main "pull/<n>/head"`, then `git cat-file -t <head>` must print `commit`. Write down `git rev-parse origin/main` as `<base>`, all 40 characters. **Skill's own rule:** the pull request's `baseRefOid` is not used, because GitHub can leave it behind `main`.
3. `d="$(mktemp -d)" && echo "$d"`. Note the absolute folder as `<d>`. Every file below is written there, never in the repository.

If `<head>` is not 40 hexadecimal characters, or `<head>` is not a commit after the fetch, the head cannot be pinned: stop.

## 3. Refuse a change to the review rules

**Skill's own rule (self-review refusal).** A pull request that changes this skill, any file an agent session loads as rules, or agent configuration would run, or load, the change it reviews. So this skill does not review it. Write the changed paths and the raw change list to files, then test them:

```sh
git -c core.quotePath=false diff --no-renames --name-only --output="<d>/paths.txt" <base>...<head>; echo "exit $?"
git diff --no-renames --raw --output="<d>/raw.txt" <base>...<head>; echo "exit $?"
grep -i -E '(^"?|/)\.claude(/|"?$)|(^"?|/)(claude(\.local)?|agents)\.md"?$|(^"?|/)\.mcp\.json"?$' "<d>/paths.txt"; echo "rules $?"
grep -E '^:[0-7]{6} 120000 |^:120000 ' "<d>/raw.txt"; echo "links $?"
```

Both diff commands must print `exit 0`, and `<d>/paths.txt` must not be empty (an empty change cannot be reviewed: stop). `rules 1` and `links 1` mean nothing matched. `rules 0` or `links 0` means the pull request touches a path under any `.claude/` folder (skills, hooks, settings and agents among them), a `CLAUDE.md`, `CLAUDE.local.md` or `AGENTS.md` at any depth, a `.mcp.json`, or a symbolic link, which can bring any of those into the checkout under another name. Any other exit code means the test could not run: stop.

When it matches, post nothing and say: "Pull request #<n> changes this skill, the rules an agent session loads, agent configuration or a symbolic link, so this skill does not review it. A hand-briefed panel reviews it instead: the lead, in a session started in a checkout of `origin/main`, briefs each reviewer and the skeptic by hand from ADR 0047 items 3 and 4 and from the `origin/main` copies of this skill's prompt files (`git show origin/main:.claude/skills/pr-review/<file>`) when they exist there. No agent reads files in a checkout at the pull request's head: agents read the change from `<d>/pr.diff` (step 6) and each changed file with `git show <head>:<path>`. The panel always includes the gate-weakening lens (Opus). The round record follows the same rules and counts toward the same cap of 3."

Then check that the rules of this session are those of `origin/main`. Run the command below in the checkout where this session started and, when that checkout is a linked worktree, also in the main working tree, the parent folder of `git rev-parse --path-format=absolute --git-common-dir`: a session in a linked worktree loads settings, hooks and skills from the main working tree too. Each run must print `same`; otherwise stop and run the skill from a checkout at `origin/main`. The command fails on any tracked file that differs from `origin/main`, on any file flagged assume-unchanged or skip-worktree, and on any untracked or ignored path under `.claude/` or named `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.mcp.json` at any depth, in any letter case. It skips only `settings.local.json`, `.DS_Store`, and the worktree folders directly inside `.claude/worktrees/`.

```sh
git update-index -q --refresh; git diff-index --quiet origin/main -- && test -z "$(git ls-files -v | grep -E '^([a-z]|S) ')" && test -z "$( { git status --porcelain --ignored --untracked-files=all -- ':(icase).claude/' ':(exclude,glob,icase)**/settings.local.json' ':(exclude,glob,icase)**/.DS_Store'; git status --porcelain --ignored --untracked-files=all -- ':(icase)CLAUDE.md' ':(icase)CLAUDE.local.md' ':(icase)AGENTS.md' ':(icase).mcp.json' ':(glob,icase)**/CLAUDE.md' ':(glob,icase)**/CLAUDE.local.md' ':(glob,icase)**/AGENTS.md' ':(glob,icase)**/.mcp.json'; } | grep -i -v -E '^(!!|[?][?]) \.claude/worktrees/[^./][^/]*/$')" && echo same
```

Also stop if a `CLAUDE.md`, `CLAUDE.local.md` or `AGENTS.md`, in any letter case, is in a folder above the main working tree. The user's own home configuration folder is outside this check.

## 4. Read the gate files and the identities

Read both files from `origin/main`, never from the pull request, so a pull request cannot change the table or the allowlist it is judged by (ADR 0047 item 7):

```sh
git show origin/main:.github/path-classes.txt > "<d>/path-classes.txt"; echo "table $?"
git show origin/main:.github/review-allowlist.txt > "<d>/review-allowlist.txt"; echo "allowlist $?"
gh api user --jq .login
gh pr view <n> --repo quiet-node/kexat --json commits --jq '[.commits[].authors[].login] | unique | .[]'
```

`table 0` means the table is present; any other code means it is absent, and [classes.md](classes.md) gives every path the highest class. `allowlist 0` means the allowlist is present. The third line is the lead's login; the last lists the commit authors' logins. A failed `gh` command is a stop.

The authors of the change are the pull request's author login and every commit author login.

- **Allowlist present.** The lead's login must be on it and must not be an author of the change; otherwise stop, because no record it posts would count (ADR 0047 item 5). A record is trusted, and counted, only when its poster is on the allowlist and is not an author of the change; every other record is listed in the round record as ignored.
- **Allowlist absent (identity setup UNVERIFIED, ADR 0047 item 5).** The round runs, also when the lead's login is an author of the change, because no identity can yet be told apart. Every record counts toward the round number, whoever posted it, and no record is trusted: none narrows the scope of a later round (step 5) or carries a clean state across a merge of `main` ([head-update-comment.md](head-update-comment.md)). The round record says that it counts for nothing for the review-record check, and why.

## 5. Count the round

1. List the round and head records, one line each:

   ```sh
   gh api --paginate repos/quiet-node/kexat/issues/<n>/comments --jq '.[] | select(.body | test("\\A\\s*##\\s*(review round|head brought up to date)"; "i")) | [.user.login, .created_at, .html_url, (.body | capture("\\A## (?<t>[^\\r\\n]+)").t // "UNPARSED"), ((.body | capture("(?m)^Head: `(?<h>[0-9a-f]{40})`$").h) // "NO-HEAD"), ((.body | capture("(?m)^Result: (?<r>[a-z, ]+)$").r) // "NO-RESULT"), ([.body | scan("(?m)^Head: ")] | length), ([.body | scan("(?m)^Result: ")] | length)] | @tsv' > "<d>/records.tsv"; echo "exit $?"
   ```

   Each line holds the poster, the time, the link, the title, the head, the result, and the number of `Head:` and `Result:` lines. The match is loose (any first line that starts with `## Review round` or `## Head brought up to date`, in any case and spacing); the parse is strict.
2. The counted records are every record when the allowlist is absent, and the records from trusted posters (step 4) when it is present. Each counted round record must have the title `Review round <k> of 3`, exactly one `Head:` line with a hash and exactly one `Result:` line with a result from the closed set of [round-comment.md](round-comment.md); each counted head record must have the title `Head brought up to date`, exactly one `Head:` line with a hash and exactly one `Result:` line, `Result: clean`. A counted record that does not parse, or counted round numbers that are not exactly 1 to k with each number once, means the rounds cannot be counted: stop.
3. `<N>` is one more than the highest counted round number, or 1 when there is none. At most 3 rounds, and the count never restarts, including after new commits, a rebase or a reopened pull request (ADR 0047 item 3). If `<N>` would be 4 or more, run no round and post nothing: every open blocker and should-fix is before maintainers, and the pull request does not merge until they rule.
4. Round 1 reviews the whole change against `<base>`. For rounds 2 and 3, `<since>` is the `Head:` hash of the latest record (round or head update) from a trusted poster. When there is none (the allowlist is absent, or no trusted record exists), or `git merge-base --is-ancestor <since> <head>` does not exit 0 (a rebase or force push), the round reviews the whole change against `<base>`, as round 1 does. **Skill's own rule:** an untrusted record never narrows what a round reviews.
5. For rounds 2 and 3, the earlier findings are every finding listed under "Surviving" in every counted earlier round record, with its identifier (`R<k>-F<m>`). Each must be re-verified this round (ADR 0047 item 3).

## 6. Write the diff

Round 1, and a later round that reviews the whole change:

```sh
git --no-pager -c core.quotePath=false diff --no-color --no-renames --output="<d>/pr.diff" <base>...<head>; echo "exit $?"
git --no-pager diff --no-color --no-renames --numstat --output="<d>/numstat.txt" <base>...<head>; echo "exit $?"
```

A later round with a `<since>` also writes the change since the last recorded head, without the commits of `main` that a merge brought in:

```sh
git merge-tree --write-tree <since> "$(git merge-base <head> <base>)" > "<d>/mt.txt"; echo "exit $?"
git --no-pager -c core.quotePath=false diff --no-color --no-renames --output="<d>/round.diff" "$(head -n 1 "<d>/mt.txt")" <head>; echo "exit $?"
git rev-list --parents --format=%s <since>..<head> --not <base> > "<d>/commits.txt"; echo "exit $?"
```

If `git merge-tree` exits other than 0 (a conflict), review the whole change instead. `<d>/pr.diff` always goes to the reviewers too, as context. Each command must print `exit 0`, and `<d>/pr.diff` must name every path in `<d>/paths.txt`, so this must print only `checked`; otherwise stop:

```sh
while IFS= read -r p; do grep -q -F -- "diff --git a/$p b/$p" "<d>/pr.diff" || echo "missing: $p"; done < "<d>/paths.txt"; echo checked
```

## 7. Decide the class and the panel

Follow [classes.md](classes.md). Write down the class of each changed path and its reason, the declared class from the pull request description, the applied class, the harness paths, the maintainer-approval paths, and each lens with its model and effort.

## 8. Make the review checkout

```sh
git worktree add --detach ".claude/worktrees/review-<n>-<first 12 characters of head>" <head>; echo "exit $?"
```

Run it from the checkout where this session started, which step 3 showed is at `origin/main`. If the folder is left from an earlier run that did not finish, remove it first with `git worktree remove --force <dir>`. Step 3 refused every pull request that changes a `.claude/` path, a rules file, `.mcp.json` or a symbolic link, so every rules file and skill in `<dir>` is the same as at the merge base, a commit of `main`. Then run `git -C <dir> rev-parse HEAD`; it must print `<head>`.

## 9. Start the reviewers

For each lens of step 7, start one agent filled from [reviewer-prompt.md](reviewer-prompt.md), with the `model` and `effort` that [classes.md](classes.md) gives the lens. Start them all in one message so they run in parallel, and wait for every result. Never omit `model` or `effort`: an omitted one can be inherited from the lead's session. A replacement agent gets the same model and effort.

Collect every finding and every earlier-finding verdict. Drop none. A finding that lacks a path and line, or a concrete failure, is not counted (ADR 0047 item 3); list it under Refuted with the reason "no path, line or failure". A reviewer that answers `Wrong checkout:` or `Empty diff:` does not void the round: find the cause, fix it, and start a new reviewer for that lens only. If the cause cannot be fixed, stop.

**Escalation (ADR 0047 item 2).** Each reviewer re-derives the class. Compute the panel again from the highest class any reviewer gives, every `Guard: yes`, and every `Cryptography: yes` or `unsure`, as [classes.md](classes.md) says. If that adds a lens or moves the panel to Opus, start each added lens, and start again on Opus every lens that ran on Sonnet, in one message, and keep every finding already returned. Repeat until the panel no longer changes; it can change at most twice, because S3 with the gate-weakening lens is the largest panel.

## 10. Start the skeptic

If at least one blocker or should-fix finding exists, including an earlier finding a reviewer reports as not fixed, start one more agent filled from [skeptic-prompt.md](skeptic-prompt.md), with `model: opus` and `effort: high`, and give it every blocker and should-fix, numbered. It is never one of the reviewers of the round (ADR 0047 item 3). Notes do not go to it.

- A finding the skeptic confirms survives at its level.
- A finding it refutes is listed under Refuted with the skeptic's evidence. A refutation without recorded evidence (a command, its output, or a quoted line) does not count: the finding survives.
- A finding it downgrades to a note because the defect predates the change, shown on `origin/main`, is listed as a note. A downgrade on any other ground counts as confirmed at the original level.
- A skeptic that answers `Empty diff:`, or gives no verdict for a finding, does not void the round: find the cause, then start a new skeptic the same way with every finding that has no verdict. If none can give a verdict, those findings survive.

An earlier finding is verified fixed when a reviewer reports it fixed with evidence, or the skeptic refutes a "not fixed" report on it with evidence, and no "not fixed" report on it survives. An earlier finding no reviewer reports on is not verified.

## 11. Check that no agent changed the branch

- `gh pr view <n> --repo quiet-node/kexat --json headRefOid --jq .headRefOid` prints `<head>`.
- `git -C <dir> rev-parse HEAD` prints `<head>`, and `test -z "$(git -C <dir> status --porcelain)" && echo clean` prints `clean`.

If any check fails, or cannot run, the head cannot be confirmed unchanged: the result is `stopped`. Find out what changed the branch before the next round.

## 12. Post the round record

1. The result (ADR 0047 item 3), from the closed set of [round-comment.md](round-comment.md):
   - `clean`: no surviving blocker, no surviving should-fix, and every earlier finding verified fixed.
   - `open findings`: otherwise, in round 1 or 2.
   - `open findings, to maintainers`: otherwise, in round 3. Every open blocker and every open should-fix, in any class, goes to maintainers.
   - `stopped`: a step after step 9 could not complete.
2. Fill [round-comment.md](round-comment.md) and write it to `<d>/round.md`. If the cryptography and vectors lens returned a cryptography review record, write it to `<d>/crypto.md` from [crypto-review-record.md](crypto-review-record.md).
3. Check the form: `awk '/^## Review round /{r++} /^Head: /{h++} /^Result: /{s++} END{print r+0, h+0, s+0}' <d>/round.md` prints `1 1 1`, and the first line of the file is `## Review round <N> of 3`. (`awk` counts here because a shell hook can give `grep -c` another meaning.) A finding copied from an agent can hold such a line; put it on one line, inside its bullet, and check again. **Skill's own rule:** this keeps agent text from forging the lines that step 5 and the review-record check read.
4. Immediately before posting, run the first check of step 11 again. If the head moved, the result becomes `stopped` with the reason "head moved before posting": fill the record again.
5. `gh pr comment <n> --repo quiet-node/kexat --body-file <d>/round.md`, then, when it exists, `gh pr comment <n> --repo quiet-node/kexat --body-file <d>/crypto.md`. Never pass a comment as inline text. Round records live on the pull request, never in the repository (PD-58).
6. Leave `<dir>`, then `git worktree remove --force <dir>` from the checkout where this session started.

## 13. After the round

- **`open findings`:** hand the surviving findings to the author. The next round runs on the new head.
- **`open findings, to maintainers`:** the work waits for the maintainers' ruling. No round 4 runs.
- **`stopped`:** fix the cause if it lies in the review tooling, and run the next round while rounds remain; otherwise, or after round 3, the pull request goes to maintainers.
- **`clean`:** any later commit needs a new round, except a merge of `main` with no conflict whose tree equals the merge of the reviewed head with that `main` commit: follow [head-update-comment.md](head-update-comment.md). With no round left, the pull request goes to maintainers (ADR 0047 item 3).

**Merging is outside this skill (ADR 0047 item 6).** The automatic merge path is off until the rulesets and the review-record check are switched on; until then maintainers merge every pull request. The maintainer-approval list always needs maintainers: any harness path, `docs/adr/`, `docs/product/`, `docs/architecture/`, `docs/security/`, `docs/spikes/`, `Vectors/`, `vendor/`, `third_party/`, `Packaging/`, the removal or weakening of gate evidence, and every S3 change, declared or derived. An approval counts only for the head commit it was given on.
