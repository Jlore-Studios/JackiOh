// #5852 removed the method that split an issue into parts landing on one branch and reconciled
// them into one pull request: its config keys, commands, labels, prompts and skill. These checks
// fail if any of it comes back (rule 15). Its name is `config.RetiredMode`, spelt in two there so
// that no file of the bots names it.
package tests

import (
	"os"
	"path/filepath"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/commands"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/identity"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
)

// A config that sets the method's adoption or its send-backs fails to load: they are unknown keys.
func TestRemovedMethod_ItsConfigKeysAreUnknown(t *testing.T) {
	for _, key := range []string{config.RetiredMode + "_adopt", config.RetiredMode + "_send_backs"} {
		for _, value := range []any{true, false, 0, 1} {
			assertRaisesRegex[*herr.ConfigError](t, "unknown keys "+key, func() {
				testsupport.MakeConfig(testsupport.Config{Overrides: pyjson.New(key, value)})
			}, key)
		}
	}
}

// Neither bot may have its modes: `identity.modes` names only `split` and `split-bot`.
func TestRemovedMethod_NoBotHasItsModes(t *testing.T) {
	assertEqual(t, identity.Modes, []string{"split", "split-bot"})
	for _, mode := range config.RetiredVerbs {
		_, err := identity.Parse(pyjson.New("modes", []any{mode}), true)
		assertTrue(t, err != nil, mode)
	}
	for _, home := range []string{".harness", ".squishy"} {
		found, err := identity.Load(config.RepoRoot, home)
		if err != nil {
			t.Fatal(err)
		}
		for _, mode := range config.RetiredVerbs {
			assertNotIn(t, mode, found.Modes, home)
		}
	}
	assertEqual(t, config.Modes, []string{})
}

// `/harness <it>`, `/harness oneshot` and their other forms answer as unknown, queue nothing and
// are no request to build, whatever words follow.
func TestRemovedMethod_ItsCommandsAnswerAsUnknown(t *testing.T) {
	for _, verb := range config.RetiredVerbs {
		assertNotIn(t, verb, commands.Verbs)
		assertNotIn(t, verb, commands.VerbHelp.Keys())
		for _, body := range []string{"/harness " + verb, "/harness-" + verb, "@jgoetzmann-bot " + verb,
			"/harness " + verb + " the whole thing", "@jgoetzmann-bot " + verb + ": now"} {
			found := commands.Parse(body, "jgoetzmann-bot")
			assertEqual(t, len(found), 1, body)
			assertEqual(t, []string{found[0].Verb, found[0].Args}, []string{"retired", verb}, body)
		}
		assertNotIn(t, "`"+verb, commands.HelpText("jgoetzmann-bot", ""))
		gh := fakes.NewFakeGitHub()
		ctx := testsupport.MakeCtx(gh)
		gh.AddIssue(12)
		out := squishyComment(ctx, gh, 12, "/harness "+verb, fakes.Operator)
		comments := gh.BotComments(12)
		assertTrue(t, len(comments) > 0, out)
		assertIn(t, "`"+verb+"` is not a command: it was removed (#5852). I did nothing.", comments[len(comments)-1])
		assertEqual(t, gh.LabelNames(12), setOf())
		assertEqual(t, len(queue.Candidates(ctx, ctx.Store.Load(), nil, nil)), 0)
	}
}

// Its labels and live label are gone, and the sweep deletes them where they are left: a parent
// that carried one is an ordinary issue. `bot:tree` goes too, the night bot having no split.
func TestRemovedMethod_ItsLabelsAreRetired(t *testing.T) {
	for _, name := range []string{"bot:" + config.RetiredMode, "bot:oneshot", "bot:reconciling", config.LabelTree} {
		assertNotIn(t, name, config.Labels.Keys())
		assertIn(t, name, config.RetiredLabels)
	}
	assertNotIn(t, "reconciling", config.LiveRuns)
	assertEqual(t, queue.ModeOf(setOf("bot:"+config.RetiredMode, config.LabelBuild)), "")
}

// Its prompts and its skill are gone, and no prompt takes its notes.
func TestRemovedMethod_ItsPromptsAndSkillAreGone(t *testing.T) {
	for _, name := range []string{"reconcile", "oneshot"} {
		assertNotIn(t, name, prompts.Names)
		_, err := os.Stat(filepath.Join(config.RepoRoot, "bot", "prompts", name+".md"))
		assertTrue(t, os.IsNotExist(err), name)
	}
	found, err := prompts.Placeholders("split", filepath.Join(config.RepoRoot, "bot", "prompts"))
	if err != nil {
		t.Fatal(err)
	}
	_, has := found[config.RetiredMode]
	assertFalse(t, has)
	_, err = os.Stat(filepath.Join(config.RepoRoot, ".claude", "skills", config.RetiredMode))
	assertTrue(t, os.IsNotExist(err), "the skill #5852 removed is back")
}
