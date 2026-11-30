// A digest of each Go file's tokens with comments and whitespace left out: `cargo jackioh comments diff`
// (crates/tools/src/comments.rs, #5312) runs `go run scripts/comments-go.go` and compares the digest of a
// file's two sides, so equal digests mean the two differ in comments and whitespace only.
//
// Input, on stdin: a JSON array of {"name": <path>, "text": <source>}. Output, on stdout: a JSON array, one
// entry per file in order, the SHA-256 (hex) of the file's tokens, or null when the scanner reports an error.
// It lives here and not under bot/, which the night bot may not change; it is a single file with no
// go.mod, standard library only.
package main

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"go/scanner"
	"go/token"
	"io"
	"os"
)

type file struct {
	Name string `json:"name"`
	Text string `json:"text"`
}

// digest hashes each token's kind and literal. Mode 0 leaves comments out, and the scanner's automatic
// semicolons are tokens too, so a statement moved onto a line of its own is not a comment-only change.
func digest(f file) *string {
	src := []byte(f.Text)
	set := token.NewFileSet()
	tf := set.AddFile(f.Name, -1, len(src))
	failed := false
	var s scanner.Scanner
	s.Init(tf, src, func(token.Position, string) { failed = true }, 0)
	h := sha256.New()
	for {
		_, tok, lit := s.Scan()
		if tok == token.EOF {
			break
		}
		h.Write([]byte(tok.String()))
		h.Write([]byte{0})
		h.Write([]byte(lit))
		h.Write([]byte{0})
	}
	if failed {
		return nil
	}
	sum := hex.EncodeToString(h.Sum(nil))
	return &sum
}

func main() {
	input, err := io.ReadAll(os.Stdin)
	if err != nil {
		os.Exit(1)
	}
	var files []file
	if err := json.Unmarshal(input, &files); err != nil {
		os.Exit(1)
	}
	out := make([]*string, len(files))
	for i, f := range files {
		out[i] = digest(f)
	}
	if err := json.NewEncoder(os.Stdout).Encode(out); err != nil {
		os.Exit(1)
	}
}
