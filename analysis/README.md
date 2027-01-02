# analysis

Python over JackiOh's game records (SPEC §9.11, R376–R378): a loader that turns record files into pandas
tables, R377's card win rates computed over them, and the project the notebooks run in. Nothing in `crates/`,
`apps/`, `e2e/` or `spec/` reads this directory, and nothing here changes a rule, the wire, the database or
what a player sees: it reads records and prints figures.

```
uv sync --frozen --project analysis                    # Python 3.13 and the pinned dependencies, into analysis/.venv
uv run --project analysis pytest analysis/tests        # the loader's tests (the card figures equal the Rust report's) and every notebook, run
uv run --project analysis jupyter lab                  # the notebooks' server, from the repository root
```

`uv` is `pip install uv` away (`python3 -m pip install --user uv`). Every dependency is pinned to one version
in `pyproject.toml`, and `uv.lock` pins the rest; `--frozen` installs exactly the lock and never edits it. To
move a pin, edit `pyproject.toml`, run `uv lock --project analysis` and commit both files.

## Where the records come from

A record file is one `GameRecord` (R376) per line, `source` `live` or `dev`, whoever wrote it:

| Records | Written by |
|---|---|
| Live games, off `public.game_records` | `jackioh-server stats-export --out=analysis/data/live.jsonl` (`DATABASE_URL` set; `--source`, `--mode` and `--patch` narrow it, `crates/server/README.md`). The database keeps each game's detail a week (`GAME_RECORD_RAW_RETENTION_DAYS`, R1044001), so export what a notebook will want before then |
| An AI development run on this checkout | `cargo jackioh stats --games 200 --out analysis/data/dev.jsonl` (R378) |
| The gather lane's games | a `gather.yml` run's artifacts, `gather-<run>-<part>` (`gh run download <run> --pattern 'gather-*'`; `training/README.md`, The gather lane) |

`analysis/data/` is git-ignored: records are data, and a live game's id is a match id. Only the fixture below is
committed.

## The loader

```python
from jackioh_records import card_stats, load, load_catalog

records = load(["analysis/data/live.jsonl", "analysis/data/dev.jsonl"])  # a `Records` of the three tables below
records.games  # one row per record: id, source, mode, patch, first, winner, reason, turns, commit, ai_generation
records.seats  # game × seat: pilot, went_first, result (win, draw or loss) and R1256000's six counts (below)
records.seat_cards  # game × seat × distinct card in the deck: in_opening, drawn, played, first_played_turn
stats = card_stats(records, source="all", mode="random", patch="v0.3.1", pilot="ai")
catalog = load_catalog()  # id → name, set, rarity, cost, type, tags, off `CATALOG_PATH` (crates/cards/catalog.json)
```

R1256000's counts on `records.seats` are `fatigue_draws`, `fatigue_damage`, `traps_set`, `traps_fired`,
`position_switches` and `radiant_upgrades`, NA on a record written before them.

