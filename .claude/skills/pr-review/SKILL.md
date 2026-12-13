---
name: pr-review
description: Runs one review round of ADR 0047 on a pull request of quiet-node/kexat named by its number. Pins the head and base, refuses a pull request that changes the review rules, counts rounds from untampered records, derives the class with the path-to-class check of origin/main, starts the panel and the skeptic as fresh agents, and posts the round record. Use when a lead agent that did not author the change reviews a pull request.
argument-hint: <pr-number>
arguments: pr
---

# Review round for pull request #$pr

One run of this skill is one round. The rules are [ADR 0047](../../../docs/adr/0047-engineering-process-and-harness.md) items 2 to 7 and AGENTS.md sections 8, 10, 11 and 12, as they stand on `origin/main`. When this skill and those records disagree, the records win: read ADR 0047 in full with `git show origin/main:docs/adr/0047-engineering-process-and-harness.md` before the first round of a session. A line marked **Skill's own rule** is a mechanic of this skill, not a record's wording.

Placeholders: `<n>` is `$pr`. `<head>` and `<base>` are the full 40-character hashes pinned in step 2. `<d>` is the folder made in step 2, outside the repository. `<dir>` is the review checkout of step 8. `<N>` is the round number of step 5. Every `gh` command takes `--repo quiet-node/kexat` or names `quiet-node/kexat` in its query.

**Fail closed (ADR 0047 item 3, AGENTS.md section 3 rules 3 and 8).** When a step below cannot complete (a command fails, prints something other than the step expects, or its output looks shortened), the round ends with the result `stopped`, never `clean`. Before the reviewers start (step 9), a stop posts the comment "Review stopped" of [round-comment.md](round-comment.md), which is not a round, except the stops that a step says post nothing. Once the reviewers have started, a stop posts the round record with the result `stopped`, and that round counts toward the cap of 3.

**Skill's own rule: shortened output.** A user-level shell hook can rewrite what `git`, `gh` and `grep` print: it can print `ok` for no output, shorten a diff, drop lines, or give `grep -c` another meaning. So every diff, path list and comment list below is written to a file and read from that file, every check that must pass tests an exit code or a value printed by `awk`, and every range names pinned hashes. When a command's printed output still looks filtered, run it again prefixed with `rtk proxy ` (for example `rtk proxy git --no-pager diff --no-color ...`). Run each command as written.

Files of this skill, read when a step names them:

- [classes.md](classes.md): the class, the lenses, and their models and effort.
- [reviewer-prompt.md](reviewer-prompt.md): the prompt for each reviewer.
- [skeptic-prompt.md](skeptic-prompt.md): the prompt for the skeptic.
- [round-comment.md](round-comment.md): the round record, its form check, and the comment for a stop before the round.
- [head-update-comment.md](head-update-comment.md): the comment for a push that only merges `main`.
- [crypto-review-record.md](crypto-review-record.md): the ADR 0042 cryptography review record.

## 1. Who leads the round

- `$pr` must match `^[1-9][0-9]*$` (`printf '%s\n' "$pr" | awk '/^[1-9][0-9]*$/{ok=1} END{print ok ? "number" : "bad"}'` prints `number`); otherwise stop and post nothing.
- The round record is posted by the reviewing lead, never by the author of the change (ADR 0047 item 5). If this session wrote, committed or pushed any part of the change, stop and post nothing: a session that did none of those leads the round.
- The lead runs the steps and posts the record; it never judges a finding (ADR 0047 item 5). It copies every finding and every verdict as the agents returned them: it changes no level and adds no finding of its own. The only finding it sets aside is one whose `Where:` field holds no `path:line`; that is a mechanical test, not a judgment (step 9).
- Every reviewer and the skeptic is a new agent with fresh context, started with the Agent tool, `subagent_type: general-purpose`, an explicit `model` and an explicit `effort` (AGENTS.md section 11), never a fork. Reviewers and the skeptic are read-only, run no `gh` command, and never push (ADR 0047 item 5). They run under the lead's own `gh` login, so steps 11 and 12 check that the branch and the pull request's comments did not change while they ran.

## 2. Pin the repository, the head and the base

