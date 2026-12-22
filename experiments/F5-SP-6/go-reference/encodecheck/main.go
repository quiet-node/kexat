// Command encodecheck is throwaway spike code for F5/SP-6.
//
// It reads two lines from standard input: a 32-byte seed in hexadecimal, and the
// Bech32 text that derive-identity.py made from the same seed under the prefix
// AGE-PLUGIN-KXSPIKE-. It encodes the seed again with the public encoder of the
// Go reference and compares. That encoder accepts no other kind of prefix, so
// the plugin prefix stands in for AGE-SECRET-KEY-PQ-.
//
// Exit codes: 0 equal, 2 the check could not be made, 3 different. Neither line
// is ever printed.
package main

import (
	"bufio"
	"encoding/hex"
	"fmt"
	"io"
	"os"
	"strings"

	"filippo.io/age/plugin"
)

func main() {
	input := bufio.NewReader(io.LimitReader(os.Stdin, 512))
	seedLine, seedErr := input.ReadString('\n')
	textLine, textErr := input.ReadString('\n')
	if seedErr != nil || textErr != nil {
		fmt.Fprintln(os.Stderr, "setup: two complete lines are needed")
		os.Exit(2)
	}
	seed, err := hex.DecodeString(strings.TrimSuffix(seedLine, "\n"))
	if err != nil || len(seed) != 32 {
		fmt.Fprintln(os.Stderr, "setup: the first line is not a 32-byte seed")
		os.Exit(2)
	}
	want := plugin.EncodeIdentity("kxspike", seed)
	if want == "" {
		fmt.Fprintln(os.Stderr, "setup: the reference encoder returned nothing")
		os.Exit(2)
	}
	if want != strings.TrimSuffix(textLine, "\n") {
		fmt.Fprintln(os.Stderr, "refused: the two encodings differ")
		os.Exit(3)
	}
}
