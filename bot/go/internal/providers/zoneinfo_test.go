package providers

import (
	"os"
	"path/filepath"
	"testing"
)

// TestMain reads America/Havana from clock's pinned copy of tzdata 2026e's
// (internal/clock/testdata/zoneinfo), the rules `TestLocalTimeIsFoldZero`'s answers were taken
// under, not from the host's zone database, which a newer tzdata changes (#5731; clock's
// zoneinfo_test.go says why).
func TestMain(m *testing.M) {
	dir, err := filepath.Abs(filepath.Join("..", "clock", "testdata", "zoneinfo"))
	if err != nil {
		panic(err)
	}
	if err := os.Setenv("ZONEINFO", dir); err != nil {
		panic(err)
	}
	os.Exit(m.Run())
}