1. The `origin` remote must be `quiet-node/kexat`, compared exactly:

   ```sh
   u="$(git remote get-url origin)"; case "$u" in https://github.com/quiet-node/kexat|https://github.com/quiet-node/kexat.git|git@github.com:quiet-node/kexat|git@github.com:quiet-node/kexat.git|ssh://git@github.com/quiet-node/kexat|ssh://git@github.com/quiet-node/kexat.git) echo origin-ok;; *) echo "origin-bad: $u";; esac
   ```

   Anything but `origin-ok` is a stop that posts nothing: every check below reads `origin`.
2. `gh pr view <n> --repo quiet-node/kexat --json headRefOid,author,state --jq '.headRefOid, .author.login, .state'`. Write down the first line as `<head>`, all 40 characters, and the second as the author's login. The third must be `OPEN`; a closed or merged pull request is not reviewed, and the skill stops and posts nothing.
3. `git fetch origin main "pull/<n>/head"`, then `git cat-file -t <head>` must print `commit`. Write down `git rev-parse origin/main` as `<base>`, all 40 characters. **Skill's own rule:** the pull request's `baseRefOid` is not used, because GitHub can leave it behind `main`.
4. `d="$(mktemp -d)" && echo "$d"`. Note the absolute folder as `<d>`. Every file below is written there, never in the repository.

If `<head>` is not 40 hexadecimal characters, or is not a commit after the fetch, the head cannot be pinned: stop.

## 3. Refuse a change to the review rules

**Skill's own rule (self-review refusal).** A pull request that changes this skill, any file an agent session loads as rules, or agent configuration would run, or load, the change it reviews. So this skill does not review it. Write the changed paths and the raw change list to files, then test them:

```sh
git -c core.quotePath=false diff --no-renames --name-only --output="<d>/paths.txt" <base>...<head>; echo "exit $?"
git diff --no-renames --name-only -z --output="<d>/paths.z" <base>...<head>; echo "exit $?"
git diff --no-renames --raw --output="<d>/raw.txt" <base>...<head>; echo "exit $?"
grep -i -E '(^"?|/)\.claude(/|"?$)|(^"?|/)(claude(\.local)?|agents)\.md"?$|(^"?|/)\.mcp\.json"?$' "<d>/paths.txt"; echo "rules $?"
grep -E '^:[0-7]{6} 120000 |^:120000 ' "<d>/raw.txt"; echo "links $?"
```

The three diff commands must print `exit 0`, and `<d>/paths.txt` must not be empty (an empty change cannot be reviewed: stop). `rules 1` and `links 1` mean nothing matched. `rules 0` or `links 0` means the pull request touches a path under any `.claude/` folder (skills, hooks, settings and agents among them), a `CLAUDE.md`, `CLAUDE.local.md` or `AGENTS.md` at any depth, a `.mcp.json`, or a symbolic link, which can bring any of those into the checkout under another name. Any other exit code means the test could not run: stop.

When it matches, post nothing and say: "Pull request #<n> changes this skill, the rules an agent session loads, agent configuration or a symbolic link, so this skill does not review it. A hand-briefed panel reviews it instead: the lead, in a session started in a checkout of `origin/main`, briefs each reviewer and the skeptic by hand from ADR 0047 items 3 and 4 and from the `origin/main` copies of this skill's prompt files (`git show origin/main:.claude/skills/pr-review/<file>`) when they exist there. No agent reads files in a checkout at the pull request's head: agents read the change from a diff file written as in step 6 and each changed file with `git show <head>:<path>`. The panel always includes the gate-weakening lens (Opus). The round record follows the same rules and counts toward the same cap of 3."

Then check that the rules of this session are those of `origin/main`. Run the command below in the checkout where this session started and, when that checkout is a linked worktree, also in the main working tree, the parent folder of `git rev-parse --path-format=absolute --git-common-dir`: a session in a linked worktree loads settings, hooks and skills from the main working tree too. Each run must print `same`; otherwise stop, post nothing, and run the skill from a checkout at `origin/main`. The command fails on any tracked file that differs from `origin/main`, on any file flagged assume-unchanged or skip-worktree, and on any untracked or ignored path under `.claude/` or named `CLAUDE.md`, `CLAUDE.local.md`, `AGENTS.md` or `.mcp.json` at any depth, in any letter case. It skips only `settings.local.json`, `.DS_Store`, and the worktree folders directly inside `.claude/worktrees/`.

