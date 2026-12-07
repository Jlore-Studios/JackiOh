package clock

import (
	"os"
	"path/filepath"
	"testing"
)

// TestMain reads America/Havana from testdata/zoneinfo, a copy of tzdata 2026e's, the rules the
// answers in testdata.json were taken under, not from the host's zone database: a runner's newer
// tzdata keeps Havana on UTC-4 past 1 November 2026, and the cases' answers moved with it (#5731,
// `bot selftest` on main, run 47741880666). Go reads $ZONEINFO before the host's zone files and the
// embedded `time/tzdata`; a zone the copy lacks still comes from those.
func TestMain(m *testing.M) {
	dir, err := filepath.Abs(filepath.Join("testdata", "zoneinfo"))
	if err != nil {
		panic(err)
	}
	if err := os.Setenv("ZONEINFO", dir); err != nil {
		panic(err)
	}
	os.Exit(m.Run())
}
