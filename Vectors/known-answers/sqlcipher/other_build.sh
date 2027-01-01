#!/bin/bash
# Makes the known-answer database of this folder, or reads a database that Kexat wrote, with the SQLCipher that Ubuntu 24.04 (amd64) ships. README.md says what for.
#
# Usage: other_build.sh make NEW_FILE
#        other_build.sh read FILE
#
# It downloads two packages, compares them with the SHA-256 that the signed index of the Ubuntu archive gives, and unpacks them into a temporary folder. It installs nothing. The key and the rows are made up.
set -euo pipefail
action=$1
file=$(realpath "$2")
case $action in
  make) if [ -e "$file" ]; then echo "$file is there already" >&2; exit 1; fi ;;
  read) ;;
  *) echo "unknown action $action" >&2; exit 1 ;;
esac

work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
cd "$work"
# The program, and the library that holds SQLCipher.
for package in sqlcipher libsqlcipher1; do
  curl --fail --silent --show-error --proto '=https' --max-time 60 --output "$package.deb" \
    "https://archive.ubuntu.com/ubuntu/pool/universe/s/sqlcipher/${package}_4.5.6-1build2_amd64.deb"
done
sha256sum --check --strict <<'END'
237b2dbee00330358f62edc86203180e7b60d3a7ed100b0a3f5c0f65c9f7865e  sqlcipher.deb
30ffc3589facffbd72fc8720fb5ab7448b4dfb6e99929f0f41b4b3321f45a611  libsqlcipher1.deb
END
for package in sqlcipher libsqlcipher1; do dpkg-deb --extract "$package.deb" unpacked; done

# A made-up key that is used here only, and the settings that ADR 0013 fixes for the file.
cat > settings.sql <<'END'
.output /dev/null
PRAGMA key = "x'ffeeddccbbaa9988776655443322110000112233445566778899aabbccddeeff'";
PRAGMA cipher_page_size = 4096;
PRAGMA cipher_use_hmac = ON;
PRAGMA cipher_hmac_algorithm = HMAC_SHA512;
PRAGMA cipher_kdf_algorithm = PBKDF2_HMAC_SHA512;
PRAGMA cipher_plaintext_header_size = 0;
PRAGMA fast_kdf_iter = 2;
PRAGMA cipher_hmac_salt_mask = "x'3a'";
PRAGMA cipher_hmac_pgno = le;
.output stdout
END
cat > make.sql <<'END'
BEGIN;
CREATE TABLE known (id INTEGER PRIMARY KEY, value TEXT NOT NULL) STRICT;
INSERT INTO known VALUES (1, 'made-up row one'), (2, 'made-up row two'), (3, 'made-up row three');
COMMIT;
END
cat > report.sql <<'END'
SELECT id, value FROM known ORDER BY id;
SELECT 'root page', rootpage FROM sqlite_schema;
SELECT 'pages', page_count FROM pragma_page_count;
PRAGMA integrity_check;
PRAGMA cipher_integrity_check;
PRAGMA cipher_version;
PRAGMA cipher_provider;
PRAGMA cipher_provider_version;
PRAGMA cipher;
PRAGMA cipher_settings;
PRAGMA fast_kdf_iter;
PRAGMA cipher_hmac_salt_mask;
PRAGMA cipher_hmac_pgno;
PRAGMA compile_options;
END
# Runs SQL files on a database, one after the other, and stops at the first error.
run() {
  local database=$1
  shift
  cat "$@" | LD_LIBRARY_PATH=unpacked/usr/lib/x86_64-linux-gnu \
    unpacked/usr/bin/sqlcipher -batch -bail -init /dev/null "$database"
}

if [ "$action" = make ]; then
  run copy.db settings.sql make.sql
  cp copy.db "$file"
else
  # A read of a database with a write-ahead log can write beside it, so it gets a copy.
  cp "$file" copy.db
fi
run copy.db settings.sql report.sql | tee report.txt
# The check of the pages prints a line for each bad one, so the version right after "ok" means that there is none.
head -n 8 report.txt | diff - <(printf '%s\n' '1|made-up row one' '2|made-up row two' '3|made-up row three' \
  'root page|2' 'pages|2' ok '4.5.6 community' openssl)
sha256sum "$file"
