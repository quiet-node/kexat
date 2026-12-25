#!/usr/bin/env bash
# Implementation B: every cryptographic step by the OpenSSL command line; bc for
# the base-32 integer; Node only for the Bech32 text.
set -euo pipefail
cd "$(dirname "$0")"
der_pub() { openssl pkey -pubout -outform DER | tail -c "$1" | xxd -p | tr -d '\n'; }
for k in 00000000000000000000000000 00000000000000000000000001 0123456789ABCDEFGHJKMNPQRS ZZZZZZZZZZZZZZZZZZZZZZZZZZ TVWXYZ0123456789ABCDEFGHJK; do
  # Crockford symbols to the digits 0-9 A-V that bc reads in base 32 as " dd" groups.
  e=0; for ((i=0;i<26;i++)); do c=${k:i:1}; s=0123456789ABCDEFGHJKMNPQRSTVWXYZ; p=${s%%"$c"*}; e="($e)*32+${#p}"; done
  h=$(echo "obase=16;$e" | BC_LINE_LENGTH=0 bc); ikm=$(printf '%34s' "$h" | tr ' ' 0)
  seed=$(openssl kdf -keylen 32 -kdfopt digest:SHA256 -kdfopt "hexkey:$ikm" -kdfopt salt:recovery-salt/v1 -kdfopt hexinfo:6261636b75702d6167652d6964656e746974792f763100 -binary HKDF | xxd -p | tr -d '\n')
  x=$(printf %s "$seed" | xxd -r -p | openssl dgst -shake256 -xoflen 96 -binary | xxd -p | tr -d '\n')
  pm=$(openssl genpkey -algorithm ML-KEM-768 -pkeyopt "hexseed:${x:0:128}" | der_pub 1184)
  px=$(printf '302e020100300506032b656e04220420%s' "${x:128:64}" | xxd -r -p | openssl pkey -inform DER | der_pub 32)
  node -e '
const [seed,pub]=process.argv.slice(1);const B="qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const G=[0x3b6a57b2,0x26508e6d,0x1ea119fa,0x3d4233dd,0x2a1462b3];
const pm=a=>a.reduce((c,x)=>{const t=c>>>25;c=((c&0x1ffffff)<<5)^x;G.forEach((g,i)=>{if(t>>>i&1)c^=g});return c},1);
const enc=(h,hex)=>{let bits=[...Buffer.from(hex,"hex")].map(b=>b.toString(2).padStart(8,"0")).join("");while(bits.length%5)bits+="0";
const d=bits.match(/.{5}/g).map(b=>parseInt(b,2)),c=[...h].map(x=>x.charCodeAt());
const p=pm([...c.map(x=>x>>5),0,...c.map(x=>x&31),...d,0,0,0,0,0,0])^1;for(let i=5;i>=0;i--)d.push(p>>>5*i&31);return h+"1"+d.map(x=>B[x]).join("")};
process.stdout.write(enc("age-secret-key-pq-",seed).toUpperCase()+"\n"+enc("age1pq",pub)+"\n")' "$seed" "$pm$px" > out.$$
  printf '%s\t%s\t%s\t%s\n' "$k" "$seed" "$(sed -n 1p out.$$ | tr -d '\n' | openssl dgst -sha256 -r | cut -d' ' -f1)" "$(sed -n 2p out.$$)"
  rm -f out.$$
done
