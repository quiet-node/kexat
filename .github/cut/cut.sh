#!/bin/bash
# Ends the installer before each of its commands, in a home folder with stand-ins for the programs, and checks what is there after the next run.
# Usage: cut.sh INSTALLER WORK PARTS   all commands, in PARTS parts side by side, and a check that none is missing
#        cut.sh part WORK NUMBER PARTS one part: command NUMBER, NUMBER + PARTS and so on until the installer comes to its end
set -u
own=$(cd "$(dirname "$0")" && pwd -P)

make() { # version, behaviour
  n=kexat-$1-aarch64-apple-darwin
  mkdir -p "$work/w/$n"
  sed "s/VERSION/$1/g; s/MODE/$2/g" "$own/stub" >"$work/w/$n/kexat"
  chmod +x "$work/w/$n/kexat"
  echo x >"$work/w/$n/kexatd"
  tar -czf "$work/rel/$n.tar.gz" -C "$work/w" "$n"
  sed -e "s/^VERSION=\$/VERSION=v0.0.${1#v}/" -e "s/kexat-\$VERSION-aarch/kexat-$1-aarch/" -e "s/^SHA256=\$/SHA256=$(shasum -a 256 "$work/rel/$n.tar.gz" | cut -d ' ' -f 1)/" \
    -e "s#^PATH=.*#PATH=$work/bin:/usr/bin:/bin:/usr/sbin:/sbin#" "$installer" >"$work/i-$1.sh"
}
ends() { for f in "$H/kexat-demo/pid" "$H/kexat-app.new/try/kexat-demo/pid"; do [ -e "$f" ] && kill "$(cat "$f")" 2>/dev/null; done; true; }
fresh() { # version 1 is installed and runs with one login
  ends
  rm -rf "$H"
  mkdir -p "$H"
  HOME=$H sh "$work/i-v1.sh" >"$H.log" 2>&1 || { echo "FAIL first installation"; tail -2 "$H.log"; }
  HOME=$H "$H/kexat-app/kexat" setup
  echo login >"$H/kexat-demo/data/l"
}
cut_at() { # command, signal: update to version 2
  HOME=$H bash -T -c 'n=0; set +u; trap "n=\$((n+1)); [ \$n -eq '"$1"' ] && kill -'"$2"' \$\$" DEBUG; . "$0"' "$work/i-v2.sh" >"$H.log" 2>&1
}
works() { # name, allowed versions, what else must not be left
  b=$(grep -o '^# v[0-9]' "$H/kexat-app/kexat" 2>/dev/null | tr -d '# ')
  [[ " $2 " == *" $b "* ]] || { echo "FAIL $1: version '$b'"; return; }
  found=$(HOME=$H "$H/kexat-app/kexat" list 2>&1)
  [ "$found" = login ] || { echo "FAIL $1: $found"; return; }
  for x in new old ${3-lock}; do [ -e "$H/kexat-app.$x" ] && { echo "FAIL $1: .$x left"; return; }; done
  echo "ok $1 ($b)"
}

if [ "$1" = part ]; then
  work=$2 H=$2/homes/x$3
  for ((n = $3; n <= 2000; n += $4)); do
    fresh; cut_at $n KILL 2>/dev/null
    [ $? -eq 137 ] || { echo "end at $n"; break; }
    HOME=$H sh "$work/i-v3.sh" >"$H.log" 2>&1 && echo "FAIL $n: a bad build was installed"
    grep -q 'still in' "$H.log" || { echo "FAIL $n, message:"; tail -2 "$H.log"; }
    works "$n bad" "v1 v2"
    fresh; cut_at $n KILL 2>/dev/null
    HOME=$H sh "$work/i-v2.sh" >"$H.log" 2>&1 || { echo "FAIL $n: once more"; tail -3 "$H.log"; }
    works "$n again" v2
    fresh; cut_at $n TERM 2>/dev/null
    works "$n interrupted" "v1 v2" ""
  done
  ends
  exit 0
fi

installer=$1 work=$2 parts=$3
mkdir -p "$work/rel" "$work/homes" "$work/bin"
work=$(cd "$work" && pwd -P)
cp "$own"/both/* "$work/bin/"
[ "$(uname)" = Darwin ] || cp "$own"/linux/* "$work/bin/"
sed "s#RELEASES#$work/rel#" "$own/both/curl" >"$work/bin/curl"
chmod +x "$work"/bin/*
make v1 good; make v2 good; make v3 noopen
for ((k = 1; k <= parts; k++)); do bash "$0" part "$work" $k "$parts" >"$work/out-$k" 2>&1 & done
wait
cat "$work"/out-*
grep -h FAIL "$work"/out-* && exit 1
[ "$(cat "$work"/out-* | grep -c '^end at ')" -eq "$parts" ] || { echo "FAIL a part did not come to the end"; exit 1; }
last=$(cat "$work"/out-* | sed -n 's/^end at //p' | sort -n | head -1)
[ "$last" -gt 100 ] || { echo "FAIL the installer has only $last commands"; exit 1; }
for ((n = 1; n < last; n++)); do
  for case in bad again interrupted; do cat "$work"/out-* | grep -q "^ok $n $case " || { echo "FAIL $n $case is missing"; exit 1; }; done
done
echo "All of the $((last - 1)) places: the next run repaired the installation, and a bad build changed nothing."