`card_stats` is R377 and takes `stats-cards`' flags with its defaults: live games unless `source` is `dev` or
`all` (R378), every mode and patch unless named, and unless `pilot` names `human`, `ai` or `unified`, every
seat of every source (R807000, which amends R1451; a ladder bot's side of a live game counts, as on the statistics
page and in `stats report`). The loser of a game that ended by a reason in `LOSER_DRAWS_REASONS` (R1843004) reads
`draw`, as the engine scores it; the loader reads the list off `apps/web/src/wire/engineConfig.ts`. Each
deck counts once per game, a draw is a game not won, and the played delta is the played win rate minus the
drawn-but-not-played win rate in percentage points. The drawn delta is the drawn win rate (played and
drawn but not played together) minus the never-drawn win rate in percentage points (R2427000). A card an effect
cast or summoned from the deck or the hand (a record's `castOrSummoned`) counts as played, on the turn it went
in (R4279000). It returns
one row per card with `<breakdown>_games`, `_wins`, `_draws` and `_rate` for `in_deck`, `opening_hand`,
`going_first`, `going_second`, `played`, `drawn_not_played` and `not_drawn` (`BREAKDOWNS`, in that column
order), and `played_delta` and `drawn_delta`; the frame's `attrs` hold `games` and `decks`.

`load` reads the fields it names and ignores the rest, names a bad line by file and line, and refuses a record id
it has already read (`stats report` would count the game twice), so files that overlap are trimmed first.

More loaders read what is not a record file:

```python
from jackioh_records import load_duos_gate, load_generations, load_jlards, load_sweep
from jackioh_records import load_sweep_pass2, load_sweep_suspects

sweep = load_sweep(["sweep-1.jsonl", "sweep-2.jsonl"])  # cargo jackioh sweep --json's lines
verdicts = load_sweep_pass2(["sweep-1.jsonl", "sweep-2.jsonl", "pass2.jsonl"])  # cargo jackioh sweep --pass2's
generations = load_generations(".")  # a repository root
duos = load_duos_gate("duos-gate.jsonl")  # cargo jackioh gate --duos's output
jlards = load_jlards("jlards.json")  # cargo jackioh jlards-sim --json's report
```

`load_sweep` is one row per card, tier and face (`card`, `tier`, `face` (`base` or `radiant`; `base` when a line
has none), `games`, `drawn_games`, `affordable_turns`, `draw_cast_games` (the games the card drew and cast
as a cast-on-draw card, R6622000; 0 for a line that predates it), `playable_turns` (the turns the card could be
played, R2425000; 0 for a line that predates it), `plays`, `uses` (the AI's `Activate` actions on the card,
R6496000), `landed_uses` (the plays it then Activated that turn; both 0 for a line that predates them, and read
by no flag), `errors`, `timeouts` (what flags a card, after the
sweep re-timed each slow decision, R977000), `raw_timeouts` (the slow decisions before the re-timer, shown beside
`timeouts` and read by no flag; 0 for a line that predates it), `capped_games` (the games still running at the move
cap, R5248000, counted inside both timeouts), `eval_delta_sum`, `eval_delta_count`, `eval_delta_mean` (NaN with no
plays), `losing_plays` (the plays on which the AI lost the game, `selfKill`'s count) and `winning_plays` (the plays
on which it won; these three read 0 for a line that predates them, and no flag reads `capped_games` or
`winning_plays`), `flags` (a list of `error`, `timeout`, `neverPlayed`, `selfHarm` and `selfKill`) and `unswept`,
and `first_failure_seed`, `first_failure_seat` and `first_failure_message` (the line's first game that erred, else
its first that timed out, and its first error's seat and message, as in `load_sweep_pass2` below; "" where it has
none, and in an older slice; display only, read by no flag).
It skips a pass-2 line, so the files of a whole sweep may be named together, and refuses a card, tier
and face it has already read.

`load_sweep_pass2` reads the pass-2 lines `load_sweep` skips, the pass that bans (SPEC §9.9, R390), and skips
pass 1's in turn, so the same files may be named to both. A pass-2 line forces one at-risk card and lists that
card and every other at-risk card the AI was dealt as filler; a row is one card, tier and face (`card`, `tier`,
`face`) summed over every pass-2 game it was dealt in, forced or filler, as the verdict sums it, with `forced`
(some line forced it; a filler-only row is false), `games`, `drawn_games`, `affordable_turns`, `draw_cast_games`
(the games in which the AI drew the card as a cast-on-draw card and its cast resolved, once per game, R6622000;
a line without it reads 0), `playable_turns`,
`plays`, `uses`, `landed_uses` (the AI's `Activate` actions on the card and the plays it then Activated that
turn, R6496000, over every game the card was dealt in; read by no flag or status; a line without them reads 0),
`errors`, `timeouts`, `raw_timeouts` (as in pass 1: only `timeouts` raises the `timeout` flag),
`capped_games` (the games still running at the move cap, R5248000, counted inside `timeouts` and `raw_timeouts`, so
`timeouts - capped_games` is the verdict's slow decisions; forced games only, like `timeouts`; read by no flag),
`eval_delta_sum`, `eval_delta_count`, `eval_delta_mean` (NaN with no plays), `losing_plays` and `winning_plays` (the
plays on which the AI went on to win, over every game the card was dealt in; read by no flag; a slice that predates
`capped_games` or `winning_plays` reads 0). `flags` are what
pass 2's own numbers raise at ban strength (`error`, `timeout`, `neverPlayed`, `selfHarm`, `selfKill`),
`half_flags` the same at half strength (neither ever `neverPlayed` for a card on the AI's hold lists, which `ai_held_cards()` reads off `config.rs`, R10405000), and `status` reads them: `banned` (a flag), `watched` (cleared of a ban,
but a half flag keeps it on `SHADOW_WATCH`), `unswept` (never affordable, never draw-cast and never played in these games, R186, R6622000 and R8153000) or `cleared`. The status
reads pass 2 alone: `cargo jackioh sweep --report` over the pass-1 files too is the verdict of record (a pass-1
error or timeout also bans, pass-1 half flags also watch). It refuses a line that is not a pass-1 or pass-2
result, and a second line forcing a card, tier and face, naming file and line. The columns `first_failure_seed`, `first_failure_seat` and `first_failure_message` hold, on the row of
the card a line forced, that line's first game that erred (else timed out) and its first error, "" where it has
none; display only, read by no flag or status.

`load_sweep_suspects` reads the pass-2 lines' `suspects`, the filler cards blamed for another card's
erroring game: an error or timeout bans only its game's forced card and lists every other at-risk card dealt
in that game as a suspect (SPEC §9.9, R390), so suspects are triage only and ban nothing by themselves. One
row is one suspect (`forced` (the card whose line names the suspect), `tier`, `face` (the forced card's face
in that line, `base` or `radiant`, `base` for a line with none, as in `load_sweep_pass2`; the filler counts
as its ordinary face since only the forced card is ever dealt Radiant), `suspect` (the at-risk filler card),
`seed` (the game it was dealt in), `errors` and `timeouts` (that game's counts), and `first_error_seat` and
`first_error_message` (that game's first error, "" for an older slice or a game that only timed out; to tell
whether suspects share one failure, and display only, read by no flag or status, as error text may vary,
R5679005). It skips pass-1 lines, so the files of a whole sweep may be named together; a line with no
`suspects` key reads as no suspects, as an older slice. A blank line is skipped, a bad line raises
`ValueError` naming file and line, and no input line at all is the empty table with its columns.

`load_generations` is one row per
generation (`generation`, `lane`, `date`, `parent` (the commit it was built from, missing on the first),
`tree`, `vs_random_wins`, `vs_random_games`, `vs_parent_wins`, `vs_parent_games`, `shadow_ban` and
`parent_shadow_ban` (the cards kept out of the AI's decks at promotion, R186; NA where the line does not say)),
oldest first, from `training/history/*.jsonl` and `crates/ai/generation.json` under the root (the
history's line for a generation wins over `generation.json`'s, which holds the newest again and generation 0);
`vs_random_wins` and `vs_random_games`, `vs_parent_wins` and `vs_parent_games` are the gate's `"93/100"` split in two;
`tree` is the line's source tree hash as stored, missing on a line without one.

`load_duos_gate` reads the Duos gate's output (`cargo jackioh gate --duos`, SPEC §13.7, R6382000), each line with
its `[gate duos] ` prefix or without, into two tables (a `DuosGate`). `duos.games` is one row per game
(`seed`, `opponent`,
`subject` (the AI team), `won`, `drawn`, `reason` ("" unfinished), `actions`, `rejected`, `ai_rejected`, `fallbacks`,
`sim_panics`, `decisions_cut`, the AI team's decisions past the cap the line leaves out, and `first_panic_seat` and
`first_panic_message`, the game's first caught search panic as the line writes it, "" for both when there is none,
and likewise `first_pool_panic_seat` and `first_pool_panic_message` for its pool-loss count and
`first_pass_panic_seat` and `first_pass_panic_message` for its pass computation (`duos_passes`, §13.5);
`pool_panics`, `pass_panics` and `replay_errors`, the other counts the gate's verdict fails on, 0 on a line that
predates them; `thrown`, 1 for a game a thrown error stopped (a seat's choice or `duos_reduce` panicking, no seat
sending anything while the game is live, or a refused action no replacement survives, #7853), which the verdict
fails on too, with `first_thrown_seat` and `first_thrown_message` as its `firstThrown` writes them (0, "" and "" for
a game with none and on a line that predates it);
and `slowest_decision_ms`, `slowest_decision_at` and `slowest_decision_ordinal`, the game's slowest AI-team decision
as R6654000's timing writes it, NaN and NA on a game with no timed decision and on a line that predates it; the
panic and timing columns are display only, no gate verdict reads them). `duos.decisions` is one
row per AI-team decision the line keeps, joined to the game by `seed`: `at` (the game's action number), `seat`,
`sent` (the duel action's `type`, else `pass` or `concede`), `pass_card` (the passed card, else ""), `decided` and
`reason` (the 1v1 decision's action `type` and reason, "" when it answered nothing), `fallback`, `sim_panics`,
`pool_panic` and `pass_panic` (false on a line that predates them), the search's `nodes`, `determinizations`,
`lines`, `sim_errors`, `replied`, `worlds_scored` and `replays_cut` (NA likewise), `stopped_by` ("" likewise),
`score` (NaN likewise), and `body` and `action` as written. Its fallback rows, `sim_panics`, `pool_panic` and
`pass_panic` sum to the game's counts. It skips report lines and refuses a seed it has already read.
`duos_win_floors()` returns the gate's two win floors by opponent (`random`, `greedy`), read off
`crates/ai/src/config.rs`; a matchup passes when its wins (a draw counts for nothing) reach the floor's share of the
games in the file.

`load_1v1_gate` reads the 1v1 gate's output (`cargo jackioh gate`, SPEC §9.9, R7024000), each game line with
its `[gate <matchup> game] ` prefix or without, into two tables (a `OneVOneGate`). `games` is one row per
game (`seed`,
`matchup` (`ai-vs-random`, `ai-vs-greedy`, `hard-vs-easy`), `subject_seat` (`p1` or `p2`), `won`,
`decisions`, `fallbacks`, `sim_panics`, `decision_rows_cut` (the subject's decisions past the cap its line
leaves out, 0 for a line that predates it), `replay_hash` and `replay_errors` (two of the counts the
gate's verdict fails on, "" and 0 on a line that predates them), `rejected` (the refused actions the gate's
verdict fails on, 0 on a line that predates it), `first_rejected_seat`, `first_rejected_action` and
`first_rejected_error` (the first refused action, "" on a game with none and on a line that predates it),
`first_panic_seat` and `first_panic_message` (the first caught search panic, likewise),
`thrown` (1 for a game a thrown error stopped, which the verdict fails on; 0 on a line that predates it),
`first_thrown_seat` and `first_thrown_message` (the first thrown error, likewise), `drawn`, `reason` ("" on
a game that never ended) and `actions` (False, "" and 0 on a line that predates them), and
`slowest_decision_ms`, `slowest_decision_at` and `slowest_decision_ordinal`, the game's slowest subject
decision as R6654000's timing writes it, NaN and NA on a game with no timed decision and on a line that
predates it; the triage columns (refusal, panic, thrown, drawn, reason, actions and timing) are display
only, no gate verdict reads them). `decisions` is one row per kept decision, joined to the game by `seed`: `at` (the
game's action number), `seat`, `decided` (the action's `type`, "" when it answered nothing), `reason` (""
likewise), `fallback`, `sim_panics`, the search's `nodes`, `determinizations`, `lines`, `sim_errors`,
`replied`, `worlds_scored` and `replays_cut` (NA likewise), `stopped_by` ("" likewise), `score` (NaN likewise),
and `action` as written. Each line keeps its `flagged` rows and its `slowestDecision` row unless its action
number is already kept, so its fallback rows and `sim_panics` sum to the game's counts. It skips report lines
and slowest lines and refuses a seed it has already read.
`gate_needed(matchup, games)` returns the wins a matchup needs of that many games, read off
`crates/ai/src/gate.rs` (`measured` and `false_alarm`): the most wins an AI at the low end of its measurement's
95% Wilson interval reaches in 1 - `false_alarm` of runs of that size (R8719000); `ai-vs-greedy` passes when its
wins (a draw counts for nothing) reach it. It is `None` for `hard-vs-easy`, and for the `ai-vs-random` of an
older file: neither counts wins (R10153000).

`load_jlards` reads one side of a Jlards screen (`cargo jackioh jlards-sim --json`'s report,
training/improve.md's Jlards screen, R4319000), one path or several, into the three tables of a `JlardsScreen`:
`games`, `cards` and `decisions`, each starting with `file`, the path as named. It decides nothing:
`jlards-compare` stays the verdict of record, and no verdict reads the decision rows (R10634000).

- `games` is one row per game of the report's `gameRows`: `file`, `game`, `seed`, `a_seat` (policy `a`'s
  seat), `winner`, `reason`, `actions` and `score`, the game's score for policy `a` (its win 1, a draw 0.5,
  anything else 0, `unfinished` included, as `jlards-compare` scores it). Each row also has the game's
  slowest AI decision (R10836000): `slowest_decision_ms` (milliseconds), `slowest_decision_seat` and
  `slowest_decision_at` (the action number it was made at), NaN, "" and NA when the game timed none. The
  rest are the whole file's figures, repeated on each of its rows, so summing or averaging them over rows is
  wrong: `a_won` of `a_of` (policy `a`'s share), `draws`, `turns_each` (the turns each player took),
  `final_valor` (the Valor a side ends on), `nodes` (a decision's mean nodes), `most_nodes`, `decisions` (a
  count, not the table), `faults`, `slowest_decision_seed` (the seed of the game with the report's slowest
  decision, "" when it timed none), `mean_decision_ms` (the mean over every timed decision, NaN when none)
  and one `purchases_<kind>` per `jlards_purchase_kinds()` (a side's mean buys of that pile kind).
- `cards` is one row per card row of the report: `file`, `id`, `name`, `kind`, `offered` (the games its pile
  was on offer), `bought`, `radiant` (the Radiant copies among them), `bought_by_won` of `bought_by_of` (the
  sides that bought one, and how they did), `in_winners` (the winners' decks that held one, of the games it was
  on offer), `alone_won` of `alone_of` (its buyers' wins where the other side bought none), `first_turn` (a
  side's mean own turn of its first copy) and `played` (plays for each copy bought).
- `decisions` is one row per decision of either policy, in the order made: `file`, `game`, `seed`, `at` (the
  decision's index within its game, from 0, which `slowest_decision_at` names), `policy` (`a` or `b`),
  `seat`, `turn` (the game's, which counts both players'), `type` (the action chosen, refused or not; "" when
  the policy answered nothing), `pile` (the card id a `buy` names, else ""), `radiant` (a bought card's face),
  `reason` ("" for random play, an End turn the runner made and a policy that answered nothing), `nodes`,
  `determinizations`, `fallback`, `sim_panics` and `action`, the whole action.

`file` joins `cards` to `games`, and `seed` joins `decisions` to `games`. The screen's before and after runs
share seeds on purpose (training/improve.md), and a seed read twice, within one file or across files, is
refused with both rows named: load each run with its own call and pair them on `seed`. A blank file reads as
no games. A file that is not JSON or holds no `gameRows` asks for a rerun with `--json`. A report or game row
missing R10836000's timing fields is refused too, so a report from before them needs a rerun. A row, card or
decision that cannot be read, or a pile kind it does not know, raises a `ValueError` naming the file.

## The notebooks

`analysis/notebooks/`, opened from the repository root with `uv run --project analysis jupyter lab`. They are
committed without outputs (`jupyter nbconvert --clear-output --inplace analysis/notebooks/*.ipynb` after editing
one; `test_notebooks.py` fails on a notebook that holds any), and `test_notebooks.py` runs each on the fixtures.

| Notebook | What |
|---|---|
| `01-card-win-rates.ipynb` | R377's breakdowns for every card beside their games, by set and rarity, the 15 best and worst cards by in-deck win rate and by drawn delta, one patch against the one before it, and a development run against live games of the same patch (R378) |
| `02-decks-and-play.ipynb` | Mana curves by mode and pilot, play rate and the cards most often drawn and not played, the turn cards are first played on, and the first player's win rate, how games end and the length of a game by mode and patch |
| `03-ai-sweep-and-generations.ipynb` | A shadow-ban sweep's pass-1 lines per card, tier and face with its flags, its affordable-but-never-playable lines (cast-on-draw lines aside) and its played-but-never-Activated lines, its pass-2 verdicts (banned, watched, cleared, unswept), the AI's generations against random play and their parents, per lane, a triage of the Duos gate's lines (each matchup's wins against its floor, the fallback, panic and replay-error games with the decisions that fell back, and the slowest AI-team decisions by seed) and of the 1v1 gate's lines (each matchup's wins against its needed count, the fallback, panic and replay-error games with the decisions that fell back, and the slowest subject decisions by seed; it decides nothing), and a triage of the Jlards screen's runs (each file's policy-a share with its interval, the decided split, the winner and reason breakdown, the mean buys by pile kind, the shop cards the winners bought and the faults; two files add the second file's edge over the first with its interval and the decided and diverged counts; the buys that moved most, policy a's against policy b's in one file and the second file's against the first's in two; each file's fallbacks and search panics by policy, with the seeds and decisions that fell back or panicked; each file's slowest AI decisions by seed and its mean decision time; `jlards-compare` stays the verdict of record) |

Each one's first cell reads its inputs from the environment and defaults to the fixtures, saying so when it does:

| Variable | Read by | What | Default |
|---|---|---|---|
| `JACKIOH_RECORDS` | 01, 02 | record files, comma-separated | `fixtures/dev-40.jsonl`, `fixtures/live-40.jsonl` |
| `JACKIOH_CATALOG` | all | the catalog | `crates/cards/catalog.json` |
| `JACKIOH_SWEEP` | 03 | sweep lines (pass 1's and pass 2's), comma-separated files | `fixtures/sweep-small.jsonl` |
| `JACKIOH_DUOS` | 03 | the Duos gate's lines (`cargo jackioh gate --duos`), comma-separated files | `fixtures/duos-gate-small.jsonl` |
| `JACKIOH_GATE` | 03 | the 1v1 gate's lines (`cargo jackioh gate`), comma-separated files | `fixtures/1v1-gate-small.jsonl` |
| `JACKIOH_JLARDS` | 03 | the Jlards screen's runs (`cargo jackioh jlards-sim --json`), comma-separated files | `fixtures/jlards-small.json` |
| `JACKIOH_REPO` | 03 | a repository root, for `crates/ai/generation.json` and `training/history/` | `fixtures/repo` |
| `JACKIOH_SOURCE` | 01, 02 | `live`, `dev` or `all`: the games the figures read (R378: live unless asked) | `live` |
| `JACKIOH_PATCH` | 01, 02 | the patch to read | the newest patch among the games read |
| `JACKIOH_MIN_SAMPLE` | 01, 02 | the games a card needs to be ranked | `CARD_STATS_MIN_SAMPLE`, read off `crates/shared/src/config.rs` (the server's, since #3171) |

Set them where Jupyter starts, so the kernel inherits them. A relative path is read from the repository root, wherever the notebook is opened (run the commands below from there). A card with fewer games than the minimum is shown,
marked `*`, and never ranked, as on the statistics page (R654); the fixtures are 80 games, so little of what they
draw reaches the minimum of 20 (`test_notebooks.py` also runs 01 and 02 with `JACKIOH_MIN_SAMPLE=3`).

```
# Live games off the database and a development run: files of both sources may be named together (R378), and the notebooks read live games unless JACKIOH_SOURCE says dev or all, and the live-against-development section reads them apart
jackioh-server stats-export --out=analysis/data/live.jsonl
cargo jackioh stats --games 200 --out analysis/data/dev.jsonl
JACKIOH_RECORDS=analysis/data/live.jsonl,analysis/data/dev.jsonl uv run --project analysis jupyter lab

# A development run of this checkout alone
JACKIOH_SOURCE=dev JACKIOH_RECORDS=analysis/data/dev.jsonl uv run --project analysis jupyter lab

# The gather lane's games, downloaded from a gather.yml run (training/README.md), and a checkout's history
JACKIOH_SOURCE=dev JACKIOH_RECORDS="$(ls analysis/data/gather-*/*.jsonl | paste -sd, -)" uv run --project analysis jupyter lab
JACKIOH_REPO=/path/to/the/training/checkout JACKIOH_SWEEP=sweep-1.jsonl,sweep-2.jsonl uv run --project analysis jupyter lab
```

A notebook that finds nothing to compare says so (one patch only, no live games, no card with enough games)
rather than drawing an empty chart. Files that overlap are refused by the loader (a record id it has read), so a
record named twice is trimmed first.

## Holding it to the Rust

`cargo jackioh stats report <file>… [--source] [--mode] [--patch] [--pilot] [--card] [--json]` prints the same
figures from `jackioh_engine::card_stats`, with no database. `tests/test_card_stats.py` checks the loader's
`card_stats` against that report over a committed fixture: wins and games exactly, rates to 1e-9. `ai_sweep()`
reads the sweep's limits (`AI_SWEEP`) off `crates/ai/src/sweep.rs`, and `load_sweep_pass2` judges against them, so
no number of the Rust is restated here.
`cargo jackioh stats report --games <file>… [--source] [--mode] [--patch] [--pilot] [--json]` prints the game
figures (the first seat's wins, how games end, the turns, fatigue, traps, position switches and Radiant upgrades),
and `tests/test_notebooks.py` holds notebook 02's first-seat and ending figures, per patch, mode and source,
equal to that report's `--json` over the fixtures' files (wins, draws and endings exactly, the share to its three
places), and its counted games, switches and upgrades equal to the report over `fixtures/counts.jsonl` (counts
exactly, means to three places).

| File | What |
|---|---|
| `fixtures/dev-40.jsonl` | 40 AI development games (R378), as `cargo jackioh stats` writes them |
| `fixtures/dev-40.report.json` | `stats report` over them, as JSON |
| `fixtures/games.report.json` | `stats report --games --source=all` over both fixtures' games, as JSON: the figures notebook 02's first-seat and ending cells are held to; `crates/tools/src/stats.rs`'s R1994000 test holds it to the command |
| `fixtures/counts.jsonl` | Five live v0.2.5f games, bo1 and bo3, three of whose records carry R1256000's counts and two written before them. **Made up** by hand: no run writes old and new records together |
| `fixtures/counts.report.json` | `stats report --games --source=all` over it, as JSON: the figures notebook 02's switch and upgrade columns are held to; `crates/tools/src/stats.rs`'s R1994000 test holds it to the command |
| `fixtures/live-40.jsonl` | 40 more AI games, filed as live ones: `make_live.py` gives them live ids, patches v0.2.5e (16) and v0.2.5f (24), the modes bo1 and bo3 and a human first seat. Not played by anyone: the notebooks' live and patch comparisons need records of that shape |
| `fixtures/sweep-small.jsonl` | `cargo jackioh sweep --json` over four cards (pass 1 at Easy and Hard), plus two hand-added `core-001` pass-1 lines with nonzero `drawCastGames`, `uses` and `landedUses`, then `sweep --pass2` over the one at-risk id `core-001` (four lines: Easy and Hard, base and Radiant), as it wrote them |
| `fixtures/sweep-verdict.jsonl` | **Made up** by hand: pass-2 lines, one forced card each at today's `AI_SWEEP` bounds (every number on a bound and one step either side, an error, a timeout, a Radiant face, a dormant card, a card played on no counted turn (R8153000), a card dealt only as filler whose summed entries reach a ban, and two-face cards on `never_played_odds`' bound and one turn either side of it, a base face spared by its Radiant face's rate and two with no rate, R8416000, and held cards never played beside ones that erred, timed out, harmed or killed the AI, R10405000), so a comparison in `_pass2_flags` or `_pass2_half_flags` and the Rust's `judge_card` or `half_flags` cannot drift apart unseen. A retune of `AI_SWEEP` moves the rows with it |
| `fixtures/sweep-verdict.expected.json` | The Rust verdict for each card, tier and face of it (`flags`, `halfFlags` and `status`, hand-written from R390): `crates/ai/tests/ai/shadow_ban.rs`'s `r390_sweep_verdict_rows_match_the_analysis_fixture` holds it to `sweep_verdict`, and `test_load_sweep_pass2_holds_flags_half_flags_and_status_to_the_rust_verdict_rows` holds `load_sweep_pass2` to it; a card of two rows is held to its verdict by its rows together (their flags, and the first status of banned, watched, cleared and unswept they hold) |
| `fixtures/duos-gate-small.jsonl` | `cargo jackioh gate --duos --games 1`'s output, as it wrote it: one game against each opponent team, each with its AI team's decisions, and each matchup's report line |
| `fixtures/1v1-gate-small.jsonl` | `cargo jackioh gate --games 1`'s output, as it wrote it before R10153000: game 1 of each of the three matchups the gate then played (kept decisions included), each matchup's slowest line and its report line. Kept, not remade: it shows that an older file still loads |
| `fixtures/jlards-small.json` | `cargo jackioh jlards-sim --a quick --b quick --seed jlards --games 4 --json`'s output, as it wrote it, each game with its decisions |
| `fixtures/repo/` | The files `load_generations` reads under a repository root: `crates/ai/generation.json` and `training/history/*.jsonl`. **Made up**: three promotions on two lanes, so the charts have a line |

To remake them (after a change to the record's shape or to R377's arithmetic, never to quiet a failing test):

```
cargo jackioh stats --games 40 --series analysis-fixture --out analysis/fixtures/dev-40.jsonl
cargo jackioh stats report analysis/fixtures/dev-40.jsonl --source=all --json > analysis/fixtures/dev-40.report.json
cargo jackioh stats --games 40 --patch v0.2.5e --series analysis-fixture-prev --out /tmp/prev-40.jsonl
python3 analysis/fixtures/make_live.py /tmp/prev-40.jsonl > analysis/fixtures/live-40.jsonl
cargo jackioh stats report --games --source=all --json analysis/fixtures/dev-40.jsonl analysis/fixtures/live-40.jsonl > analysis/fixtures/games.report.json
cargo jackioh stats report --games --source=all --json analysis/fixtures/counts.jsonl > analysis/fixtures/counts.report.json   # counts.jsonl is hand-written; only its report is remade
cargo jackioh sweep --json core-002 core-011 classic-020 classicplus-005 > analysis/fixtures/sweep-small.jsonl   # about 70 seconds
# then append the two hand-added core-001 pass-1 lines (nonzero drawCastGames, uses, landedUses), kept in git, not remade
cargo jackioh sweep --pass2 analysis/fixtures/sweep-small.jsonl core-001 >> analysis/fixtures/sweep-small.jsonl   # minutes; any id in SHADOW_WATCH (an id that is not at risk plays nothing)
cargo jackioh gate --duos --games 1 > analysis/fixtures/duos-gate-small.jsonl   # exits 1 when a one-game matchup is lost; the lines are written all the same
cargo jackioh jlards-sim --a quick --b quick --seed jlards --games 4 --json > analysis/fixtures/jlards-small.json   # seconds; shape and nonzero buys are what the loader and the notebook need
```

The fixture is a snapshot: it is a file, so a later change to the engine, the cards or the AI leaves it as it is,
and it is remade only for the reasons above.

The other words and numbers the loader and notebooks take from the Rust have a reader each. A reader takes an
optional `path`, defaulting to its Rust file, and raises a `ValueError` naming that file when the item it
parses is gone. Each returns a tuple of strings unless the table says otherwise.

| Reader | Returns | Parsed from |
|---|---|---|
| `game_seats()` | the seats | `PlayerId`, `crates/engine/src/wire/catalog_types.rs` |
| `game_sources()` | the record sources | `GameSource`, `crates/engine/src/wire/stats.rs` |
| `source_filters()` | the source filters, `all` included | `SourceFilter`, `crates/engine/src/wire/stats.rs` |
| `game_modes()` | the game modes | `GameMode`, `crates/engine/src/wire/stats.rs` |
| `ai_sweep()` | a dict of the sweep's limits, name to number | `AI_SWEEP`, `crates/ai/src/sweep.rs` |
| `sweep_faces()` | the faces a sweep deals its forced card on | `SweepFace::as_str`, `crates/ai/src/sweep.rs` |
| `ai_held_cards()` | a frozenset of the card ids the AI holds back | `AI_LAST_RESORT`, `AI_HELD_WHILE_DOOMED` and `AI_HELD_UNSUPPORTED`, `crates/ai/src/config.rs` |
| `duos_opponents()` | the Duos gate's opponents | `DuosOpponent`'s `Display`, `crates/ai/src/duos.rs` |
| `gate_matchups()` | the 1v1 gate's matchups | `Matchup::as_str`, `crates/ai/src/gate.rs` |
| `gate_counted_matchup()` | one string: the matchup whose wins count (R10153000) | `gate_needed`, `crates/ai/src/gate.rs` |
| `gate_uncounted_matchups()` | every other matchup, for which `gate_needed` returns `None` | `crates/ai/src/gate.rs` |
| `jlards_purchase_kinds()` | the pile kinds of a Jlards report's buys | `kind_name`, `crates/tools/src/jlards_sim.rs` |
| `jlards_screen_min_decided()` | an int: the decided games a screen needs before it keeps or drops a change (R4319000) | `SCREEN_MIN_DECIDED`, `crates/tools/src/arena.rs` |
