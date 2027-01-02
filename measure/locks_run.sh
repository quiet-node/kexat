#!/usr/bin/env bash
# Not for merge (#744). Does the limit on locked memory explain the red test of kexat-store?
# Usage: locks_run.sh <name of the code under test>. Run it after the test programs are built.
set -uo pipefail
code=$1
work=$RUNNER_TEMP/locks
mkdir -p "$work"
gcc -O2 -shared -fPIC -o "$work/locks.so" measure/locks.c -ldl || exit 1

program() { # The newest test program of this crate that lists tests.
  local file
  while read -r file; do
    if timeout 10 "$file" --list 2>/dev/null < /dev/null | grep -q ': test$'; then
      echo "$file"
      return
    fi
  done < <(find target/debug -type f -executable -name "$1-*" -printf '%T@ %p\n' | sort -rn | cut -d' ' -f2-)
}
store=$(program kexat_store)
core=$(program kexatd)
[ -n "$store" ] && [ -n "$core" ] || { echo "::error::A test program is missing."; exit 1; }
refused=login::tests::a_write_that_the_system_refuses_loses_no_confirmed_login
large=tables::tests::damaged::damaged_input_rows
kill=login::tests::a_kill_at_any_point_loses_no_confirmed_login

# rounds <label> <limit in kB, the normal one or a smaller one> <rounds> <at the same time> <arguments of the program...>
rounds() {
  local label=$1 limit=$2 count=$3 width=$4 round ran=0 began=$SECONDS
  shift 4
  local folder=$work/$label
  mkdir -p "$folder"
  for ((round = 1; round <= count; round++)); do
    (
      ulimit -l "$limit" || exit 1
      ulimit -l > "$folder/$round.limit"
      mkdir -p "$folder/$round.tmp"
      TMPDIR=$folder/$round.tmp LOCKS_LOG=$folder/$round.locks LD_PRELOAD=$work/locks.so \
        timeout 200 "$@" > "$folder/$round.out" 2>&1
      echo "$?" > "$folder/$round.status"
      touch "$folder/$round.locks"
    ) &
    ran=$round
    if ((round % width == 0)); then
      wait
      # Enough to see the cause. The time is for a slow machine.
      if [ "$(cat "$folder"/*.out | grep -c 'SECOND OPEN FAILED')" -ge 5 ] || ((SECONDS - began > 330)); then break; fi
    fi
  done
  wait
  echo "== $code, $label: $ran of $count rounds ran in $((SECONDS - began)) s, limit $(sort -u "$folder"/*.limit | tr '\n' ' ')kB"
  echo "rounds that failed:            $(cat "$folder"/*.status | grep -vc '^0$')"
  echo "refused locks by errno and size (12 is ENOMEM, 11 is EAGAIN; 32 bytes: a key, 67: the text of a key, 128 and 1024: passwords):"
  cat "$folder"/*.locks | grep '^REFUSED' | awk '{print $4, $5}' | sort | uniq -c | sort -rn | head -12
  echo "opens that failed after the refused write, each with the open in a process of its own after it:"
  cat "$folder"/*.out | grep -o 'SECOND OPEN FAILED.*' | sort | uniq -c | sort -rn | head -20
  echo "panics:"
  cat "$folder"/*.out | grep -A1 'panicked at' | grep -v '^--' | sed -E 's/\([0-9]+\) //' | sort | uniq -c | sort -rn | head -12
  local example
  example=$(grep -l 'SECOND OPEN FAILED' "$folder"/*.out | head -1)
  if [ -n "$example" ]; then
    echo "one such round, its refused small locks and its output:"
    grep -E '^REFUSED.* bytes=(32|67|128) ' "${example%.out}.locks" | head -5
    grep 'SECOND OPEN' "$example"
  fi
}

each() {
  local binary=$1 name number=0
  mkdir -p "$work/each"
  for name in $("$binary" --list 2>/dev/null | sed -n 's/: test$//p'); do
    if [ "$name" = "$kill" ]; then continue; fi
    number=$((number + 1))
    (
      echo "$BASHPID" > "$work/each/$number.pid"
      export LOCKS_PEAK=1 LOCKS_LOG=$work/each/$number LD_PRELOAD=$work/locks.so
      exec "$binary" --exact "$name" > /dev/null 2>&1
    )
    # Other tests share the process with this number; a child has a limit of its own.
    awk -v name="$name" -v first="$(cat "$work/each/$number.pid")" '/^REFUSED/ { refused++ } /^PEAK/ {
        split($2, pid, "="); split($6, lock, "="); kb = lock[2] + 0
        if (pid[2] == first) { if (kb > own) own = kb } else if (kb > child) child = kb
      } END { printf "%6d kB here, %6d kB in a child, %d refused: %s\n", own, child, refused, name }' \
      <(touch "$work/each/$number"; cat "$work/each/$number")
  done | sort -rn | head -14
}

for limit in 8192 4096; do
  rounds "two-tests-$limit" "$limit" 48 4 "$store" --exact "$refused" "$large" --test-threads 2
done
rounds whole-store-8192 8192 10 2 "$store" --skip "$kill" --test-threads 4
rounds whole-kexatd-8192 8192 6 2 "$core" --test-threads 4
echo "== $code: the most locked memory of each test, each alone in its process, and how many locks the limit of $(ulimit -l) kB refused"
each "$store"
each "$core"