```sh
git update-index -q --refresh; git diff-index --quiet origin/main -- && test -z "$(git ls-files -v | grep -E '^([a-z]|S) ')" && test -z "$( { git status --porcelain --ignored --untracked-files=all -- ':(icase).claude/' ':(exclude,glob,icase)**/settings.local.json' ':(exclude,glob,icase)**/.DS_Store'; git status --porcelain --ignored --untracked-files=all -- ':(icase)CLAUDE.md' ':(icase)CLAUDE.local.md' ':(icase)AGENTS.md' ':(icase).mcp.json' ':(glob,icase)**/CLAUDE.md' ':(glob,icase)**/CLAUDE.local.md' ':(glob,icase)**/AGENTS.md' ':(glob,icase)**/.mcp.json'; } | grep -i -v -E '^(!!|[?][?]) \.claude/worktrees/[^./][^/]*/$')" && echo same
```

Also stop if a `CLAUDE.md`, `CLAUDE.local.md` or `AGENTS.md`, in any letter case, is in a folder above the main working tree. The user's own home configuration folder is outside this check.

## 4. Read the gate files and the identities

Copy the gate files and the path-to-class check from `origin/main`, never from the pull request, so a pull request cannot change the table, the allowlist or the check it is judged by (ADR 0047 item 7), then run the check once with no path, which validates all three files:

```sh
mkdir -p "<d>/gate/.github" && git show origin/main:.github/path-classes.txt > "<d>/gate/.github/path-classes.txt" && git show origin/main:.github/CODEOWNERS > "<d>/gate/.github/CODEOWNERS" && git show origin/main:.github/review-allowlist.txt > "<d>/gate/.github/review-allowlist.txt" && git show origin/main:.github/scripts/check_path_classes.py > "<d>/gate/check_path_classes.py" && python3 -I "<d>/gate/check_path_classes.py" --root "<d>/gate"; echo "gate $?"
```

**The gate files are valid** only when this prints `gate 0`: every file exists on `origin/main` and the check passes. Otherwise every path is S3 ([classes.md](classes.md)) and the allowlist is not in force.

**The allowlist.** Its grammar is stated in its own header on `origin/main` (one GitHub login per line, compared without regard to case; lines starting with `#` and blank lines ignored; no trailing comments), and the check above validates it. With valid gate files, list the logins with `awk '!/^#/ && NF { print tolower($0) }' "<d>/gate/.github/review-allowlist.txt" > "<d>/allowlist.txt"`. The allowlist is **in force** when that file holds at least one login; an empty list or invalid gate files mean no identity is allowlisted yet (identity setup UNVERIFIED, ADR 0047 item 5).

**The identities.**

```sh
gh api user --jq .login
gh pr view <n> --repo quiet-node/kexat --json commits --jq '.commits[].authors[] | (.login // "")'
```

The first line is the lead's login. The second command prints one line per commit author; an empty line is a commit author that maps to no GitHub account, which is a stop. The authors of the change are the pull request's author login and every commit author login.

- **Allowlist in force.** The lead's login must be on it and must not be an author of the change; otherwise stop, because no record it posts would count (ADR 0047 item 5).
- **Allowlist not in force.** The round runs, also when the lead's login is an author of the change, because no identity can yet be told apart. The round record says that it counts for nothing for the review-record check, and why.

## 5. Count the round

