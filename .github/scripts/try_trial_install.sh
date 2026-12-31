#!/bin/bash
# Tries the one step that installs and updates Kexat 0.0.1, on a GitHub-hosted Mac: a first install, an update that keeps the logins, and two updates
# that fail and bring the earlier programs back.
#
# Usage: try_trial_install.sh FOLDER, the unpacked archive with install, kexat, kexatd and README.txt.
set -euo pipefail

[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "This runs on a GitHub-hosted machine only."; exit 1; }
work=$(mktemp -d "$RUNNER_TEMP/install.XXXXXX")
app=$HOME/kexat-app
password=made-up-$(uuidgen)

fail() { echo "FAIL $1"; exit 1; }

# A build that differs from the first one in its signature only.
build() {
  cp -R "$2" "$work/$1"
  codesign --force --sign - --options runtime --identifier "$1" "$work/$1/kexat" "$work/$1/kexatd" 2>/dev/null
}

# The installed kexat is that of the build $1, it runs, and it still has the login.
is_installed() {
  cmp -s "$work/$1/kexat" "$app/kexat" && cmp -s "$work/$1/kexatd" "$app/kexatd" || fail "$2: other programs are installed"
  [ "$("$app/kexat" get first)" = "$password" ] || fail "$2: the login is not there"
  [ "$(pgrep -x kexatd | wc -l)" -eq 1 ] || fail "$2: not exactly one kexatd runs"
  [ ! -e "$app.new" ] && [ ! -e "$app.old" ] || fail "$2: something is left behind"
  echo "pass $2"
}

build one "$1"
build two "$1"
build no-start "$1"
build no-open "$1"
printf '#!/bin/bash\nexit 1\n' >"$work/no-start/kexatd"
codesign --force --sign - "$work/no-start/kexatd" 2>/dev/null
# It works with the empty vault of the trial and fails with the real one.
printf '#!/bin/bash\n[ "$HOME" = "%s" ] && exit 1\nexec "%s"\n' "$HOME" "$work/two/kexatd" >"$work/no-open/kexatd"
codesign --force --sign - "$work/no-open/kexatd" 2>/dev/null

[ ! -e "$HOME/kexat-demo" ] || fail "a vault is there already"
bash "$work/one/install" || fail "first install"
"$app/kexat" setup
printf '%s' "$password" | "$app/kexat" add first --username me
is_installed one "first install"
bash "$work/two/install" || fail "update"
is_installed two "an update keeps the login"
if bash "$work/no-start/install"; then fail "a build that does not start was installed"; fi
is_installed two "a build that does not start changes nothing"
if bash "$work/no-open/install"; then fail "a build that cannot open the vault was installed"; fi
is_installed two "the earlier build comes back"
"$app/kexat" stop
bash "$work/one/install" || fail "update while kexatd is stopped"
is_installed one "an update while kexatd is stopped"
"$app/kexat" stop
rm -rf "$HOME/kexat-demo"
