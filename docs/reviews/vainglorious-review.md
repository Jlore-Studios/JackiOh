# JackiOh review — Vainglorious (pull request #7381)

Two passes. The second pass, at the pull request's new head, is the one that binds. The first pass, at 153fccc6, is kept below it as the record its fixes answer.

---

# Second pass — 2026-12-15 — `vainglorious` at 9dd7b346
Scope: the same as the first pass (Part A A1.3, A1.4 and A2 as they touch the set; Part B B3, B4 and B8; Vainglorious only), re-run over the 103 commits since 153fccc6 (208 files). Every first-pass finding was re-checked against the code.
Verdict: **FAIL**

BLOCKER ids: C-1.

The set stays Held. Shipping it needs the owner's own yes.

## Second-pass findings

| ID | Severity | Location (file:line or SPEC §) | Expected (SPEC §) | Observed | Evidence |
| --- | --- | --- | --- | --- | --- |
| C-1 | BLOCKER | `cargo jackioh fuzz --seeds 200` (B8); `crates/cards/src/scripts/vainglorious/c080_4_mechanic_break_v2.rs:36-39, 106` | B8: the fuzz is green. A3.6: a self-growing effect has a terminator. | The plain fuzz exits 1: "the changed cards' Radiant rotation: 1 of 6 seeds failed". Seed 4, with #80 forced Radiant into both decks, fails at step 201 (endTurn): "left a largest number of 3036 on stinkyscapeplus-127, past GROWTH_NUMBER_BOUND (2000): runaway growth inside one action". The hook that runs is an `endOfTurn` on S+ #127 Corvus, which prints none: `buffed … attack 366, health 1528`, a doubling. The forced #80's line (#80 → #80.1 → #80.4 Mechanic Break mk2) grants exactly that, "End of turn: Double this one's Attack and Health" (`GRANT_KEY = "doubleAtEndOfTurn"`). That grant doubles every turn without bound. The trace was not followed past the hook. | `cargo jackioh fuzz --from 4 --seeds 1 --cards vainglorious-080 --radiant`: "0 panic(s) … 1 past a growth bound" |
| C-2 | MAJOR | Required checks on 9dd7b346 (CLAUDE.md rule 12) | Each of `rust`, `web`, `e2e smoke`, `db`, `bot selftest` green on the head | Only `bot selftest` has completed (success). `rust`, `web`, `db` and `e2e smoke` have not reported: their run waits behind the runner gate. 3 runs have succeeded, 14 were skipped and 1 is waiting. This is the first pass's B-14, still open. | `gh api repos/…/commits/9dd7b346…/check-runs` |
| C-3 | MINOR (designer review owed) | §8.16 #91.1–#91.4; R5865453; #7316 | VG4.4: "the Heroic part designs them … the designer reviews them" | Coronation's four assistants are built and tested. R5865453 and §8.16 now agree that the build designs them (the first pass's B-10). The designer has not reviewed them on #7316. #91.1 Black Cat Charm's Radiant face is weaker in its draws (Unlucky 1, more tails) by design: tails feed Miho's Mighty, R5236020. The designer should confirm that this meets §5.2. Its card tests prove the coins and draws, but not that a tails is counted as Miho's Unlucky outcome; the engine's R5865402 tests cover that count in general. | `c091_1_black_cat_charm.rs:87-90` |
| C-4 | MINOR | `spec/08-catalog/8.16-vainglorious.md:3` (A2.2) | The intro's counts match the census | The intro still says "26 tokens". The census now counts 30: `catalog check` prints "Vainglorious (not shipped yet, R1420): 92 cards + 30 tokens". VG1 says 30. | §8.16 line 3 |
| C-5 | MINOR | §8.16 #69 cells; catalog text (the first pass's A-8, open) | R5865209 and VG2 #69: additive (7, 8, 9 / 14, 16, 18) | The row still reads "each attack dealing 15% more than the last", which reads as compounding. The code and test are additive: `devastation_flail_attacks_three_times_each_harder` asserts 7/8/9 and 14/16/18. | §8.16 row 69 |
| C-6 | MINOR | `crates/cards/src/scripts/vainglorious/c023_bonesaw.rs` tests | B3.3: each clause tested | Bonesaw's Equip choice ("Equipped, the host carries both and counts its own", per its header) has no test of its own. It shares Sorrow Blade's `choose_one`, which #22 tests. The three tests cover the gain, the third-attack Ignores Taunt and the Radiant gain with Frenzy. | `c023_bonesaw.rs` mod tests |
| C-7 | MINOR (owed by designer) | #7316 (the first pass's A-1 to A-4) | — | Still open: #4 and #4.2–#4.5 text, Book of Healing, the names-only list of 18, the VG4.5 confirmations, and Cast on Discard for shipped cards. The brief lets the set ship without them. | #7316 |

## First-pass findings, re-checked at 9dd7b346

