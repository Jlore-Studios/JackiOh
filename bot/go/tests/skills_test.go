// test_skills.py: the skills under .claude/skills/ hold instructions and nothing that runs or
// grants (#839). No bot may change them (both configs forbid `.claude/`, #6044), and still a
// skill must not be a way for a bot to give itself more: no frontmatter key that grants tools,
// adds hooks or picks a shell or model, and no file but Markdown and a licence. This suite is
// in `bot/`, which no bot may change.
package tests

import (
	"io/fs"
	"path/filepath"
	"regexp"
	"slices"
	"sort"
	"strings"
	"testing"
	"unicode"
	"unicode/utf8"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
)

var skillsDir = filepath.Join(config.RepoRoot, ".claude", "skills")

// skillsAllowedKeys is ALLOWED_KEYS: the frontmatter keys a skill may carry: what it is called,
// when it applies, and its licence. Not `allowed-tools`, `disallowed-tools`, `hooks`, `shell`,
// `model`, `effort`, `context` or `agent`: those change what a session may do or what runs it.
var skillsAllowedKeys = setOf("name", "description", "when_to_use", "argument-hint", "arguments",
	"disable-model-invocation", "user-invocable", "paths", "license", "metadata",
	"compatibility")

var skillsAllowedFiles = []string{".md", "LICENSE"}

// skillsFrontmatterKeys is frontmatter_keys(): the top-level keys between the opening `---`
// lines.
func skillsFrontmatterKeys(t *testing.T, text string) map[string]bool {
	t.Helper()
	lines := py.Splitlines(text)
	if len(lines) == 0 || strings.TrimSpace(lines[0]) != "---" {
		return map[string]bool{}
	}
	keys := map[string]bool{}
	for _, line := range lines[1:] {
		if strings.TrimSpace(line) == "---" {
			return keys
		}
		if first, _ := utf8.DecodeRuneInString(line); line != "" && !unicode.IsSpace(first) &&
			strings.Contains(line, ":") {
			keys[strings.TrimSpace(strings.SplitN(line, ":", 2)[0])] = true
		}
	}
	t.Fatal("frontmatter never closes")
	return nil
}

func TestSkills_EverySkillCarriesOnlyAllowedKeys(t *testing.T) {
	skills, err := filepath.Glob(filepath.Join(skillsDir, "*", "SKILL.md"))
	if err != nil {
		t.Fatal(err)
	}
	sort.Strings(skills)
	assertTrue(t, len(skills) > 0)
	for _, path := range skills {
		keys := skillsFrontmatterKeys(t, readText(t, path))
		assertTrue(t, keys["description"], path)
		extra := []string{}
		for key := range keys {
			if !skillsAllowedKeys[key] {
				extra = append(extra, key)
			}
		}
		sort.Strings(extra)
		assertTrue(t, len(extra) == 0, path, extra)
	}
}

func TestSkills_ASkillHoldsOnlyMarkdownAndALicence(t *testing.T) {
	err := filepath.WalkDir(skillsDir, func(path string, _ fs.DirEntry, err error) error {
		if err != nil || path == skillsDir {
			return err
		}
		if isFile(path) {
			assertTrue(t, slices.ContainsFunc(skillsAllowedFiles, func(end string) bool {
				return strings.HasSuffix(filepath.Base(path), end)
			}), path)
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
}

func TestSkills_TheReaderSeesKeysThatGrant(t *testing.T) {
	text := "---\nname: x\ndescription: >\n  y: z\nallowed-tools: Bash\n---\nbody: 1\n"
	assertEqual(t, skillsFrontmatterKeys(t, text), setOf("name", "description", "allowed-tools"))
}

// TestSkills_FileIssueNamesOnlyLiveLabelsAndForbiddenFolders: the file-issue skill is all an
// agent reads to open an issue, so its copies are held to the lists the harness acts on. GitHub
// makes a label it does not know, so a retired one here would queue nothing and say nothing.
func TestSkills_FileIssueNamesOnlyLiveLabelsAndForbiddenFolders(t *testing.T) {
	text := readText(t, filepath.Join(skillsDir, "file-issue", "SKILL.md"))

	live := setOf("squishy:build") // Squishy's copy of bot:build (config.LabelPrefix under .squishy)
	for _, label := range config.Labels.Keys() {
		live[label] = true
	}
	named := map[string]bool{}
	for _, m := range regexp.MustCompile("(?:`|labels\\[\\]=)((?:[a-z]+:)[a-z-]+)[`']").FindAllStringSubmatch(text, -1) {
		named[m[1]] = true
	}
	for _, label := range append(slices.Clone(config.TypeLabels), config.LabelHuman) {
		if strings.Contains(text, "`"+label+"`") {
			named[label] = true
		}
	}
	for label := range named {
		assertTrue(t, live[label], label)
	}
	for _, label := range []string{"patch", "architecture", "night bot", config.LabelHuman, config.LabelBuild,
		"difficulty:medium", "difficulty:hard", "priority:high", "priority:medium", "priority:low"} {
		assertTrue(t, named[label], label)
	}

	_, line, found := strings.Cut(text, "**A bot can't change** ")
	assertTrue(t, found)
	line, _, _ = strings.Cut(line, ", nor use")
	folders := regexp.MustCompile("`([^`]+/)`").FindAllStringSubmatch(line, -1)
	assertEqual(t, len(folders), 5)
	for _, m := range folders {
		assertIn(t, m[1], config.Load("", map[string]string{}).ForbiddenPaths)
	}
}
