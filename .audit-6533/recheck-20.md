NEW CHECKED-AT:
**Checked at** `1cea938867`, plus #6533's pull request. Since `cfc78bd12f` (`git log cfc78bd12f.. -- <its files>`, less `c43a77623e`, #5962's own pull request): `8544c123c5` (#6321, R6313000) runs the sweep's expiry cancel, as the catalog cancel already did, in its own transaction under the seat epoch's fence (`queue.rs`'s new `cancel_fenced`), a fenced cancel skipped without failing the sweep and forgetting nothing, so a draining older server no longer ends the newer server's tickets (What moves it, Files; Z6, which this decides). `b69222c46c` (#6158, R6004001) has the sweep's `held_win_rates` read the one row the card statistics' last load kept (`api::stats::match_win_rates`) in place of a load of the snapshot, the empty table when none is kept; the read keeps its place before any seat or claim, so it moves no row's state, only Z9's and Z15's wording of what the tickets wait on. `adce971d7b` (#6133) reads `get_me`'s `queued` with the series, consent and co-op reads in one statement (the stores' `me_reads`, Postgres's `exists (... status = 'queued')`), the same answer (Files). `c491df77cc` (#6257) runs a co-op start on a task of its own from its seat claim, its transaction still canceling both players' open tickets (Z16 unchanged). `c34df78dac` (#6525), `4966bb871b` (#6410), `3f876f6b85` (#6455), `8f2fdac515` (#6454), `e673afff14` (#6363), `11bb4cb7d1` (#6375), `d2a0d99794` (#6396), `1b741d902b` (#6356), `1afa8d4f1d` (#6306), `af75482d70` (#5843), `ca01e48ee1` (#6229), `148df33a3f` (#6121), `3e9f01837f` (#6136), `ff5dd6fde5` (#6122), `31973a03d6` (#5869) and `d13d9d786d` (#5891) touch none of its functions or fields and move no row. `main`'s newer commits (`1cea93886..2dcc2549f`) touch none of its files.

ROW EDITS:

1. Files (line 1111). Old:
`try_pair`,
`pair_with_bots`,
New:
`try_pair` and its `cancel_fenced`,
`pair_with_bots`,