| First pass | Status | Evidence |
| --- | --- | --- |
| B-1 #23 Bonesaw stub | fixed | Built (R5865906): the gain, the third attack's Ignores Taunt mark, and choose one through #22's `choose_one`. 3 tests; see C-6. |
| B-2 #69 Yates stub | fixed | Built (R5865990–R5865993, R5865938–R5865941): 10 tests cover each option, Mighty and the Flail's 7/8/9 and 14/16/18. The M/O/U/S/E opening is in the engine's `r5865401_*` (`vg_heroic_terms.rs:463, 488`). |
| B-3 #80.4 first effect | fixed | `BUILT = [0, 1, 2, 3]`; `r5865965_effect_0_makes_the_unit_an_animated_field_spell` and `r5865965_the_chosen_unit_becomes_an_animated_field_spell`. The card is now named Mechanic Break mk2 (R5519000's marks). |
| B-4, B-5 Mighty terms not tuned | fixed | `heroic.rs` `mighty_unlucky_needed` and `mighty_tribute` read `declared_or` (R5865754); `r5865754_mighty_waits_for_the_tuned_unlucky_count` and `r5865754_mighty_pays_the_tuned_tribute`. |
| B-6 Vox strike back | fixed | `combat.rs:941` chains the strike back (R5865857); `r5865857_radiant_its_strike_back_chains_too` and the engine's `r5865857_voxs_strike_back_jumps_through_the_attackers_adjacent_group`. |
| B-7 Viola lullaby test | passes now | It failed reproducibly at 153fccc6 (left 1, right 2). At 9dd7b346 it is among the 509 that pass. |
| B-8 thirteen cross tests | fixed | `cargo test -p jackioh-cards --test cards`: 1398 passed, 0 failed. The test edits were read for rule 12: each new entry in `aura_label.rs`, `card_text.rs`, `catalog.rs` and `references.rs` is an allowlist line with its reason, or a landed id. The `params.rs` change exempts an Immutable card's numbers, as `numbers_on` already does (`crates/engine/src/numbers.rs:326-335`, "Immutable: none (B3.4 rule 2)"), so it weakens no assertion. |
| B-9 handicap seed 89 | fixed | `fuzz --seeds 200 --handicap`: 200 passed, 0 failed; `--from 89 --seeds 1 --handicap`: passed (R5865937). |
| B-10 Coronation assistants | fixed (designer review owed, C-3) | #91.1–#91.4 built and tested; R5865453 rewritten; §7 has the four rows. |
| B-11 Lance Crystal-Item | fixed | The tests play VG #55 (`CRYSTAL_ITEM`, `c016_lance.rs:45, 118-120`). |
| B-12 Viola Discord and Radiant tracking | fixed | `discord_casts_a_discord_note_she_tracks`, `r5865455_a_radiant_note_is_tracked_as_three`, `r5865455_a_base_note_under_an_echo_aura_is_tracked_per_resolution`, `r5865455_a_note_spending_a_one_shot_echo_grant_is_tracked_per_resolution`. |
| B-13 Make-a-Wish ranking | fixed | `adds_the_top_of_the_ranking` asserts the arrival equals `ranked.first()` (`c083:85-106`). |
| B-14 CI not run | open | See C-2. |
| B-15 debug print | fixed | No `eprintln!` in `scripts/vainglorious/`; the integrator reports a scan in `acceptance.rs`. |
| B-16 Viola Echo count | fixed | It now counts granted repeats (`c054_viola.rs:169`, `RADIANT_NOTE_RESOLUTIONS + granted`), tested as above. |
| B-17 #3's vacuous tests | changed | `c003_3_mans_truther.rs` reworked (29 lines). Not re-read clause by clause. |
| B-18 clause-level gaps | addressed | 50 of the set's scripts gained tests. Spot-checked: #72's Burn amount is asserted (`c072:197-199`); #73 and #76 have `r5865701_a_potion_that_cannot_aim_there_is_not_cast_and_the_use_is_spent`; #13 has `r5865907_destroyed_as_it_attacks…` and `r64_a_blade_with_no_open_unit_zone_takes_the_backrow`; #92 has `the_granted_keywords_end_with_the_turn`. The other items were not re-verified one by one. |
| A-5 VG2 #18 | fixed | VG2 #18 now puts the Star "on the enemy's side (R5865707)". |
| A-6 VG2 #81.5 | fixed | VG2 now reads "rank by printed Attack plus Health, then cost (R5865310)". |
| A-7 #78.3 "a target" | fixed | VG2 #78.3: "heals one target its caster picks, a hero or a Unit (R19)". |
| A-8 #69 wording | open | C-5. |
| A-9 rarity sentence | fixed | §8.16 now states "26 Common, 31 Rare, 21 Epic, 9 Legendary and 5 Mythic, the tokens apart". |
| A-10 Viola's songs | unchanged | Still in VG2 and R5865456 only. MINOR, not repeated above. |
| A-1 to A-4 | open, the designer's | C-7. |

## Second-pass coverage of checks

