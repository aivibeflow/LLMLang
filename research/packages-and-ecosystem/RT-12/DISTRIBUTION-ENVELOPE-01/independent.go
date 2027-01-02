package main

import (
	"bytes"
	"crypto/sha256"
	"crypto/sha3"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"regexp"
	"slices"
)

var (
	nameRule    = regexp.MustCompile("^[a-z][a-z0-9_]*$")
	versionRule = regexp.MustCompile("^[0-9]+(\\.[0-9]+)*$")
	rootRule    = regexp.MustCompile("^[a-f0-9]{64}$")
)

func matches(m map[string]any, key string, pattern *regexp.Regexp) bool {
	value, ok := m[key].(string)
	return ok && len(value) < 256 && pattern.MatchString(value)
}

func admitted(m map[string]any) bool {
	if len(m) != 6 || !matches(m, "name", nameRule) ||
		!matches(m, "version", versionRule) || !matches(m, "root", rootRule) {
		return false
	}
	platform, ok := m["os"].(string)
	if !ok {
		return false
	}
	arch, ok := m["arch"].(string)
	if !ok || !((arch == "x86_64" || arch == "aarch64") &&
		(platform == "linux" || platform == "windows" || platform == "macos") ||
		arch == "i686" && platform == "linux") {
		return false
	}
	deps, ok := m["dependencies"].(map[string]any)
	if !ok || len(deps) >= 256 {
		return false
	}
	for name, version := range deps {
		label, ok := version.(string)
		if !ok || len(name) >= 256 || len(label) >= 256 ||
			!nameRule.MatchString(name) || !versionRule.MatchString(label) {
			return false
		}
	}
	return true
}

func cborHeader(major, length int) []byte {
	if length < 24 {
		return []byte{byte(major<<5 | length)}
	}
	if length < 256 {
		return []byte{byte(major<<5 | 24), byte(length)}
	}
	panic("length outside fixture profile")
}

func cborValue(value any) []byte {
	switch typed := value.(type) {
	case string:
		return append(cborHeader(3, len(typed)), []byte(typed)...)
	case map[string]any:
		keys := make([]string, 0, len(typed))
		for key := range typed {
			keys = append(keys, key)
		}
		slices.SortFunc(keys, func(left, right string) int {
			a, b := cborValue(left), cborValue(right)
			if len(a) != len(b) {
				return len(a) - len(b)
			}
			return bytes.Compare(a, b)
		})
		out := cborHeader(5, len(keys))
		for _, key := range keys {
			out = append(out, cborValue(key)...)
			out = append(out, cborValue(typed[key])...)
		}
		return out
	default:
		panic("value outside fixture profile")
	}
}

func vectors(format string, payload []byte) map[string]string {
	preimage := append([]byte("llmlang.research.distribution/1\x00"+format+"\x00"), payload...)
	a := sha256.Sum256(preimage)
	b := sha3.Sum256(preimage)
	return map[string]string{"bytes": hex.EncodeToString(payload),
		"sha256": fmt.Sprintf("%x", a), "sha3_256": fmt.Sprintf("%x", b)}
}

func main() {
	input := json.NewDecoder(os.Stdin)
	output := json.NewEncoder(os.Stdout)
	for {
		var m map[string]any
		if err := input.Decode(&m); err != nil {
			if err == io.EOF {
				return
			}
			panic(err)
		}
		ok := admitted(m)
		result := map[string]any{"admitted": ok}
		if ok {
			raw, err := json.Marshal(m)
			if err != nil {
				panic(err)
			}
			result["json"] = vectors("json", raw)
			result["cbor"] = vectors("cbor", cborValue(m))
		}
		if err := output.Encode(result); err != nil {
			panic(err)
		}
	}
}
