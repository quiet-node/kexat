#!/usr/bin/env bash
# The long run of the tests with damaged input: every decoder of the workspace gets input that is changed at random (crates/damaged_input.rs).
#
# Usage, in a job of damaged-input.yml, in the root folder of the checkout:
#   damaged_input.sh list             compares the tests with the list of the workspace and prints that list as JSON for the matrix of the workflow
#   damaged_input.sh run NAME FLOOR   runs one test for KEXAT_DAMAGE_SECONDS from the start KEXAT_DAMAGE_START; fewer cases than FLOOR are a failure
#
# The list is crates/damaged_input.txt, outside .github, so that a new decoder comes in one change with its line. Each line holds a test and the smallest number of cases that counts as a run. A test has a name that begins with damaged_input_, and the name of its decoder follows. One that is not on the list ends the run, and so does a line without a test. A decoder that has no such test is not found here; the review of its code has to ask for one. Each test program is started with --list, so none may set harness = false.
# A failure names the decoder and nothing of the input, because the log is public (ADR 0054).
set -euo pipefail
shopt -s inherit_errexit

stop() { echo "::error::$1" >&2; exit 1; }

# Prints each test with damaged input and its program.
tests() {
  local programs program names
  programs=$(bash .github/scripts/start_cargo.sh cargo test --workspace --locked --no-run --message-format json-render-diagnostics | jq -r 'select(.executable != null and .profile.test) | .executable')
  while IFS= read -r program; do
    names=$("$program" --list --format terse)
    sed -n "s|^\(.*damaged_input_[a-z0-9_]*\): test\$|\1 $program|p" <<< "$names"
  done <<< "$programs"
}

case "${1-}" in
  list)
    wanted=$(sed '/^#/d' crates/damaged_input.txt | sort)
    found=$(tests | cut -d ' ' -f 1 | sort)
    [ "$found" = "$(cut -d ' ' -f 1 <<< "$wanted")" ] || stop "crates/damaged_input.txt does not name exactly the tests of the workspace, which are: ${found//$'\n'/, }"
    [ -n "$found" ] && ! grep -qvE '^[A-Za-z0-9_:]+ [1-9][0-9]*$' <<< "$wanted" || stop "A line of crates/damaged_input.txt does not hold a test and a number of cases."
    jq -cRn '[inputs | split(" ") | {test: .[0], floor: .[1]}]' <<< "$wanted"
    ;;
  run)
    program=$(tests | sed -n "s|^$2 ||p")
    [ -f "$program" ] || stop "No program, or more than one, holds the test $2."
    output=$(ulimit -v 1048576; timeout "$((KEXAT_DAMAGE_SECONDS + 300))" "$program" --exact "$2" --nocapture) || stop "The test $2 has failed."
    cases=$(sed -n "s/^.*damaged input, ${2##*damaged_input_}: \([0-9][0-9]*\) cases$/\1/p" <<< "$output")
    echo "$2: ${cases:-no} cases"
    [[ $cases =~ ^[0-9]+$ ]] && [ "$cases" -ge "$3" ] || stop "The test $2 has tried fewer than $3 cases."
    ;;
  *) stop "Usage: damaged_input.sh list | run NAME FLOOR" ;;
esac
