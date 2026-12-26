package controller

import (
	"archive/zip"
	"bytes"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/deliver"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/git"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/redact"
)

// WorkArtifact is the model job's upload (bot-night.yml's `work` job): the result, the bundle, the
// sealed login and the transcripts.
var WorkArtifact = "work"

// CloneTimeout is how long the clone of the default branch one delivery works in may take, seconds.
var CloneTimeout = 600

// KeepDeliveries is how many of the loop's deliveries the state file remembers.
var KeepDeliveries = 100

// NewestRuns is how many of the newest night runs a tick lists: one full page, so one call.
var NewestRuns = 100

var Deliver = deliverRuns

// deliverRuns delivers every night run the loop started that has ended and still waits for it
// (`plan.awaiting_delivery`). Each line says what happened; nothing here raises. GitHub lists runs
// by when they were created, so a long run ends behind every run started since: one the newest
// leave out is read by its id (`olderRuns`). On 2026-12-26 a review of 283 minutes ended behind 56
// newer runs, the 50 listed left it out, and housekeeping started it again as a dead run's.
func deliverRuns(ctx *hctx.Context, workspace string /* = None */) []string {
	var runs []*pyjson.Object
	if exc, failed := herr.Catch[*herr.GitHubError](func() {
		runs = ctx.GH.ListRuns(config.NightWorkflow, "", NewestRuns, false)
	}); failed {
		return []string{"could not list the night runs to deliver: " + exc.Error()}
	}
	// One read for the whole tick, conditional like every GET: unchanged, it costs no rate limit.
	var state *pyjson.Object
	if exc, failed := herr.CatchHarness(func() { state = ctx.Store.Load() }); failed {
		return []string{"could not read which night runs wait for delivery: " + exc.Error()}
	}
	older, over, notes := olderRuns(ctx, state, runs)
	scratch := workspace
	if scratch == "" {
		scratch = config.GithubEnv()["RUNNER_TEMP"]
		if scratch == "" {
			scratch = os.TempDir()
		}
	}
	for _, run := range append(runs, older...) {
		if plan.AwaitingDeliveryIn(ctx, state, run) {
			notes = append(notes, deliverRun(ctx, run, scratch))
		} else if id := py.Str(run.Get("id")); state.Obj(plan.LoopRuns).Has(id) && !py.In(run.Get("status"), plan.Live...) {
			over = append(over, id) // delivered, given up on, or ended too long ago
		}
	}
	return append(notes, forget(ctx, over)...)
}

// olderRuns is the runs the loop has yet to see through (`plan.LoopRuns`) that `listed` leaves out,
// each read by its id, with the ids of those GitHub no longer has and a note for each it could not
// read, which the next tick reads again.
func olderRuns(ctx *hctx.Context, state *pyjson.Object, listed []*pyjson.Object) ([]*pyjson.Object, []string, []string) {
	seen := map[string]bool{}
	for _, run := range listed {
		seen[py.Str(run.Get("id"))] = true
	}
	var older []*pyjson.Object
	var gone []string
	notes := []string{}
	for _, runID := range state.Obj(plan.LoopRuns).Keys() {
		if seen[runID] {
			continue
		}
		exc, failed := herr.Catch[*herr.GitHubError](func() { older = append(older, ctx.GH.GetRun(runID)) })
		if failed && exc.Status == 404 {
			gone = append(gone, runID)
		} else if failed {
			notes = append(notes, fmt.Sprintf("could not tell whether run %s waits for delivery: %s", runID, exc.Error()))
		}
	}
	return older, gone, notes
}

// forget drops runs the loop has nothing more to do for from `plan.LoopRuns`.
func forget(ctx *hctx.Context, over []string) []string {
	if len(over) == 0 {
		return nil
	}
	if exc, failed := herr.CatchHarness(func() {
		ctx.Store.Update(func(state *pyjson.Object) any {
			for _, runID := range over {
				state.Obj(plan.LoopRuns).Pop(runID)
			}
			return nil
		}, "the loop's runs that are over")
	}); failed {
		return []string{"could not drop the loop's runs that are over: " + exc.Error()}
	}
	return nil
}

func deliverRun(ctx *hctx.Context, run *pyjson.Object, scratch string) string {
	runID := py.Str(run.Get("id"))
	what := "run " + runID
	var tries int
	if exc, failed := herr.Catch[*herr.GitHubError](func() {
		tries = countTry(ctx, runID, plan.LoopRef(run))
	}); failed {
		return fmt.Sprintf("could not deliver %s: the state file refused its try (%s)", what, exc.Error())
	}
	var outcome *pyjson.Object
	var found bool
	if exc := herr.Try(func() {
		planned, err := Fetch(ctx, plan.LoopRef(run))
		if err != nil {
			herr.Raise(err)
		}
		what = fmt.Sprintf("%s (run %s)", What(planned), runID)
		herr.Must(os.MkdirAll(scratch, 0o777))
		tmp, err := os.MkdirTemp(scratch, fmt.Sprintf("deliver-%s-", runID))
		herr.Must(err)
		defer func() { herr.Must(os.RemoveAll(tmp)) }()
		out := filepath.Join(tmp, "out")
		found = downloadWork(ctx, runID, out)
		repo := clone(ctx, filepath.Join(tmp, "repo"))
		asRun := withRunID(ctx, runID)
		deliverer := deliver.NewDeliverer(asRun, planned, out, repo, "", nil, "")
		deliverer.Chain = false // this tick's sweep plans the next runs itself
		outcome = deliverer.Run()
	}); exc != nil {
		left := plan.DeliverTries - tries
		then := "its item is left to housekeeping, as a dead run's"
		if left > 0 {
			then = fmt.Sprintf("it is tried again next tick (%d more)", left)
		}
		return fmt.Sprintf("could not deliver %s, try %d of %d "+
			"(%s: %s): %s", what, tries, plan.DeliverTries,
			herr.Name(exc), py.SliceTo(redact.Redact(herr.Str(exc), nil), 300), then)
	}
	status := py.OrStr(outcome.Get("status"), "")
	if exc, failed := herr.Catch[*herr.GitHubError](func() {
		Record(ctx, runID, pyjson.New("done", true, "status", status))
	}); failed {
		return fmt.Sprintf("delivered %s: %s, but its record was refused (%s)", what, status, exc.Error())
	}
	text := fmt.Sprintf("delivered %s: %s", what, status)
	if !found {
		text += " (its model job left no upload)"
	}
	return text
}

