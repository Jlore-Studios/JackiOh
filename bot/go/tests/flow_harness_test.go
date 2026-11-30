package tests

import (
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	botgit "github.com/Jlore-Studios/JackiOh/bot/go/internal/git"
)

// No git process of a flow harness outlives its command (#3616): git forks a detached `gc --auto`
// or `maintenance run --auto` past a threshold of loose objects, which kept writing a repository's
// objects/pack while `t.TempDir` removed it ("unlinkat .../deliver/.git/objects/pack: directory
// not empty"). The bot's own git and the remote's receive-pack run with auto gc off.
func TestFlowHarness_NoGitProcessOutlivesItsCommand(t *testing.T) {
	h := newFlowHarness(t)
	want := map[string]string{"gc.auto": "0", "maintenance.auto": "false"}
	for key, value := range want {
		assertEqual(t, botgit.NewGit(h.deliverRepo, nil).Out(true, "config", "--get", key), value)
	}
	assertEqual(t, fakes.Git(h.origin, "config", "--get", "receive.autogc"), "false")
	assertEqual(t, fakes.Git(h.origin, "config", "--get", "gc.auto"), "0")
}