2. Files (line 1119). Old:
`crates/server/src/api/auth.rs` (`get_me`'s `queued`)
New:
`crates/server/src/api/auth.rs` (`get_me`'s `queued`, read since #6133 by the stores' `me_reads`)

3. What moves it (lines 1140-1141, the line break kept). Old:
every ticket unheard for longer than `QUEUE_TICKET_STALE_MS` canceled,
R897000;
New:
every ticket unheard for longer than `QUEUE_TICKET_STALE_MS` canceled,
fenced since #6321, R897000, R6313000;

4. Z6, the whole row. Old:
| Z6 | open, judged by an older server in a deploy's overlap | Reachable: an overlap longer than `QUEUE_TICKET_STALE_MS`: the older server, past its window, hears nobody its traffic has left and judges the newer server's tickets on its own map (and while requests reach both, each judges the other's) | **Unspecified**: R897000 keeps "one map per server" and says nothing of two at once; R5159000 fenced its own cancel because "an unfenced cancel would end the newer server's fresh tickets", and R1523000 fences every claim | The expiry's `tickets_cancel` takes no `seats_fence` (the stamp's cancel does), so the older server cancels as stale every open ticket it has not heard from for a window, a live one the newer server hears included, whose wait then ends as Z3's. Not checked (below): `crates/server/tests/api/queue.rs::r5159000_a_ticket_from_before_a_patch_ends_at_the_next_sweep::r5159000_a_sweep_on_the_old_epoch_cancels_no_ticket` fences the stamp's cancel only |
New:
| Z6 | open, judged by an older server in a deploy's overlap | Reachable: an overlap longer than `QUEUE_TICKET_STALE_MS`: the older server, past its window, hears nobody its traffic has left and finds the newer server's tickets stale on its own map | Left open for the newer server to judge: the expiry's cancel runs in its own transaction under the seat epoch's fence, and a fenced one is skipped without failing the sweep, the ticket's seed, seat entry and presence kept and no `queue.expired` logged; on the current epoch canceled as Z3 (R6313000, amending R897000; R5159000's catalog cancel likewise, R1523000) | **#6321: was unspecified, decided**: the expiry's `tickets_cancel` took no `seats_fence` (the stamp's cancel did), so the older server canceled as stale every open ticket it had not heard from for a window, a live one the newer server heard included; both cancels now go through `cancel_fenced`. `crates/server/tests/api/queue.rs::r897000_an_abandoned_ticket_expires_before_it_seats_anyone::r6313000_a_stale_ticket_on_the_old_epoch_stays_open_past_the_listening_window` (the epoch bumped as a newer server's boot does), `…::r5159000_a_ticket_from_before_a_patch_ends_at_the_next_sweep::r5159000_a_sweep_on_the_old_epoch_cancels_no_ticket` (the stamp's cancel). **Unspecified**: while requests reach both, the newer server, once it has listened a window, still judges on its own map a ticket whose owner's requests reach only the older one; R6313000 takes the traffic to have moved ("it hears nothing once the players' requests reach the newer one") |

5. Z9's Expected. Old:
Both claimed in one statement once the sweep holds the win-rate snapshot, seated by the seed's coin, ranked (§9.5, R5351000, R1989000);
New:
Both claimed in one statement once the sweep holds the win-rate snapshot (since #6158 the one row the card statistics' last load kept, never a load, the empty table when none is), seated by the seed's coin, ranked (§9.5, R5351000, R6004001, R1989000);

6. Z15's Expected. Old:
a ticket canceled while the statistics load stays canceled (R5351000);
New:
a ticket canceled while the sweep reads the win-rate table stays canceled (R5351000, R6004001);

7. Z13's Expected (a quote #5837 removed from R1454, see CITATION SCAN). Old:
which R1450 ("The grace is longer than any start in flight") and R1454 ("which is what a crash or a restart mid-start leaves") let go.
New:
which R1450 ("The grace is longer than any start in flight") and R1454 ("the queue's sweeper frees a bot and its player if the claimed match is unstarted `BOT_STALE_START_SECONDS` (60) after the claim") let go.

8. Z14's Expected (formatting only: the ruling has the backticks). Old:
"forgets the claim's open skeleton and records the failed start with the tickets claimed"
New:
"forgets the claim's `open` skeleton and records the failed start with the tickets claimed"

9. Not checked paragraph (line 1173). Old:
Not checked: Z2's race at the route, Z6's overlap, Z8's room or lobby game with a ticket open,
New:
Not checked: Z2's race at the route, Z6's newer server judging a ticket heard only by the older, Z8's room or lobby game with a ticket open,

No new row. The edited Z6 cites an existing test that reaches it through the real machinery (`try_pair` against the fake store's `seats_fence`, with the epoch moved on); only its residual Unspecified clause is reached by no test (listed in Not checked, as before).

MISMATCH:
None new. Z5's named mismatch stands unchanged (#6321 left `expiry_due`'s gate and `pair_with_bots`'s `fallback_due` read as they were).

CITATION SCAN:
Every Rust test cited in Z1-Z19 (59 citations, `…::` resolved to the row's last named file) still exists under that name, in the named file and top-level module; none was renamed or moved, though `queue.rs`'s r5351000 tests were reworked by #6158 to hook `MATCH_WIN_RATES_READ` (names kept). The two web test titles (`play.test.tsx` "R897000 a queue the server no longer holds ends the wait with the rejoin message", `liveGame.test.tsx` "R897000 a queue the server no longer names twice in a row is forgotten, and the follower stops") and the message "Your queue expired. Find a match to queue again." still read. Quoted sources: §9.5's four quotes, 0004's "one live ticket per profile, race-proof", R5159000, R1453, R0263 and R1450's two still read; R897000's three ("A restarted server judges nothing until it has listened one window", "no person, no bot, no grace charged, no phantom loss", "one map per server") read across the note's hard line breaks; R890000's reads with backticks around `open` (edit 8); `pg.rs` no longer holds "a matched ticket keeps the discarded id", as Z14 says. One broken: Z13's R1454 quote "which is what a crash or a restart mid-start leaves" was removed by `e97915e84` (#5837, the ruling notes' fixed template, a file outside this state's list); edit 7 replaces it with the note's current line.