1. List every comment of the pull request, and count the deleted-comment events of its timeline:

   ```sh
   gh api graphql --paginate -F n=<n> -f query='query($n:Int!,$endCursor:String){repository(owner:"quiet-node",name:"kexat"){pullRequest(number:$n){comments(first:100,after:$endCursor){pageInfo{hasNextPage endCursor} nodes{databaseId author{login} authorAssociation createdAt lastEditedAt url body}}}}}' --jq '.data.repository.pullRequest.comments.nodes[] | [.databaseId, (.author.login // ""), .authorAssociation, (.lastEditedAt // "never"), .url, ((.body | test("\\A\\s*##\\s*(review round|head brought up to date)"; "i")) | tostring), (.body | capture("\\A## (?<t>[^\\r\\n]+)").t // "UNPARSED"), ((.body | capture("(?m)^Head: `(?<h>[0-9a-f]{40})`$").h) // "NO-HEAD"), ((.body | capture("(?m)^Result: (?<r>[a-z, ]+)$").r) // "NO-RESULT"), ([.body | scan("(?m)^\\s*Head:")] | length), ([.body | scan("(?m)^\\s*Result:")] | length), ((.body | capture("(?m)^Earlier records: (?<e>[0-9]+(,[0-9]+)*|none)$").e) // "NO-EARLIER"), ([.body | scan("(?m)^\\s*Earlier records:")] | length)] | @tsv' > "<d>/comments.tsv"; echo "exit $?"
   gh api graphql -F n=<n> -f query='query($n:Int!){repository(owner:"quiet-node",name:"kexat"){pullRequest(number:$n){timelineItems(first:100,itemTypes:[COMMENT_DELETED_EVENT]){filteredCount}}}}' --jq '.data.repository.pullRequest.timelineItems.filteredCount' > "<d>/deleted.txt"; echo "exit $?"
   cut -f1,4 "<d>/comments.tsv" > "<d>/snapshot.txt"
   ```

   Each line of `comments.tsv` holds the comment id, the poster, the poster's association with the repository, the time of the last edit (`never` when unedited), the link, whether the first line looks like a record, the title, the head, the result, the number of `Head:` and `Result:` lines (indented ones included), the comment ids on the `Earlier records:` line, and the number of `Earlier records:` lines. The match is loose (any first line that starts with `## Review round` or `## Head brought up to date`, in any case and spacing); the parse is strict. `snapshot.txt` and `deleted.txt` are the snapshot that step 12 compares against.
