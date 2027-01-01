# `jackioh-shared`

The logic the server and its clients share (#2956, Part B): one pure crate that every decision now made
twice, once in `crates/server` and once in `apps/web`, moves into. This file is the contract other code
relies on. The aim (the owner's, 2026-11-05) is that any host, a Roblox version (#2898) among them,
needs as little rewriting as possible: it supplies only I/O (timers, sockets, storage) and layout, and
everything else comes from this crate.

It is pure (CLAUDE.md rule 4). The first thing in is the Conquest series rules (SPEC §9.5, R330 to R337),
from `crates/server` (#3098); the second is the match host's decisions (#3101), which the server's 1v1
and Duos actors and the later practice and ladder-bot hosts (#3099, #3103) run on; the third, the loadout visibility rule
(SPEC §10.8, R1834003, #3102), with what a seat wears when its match starts (R1834002, #3103); the fourth is the ranked ladder (#3105): Glicko-2, the visible ladder, the
seasons and one rated game decided as data; the fifth, the ladder bots (#3103): a bot is a seat kind of that
machine, and the queue's and the pool's decisions around it are here too; the sixth is the collection economy
(SPEC §14, #3104): the cosmetics registry, the card and cosmetic pack rolls, pity, the token bars, the set-track
curve and rewards, what a finished game pays and how a quest moves, each
`decide(records, inputs, seed, now_ms) -> outcome`; the seventh is what a card
face prints (#3106), from `apps/web`; the eighth is the lines of the game log (#3108), from `apps/web`'s `Log.tsx`.

## Host contract

Every Part B issue follows it, and review holds each one to it.

1. **One copy, every caller.** The server calls the crate natively. The browser calls what it needs through a
   body in `jackioh-wasm-core`, bound by `crates/wasm`. A body is a JSON adapter
   and nothing more: it parses its argument into this crate's types, calls this crate and writes the
   answer as JSON, so no decision is made, or restated, there.
2. **JSON at the boundary.** Every type that crosses it derives serde and, behind the `ts` feature,
   ts-rs, like the engine's wire types, so a Luau type emitter can later be added beside ts-rs. One
   call is one tagged union in and one tagged union out (`SeriesCall`, `SeriesAnswer`), so a host has two
   types to read per body, and a function that is new here is a variant, not a new export.
3. **The caller owns the state.** A long-lived thing (a match, a practice session) is a serializable
   value the caller holds and hands back on every call, like `GameState`. A Roblox server can then
   checkpoint it to MemoryStore and resume it on another server (#2898, risk 4). This crate keeps
   nothing between calls: no static, no cache. (What a machine keeps inside its own value is another matter:
   the duel machine keeps each seat's engine view until the game next changes, so a change builds each view
   once and the prompt, aim and hover relays read it. That copy is skipped by serde and the exported types,
   ignored by equality and empty after a restore. `Pushed` carries the views it sent, for a host in the same
   process: it is not serialized, and a caller handed none builds its own.)
4. **Everything impure comes in as an argument:** the time (`now_ms`, or the `now` of the first move,
   in epoch milliseconds), random seeds (drawn through the engine's `Rng`, the same 32-bit generator),
   the locale, and whatever the store read.
5. **Everything the host must do comes out as data:** rows to write, messages to send to a seat, timers
   to set. Never a trait object, a callback or a store handle across the boundary. The server's store
   code and a Roblox DataStore script then do the same job from the same output.
6. **Data is compiled in** (rule 4): quest pools, registries and translations. The module carries it, and
   no host loads files. Small tables are read with `include_str!`; the face model's and the log's (the glossary,
   the powers, the short forms, the long descriptions, the Call to Chaos effects' names, the translations and the Chinese card
   tables) are turned into immutable sorted tables by `build.rs` from `data/*.json` and
   `crates/cards/chinese*.json`, so a call parses no JSON and the crate keeps no static of its own state or
   cache. A reader's language other than those is an argument (R9596000): the host parses its file once with
   `Language::parse`, keeps it and passes it to `face::apply_in` and `log::apply_in`; without it the answer is in
   English.
7. **Its numbers** are named constants in `src/config.rs` (rule 9) and join the `constants` export of
   `jackioh-wasm-core` under their own names, so no host restates them; that module's test holds its
   list to `config.rs`.
8. **Integers:** new types use `i32` or `u32` where the value fits, because `i64` is emulated once
   translated to Luau (#2898, risk 1). An existing type's width is not changed only for this: the series
   row keeps the `i64` its stored shape has, and a time in epoch milliseconds (`now`) does not fit 32 bits
   either, so it stays `i64` (a Luau number holds it exactly). `f64` is fine.

## Purity (CLAUDE.md rule 4)

No clock, no I/O, no environment, no threads, no OS randomness, no hash-ordered collection, no mutable
static. Two things hold it, as in the other pure crates:

- `Cargo.toml` takes `serde`, `serde_json` (also a saved deck's cosmetics in the practice session, which only the
  page reads), `indexmap`, the engine, the AI (the host machine asks it who owes a move), the cards (the cosmetics
  registry judges an offer against the shipped catalog; the practice session names a kept game's catalog as they do),
  the run (a dungeon run's fight report, R2706000) and, behind the off-by-default `ts` feature, `ts-rs`. None of
  them takes it.
- `clippy.toml` is the other four pure crates' byte for byte (`crates/scans/tests/acceptance.rs` holds
  the five the same and runs clippy over a fixture that uses each entry once). CI's `cargo clippy
  --workspace --all-targets -- -D warnings` fails a use anywhere in the crate, tests included.

A transition never reads a clock: it takes `now`, and the host passes the time it read.

## `src/config.rs`

`MS_PER_SECOND`, `SERIES_WINS_NEEDED` (R330), `SERIES_MAX_GAMES` (R334) and `SERIES_PICK_SECONDS`
(R333); the face model's `TEMPORARY_LAST_COUNT` (R637, R2179001), its tag row's `TAG_SHORT_FROM_CHIPS`,
`TAG_SHORT_MAX_CHARS` and `TAG_ROW_MOST_CHIPS` (R5375000) and Glitch's `GLITCH_SEED`, `GLITCH_SWAP_IN`,
`GLITCH_MARK_IN` and `GLITCH_ODDS_SCALE` (issue #170); the match host's: `TURN_CLOCK_STEP_SECONDS` and
`TURN_CLOCK_ROUNDS_PER_STEP` (R10197000), `PROMPT_CLOCK_SECONDS` (R79), `MULLIGAN_CLOCK_SECONDS` (R268), `DISCONNECT_GRACE_SECONDS`,
`MATCH_CEILING_MINUTES`, `MATCH_SERVER_ACTION_RETRY_MS` (R776000), `BOT_WRITE_RETRY_MS` (R1452),
`BOT_MIN_ACTION_GAP_MS` (R7859003),
`AIM_RELAY_INTERVAL_MS` (R738), `REMATCH_OFFER_TTL_MS` (R672, R2685000) and the rematch stakes `STAKE_NORMAL`
and `STAKE_DOUBLE` (R672); and the ranked ladder's (#3105): the hidden
rating's (`RATING_START`, `RATING_DEVIATION_START`, `RATING_VOLATILITY_START`, `GLICKO_TAU`, `GLICKO_SCALE`,
`GLICKO_CONVERGENCE`, `GLICKO_MAX_ITERATIONS`; R603), the visible ladder's (`RANK_TIER_PERCENTS` and the
`RANK_*` pips, divisions and placements, `JLORIOUS_SIZE`; R605 to R608), the seasons' (`SEASON_RESET_STRENGTH`,
`SEASON_RESET_DEVIATION_BOOST`; R609), `BOT_PROMOTION_DEVIATION_BOOST` (R1560000), ranked Battlegrounds' (`BG_RATING_VOLATILITY_MAX`, `BG_BOT_DRAW_FACTOR`,
`BG_BOT_REST_SECONDS`, `BG_BEST_HERO_MIN_GAMES`; R9257000 to R9257002, R9259004) and the leaderboard key's
(`SORT_KEY_GRAPE_BASE`, `SORT_KEY_JLORIOUS_BASE`, `SORT_KEY_RATING_BITS`; `RANK_STREAK_FLAME_LENGTH` is only the
client's and stays in the server), and the ladder bots': their strengths and seed
ratings (`BOT_STRENGTHS`, `SKILL_ELO_TABLE`, R747000, R748000), think times and habits (`THINK_TIME_FITS`,
`BOT_CONCEDE_FIT`, `BOT_REMATCH_FIT` and the other fits of R639000, R1442), emote personas (`AI_PERSONAS`,
`AI_EMOTE`, R645), pool, schedule and grind (`BOT_POOL_*`, `BOT_GRIND_*`, R1454, R1555000), fallback and
pick numbers (`BOT_FALLBACK_*`, `BOT_PICK_*`, R1453, R641000), username shapes (`BOT_NAME_*`, R1454) and the cosmetics
a bot wears (`BOT_COSMETIC_*`, the `CosmeticFit` rows and their prior, R1834005, R1834006; the window `cosmetics-fit`
reads is only the server's and stays there), and
the economy's (#3104): the drop tables (`CARD_TIER_WEIGHTS`, `COSMETIC_TIER_WEIGHTS`, `TIER_WEIGHT_TOTAL`, `PACK_SLOTS`, the floors, the global
cosmetic roll), pity (`PITY_*_PACKS`), the token bars (`CARD_TOKEN_BAR_SIZE`, `COSMETIC_TOKEN_CYCLE` and the
points per rarity), the cosmetic pack and Chase Shard bar, the Shop's prices by name (`COSMETIC_PRICES_JLORE`, `FEATURED_PERIOD_DAYS`, `BUNDLE_PRICE_PERCENT`, #10042), the set track's `SET_TRACK_XP_PER_LEVEL`, and what a game pays and a quest does (#3104, part 2): the Jlore and XP rates (`JLORE_*`, `XP_*`), the daily cap (`JLORE_GAMES_DAILY_CAP`, R1483000), the track levels (`SET_TRACK_LEVELS`, `SET_TRACK_UNLOCK_LEVEL`, `SET_TRACK_FIRST_LEVEL`) and the quest rhythm and pay (`QUEST_*`). The practice session's are `PRACTICE_AI_CLOCK_MS` (R2575000), `PRACTICE_LETHAL_HINT_CLOCK_MS` (R2102000) and
`PRACTICE_REPLAYS_KEPT` (R768). The daily games' (#3727, SPEC §9.13) are `MS_PER_HOUR`, `DAILY_TIME_PER_MOVE_DAYS`,
`DAILY_CHALLENGE_TTL_DAYS`, `DAILY_SEEK_TTL_DAYS`, `DAILY_MAX_ACTIVE_GAMES` (R3727004), `DAILY_REMINDER_HOURS`,
`DAILY_EMAIL_MIN_GAP_HOURS`, `DAILY_URGENT_HOURS` and `DAILY_RECENT_FINISHED`. The server re-exports the series', the match host's, the ranked ladder's, the bots' and the economy's
from its own `config.rs` (so `serverConfig.ts` and its code name them as before), and `jackioh-wasm-core`'s `constants` carries them all, which the browser binds. `bot-calibrate --write` and `timing-fit` rewrite and print items of this file, and `cosmetics-fit` prints the rows
to paste over `BOT_COSMETIC_FITS`.

## `src/series.rs`: the Conquest series

A series is a `SeriesRow`: both sides' frozen trios, their sealed picks, the games so far, the pick
clock and the `version` the store writes by compare-and-set. The functions below are pure over it.

| Function | Answers | Rulings |
| --- | --- | --- |
| `new_series(&NewSeriesInput, now)` | the row in game 1's pick phase, its clock running from `now` | R331, R333, R263 |
| `pick_deck(&row, seat, slot, now, game_no)` | the row with that seat's pick sealed in, the game begun when it completes both; refused for a closed clock, a bad or won slot, a pick already in, or another game's pick | R331, R330, R333 |
| `begin_game(&row, now)` | both picks are in, so the game is recorded and `playing` | R331 |
| `game_ended(&row, winner, reason, now, new_match_id)` | the game in play ended: its deck locked, then the series decided, exhausted, or the next pick phase opened (a seat with one deck left is picked for) | R330, R334, R332, R263 |
| `timeout_picks(&row, now)` | the clock ran out: a seat that did not pick gets its first unwon deck, and a series where neither picked is abandoned | R333, R332 |
| `abandon_unstarted(&row, now)` | a game whose match could not be started: taken off the record, the series abandoned and unrated | R263, R262 |
| `forfeit_series(&row, seat, now)` | the seat leaves between games, the other side wins | R334 |
| `rate_series(&row, rating_move)` | the row with the series' one rating move recorded; both fields null when abandoned or unranked | R262 |
| `game_seats(&row)` | the two seats and the seed of the game in play | R335, R642, R1834002 |
| `already_picked(&row, seat, slot, game_no)` | whether that pick is already in: a retried request is a success | R331 |
| `project_series(&row, viewer, now)` | what one player may see of the series, or null for a profile that is not one of its two | R336 |
| `series_score(&row)` | series `p1`'s score once over, 1, 0.5 or 0, null when not over or abandoned | R262 |

The reads under them (`seat_of`, `won_slots`, `unwon_slots`, `first_unwon`, `both_picked`,
`first_seat_of`, `trio_deck`, `seat_index`, `other_seat`) are public for the server's bot picks.

- **The row types are what the store writes.** `series.state`, a ticket and a room are stored as the serde
  form of `SeriesRow`, `FrozenTrio` and the rest, so changing a field, a rename or a `skip_serializing_if`
  is a store change, with its migration and the store contract's tests.
- **A transition returns a new row at `version` + 1 (R263)** and leaves the one it was given alone; the
  host writes the new one only over the version it read. `rate_series` is the one exception, because it
  rides on the ending's own write.
- **A refusal is data.** A transition that does not apply returns a `SeriesRefusal` (a
  `SeriesRefusalReason` and the sentence a player reads), never a panic; the reasons after the first five
  are the host calling out of turn after a retry, which it treats as "nothing to do".
- **The projection hides the opponent (R336).** `project_series` gives a player all of their own trio and
  of the opponent's only which slots have won and whether a pick is in: never its slot before the game
  has begun, never a deck name, never a card.
- **`game_seats` panics on a row whose picked slot is no deck.** The picks are checked when they are
  made, so only a row that was not written by these transitions can do it.

### The boundary

`series::apply` takes one `SeriesCall` and answers one `SeriesAnswer`, here as their JSON:

```json
{ "call": "pickDeck", "series": { "...": "the row" }, "seat": "p1", "slot": 2, "now": 1700000000000 }
{ "row": { "...": "the next row, to write" } }
{ "refused": { "reason": "pick_sealed", "message": "Your pick for this game is already in, and it is final." } }
```

The calls are `newSeries`, `pickDeck`, `beginGame`, `gameEnded`, `timeoutPicks`, `abandonUnstarted`,
`forfeitSeries`, `rateSeries`, `gameSeats`, `alreadyPicked`, `projectSeries` and `seriesScore`; the
answers are `row`, `refused`, `seats`, `picked`, `view` and `score`. A rules refusal is an answer, never an
error. `tests/boundary.rs` holds `apply` to the functions it names. No `jackioh-wasm-core` body binds it since #7929, which removed the one nothing in the browser called; a host that needs it adds the body back as the host contract's item 1 says.

## `src/face/`: what a card face prints

The face model of `apps/web/src/cards/model.ts` and its neighbours (`inPlay.ts`, `cardState.ts`,
`shortText.ts`, `radiantDiff.ts`, `rules.ts`'s tokenizer, `glossary.ts`), moved here with the translations of
the face and glossary strings, so a client lays out what this returns and writes none of it. The decision
the owner took on #2956 (2026-11-05): the model itself is Rust, not only its wording. Nothing in it is a rule
(CLAUDE.md rule 7): it reads the catalog, the definitions a view carries and what `view_for` says of a card,
never state, so a hidden card cannot be named by it.

| Call | Takes | Answers |
| --- | --- | --- |
| `card` | a `FaceSource` (a `defId`, optionally its `def`, the face, and, in a game, `inPlay`), `locale`, `defs` | the `FaceModel` |
| `live` | a `LiveCard` (a `CardView`, `UnitView` or face-up backrow card as the view lists it), its `def`, `facts`, `locale` | the face in play the view says it has (R243) |
| `view` | a `PlayerView`, `locale` | every face the view shows, by instance id: one call for a whole view |
| `named` | a `PlayerView`, a `NamedCard`, `locale` | the face of a card an event or a prompt names, or `noFace` for the sentinel |
| `text` | words from the engine or a card, `locale` | the same words as spans, the glossary's terms in bold |
| `wordDiff` | two texts | what the newer adds and what the older loses, by word, in UTF-16 offsets (R277, R388) |
| `upgrades` | a Buffed Marketplace offer's `upgrades` (`MarketOfferView`), `locale` | `lines`: a line a Buff, in the words a face's tuning uses (R7580003) |

```json
{ "call": "card", "locale": "zh-CN", "source": { "defId": "core-020", "radiant": true } }
{ "answer": "face", "face": { "name": "…", "text": { "full": "…", "spans": [ { "kind": "mark", "children": [ … ] } ] }, … } }
```

- **Spans, not markup.** A face's text is `RichText { full, spans }`: `full` the plain words (what a client
  measures and keys on), `spans` the same words as `Span`s: `text`, `keyword` (the term and its glossary
  entry, whose `tip` is false for a term that prints bold with no tooltip, R5722000; in every language, the
  terms the English text marks, each entry in the language the text is in, R10101000), `number` (a number the view moved off its printed value, with whether that is better or worse and a
  title that says so; on a hand Spell, `spellDamage`, the part its view's Spell Damage adds to a number the
  catalog marks, R8393000), `card` (a name that points at another card), `mark` (words a Radiant face adds to the
  base face's, R277) and `value` (what a card's formula comes to, R280). `card` and `mark` hold their
  children already nested, a mark that crosses a name's edge cut there. No HTML, Markdown or CSS: the web maps
  spans to elements and Roblox to RichText.
- **Final words.** Everything a face prints is in the reader's language: the name and text (from the Chinese
  card table for a Chinese card, R1301, or for any card when the reader reads Chinese, R711000), the type line,
  tag chips (each in its tag's short form on a row of two or more, its whole word in `full`, R5375000), keyword words, state badges and their sentences, the tuning chips and tooltips, the glossary
  entries (none for a term whose `tip` is false), a Heroic Power's rolled power and a Quest's stage. The translations of those strings are
  `data/zh-CN.json` (English sentence to words; a key with `{name}` tokens also matches a finished sentence,
  as the engine's quest texts arrive), and it is the one home of every sentence the engine or a card's script writes: `Words::said` (`face/words.rs`)
  reads a finished one in the reader's words where every value in it is known (`face/known.rs`), and nothing where one is not, such as a
  username. The screens ask it through `FaceCall::Sentence`, `tests/sentences.rs` plays the cards and lists what has no words, and
  `crates/scans` holds every language that is on to the same keys (R10100000). The web's UI strings stay in `apps/web/src/i18n/`. Any other language's are its `Language`'s (`face/language.rs`,
  R9596000), whose missing words read in English, a face's text or a sentence at a time.
- **What the rules box prints** is decided here too: `text` (the whole), `short` (a card's short form, issues
  #814 and #1017: `data/short-forms.json`, whose `names` say which card each shortened name links, R9650000), `summit` (the Summit's header and the next Ascent line), `questBox`
  (a Quest's one stage, R2450000) and `clamp`. Whether the text fits its box is the client's layout.
- **A Heroic face** (R8395000) prints its `Heroic:` line and not its options' lines, except the lines of the
  options a card on the field kept (`InPlay.heroic`, R5865403). The words of the others are `heroicOptions` (a
  `key`, the `name` and the `words`, from the catalog text, `face/heroic.rs`), which the inspect glossary reads
  (the Heroic choice's words are `MODE_TEXT`'s, held to the same catalog lines by `modeText.test.ts`).
- **A long description** (`long`, R5693000) is a shorthand card's rules in whole sentences, for the detail view:
  `data/long-texts.json` by card id, filled and marked as `text` is, on a collection face printing the build's
  catalog text only (`face/long.rs`, which says how to write one). `long_text_problems` is its check: an unknown
  id, a `{key}` the card does not declare, a number its face prints left out, differing faces without Radiant words;
  `repeated_keys` fails on a card or face written twice.
- **A Starship's name** is the one it launched under, else the hull's (R3045000), in Chinese on a Chinese face,
  whenever the view says the unit is a Starship or the definition is a Dormant Starship with cards fused into it.
- **A card others were fused into** is printed as itself (R9157000), the card the engine's `identity_of` reads
  off its id: its name and text, and the cards it took in listed in `equipped`, oldest first (`fused.rs`
  `equipped_of`, `tuning.rs` `as_host`), headed Equipped when every one is gear (a Miner, a Weapon, a Jilliax
  Module; R5050000), else Fused. The web's art, flavor and picks read the same id
  (`apps/web/src/cards/fused.ts`). Cards fused together are a Fused token, printing their composed text
  (R9157001).
- **A fused text's numbers** are each leaf's own (R5049000, `tuning.rs` `with_part_numbers`): the first leaf to
  declare a key prints the view's number, a later one its own declaration as the card's tuning moves it.
- **Locale and catalog come in as arguments.** The catalog is the engine's registered one, with the
  definitions a view carries (`PlayerView.defs`) consulted next.
- **The oracle.** `data/glossary.json`, `power-words.json` and `short-forms.json` are the tables the web
  held in `glossary.ts`, `inPlay.ts` and `shortText.ts`; the web's `rules.test.ts` still holds the glossary
  to `spec/06-keywords/`, and `src/face/power.rs` holds the powers to the engine's own table.

## `src/log/`: the game log's lines

What `apps/web/src/game/Log.tsx` decided before it moved here (#3108): turning the events a player's view gives
into readable lines, so a client draws what this returns and writes no line. The rule it keeps (CLAUDE.md rule
7, R97): a line is built from the event's payload and the public board the view carries, so a card the viewer
may not read is never named. `drawn`, `addedToHand` and `shuffledIn` carry a `defId` for the animation layer
and read "drew a card"; the sentinel `hidden` is "a card" or "a hidden card" and opens nothing; an id is never
printed; `cardResolved`, `cardAnnounced`, `manaSpent`, `translated` and `hookResolving` have no line.
A `damage`, `damageAbsorbed`, `healed`, `destroyed` or `summoned` line ends with its event's `via` keyword, the glossary's term
with its tooltip (R2783001); a `summoned` by Reborn reads "came back"; the view drops `via` with a hidden card (R97).

| Call | Takes | Answers |
| --- | --- | --- |
| `view` | a `PlayerView`, `locale`, and `battlegrounds` where the board is a Battlegrounds fight's, whose lines are in that mode's words (R10317001, `fights.rs`) | `lines`: one entry for each event of `view.events`, in order, a `LogLine` or `null` where the log leaves the event out |
| `gap` | `locale` | `line`: what a history says where a window shares no event with the one before (R745) |

```json
{ "call": "view", "locale": "zh-CN", "view": { "...": "the PlayerView" } }
{ "answer": "lines", "lines": [ { "event": "cardPlayed", "text": { "full": "对手打出了…，花费2", "spans": [ … ] }, "card": { "defId": "core-032", "radiant": false, "instanceId": "c7" } }, null ] }
```

- **A line** is `LogLine { event, text, card }`. `event` is the event's type (`gap` for the gap line), what a client
  keys a line's look on; `text` is `RichText` as a face's text is, `full` the sentence and `spans` the same words
  as `Span`s: `text`, and a `keyword` (with its glossary entry in the reader's words) where a line is about one
  (`keywordGranted`); `card` is the `NamedCard` the line opens, if it names one the viewer may read: what a
  client resolves to the card's face for the hover and the sheet (`FaceCall::Named`, or `live` for a card the
  view lists). A line opens at most one card, the one its event is chiefly about (the target of a hit, the attacker of an
  attack).
- **The window's own names.** A unit that has left the board is still named from the public events of the same
  window (`public_names`), and a spell's aim from the announce of the same play (`announced_aims`, paired by
  the play's place in the window). A history that keeps a line after its event leaves the window is the
  client's: it keeps the `LogLine`s it was handed, and the face of the definition without the instance (R745).
- **Final words.** Every sentence is an English key `data/zh-CN.json` translates, beside the face model's;
  a card is named in the reader's language (R711000) or in Chinese where the view flags it (R1301), a fusion
  by the card it is still (R9157000: `face/fused.rs`, as its face is); a list is
  joined as the reader's language joins one; the engine's own sentences a line quotes (a modifier's label, a
  quest's words, a Call to Chaos effect) are translated by the same dictionary, which holds the matching keys
  of the web's, since a finished sentence from the engine matches the key its values were filled into. The web's
  UI strings stay in `apps/web/src/i18n/`, and `tests/log.rs` holds each sentence of this module to its
  entry.
- **Shared with the web.** `data/chaos-names.json` is the table of the Call to Chaos cards' effects that the
  web's reel and banner (`fx/chaos.ts`) read too, so the log and the reel say an effect alike. The sentences
  of a finished game's result, a coin's or die's words and a mark's name are written here for the log and
  again in the web, where the result panel, the roll panel and the mark badges still write them (`Result.tsx`,
  `fx/rolls.ts`, `cards/marks.ts`).

## `src/host/`: the match host

The decisions a match host makes, as one pure state machine (#3101). A host is whatever carries a match:
the server's actor (`crates/server/src/actor/match_actor.rs`), a practice session, a Roblox server script.
It owns sockets or RemoteEvents, timers, a store and the bots' moves; this module decides the rest.

```
step(host, event, now) -> (host, outputs)
```

`DuelHost` is the state: serializable JSON with the `GameState` inside it, so it is the checkpoint a host
that restarts resumes from. `DuelEvent` is what the host feeds it, `DuelOutput` what it carries out, in
order. Nothing in the machine reads a clock, draws from the OS or does I/O.

| Event | What it is |
| --- | --- |
| `arm` | the host is up (new, or made from a checkpoint): clocks brought up to date, a game already over ended, the opening driven |
| `connected`, `attached`, `hello` | a socket arrives (R744: the account has now been here); its greeting, the fresh full view (§9.5); a hello from a socket already attached |
| `left`, `disconnected` | a socket is gone (its aim and hover end); the grace begins and the opponent is told (§9.5) |
| `action`, `emote` | an action for a seat, by home seat or engine seat; an emote a card may hear (MD-D29, R1127) |
| `logged` | the log took (or refused) the row `append` asked for |
| `timerFired` | a timer the machine set came due, with its key and id |
| `aim`, `hover` | the account's aim (R738) or choice hover (R2739001), or its end |
| `decided` | a bot's move (a `BotChoice`), as `decide` asked for it |
| `emotesMuted` | the two accounts block each other: no persona answers a person's emote from now on (R1351000) |
| `resultRecorded`, `rematchOffered`, `rematchSent` | the result `record` asked for is written; a person offered a rematch (a bot may meet it); a bot's offer has been made |
| `stop` | the host is going away |

| Output | What the host does |
| --- | --- |
| `send` | a message for the account that began in `home`: a seat's `view` (only that seat's `view_for` with its clock, its own legal actions and the forecast of its attacks, R3477000, CLAUDE.md rule 7), `clock`, `promptForYou`, `promptForOpponent`, `aim`, `choiceHover` |
| `timer` | `set` (key, id, at) or `cancel` a timer; a firing comes back as `timerFired` with the same key and id, and a stale one does nothing |
| `persistClocks`, `append` | write the clocks (§9.5), or the row of an action (row before state, §9.3) and feed `logged` |
| `answer` | what an action's sender is told (`ack`, `illegal`, `matchOver`, `panicked`, `notRecorded`) |
| `decide` | decide a move for the AI or ladder bot at a seat: one separate, deadline-bounded step (`DuelHost::job` makes what to run, `bots::decide` is what it runs), answered by `decided` |
| `botEmote` | a bot's persona sends an emote: the host sends it as a person's (hand, rate gate, relay, telemetry) and feeds `emote` if it let it through (R645, R1127) |
| `record`, `voided`, `ceilingDraw` | the game's end with what the store must record (outcome, turns, which account each seat is credited to, the boards, the final hash); R679's void; R1253000's ceiling draw |
| `offerRematch`, `letGo` | a bot makes a rematch offer (R639000); the host forgets the match (R776000) |
| `presenceChanged` | a bot's post-game linger ended: tell each seat its rematch status again (R3213000) |
| `greeting`, `applied`, `seatsSwapped`, `changed`, `pushed`, `refused`, `panicked`, `note` | markers the host may use: where its own frames go in a greeting, what telemetry reads, the abuse guard's refusal count, a panic to report, a log line |

What the machine decides:

- **The clocks** (`clock.rs`): the turn clock, a non-active holder's prompt clock, fresh for each prompt
  (R4848000), the mulligan clock both seats share, the disconnect grace, the ceiling and a question
  sequence's clock (R79, R265, R268, R147, R744, R1563006), and the retry of a clock whose action the log did
  not take (R776000). `expiry`: a clock that runs out is a server action under a `srv-` nonce (R270), so
  `(seed, log)` still folds; a mulligan expiry times out each seat still owing, in seat order.
- **The flow of a change**: the order every view, prompt and clock goes out in, the `prompt` frames a
  change in who owes an answer sends (§10.6, R266), a Glitch's swap and the grace that moves with it
  (R677), the end of the game (R679, R1253000) and what a game with a bot does after it (R639000).
- **Who is here** (R744, R147, R1452): a bot's seat is never away; an account that has never attached is
  away from the first attach; a rebuilt host reads no stored grace deadline back, so each gets a fresh window
  (R9584000).
- **The relays** (`relay.rs`): an aim reaches the opponent at most once per `AIM_RELAY_INTERVAL_MS`,
  coalesced, and only when every end of it is something the receiver may see (R738, R97, R177); a choice
  hover the same (R2739001).
- **A ladder bot** (`bot.rs`, `crates/shared/src/bots/`, #3103): a `BotSeat` in the setup (its strength, speed,
  persona and whether it is hidden). The machine asks the host for its move (`decide`), and the host answers
  with the AI's find (`decided`); the machine does the rest as timers and actions: the think time (R1452,
  R639000), the aim shown a beat before a targeted move and taken down after (R738), the persona's emotes
  and its replies (R645), the concession, draw offer and draw answer (R639000, R2660000, R2660001), the
  turn clock it lets run out now and then, what falls back when its move is refused (R188, R1452) and its
  stay for a rematch (R639000). **Hidden** (`BotSeat.hidden`, R3103000) is the one switch for all that exists
  only so that a bot passes for a person: the server turns it on; a host whose players see a bot labelled
  (a Roblox server) leaves it off, and the bot then plays as the practice AI does, at once and
  without chatter, concessions or rematches.
- **A bot token's seat** (`DuelSetup.automated`, #7859): a socket seat the host does not play. Against a
  person (a seat neither automated nor a ladder bot's) its actions are held `BOT_MIN_ACTION_GAP_MS` apart: one
  arriving inside the gap waits on a `botPace` timer and is then applied as any action is, another sent
  meanwhile is answered `paced`, and a resend of the held nonce is absorbed (R7859003). `paced(home)` and
  `held_nonce(home)` let the host route the held action's answer; with no person in the match nothing waits.

The rematch book (`rematch.rs`) is its own state, `RematchBook`, because an offer outlives the host that
played the match: stakes are a rematch or a double-or-nothing, only a ranked match spawns the second, a
match a bot token drove a seat of takes neither (`OfferFacts.automated_seat`, R8804000), an offer counts only inside the finished match's window (R2685000), two equal offers make one game, and the
pair's claim names no game: the host calls `made` once it exists with both seats in it, and `release`
however the create ends (R672, R5296000). A host that never calls `made` never tells anyone a rematch's
id, and one that calls neither keeps the entry for good. `next_seats` is the seats of the rematch (R1989000: they swap,
with each profile's deck, portrait, slots and lean; an All Random one deals fresh, in the format the finished match played, R6370000). The server keeps one
book per `App`; a host of one process may keep it beside its `DuelHost`. `post_game.rs` is what a seat's
open socket is told after the game instead of a poll (R3213000): `PostGameFrame`'s `rematch` (the seat's
`seen`, whether the opponent is here and the `RematchMode`) or `series` (the seat's `project_series`),
each with the host's frame version `v`.

Notes for a host:

- **One write at a time.** `append` is followed by `logged` before the next action; the machine answers
  `notRecorded` to an action fed while a row is awaited.
- **A host with a pinned catalog runs `step` inside it** (R388, R767000): the machine calls the engine as
  the engine is called.
- **Events that stand for one fact** (`connected`, `left`, `aim`, `hover`) may be fed the moment the host
  learns it; the others are the host's turns, one at a time, in order. A host with a queue (the server's
  actor) feeds the rest from it; one without sends `connected` and `attached` together.
- **`applied.before`** is the state the action was made on, for a host in the same process (telemetry); it
  is not serialized.

### The boundary

`jackioh-wasm-core`'s `host(call)` takes one `HostCall` as JSON and answers one `HostAnswer`:

```json
{ "call": "stepDuel", "host": { "...": "the DuelHost" }, "event": { "event": "timerFired", "key": { "kind": "turn" }, "id": 4 }, "now": 1700000000000 }
{ "answer": "stepped", "host": { "...": "the next DuelHost" }, "outputs": [ { "output": "send", "home": "p1", "message": { "message": "clock", "now": 1700000000000, "clocks": { "...": "" } } } ] }
```

The calls are `newDuel`, `stepDuel`, `duelView`, `duelPresence`, `newDuos`, `stepDuos`, `duosSeatView`,
`checkOffer`, `rematchWindow`, `offer`, `seen`, `release`, `made`, `sweep` and the `again*` ones; `boundary::apply` is the one function behind it, and `tests/boundary.rs`
holds it to the functions it names. The practice session's calls ride the same
export (below).

The AI's search is a function of its own, `host::boundary::decide`: a `DecideCall` (the `DuelHost` and the
`DecideRequest` a `decide` output made) in, the `BotChoice` to feed back as `decided` out, with the
`should_stop` and `wrap_up` callbacks beside it. No `jackioh-wasm-core` body or wasm binding wraps it (#7929 removed the body nothing called); the server runs the
same search through `DuelHost::job` and `DecideJob::run` in its bot seat (`spawn_bot`). A host with a clock makes
the hard stop of the request's `deadlineMs` and the search ends there with its best line, its beam wrapped up
at `AI_WRAP_UP_SHARE` of the time so that the reply and the other worlds still run (R3498000: `bots::decide`,
`DecideJob::run` and `boundary::decide` take the wrap-up beside the hard stop); with no clock (no `should_stop`)
the search ends at the strength's budget.

### Daily games (`src/host/daily.rs`, `src/notify.rs`; #3727, SPEC §9.13)

A daily game's clock beside the live one: days per move, no timers, nothing held between requests. The
server stores a `DailyClock` with each game (`daily_games.clock`) and calls these on every read and move:

- `daily_holders(state)`: who has the move. Nobody once the game is over; else each seat still owing its
  mulligan (R3727002); else the player an open prompt waits on (R3727001); else the other player while the
  active player's draw offer stands (R3727006); else the active player.
- `daily_sync(clock, state, now)`: the clock after a step. A holder that goes on holding the same move (the
  same seat, and the mulligan or the same turn: `move_key`) keeps its hold; a new one gets the whole
  `per_move_days` from `now`, so unused time never carries over. KY's Competition's questions are prompts
  inside one move and arm no window of their own (R3727003).
- `daily_expired(clock, now)`: the holder whose deadline has come, the earliest first and a tie in seat
  order; its host logs `disconnectExpired` for it (R3727000).
- `daily_allows`, `daily_legal`: a seat holding no move may only concede, R3727006's offerer among them, so
  nobody but the holder appends to the log; `is_daily_time` checks a
  time per move against `DAILY_TIME_PER_MOVE_DAYS`; `daily_board` is the public summary a list shows.

`notify::decide_notify(input, now)` is what to send one account: an email and a push when a game started
waiting on it since that channel last went, or a deadline came within `DAILY_REMINDER_HOURS` since then; an
email only with the setting on, an address, and `DAILY_EMAIL_MIN_GAP_HOURS` since the last; a push only to an
account with a device; nothing when no game waits. Its `games` are every game waiting, the least time left
first, which one email lists. Only the server calls either today (a client reads the holds from
`GET /api/daily/games/:matchId`), so no `jackioh-wasm-core` body binds them yet.

### Battlegrounds (`src/host/battlegrounds.rs`)

The live lobby's host (`crates/server/src/battlegrounds/actor.rs`, R9256000, R9256001): `BgHost::step(event, now)
-> outputs`. It holds no `BgState`: the server steps the lobby and feeds it `BgFacts` (round, phase, pace, each seat's
alive, bot and ready, the longest fight's steps) in `stepped`, and it decides when a phase ends, when the bots
act, whose grace ran out and who plays a seat. Its timers are `bgPhase`, `bgGrace` and `bgBots`, and its numbers
`BG_PLAYBACK_LEAD_MS`, `BG_PLAYBACK_ATTACK_MS`, `BG_BOT_INTERVAL_MS` and `BG_TAKEOVER_STRENGTH`; the phases'
lengths are the run crate's. After every output but `timer` and `clock` the server answers `stepped`. The same file holds
the socket's frames (`BgClientMessage`, `BgServerMessage`, R9256004, a spectator's among them, R9939000) and a custom lobby as its route answers it (`BgLobbyView`, R9258000), which are generated for the client; the
machine is not, since no browser runs a lobby.

`src/battlegrounds_loadout.rs` is `src/loadout.rs`'s rule for a lobby, which has no deck and up to eight seats:
`cards_to_freeze` (every card of the content, by the card its picks are held under, `look_of`; R9962000),
`shown_in_view` and `shown_in_fight` (the cards a frame shows as somebody's; never the other side's Traps) and
`picks_due` (which of their picks a socket is owed; R9962001). It takes the caller's `sent` set and draws nothing.
`tests/battlegrounds_loadout.rs` holds it. Only the server calls it.

### Duos co-op (`src/host/duos.rs`, `src/host/again.rs`)

The co-op host (`crates/server/src/duos/actor.rs`, fullsend SPEC S4 to S6, B35 to B40) is the twin of the
1v1 one under the same shapes: `step_duos(host, event, now) -> (host, outputs)` over a serializable
`DuosHost` holding the `DuosState` of two duels and four seats (a1 and a2 are people, b1 and b2 the AI's, or
two more people in a 2v2: `DuosSetup.team_b`, `DuosTeamB`, R3731002; its per-seat arrays are by `slot`).
`DuosHostEvent` (`arm`, `connected` / `attached` / `hello` / `left` / `disconnected`, `action`, `logged`,
`timerFired`, `decided`, `rowChecked`, `stop`) and `DuosHostOutput` (`send`, `timer`, `append`, `answer`,
`greeting`, `refused`, `panicked`, `pushed`, `decide`, `record`, `ceilingDraw`, `checkRow`, `letGo`, `note`)
read like the 1v1 machine's, and its timers are the `duos*` `TimerKey`s. What it decides:

- **The clocks** (S6, B2, B38): the one mulligan clock over the four mulligans (§13.2, R268), the round
  clock of a round with a person in it (every round of a 2v2), a prompt clock for a prompt a person holds outside its own round,
  each person's disconnect grace (R744) and the hard ceiling (R1047000) with its retry (R776000). An expiry
  hands seats to the AI and logs nothing itself: a lapsed mulligan keeps the hand, a lapsed round answers
  the prompts and ends the turn of each round seat, a lapsed prompt answers that prompt alone.
- **Who plays a seat** (B36 to B38): the AI team's b1 and b2 always; a person's seat, on either team, past its grace (until the person is
  back, no loss by disconnect) or in the mode an expiry forced. The pause before every AI action
  (`DUOS_AI_STEP_DELAY_MS`), whether the move needs the AI's search at all (a mulligan kept whole or a
  turn simply ended does not), the move it falls back on and R188's forbidden ones, a refused move
  deciding again, a pass (or an end of turn once its seat's hand has changed) decided on a state the game
  has since moved past deciding again too (R4813000), an unwritten one retried after `BOT_WRITE_RETRY_MS`
  (or the match let go if its row is gone: `checkRow`, `rowChecked`).
- **The flow of a change** (B35, B40): the order of every view and clock, the result recorded once with every
  clock gone, a server action's panic ending the match as a ceiling draw (R1253000).

The host keeps its sockets, its store, its abuse guards, the pings (B39), its watchers (R2881000) and the
search itself (`decide`, answered by `decided`: one separate, deadline-bounded step).

`AgainBook` is the co-op Play again's rendezvous state (R2092000, R1398000): an offer counts only inside the
finished match's window, the offer that completes the pair makes the game, one that lands mid-create waits
on it (the claim is a number, and the host keeps the wake-up under it), and a failed create gives the claim
back. The boundary's `HostCall` carries the Duos host (`newDuos`, `stepDuos`, `duosSeatView`) and the book
(`againWindow`, `againClaim`, `againSeen`, `againRelease`, `againMade`).

### The practice session (#3099)

`host/practice/` is practice as a mode of the host machine: a game against the AI seat, with practice's own
setup and rules (SPEC §9.9, §9.10), in place of the web's practice core and the server's copy of it. The
web's practice worker (`apps/web/src/practice/driver.ts`) runs it through `crates/wasm`, the server checks a
claim by stepping it natively over the claimed game (`check_claim`): one body for both. It rides `host(call)` as `{ "call": "practice", "op": … }` (a
`PracticeCall`, answered as `{ "answer": "practice", "reply": … }`), so no export is added.

```
PracticeHost::start(config, catalog, kept, now) -> (host, outputs)       PracticeHost::resume(config, save, build, kept, now)
step(host, event, now) -> (host, outputs)
```

| Event | What it is |
| --- | --- |
| `act` | the human's action, minted `h<n>` and sent from the seat the human plays now (R677) |
| `aiTurn` | the host's pacing says the AI's turn: the machine answers `decide` if the AI owes a move, else just the snapshot |
| `decided` | the AI's move as the host decided it, with the cursor of the AI's stream (`"{seed}:ai"`); a move R188 forbids, or the engine refuses, falls back on `endTurn` first |
| `timerFired` | R1563006: a timer the machine set came due (its key and id); the human's question sequence ran out, so the question still open is answered Stop (R1184001) as the human's action, `h<n>`. A timer taken back or replaced does nothing |
| `fold` | an action of a game already played, under its own nonce and seat: a save resumed (R668), a claim checked (R2560000) |
| `replays`, `claim`, `runReport`, `debug` | kept games are listed and opened only once the game is over (R768); the finished game's claim (R1303000); a run fight's report (DR14); the raw game, dev builds only |
| `undo`, `reset`, `puzzleReport` | R8355001: a puzzle's position folded again without its last accepted action (R9269002: without the last two, when the last was a Submit that solved it), or with none (either reopens a finished puzzle); R8355002: a finished puzzle's verdict and its log |

| Output | What the host does |
| --- | --- |
| `began` | the game is on: the seat the AI plays |
| `snapshot` | what the page is told (CLAUDE.md rule 7): `view_for` and the legal actions of the human's seat, whether the AI owes a move, the engine's last refusal, the last board of a finished game (R508), the kept game's number (R768000), the combat forecast of the human's attacks (R3100000, R3477000), and for a puzzle whether its log holds an action to take back (`canRewind`, R8355001) |
| `timer` | R1563006: set or take back a timer, as the 1v1 machine's (`TimerCommand`); the one practice sets is the window of the human's question sequence (Meditative+ #20 KY's Competition), read from the match clock's own rule (`MatchClock::sync_sequence`): `KY_COMPETITION_SECONDS` from the sequence's first question, kept over the questions after it, cleared when none is open or the game ends. Practice keeps no turn clock |
| `lethal` | R2102000: ask the lethal check for that seat under `PRACTICE_LETHAL_HINT_CLOCK_MS`; when it says yes, the snapshot says `lethal`. A host without the check leaves it out |
| `decide` | the AI owes a move: search for it under `PRACTICE_AI_CLOCK_MS` (the node budget stays the real bound, R2560000) on `ai.seat`, from `rng_seed` at `rng_cursor`, and feed `decided`: one separate, deadline-bounded step |
| `save` | R668: write the save of a free game in progress, or clear it (a lesson, a finished game); a run fight leaves it as it was |
| `keep` | R768: append a finished free game (or R5125000's Assault fight) to the kept ones, keep the newest `keep` of them (`PRACTICE_REPLAYS_KEPT`) |
| `finished`, `voided` | the game's end with what a store must record: the human's result, turns, the human's actions (for the economy's XP, R1302004), the AI's moves, the board the human takes (R508), the final hash; or R679's void, which records nothing |
| `claim`, `runReport`, `debug`, `failed` | the answers to the events of those names, and the reason an event was refused (nothing changed) |
| `puzzleReport` | R8355002: the judge's `Verdict` on a finished puzzle's log (`jackioh_run::puzzle::judge`), and the log, which the page sends to the server (R8360001) |

R8355000: a config with `puzzle` builds the puzzle's game from its position under the puzzle's catalog version
(R767000; `catalog` names it, and each step and `snapshot_now` runs under it), never dealt; the solver is the
position's active player. It has no AI seat (no `decide`, `aiTurn` and `decided` refused: a Survive puzzle's enemy
turn plays inside Submit) and writes no `save`, `keep` or `lethal`. R9269002: a snapshot of an open puzzle holds
`submits` once the judge says Submit would solve it as it stands, and the page submits it.

What the machine decides: how the game is dealt (`deal.rs`: the human's deck, a list or the random deck dealt
on `"{seed}:human-deck"` leaning as asked and counted dealt, R433, R1373, R924000; the AI's on
`"{seed}:ai-deck"`; the tier's handicap on the AI's seat alone, R180; a lesson's decks under
`TUTORIAL_HUMAN` and `AI_TUTORIAL`, R290, R1705005; a run fight's setup, R2706000, and an Infinite Assault
fight's, R4582000, the enemy's deck marks at the AI's seat; the human's last board,
R508; a sandbox, R923000), the nonces (`h<n>`, `a<n>`, each counting only accepted actions, so a refused
action spends nothing and the log folds exactly: R187, R433, R508), the seat each action is sent from, what
the AI may never take (R188, R923000), the snapshot, the save and its resume, the kept game and its number,
the game's end and the claim. What stays the host's: the store the saves and kept games go to, the AI's
search and the lethal check under their clocks (the pure crates read none), the pacing of the AI's turn, the
public card data, and the web's own content a config names, which the host puts in the config before the
machine reads it: a preset's cards (`PracticeDeckChoice::Preset { cards }`) and a lesson's decks
(`PracticeConfig::lesson_deal`).

`replays.rs` holds the kept games, which are stateless calls over what the host read from its store
(`list_replays`, `page_replay`): which fold on this build (R767000), the `ReplayOpen` a first page answers with
(the host keeps it for the next page), and the seat the human played at each step (R677). `claim.rs` is the
server's check: `check_claim(config, catalog, claimed, log)` starts the machine on the setup its seed was
issued for, feeds each logged action as `fold`, and answers `ClaimRefusal` (`DoesNotFold`, `NotFinished`,
`Voided`, `ResultMismatch`) or what the game recorded; it re-runs no AI move (R2560000). The server maps its
stored `PracticeSetup` to a `PracticeConfig` (`economy::practice::config_of`) and keeps its refusals
as its store counts them.

## `src/loadout.rs`: the loadout rule

What a seat wears when its match starts, and what a seat's loadout lets a receiver see of a player's deck, without a
decklist leaking (SPEC §10.8; R1834002, R1834003, R3013002). The server calls these functions natively and keeps the
store (`crates/server/src/loadout.rs` reads a seat's picks off the ledger, the settings row and the proficiency rows, and
builds the records below).

| Function | Answers | Rulings |
| --- | --- | --- |
| `SeatPicks::freeze(&self, deck, deck_cards)` | the seat's `Loadout` as its match starts: `freeze_loadout` over the shipped registry, and the stamps its cards wear (`freeze_stamps`) | R1834002, R3013002 |
| `SeatPicks::draw(self, seed, seat)` | the same picks with one of the account's owned favorites (`AccountPicks::favorites`) as its hero, playmat, backdrop and card back, each drawn from the match seed on a stream of its own; a kind's list counts only while the account's pick is in it | R10043000 |
| `freeze_loadout(registry, owned, account, deck, card_picks, deck_cards)` | each deck slot, card pick, full art and augment resolved to a registry id of its kind that the account owns where it is worn, the kind's default otherwise; a card listed only where it differs from the seat | R1834002, R1655000, R1953001, R2655000, R2715000, R2725000, R2949000 |
| `freeze_stamps(stamps, deck_cards)`, `worn_stamps(rows)` | the stamps the cards of a deck wear, one per card; the stamps a proficiency row's level unlocked | R3013002, R3013001 |
| `AccountPicks::of_settings(settings)` | the account's picks, from the text values of its `cosmetics` and `emotes` groups and its Full-art switch (`AccountSettings`); the freeze keeps the hand of emotes on `Loadout::emotes` when the account owns it all | R633, R1834002, R10041000 |
| `Loadout::defaults()` | what a seat wears when nothing is frozen for it: every kind's default | R1834002 |
| `dealt_cards(&state)` | every card the decks dealt, by instance id: its seat and the card it was dealt as; a card minted after the deal (R943) is left out | R1834003 |
| `shown_defs(&view, &dealt)` | the `(seat, card)` pairs a view shows: each card in it dealt from that seat's deck and still shown as dealt, wherever it is now; a face-down card, the other hand, a library, the events and the prompts show none | R1834003 |
| `cards_due(&shown, &loadouts, &mut sent)` | the `SeatCards` entries newly due a receiver (a card's picks, and its stamp), by seat, the pairs then marked in `sent`; a pair whose card wears nothing of its own is marked and sends nothing | R1834003, R3013002 |

- **The types are what the store and the frames carry.** `Loadout`, `SeatLoadout`, `SeatCards`, `CardPicks`,
  `FullArtPick` and `CardStamp` are what `matches.loadouts` stores and the `loadouts` and `cardLoadouts` frames send,
  so changing a field, a rename or a `skip_serializing_if` is a store and wire change. `CardStamp.stamp` and
  `CardProficiency`'s counts keep the `i64` of their stored shape (README's integers).
- **Rows in, records out.** `SeatPicks` (the ledger's cosmetics, the account's picks, its cards' own picks and its
  stamps), `AccountSettings` (the settings row's two groups, as plain text and a switch) and `CardProficiency` are the
  records a host builds from its store; nothing here reads a row, a settings group or a bot's row. A ladder bot's seat
  is a `SeatPicks` too, read off its own row (R1834005), so it freezes through the same function a person's does.
- **The registry is the shipped one.** `SeatPicks::freeze` and `Loadout::defaults` read `cosmetics::registry()`;
  `freeze_loadout` takes one, for a caller with another. There is no draw in a freeze: it is a function of its records,
  and a caller with a match seed calls `SeatPicks::draw` before it.
- **The caller owns the state.** The deal is read once when a match begins; a receiver's `sent` set lives with
  the receiver, and `cards_due` marks it. Over the boundary it is an argument and part of the answer.
- **Only the deal counts.** A card counts for the deck that dealt it, not for the seat that owns it now, and only
  while it shows as what was dealt (R1834003's rejected alternative): `shown_defs` and `dealt_cards` are the two
  halves of that, so a host calls both from here and restates neither.

### The boundary

`loadout::apply` takes one `LoadoutCall` and answers one `LoadoutAnswer`, here as their JSON:

```json
{ "call": "dealtCards", "state": { "...": "the game's state at its start" } }
{ "call": "shownDefs", "view": { "...": "a PlayerView" }, "dealt": { "<instance id>": ["p1", "core-001"] } }
{ "call": "cardsDue", "shown": [["p1", "core-001"]], "loadouts": [{ "...": "p1's Loadout" }, { "...": "p2's" }], "sent": [] }
{ "call": "freezeSeat", "picks": { "owned": { "cards": [], "account": [] }, "stamps": [] }, "deck": { "table": "table-felt" }, "deckCards": ["core-001"] }
{ "dealt": { "<instance id>": ["p1", "core-001"] } }
{ "shown": [["p1", "core-001"]] }
{ "due": { "cards": [{ "seat": "p1", "cards": [], "stamps": [] }], "sent": [["p1", "core-001"]] } }
{ "frozen": { "seat": { "...": "the six slots" }, "cards": [], "stamps": [] } }
```

The other calls are `defaultLoadout` (answered `frozen`), `accountPicks` (`{ "settings": { "cosmetics": { "foil": "foil-prism" }, "fullArt": false } }`,
answered `account`) and `wornStamps` (`{ "rows": [ … ] }`, answered `stamps`). `tests/loadout.rs` holds the
visibility calls to the functions they name, and `tests/loadout_freeze.rs` the freezing's. No `jackioh-wasm-core` body binds it since #7929, which removed the one nothing in the browser called; a host that needs it adds the body back as the host contract's item 1 says.

## `src/ranked/`: the ranked ladder

The ranked ladder's rules (SPEC §9.12, R603 to R612), from `crates/server/src/ranked/` and the deciding half of
`crates/server/src/api/ranked.rs` (#3105). The server keeps the store, the leaderboards' queries and the timers; it
reads the standings, calls these natively and writes what they return. A Roblox host keeps the same records in an
OrderedDataStore and a MemoryStore and calls the same code through `ranked::apply` (its boundary, below).

| Module | Holds | Rulings |
| --- | --- | --- |
| `glicko2` | the hidden rating: `glicko2_period`, `rate_game_scored`, `widen_for_promotions`, Glickman's steps in his order | R603, R1843004, R1560000 |
| `ladder` | the visible ladder: `place_of`, `percentile_of`, `target_ladder`, `pip_delta`, `apply_ranked_game`, `jlorious_order`, `visible_rank`, `peak_badge` and the shapes `SeasonRank`, `Standing`, `VisibleRank`, `PeakBadge`, `Ladder` | R605 to R608, R2778000 |
| `season` | `season_id_of`, `plan_season` (which season a build plays in, from the seasons that exist and the time), `soft_reset` | R609 |
| `game` | `decide(&RateGameInput) -> RatedDecision`: one rated game, as data; `rated_sides` and `decide_among`, for a ladder read in part | R603 to R611, R640000, R672, R1560000, R1843004, R3074001 |
| `board` | `SeasonStanding`, `RatingRecord`, `sort_key`: the leaderboard's integer | R608, R612, R1436, R3074001 |
| `battlegrounds` | ranked Battlegrounds, on ratings of its own: `rate_lobby` (what each place does), `form_lobby` and `company` (who starts together), `choose_bots` (who fills the seats left), `choose_career` (which bots play a game of their own) | R9257000 to R9257002 |
| `battlegrounds_stats` | what its games add up to: `stats_patch` (which patch one counts in), `BgTally` and its rates, what of them is public and when (`publish`, `publish_due`), `best_heroes`, and the two answers a client reads, `BgStatsView` and `BgMyStatsView` | R9259003, R9259004 |

- **`decide`** takes `ratings, result, season, now_ms` as one `RateGameInput`: the ladder's standings (every
  season row with its rating), the two sides (their rating going in, a bot's last-rated AI generation), the winner and the
  reason (R1843004), the stake (R672), the season, the ladder, `strict` (the server's `DEV_STRICT`, R3074001) and `now_ms`.
  It returns a `RatedDecision`: each side's rating and visible rank before and after, the season rows to write, the
  bystanders' Jlorious peaks, the people who may be owed the Jlorious card back, and the rating records. It reads no
  store, clock or environment, and its floating point is the server's own to the bit (same functions, same order of
  operations): ratings are stored.
- **`decide_among`** is `decide` for a host that does not read the whole ladder (#9579): `standings` holds both sides'
  rows and every row from `jlorious_floor()` up, and a `PlacedCounts` per side says how that side's new rating
  (`rated_sides`) compares to the placed rows left out. It answers as `decide` does over the whole ladder.
- **The season's dates come in.** `plan_season(seasons, patch_version, now_ms)` names the season and when it starts;
  the first season of all resets nothing, every later one soft-resets each ladder's rated players (`soft_reset`) in
  the transaction that creates it. Seasons are the only thing that ages a rating: there is no separate decay, only
  the deviation widening R609 adds at a reset and R1560000 adds for an AI promotion.
- **The sort key** (`board.rs`) is one integer on each rating record that a store sorts as it is. It is `0` for a
  player not on the board (unplaced, a hand-set rating on a strict server, or a banned account),
  `SORT_KEY_GRAPE_BASE` plus the ladder position for a Grape player (it rises with the position, so across tiers),
  and `SORT_KEY_JLORIOUS_BASE` plus the rating in fixed point (`SORT_KEY_RATING_BITS` fractional bits) for a Jlorious
  player: so descending order is the public leaderboard's, Jlorious by rating and then Mythic Grape down to Rotten by
  position, equal keys by profile id (R1436). It stays under `2^51`, so a Luau number holds it exactly. The two orders part only between two Jlorious
  ratings closer than `2^-36` (about `1.5e-11` of a point), which the key ties and the board tells apart.
  `tests/board.rs` holds the key's order to the leaderboard's on ladders of hundreds, and the server's
  `tests/api/ranked.rs` holds it to its real `GET /api/leaderboard`. Whether a record is Jlorious depends on the others'
  ratings, so a game that brings a player into Jlorious or pushes one out also returns that player's record, with the
  key that moved: `RatedDecision::records` is what to write to the board, and any record it leaves out keeps its key.
- **The server's types.** `Season`, `SeasonStanding`, `RatedReason`, `RankedSideInput`, `PeakWrite` and the ladder's
  shapes are stored or sent (`seasons`, `season_ranks`, `rated_games`, the `/api/ranked` and `/api/leaderboard` bodies),
  so changing a field, a rename or a `skip_serializing_if` is a store or wire change. `crates/server/src/lib.rs`
  re-exports the module as `ranked`, so `crate::ranked::ladder::…` names these still.

### The boundary

`ranked::apply` takes one `RankedCall` and answers one `RankedAnswer`, here as their JSON:

```json
{ "call": "rateGame", "game": { "standings": [], "sides": [ … ], "winnerSide": 0, "reason": "hero-death", "season": { … }, "ladder": "constructed", "nowMs": 1700000000000 } }
{ "call": "planSeason", "patchVersion": "v0.3.1", "seasons": [ … ], "nowMs": 1700000000000 }
{ "game": { "sides": [ … ], "ranks": [ … ], "peaks": [], "jlorious": [], "records": [ … ] } }
{ "season": { "plan": "new", "season": { … }, "first": false } }
```

The calls are `rateGame`, `planSeason`, `softReset`, `visibleRank`, `peakBadge` and `jloriousOrder`; the answers are `game`,
`season`, `reset`, `rank`, `badge` and `jlorious`. `tests/ranked_game.rs` holds `apply` to the functions it names.
No `jackioh-wasm-core` body binds it since #7929, which removed the one nothing in the browser called; a host that needs it adds the body back as the host contract's item 1 says.

## `src/bots/`: the ladder bots

What a ladder bot decides, over plain records the host read from its store (#3103). At its seat the bot is
the machine's (above); these are the modules the machine and the queue are made of.

| Module | Holds | Rulings |
| --- | --- | --- |
| `decide` | the move the AI finds at the bot's strength (`decide_styled` after a skill roll), the concession and draw habits of a hidden bot, the aim of a targeted move | R1452, R639000, R747000, R2214000, R2660000, R2660001, R738 |
| `think` | the think time a person-paced bot waits (R1442's fits and hand-set priors), and the cap on a decision | R1452, R639000 |
| `signals` | a bot's habits at the end of a game: concede, offer and answer draws, idle a turn, linger for a rematch | R639000, R2660000, R2660001 |
| `persona` | its emotes: rolls, caps and the rate limit, as data the machine keeps (`EmotePersona` takes its draws as an argument); the practice page's too, with the stream it rolls on (`PersonaStream`) | R645, R1344, R5269000 |
| `aim` | the arrow a person's client would show | R738 |
| `pick` | its sealed picks in a Conquest series | R641000 |
| `fallback` | the empty-queue pairing: a ticket's fallback time, which bot it pairs with (a visitor's the easiest, `choose_easiest_bot`), two bots' kickoff | R1453, R641000, R1555000, R10418001 |
| `pool` | the pool's size, who retires, returns and grinds, a new bot, its decks and trio | R1454, R750000, R1555000, R3049002 |
| `names` | a new bot's username shapes and word lists; what a name may be is the host's (`draw_username`'s `accepts`) | R1454 |
| `cosmetics` | the loadout it wears: which cosmetics people own widely and long enough for a bot to hold (`eligible`), its wardrobe from the pool's seed (`draw_wardrobe`) at the share of people of its account age that own each (`fit_for`), its account's picks, each deck's slots and its cards' own picks (`draw_account`, `draw_slots`, `draw_card_picks`), and what a refresh changes of all that (`redraw`) | R1834005, R2755000 |

- **Records, not rows.** `BotRecord` (a bot, its wardrobe among it), `TicketRecord` and `RatedGameRecord` are what the pairing and the pool
  read; the server implements them for its store rows (`BotRecord` through `bot_record_of_fields!`, as `BotFacts` does), and `BotFacts`, `TicketFacts` and `GameFacts` are
  the same as plain JSON for a host with no row type of its own (a Roblox script, the boundary).
- **Hidden is the one switch** (`BotSeat.hidden`). The fallback time (R1453: a ticket waits 15 to 40 s so that a
  pairing does not come the moment it is queued) is part of it: `fallback_due_keyed(key, ticket, now, hidden)`
  has every ticket due at once when the bots are not hidden. The key is the host's secret.
- **Every draw is a stream of the match's or the pool's seed**, apart from the match rng, so none reaches
  a state, the log or a replay hash; the think time, the idle roll and the rematch plan are drawn by the
  machine from the seed it was made with.
- **Cosmetics** (R1834005): `redraw(seed, &bot, fits, registry, &eligible, now) -> Option<BotDraw>` is what a pool
  refresh asks of a bot, over a `BotRecord` and the `eligible` holdings (`eligible(registry, &owners, now)`, from the
  host's count of who owns what, `CosmeticOwners`); the `BotDraw` it answers is the bot's `BotCosmetics` (its wardrobe,
  account picks, cards' picks, the time drawn and the seed of its first draw: what `bots.cosmetics` stores) and, when a
  deck was dealt without slots, the decks and trio with them. Every roll is a stream of the pool's seed
  (`Rng::new("{seed}:cosmetics:…", 0)`), so one seed draws one wardrobe, and the time is an argument. The fits are
  `BOT_COSMETIC_FITS` and the prior `BOT_COSMETIC_PRIOR` (`config.rs`), which the boundary reads as compiled in.

### The boundary

`jackioh-wasm-core`'s `bots(call)` takes one `BotCall` and answers one `BotAnswer`. The calls are `poolTarget`,
`planPool`, `planGrind`, `newBot`, `botTargetStrength`, `drawDecks`, `drawTrio`, `fallbackSeconds`, `fallbackDue`,
`hourOf`, `chooseBot`, `chooseBotPair`, `botMatches`, `botMatchGapPassed`, `pickDueAt`, `pickIsDue`, `pickSlot`,
`botPick`, `eligibleCosmetics` (answered `holdings`) and `redrawCosmetics` (answered `dressed`), and the practice
page's persona (R5269000): `dealPersona`, then `personaEvents`, `personaPlayerEmote` and `personaTurnLong`, each
answered `persona` (the `PersonaStream` to hand back on the next call, and the emotes it sends); `bots::boundary::apply` is the one function behind it, and `tests/bots_boundary.rs` holds it to
the functions it names (`tests/bots_persona.rs` the persona's). The deals read the catalog the module registered, a cosmetics call the shipped registry
and fits, and a new bot's username is the host's to give. `drawDecks` and `drawTrio` take the win-rate table
the random decks lean on as `winRates`, which the server hands as its snapshot of its cached card stats;
omitted, they lean on nothing (R3049002).

## `src/cosmetics.rs` and `cosmetics.json`: the registry

Every cosmetic a player can pick (SPEC §14.2, R1295000), compiled in (`include_str!("../cosmetics.json")`):
`Cosmetic`, its kinds and rarities, the registry's check (`problems`, `parse`, `registry`, `shipped`), the
offers a version or augment makes (`offered`, R2725001), ownership (`owns`, `row_owns`, `check_pick`; a card's default look, `is_default_look` and `default_look`, every account's there and offered nowhere there, R3343000) and the
lists a pack may drop (`pack_cosmetics`, `global_cosmetics`, `cosmetic_pack_cosmetics`). A cosmetic's offer is
judged against the shipped catalog (`shipped_defs`, `jackioh_cards::catalog_json`). The rows an account owns
(`CardCosmetic`, `OwnedCosmetics`, `FullArtPick`) are here because the registry's rules read them. The server's
`cosmetics` module re-exports all of it, and `crates/server/tests/export_cosmetics.rs` writes the registry into
`apps/web/src/wire/generated/cosmetics.ts`.
The same test writes `apps/web/src/wire/generated/levelPicks.json`, what `level_of_pick`, `levels_below` and
`worn_level` answer for a fixed set of picks (R3015005); the client's `versions.test.ts` holds its copies of them to
every row.

## `src/economy/`: the collection economy

What a pack opening grants, how pity and the token bars move, and what a set-track level pays (SPEC §14.3 to
§14.7), over plain records. The server's store code reads the records, calls the decision and writes the
outcome (`crates/server/src/economy/grants.rs`); a Roblox script would write the same outcome to DataStores.

| Decision | Records in | Outcome |
| --- | --- | --- |
| `open_card_pack(&PackRecords, &PackInputs, seed, now_ms)` | the packs of the kind held, the account's copies of each card, its cosmetics and its counters | the slots, the pity after, what both bars did, the `grants` in the order to write them and the `log` every row's `ref` carries (R1301003, R1339002); `EconomyRefusal` for no pack held or a pool of no card |
| `open_cosmetic_pack(&PackRecords, &CosmeticPackInputs, seed, now_ms)` | the same | the slots, the Chase Shard bar before and after (R1306002), both bars, the `grants` and the `log` (R1306003) |
| `bars::fill_bar(kind, &AccountCounters)` | a dev account's counters | the writes of a fill (R1310003), all `Cause::Dev` |
| `track_rewards::reward_for_level(level)` | a level | what reaching it pays (R1302) |

- **The inputs are what the roll draws from, not what the store holds:** the pool in catalog order
  (`roll::pack_pool` over a `CardDefs`), the cosmetics registry and the catalog version, which the log keeps so
  an opening replays however the live catalog or registry has moved (R1301003). A call across the boundary that
  leaves them out gets the compiled-in ones.
- **Every draw is the roll's, in the order its docs state (R1339002):** `Rng::new(seed, 0)`, the slot tiers first
  (pity adds none), then slot by slot the card's, the global roll's, the cosmetic tier's and the pick's. A replayed
  opening grants the same.
- **`LedgerGrant`s are the writes:** an inventory change (the pack spent first, a token paid), the cards unlocked
  (the copies each adds and the quantity then held), a cosmetic now owned, a counter's change (never a zero one).
  Each carries its `Cause` (`PackOpen`, `TokenBar`, `Dev`), which the store's ledger reason names. A store refuses
  a grant its holding cannot take and writes nothing more.
- **`roll`, `cosmetic_pack`, `tiers`, `math`** are the rolls themselves (tiered rolls, the dupe chain, pity and the
  level curve), moved from `crates/server/src/economy/` with their tests; `bars` is the token bars (R1305000,
  R1953000, R2728000).
- **`shop`** (#10042) is what the Shop sells by name: `price_of`, the one gate on what may be sold (R10042001),
  `featured_at`, the featured section at a time, and `BUNDLES` with `quote`, what a hero bundle costs an account
  (R10042002). `cosmetic_pack::kind_odds` is a slot's chance of a hero, an emote, a picture and a frame (R10042000).

### The boundary

`economy::boundary::apply` takes one `EconomyCall` and answers one `EconomyAnswer`, here as their JSON:

```json
{ "call": "openCardPack", "records": { "held": 1, "owned": {}, "cosmetics": { "cards": [], "account": [] },
  "counters": { "pity": { "epic": 0, "legendary": 0, "mythic": 0 }, "cardBar": 0, "cosmeticBar": 0,
  "cosmeticCycle": 0, "chaseShard": 0 } }, "pack": "global", "seed": "…", "now": 1700000000000 }
{ "opened": { "pack": "global", "slots": [ … ], "pity": { … }, "bars": { … }, "grants": [ … ], "log": { … }, "at": 1700000000000 } }
{ "refused": { "reason": "no_pack_held", "message": "no unopened pack of that kind" } }
```

The calls are `openCardPack`, `openCosmeticPack`, `fillBar` and `levelReward`; the answers are `opened`,
`cosmeticOpened`, `filled`, `reward` and `refused`. No `jackioh-wasm-core` body binds it since #7929, which removed the one nothing in the browser called; a host that needs it adds the body back as the host contract's item 1 says.

The rest of #3104 (what a finished game counts toward a quest, the daily Jlore cap's partial pay, and the quest
pool as data) moves in its second part.

## `src/cosmetics.rs` and `cosmetics.json`: the registry

Every cosmetic a player can pick (SPEC §14.2, R1295000), compiled in (`include_str!("../cosmetics.json")`):
`Cosmetic`, its kinds and rarities, the registry's check (`problems`, `parse`, `registry`, `shipped`), the
offers a version or augment makes (`offered`, R2725001), ownership (`owns`, `row_owns`, `check_pick`; a card's default look, `is_default_look` and `default_look`, every account's there and offered nowhere there, R3343000) and the
lists a pack may drop (`pack_cosmetics`, `global_cosmetics`, `cosmetic_pack_cosmetics`). A cosmetic's offer is
judged against the shipped catalog (`shipped_defs`, `jackioh_cards::catalog_json`). The rows an account owns
(`CardCosmetic`, `OwnedCosmetics`, `FullArtPick`) are here because the registry's rules read them. The server's
`cosmetics` module re-exports all of it, and `crates/server/tests/export_cosmetics.rs` writes the registry into
`apps/web/src/wire/generated/cosmetics.ts`.
The same test writes `apps/web/src/wire/generated/levelPicks.json`, what `level_of_pick`, `levels_below` and
`worn_level` answer for a fixed set of picks (R3015005); the client's `versions.test.ts` holds its copies of them to
every row.

## `src/economy/`: the collection economy

What a pack opening grants, how pity and the token bars move, and what a set-track level pays (SPEC §14.3 to
§14.7), over plain records. The server's store code reads the records, calls the decision and writes the
outcome (`crates/server/src/economy/grants.rs`); a Roblox script would write the same outcome to DataStores.

| Decision | Records in | Outcome |
| --- | --- | --- |
| `open_card_pack(&PackRecords, &PackInputs, seed, now_ms)` | the packs of the kind held, the account's copies of each card, its cosmetics and its counters | the slots, the pity after, what both bars did, the `grants` in the order to write them and the `log` every row's `ref` carries (R1301003, R1339002); `EconomyRefusal` for no pack held or a pool of no card |
| `open_cosmetic_pack(&PackRecords, &CosmeticPackInputs, seed, now_ms)` | the same | the slots, the Chase Shard bar before and after (R1306002), both bars, the `grants` and the `log` (R1306003) |
| `bars::fill_bar(kind, &AccountCounters)` | a dev account's counters | the writes of a fill (R1310003), all `Cause::Dev` |
| `track_rewards::reward_for_level(level)` | a level | what reaching it pays (R1302) |
| `rewards::pay_game(&GameRecords, &GameSummary, seed)` | what the account was paid today (R1483000), its tracks and its quests | the game's Jlore held to the daily cap, its XP on every active track and the levels it reaches, the quests due as it ends, each quest's progress and what a completion pays: the `grants` in the order to write them and the `GameEconomy` a client animates (R1302006, R1304001); a bot's side pays nothing (R1454) |
| `rewards::visitor_game_mode(mode, reason, turns)` | nothing | the mode a person's game against a visitor pays at: an unranked game as practice, or `None` when it was left early and pays nothing (R10640000) |
| `rewards::pay_xp(&[SetTrack], xp, cause, reference)`, `starting_rewards(&[SetTrack])`, `complete_quest(&QuestBook, &[SetTrack], id, cause, reference, at)` | tracks (and quests) | the grants of an XP payout (the unlock of one older track, R1302003), of a new account's first level (R1310000), of a dev completion of a held quest |
| `fleet::pay_fleet(&FleetTrack, &FleetPlay, won, reference)`, `fleet_play(seat, defs)`, `fleet_view(&FleetTrack)` | the account's Fleet track and the XP its games paid it today; a seat's `SeatSummary` | the Fleet XP a recorded game pays, held to `FLEET_TRACK_XP_DAILY_MAX`, and one cosmetic for each level it reaches (`LedgerGrant::Fleet`, `LedgerGrant::FleetReward`); what the seat did that counts; the track as `GET /api/tracks` answers it (R3335001). `pay_game` pays it for a ladder, unranked or Conquest game alone (`counts_fleet`) |
| `quests::top_up_book(&QuestBook, seed, now)`, `replace_quest(&QuestBook, removed_today, id, seed, now)`, `give_quest(&QuestBook, seed, now)` | the account's quests, the day's replaces | the quests that fell due (R1304000), a held quest swapped for another (R2210000), a dev give; each arrival's draw is the engine's `Rng` over the host's seed and its `ref` logs `seed:<seed>:<cursor>` |

- **The inputs are what the roll draws from, not what the store holds:** the pool in catalog order
  (`roll::pack_pool` over a `CardDefs`), the cosmetics registry and the catalog version, which the log keeps so
  an opening replays however the live catalog or registry has moved (R1301003). A call across the boundary that
  leaves them out gets the compiled-in ones.
- **Every draw is the roll's, in the order its docs state (R1339002):** `Rng::new(seed, 0)`, the slot tiers first
  (pity adds none), then slot by slot the card's, the global roll's, the cosmetic tier's and the pick's. A replayed
  opening grants the same.
- **`LedgerGrant`s are the writes:** an inventory change (the pack spent first, a token paid), the cards unlocked
  (the copies each adds and the quantity then held), a cosmetic now owned, a counter's change (never a zero one),
  Jlore to the wallet, XP and levels to a set track, a quest's change (an arrival is dated when it fell due) and
  the date the next quest falls due. Each carries its `Cause` (`PackOpen`, `TokenBar`, `Dev`, `Game`, `Quest`,
  `Track`), which the store's ledger reason names, and a `reference` when its row's `ref` is not the outcome's. A
  store refuses a grant its holding cannot take and writes nothing more.
- **A payout reads the tracks it moves.** `pay_game` applies each grant to its own copy of the tracks as the store
  will, so a quest's XP lands on the tracks the game's XP already moved, and the answer's `TrackGain`s are read off
  the tracks before and after the whole payout. `quests.json` is the quest pool, compiled in like `cosmetics.json`.
- **`roll`, `cosmetic_pack`, `tiers`, `math`** are the rolls themselves (tiered rolls, the dupe chain, pity and the
  level curve), moved from `crates/server/src/economy/` with their tests; `bars` is the token bars (R1305000,
  R1953000, R2728000).
- **`shop`** (#10042) is what the Shop sells by name: `price_of`, the one gate on what may be sold (R10042001),
  `featured_at`, the featured section at a time, and `BUNDLES` with `quote`, what a hero bundle costs an account
  (R10042002). `cosmetic_pack::kind_odds` is a slot's chance of a hero, an emote, a picture and a frame (R10042000).

### The boundary

`economy::boundary::apply` takes one `EconomyCall` and answers one `EconomyAnswer`, here as their JSON:

```json
{ "call": "openCardPack", "records": { "held": 1, "owned": {}, "cosmetics": { "cards": [], "account": [] },
  "counters": { "pity": { "epic": 0, "legendary": 0, "mythic": 0 }, "cardBar": 0, "cosmeticBar": 0,
  "cosmeticCycle": 0, "chaseShard": 0 } }, "pack": "global", "seed": "…", "now": 1700000000000 }
{ "opened": { "pack": "global", "slots": [ … ], "pity": { … }, "bars": { … }, "grants": [ … ], "log": { … }, "at": 1700000000000 } }
{ "refused": { "reason": "no_pack_held", "message": "no unopened pack of that kind" } }
```

The calls are `openCardPack`, `openCosmeticPack`, `fillBar`, `levelReward`, `payGame`, `payXp`,
`startingRewards`, `topUpQuests`, `replaceQuest`, `giveQuest` and `completeQuest`; the answers are `opened`,
`cosmeticOpened`, `filled`, `reward`, `paid`, `granted` (the writes, in order), `toppedUp` and `refused`. No `jackioh-wasm-core` body binds it since #7929, which removed the one nothing in the browser called; a host that needs it adds the body back as the host contract's item 1 says.

## `src/deck.rs`

What a ticket, a room or a series freezes of a player's decks, and the seat a match starts from:
`DeckSlots` (R1834002), `FrozenDeck` (R642), `FrozenTrio` (R259) and `MatchSeat`. `absent_or_null`
(`src/lib.rs`) keeps a deck's absent, `null` and chosen portrait apart.

## `src/formats.rs`: the format a pair plays (R6368000, §9.9)

`formats_pair(a, b)` says whether two players' `FormatPick`s (the engine's: `all`, `random` or a format's
id) pair: `all` only with `all`, a format with the same format or with `random`, `random` with any format or
with `random`. `resolve_format(a, b, seed)` is the pick the pair plays, `None` when they do not pair: `all`
for two `all`s, else a format, two `random`s drawing one from `Format::ALL` on the seed's own
`{seed}:format` stream, so every replay draws the same. No `jackioh-wasm-core` body calls them yet: the part
that wires the client adds one as a variant (the host contract, item 1). Tests: `tests/formats.rs`.

## `src/bot_api.rs`: the Bot API's wire (SPEC §9.14, #7858)

`BotScope`, what a bot token may do (`account:read`, `decks:write`, `economy:write`, `play:ranked`,
`play:casual`, `play:arena`, each serialized as written), and the `BotApi*` answers of the server's `/api/bot/v1` routes. It decides nothing:
the server mints, checks and answers (`crates/server/src/bot_api/`), and these types fix the shape a bot's
author reads in `apps/web/src/wire/generated/`. Each is named `BotApi…`, apart from the ladder bots' `Bot*`;
`BotApiStanding` is the standing route's answer (R7860020); `BotApiQualifierMatch`, `BotApiQualifier`,
`BotApiArenaTicket` and `BotApiArenaRating` the qualifier's and the arena's (#7861), and `ArenaLeaderboard`
(entries of `ArenaLeaderboardEntry`) the public leaderboard's, which holds only a bot's name, its owner's
username and its rating (R7861009); `BotApiPeopleTicket`, `BotApiRank` and `BotBadge` the people's queues', a
token's ranked row and a token's badge on the leaderboard and a challenge (#7862).

## `src/bot_conduct.rs`: a bot token's conduct standing (SPEC §9.14, Conduct, #7860)

The pure judgement of a token's conduct, which the server feeds its own records and applies
(`crates/server/src/bot_api/conduct.rs`). `GameConduct` is one finished game of one token and `HourCounts` its
refusals and queue churn this hour; `readings(window, hour)` gives every signal's value against its limits
(`ConductReading`: a share in per mille compared in integers, or a hard limit's most allowed; R7860002 to
R7860010); `standing(window, hour, prior, strikes)` decides the next `BotStanding`, its strikes, a new
suspension's length and its reasons (R7860011 to R7860016), `lapse` ends a suspension (R7860012) and
`admits` says what each standing may play (R7860017). It takes no clock: the server stamps a suspension's end.
No signal reads a win or a loss (R7860016). Its numbers are `config.rs`'s `BOT_CONDUCT_*`, `BOT_*_PERMILLE`,
`BOT_WATCH_OF_LIMIT_PERMILLE`, `BOT_GAME_*_MAX`, `BOT_HOUR_*_MAX`, `BOT_SUSPENSION_BASE_MS`,
`BOT_BREACHES_TO_SUSPEND`, `BOT_STRIKES_TO_REVIEW`, `BOT_THROTTLE_CLEAN_GAMES` and
`BOT_THROTTLED_GAMES_PER_HOUR`, #7857's Conduct table's values where it names one. Tests: `tests/bot_conduct.rs`, the three
synthetic bots among them (R7860021). Probation holds until the token qualifies and admits only
`BotPlayMode::Qualifier` (R7861000).

## `src/bot_arena.rs`: the qualifier and the Bot Arena (SPEC §9.14, #7861)

The pure rules of the qualifier and the arena, which the server feeds its rows and applies
(`crates/server/src/bot_api/arena.rs`). `game_breached` and `qualifier_progress` judge a token's qualifier
window, newest first, against `BOT_QUALIFY_MIN_WINS` and `BOT_QUALIFY_GAMES` (R7861001, R7861002), and
`progress_at` is what a token at a standing reads of it, qualified once past probation (R9412001);
`cap_refusal` and `day_start` the account's caps (`BOT_ARENA_CONCURRENT_MAX`, `BOT_ARENA_GAMES_PER_DAY`,
R7861006); `linked` and `plan_arena` the pairing of open tickets and the house bot after `BOT_ARENA_WAIT_MS`
within `BOT_ARENA_PAIR_GAP` (R7861004, R7861005); `house_glicko`, `choose_house` and `rate_arena_game` the
arena ladder, a house bot fixed at its strength's seed rating and `BOT_ARENA_HOUSE_DEVIATION` (R7861007); and
`shown` a rating in whole points (R7861009). It takes no clock: every time is the caller's. Tests:
`tests/bot_arena.rs`.

## `src/bot_people.rs`: bots meeting people (SPEC §9.14, #7862)

The pure rules of a token's human-facing play, which the server feeds its rows and applies
(`crates/server/src/bot_api/people.rs`). `entry_refusal` is the entry bar (`BOT_HUMAN_QUEUE_MIN_ARENA_GAMES`,
`BOT_HUMAN_QUEUE_MIN_RATING`, R7862000); `PeopleTicket` and `may_meet` the pairing of the ranked and unranked
queues by queue, account, IP cluster, the `matchPlayerBots` opt-in (`MATCH_PLAYER_BOTS_GROUP`,
`MATCH_PLAYER_BOTS_KEY`; R7862001, R7862003) and whether a side is a visitor, who meets no token (R10418001); `best_finish` an account's best finish among its own row and its
tokens' (R7862006); `report_refusal` Report bot's rules (R7862007). `PeopleQueue` names a queue. Tests:
`tests/bot_people.rs`.

## `src/bot_play.rs`: the reference bot's choices (SPEC §9.14, The v1 surface; #7864)

What `cargo jackioh bot-play` (`crates/tools/src/bot_play.rs`) sends, from the `legal` frame and its seat's
`view` alone (R7864001): `choose` sends one of `legal`, never `NEVER_SENT`'s concession, draw offer or stalls,
in `PREFERENCE`'s order (a prompt's answer, the whole hand kept, plays, the hero first), and ends the turn past
`BOT_PLAY_TURN_ACTIONS_MAX` actions; `standing_move` waits out a standing that admits no game, and
`retry_after_ms` a 429 (`BOT_PLAY_RETRY_MS` without `retryAfterMs`). `ReferenceBot` is one match as the
program hears it: `hear` takes each server frame (the server sends an action's `view` and `legal` before its
`ack`, so the `ack` spends a list only when none came since the send) and `next_action` gives the one to send,
its nonce on it; `reconnected` drops the open list and the unanswered action for a new socket, keeping the
nonces. The server's end-to-end test plays arena games through the same machine. Tests:
`tests/bot_play.rs`.

## `src/puzzle/`: the Rush battle's opponent (SPEC §17.11, #8359)

What a rated Puzzle Rush battle decides without I/O. The server makes the opponent once, stores what it will do
and shows it as its clock passes. Pure: its streams are the engine's `Rng` on `{seed}:ghost` and `{seed}:ghost-name`.

| `ghost` | What | Rulings |
| --- | --- | --- |
| `ghost_timeline(seed, rating, puzzles, duration_ms, strikes)` | when it answers each `GhostPuzzle` and whether it solves it, to the deadline or its last strike | R8359000 |
| `ghost_solve_chance(rating, puzzle)` | the logistic its solves are rolled on | R8359000 |
| `ghost_name(seed, accepts)` | a name drawn as a ladder bot's is | R8359000 |
| `ghost_glicko(rating)`, `rate_battle(a, b, score_a)` | what it is rated as, and one battle's Glicko-2 game for both sides | R8359004 |

Its numbers are `config.rs`'s `GHOST_*`, tabled in SPEC §17.11. `tests/puzzle_ghost.rs` holds the model.

## Tests

`tests/series.rs` holds the series rules' tests, moved from `crates/server`'s API tests
unchanged, and `tests/boundary.rs` the JSON boundary; `tests/loadout.rs` holds the loadout visibility rule's, moved from
`crates/server/src/loadout.rs`, its JSON calls among them, over a game dealt from the shipped cards (the
`jackioh-cards` and `jackioh-ai` dependencies), and `tests/loadout_freeze.rs` the freezing's, on a registry of its own; `tests/face.rs` the face model: a face as the web's
tests held it, in both locales; `tests/log.rs` the game log: the web's `Log.test.tsx` cases, in both locales. The ladder bots': `tests/bots_decide.rs` (the decision and
the think time), `tests/bots_signals.rs`, `tests/bots_persona.rs`, `tests/bots_pick.rs`, `tests/bots_cosmetics.rs` (the draw of a bot's wardrobe and loadout, R1834005) and
`tests/bots_boundary.rs`, moved from the server's bot tests; the bot seat of the machine is in `tests/duel.rs`.
The economy's rolls carry their tests in their modules
(moved from `crates/server/src/economy/` and `crates/server/src/cosmetics.rs`), and `tests/economy.rs` holds the
decisions over records and their boundary. The host machine's: `tests/clock.rs` (the clock's
tests, moved from the server's actor tests on a simulated host), `tests/duel.rs` (the machine played on
the real catalog), `tests/rematch.rs` (the book), `tests/battlegrounds.rs` (the Battlegrounds host), `tests/duos.rs` and `tests/again.rs` (the co-op machine and its Play again
book) and `tests/host_boundary.rs`; `tests/host_fuzz.rs` plays both host machines on seeded random events (#4392: a clock
running out, a socket dropping and returning, a refused or taken log write, a resent or copied nonce, a restart rebuilt
from the written rows) and checks after every step that the log rebuilds the game, that it is well formed, that a stale
timer changes nothing, that a match ends once, that a restart holds the game and, on the 1v1 machine, that a silent
table moves on: a clock other than the ceiling stays armed, and stays so while a copy of the host plays on from there
with no seat acting (R4848000). `HOST_FUZZ_SEEDS` matches per machine run on every pull request and
the daily `daily_host_fuzz_sweep_duel_<k>` and `daily_host_fuzz_sweep_duos_<k>` split
`HOST_FUZZ_DAILY_SEEDS` between them; to rerun one failing seed, set
`REPRO = Some((Machine::Duel, <seed>))` (or `Duos`) in the file, as the failure's text says, and run `cargo test -p
jackioh-shared --features jackioh-engine/testkit --test shared host_soak::repro`. The files under `tests/` are
modules of the one binary `tests/shared.rs`; a new file is declared there, which `crates/scans/tests/acceptance.rs`
checks (#4610). The practice session's, `tests/practice.rs` (played on the real catalog with a `Session`
standing in for a host). The ranked ladder's: `tests/glicko2.rs`, `tests/ladder.rs` and `tests/season.rs` (moved from the server's API tests
with the maths), `tests/board.rs` (the sort key), `tests/ranked_game.rs` (`decide` and its JSON calls) and `tests/battlegrounds_ranked.rs`
(the lobbies, and whether ratings come out in order of strength over simulated seasons). The `ts` feature writes the types that cross to
`apps/web/src/wire/generated/`; commit any diff. `cargo test --workspace` writes them too (`jackioh-wasm-core`'s
dev-dependencies turn the feature on, #4426), so `ci.yml`'s V20 step fails a pull request that leaves one stale.

```
cargo test -p jackioh-shared --features jackioh-engine/testkit
cargo test -p jackioh-shared --features ts,jackioh-engine/testkit
cargo clippy -p jackioh-shared --all-targets --features jackioh-engine/testkit -- -D warnings
```
