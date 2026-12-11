# State 26 (this device's push subscription): re-check

## NEW CHECKED-AT:

**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `2b94162e41` (#5971) gives `NotificationSettings`' failed load a Try again that reads the settings again, `pushOn` still read once on mount (PU15 holds); `c34df78dac` (#6525), `4966bb871b` (#6410), `3f876f6b85` (#6455), `11bb4cb7d1` (#6375), `d2a0d99794` (#6396), `1b741d902b` (#6356), `af75482d70` (#5843), `ca01e48ee1` (#6229), `148df33a3f` (#6121) and `adce971d7b` (#6133) change other functions of `fake.rs` and `pg.rs`, none of the `push_subs_*`; no row moves. `push.ts`, `signOut.ts`, `net/daily.ts` and `notify.rs` are unchanged.

## ROW EDITS:

None.

## CITATION SCAN:

All 9 vitest citations (PU1 to PU9) found verbatim in `apps/web/src/daily/push.test.ts` and `apps/web/src/net/auth-flows.test.ts`; the one Rust citation, PU12's `crates/server/tests/api/daily.rs::a_subscription_added_past_push_max_devices_replaces_the_oldest_at_once`, found as `fn` in that file.

## TESTS RUN:

None needed: no row moved and no test was added.
