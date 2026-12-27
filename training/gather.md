# The gather lane

No model runs this lane. `.github/workflows/gather.yml` does every step itself on GitHub's runners,
with no model session and no pull request, so this file is the lane's contract: a change to the lane
updates this file, `gather.yml` and `training/README.md` (The gather lane) together.

The lane is the data side of #636. It improves nothing: it gathers the development games the card win
rates (SPEC §9.11, R376–R378) are read from, so a patch has AI-against-AI figures for every card beside
its live games.

## How it runs

On GitHub's runners since #3740 (two, five from 2026-11-26, seven since 2026-12-27), `gather.yml` plays without a pause,
`stats --series gather --even` on the newest version on `main`, game `n` of run `r` being
`gather:<(r - 1) × 140,000 + n>` (100,000 before #9468) and each of a run's seven parts playing its own seventh of that range, while the repository variable `GATHER_ON_PATCH` is
`true`. The run's `build` job builds the tool once, optimized with a profile of the lane's own games
(`scripts/build-gather.sh`), and the seven parts play that binary; if the profiled build fails they play the plain
release build, whose games are the same. Each part plays five hours (`GATHER_HOURS`) in one `stats --out-every` that starts no new file past
the deadline and plays out the ones it began (`--stop-at`, R6019001; `timeout` stops a stuck one 20 minutes later), and writes its games 50 to a file (`GATHER_FILE_GAMES`; 250 until R6019000), each file as soon as all its
games have finished, kept as the run's artifact. The tool lists each game as it finishes (`--played`), so each part's summary says the games it played, kept and lost to the deadline: a finished game whose file's other games had not all finished is in no file (R6019000), which since R6019001 only the hard stop leaves. It files nothing itself. Once a day
`gather-production.yml` joins the files of each UTC day that is over (a run belongs to the day it
started on, and a day waits until every run that started on it has ended) and files each version's
games as totals only into both databases, one `stats-import --totals-only --batch-name
gather-day:<day>:<version>` a database, through `training/file-day.sh` (R5363000, R1976000,
R1933001): each batch rewrites most of the version's card totals however few its games, so 50 games to
a batch ran staging through its Disk IO budget (R5274000), and a day to a batch rewrites them once. Staging
takes only the newest major's versions (`--newest-major-only`, R6008000).
A site whose statistics files are begun (`_stats-<site>`, #8150) takes its days into them instead, with
`stats-fold`, and its database none: the filing's `stats` job force-pushes the files that changed, and the
site's deploy serves them to its server (R8150002, R8150004). A dispatch of the filing with `seed` set to a
site begins its files from its database first, once (R8150001). Both sites' are begun, and migration 0122
deleted the development rows the databases held (R8150005).
As each run ends, `gather.yml` starts the filing of a day that has just closed, so it is filed within the hour, and the 09:17 schedule is only a fallback; a game waits for its day to end and the day's last run to finish, about 33 hours at most, plus the server's six-hour cache (R5664000). A failed part, a failed filing and a day still unfiled six hours after it closed each open an issue labelled `human`, or add to the open one (`training/gather-alert.sh`). Runs from before R5363000 were filed as they played into staging
and, from R5335000, a run to a batch into production (`training/file-production.sh`), which the filing
still does for the production batches of those runs. Every part stops at the same deadline, so no run waits on a part that stopped early, and a
slow game holds back only its own file (#5175); each run starts the next as it ends. Until #3740 it played 5,000 games of each new patch or set (never a
micro) once, on the owner's PC, and until 2026-11-04 the training box ran it too (`loop.sh gather`,
which #4701 removed).

## What it plays

`jackioh stats --series gather --even` (R378, R9133000):

- The AI on `main` plays itself, built from `main` as it was when the run started. How the build is optimized
  changes how long a game takes, never a game: the same game number gives the same record, byte for byte.
- Both decks are an even sample of R258's pool (`build_ai_deck` with `even` and nothing banned, less the
  AI's soft gate, R1390), at the browser's budget (`AI_BUDGET`) and with no handicap: every card is dealt
  about as often, whatever its type or cost, and a new card twice as often (`DEV_NEW_CARD_WEIGHT`). A card
  is new when it is of the newest set that ships, or a micro changed it since the day's patch, which
  started its figures again (R1367000). Until R9133000 the decks were R258's own deal, which put a Unit in
  about 570 decks of v0.9.4's games and any other card in about 310.
- A game's seed is `gather:<n>`, so the lane's games are not the gate's (`<lane>:<tree>:<k>`), not a
  person's pre-release run's (`dev:<n>`) and not any tuning run's, and no two runs or parts play the
  same game (R1976000).
- Each finished game is filed as a record with `source: "dev"`, `mode: "random"`, both pilots `ai`, the
  id `dev:<patch>:gather:<n>` and the patch `cargo jackioh catalog-version` names for the checkout. A game
  that does not finish (the action limit, a panic) files nothing.

## What it never does

1. It changes no file on `main` or on any branch a build reads, and opens no pull request. Its one
   commit a run, and the filing's, is a line a part or a batch appended to the gather ledger on the
   data branch `_pipeline-data` (R6020000), by the workflow's own token.
2. Nothing reads its records back into the AI, the gate or the shadow ban. The gate plays its own
   seeds (`<lane>:<tree>:<k>`) and every sweep its own; this lane's numbers inform a person, and no
   loop closes on them.
3. It never mixes live and development data (R378, R1451). Its records are `source: "dev"` all of
   them, `stats-import` refuses a file that holds any other, and no live figure counts a development
   record unless the query asks for `--source=all`.
4. It does not reach players except as R654 says: until a patch has `PUBLIC_STATS_MIN_LIVE_GAMES` live
   games, the public card statistics are padded with development games and labeled provisional, and
   once it has them the live games alone are read.

## What it leaves

- Both projects' card statistics, as totals: no row per game (`stats-import --totals-only`, R1976000),
  once a day, a day and a version to a batch (R5363000).
- Each file's records, a `GameRecord` per line, kept as the run's artifact `gather-<run>-<part>`
  for `GATHER_RETENTION_DAYS`.
- The gather ledger, `gather/<YYYY-MM>.jsonl` on the data branch `_pipeline-data`: a line for each part
  a run played (its games played, kept and discarded at the deadline) and for each batch a filing
  folded into a database (R6020000). The filing files no day while a part the ledger says kept games
  is not among the artifacts.

`training/README.md` (The gather lane, The gather ledger) says how to read them.
