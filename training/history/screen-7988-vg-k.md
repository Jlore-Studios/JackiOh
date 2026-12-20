# Screen record, #7988: the AI on Vainglorious group VG-K

**Verdict: 0 of 16 banned, 1 watched.** One AI change: VG #128 Ultimate Bravery joins
`AI_SEARCH.discount_def_ids` (R7988000). The scenes in `crates/ai/tests/ai/vg_k.rs` (R7988000, R7988001) show
the AI playing by its text every other card of the group the sweep of record of 2026-12-19 banned or watched.
This branch's sweep over the nine cards that record banned, watched or cut short bans none of them, finds no
error and no timeout once retimed, clears 093, 102, 103, 110, 128, 131, 139 and 203, and leaves 138 watched
for its pass-1 sample alone. `shadow_ban.rs` and `generation.json` are untouched. This is a screen, not a
report of record: it writes no ban.

- **Tree**: `main` at `362a6809d`, AI generation 14, with this branch's `crates/ai/src/config.rs` (the #128
  listing) built into the `jackioh` that played every game. The `ai:hidden` panic behind the record's
  `error` bans of 102 and 103 was fixed on `main` by R7985001 before this branch began.
- **Machine**: a 4-core GitHub runner, three or four sweep processes at a time and a build or test run beside
  them for part of it, so the raw timeouts are high; every one was retimed under the margin (R977000), and no
  timeout stands.