2. **Deleted or edited records.** Records on GitHub can be deleted or edited by anyone with write access. If `deleted.txt` holds anything but `0` (the `filteredCount` of deleted-comment events), stop: a deleted comment may have been a record. A counted or trusted record (below) whose edit time is not `never` is never trusted and stops the round. **Second defence (Skill's own rule):** whether deleting a pull request comment always emits that event is UNVERIFIED, so every round record lists the comment ids of every earlier counted round record on its `Earlier records:` line. Every id listed in the latest trusted round record must still be in `comments.tsv` with the edit time `never`; a missing or edited one stops the round.
3. **Counted records.** A record counts toward the cap of 3 only when its poster's association is `OWNER`, `MEMBER` or `COLLABORATOR`. A record from anyone else counts for nothing: it is listed in the round record as ignored, and it cannot stop a round. Each counted round record must have the title `Review round <k> of 3`, exactly one `Head:` line with a hash and exactly one `Result:` line with a result from the closed set of [round-comment.md](round-comment.md), and exactly one `Earlier records:` line (all three counts `1`); each counted head record must have the title `Head brought up to date`, exactly one `Head:` line with a hash and exactly one `Result:` line, `Result: clean`. A counted record that does not parse, or counted round numbers that are not exactly 1 to k with each number once, means the rounds cannot be counted: stop.
4. **Trusted records.** A counted record is trusted only when the allowlist is in force, its poster is on the allowlist and is not an author of the change, and it was never edited. When the allowlist is in force and a counted round record was posted by an identity that is not on it (for example after the allowlist changed), stop and send the pull request to maintainers: the count never restarts, and the lead cannot tell that round's standing. **Known limit:** with the allowlist in force, a collaborator outside it can stop rounds this way by posting a `## Review round` comment; that fails closed and goes to maintainers.
5. `<N>` is one more than the highest counted round number, or 1 when there is none. At most 3 rounds, and the count never restarts, including after new commits, a rebase or a reopened pull request (ADR 0047 item 3). If `<N>` would be 4 or more, run no round and post nothing: every open blocker and should-fix is before maintainers, and the pull request does not merge until they rule.
6. **Nothing new.** Run no round, and post nothing, only when the latest counted round record names `<head>`, its result is not `stopped`, it was never edited, it is trusted (step 5.4), and it was posted by the lead's own login (step 4) in an earlier run. In every other case the round runs: a record anyone else posted, the author's identity included, never stops a review.
7. **Scope.** Round 1 reviews the whole change against `<base>`. For rounds 2 and 3, `<since>` is the `Head:` hash of the latest trusted record (round or head update) whose result is a completed review (`clean`, `open findings` or `open findings, to maintainers`). The round reviews the whole change against `<base>`, as round 1 does, when there is no such record, when any counted round record has the result `stopped`, or when `git merge-base --is-ancestor <since> <head>` does not exit 0 (a rebase or force push). **Skill's own rule:** an untrusted record never narrows what a round reviews.
8. **Earlier findings.** For rounds 2 and 3, the earlier findings are every finding listed under "Surviving" in every counted earlier round record, each with the identifier it was first given (`R<k>-F<m>`); a finding listed in several records is one finding. Each must be re-verified this round (ADR 0047 item 3). **Skill's own rule:** findings from counted records that are not trusted are re-verified too: that only adds checks, and no such record can close a finding or narrow the scope.

## 6. Write the diff

Round 1, and a later round that reviews the whole change:

```sh
git --no-pager -c core.quotePath=false diff --no-color --no-renames --output="<d>/pr.diff" <base>...<head>; echo "exit $?"
git --no-pager -c core.quotePath=false diff --no-color --no-renames --numstat --output="<d>/numstat.txt" <base>...<head>; echo "exit $?"
awk -F '\t' '$1 == "-" && $2 == "-" { print $3 }' "<d>/numstat.txt" > "<d>/binary.txt"; echo "exit $?"
```

`<d>/binary.txt` lists the binary changed paths, whose content is not in a text diff; it goes to every reviewer.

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

Also write the description for the agents, so they need no `gh`: `gh pr view <n> --repo quiet-node/kexat --json title,body --jq '.title, .body' > "<d>/body.md"; echo "exit $?"`.

## 7. Decide the class and the panel

Follow [classes.md](classes.md). Write down the class of each changed path, the declared class from the pull request description, the derived and applied classes, the harness paths, the maintainer-approval line, and each lens with its model and effort.

## 8. Make the review checkout

```sh
git worktree add --detach ".claude/worktrees/review-<n>-<first 12 characters of head>" <head>; echo "exit $?"
```

Run it from the checkout where this session started, which step 3 showed is at `origin/main`. If the folder is left from an earlier run that did not finish, remove it first with `git worktree remove --force <dir>`. Step 3 refused every pull request that changes a `.claude/` path, a rules file, `.mcp.json` or a symbolic link, so every rules file and skill in `<dir>` is the same as at the merge base, a commit of `main`. Then run `git -C <dir> rev-parse HEAD`; it must print `<head>`.

## 9. Start the reviewers

For each lens of step 7, start one agent filled from [reviewer-prompt.md](reviewer-prompt.md), with the `model` and `effort` that [classes.md](classes.md) gives the lens. Start them all in one message so they run in parallel, and wait for every result. Never omit `model` or `effort`: an omitted one can be inherited from the lead's session.

**Answer form.** An answer is well formed when it follows the answer form of [reviewer-prompt.md](reviewer-prompt.md): the `Class:`, `Guard:` and `Cryptography:` lines, an `### Earlier` section with one verdict for each earlier finding, then `No findings.` or finding blocks with all six fields, and the final `[ran as: ...]` line. `No findings.` counts only inside a well-formed answer. A reviewer that errors, times out, returns empty text, answers `Wrong checkout:` or `Empty diff:`, or returns an answer not in that form is replaced once by a fresh agent for that lens, with the same model and effort, after the lead fixes any cause it can find in the review tooling. If the replacement also fails, the round result is `stopped`.

**What the lead sets aside.** A finding whose `Where:` field holds no `path:line` is not counted (ADR 0047 item 3); list it under Refuted with the reason "no path and line". Every other finding, including one the lead thinks lacks a concrete failure, goes on: the skeptic decides it.

**Escalation (ADR 0047 item 2).** Each reviewer re-derives the class. Compute the panel again from the highest class any reviewer gives, every `Guard: yes`, and every `Cryptography: yes` or `unsure`, as [classes.md](classes.md) says. If that adds a lens or moves the panel to Opus, start each added lens, and start again on Opus every lens that ran on Sonnet, in one message, and keep every finding already returned. Repeat until the panel no longer changes; it can change at most twice, because S3 with every added lens is the largest panel.

## 10. Start the skeptic

Start one more agent filled from [skeptic-prompt.md](skeptic-prompt.md), with `model: opus` and `effort: high`, when the round has at least one blocker or should-fix finding, or any earlier finding. Give it, numbered: every blocker and should-fix, every earlier finding a reviewer reports as not fixed (as a finding at its earlier level, with its earlier identifier), and every `fixed` verdict on an earlier finding (as a claim to confirm). It is never one of the reviewers of the round (ADR 0047 item 3). Notes do not go to it.

- A finding the skeptic confirms survives at its level.
- A finding it refutes is listed under Refuted with the skeptic's evidence. A refutation without recorded evidence (a command and its output, or a quoted line) does not count: the finding survives.
- A finding it downgrades to a note because the defect predates the change, shown on `origin/main`, is listed as a note. A downgrade on any other ground counts as confirmed at the original level.
- An earlier finding is verified fixed only when the skeptic confirms a `fixed` verdict, or refutes a `not fixed` report, each with evidence, and no `not fixed` report on it survives. An earlier finding with no reviewer verdict, or with a `fixed` verdict the skeptic does not confirm, is not verified.
- The skeptic's answer must follow the answer form of [skeptic-prompt.md](skeptic-prompt.md), with one entry for each item and the final `[ran as: ...]` line. A skeptic that errors, times out, returns empty text, answers `Empty diff:`, or returns an answer not in that form is replaced once by a fresh skeptic with every item that has no verdict. If the replacement also fails, the round result is `stopped`.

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
3. Run the form check of [round-comment.md](round-comment.md) on `<d>/round.md` and, when it exists, on `<d>/crypto.md`. A finding copied from an agent can hold a line that looks like a record line; put it on one line, inside its bullet, and check again. If `<d>/crypto.md` still fails, the result is `stopped` and it is not posted. **Skill's own rule:** this keeps agent text from forging the lines that step 5 and the review-record check read.
4. Immediately before posting, run the first check of step 11 again, and run the two `gh api graphql` commands of step 5.1 again into `<d>/comments-now.tsv` and `<d>/deleted-now.txt`. Then `cut -f1,4 "<d>/comments-now.tsv" | cmp -s - "<d>/snapshot.txt" && cmp -s "<d>/deleted-now.txt" "<d>/deleted.txt" && echo unchanged` must print `unchanged`. If the head moved, or any comment was added, edited or deleted since the snapshot, the result becomes `stopped` with the reason: fill the record again.
5. `gh pr comment <n> --repo quiet-node/kexat --body-file <d>/round.md`, then, when it exists and passed, `gh pr comment <n> --repo quiet-node/kexat --body-file <d>/crypto.md`. Never pass a comment as inline text. Round records live on the pull request, never in the repository (PD-58).
6. Leave `<dir>`, then `git worktree remove --force <dir>` from the checkout where this session started.

## 13. After the round

- **`open findings`:** hand the surviving findings to the author. The next round runs on the new head.
- **`open findings, to maintainers`:** the work waits for the maintainers' ruling. No round 4 runs.
- **`stopped`:** fix the cause if it lies in the review tooling, and run the next round while rounds remain; it reviews the whole change (step 5.7). Otherwise, or after round 3, the pull request goes to maintainers.
- **`clean`:** any later commit needs a new round, except a merge of `main` with no conflict whose tree equals the merge of the reviewed head with that `main` commit: follow [head-update-comment.md](head-update-comment.md). With no round left, the pull request goes to maintainers (ADR 0047 item 3).

**Merging is outside this skill (ADR 0047 item 6).** The automatic merge path is off until the rulesets and the review-record check are switched on; until then maintainers merge every pull request. The maintainer-approval list always needs maintainers: any harness path, `docs/adr/`, `docs/product/`, `docs/architecture/`, `docs/security/`, `docs/spikes/`, `Vectors/`, `vendor/`, `third_party/`, `Packaging/`, the removal or weakening of gate evidence, and every S3 change, declared or derived. An approval counts only for the head commit it was given on.
