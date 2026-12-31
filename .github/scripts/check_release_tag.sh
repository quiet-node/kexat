#!/bin/bash
# Decides whether a tag may start a release (PRD PD-97 (c)). It must be an annotated tag with a signature that GitHub shows as verified, its commit must be
# on main, and the Harness workflow must have passed on that commit after its merge. Prints the commit; any other answer ends with an error.
#
# Usage: check_release_tag.sh REPOSITORY TAG
set -euo pipefail

repository=$1
tag=$2

refuse() { echo "::error::$1" >&2; exit 1; }

[[ $tag =~ ^v0\.0\.[1-9][0-9]*$ ]] || refuse "The tag is not v0.0. and a number. This workflow releases trial versions only."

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
runs=$(gh api "repos/$repository/actions/workflows/harness.yml/runs?head_sha=$commit&event=push&branch=main" --jq '.workflow_runs[0] | "\(.head_sha) \(.conclusion)"') ||
  refuse "The runs of the Harness workflow could not be read."
[ "$runs" = "$commit success" ] || refuse "The Harness workflow has not passed on the commit after its merge."

echo "$commit"
