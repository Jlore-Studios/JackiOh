# Balancing the dungeon run: the playbook

How the dungeon run, and the Vainglorious Sovereigns' encounters above all (`docs/vainglorious-sovereigns-set.md`,
issue #6063), are balanced: what is measured, who plays, what the numbers should read, and which knob moves
which number. The brief's VS12 is the short form; this is the whole plan. Every target here is a strawman
for the designer to set.

## B1. What is measured

One row per **encounter at a tier and difficulty step** (VS8), from every fight played against it:

| Measure | Why |
| --- | --- |
| fights, wins, win % | the headline |
| HP lost when won, as a share of max HP | how much a win costs the rest of the run: an encounter that is always won but costs 60% is a run-killer |
| turns | pace: a fight past 15 turns is a slog whatever its win rate |
| the turn the enemy's aura first out-mana'd the player | whether the aura or the deck is doing the work |
| the cards the enemy played that dealt the most damage | which card or artifact to touch first |
| the player's deck size and Radiant count entering it | whether a loss is the encounter's fault or a thin deck's |

And per run: the rows reached, where runs end (the death histogram by row), the max HP entering each boss,
Coins and Tickets at each shop, which campfire choice was taken at each tier, and the whole-run win rate.

## B2. The targets (strawmen)

For a player of average skill on a level-1 starting deck, no curses:

| Where | Win % | HP lost when won |
| --- | --- | --- |
| Tier 1 (Big Happy Dino, A Giant Rat) | 90 or more | at most 20% |
| Tiers 2–4 | 80–90 | 20–35% |
| Mini-boss, tier 5 | about 70 | 30–50% |
| Tiers 6–9 | 75–85 | 25–40% |
| Mini-boss, tier 10 | about 55 | 35–60% |
| Tiers 11–14 | 70–80 | 30–45% |
| Final boss, tier 15 | about 40 | any |
| Elite at a tier | 10–20 points under that tier's normal encounters | more than that tier's normal |
| A whole run | 10–15 for a first run, about 35 for a practised player | |

Each difficulty step should cost about 10 points of win % against the step before it. A death histogram
should have a bump at each boss and no cliff anywhere else: a cliff names the encounter to look at.

## B3. Three sources, cheapest first

### B3.1 The AI

`cargo jackioh run-sim` plays whole runs with the AI in both seats (`crates/tools/README.md`). For the set it
gains (Part 7 of #6063):

- `--content sovereigns`, dealing the encounters of `crates/run/src/sovereigns.json`;
- a table by encounter, tier and step (B1's measures that a simulation can give);
- `--encounter <id> --tier <t> [--step <k>]`, which plays that one fight N times from a fixed starting deck at
  full HP, so one encounter can be tuned without playing whole runs.

The AI plays the player's seat better or worse than a person would, so its numbers are relative: an encounter
the AI wins 95% of the time and a person 60% is told apart by B3.2. A per-pull-request test holds wide bands
(a tier-1 encounter clearly winnable, the final boss clearly hard, step 3 harder than step 1) at the tiny
budget; the daily super run plays the full budget and keeps the table as an artifact, so a change that moves
an encounter shows the next morning.

### B3.2 Playtests

People playing is the real measure. A playtest round:

1. **Gather the group.** Five to ten players, a mix of new and practised. Each makes an account and friends the
   others: friends' runs (VS11) then show everyone's runs to everyone, which is the playtest's shared log, and
   the group can race one seed.
2. **Serve the set.** A playtest build serves the Sovereigns on the dungeon run until the set's release
   (`?sovereigns=1` on the Play menu's dungeon run, Part 6), on the staging site.
3. **Play a fixed slate.** Each player plays three runs over the round: one on the day's daily seed (so every
   run of that seed is comparable), one on a seed of their own, and one with one curse. A run takes about an
   hour.
4. **Report.** The run-over screen's "Copy run report" puts the run file and each fight's report on the
   clipboard as one block of text; the player pastes it into the round's playtest issue with one line on the
   fight they found unfair or dull. `cargo jackioh run-report <file>` folds every pasted report and prints B1's
   table, the same columns as run-sim's, so a person's numbers and the AI's read side by side.
5. **Decide.** The round's issue ends with a table: each encounter's measures beside its target, and the
   change proposed for each one off target (B4).

Rounds every one to two weeks while the set is held, then one after each balance patch.

### B3.3 Played runs

Once friends' runs keep run files on the server, the server could count fights and wins per encounter from
every shared run. That is new data about play, which issue #6027 asks an owner to decide for finished runs.
Until it is decided, the server counts nothing, and only B3.1 and B3.2 feed balance. If it is decided yes,
the count is a per-day row per encounter, tier and step (fights, wins, HP lost), no player id, read by the
admin dashboard's Statistics tab (#6026).

## B4. Which knob moves which number

From the smallest change to the largest. Prefer the smallest knob that reaches the target.

| Knob | Where | Moves | Ships as |
| --- | --- | --- | --- |
| An encounter's health at a tier | `sovereigns.json` | turns, HP lost | data, no card change |
| An encounter's difficulty step at a tier | `sovereigns.json` | win %, in steps of about 10 | data |
| Its aura (Weak to Absolute) | `sovereigns.json` | early pressure, win % | data |
| An artifact Radiant or not at a step | `sovereigns.json` | the encounter's engine | data |
| Its decklist (counts, a card swapped) | `sovereigns.json` | consistency, damage | data |
| Opening-hand rules | `sovereigns.json` | the first three turns | data |
| A set card's or artifact's numbers | the card's script and catalog entry | every encounter that plays it | a card change: a pending fragment (`docs/ADDING_CARDS.md` §3) |
| The run's economy and the campfire tiers | `crates/run/src/config.rs` | every run | a constant change, the run-sim bands moved in the same patch |
| The tiers' tables, `RUN_TIERS` | `crates/run/src/config.rs` | every fight | the same |

A balance patch quotes the table it moved (run-sim's or run-report's, before and after), as
`docs/issues-and-patches.md`, Win rates in a balance patch, asks of card win rates.

## B5. What is built and what is not

Built: `cargo jackioh run-sim` on the placeholder content, with per-kind, per-act and per-tier tables and the
wide bands test. Not yet: the Sovereigns content (Part 6), run-sim by encounter and `run-report` (Part 7),
"Copy run report" on the run-over screen (Part 7), the playtest flag (Part 6), and played-run counts (B3.3,
waiting on #6027's decision).
