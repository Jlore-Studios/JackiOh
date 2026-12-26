// bot/own-cgroup.sh: the model job's run in a cgroup of its own, under the runner's memory, so that a run which
// outgrows it loses one command and not the runner. The kernel's part needs root and cgroup v2, so a fake
// `sudo` stands for it here: what it is asked, in which order, and that the command runs whatever it answers.
package tests

import (
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
)

// ownCgroup runs `printf %s:$KEPT $$` under the script with the fake sudo's body, and gives its output and the calls.
func ownCgroup(t *testing.T, sudo string) (string, []string) {
	t.Helper()
	bin := t.TempDir()
	calls := filepath.Join(bin, "calls")
	mustWriteText(filepath.Join(bin, "sudo"), "#!/bin/sh\nfor last; do :; done\necho \"$4 | $last\" >> \""+calls+"\"\n"+sudo+"\n")
	if err := os.Chmod(filepath.Join(bin, "sudo"), 0o755); err != nil {
		t.Fatal(err)
	}
	cmd := exec.Command("sh", filepath.Join(testsupport.Root, "bot", "own-cgroup.sh"), "sh", "-c", `echo "ran $1 $KEPT as $$"; exit 7`, "x", "a b")
	cmd.Env = append(os.Environ(), "PATH="+bin+":"+os.Getenv("PATH"), "KEPT=secret")
	out, err := cmd.CombinedOutput()
	exit, ok := err.(*exec.ExitError)
	if !ok || exit.ExitCode() != 7 {
		t.Fatalf("the command's own exit code: %v\n%s", err, out)
	}
	made, _ := os.ReadFile(calls)
	return string(out), strings.Split(strings.TrimSpace(string(made)), "\n")
}

func TestOwnCgroup_TheRunIsCappedBeforeItStartsAndInsideTheCgroup(t *testing.T) {
	memorySkipUnlessLinux(t)
	out, calls := ownCgroup(t, "exit 0")
	assertIn(t, "MiB, beside the runner's agent", out)
	assertNotIn(t, "::warning::", out)
	move := calls[len(calls)-1]
	assertLess(t, strIndex(t, move, "/memory.max"), strIndex(t, move, "/cgroup.procs"))
	// The process that moved in is the one the command runs as, with its environment.
	_, pid, _ := strings.Cut(move, " | ")
	assertIn(t, "ran a b secret as "+pid+"\n", out)
}

func TestOwnCgroup_WithoutSudoTheRunGoesOnAsItIs(t *testing.T) {
	memorySkipUnlessLinux(t)
	out, _ := ownCgroup(t, "exit 1")
	assertIn(t, "::warning::own-cgroup: no cgroup of its own", out)
	assertIn(t, "ran a b secret as ", out)
}
