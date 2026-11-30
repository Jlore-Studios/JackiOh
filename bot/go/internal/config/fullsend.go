package config

// Fullsend (#505, #2748 section 2).
//
// `fullsend_adopt`: a queued parent that has open sub-issues is adopted as a fullsend tree by
// itself (`queue.AutoAdopt`), as `/harness fullsend` adopts one, with a comment that says so.
//
// `fullsend_send_backs`: how many times the reconcile may send one part back to the subscription
// that built it (`deliver.SendBack`), each with its findings; past it the reconcile fixes the part
// itself.
func init() {
	optional.Set("fullsend_adopt", false)
	optional.Set("fullsend_send_backs", 0)
}

// SendsBack is: `fullsend_send_backs` above 0.
func (x *Config) SendsBack() bool { return x.FullsendSendBacks > 0 }
