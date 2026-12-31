#!/bin/bash
# Tries install.sh on a GitHub-hosted Mac with the packed programs: a first install, an update that keeps the logins, and three updates that fail and
# leave the earlier programs in place. Only the download is replaced by files of this machine.
#
# The first install takes the packed file as it is. The other builds are changed copies of it.
#
# Usage: try_trial_install.sh INSTALLER FOLDER TAG, FOLDER holds kexat-TAG-aarch64-apple-darwin.tar.gz and its .sha256.
set -euo pipefail

[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "This runs on a GitHub-hosted machine only."; exit 1; }
work=$(mktemp -d "$RUNNER_TEMP/install.XXXXXX")
app=$HOME/kexat-app
password=made-up-$RANDOM-$RANDOM

fail() { echo "FAIL $1"; exit 1; }

name_of() { echo "kexat-$1-aarch64-apple-darwin"; }

# The programs under the tag $1, which differ from the packed ones in their signature only.
build() {
  cp -R "$work/$(name_of "$tag")" "$work/$(name_of "$1")"
  for program in kexat kexatd; do codesign --force --sign - --options runtime --identifier "$program-$1" "$work/$(name_of "$1")/$program" 2>/dev/null; done
}

pack() {
  (cd "$work" && tar -czf "$(name_of "$1").tar.gz" "$(name_of "$1")" && shasum -a 256 "$(name_of "$1").tar.gz" >"$(name_of "$1").tar.gz.sha256")
}

# Runs the installer as the line for the owner does, from a pipe. Its last line starts it, so the other download goes in before that line.
install() {
  [ "$(tail -n 1 "$installer")" = main ] || fail "the last line of the installer is not main"
  {
    sed '$d' "$installer"
    cat <<END
fetch() {
  case \$1 in
    'https://api.github.com/repos/quiet-node/kexat/releases?per_page=1') printf '[\n  {\n    "tag_name": "$1",\n' >"\$2" ;;
    https://github.com/quiet-node/kexat/releases/download/$1/*) cp "$work/\${1##*/}" "\$2" ;;
    *) return 1 ;;
  esac
}
main
END
  } | sh
}

# The programs of the tag $1 are installed, they run, and the login is there.
is_installed() {
  for program in kexat kexatd; do cmp -s "$work/$(name_of "$1")/$program" "$app/$program" || fail "$2: other programs are installed"; done
  [ "$("$app/kexat" get first)" = "$password" ] || fail "$2: the login is not there"
  [ "$(pgrep -x kexatd | wc -l)" -eq 1 ] || fail "$2: not exactly one kexatd runs"
  [ ! -e "$app.new" ] && [ ! -e "$app.old" ] || fail "$2: something is left behind"
  echo "pass $2"
}

installer=$1
packed=$2
tag=$3
cp "$packed/$(name_of "$tag").tar.gz" "$packed/$(name_of "$tag").tar.gz.sha256" "$work/"
tar -xzf "$work/$(name_of "$tag").tar.gz" -C "$work"
for other in v9.0.1 v9.0.2 v9.0.3 v9.0.4; do build "$other"; done
printf '#!/bin/bash\nexit 1\n' >"$work/$(name_of v9.0.2)/kexatd"
# It works with the empty vault of the installer and fails with the real one.
printf '#!/bin/bash\n[ "$HOME" = "%s" ] && exit 1\nexec "%s"\n' "$HOME" "$work/$(name_of v9.0.1)/kexatd" >"$work/$(name_of v9.0.3)/kexatd"
for other in v9.0.1 v9.0.2 v9.0.3 v9.0.4; do pack "$other"; done
echo damaged >>"$work/$(name_of v9.0.4).tar.gz"

[ ! -e "$HOME/kexat-demo" ] || fail "a vault is there already"
install "$tag" || fail "first install"
"$app/kexat" setup
printf '%s' "$password" | "$app/kexat" add first --username me
is_installed "$tag" "first install"
install v9.0.1 || fail "update"
is_installed v9.0.1 "an update keeps the login"
if install v9.0.2; then fail "a build that does not start was installed"; fi
is_installed v9.0.1 "a build that does not start changes nothing"
if install v9.0.3; then fail "a build that cannot open the vault was installed"; fi
is_installed v9.0.1 "the earlier build comes back"
if install v9.0.4; then fail "a damaged download was installed"; fi
is_installed v9.0.1 "a damaged download changes nothing"
"$app/kexat" stop
install "$tag" || fail "update while kexatd is stopped"
is_installed "$tag" "an update while kexatd is stopped"
"$app/kexat" stop
rm -rf "$HOME/kexat-demo" "$HOME/kexat-app"
