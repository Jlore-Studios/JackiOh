# Vainglorious: handoff (2026-12-17, 23:50 UTC)

The overseeing session for the Vainglorious set handed off here. This file covers what is done, what is in flight, who owns each remaining part (the night bot or a person), and what unblocks it. The live versions of this state are:
- the wave 1 board, comment 7776445924 on #7753;
- the rule-14 handoff, comment 7712793700 on #5865.

## Where it stands, in one paragraph

Every card of the complete list is built. All 266 entries (219 cards and 47 tokens) are in one bundle pull request, **#7926** (`claude/vg-w1-bundle`, auto-merge on). It has not merged yet:
- it stalled for 14 hours on a subscription error;
- main has moved about 80 commits since, so #7926 is `dirty` again.

The bundle pushed its main merge a8b2751f at handoff, but main has moved again and #7926 now conflicts in `apps/web/src/game/Game.tsx`. Once #7926 merges, the following remain:
- the cleanup;
- two follow-up pull requests: the ICE grant and Stinkyscape++ Balance Changes V;
- the release, **#8144**.

Everything after the release is queued for the night bot.

## 1. Wave 1: what a person (or a Claude session) still does

### 1a. Land #7926

- Head at handoff: **a8b2751f** (pushed 23:41 UTC). It holds main through caf87ef1 and all five of Balance V's daily-fuzz fixes (01d20b11, ecea3a41, 85606d7c, 5a893ebe, 8233a9c7), each checked by subject. That merge resolved `script.rs`'s imports and `view_for.rs`'s hand-view wrapper, keeping both sides: `with_mode_preview` wraps `with_disenchant`.
- **Next step:** main has moved again (a0f73842), and #7926 is `dirty`, with one conflict in `apps/web/src/game/Game.tsx`. Merge main into `claude/vg-w1-bundle`, resolve it, push, and let CI run. Auto-merge is on, so a green head merges by itself. Before it pushed, the bundle's local checks on a8b2751f passed `cargo fmt` and the engine's tests (testkit, ts), with no diff in the generated files. The checks, fuzz, cards, clippy and WASM were cut short at handoff, so CI is the first full run on this head. The bundle's own handoff is comment 7777756995 on #7753.
- Comment density has tipped on every main merge. Main's commits add web comments, so check `jackioh comments check` after each merge and trim the bundle's own comments if it fails.
- #7926 closes #7758 and #7773–#7784. It does not close #7753: that issue stays open for the release.
- Three behaviour notes are in its body, all following existing rulings:
  - Lyra moved to the enemy side is summoning sick there;
  - a Dormant linked partner survives;
  - Call to Chaos (Vain Edition)'s giant fizzles when a Spell-immune card holds the middle lane.

### 1b. After #7926 merges: cleanup

- Close the piece pull requests #7815, #7816, #7817, #7820, #7821 and #7824. Each gets a one-line comment that #7926 carried it, and none has auto-merge on. #7806 is already merged.
- Close #7760 and #7767–#7771 the same way: #7926 carried their code but doesn't name them.
- Check that #7758 closed. It unblocks the night bot's P1 and P2 issues (below).

### 1c. Two follow-up pull requests (their branches are pushed; their sessions are archived)

- **ICE grant:** `claude/vg-w1-ice-grant` @ da341f4d. Merge main into it and open "Patch: ICE keeps its pack's cards for a ranked win (#7769)" with auto-merge on. This is the owner's call that ICE "acts like a pack in ranked games".
- **Stinkyscape++ Balance Changes V (#7867):** `claude/ssp-balance-v` @ 8233a9c7. Merge main into it, keeping its own side of `spec/pending/7867.md`, and open the #7867 pull request with auto-merge on. Its five daily-fuzz fixes are already in #7926 as cherry-picks; the merge will see them as the same changes. Its sixth item, 03dccd41, was left out of #7926 on purpose.
  - The owner's list is verbatim in #7867. It ships with Vainglorious (the minerals' Disenchant line especially).

### 1d. The release, #8144 (`human`): the set ships to staging with the AI gated