func countTry(ctx *hctx.Context, runID string, ref string) int {
	tries := 0

	change := func(state *pyjson.Object) any {
		book, ok := state.Get(plan.Deliveries).(*pyjson.Object)
		if !ok {
			book = pyjson.New()
			state.Set(plan.Deliveries, book)
		}
		entry, ok := book.Get(runID).(*pyjson.Object)
		if !ok {
			entry = pyjson.New()
		}
		tries = py.MustInt(py.Or(entry.Get("tries"), 0)) + 1
		book.Set(runID, entry.Copy().Set("ref", ref).Set("tries", tries).Set("at", iso(ctx.Now())))
		byAge := py.SortedBy(book.Keys(), func(key string) []any { return []any{py.OrStr(book.Obj(key).Get("at"), "")} })
		for _, old := range byAge[:max(0, len(byAge)-KeepDeliveries)] {
			book.Delete(old)
		}
		return nil
	}

	ctx.Store.Update(change, "delivering run "+runID)
	return tries
}

func Record(ctx *hctx.Context, runID string, fields *pyjson.Object) {
	change := func(state *pyjson.Object) any {
		state.Obj(plan.LoopRuns).Pop(runID) // seen through
		book, ok := state.Get(plan.Deliveries).(*pyjson.Object)
		if !ok {
			return nil
		}
		if entry, ok := book.Get(runID).(*pyjson.Object); ok {
			entry.Update(fields)
		}
		return nil
	}

	ctx.Store.Update(change, "delivered run "+runID)
}

func downloadWork(ctx *hctx.Context, runID string, out string) bool {
	herr.Must(os.MkdirAll(out, 0o777))
	var found []*pyjson.Object
	for _, a := range ctx.GH.ListArtifacts(runID) {
		if a.Get("name") == WorkArtifact && !a.Truthy("expired") {
			found = append(found, a)
		}
	}
	if len(found) == 0 {
		return false
	}
	data := ctx.GH.DownloadArtifact(found[0].Get("id"))
	root, err := filepath.EvalSymlinks(out)
	herr.Must(err)
	root, err = filepath.Abs(root)
	herr.Must(err)
	archive, err := zip.NewReader(bytes.NewReader(data), int64(len(data)))
	if err != nil {
		herr.Raise(zipError(err, ""))
	}
	for _, member := range archive.File {
		if !inside(root, member.Name) {
			herr.Raise(valueError("the upload holds a path outside it: %s", py.Repr(member.Name)))
		}
	}
	extractAll(archive, root)
	return true
}

func inside(root, name string) bool {
	path := name
	if !filepath.IsAbs(path) {
		path = filepath.Join(root, path)
	}
	path = filepath.Clean(path)
	return path == root || strings.HasPrefix(path, root+string(filepath.Separator))
}

func extractAll(archive *zip.Reader, root string) {
	for _, member := range archive.File {
		var parts []string
		for _, part := range strings.Split(member.Name, "/") {
			if part != "" && part != "." && part != ".." {
				parts = append(parts, part)
			}
		}
		arcname := strings.Join(parts, string(filepath.Separator))
		isDir := strings.HasSuffix(member.Name, "/")
		if arcname == "" && !isDir {
			herr.Raise(valueError("Empty filename."))
		}
		target := filepath.Clean(filepath.Join(root, arcname))
		if upper := filepath.Dir(target); upper != "" {
			if _, err := os.Stat(upper); err != nil {
				herr.Must(os.MkdirAll(upper, 0o777))
			}
		}
		if isDir {
			if info, err := os.Stat(target); err != nil || !info.IsDir() {
				if err := os.Mkdir(target, 0o777); err != nil {
					if info, statErr := os.Stat(target); statErr != nil || !info.IsDir() {
						herr.Raise(err)
					}
				}
			}
			continue
		}
		source, err := member.Open()
		if err != nil {
			herr.Raise(zipError(err, member.Name))
		}
		func() {
			defer source.Close()
			target, err := os.OpenFile(target, os.O_WRONLY|os.O_CREATE|os.O_TRUNC, 0o666)
			herr.Must(err)
			defer target.Close()
			if _, err := io.Copy(target, source); err != nil {
				herr.Raise(zipError(err, member.Name))
			}
		}()
	}
}

func zipError(err error, name string) error {
	switch {
	case errors.Is(err, zip.ErrFormat):
		return &py.Error{Type: "BadZipFile", Msg: "File is not a zip file"}
	case errors.Is(err, zip.ErrChecksum):
		return &py.Error{Type: "BadZipFile", Msg: "Bad CRC-32 for file " + py.Repr(name)}
	}
	return err
}

func clone(ctx *hctx.Context, into string) string {
	url := fmt.Sprintf("%s/%s.git", ctx.Cfg.ServerURL, ctx.Cfg.Repo)
	git.NewGit(filepath.Dir(into), nil).Run(true, CloneTimeout, nil, "clone", "--quiet", "--filter=blob:none",
		"--no-tags", "--branch", ctx.Cfg.DefaultBranch, url, into)
	return into
}
