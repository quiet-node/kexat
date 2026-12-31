#!/bin/bash
# Tries the files of a trial release on a GitHub-hosted Mac with the line that installs them: a first install, an update that keeps the logins, and
# failures that leave the earlier programs in place. The line and the files are those that get published. Only the address github.com leads to this
# machine, by a settings file of curl, because the release does not exist yet.
#
# Usage: try_trial_install.sh SOURCE FOLDER TAG LINE [OLDER], SOURCE is install.sh of the repository, FOLDER holds the files of the release, and LINE
# installs it. OLDER holds the programs of an earlier build, whose vault the release has to open.
set -euo pipefail

[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "This runs on a GitHub-hosted machine only."; exit 1; }
source_file=$1
packed=$2
tag=$3
line=$4
older=${5:-}
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d "$RUNNER_TEMP/install.XXXXXX")
releases=$work/web/quiet-node/kexat/releases/download
app=$HOME/kexat-app
password=made-up-$RANDOM-$RANDOM

fail() { echo "FAIL $1"; exit 1; }

name_of() { echo "kexat-$1-aarch64-apple-darwin"; }

# The programs under the tag $1, which differ from the packed ones in their signature only.
build() {
  cp -R "$work/$(name_of "$tag")" "$work/$(name_of "$1")"
  for program in kexat kexatd; do codesign --force --sign - --options runtime --identifier "$program-$1" "$work/$(name_of "$1")/$program" 2>/dev/null; done
}

# Makes the release $1 of the programs under that tag.
release() {
  mkdir "$releases/$1"
  bash "$here/make_trial_release.sh" "$source_file" "$work" "$1" "$releases/$1" >"$work/line-$1"
}

# Runs the line $1 in the shell that Terminal opens.
install() { zsh -c "$1"; }

# The programs of the tag $1 are installed, they run, and the login is there.
is_installed() {
  for program in kexat kexatd; do cmp -s "$work/$(name_of "$1")/$program" "$app/$program" || fail "$2: other programs are installed"; done
  [ "$(cat "$app/version.txt")" = "$1" ] || fail "$2: another version is written down"
  [ "$("$app/kexat" get first)" = "$password" ] || fail "$2: the login is not there"
  [ "$(pgrep -x kexatd | wc -l)" -eq 1 ] || fail "$2: not exactly one kexatd runs"
  [ ! -e "$app.new" ] && [ ! -e "$app.old" ] && [ ! -e "$app.lock" ] || fail "$2: something is left behind"
  echo "pass $2"
}

# The line $1 has to fail and to leave the programs of the tag $2.
changes_nothing() {
  if install "$1"; then fail "$3 was installed"; fi
  is_installed "$2" "$3 changes nothing"
}

mkdir -p "$releases"
cp -R "$packed" "$releases/$tag"
tar -xzf "$packed/$(name_of "$tag").tar.gz" -C "$work"
for other in v9.0.1 v9.0.2 v9.0.3 v9.0.4 v9.0.5 v9.0.6 v9.0.7 v9.0.8 v9.0.9; do build "$other"; done
printf '#!/bin/bash\nexit 1\n' >"$work/$(name_of v9.0.2)/kexatd"
# It works with the empty vault of the installer and fails with the real one.
printf '#!/bin/bash\n[ "$HOME" = "%s" ] && exit 1\nexec "%s"\n' "$HOME" "$work/$(name_of v9.0.1)/kexatd" >"$work/$(name_of v9.0.3)/kexatd"
for other in v9.0.1 v9.0.2 v9.0.3 v9.0.4 v9.0.5 v9.0.6 v9.0.7 v9.0.8 v9.0.9; do release "$other"; done
if [ -n "$older" ]; then
  build v9.0.0
  cp "$older/kexat" "$older/kexatd" "$work/$(name_of v9.0.0)/"
  release v9.0.0
fi
echo changed >>"$releases/v9.0.4/$(name_of v9.0.4).tar.gz"
echo "# changed" >>"$releases/v9.0.5/install.sh"
head -c 3000 "$releases/v9.0.6/install.sh" >"$work/cut" && mv "$work/cut" "$releases/v9.0.6/install.sh"
mv "$releases/v9.0.7" "$work/not-published"

# A server with a certificate for github.com that only this curl setting accepts. Both end with this script.
[ ! -e "$HOME/.curlrc" ] || fail "curl has settings already"
printf '[req]\ndistinguished_name=n\nx509_extensions=e\nprompt=no\n[n]\nCN=github.com\n[e]\nsubjectAltName=DNS:github.com\nbasicConstraints=critical,CA:TRUE\n' >"$work/openssl.cnf"
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -config "$work/openssl.cnf" -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
/usr/bin/python3 -I -c '
import functools, http.server, ssl, sys
web, certificate, key = sys.argv[1:]
server = http.server.ThreadingHTTPServer(("127.0.0.1", 8443), functools.partial(http.server.SimpleHTTPRequestHandler, directory=web))
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(certificate, key)
server.socket = context.wrap_socket(server.socket, server_side=True)
server.serve_forever()' "$work/web" "$work/cert.pem" "$work/key.pem" 2>"$work/server.log" &
trap 'kill %1; rm "$HOME/.curlrc"' EXIT
printf 'connect-to = "github.com:443:127.0.0.1:8443"\ncacert = "%s"\n' "$work/cert.pem" >"$HOME/.curlrc"
curl -fsS --retry 10 --retry-connrefused --retry-delay 1 -o /dev/null https://github.com/ || fail "the server of this trial does not answer"