- **Runs**, one card per process as `.github/workflows/sweep.yml` runs them: `jackioh sweep --json <id>`
  (pass 1, 8 seeds a tier and face) for 131, 138 and 203, then `jackioh sweep --pass2 <file> <id>` (24 seeds a
  tier and face) for 093, 102, 103, 110, 128, 138 and 139 (on `SHADOW_BAN` or `SHADOW_WATCH`, so at risk with
  no pass 1 of their own; 138's pass 2 read its pass-1 file). Pass 2's at-risk filler was therefore every
  `SHADOW_BAN` and `SHADOW_WATCH` card, plus 138 in 138's own run. Then `jackioh sweep --report <p1> <p2>`
  per card, each printing "0 banned, 0 watched, 0 unswept, 0 suspect line(s)" but 138's "0 banned, 1 watched".
  A single `--report` over every file printed "0 banned, 1 watched, 0 unswept, 0 suspect line(s)" too, but its
  cleared ids repeat `vainglorious-093` in place of the other pass-2-only cards: `sweep_verdict` names a card
  with no pass-1 line by the first pass-2 line's `forced` id, so the per-card reports are the ones read here.
- **Not swept**: 092, 094, 100, 204, 205, 206 and 207, which the record cleared; the listing changes only a
  line that casts #128, so their games play as they did unless #128 is dealt beside them.

## The cards

| Card | Sweep of record (2026-12-19) | This branch | What changed | Ruling and test |
| --- | --- | --- | --- | --- |
| VG #92 Weapon Infusion | cleared | not swept | nothing | nothing: cleared |
| VG #93 Crystal Infusion | watched (hard Radiant on pass 1; pass 2 cleared) | cleared (pass 2: 3 to 11 plays a tier and face) | nothing; keeps `DISCOUNT_OFF_PLAY` | R7988001, `r7988001_hard_lays_crystal_infusion_before_its_damaging_spell` |
| VG #94 Phinn | cleared | not swept | nothing | nothing: cleared |
| VG #100 Street Magician | cleared | not swept | `DISCOUNT_WAIVED` reason: its (0) Item lands on the play | R7988001, `r7988001_hard_plays_street_magician_after_a_card_for_its_combo` |
| VG #102 Jamazon Jrime | banned (`error`: the shared `ai:hidden` panic) | cleared: 0 errors in 96 pass-2 games | `DISCOUNT_WAIVED` reason: its Items land at turns' starts | R7988001, `r7988001_hard_casts_jamazon_jrime_on_an_open_turn` |
| VG #103 Crystal Hoarder | banned (`error`: the same panic) | cleared: 0 errors in 96 pass-2 games | nothing (R7985001's engine fix, on `main`) | nothing of this branch's: R7985001's tests |
| VG #110 Baron's Power Play | watched (hard, both faces, on pass 1; pass 2 cleared) | cleared (pass 2: 4 to 10 plays a tier and face) | `CLEAR_WAIVED` reason: a sure clear (`VG_K_CLEAR`) | R7988001, `r7988001_hard_casts_barons_power_play_against_a_board_that_would_kill_it`, `r7988001_hard_holds_barons_power_play_when_the_board_is_its_own` |
| VG #128 Ultimate Bravery | banned (`neverPlayed`: hard base, 0 plays on 23 turns) | cleared: hard base 6 plays on 26 turns | listed in `discount_def_ids` | R7988000, `r7988000_a_beam_one_line_wide_plays_a_free_item_after_ultimate_bravery`, `r7988000_hard_casts_ultimate_bravery_with_the_mana_for_it` |
| VG #131 Brazen Billy | cut short, no row | cleared (pass 1 clean) | nothing | nothing: cleared |
| VG #138 Big Haul | banned (`timeout`: hard Radiant, 1 decision re-timed over the margin) | watched: hard base never cast on pass 1 (5 turns over 8 games), pass 2 cleared it (8 plays on 15); no timeout | nothing | R7988001, `r7988001_hard_casts_big_haul_with_mana_to_spend_on_what_it_adds`, `r7988001_hard_holds_a_base_big_haul_with_no_mana_for_its_temporary_items` |
| VG #139 Consumable Subscription | watched (easy both faces and hard base on pass 1; pass 2 cleared) | cleared (pass 2: 3 to 10 plays a tier and face) | `DISCOUNT_WAIVED` reason: one Item on the play, the rest at turns' starts | R7988001, `r7988001_hard_casts_consumable_subscription_on_an_open_turn` |
| VG #203 Snom Bunny Water | cut short, no row | cleared (pass 1 clean) | nothing | nothing: cleared |
| VG #204 Fireball | cleared | not swept | nothing | nothing: cleared |
| VG #205 Pyro Blast | cleared | not swept | nothing | nothing: cleared |
| VG #206 Crackle | cleared | not swept | nothing | nothing: cleared |
| VG #207 Lightning Bolt | cleared | not swept | nothing | nothing: cleared |

## The report's entries

`SHADOW_BAN` entries: none. Cleared ids: `vainglorious-093`, `vainglorious-102`, `vainglorious-103`,
`vainglorious-110`, `vainglorious-128`, `vainglorious-131`, `vainglorious-139`, `vainglorious-203`.
`SHADOW_WATCH` entries:

```rust
    ("vainglorious-138", "at risk: hard: pass 1 affordable on 5 turns and playable on 5 over 8 games, never played; pass 2 cleared: 8 plays over 24 games"),
```

## Every line

Errors and timeouts are 0 on every line; raw timeouts are the slow decisions before the retime.

| Card | Pass | Tier | Face | Games | Playable turns | Plays | Errors | Timeouts | Raw timeouts | Mean evaluate change |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| vainglorious-093 | 2 | easy | base | 24 | 40 | 11 | 0 | 0 | 24 | -0.1 |
| vainglorious-093 | 2 | easy | radiant | 24 | 33 | 7 | 0 | 0 | 2 | 0.1 |
| vainglorious-093 | 2 | hard | base | 24 | 26 | 5 | 0 | 0 | 2 | 0.4 |
| vainglorious-093 | 2 | hard | radiant | 24 | 23 | 3 | 0 | 0 | 0 | -0.1 |
| vainglorious-102 | 2 | easy | base | 24 | 38 | 7 | 0 | 0 | 86 | 1.0 |
| vainglorious-102 | 2 | easy | radiant | 24 | 18 | 7 | 0 | 0 | 65 | 3.9 |
| vainglorious-102 | 2 | hard | base | 24 | 30 | 3 | 0 | 0 | 6 | 2.3 |
| vainglorious-102 | 2 | hard | radiant | 24 | 20 | 4 | 0 | 0 | 15 | 3.3 |
| vainglorious-103 | 2 | easy | base | 24 | 15 | 11 | 0 | 0 | 90 | 6.1 |
| vainglorious-103 | 2 | easy | radiant | 24 | 17 | 10 | 0 | 0 | 46 | 9.8 |
| vainglorious-103 | 2 | hard | base | 24 | 20 | 11 | 0 | 0 | 80 | 6.8 |
| vainglorious-103 | 2 | hard | radiant | 24 | 9 | 4 | 0 | 0 | 5 | 9.0 |
| vainglorious-110 | 2 | easy | base | 24 | 28 | 6 | 0 | 0 | 13 | 57.4 |
| vainglorious-110 | 2 | easy | radiant | 24 | 16 | 10 | 0 | 0 | 16 | 17.8 |
| vainglorious-110 | 2 | hard | base | 24 | 28 | 4 | 0 | 0 | 3 | 12.8 |
| vainglorious-110 | 2 | hard | radiant | 24 | 18 | 7 | 0 | 0 | 2 | 50.6 |
| vainglorious-128 | 2 | easy | base | 24 | 17 | 7 | 0 | 0 | 36 | 6.0 |
| vainglorious-128 | 2 | easy | radiant | 24 | 12 | 7 | 0 | 0 | 70 | 6.3 |
| vainglorious-128 | 2 | hard | base | 24 | 26 | 6 | 0 | 0 | 44 | 1.8 |
| vainglorious-128 | 2 | hard | radiant | 24 | 15 | 6 | 0 | 0 | 72 | 3.8 |
| vainglorious-131 | 1 | easy | base | 8 | 4 | 3 | 0 | 0 | 47 | 15.2 |
| vainglorious-131 | 1 | easy | radiant | 8 | 3 | 3 | 0 | 0 | 8 | 30.9 |
| vainglorious-131 | 1 | hard | base | 8 | 5 | 3 | 0 | 0 | 0 | 19.9 |
| vainglorious-131 | 1 | hard | radiant | 8 | 2 | 2 | 0 | 0 | 11 | 23.6 |
| vainglorious-138 | 1 | easy | base | 8 | 6 | 4 | 0 | 0 | 24 | 1.0 |
| vainglorious-138 | 1 | easy | radiant | 8 | 5 | 5 | 0 | 0 | 24 | 3.1 |
| vainglorious-138 | 1 | hard | base | 8 | 5 | 0 | 0 | 0 | 0 | n/a |
| vainglorious-138 | 1 | hard | radiant | 8 | 3 | 3 | 0 | 0 | 0 | 2.5 |
| vainglorious-138 | 2 | easy | base | 24 | 17 | 12 | 0 | 0 | 137 | 1.0 |
| vainglorious-138 | 2 | easy | radiant | 24 | 13 | 11 | 0 | 0 | 30 | 2.5 |
| vainglorious-138 | 2 | hard | base | 24 | 15 | 8 | 0 | 0 | 9 | 1.4 |
| vainglorious-138 | 2 | hard | radiant | 24 | 6 | 2 | 0 | 0 | 5 | 2.6 |
| vainglorious-139 | 2 | easy | base | 24 | 31 | 4 | 0 | 0 | 17 | 3.1 |
| vainglorious-139 | 2 | easy | radiant | 24 | 39 | 10 | 0 | 0 | 11 | -0.8 |
| vainglorious-139 | 2 | hard | base | 24 | 30 | 5 | 0 | 0 | 1 | 3.1 |
| vainglorious-139 | 2 | hard | radiant | 24 | 19 | 3 | 0 | 0 | 0 | 3.5 |
| vainglorious-203 | 1 | easy | base | 8 | 10 | 4 | 0 | 0 | 5 | 10.7 |
| vainglorious-203 | 1 | easy | radiant | 8 | 6 | 4 | 0 | 0 | 2 | 20.6 |
| vainglorious-203 | 1 | hard | base | 8 | 5 | 3 | 0 | 0 | 37 | 7.6 |
| vainglorious-203 | 1 | hard | radiant | 8 | 5 | 2 | 0 | 0 | 10 | 19.5 |
