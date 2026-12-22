package mergegate

// Loosening (#8695): a change that weakens the checks that judge an agent's own work never merges itself. The
// deliver job sends it back for a revision that puts the check back (`deliver.Deliverer.autoMerge`). Read from
// the files alone, with no model, so a rule can be named exactly: CLAUDE.md rules 12 and 15 as a check.

import (
	"encoding/json"
	"fmt"
	"path"
	"regexp"
	"slices"
	"strings"
)

// StrictOptions is the TypeScript options a `tsconfig*.json` may never turn off once it has them on.
var StrictOptions = []string{
	"strict", "noImplicitAny", "strictNullChecks", "strictFunctionTypes", "strictBindCallApply",
	"strictPropertyInitialization", "noImplicitThis", "useUnknownInCatchVariables", "alwaysStrict",
	"noUncheckedIndexedAccess", "exactOptionalPropertyTypes", "noImplicitReturns", "noImplicitOverride",
	"noFallthroughCasesInSwitch", "noUnusedLocals", "noUnusedParameters", "noPropertyAccessFromIndexSignature",
}

var (
	quoted      = regexp.MustCompile(`"([^"\\]+)"`)
	eslintLevel = regexp.MustCompile(`["'](off|warn)["']|\[\s*[01]\s*[,\]]|:\s*[01]\s*[,}\n]`)
	eslintError = regexp.MustCompile(`["']error["']|\[\s*2\s*[,\]]|:\s*2\s*[,}\n]`)
)

// Loosens is why the change of file `p` from `before` to `after` weakens a check, or "". `there` is whether
// `p` exists after the change; `existed` whether it did before. A file that did not exist loosens nothing.
func Loosens(p string, before string, existed bool, after string, there bool) string {
	if !existed {
		return ""
	}
	base := path.Base(p)
	switch {
	case base == "clippy.toml":
		if !there {
			return fmt.Sprintf("it deletes `%s`, and with it every ban it holds", p)
		}
		if gone := missing(bans(before), bans(after)); len(gone) > 0 {
			return fmt.Sprintf("`%s` no longer bans %s", p, listed(gone))
		}
	case base == "eslint-suppressions.json":
		if !there {
			return ""
		}
		was, okBefore := suppressions(before)
		now, okAfter := suppressions(after)
		if !okAfter && okBefore {
			return fmt.Sprintf("`%s` is no longer JSON I can read", p)
		}
		for key, n := range now {
			if n > was[key] {
				return fmt.Sprintf("`%s` suppresses more of %s (%d, was %d): it only shrinks", p, key, n, was[key])
			}
		}
	case strings.HasPrefix(base, "eslint.config."):
		if !there {
			return fmt.Sprintf("it deletes `%s`", p)
		}
		if a, b := len(eslintLevel.FindAllString(code(before), -1)), len(eslintLevel.FindAllString(code(after), -1)); b > a {
			return fmt.Sprintf("`%s` turns off or down %d more rule setting(s)", p, b-a)
		}
		if a, b := len(eslintError.FindAllString(code(before), -1)), len(eslintError.FindAllString(code(after), -1)); b < a {
			return fmt.Sprintf("`%s` has %d fewer rule(s) set to error", p, a-b)
		}
	case strings.HasPrefix(base, "tsconfig") && strings.HasSuffix(base, ".json"):
		if !there {
			return ""
		}
		var off []string
		for _, option := range StrictOptions {
			if setting(before, option) == "true" && setting(after, option) != "true" {
				off = append(off, option)
			}
		}
		if len(off) > 0 {
			return fmt.Sprintf("`%s` no longer sets %s", p, listed(off))
		}
	}
	return ""
}

// bans is every quoted path or name a `clippy.toml` holds: its `disallowed-*` entries and their reasons.
func bans(text string) []string {
	found := []string{}
	for _, line := range strings.Split(text, "\n") {
		line = strings.TrimSpace(line)
		if strings.HasPrefix(line, "#") {
			continue
		}
		for _, m := range quoted.FindAllStringSubmatch(line, -1) {
			if strings.Contains(m[1], "::") || !strings.Contains(m[1], " ") {
				found = append(found, m[1])
			}
		}
	}
	return found
}

func missing(before, after []string) []string {
	gone := []string{}
	for _, b := range before {
		if !slices.Contains(after, b) && !slices.Contains(gone, b) {
			gone = append(gone, b)
		}
	}
	return gone
}

// suppressions is `eslint-suppressions.json`'s counts by file and rule ("file: rule").
func suppressions(text string) (map[string]int, bool) {
	var raw map[string]map[string]struct {
		Count int `json:"count"`
	}
	if err := json.Unmarshal([]byte(text), &raw); err != nil {
		return nil, false
	}
	out := map[string]int{}
	for file, rules := range raw {
		for rule, entry := range rules {
			out[file+": "+rule] = entry.Count
		}
	}
	return out, true
}

// code is a JavaScript file without its comments, so a rule named in a comment counts for nothing.
func code(text string) string {
	block := regexp.MustCompile(`(?s)/\*.*?\*/`)
	text = block.ReplaceAllString(text, "")
	lines := strings.Split(text, "\n")
	for i, line := range lines {
		if at := strings.Index(line, "//"); at >= 0 && !strings.Contains(line[:at], "://") {
			lines[i] = line[:at]
		}
	}
	return strings.Join(lines, "\n")
}

// setting is option `name`'s value in a tsconfig (`true`, `false`, or "" when it is not set).
func setting(text, name string) string {
	m := regexp.MustCompile(`"` + regexp.QuoteMeta(name) + `"\s*:\s*(true|false)`).FindStringSubmatch(text)
	if m == nil {
		return ""
	}
	return m[1]
}

func listed(names []string) string {
	shown := make([]string, 0, len(names))
	for i, n := range names {
		if i == 8 {
			shown = append(shown, "…")
			break
		}
		shown = append(shown, "`"+n+"`")
	}
	return strings.Join(shown, ", ")
}
