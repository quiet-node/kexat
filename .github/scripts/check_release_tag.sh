#!/bin/bash
# Decides whether a tag may start a release (PRD PD-97 (c)). It must be an annotated tag with a signature that GitHub shows as verified, its commit must be
# on main, the Harness workflow must have passed on that commit after its merge, with the item check of ADR 0045 in it, the long run with damaged input must
# have passed on it, and its number must be the highest one, because install.sh takes the newest release. Prints the commit; any other answer ends with an
# error.
#
# Usage: check_release_tag.sh REPOSITORY TAG
set -euo pipefail

repository=$1
tag=$2

refuse() { echo "::error::$1" >&2; exit 1; }

[[ $tag =~ ^v0\.0\.([1-9][0-9]{0,3})$ ]] || refuse "The tag is not v0.0. and a number up to 9999. This workflow releases trial versions only."
number=${BASH_REMATCH[1]}

read -r kind object < <(gh api "repos/$repository/git/ref/tags/$tag" --jq '.object | "\(.type) \(.sha)"') || refuse "The tag could not be read."
[ "$kind" = tag ] || refuse "The tag is not an annotated tag, so it has no signature."
read -r verified name kind commit < <(gh api "repos/$repository/git/tags/$object" --jq '"\(.verification.verified) \(.tag) \(.object.type) \(.object.sha)"') ||
  refuse "The tag object could not be read."
[ "$verified" = true ] || refuse "GitHub does not show the signature of the tag as verified."
[ "$name" = "$tag" ] || refuse "The signed name differs from the name of the tag."
[ "$kind" = commit ] || refuse "The tag does not name a commit."

place=$(gh api "repos/$repository/compare/$commit...main" --jq .status) || refuse "The commit could not be compared with main."
[ "$place" = ahead ] || [ "$place" = identical ] || refuse "The commit is not on main."

# The run after the merge, by the Harness workflow and not by another one with a job of the same name.
run=$(gh api "repos/$repository/actions/workflows/harness.yml/runs?head_sha=$commit&event=push&branch=main" --jq '.workflow_runs[0] | "\(.head_sha) \(.conclusion) \(.id)"') ||
  refuse "The runs of the Harness workflow could not be read."
[[ $run =~ ^"$commit success "([0-9]+)$ ]] || refuse "The Harness workflow has not passed on the commit after its merge."

# A run without this step is green as well, so the step itself has to be there.
item=$(gh api --paginate "repos/$repository/actions/runs/${BASH_REMATCH[1]}/jobs" --jq '.jobs[] | select(.name | startswith("rust (macos-26")) | .steps[] | select(.name == "Item check of the workspace") | .conclusion') ||
  refuse "The jobs of the Harness workflow could not be read."
[ "$item" = success ] || refuse "The Harness workflow has not made the item check of the workspace."

# The item check reads the code with a nightly compiler, which has to be of the version that builds the release (ADR 0054).
file() { gh api "repos/$repository/contents/$1?ref=$commit" --jq '.content | @base64d'; }
nightly=$(file .github/item-check/nightly.txt) || refuse "The compiler of the item check could not be read."
toolchain=$(file rust-toolchain.toml) || refuse "The compiler of the release could not be read."
[[ $nightly =~ ^nightly-[0-9]{4}-[0-9]{2}-[0-9]{2}\ ([0-9]+\.[0-9]+)\.[0-9]+$ ]] || refuse "The compiler of the item check is not written as expected."
[ "${BASH_REMATCH[1]}" = "$(sed -n 's/^channel = "\([0-9]*\.[0-9]*\)\.[0-9]*"$/\1/p' <<<"$toolchain")" ] || refuse "The item check and the release use different versions of the compiler."

# Started by hand on main. Its last job is green only when each decoder had its full run.
runs=$(gh api "repos/$repository/actions/workflows/damaged-input.yml/runs?head_sha=$commit&event=workflow_dispatch&branch=main" --jq '.workflow_runs[0] | "\(.head_sha) \(.conclusion)"') ||
  refuse "The runs with damaged input could not be read."
[ "$runs" = "$commit success" ] || refuse "The run with damaged input has not passed on the commit."

tags=$(gh api --paginate "repos/$repository/git/matching-refs/tags/v0.0." --jq '.[].ref') || refuse "The other tags could not be read."
grep -qxF "refs/tags/$tag" <<<"$tags" || refuse "The list of tags does not hold this one."
while read -r other; do
  [ "$other" != "refs/tags/$tag" ] || continue
  [[ $other =~ ^refs/tags/v0\.0\.([1-9][0-9]{0,3})$ ]] || refuse "Another tag has a name that cannot be compared."
  [ "${BASH_REMATCH[1]}" -lt "$number" ] || refuse "Another tag has a higher number."
done <<<"$tags"

echo "$commit"
