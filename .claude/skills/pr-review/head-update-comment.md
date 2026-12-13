# Comment for a push that only merges `main`

"A merge of `main` that had no conflict, whose tree equals the result of merging the reviewed head commit with that `main` commit, keeps the clean state. Any other commit needs a new round; if no round is left, the pull request goes to maintainers." (ADR 0047 item 3)

The lead of this step is not an author of the change, as in step 1 of [SKILL.md](SKILL.md), and reads the records as steps 4 and 5 of [SKILL.md](SKILL.md) do. Only trusted records (step 5.4 of [SKILL.md](SKILL.md)) carry a clean state. While the reviewer allowlist is not in force (absent, empty or invalid) no record is trusted, so this rule does not apply yet: a merge of `main` needs a new round while rounds remain, and with no round left the pull request goes to maintainers.

- `<round>`: the `Head:` hash of the latest trusted round record, whose result must be `clean`. If it is not `clean`, this rule does not apply: run a new round.
- `<clean>`: the last recorded head, which is the `Head:` hash of the latest trusted `## Head brought up to date` comment posted after that round, or `<round>` when there is none. So a second merge of `main` is checked against the first one.
- `<new>`: the head now, `gh pr view <n> --repo quiet-node/kexat --json headRefOid --jq .headRefOid`, all 40 characters.

## Checks

Run `git fetch origin main "pull/<n>/head"`, then:

1. `git rev-list --parents -n 1 <new>` prints exactly three hashes: `<new>`, `<clean>`, and a second parent `<p2>`. Any other shape is not a merge of `main` into the last recorded head.
2. `git merge-base --is-ancestor <p2> origin/main; echo "exit $?"` prints `exit 0`: the second parent is a commit of `main`.
3. `git merge-tree --write-tree <clean> <p2>; echo "exit $?"` prints one tree hash and `exit 0` (no conflict), and that hash equals the output of `git rev-parse '<new>^{tree}'`: nothing was added to the merge.

If any check fails or cannot run, the clean state does not carry over: run a new round while rounds remain (step 5 of [SKILL.md](SKILL.md) counts it), or, with no round left, the pull request goes to maintainers. A maintainer approval given on an earlier head does not carry over either: it counts only for the head commit it was given on (ADR 0047 item 6).

## Template

Before posting, run the checks of step 12.4 of [SKILL.md](SKILL.md) (head unchanged; no comment added, edited or deleted since the step 5 snapshot), and the form check of [round-comment.md](round-comment.md) on the file, which must print `0 1 1 0 0 1 1 0` with the first line `## Head brought up to date`. Write it to a file in `<d>` and post it with `gh pr comment <n> --repo quiet-node/kexat --body-file <d>/head-update.md`. The first line stays `## Head brought up to date`, and the `Head:` and `Result:` lines keep the form of [round-comment.md](round-comment.md): the next merge of `main` is checked against the hash this comment records.

```markdown
## Head brought up to date

Head: `<new, all 40 characters>`
Reviewed head: `<round>`, clean in <link to the round record>.
Parents: `<clean>` and `<p2>`, which is a commit of `main`.
Tree: `git merge-tree --write-tree <clean> <p2>` gives `<tree>`, the tree of the new head: no conflict, nothing added (ADR 0047 item 3).
Posted by: `<login>`, on the reviewer allowlist and not an author of the change (ADR 0047 item 5).

Result: clean
```