| Check | Result | Evidence |
| --- | --- | --- |
| B3.1, B3.2 | pass | `jackioh-cards` builds; 117 scripts for 117 entries (92 cards less held #4, plus 26 tokens); no stub left (`grep STUB` finds none). |
| B3.3 tests run | pass | `cargo test -p jackioh-cards vainglorious`: 509 passed, 0 failed. `cargo test -p jackioh-cards --test cards`: 1398 passed, 0 failed. |
| B3.3 conformance | pass but MINOR C-6 | Re-read for every first-pass BLOCKER and MAJOR and for the new #91.1–#91.4 (each implements its §8.16 row on both faces). |
| A1.3 / A1.4 | pass but MINOR C-4, C-5 | The new tokens #91.1–#91.4 are the build's design (VG4.4), with no source text to diff. §7 holds their four rows ("VG #91, with #38 Miho", etc.); `r279` passes. |
| A2.2 | MINOR C-4 | `catalog check`: 92 cards + 30 tokens, 26/31/21/9/5, outside the totals. |
| B4 | pass | `cargo jackioh spec check`: "3466 rulings, 7926 proofs, 92477 citations in 5882 files, 39053 links: ok". |
| B8 | **FAIL** (plain) | `fuzz --seeds 200`: exit 1 (C-1); its Duos pass ("0 failed") and fused-pair pass ("0 failed") are green. `fuzz --seeds 200 --handicap`: exit 0, "200 passed, 0 failed, 0 panic(s) … 0 invariant violation(s)". |
| Other gates | pass | `catalog check` OK; `patches check` ok. |

## Second-pass not verified

The same limits as the first pass apply:
- No workspace tests, clippy, fmt, web, e2e, db or bot suites.
- The engine's `vg_*` rule tests were read, not run.
- Fuzz at 200 seeds, not 1,000.
- B-17 and most of B-18 were not re-read item by item.
- C-1 was not traced past the hook it names.

---

# First pass — 2026-12-15 — `vainglorious` at 153fccc6 (pull request #7381)
Scope: Part A (A1.3, A1.4, and A2 as it touches the set) and Part B (B3, B4, B8) for the held Vainglorious set only (tracker #5865; brief `docs/vainglorious-set.md`; source `JackiOh_Vainglorious_Cards.md`, v5 of 2026-12-14; `spec/08-catalog/8.16-vainglorious.md`; `crates/cards/src/scripts/vainglorious/`; R5865000–R5865999)
Verdict: **FAIL**

BLOCKER ids: B-1, B-2, B-3, B-4, B-5, B-6, B-7, B-8, B-9.

This report is from the separate review session that CLAUDE.md rule 8 asks for. The reviewer changed no code and no spec. The set stays Held: shipping it needs the owner's own yes, and this verdict does not give it.

## Findings

| ID | Severity | Location (file:line or SPEC §) | Expected (SPEC §) | Observed | Evidence |
| --- | --- | --- | --- | --- | --- |
| B-1 | BLOCKER | `crates/cards/src/scripts/vainglorious/c023_bonesaw.rs:1-10` | §8.16 #23: "After this attacks, it gains +2 Attack. The third time … Ignores Taunt; Choose one … or Equip". VG0: the set "ships … once every card the designer has written out is built". | The script is still `STUB (#5865), slice VG-G`. It returns `Script::default()` on both faces and has one test, which checks only that the entry is in the set. Its §8.16 Engine cell still reads "Stub … waits on A16", but A16 has landed (`crates/engine/src/items.rs:566` `become_animated_field_spell`, used by #22). `claude/vg-cards-g` is 0 commits ahead of `vainglorious`, so no branch is building it. | `the_stub_is_a_held_vainglorious_entry` (the only test) |
| B-2 | BLOCKER | `crates/cards/src/scripts/vainglorious/c069_yates.rs:1-10` | §8.16 #69: four Heroic options, a Mighty that opens on M/O/U/S/E, Devastation Flail, Wolf's Maw, Overwhelm, Iron Mandate | Still `STUB (#5865), slice VG-J`, with no hook on either face. `claude/vg-cards-j` is 0 commits ahead. #91 Coronation's Heroic pool therefore offers a Heroic card that does nothing. | `the_stub_is_a_held_vainglorious_entry` (the only test) |
| B-3 | BLOCKER | `crates/cards/src/scripts/vainglorious/c080_4_mechanic_break_v2.rs:9-12, 30-33` | §8.16 #80.4 both faces print "transform a Unit into a Field Spell with Animated on your turn" as effect (0) | Effect (0) is not built (`BUILT = [1, 2, 3]`). A `TODO(A16)` and R5865965 ("offers three of its four effects until A16 lands") hold it back, but A16 exists (`items.rs:566`), and R5865216 already names #80.4 among the cards it serves. The base face's stamp, an unstamped card's draw and the Radiant face's modes never reach the printed first effect. | `r5865965_the_stamp_reaches_only_the_built_effects`; R5865216 `cards:` vs R5865965 |
| B-4 | BLOCKER | `crates/cards/src/scripts/vainglorious/c038_miho.rs:23-24, 111, 121-122`; `crates/engine/src/heroic.rs:202-209` | §8.16 #38 Engine: "Tunes: unlucky 5 ↓ (Radiant 1)"; text "Mighty once you've been Unlucky {unlucky} times" | The Mighty threshold is fixed in the script's `static_flags.mighty.unlucky` from consts. `mighty_open` reads `flags_of` (`scripts.rs:359-370`, the registered face's flags), never the card's tuned `unlucky` param. An Upgrade, Degrade, Buff or Nerf changes the printed number but not the rule. | `the_unlucky_constants_are_the_catalogs_param` only compares the consts to the catalog. No test tunes the param. |
| B-5 | BLOCKER | `crates/cards/src/scripts/vainglorious/c044_catherine.rs:25-26, 129, 145-146`; `crates/engine/src/heroic.rs:213-221` | §8.16 #44 Engine: "Tunes: tribute 3 ↓ (Radiant 1)"; text "Mighty: Tribute {tribute}" | Same defect as B-4: `mighty_tribute` reads the fixed static flag, so tuning the `tribute` param changes the text but not the price. | `the_tribute_constants_are_the_catalogs_param` (consts only) |
| B-6 | BLOCKER | `crates/engine/src/combat.rs:918-936` (`strike_back`); `combat.rs:861-865` | §8.16 #67: "Damage this deals chains at random to an adjacent Unit". VG2 #67 and the script header (`c067_vox.rs:2`): "After a hit Vox deals (attacking or striking back)". | `chain_attack_damage` is called only from `strike`. Vox's strike back deals plain damage and never chains. R5865214 says "after a strike", which can be read either way. | Code read. No test covers a strike-back chain; `base_/radiant_its_hit_chains_through_the_adjacent_group_once_each` cover only attacks. |
| B-7 | BLOCKER | `crates/cards/src/scripts/vainglorious/c054_viola.rs:391` | R5865456: three Discord Notes play Lullaby: "enemy Units Dormant 2" | `cargo test -p jackioh-cards vainglorious` exits 101. Rerun alone, it fails the same way. | `r5865456_three_discord_notes_play_lullaby … FAILED`: `assertion left == right failed, left: 1, right: 2`. Total: 410 passed, 1 failed. |
| B-8 | BLOCKER | `crates/cards/tests/cross/*` (`cargo test -p jackioh-cards --test cards`) | B3.1 and §5: the catalog's cross tests green | Exit 101: 1385 passed, 13 failed. Every failure names a Vainglorious entry. They are listed after this table. | `test result: FAILED. 1385 passed; 13 failed` |
| B-9 | BLOCKER | `cargo jackioh fuzz --seeds 200 --handicap` (B8) | B8: "0 invariant violations" with `--handicap` | Exit 1: "fuzz-handicap: 1 of 200 seeds failed". Seed 89 (hard p1, turn 21, step 98) breaks I23: "c98 (stinkyscape-110, p1's) holds a different turnBuff after the step … with no transformed, degraded, upgraded or fused naming it". The failing seat's deck holds VG #87 Big Grab Bag (which adds random Items) and #69 Yates (a stub). The cause was not traced, and no failure of the same seed on `main` was found to call it pre-existing (rule 12). The plain run passed (exit 0). | `cargo jackioh fuzz --from 89 --seeds 1 --handicap`: "0 panic(s) … 0 replay mismatch(es), 1 invariant violation(s)" |
| B-10 | MAJOR | `crates/cards/src/scripts/vainglorious/c091_coronation.rs:1-4`; R5865453; §8.16 #91 | §8.16 #91 Base: "Add a random Heroic card and an assistant that helps it become Mighty" | **Owed and not started.** The card adds the Heroic card alone, and no `vainglorious-091-*` entry exists. Who owes the assistants is stated two opposite ways. R5865453 ("the designer's to design (#7316)"; Why: "The plan of record leaves the assistants to the designer") says the designer. VG4 item 4 ("ours to design … the Heroic part designs them … the designer reviews them"), VG2 #91, and #7316 ("The build will propose one assistant token per Heroic card (#91.1–#91.4)") say the build. The Radiant source reads "Radiant Mighty", which the row drops. | R5865453; `docs/vainglorious-set.md` VG4.4; issue #7316 (open). The proof is `r5865453_adds_a_random_heroic_card_alone`. |
| B-11 | MAJOR | `crates/cards/src/scripts/vainglorious/c016_lance.rs:22, 64-72` | §8.16 #16: "Whenever your opponent plays a Power-Item or Crystal-Item, this is Allured" | The Crystal-Item half of the trigger has no test. Every test plays VG #27, a Power-Item. | `r5865600_check` plays only `POWER_ITEM` |
| B-12 | MAJOR | `crates/cards/src/scripts/vainglorious/c054_viola.rs:247, 445; 129-136, 332-352` | §8.16 #54 Discord option; R5865455 (a Radiant Note's Echo 2 is tracked as three Notes) | The Discord option's Activate is only checked to be listed, never used. No test plays a Radiant Note with Viola on the field. | `mighty_discards_the_hand_then_runs_every_option` (listing only); `radiant_adds_four_free_notes` (never reads `tracked_plays_of`) |
| B-13 | MAJOR | `crates/cards/src/scripts/vainglorious/c083_make_a_wish_felinor.rs:72` | §8.16 #83 and R5865605: "the perfect card" is the top of Zephrys's ranking | The test asserts only that the added card is somewhere in the ranking (`ranked.iter().any(...)`), so any card from the pool would pass. | `r5865605_base_…`, `r5865605_radiant_…` |
| B-14 | MAJOR | Required checks on 153fccc6 | CLAUDE.md rule 12: no set reported green while a required check has not run | Every check run on the pull request's head (`rust`, `web`, `e2e smoke`, `db` and their jobs) is `cancelled`. None has completed green. | `gh api repos/…/commits/153fccc6…/check-runs` |
| A-1 | MINOR (owed by designer) | VG4.1; issue #7316 | §8.16 intro: "#4 Mobile Losers and its tokens #4.2 to #4.5 wait for the designer's text" | **Open.** #4.2 Jungle, #4.3 Mid, #4.4 Support and #4.5 Bot Mobile Loser are "TBD" in v5, so #4 is held and has no entry. Per the brief, the set can ship without them; the census counts them "as at most". #4.1 has an entry and is tested, but no shipped card makes it (B-8's `r279` failure). | Source `#4.2`–`#4.5`: "TBD" |
| A-2 | MINOR (owed by designer) | VG4.3; #7316; §8.16 #56 | — | **Open.** "Book of Healing" is read as Classic #3 Book of Heal until the designer writes a card or confirms the reading. | VG2 #56; R5865659 |
| A-3 | MINOR (owed by designer) | VG0 and VG4.2; #7316 | — | **Open.** The names-only list (Eye of Harvest, Aftershock, Travel Boots, Journey Boots, War Treads, Superscout 2000, Contraption, Weapon Infusion, Crystal Infusion, Level Juice, Scout Trap, Scout Cam, Halcyon Fold, Blackfeather, Lyra (Heroic), Malene (Heroic), Phinn, Silvernail) has no text, and the "Jacobi trash plebian" note is unanswered. None of these is in the catalog. | Source tail; #7316 "Text still to come" |
| A-4 | MINOR (owed by designer) | VG4.5; #7316 "Decisions" | — | **Open, unconfirmed.** Each of these readings changes how a card plays: #82 collectible; #44 Radiant 4/24 (the list's 12/12); #46 Radiant 2/8 (the list's 8/2); #49 Radiant 8/8 (the list's 4/4); #81.2 a Unit; #54.2 a Spell; #19's Radiant Activate ♾️; #18's zones; #25's Radiant aura; #13's Radiant stats; #9's Radiant cap; #50's four Drakes; #71's Radiant 15/33. The question of which shipped cards get Cast on Discard is also open. The mechanical diff confirms that the catalog follows each reading. | `docs/vainglorious-set.md` VG4.5 |
| A-5 | MINOR | `docs/vainglorious-set.md` VG2 #18 | R5865707 binds | VG2 says the Fallen Star is summoned "for Celeste's controller" and that "the controller's Fallen Stars" are Tributed. R5865707, §8.16 and the code put the Star on the enemy's side (`c018_celeste.rs:54`, `"player": "enemy"`). | VG2 row 18 vs R5865707 |
| A-6 | MINOR | `docs/vainglorious-set.md` VG2 #81.5 | R5865310 binds | VG2 says "the strongest are the highest-cost". R5865310, which the row and code follow, ranks by printed Attack plus Health, then cost. | VG2 row 81.5 vs R5865310 |
| A-7 | MINOR | §8.16 #78.3 | A1.3: each source clause is represented, or a reading explains it | The source says "Heal 12 health, draw 1". §8.16 reads "Heal a target 12". No VG2 row or R5865xxx ruling gives that reading; the script cites R19. | Source #78.3; §8.16 row 78.3 |
| A-8 | MINOR | §8.16 #69 cells; catalog text | R5865209, VG2 #69 (additive: 7, 8, 9) | "each attack dealing 15% more than the last" reads as compounding: on the Radiant face, 14 × 1.15² rounds to 19, not the 18 the designer's note gives. | §8.16 row 69: "15% more than the last" |
| A-9 | MINOR | §8.16 intro (A2.2) | Each set's §8 note states its rarity split | §8.16 prints no rarity sentence. The split, 26 Common / 31 Rare / 21 Epic / 9 Legendary / 5 Mythic with #4 counted, is only in VG1 and the census. It matches the recount: 91 entries are 26/31/21/8/5, and #4 is Legendary. It is needed at release. | `catalog check`: "Vainglorious (not shipped yet, R1420): 92 cards + 26 tokens; rarities 26 Common, 31 Rare, 21 Epic, 9 Legendary, 5 Mythic" |
| A-10 | MINOR | §8.16 #54 | — | Power Ballad's four songs (Fleeting Song, Tempo, Dissonance, Lullaby) are named only in VG2 and R5865456, not in the row or the card text ("the song their mix plays"). | §8.16 row 54 |
| B-15 | MINOR | `crates/cards/src/scripts/vainglorious/c029_serpent_mask.rs:122-126` | — | A leftover `eprintln!("DEBUG …")` in the test helper. | Code read |
| B-16 | MINOR | `crates/cards/src/scripts/vainglorious/c054_viola.rs:129` | R5865455 | The three-for-one tracking is fixed on the card's `radiant` flag rather than its live Echo count. A base Note under an Echo aura or Twinspell tracks 1; a Radiant Note whose Echo changed still tracks 3. | Code read; `play_steps.rs:2853` fires `cardResolved` once |
| B-17 | MINOR | `crates/cards/src/scripts/vainglorious/c003_3_mans_truther.rs:42-55, 79-91` | §8.16 #3 Radiant: Rush | The base "no Rush" check passes vacuously (no enemy Unit to attack). The Radiant test's name promises an attack on a Unit, but it checks only the keyword. | Test bodies |
| B-18 | MINOR | Clause-level test gaps (each a ruling's "Covers" item or a row detail; the behavior is in code) | B3.3 | The gaps are listed after this table. | The test bodies named in each item |

### B-8's thirteen failing cross tests (all name Vainglorious entries)

1. `aura_label::r5039000_every_face_whose_script_sets_a_standing_hook_prints_aura_and_every_aura_face_sets_one`: `vainglorious-054` sets `hero_guard` on both faces but prints no "Aura:".
2. `aura_label::r5039000_every_listed_face_still_needs_its_entry`: `vainglorious-092` is still in `PRINTED_UNSCRIPTED` ("a held stub until slice VG-E scripts it", `aura_label.rs:177`), but it is now scripted.
3. `aura_label::r5039000_every_static_flag_a_card_sets_is_sorted_once_with_its_reason`: the `mighty` flag (set by `vainglorious-038`) is in neither `AURA_FLAGS` nor `NOT_AURA_FLAGS`.
4. `card_text::…::r1445_a_label_may_open_a_double_quoted_granted_ability…`: `vainglorious-054`, `-069` and `-080-4` (both faces) are not in the expected list.
5. `card_text::…::r366_leads_with_the_face_s_printed_keywords…`: `vainglorious-072` (both faces) does not start "Activate:" on a line of its own ("Embiggened (+1): Durability 1. Activate: …").
6. `catalog::…::tags_classic_80_boom_big_max_classic_plus_37_wardrum_and_meditative_49…`: `vainglorious-036`, `-038`, `-069`, `-080`, `-080-1` and `-080-2` carry Catalyst, Prime or Acclaimed but are not in the expected list.
7. `chinese::…::r1302_every_chinese_face_meets_the_chinese_house_style`: `vainglorious-072` (both faces), "激活：" not on its own line.
8. `mark_names::r5519000_every_card_name_and_text_writes_a_mark_as_mk_n`: `vainglorious-038` "Mark 4"; `vainglorious-080`, `-080-1` and `-080-2` "v1 to", "v2 to" and "v3 to".
9. `mark_names::r5519000_every_chinese_name_and_text_writes_a_mark_as_mk_n`: `vainglorious-080` family, "v1置入你的" and the like.
10. `params::…::r1431_every_number_only_the_base_face_prints_is_tuned_there_alone…` (`params.rs:378`): a base-only param is not among `numbers_on` the base card. The only Vainglorious candidates are `vainglorious-054 notes` and `vainglorious-081-4 discount`; the assertion names neither.
11. `params::…::r824000_every_number_only_the_radiant_face_prints_is_tuned_there_alone…` (`params.rs:453`): the same for a Radiant-only param. The Vainglorious candidates are #2 `discount`, #28 `bonus`, #31 `refresh`, #32 `refresh` and #81.5 `buff`.
12. `radiant_standard::…::r275_is_recorded_card_by_card_docs_radiant_audit_md_has_one_row_for_every_catalog_entry`: 101 Vainglorious entries (`vainglorious-013` to `vainglorious-092`) have no row in `docs/radiant-audit.md`. Part C (VG5) was to write "every entry … with its … radiant-audit row".
13. `references::…::r279_has_every_token_named_by_at_least_one_card…`: `vainglorious-004-1` (Top Mobile Loser), whose maker #4 is held (A-1).

### B-18's clause-level test gaps (MINOR, each untested; the code reads right)

- #1: R5865650's opponent's hand untouched.
- #4.1: R5865207's forced attack bound, and a token attacker refused.
- #6: the controller's own damaging Spell leaves it set.
- #8: the Radiant counter re-arms each turn.
- #10: a damaged hero passed over.
- #11: the Radiant end of turn on this card.
- #12: freezing its controller's own Unit.
- #13: Blades follow after Ishtar dies in the combat (`after_attack_even_if_gone`, `c013_ishtar.rs:55`), and a Blade into the backrow.
- #16: R5865600's opponent's Cast and the Allure back.
- #18: a backrow Star's neighbours; an occupied zone.
- #19: the Crit 5 aura on a card being resolved.
- #20: forced and Windfury attacks (R5865601), and the header at `c020:4-5` says a hero heal is capped by max health, against §3.
- #21: the Radiant Windfury's expiry.
- #22: the host's Health and step-out, and the Radiant Equip.
- #25: First Strike's expiry, and the random target choice.
- #30: both neighbours occupied, and a Trap face-down.
- #31: R5865931's lane order and ward.
- #38: Unguarded as a single option, and a marked card that left the hand.
- #52: a stolen Crystal-Item.
- #54: the song durations, Dissonance on the hero, and the 50/50 Note split.
- #63: an enemy Unit in the lane's backrow on Kestrel's path (R5865210).
- #64: the zero-mana test passes on an empty pool.
- #67: a chain into the backrow.
- #72: the Burn amount 5/10 (only `> 0` is asserted, `c072:202`).
- #73 and #76: R5865701's "cannot aim: not cast, use spent".
- #74: a hero passes Freeze, Nerf and Allure; a destroyed Unit takes no rider; Spell Damage on the Lifesteal hit.
- #75: the pass-by test asserts only damage; the unstamped fallback; a destroyed Unit.
- #77: Rush kept after the return, and the give-back guards.
- #80.3: the Radiant Discover-from-exile mode.
- #80.5: the strongest-Units picks are the costliest five, distinct and non-token.
- #81.3: R5865961's "not its own play" assertion at `c081_3:174` holds trivially.
- #81.4: the immunity ending, and "cannot pay: not offered".
- #81.5: the base face's randomness and fill cap.
- #84: R5865606's Covers.
- #85: R5865604's Cast, cast on draw, and Field Spell or Trap cases.
- #86: no open zone.
- #87: R3563000's uniqueness.
- #90: a Trap face-down.
- #92: the "until end of turn" expiry.

## Coverage of checks

| Check | Result | Evidence |
| --- | --- | --- |
| A1.3 Cards (set only) | pass for cost, stats, rarity, type and tags; text MINORs A-7, A-8, A-10 | A throwaway parser read all 118 entries of the source (`**(Cost) Name … #Index**`, faces split at `~~~`) and diffed them against `catalog.json`'s 113 Vainglorious entries. 5 are missing, all held (#4, #4.2–#4.5). Every other difference is a VG1 or VG2 reading: #12/#19/#26 spellings; #14 "Jelly-Bean" is Jelly Bean; #13 Radiant 8/8 and #34 Radiant 6/4 (§5.2's double where the list prints none); #44 4/24, #46 2/8, #49 8/8; #54.2 a Spell, #81.2 a Unit; #72, #79.1, #82 embiggen prices; the #80 family's names with a comma. The clause-by-clause text check was split across five read-only passes covering all 113 entries; its unexplained differences are A-7, A-8 and A-10. #87.1 is the source's `#Token`; #92 is the second #12. |
| A1.4 Tokens (set only) | pass | §7's Vainglorious table has 22 rows: #4.1, #13.1, #18.1, #54.1, #54.2, #62.1, #78.1–#78.3, #79.1, #80.1–#80.6, #81.1–#81.5, #87.1. That equals the catalog's 22 Vainglorious tokens, with #4.2–#4.5 held per §7's sentence. Each "Generated by" matches a grep of §8.16's text for the token's name (#80.2 by #80.1, #80.4 by #80.1, #80.5 by #80.2, #80.6 by #80.5, #81.2 by #81.1, #87.1 by #87 and #89). |
| A2.1 Cross-references | pass | Every `R<n>` in §8.16, `spec/pending/5865.md` and `docs/vainglorious-set.md` resolves to a note in `spec/rulings/`. `spec check` reports "38970 links: ok". |
| A2.2 Counts | pass (A-9 MINOR) | `catalog check` prints Vainglorious 92 cards + 26 tokens, 26/31/21/9/5, outside the totals (R1420). §8.16 has 91 non-token rows (26/31/21/8/5) plus held #4, and 22 token rows. §1 and §8's totals exclude the held set, as R1420 says. |
| A2.3 Rulings | pass | All 131 notes R5865xxx are either named in `spec/pending/5865.md` (120, R5865701–R5865706 through its "R5865700 to R5865707" paragraph) or already folded into `spec/history/5865.md` and `spec/INDEX.md` (R5865000–R5865003, R5865010, R5865020). |
| A2.5 Pools | pass | The set has no KY card. The Transmogulate and Legendary pools are stated by rule (§8.4 #83), so the set's eight Legendary entries join them at release with no text change. The Item, Crystal-Item, Heroic, Tribute-card and shares-a-tag pools are stated in VG2 and R5865307/R5865704, and the code follows them (R5865307's tests read). |
| A2.6–A2.9 | not affected | The set changes no §2, §3 or §6 rule text that these checks read. Its engine rulings sit in their own notes. |
| B3.1 Build | pass | `cargo test -p jackioh-cards vainglorious` compiled `jackioh-cards` (`build.rs` checks the catalog against the scripts). |
| B3.2 Script count | pass | 113 files in `scripts/vainglorious/` = 113 catalog entries. `grep -L "mod tests"` lists none. |
| B3.3 Card conformance | **FAIL** | B-1 to B-6 (BLOCKER), B-11 to B-13 (MAJOR), B-15 to B-18 (MINOR). Every functional clause of every row was mapped to its tests in five read-only passes of the scripts and tests; the reviewer checked each BLOCKER and MAJOR against the code. |
| B3.3 Tests run | **FAIL** | `cargo test -p jackioh-cards vainglorious`: 410 passed, 1 failed (B-7). `cargo test -p jackioh-cards --test cards`: 1385 passed, 13 failed (B-8). |
| B3.4 Deep read | done | REVIEW's fixed set, read as Vainglorious numbers that exist (#3, #9, #12, #18, #22, #31, #41, #52, #60, #85, #92; #93, #95, #96 and #98 do not exist in this set), plus `seed % 100` = 80 from 153fccc6 (#80–#84). Hooks: #3 `cast_on_discard` flag only (catalog data); #9 `static_flags` (`hitCapPercent`); #12 an Armor `aura`, a once-a-turn Activate with a `target` prompt (`freeze`); #18 Activate with a `zone`/`target` prompt (`summon`, `sacrifice`, a damage at the Units beside it); #22 `cry` + `modes` (choose one) + `target` (`become_animated_field_spell`, `grant_keyword`); #31 `cry` (`destroy` face-down, `reveal_hand`, `draw`, `refresh_mana`); #41 Activate `cast_new` of #31; #52 `cry` `add_random_from_catalog` + conditional keyword `aura`; #60 Activate with a `target` prompt (`destroy`, `improved_by_spell_damage`); #85 `triggers` on an enemy Spell (`buff`); #92 `static_flags` (`healBonusPercent`) + a heal trigger; #80 `cry` `add_to_hand` (stamped) + `death` `shuffle_into`; #81 `cry` (random on base, `mode` prompt on Radiant) `add_to_hand`; #82 `cry` (`lucky_outcome`, `lose_game`, `make_hero_immune`, `end_turn`); #83 `start_of_turn` `add_to_hand` of `rank_perfect_hand`'s first; #84 Activate (`lose_keyword`, `grant_keyword`, `buff_this_turn`). Behavior not in the spec: none, beyond B-3 to B-6. |
| B4 Rulings | pass (spec check); proofs not run | `cargo jackioh spec check`: "3450 rulings, 7904 proofs, 92400 citations in 5869 files, 38970 links: ok", exit 0. The five notes chosen at random (seeded by 153fccc6) were read against their tests. R5865020 (`vg_heroic.rs`: options per price, one option, Mighty order, refusal), R5865303 (`vg_stamp.rs`: stamped numbers kept, copied, viewed, absent when unset) and R5865307 (`vg_pools.rs`: shared tag, tagless, given tag) assert what they say. R5865701 asserts its Decision; one Covers item is untested (B-18, #73). R5865900 asserts each Crystal's hit with its own and others' Spell Damage. No "decide" row is added by the set. |
| B8 Fuzz | **FAIL** (handicap) | `cargo jackioh fuzz --seeds 200`: exit 0 (with VG #80 and #81 forced into both decks of every seed, Radiant, and the Duos and fused-pair passes: "0 failed"). `cargo jackioh fuzz --seeds 200 --handicap`: exit 1, 1 of 200 seeds failed (B-9). The fuzz previews every set (R1420, `crates/tools/src/fuzz.rs:653`), so the held set's cards are dealt. |
| Other gates run | pass | `cargo jackioh catalog check`: "validate-catalog: OK", exit 0. `cargo jackioh patches check`: ok, exit 0. |

## Not verified

- **The full B0 gate.** The rules for this run (4 cores, 15 GB) forbid `cargo test --workspace`, so the workspace tests, clippy, fmt, the web, e2e, db and bot suites were not run. The engine's own ruling tests for this set (`crates/engine/tests/rules/vg_*.rs`) were read but not run. `spec check` confirms only that they exist and are named.
- **The fuzz scale.** 200 seeds were run instead of REVIEW's default 1,000, at the size this run allowed (CI's `rust (checks, fuzz 200)` size).
- **B1, B2, B5, B6, B7** are outside this set's scope and were not audited.
- **Spec and code agreement for B-6.** The code is right if R5865214's "after a strike" is meant to exclude the strike back. The row, VG2 and the script header say it includes it. Which reading binds is the designer's or the set's owner's call.
- **The failing tests' root causes (B-7, B-8)** were not traced beyond the assertion each prints. The reviewer fixes nothing.
- **CI.** No required check has completed on the head (B-14), so nothing here is cross-checked against CI.