The owner's call of 2026-12-16: the set ships once every card is built, staging first, and production on the owner's word. #8144 waits on #7758, #7867 and the six intro issues: once the set ships, the daily audio run's intro test reads every shipped set. It contains:
- the set-table row `Held` → `Shipped` (`crates/engine/src/wire/catalog_types.rs`, R3114000). That push sets off the shadow-ban sweep, `sweep.yml`;
- `AI_DECK_GATED_SETS` holding Vainglorious, and the R5678002 pin in `crates/ai/tests/ai/deck.rs`;
- one pending fragment claiming the set (`tier:major`);
- the voice lines rendered (`[gen:voice]`), with the voice budget grown if needed (as R5222002 did);
- the seed-pinned tests re-pinned (as #5305 and #5712 did);
- **REVIEW.md run by a separate session** (CLAUDE.md rule 8), with its report on the pull request;
- then dispatch `promote staging`. **Production only on the owner's word.**

## 2. What the night bot owns (all queued `bot:build`, each its own pull request)

Each issue starts by itself when its blocker closes: the bot skips an issue whose "Blocked by #n" names an open issue. **To unblock one early**, delete its "Blocked by" line, or close the blocker. Don't unblock P1 or P2 before #7926 merges: they would build without the set's cards.

| Part | Issues | What | Blocked by | Unblocks when |
| --- | --- | --- | --- | --- |
| P1 words | #8002 (#1–#45), #8003 (#46–#90), #8004 (#91–#135), #8005 (#136–#180), #8006 (#181–#220) | review and fix flavour, voice lines and zh; a table per entry | #7758 | #7926 merges |
| P1 Rank term | #8007 | the `Rank` glossary term, its zh and its rules-only row | #7758 | #7926 merges |
| P2 FX | #8008, #8009, #8010 | the 29 FX rows still "pending" | #7758 | #7926 merges |
| P2 intros | #8011, #8012, #8014, #8015, #8016, #8017 | intros for the 74 Legendaries, Mythics and tokens printed so (FluidSynth) | #7758 | #7926 merges |
| Wave 2 AI groups | #7980–#7999 (20 groups; all 219 non-token cards, each in exactly one) | judge the "unjudged" AI waivers, teach the AI each card the sweep flags, sweep until at most a fifth of the group stays banned | #7979 | the release's sweep report lands |
| Wave 2 closer | #8000 | a sweep of record with at most 43 bans; `AI_DECK_GATED_SETS` drops Vainglorious | #7980–#7999 | the 20 groups merge |
| Wave 3 | #8001 | the AI uses every card: a sweep bans none (split it per card if more than 4 are banned) | #8000 | the closer merges |

Not the bot's (`human`):
- **#7979**: close it when the release's sweep report is under `training/history/` on main. That happens through the sweep's own pull request, or by committing the report from the run's artifact if `--write` refused. This unblocks all 20 AI groups.
- **#8144**: the release (above).
- After #8000 merges, a person dispatches `promote staging` again.

Production waits for P1, P2 and the owner's word.

## 3. Trackers

- **#5865**: the whole set (rule-14 handoff: comment 7712793700).
- **#7753**: wave 1 (board: comment 7776445924). Its sub-issues hold the parts and the release, #8144.
- **#7754**: wave 2. **#7755**: wave 3. **#7756**: P1. **#7757**: P2. Each lists its parts in a "Parts (2026-12-17)" section and links them as sub-issues.
- **#7867**: Stinkyscape++ Balance Changes V.
- The plan of record is `docs/vainglorious-set.md`, which #7926 brings to main. VG5 holds the slices and VG6 the road to staging.
- The designer's readings from the daily-fuzz fixes are still to be folded into VG4/#7316.

## 4. Sessions and branches

All of this overseer's child sessions are archived (closed out at handoff). Their work is on these branches:

| Branch | Holds |
| --- | --- |
| `claude/vg-w1-bundle` | #7926 (wave 1, every card) |
| `claude/vg-w1-ice-grant` | the ICE grant, still to be opened as a pull request |
| `claude/ssp-balance-v` | Balance Changes V, still to be opened as a pull request |
| `claude/vg-w1-eng-*`, `claude/vg-w1-p3-mechanics` | the piece pull requests that #7926 carried; close them after it merges |
| `claude/vg-w1-k` … `claude/vg-w1-v` | the slices, all in #7926 |
| `vainglorious`, `claude/vainglorious-visuals` | the earlier integration and visuals branches |

## 5. Constraints that held throughout

- Never ship the set to production without the owner's word. Staging is approved by the owner's calls of 2026-12-16.
- CLAUDE.md:
  - rule 12: name every red check, and never skip or weaken a test;
  - rule 13: ask before disabling anything called from outside;
  - rule 14: keep the handoff comment current;
  - rule 15: every correction becomes a check.
- AI work is `difficulty:hard`, and rulings take their issue's block (R(N×1000)…).
- Sub-issues for the bot have no `(part n of m)` titles: the bot builds numbered parts one at a time. Use "Blocked by" only where a part needs another.
- The 7-day usage limit was at warning (it resets about 2026-12-22). A subscription billing error stopped the bundle session at 09:16 UTC on 2026-12-17.
