# Screen record, #8631: does Hard misplay the cards it plays far less than Easy?

**Verdict: drop, no candidate.** The diagnosis found no defect to change, so no candidate was built and no
forced-card screen ran (`training/improve.md`, How much a result says). `crates/ai/src/` is unchanged by
it; the diagnosis scenes stay as tests in `crates/ai/tests/ai/competence_plays.rs`. The shadow ban is
untouched (R186).

- **Cards**: the ones #8631's plan names under "Hard plays a card far less than Easy" whose rows the
  2026-12-19 sweep of record holds: Stinkyscape+ #52 Airblast Drill, `stinkyscapeplus-052`, a (4) GIGA
  Field Spell, "Tribute 1, GIGA. End of turn: Fill your hand with random Minerals and Resources. The Minerals
  cost (0)."; Stinkyscape+ #53 Laser Drill, `stinkyscapeplus-053`, a (4) GIGA Field Spell, "Activate: Add
  three random Minerals or Resources to your hand. The Minerals cost (0)."; Stinkyscape+ #81 Doomsayer,
  `stinkyscapeplus-081`, a (2) 0/7, "Start of turn: Exile your entire board and add a random Terminus card
  to your hand."; Classic #37 Last Hurrah, `classic-037`, a (0) Tradable Spell, "Draw your deck. Give 4 random
  cards in your hand Flashback."
- **Tree**: this branch, `bot/issue-8631` on `main` at `2384745` (the sweep of record ran at `a6bbce0`).

## What the sweep of record measured

`training/history/sweep-2026-12-19.md`, pass 2 (24 games per face, the card forced), base faces:

| id | name | Easy plays / playable turns | Hard plays / playable turns | report lines |
|---|---|---:|---:|---|
| stinkyscapeplus-052 | Airblast Drill | 15 / 225 | 2 / 389 | 860, 862 |
| stinkyscapeplus-053 | Laser Drill | 41 / 141 | 18 / 235 | 864, 865 |
| stinkyscapeplus-081 | Doomsayer | 37 / 1113 | 9 / 1006 | 894, 896 |
| classic-037 | Last Hurrah | 21 / 186 | 1 / 156 | 178, 179 |

Plays per playable turn is not a misplay rate. A card counts a playable turn for every turn it waits in a
hand that could cast it, so a card held behind better plays piles up turns that one held by a weaker hand
never reaches. "Hard" and "Easy" are the sweep's handicap tiers on the same AI at `AI_GATE_BUDGET`, not two
search depths (`screen-6956-miners.md`, What "Hard" and "Easy" mean here). A Hard seat has up to 7 crystals,
one more opening card and one more draw each turn (`AI_DIFFICULTY.hard`), so its hand runs fuller and it has
more to cast. The #6956 record measured that hand at a median 9 cards where Hard declined a miner.

## The scenes

Each scene puts the card in the AI seat's hand on turn crystals of 4 (Easy) or 5 and 7 (a Hard seat's
handicap, R181), with priced-out Mr. Smalls (FvH #13 at (9)) to set the hand's size, against Mr. Vanilla on
the field and Tempo Timmy in hand. Each is played out by `play_ai_turn` at `AI_GATE_BUDGET` on 4 rng cursors;
every cursor agreed in every scene.

**Airblast Drill**, Mr. Vanilla on the seat's field as its Tribute, hand sizes counting the Drill:

| tier, crystals | hand 1–5 | hand 6 | hand 7–8 |
|---|---|---|---|
| Easy, 4 | played | played | held |
| Hard, 5 | played | held | held |
| Hard, 7 | played | held | held |

The Drill trades a Unit and 4 crystals for a fill of the hand, so what it gives falls with the hand's size.
Both tiers play it while the fill is large and hold it once the hand is near full. Hard holds one card
sooner because of its extra draw: a hand the Drill fills to `HAND_CAP` burns both of a Hard seat's draws at
its next turn's start, where Easy loses one. With `extra_draws_per_turn` set to 0, the Hard seat plays the
hand of 6 too. A 15-card library in place of the 3-card one leaves every threshold where it was. Where it
plays, a Hard seat first attacks with the Vanilla, then tributes it. At the #6956 record's median Hard hand
of 9, the Drill would fill one card for a Unit and 4 crystals, so holding it is the play.

**Laser Drill**, an open backrow, beside 2 or 5 Mr. Smalls or beside Timmy: played on every tier and
cursor. Hard's lower rate in the sweep is the fuller hand and the larger crystal count holding better plays
ahead of it. The scenes found no board where the Drill is the better play and goes unplayed.

**Doomsayer**: played on an empty board, with or without Timmy beside it, and held with a Mr. Vanilla of the
seat's on the field, alike on every tier. The one-step evaluation scores the play over the Vanilla 5.4
above holding. The search sees the exile at the seat's next turn start and holds it anyway, which is the
point of the card's text. A Hard seat has more crystals and so more Units standing, so it has fewer turns
with nothing for Doomsayer to exile.

**Last Hurrah**, over a library of 2 and one of 12, past the hand cap: played on every tier and cursor.

## Verdict

None of the four is held where its play is the better one, on either tier. Each scene where Hard holds the
card has a cost the card's own text names: the burned draws on a hand Airblast Drill fills, or the board
Doomsayer exiles. Easy holds in those scenes too, at the same hand size or one card later. The gap in the
sweep's rates comes from a Hard seat's position, as #6956 found for the miners, and not from a decision
the AI gets wrong.

The tests (`cargo test -p jackioh-ai --test ai competence_plays`):
`airblast_drill_is_played_on_a_thin_hand_and_held_on_a_full_one_on_either_tier`,
`airblast_drill_is_held_one_card_sooner_on_hard_for_the_extra_draw_a_full_hand_burns`,
`a_hard_seat_attacks_with_airblast_drills_tribute_before_it_plays_the_drill`,
`laser_drill_is_played_on_an_open_backrow_on_either_tier`,
`doomsayer_is_played_on_an_empty_board_and_held_over_a_unit_it_would_exile` and
`last_hurrah_is_played_on_either_tier`.

Issue #9280 took Airblast Drill's Tribute and made it cost (5), so nothing is left to hold it for: the first
three are now `airblast_drill_is_played_on_a_thin_hand_and_on_a_full_one_on_either_tier`,
`airblast_drill_is_played_on_hard_with_or_without_the_extra_draw_a_full_hand_burns` and
`a_hard_seat_attacks_with_the_rocks_tribute_before_it_plays_the_rock`.

Issue #9981 made Doomsayer's Terminus card cost (0), so either tier now exiles a 4/4 of its own for it and
holds it over a 10/10: its test is now
`doomsayer_is_played_on_a_poor_board_and_held_over_a_unit_worth_more`.

## What was not looked at

The plan's other names in that list (Strip Miner mk5, Miner mk5, Thieves Gloves, Comet Crash, Pocket Chaos,
Plague Nuke) were not given scenes. #6956 already screened Strip Miner mk5 with the same result. No
real-position analysis ran: that needs a release build and the sweep's own games, and these scenes left
nothing to explain that a real position would decide.

If a later sweep shows Hard holding Airblast Drill on a hand of 5 or fewer, or Laser Drill or Last Hurrah
on an open board with nothing better to cast, start from these scenes. They pin where the line between
playing and holding falls today.
