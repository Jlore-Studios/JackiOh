package clock

import (
	"os"
	"testing"
)

// TestMain reads every zone the tests name from testdata/zoneinfo, IANA tzdata 2026e, the rules
// testdata.json's cases were taken under. Go reads ZONEINFO before the host's zoneinfo, so a runner
// whose tzdata changed a zone's rules (Cuba kept UTC-4 the year round from late 2026, and
// America/Havana's cases failed on CI) changes nothing here. A zone not in the directory still
// comes from the host. The harness itself keeps reading the host's zoneinfo.
func TestMain(m *testing.M) {
	if err := os.Setenv("ZONEINFO", "testdata/zoneinfo"); err != nil {
		panic(err)
	}
	os.Exit(m.Run())
}
