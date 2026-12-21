// infra/github.json (#8591): the record of what GitHub's settings for this repository should hold,
// which a session applies through GitHub's API (infra/README.md). The bot selftest reads it where the
// harness or a workflow depends on a setting: the merge queue's ruleset, the two owners and who an
// alert is assigned to.
package tests

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
)

type infraMergeQueue struct {
	MergeMethod                  string `json:"merge_method"`
	GroupingStrategy             string `json:"grouping_strategy"`
	MaxEntriesToBuild            int    `json:"max_entries_to_build"`
	MinEntriesToMerge            int    `json:"min_entries_to_merge"`
	MaxEntriesToMerge            int    `json:"max_entries_to_merge"`
	MinEntriesToMergeWaitMinutes int    `json:"min_entries_to_merge_wait_minutes"`
	CheckResponseTimeoutMinutes  int    `json:"check_response_timeout_minutes"`
}

type infraRuleset struct {
	ID          int64            `json:"id"`
	Target      string           `json:"target"`
	Enforcement string           `json:"enforcement"`
	Include     []string         `json:"include"`
	MergeQueue  *infraMergeQueue `json:"merge_queue"`
	Rules       []string         `json:"rules"`
}

type infraGitHub struct {
	Repository       string `json:"repository"`
	BranchProtection map[string]struct {
		RequiredStatusChecks struct {
			Strict   bool     `json:"strict"`
			Contexts []string `json:"contexts"`
		} `json:"required_status_checks"`
	} `json:"branch_protection"`
	Rulesets  map[string]infraRuleset `json:"rulesets"`
	Variables map[string]struct {
		Value string `json:"value"`
		Why   string `json:"why"`
	} `json:"variables"`
}

// readInfraGitHub reads infra/github.json.
func readInfraGitHub(t *testing.T) infraGitHub {
	t.Helper()
	path := filepath.Join(config.RepoRoot, "infra", "github.json")
	file, err := os.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	var record infraGitHub
	if err := json.NewDecoder(file).Decode(&record); err != nil {
		t.Fatalf("%s: %v", path, err)
	}
	return record
}

// #8591: Terraform is gone. infra/ holds the three records, and no Terraform file, so no setting is
// written where nothing applies it.
func TestInfra_HoldsTheRecordsAndNoTerraform(t *testing.T) {
	infra := filepath.Join(config.RepoRoot, "infra")
	for _, name := range []string{"github.json", "cloudflare.json", "supabase.json", "README.md"} {
		if _, err := os.Stat(filepath.Join(infra, name)); err != nil {
			t.Error(err)
		}
	}
	for _, pattern := range []string{"*.tf", "*.tfvars", "*.tfstate", ".terraform.lock.hcl"} {
		found, err := filepath.Glob(filepath.Join(infra, pattern))
		if err != nil {
			t.Fatal(err)
		}
		assertEqual(t, found, []string(nil))
	}
	record := readInfraGitHub(t)
	assertEqual(t, record.Repository, "Jlore-Studios/JackiOh")
	// The five checks the bots wait on (`required_checks` in .harness/config.json).
	assertEqual(t, record.BranchProtection["main"].RequiredStatusChecks.Contexts,
		[]string{"rust", "web", "e2e smoke", "db", "bot selftest"})
	assertEqual(t, record.BranchProtection["main"].RequiredStatusChecks.Strict, false)
}
