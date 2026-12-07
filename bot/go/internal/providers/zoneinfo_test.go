package providers

import (
	"os"
	"testing"
)

// TestMain reads every zone the tests name from the clock package's testdata/zoneinfo, IANA tzdata
// 2026e, as that package's own TestMain does, so a runner's newer tzdata (Cuba's rules from late
// 2026) changes no case here.
func TestMain(m *testing.M) {
	if err := os.Setenv("ZONEINFO", "../clock/testdata/zoneinfo"); err != nil {
		panic(err)
	}
	os.Exit(m.Run())
}
