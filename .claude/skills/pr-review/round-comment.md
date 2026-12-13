# Round record

The round record is posted on the pull request by the reviewing lead, never by the author of the change, and names the full head commit hash and the result (ADR 0047 item 5). Round records live on the pull request, never in the repository (PD-58). The lead writes the record to a file in `<d>` and posts it with `gh pr comment <n> --repo quiet-node/kexat --body-file <d>/round.md`.

**Skill's own rules for the form:**

- The first line stays `## Review round <N> of 3`, the `Earlier records:` line lists the comment ids (the first field of `comments.tsv`) of every earlier counted round record, comma-separated with no spaces, or `none` (step 5.2 of [SKILL.md](SKILL.md) checks them in later rounds), the `Head:` line holds the 40-character hash in backticks, and the `Result:` line holds one result word of the closed set below, alone on its line. Step 5 of [SKILL.md](SKILL.md) counts and parses rounds by these three lines.
- The closed set of results: `clean`, `open findings`, `open findings, to maintainers`, `stopped`. Only `clean` contains the word "clean", so a check that looks for the line `Result: clean` cannot match any other result.
- Each finding is one line of at most 2 short sentences. No praise, no recap, no em dash or en dash, no personal name.
- Identifiers: each new surviving finding gets `R<N>-F<m>`, numbered from 1 in this record. An earlier finding that is not fixed is listed under Surviving again with the identifier it was first given, never a new one, so a later round re-verifies it by that identifier.
- Notes: list at most 5 (PD-57): first the findings the skeptic downgraded because the defect predates the change, then the reviewers' notes in the lens order of [classes.md](classes.md) section 4 and finding order. State how many were returned. The lead orders them this way and does not choose among them.
- Write `None.` under a heading that has nothing.

## Form check

Run it on `<d>/round.md` before posting (step 12 of [SKILL.md](SKILL.md)). It counts record lines with and without leading whitespace:

```sh
awk '/^[ \t]*##[ \t]*[Rr]eview round/{r++} /^[ \t]*Head:/{h++} /^[ \t]*Result:/{s++} /^[ \t]*Earlier records:/{e++} /^## Review round /{r0++} /^Head: /{h0++} /^Result: /{s0++} /^Earlier records: ([0-9]+(,[0-9]+)*|none)$/{e0++} END{print r+0, h+0, s+0, e+0, r0+0, h0+0, s0+0, e0+0}' "<d>/round.md"
```

`<d>/round.md` passes only when it prints `1 1 1 1 1 1 1 1` and its first line is `## Review round <N> of 3`. The cryptography review record `<d>/crypto.md` passes only when the same command, run on it, prints `0 0 0 0 0 0 0 0`.

## Template

```markdown
## Review round <N> of 3

Head: `<head, all 40 characters>`
Base: `<base, all 40 characters>`
Earlier records: <the comment ids of every earlier counted round record, comma-separated, from the step 5 snapshot | none>
Scope: <whole change against the base | commits since `<since>`>; earlier findings re-verified: <count | none, round 1>.
Class: declared <S-class or none>; paths <S-classes, or "path-to-class check unavailable: S3">; panel <highest re-derived S-class>; applied <S-class>.
Panel: <lens> (<model>, <effort>), ... Skeptic (Opus, high): <ran | not needed, no blocker or should-fix>.
Maintainer approval by paths: <required: reason, ADR 0047 item 6 | not required by paths>.
Posted by: `<login>`, <on the reviewer allowlist and not an author of the change | counts for nothing for the review-record check: <the reviewer allowlist is not in force (absent, empty or invalid) | the poster is an author of the change>, ADR 0047 item 5>.
Ignored records: <links to `## Review round` comments from posters who are not owners, members or collaborators | none>.

### Earlier findings
- `R<k>-F<m>` <level> `<path>:<line>`: <verified fixed: evidence | not fixed: surviving below | not verified>.

### Surviving (<count>)
- `<R<N>-F<m> for a new finding | its first identifier for an earlier one>` **<blocker | should-fix>** `<path>:<line>` (<lens>; predates: <yes | no>): <failure>. Evidence: <evidence>.

### Refuted (<count>)
- <level> `<path>:<line>` (<lens>): <finding>. Refuted: <the skeptic's evidence>.

### Notes (<listed> of <returned>)
- `<path>:<line>` (<lens>): <note>. <Downgraded from <level>: predates the change, shown on `origin/main`.>

Result: <clean | open findings | open findings, to maintainers | stopped>
<For any result other than clean, one line: what is open, or what step could not complete.>
```

## Review stopped before the round

When a step before the reviewers start cannot complete (step 9 of [SKILL.md](SKILL.md)), the lead posts this comment instead, from a file in the same way, when it can still post. It is not a round and does not count toward the cap: its first line does not start with `## Review round`. If even posting fails, the lead tells the maintainers through the session that started it.

```markdown
## Review stopped

Head: `<head, all 40 characters, or "not pinned">`
Step: <the step of the pr-review skill that could not complete>.
Cause: <the command and what it printed, in 1 line>.

No round was run, and this comment records no round result.
```