[ ! -e "$HOME/kexat-demo" ] || fail "a vault is there already"
if sh "$source_file"; then fail "the source of the installer ran without a release"; fi
[ ! -e "$app" ] || fail "the source of the installer changed something"
if install "$(cat "$work/line-v9.0.5")"; then fail "a changed installer ran"; fi
[ ! -e "$app" ] || fail "a changed installer left something"
install "$line" || fail "first install"
"$app/kexat" setup
printf '%s' "$password" | "$app/kexat" add first --username me
is_installed "$tag" "first install"
install "$(cat "$work/line-v9.0.1")" || fail "update"
is_installed v9.0.1 "an update keeps the login"
changes_nothing "$(cat "$work/line-v9.0.2")" v9.0.1 "a build that does not start"
changes_nothing "$(cat "$work/line-v9.0.3")" v9.0.1 "a build that cannot open the vault"
changes_nothing "$(cat "$work/line-v9.0.4")" v9.0.1 "a changed archive"
changes_nothing "$(cat "$work/line-v9.0.5")" v9.0.1 "a changed installer"
changes_nothing "$(cat "$work/line-v9.0.6")" v9.0.1 "an installer that is cut off"
changes_nothing "$(cat "$work/line-v9.0.7")" v9.0.1 "a release that is not there"
echo $$ >"$app.lock"
if install "$line"; then fail "a second installation ran beside another one"; fi
[ "$(cat "$app.lock")" = $$ ] || fail "a second installation took the lock"
rm "$app.lock"
is_installed v9.0.1 "a second installation at the same time changes nothing"
ln -s "$HOME" "$work/home"
HOME=$work/home install "$(cat "$work/line-v9.0.8")" || fail "update with a link in the path of the home folder"
is_installed v9.0.8 "an update with a link in the path of the home folder"
# Kills the installer before its command number $cut, for many of its commands. Then comes a build that cannot open the vault: whatever the cut left behind, the last programs that worked have to come back.
cuts=0
for ((cut = 1; ; cut += 17)); do
  "$app/kexat" stop
  rm -rf "$app"
  install "$(cat "$work/line-v9.0.1")" >/dev/null || fail "the installation before cut $cut"
  code=0
  bash -T -c 'n=0; trap "n=\$((n + 1)); [ \$n -ne '"$cut"' ] || kill -KILL \$\$" DEBUG; . "$1"' cut "$releases/v9.0.8/install.sh" >"$work/cut.log" 2>&1 || code=$?
  [ "$code" -eq 137 ] || break
  if install "$(cat "$work/line-v9.0.3")" >"$work/cut.log" 2>&1; then fail "a build that cannot open the vault was installed after cut $cut"; fi
  left=v9.0.1
  if cmp -s "$work/$(name_of v9.0.8)/kexat" "$app/kexat"; then left=v9.0.8; fi
  if ! "$app/kexat" list >/dev/null 2>&1; then "$app/kexat" start; fi
  said=$(is_installed "$left" "cut $cut") || { cat "$work/cut.log"; fail "$said"; }
  cuts=$((cuts + 1))
done
[ "$code" -eq 0 ] && [ "$cuts" -gt 15 ] || { cat "$work/cut.log"; fail "only $cuts cuts, and the last run ended with $code"; }
is_installed v9.0.8 "$cuts cuts at other places leave programs that work, and the run without a cut ends well"
"$app/kexat" stop
install "$(cat "$work/line-v9.0.8")" || fail "the same version while kexatd is stopped"
is_installed v9.0.8 "the same version again while kexatd is stopped"
changes_nothing "$line" v9.0.8 "the line of an older version"
rm "$app/version.txt"
if install "$line"; then fail "a version was installed over an unknown one"; fi
[ "$("$app/kexat" get first)" = "$password" ] || fail "an unknown version: the login is not there"
# The way out that the installer names, with a damaged kexat and while its kexatd runs.
echo damaged >"$app/kexat"
mv "$app" "$app.broken1"
install "$line" || fail "the installation after the folder of the programs was renamed"
is_installed "$tag" "an unknown version is kept, and after its folder is renamed the line works"
"$app/kexat" stop
rm -rf "$HOME/kexat-demo" "$HOME/kexat-app" "$HOME/kexat-app.broken1"
[ -n "$older" ] || exit 0
install "$(cat "$work/line-v9.0.0")" || fail "the installation of the older build"
"$app/kexat" setup
printf '%s' "$password" | "$app/kexat" add first --username me
is_installed v9.0.0 "an older build makes a vault"
install "$(cat "$work/line-v9.0.9")" || fail "an update from an older build"
is_installed v9.0.9 "a vault that an older build made opens after the update"
"$app/kexat" stop
rm -rf "$HOME/kexat-demo" "$HOME/kexat-app"
