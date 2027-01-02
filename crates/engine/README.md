# `jackioh-engine`

The rules (`spec/`), the wire types every layer shares and the deck validator, in one pure, seeded
crate. Everything else (the cards, the AI, the WASM bindings, the server, the tools) calls it; it
calls nothing of theirs. This file is the contract other crates rely on. When it and the spec
disagree, the spec wins and this file is the bug.

## Entry points

`src/lib.rs` re-exports every module whole, so `jackioh_engine::<name>` reaches any engine item.
What the other crates call:

| Function | Answers |
| --- | --- |
| `create_game(&CreateGameOptions) -> GameState` | a game at setup: seed, decks, and the optional catalog, handicaps (R180), last boards (R417), Glitch boards (R678), dealt seats (R433), the practice sandbox flag (R923000) and each seat's deck marks, cards dealt Radiant or Buffed (R2702000) |
| `create_recorded_game(&CreateGameOptions) -> GameState` | `create_game` for a game already made (a fold, a replay, a summary): a seat with no handicap holds the deck size the game was made under, so a game dealt 20-card decks before #1705 folds as it was played (R1705003) |
| `begin_game(&GameState) -> ReduceResult` | setup run (§2.1): the opening draws and the mulligan prompts |
| `reduce(&GameState, &Action) -> ReduceResult` | the next state and its events, or `error: Some(reason)` with the input state unchanged and no events |
| `reduce_watched(&GameState, &Action, &[PlayerId]) -> ReduceResult` | `reduce` for a host those seats' people watch: the same game, whose next `view_for` tells each the boards it passed through (R10440000) |
| `reduce_unpiloted(&GameState, &Action) -> ReduceResult` | `reduce` for a search's world (`crates/ai`): a turn the autopilot owes (R1183002) is left owed, not played; a game's turns never go through it |
| `legal_actions(&GameState, PlayerId) -> Vec<ActionBody>` | every action that player may send now |
| `legal_actions_truncated(&GameState, PlayerId) -> bool` | whether a bound cut that list (R8353002): an open prompt's answers at `MAX_PROMPT_ANSWERS`, a mulligan past `MAX_MULLIGAN_SUBSETS`, or a hand or graveyard play or an Activate whose combinations R90 cut; the puzzle solver reads it (§17.4) |
| `view_for(&GameState, PlayerId) -> PlayerView` | the only thing a client may see (§10.8); `view_for_with_clock` adds the server's clock (R79) |
| `seat_to_act(&GameState)` | the seat the game waits on first, for code that plays both seats (R265) |
| `hash_state`, `fold`, `canonical`, `fnv1a32_utf16` (`replay.rs`) | the state hash, and an action log folded back into a state |
| `replay_open`, `replay_page`, `replay_page_from_home` (`replay.rs`, R768) | a finished game checked, then any seat's view at any step, a page at a time; from a home seat, the page is the seat that account played and ends before a seat swap (R677) |
| `summarize_game` (`game_summary.rs`) | a finished game's record for the card statistics (R376), its dealt cards apart from its Created ones (R2089000); `SummaryReader` reads it a step at a time, as a test reads a `scenario()` |
| `last_board_for`, `seat_played_by`, `seats_swapped`, `mulligan_owed` | the facts the server and practice read at the edges of a game (R417, R677, R265) |
| `registered_catalog()` | the catalog `jackioh_cards::register_all()` installed |
| `combat_forecast(&GameState, PlayerId) -> CombatForecast` (`query.rs`, R3100000) | what each attack that player may declare would do (the damage after Armor and Divine Shield, the strike back, whether it kills, whether the attacker lives (both counting the state check's passes after the combat, R4379000; `attack_deaths` lists them), whether a shield breaks, a Cleave attack's splash on each neighbour and a Trample attack's overflow onto the hero, R4290000) and whether the attackers that reach the enemy hero finish it, projected from the board through the damage pipeline's own readers; the tutorial's coach names its attacks by it |
| `reborn_body_of(&GameState, &CardInstance) -> CardInstance` (`state_check.rs`, R4798000) | the card a Unit with its Reborn unspent would come back as were it destroyed now, read ahead as §4.5 step 4 makes it before placing it (its keeper's card, R2618000; a unit token's summoned X/X, R175); the AI prices a kill by it |
| `riders_of(&GameState, &CardInstance) -> Riders` (`afflictions.rs`, R5229000) | the riders a source's hits carry ("Damage also Burns N", "Damage dealt also Burns", "Damage also applies Toxic N", each N its declared number, R386); `Riders::after(dealt)` is the Burn and the Toxic one hit that dealt that adds to a target it left standing (§4.4 step 7, R3540002, R4783001). `ride_damage` applies it and the AI prices it |
| `stays_sick(&GameState, &CardInstance) -> bool` (`combat.rs`, R5237004, R5745000) | whether a Unit's own text keeps it summoning sick (`Script.stays_sick`; FvH #37 Old Grum until it is Reborn), the part of `is_sick` that outlasts the turn it entered; the AI reads it for its controller's next turn |
| `ignores_taunt(&GameState, &CardInstance) -> bool`, `carried_out_of_combat(&GameState, &CardInstance) -> bool` (`combat.rs`, R3560007, R5865963, R446) | whether an attacker Ignores Taunt, printed or given (`IGNORES_TAUNT_KEY`), and whether a Unit is carried, so neither attacks nor is attacked and binds no attacker with Taunt; §4.2's checks and the AI's Taunt walk both read them |
| `validator::*` | deck and trio checks (§9.4: D1–D4, T1–T3, L1–L6, R250–R253, R340), shared by the server and, through WASM, the client |
| `duos::*` (`duos_create`, `duos_begin`, `duos_reduce`, `duos_legal_actions`, `duos_seats_to_act`, `duos_view_for`, `duos_hash`, `duos_fold`, `duos_fold_from`) | a Duos game (§13): two 1v1 games side by side, below |
| `position::build_position(&GamePosition) -> Result<GameState, String>` (R8352000) | a game built in its main phase from a position (each side's zones, health, Armor and mana, the turn, the active player, the seed and the cursor), or why the position is refused; the testkit's scenarios build through the same module without the puzzle's bounds |
| `puzzle::build_puzzle_game(&GamePosition, PuzzleStop)` (R8352001) | that game as a puzzle (§17): it stops after the solver's end of turn (`AfterSubmit`) or after the enemy's turn played by a frozen policy (`AfterEnemyTurn`, `subsystems::puzzle_policy`, R8352002), and its views hide nothing (R8352003) |
| `skirmish::build_skirmish(&GamePosition)` | that game as a skirmish: one automatic combat, all of it turn 1, in which no hero dies, nothing draws, fresh Units attack at once, no card has a keyword of `SKIRMISH_LACKS` (R9944000) and every prompt is answered from the seed; `GameState.skirmish` marks it and no other game carries it. The caller drives it with `skirmish::{start_side, fighters_of, unit_targets, refresh_attacks, thaw, attack, launch_waiting, burn_side, cast}`, and what a mode adds to a fight with `skirmish::{act, death_again, summon_again, set_down, take_back}` (R9255000), each step one `applied` entry but `take_back`; `jackioh_run::battlegrounds::combat` is the driver |

`reduce` never panics on an illegal action. It takes no `rng`: the match rng is rebuilt from
`(state.seed, state.rng_cursor)` and the cursor written back, so `(seed, decks, log)` folds to the
same state anywhere.

## Where each rule lives

`reduce.rs`'s header maps every action to the module that owns it (`play_steps`, `combat`,
`subsystems::activate`, `prompts`, `setup`, `turn`). `legal_actions` and the reducer's refusals call
the same function for each rule, so a greyed-out button and a refusal cannot disagree (§9.3).

After every action the resolution loop runs (`triggers::settle`, §10.3): it dispatches the events,
drains `state.work`, runs the state check (`state_check.rs`) and pops the trigger queue until nothing
is left or a prompt stops it. A prompt ends the action (`state.pending`); the one exception is the
mulligan, both seats' prompts open at once in `state.mulligan` (R265–R268). Any sequence that can
pause parks what it still owes on `state.work` as plain-data `Resume` records, never closures, in the
order R113 sets (`state.work_cursor`). Read `work.rs`'s header before touching anything that can
open a prompt.

`loop_cap.rs` is the backstop behind every loop (§10.3, R3925000): each interaction (an action, a
timeout's answer, an autopilot or AI action, a turn the engine ends) counts its events on the sink's
`Frontier`, and at `RESOLUTION_EVENT_CAP` the loops that resolve it (`settle`, `dispatch_pending`, the
announce window, the state check's passes, `drain_work`) stop: the rest is dropped, `loopCapped` says so,
the dead are collected with their text off (`state_check::capped_check`) and card text stays off until
the next interaction. `STATE_CHECK_PASS_CAP` and `MAX_WORK_STEPS` sit past it as assertions.

The event stream also says why things happen, for the client's cues and never for a rule. A keyword
behind a `damage`, `damageAbsorbed`, `healed`, `destroyed` or `summoned` rides it as `via`, set where
the keyword applies: Cleave, Trample and First Strike as the hit's route (`DamageFlags.via`, never
serialized, from `combat.rs` and `damage.rs`'s Trample), Pierce and Lifesteal in `damage.rs`'s steps,
Poisonous's, Fragile's (R5236010) and First Strike's unanswered kill on the `destroyed` through `Frontier.death_via`, and
Reborn in `state_check.rs` (R2783001). `hook_marks.rs` emits `hookResolving` just before each first run
of a Cry, Death, turn hook, Whenever trigger or Activate (`prompts::run_resume`,
`state_check::run_death_pass`, `triggers::run_queued_trigger`), withheld from the trigger loop, and
`view_for` keeps it from a seat that could not read the card (R2783000); since R5189000 also of an
`onPlayHook`, a start-of-game and an enters-hand clause (`prompts::run_resume`, by name), an attack's
five hooks (`combat::run_engine_hook`) and a delayed effect (`turn::run_resume_for`), whose markers
take no room in the loop cap's count (`loop_cap::leave_uncounted`). `GameEvent::as_rules_read`
drops `via`, so neither moves a hash. `effects::gain_hero_armor` reports `armorGained`, withheld the
same way (R3857000), and so does `damage::spend_pool` each pool's soak, `damageNullified` (R5045000),
and `damage::wear_hero_armor` each wear of a hero's own Armor, `armorWorn` (R5183000).

Each event's cause (R8517000) rides beside it, never in it: `causes.rs` keeps a stack of frames in the
action's `Frontier.causes`, one opened wherever the fuzz monitor's run record opens a span (an
`EffectContext`, whose `Drop` closes it in every build; a hit a card deals with no list; each game step),
and stamps the events pushed since with the top frame's source and parent whenever a frame opens or
closes. The code that runs a list passes the event it answers (`HookOptions.parent`,
`HookResumableOptions.parent`, `ResumeOptions.parent`: a Cry's `cardPlayed`, a Death's `destroyed`, a
trigger's queuing event, an Activate's `activated`, a trap's `trapFired`); `causes::anchor_last` gives a
`trapFired` its own, and `causes::anchor_death` a `destroyed` the hit or the Destroy mark that doomed its
unit, a mark with the card that left it as the source; a forced attack's `attackDeclared` and a draw's fatigue
name the card whose list they run in (R8519005). `reduce` hands the list to `AppliedAction.causes`, `view_for`
redacts it into `PlayerView.causes` (R8517001), and the fuzz monitor's I34 holds it to the run record.
A dry run keeps none.

The boards along a long action (R10440000) ride the `Frontier` too: `reduce_watched(state, action, seats)` is
`reduce` for a host those seats' people watch, and `trail.rs` calls `view_for::board_at` for each after every effect,
state check, queued trigger and `cardResolved`. `GameState.trail` holds them until the next action, outside every JSON,
hash and comparison, and `view_for` sends them as `PlayerView.trail`, patches from the next step back.
`TRAIL_EFFECT_STEPS` caps the effects' steps, never a cast's or a turn's. A code path that emits an effect's events
outside those loops needs its own `trail::note`.

`GameState.searched` marks a world the AI's search stepped (`reduce_unpiloted`, `reduce_searching`; never
serialized): there the §10.7 scorer reads an even sample of the pool it ranks (`scorer::dry_runs_in`,
R9665000). `reduce` clears it, so a game and a replay try every card.

`GameState.judged` holds what the judge (`subsystems::judge`, R9991000) decided in the action in flight or the
last one, never serialized. A host logs `subsystems::recorded(action, &after)`, not the action it sent, so the
row keeps those verdicts (`Action.judged`) and a fold reads them back (R9991001); `recorded_duos` is the Duos one.
A card that asks the judge for something the game keeps asks through `judge::ask` or `ask_cards`, never
`judge::value` alone.

## Purity (CLAUDE.md rule 4)

No clock, no I/O, no environment, no threads, no OS randomness, no hash-ordered collection, no
mutable static. Two things hold it:

- `Cargo.toml` depends on `serde`, `serde_json`, `indexmap` and, behind the off-by-default `ts`
  feature, `ts-rs`, and nothing else. A crate it cannot name it cannot call.
- `clippy.toml` (the same file sits in `crates/cards`, `crates/ai`, `crates/run` and
  `crates/shared`, and `crates/scans/tests/acceptance.rs` holds the five byte for byte the same) bans `HashMap`, `HashSet`
  and `RandomState`; the clock (`Instant`, `SystemTime`); the disk (`File`, `OpenOptions`, `DirBuilder`,
  the `std::fs` functions and `Path`'s disk reads such as `exists` and `read_dir`); the environment and
  the command line; stdin, stdout and stderr; the network; processes (`Command`, `exit`, `abort`, `id`);
  threads (`Thread`, `Builder`, `spawn`, `scope`, `sleep`, `park`, …); and `Mutex`, `RwLock` and
  `RefCell`. Its header names what stays free. CI runs `cargo clippy --workspace --all-targets
  -- -D warnings`, so a use anywhere in the crate, tests included, fails the build; an `allow` is for
  test or build code and says why. The same acceptance file runs clippy over
  `crates/scans/tests/fixtures/purity.rs`, one use of each entry, so an entry that names nothing (which
  clippy only warns about) fails there.

Every random draw goes through `Rng` (`rng.rs`, seeded, its cursor in the state), in the same order
on every run. Every player choice is a `PendingChoice` in the state. The only statics are the
catalog and the script registry, each a `OnceLock` set once by `jackioh_cards::register_all()`, and the
registry holds one more for each card, filled with its script the first time anything reads it (R9647001):
a card file's `script()` is a pure function that reads neither the registry nor the catalog, so when it runs changes nothing
(with where the older shipped catalogs are found, `register_shipped`, R767000, where a card's past
versions are found, `register_past_versions`, R3538002, with each version's kept card lists, R5558000, and the card metrics
compiled beside the catalog, `register_card_metrics`, R1846000, the extra-turn cards the AI prices
among them, #3116, and the judge, `register_judge`, which `crates/ai` provides, R9991000); under the `testkit`
feature a thread-local override lets a test install fixture cards, the one allowed `RefCell`. One
more thread-local, `catalog.rs`'s `FOLDING`, names the shipped catalog a replay is folding under:
`with_shipped` sets it for that one call and puts the previous one back after it, a panic included,
so a fold of a game played on an older catalog version reads that version's cards (R767000). And
`catalog.rs`'s `POOL_HOLD` says whether the step in flight holds Legendary and Mythic cards out of
its random pools: `with_pool_hold` sets it from the game's handicaps for each `reduce`,
`reduce_unpiloted` and `begin_game`, and for the Pareto hint's dry runs, which `view_for` makes
outside any step (`pareto::pareto_hint_ids`, R1844001), and puts the previous one back after it, so
every pool a step or the hint builds reads its own game's hold without the state (R2201001). The hold
is a `PoolHold`, which also carries the game's format (`GameState.format`), so `query` and the other
random pools prefer the format's sets and fall back to every set when none fits (R6369000).

## What a state keeps for itself

Two fields of `GameState` are worked out from the rest of it, so they are never serialized, compared or copied (a
copy starts without them), and no rule may read a thing from them that it could not read from the cards:

- `texts` (`texts.rs`): a bit for each hook and flag the scripts of the game's cards declare and each event their
  triggers answer. `state.may_have(Feature::…)` is false only when no card of the game has that text, so a walk of
  the board for one is skipped. `features!` lists them by field name, so a hook or flag added to `Script` or
  `StaticFlags` fails the build until it is listed there too. `reduce` indexes a state on entry (`index_texts`), or a
  search's next step starts from the index its state kept (`carry_texts`), and every write that brings in a card
  notes it (`note_card_text`, `note_text`); a state without an index answers true. A debug build checks the index
  against the cards after every step, a release testkit build after every real move (`assert_texts_whole`).
- `views` (`views.rs`): the unit views (§10.4) of a state that stands still. `hold_still` turns them on for a state
  nobody will write to, as `reduce_searching` does for the AI, and `stir` drops them. A view is lent only for the
  very card the state holds, and a debug build works each out again and compares.

`AuraTable::new` asks every aura hook as it is built, `AuraTable::lazy` at the first read that needs it. The lists the
catalog's queries walk (`catalog.rs`'s `Lists`) are built once from the registered catalog and hold no game's data.

## Effects, reads and scripts

- `effects` is the whole vocabulary a card writes with (§10.9): one module per verb family, every
  verb a function returning an `Effect`. A hook is `Arc<dyn Fn(&mut EffectContext) -> Vec<Effect>>`,
  built with `hook(|ctx| …)`, and never writes the state itself (CLAUDE.md rule 5).
- `query.rs` (with `zones`, `layers`, `mana`, `numbers`, `params`) is the read half: the board facts
  a card reads instead of `GameState` fields. `crates/cards/README.md` lists them.
- `luck.rs` (R6554000) cancels Lucky against Unlucky on one card as either lands (`settle`, called by
  each write that adds one and by the state check's `settle_all`): a face printing both reads as their
  difference (`net_print`), and what came off the face is `Tuning.luckCancelled` (kept in every zone) or
  `CardInstance.givenLuckCancelled` (what a given keyword took, reset with it, R78); reads take it off once
  (`face_offsets`, `shown`).
- `ranks.rs` (R7771000–R7771006) is the Vainglorious rank system, on while a ranked Field Spell
  (`Script.ranks`, a `RankText`) stands: the state check draws each unranked card's natural rank in a hand,
  a graveyard or on the field (`settle_ranks`), and `rank_of` adds its shifts (`effects::shift_rank`) and,
  for a Unit, its controller's BOOSTs. Its rules hook in where each applies: the fight in
  `combat::resolve_combat`, the bonus table (`config::RANK_BONUSES`) on layer 5, in `unit_damage_cap`, in
  the damage pipeline's Allure, at the end of turn and in the state check, the memory in
  `play_choices::play_made_radiant` and `play_counts`. With none standing it draws and reads nothing.
- `recursion_log.rs` (R4589000–R4589004) is the Infinite Assault's one game history: the face-up plays
  (with their player-turn) and Unit deaths each side keeps once the game holds an Infinite Assault card,
  a Plagiarized one (R5237013) or a Call to Chaos whose table casts those (R7087000), read by the Recursion, Scraper (R4592000) and Commander (R4594005, R4594009) cards, and
  `returned_by_reborn`; `origin.rs` stamps a card's deck of origin under the same gate (R4592002);
  `Script.death_extra` and `Script.reborn_extra` are IA #118's Death-only and Reborn multipliers, and
  `reset_side_keeping_self` is IA #119's reset that leaves its own card standing.
- `effects/dead_copy.rs` (R8817000): `DeadCopy` is what a copy of a dead card is made of, read off its
  `destroyed`, its `DeathRecord` or the Unit before it died; its `summon_args`, `hand_args` and
  `shuffle_args` carry the X/X a token was summoned as. A card that brings back a dead Unit builds its
  copy with it, never from `defId` and `radiant` alone.
- `prelude` is what a card file names: `use jackioh_engine::prelude::*;`.
- `damage_rules.rs` is Vainglorious engine I's damage rules (issue #7772, E30), static flags read at §4.4's
  steps: the half-Health hold (`holdsAtHalf`, step 3, in `unit_damage_cap`, R7772000), the lane ward
  (`laneWard`, read by `firewall::units_immune_now`, R7772001), near-attack Armor (`nearAttackArmor`, step 2;
  `damage::project_strike` projects an attacker's strike with it, R7772002) and `TrampleOnto::Right`
  (R7772003), and the taker of its friends' damage (`takesFriendlyDamage`, step 4, R9663010, capped by R9966009; `damage::covered`
  forecasts it), with the reads `standing_named` and `no_enemy_unit_across` for a hero guard and
  `conditional_keywords`. `play_rules.rs` is its play rules (E31, E32): `pit_first_two_units`, a Field Trap's
  trigger over `second_unit_play` and `units_played_this_turn` (R7772004), and `StaticFlags.replaces_plays`,
  an aura form of C #23's step-3 replacement (`PlayReplacement`, R7772005).
- `subsystems/` holds the card-specific systems (fuse, rotation, scorer, the random policy
  `ai_policy`, the judge `judge` (R9991000), the `autopilot`, played by the judge's search, that `reduce` drives through a turn, R1183002, heroic
  power, combo index, Call to Chaos, quests, …), each tested through fixture scripts in
  `tests/rules/fixtures/`.
- `slumber.rs` is Dormant (§6.1, R1839000–R1839003), a status that keeps a card on the field and out
  of every rule's reach until it awakens: `zones::active_units_of` and `zones::acts_on_field` leave a
  Dormant card out, `restrictions::unaffected_by` passes it by for every effect, and
  `preview::lasting_text_off` turns its text off, so a new rule that reads Units, acting cards or
  lasting text through them gets Dormant right for nothing. Its identifiers say slumber and awaken,
  never dormant, which names a card beneath a Stack pile (`zones::dormant_units_of`, R13).
- `starship.rs` is the Starship (§6.1 Starship Piece and Starship, §6.2 When launched, §6.3 Launch,
  R1852000–R1852007): a piece that dies fuses a copy of itself into its owner's Dormant Starship at
  the death pass's end (`state_check`'s last step), summoning `DORMANT_STARSHIP_DEF_ID` first; a
  Dormant Starship's one ability is the engine's launch (`launch_decl`, priced by `launch_cost`), and
  its awakening, however it comes, is its launch (`slumber::awaken_card` calls `launch`). Its memory is
  `CardInstance.starship`, absent on every other card.
- `subsystems::quests` keeps every quest line: In Too Deep's tree (`Script.quests`, R404) and a staged
  quest's stages (`Script.stages`, R1854000), run on the same `memory.quest`, with the goals the
  Stinkyscape set's stages count (R1854002); the verbs that move a line or complete it are the
  effects' (`effects/quests.rs`: `complete_quests`, `complete_this_quest`, `open_stage`, `next_stage`,
  `hear_back`, and `end_quest_line`, which sends a spent Quest card to its graveyard, R4331000), and
  "steal your enemy's mana crystals" is `effects::steal_mana_crystals`: the victim's count
  `PlayerState.mana_crystals` moves inside §2.3's cap (R1854003), and the thief's gain is
  `PlayerState.stolen_mana_crystals`, on top of it (R4331001).
- `evolution.rs` is Evolve and Evolves (§6.2, §6.3, R1849001, R3536000–R3536005): the once-only
  `evolve_now` verb body, the settled state check's `evolve_standing`, the deck-marking
  `mark_library`, the `Evolved` event and the per-player `evolutions` count.
- `afflictions.rs` is Burn and Toxic (§6.3, R3540000–R3540005); the verbs are `effects/burn_toxic.rs`.
- `giga.rs` is a permanent's size (§3, §6.1): `Size` is one zone, a wide Unit's three (R5865215), a
  GIGA's four (R3546000–R3546004) or a wide GIGA's whole side (R9762000), with the zones each fills
  (`slots`, `fits`, `first_anchor`). `size_of` reads a card on the field, `entry_size` one about to
  enter; `covering` and `entry_anchor` read them off the state. Then where a card a Fuse kept on the
  field anchors as the fusion makes it GIGA (`grown_anchor`, R5359000), the every-lane reads
  (`lanes_of`, `occupant_at`, `adjacent_slots`, `lanes_meet`), and the room reads a script asks (`summon_lands_for`,
  `card_summon_lands`, `pool_summon_lands`, R5966000).
- `woozy.rs` is Woozy X (§6.1, R3548000–R3548001): the counter (`stamp_for`, `add_on_play`,
  `decay_at_turn_start`), the chance (`blur_chance`) and the owner's-view-only blur (`blur_for`,
  drawn from a seed stream, never the game's `Rng`). It was Tipsy until #5181 (R5181000): the state
  still stores the counter and the stamp as `tipsy`, the views send `tipsy` and `tipsyBlur`,
  `counterChanged` sends the kind `tipsy`, and the seed stream is keyed `:tipsy-blur`, so a game filed
  before the rename hashes, shows and blurs as it did; `Tipsy` reads as the keyword's kind.
  `warhero.rs` is the Warhero Token's game-wide
  worth (R3548002): `note_minted`, `worth_of` and the cleanup's `grow_at_cleanup`.
- `effects/activations.rs` is Refresh for Activates (§6.3, R3548003): `refresh_activates`
  (`refreshActivates`), `refresh_ability` and `is_refresh_ability`; infinite mana (R3548004) is
  `StaticFlags.infinite_mana`, `mana::has_infinite_mana` and `credit::can_pay`, which every refusal
  and listing reads.
- `geometry.rs` is board geometry (§3, R3554000–R3554004): the hole and slash reads (`in_hole`,
  `is_void`, `half_of_lane`, `half_of_card`, `lane_in_half`, `reaches`, `chain_members`,
  `line_cells`, and `casts_on_both_halves`, R5482004) and the turn steps (`exile_zone`, `swallow_standing`,
  `pull_at_turn_start`); the
  verbs are `effects/geometry.rs`: `open_black_hole` (`openBlackHole`, R3554000; its `capacity` a
  card's declared number, R3561000), `slash_board` (`slashBoard`, R3554002) with `ask_slash_lane`/`chosen_slash_lane` and `duplicate_across_halves`
  (`duplicateAcrossHalves`, R5482004, which marks `GameState.both_halves`), `line_damage_begin` and
  `line_damage_answered` (`lineTile`/`lineDamage`, R3554005), `chain_lightning` (`chainLightning`,
  R3554006) and `chain_units` (`chainUnits`, R3554007); the sweep (R3554008) is
  `StaticFlags.sweep_lane`/`sweep_adjacent` with `combat::sweep_weight` and `combat::sweep`, on the
  sweeper's own attacks alone (a strike back reads `combat::strike_back_multiplier_for`, R4156000), and the
  occupied summon (R3554009) is `SummonPlacement.exile_below`.
- S+ S22 (issue #3569, R3569000–R3569008) adds `GameState.radiant_world` (set by `effects/radiant.rs`'s
  `make_all_radiant`, kept true of every card by `radiate_world` at the settled state check, R3569000),
  the card scope's `CardZone::Graveyard` and `CardZone::Exile` (R3569001), the verb `fuse_board_into`
  (`effects/fuse.rs`, R3569002) and `lose_max_mana` (`effects/mana.rs`, R3569008). Every new field is
  absent until set, so old games hash the same.
- `countering.rs` is counters (§4.2, §6.3, R3550005): `counter_declared_attack` and
  `counter_activation`, read by `combat::declare_instead` and `activate::{activate_ability,
  run_owed_activation}`; `effects/combat.rs` is the forced attack `forced_attack` (`forcedAttack`,
  R3550000); `effects/delay.rs` is the kill deadline (R3550006): `kill_deadline` (`killDeadline`),
  `meet_kill_deadlines` and the deadline mark; `effects/secret_pick.rs` is the secret pick (R3550008):
  `secret_pick` and `keep_secret_pick`; `subsystems/board_history.rs` is the side snapshot and its
  restore (R3550007): `side_snapshot_of`, `snapshot_side` (`snapshotSide`) and
  `restore_side_snapshot` (`restoreSideSnapshot`).
- `hand_order.rs` is the hand neighbours (R3558001–R3558002): the `handAura` lends
  (`hand_aura_cost_delta`, `sync_hand_auras`) and the meeting pairs (`add_meet`, `meets_partner`,
  `meet_pairs`, the `meet` mark); `deck_cast.rs` is the cast from the deck (R3558007):
  `queue_deck_casts` and `run_deck_cast` behind the hidden `@deckCast` entry; the verbs are
  `effects/add_to_hand.rs` (`addMeetingPair`, `at`), `effects/fuse.rs` (`count`, `unfusedOnly`,
  `untilCost`), `effects/cast.rs` (`cast_new_times`), the catalog's `nameContains` and
  `StaticFlags.starts_at_bottom`. `fuseRandomInto`'s `asText` (R4440006, the Smoothies since issue
  #4440) gives the kept card the picks' fused text instead of fusing them in: `subsystems/fuse.rs`'s
  `mint_text_def` mints the fusion kept by no card, the card runs it through `subsystems/unit_text.rs`'s
  record, and `view_for.rs`'s `with_copies` shows it off the field as a copier's text. `simplest` on both
  random fuses (R5560000) keeps each pool to `catalog::simplest_level`'s cards after every other filter
  (`narrowed`).
- `effects/anomaly.rs` is Stinkyscape's Anomalies and Scanning Probes (R1855000–R1855003):
  `replace_board` exiles what its card reaches of its caster's side, lays a preset as summons into
  their named zones with their riders in memory, then fires each laid Unit's Cry under R452's random
  mode; its `boardReplaced` names the preset's `anomaly` code when it carries one (R3337000);
  `scan_for_anomaly` rolls the Probes' chance, the misses counted in `PlayerState.anomaly_misses`.
- `scripts::script_of(state, def_id)` finds a card's script; a fused card's is composed from its
  ingredients on lookup (`subsystems::fuse::compose_fused_scripts`), and a crafted card's (Meditative
  #17, R882) from its recipe (`subsystems::craft::compile_crafted_scripts`).
- `effects/turn_buff.rs` is "this turn" Attack and keywords (R4587000): `buff_this_turn`
  (`buffThisTurn`) writes `CardInstance.turn_buff`, which layer 4 reads only while its `turn` is now.
  It is absent until set, so old games hash the same. `grant_for_turns` (`grantForTurns`, R5237001)
  pushes a `CardInstance.timed_buffs` entry that holds until its caster has started `turns` more turns.
  `grant_combat_keywords_next_turn` (R9663032) pushes one with `through` set, which holds through the
  turn it names, not to its start.
- `hand_attack.rs` is a Unit's attack from the hand (Vainglorious+ #6, R9663030): `return_to_attack`
  (`effects/hand_attack.rs`) marks the card, `legal_actions` lists and the reducer takes its `attack`, and
  `attack_summon.rs` summons it once the combat has closed; `view_for` marks it `attacksFromHand`.
- `effects/stack_place.rs` asks for a backrow zone of either side for a Stack card (`ask_stack_zone`,
  `place_on_chosen_zone`, R9663034), and `effects/pile_move.rs` is an Activate that moves a card in its pile
  (`pile_move_decl`), whose way back the card above it holds (R9663035).
- The Felinors vs Humans keywords (§6.1, R5236000–R5236021, R5236031) are three more kinds,
  `KeywordKind::{Durability, Fragile, Unlucky}` (`Durability { n }` and `Unlucky { n }` numbered). Durability X
  is `subsystems/activate.rs`: `durability_left` (its X less `CardInstance.durability_spent`, which R78's
  reset takes off) and `spend_durability`, both in the prelude, the second once at each real use and
  reported as a `counterChanged` of kind `durability` (`CounterKind::Durability`); `why_ability_unusable`
  refuses at 0, the settled state check sends a non-Unit permanent at 0 to its graveyard, and
  `ActivationView.durabilityLeft` carries the count left (`0` once spent; absent without the keyword and on
  the engine's own abilities). Fragile is `damage.rs` step 7's target-side twin of Poisonous, Unlucky the
  negative half of `query::lucky_on`. The instance view lists all three among its keywords, Durability as
  its count left (R5236031).
- `effects/secret_grant.rs` is the secret grant (R5238001, FvH #46): `grant_keyword_secretly` grants the
  keyword to its target for real and writes `CardInstance.shownToOpponent` on the target and each decoy, which
  `view_for` adds to the unit view's keywords for the seat that does not control the card
  (`keywords_shown_to`) and the AI's redacted copy believes (`believe_secret_grants`), so that seat cannot tell
  which card holds it; the controller's view shows only the truth.
- A card that plays on either side (R5238002, FvH #42, `StaticFlags.plays_on_either_side`) names a zone of
  the other side with `ZoneChoice.player` (absent: the player's own side), and `legal_actions` lists both
  sides' open zones for it; any other card's play into another side is refused.
- `cardPlayed.fromHand` (`HandPlace { index, of }`, R5237005) is where in its hand a played card was as it
  left it, read by `query::played_leftmost` and `played_rightmost`. It is set only in a game holding a
  Felinors vs Humans card, or once one has kept a Float (`recursion_log::fvh_kept`, R7186000), and
  `as_rules_read` keeps it, so it moves no other game's hash.

The engine never depends on `jackioh-cards` (only its tests do). An engine test that needs a card's
behavior uses a test-only script in `tests/rules/fixtures/`, and the real card's test covers the
same case again.

## Reuse before you write

Look here before adding code; the smallest change in the right place beats a new helper.

- **Card scripts:** the prelude's read helpers and the `effects` verbs (`crates/cards/README.md`,
  section 1), and a card with the same keyword or trigger as a template.
- **Board facts:** `query.rs` here; **random pools:** `crates/cards/src/query.rs` (its README, section 3).
- **Tests:** the testkit's `scenario()` and its verbs (`src/testkit/scenario.rs`).
- **The web:** the generated types in `apps/web/src/wire/` and the typed functions over the WASM module
  in `apps/web/src/wasm/index.ts`, never a hand-written copy.
- **A verb or fact the engine lacks** goes into the engine with its own test (CLAUDE.md rule 5), not
  inline in one card.
- **A bug fix is the root cause:** grep every caller before you edit a shared function; one guard there
  beats one in each caller.
- **Never cut short:** the spec (a decision it does not make is a ruling with its test, rules 1 and 3),
  the tests the repo requires (rule 6 and a unit test for any branch you add), purity, determinism and
  hidden information (rules 4 and 7), and the trust boundaries (the server's API and match actor).

A corner cut on purpose says so in a comment where it is cut: what it does not cover, and what would
replace it.

## Duos (§13)

Duos is not a four-seat engine. `duos/` wraps two plain 1v1 `GameState`s, the duels, in a
`DuosState`: duel 0 is A1 (`PlayerId::P1`) against B1 (`P2`), duel 1 is A2 (`P1`) against B2 (`P2`),
each created with the seed `{seed}:duel{d}`. Every card already sees a 1v1 game, so no card script
knows about Duos. The wrapper adds exactly three things, and `duos_reduce` applies a `DuosAction` (a
seat, a nonce and a `DuosActionBody`) through them:

- **The round** (§13.3). A seat takes its duel's main-phase actions only while it is that duel's
  round seat and has not ended. A round seat's `endTurn` is held until the other duel's round seat has
  ended too; then `endTurn` is applied to duel 0, then duel 1, the game is judged once, and the next
  round opens. Those turn ends run under nonces in the wrapper's own namespace (`DUOS_NONCE_PREFIX`,
  `duos:`), which `duos_reduce` refuses on a seat's action, and a duel that has already applied one
  refuses it rather than taking a replay as the turn's end. A duel's players carry
  `auto_end_turn = Some(false)` and the wrapper applies R82 itself: a round seat left with nothing but
  `endTurn` in its duel and no pass it may make is ended for it. Draw offers, their answers and a
  duel's own `concede` are refused; `Concede` is the team's, offered and confirmed, one offer per team
  (`DuosState.concede_offer` is a `PerTeam`). A step that leaves both round seats ended, however the
  last one ended (its `endTurn`, an effect that ended its turn, R456, or R82), is judged only after
  both duels' turn ends (a duel an effect ended has had its own), so pools either one empties are
  judged together (§13.4).
- **The shared life** (§13.4). A duel side's `PlayerState.duos` (`DuosLife`: `pool`, `pool_cap`,
  `spent`, and `own_start`, the own HP it started on, absent at `DUOS_OWN_HEALTH`, R4831000) is absent
  outside Duos and skipped when absent, so a 1v1 state serializes, hashes and folds exactly as before
  and every golden trace and fuzz seed is unchanged. Every write to a hero's
  health (`damage.rs`'s deal, heal, lose and set, `effects/swap.rs`) goes through `duos_life.rs`
  (`hero_loses`, `hero_heals`, `hero_set`, `effective_life`), which without `duos` is exactly the 1v1
  arithmetic. After every step the wrapper copies each team's pool into the other duel.
- **Passing** (§13.5). `Pass { instance_id }` moves a hand card to the teammate's hand under a new id,
  owned and controlled by the teammate, for the team's `pass_cost`, up to `pass_cap` a round.

`duos_view_for(state, seat)` is the seat's own duel's `view_for`, the teammate's duel's `view_for`
from the teammate's seat, and both teams' life, with the enemy team's `ended` and `passes_left`
blanked (§13.6). `duos_fold` replays a `DuosReplayInput` (the create options and the log) to the
state and `duos_hash` live play reached, stopping at the first refused action. The wire types are
`wire/duos.rs` (`Team`, `DuosSeat`, `PerTeam`, `DuosTeamRules`, `DuosAction`, `DuosView`,
`DuosEvent`, …), exported to TypeScript like the others. Under the `testkit` feature, `duos::duos_scenario` begins a
Duos game from four decks with the mulligans kept and round 1 open.

## Jlore Jlards (§19)

A game of the mode is a plain 1v1 `GameState` with `GameState.jlards` in it (`CreateGameOptions.jlards`), reduced
by the same `reduce`. `src/jlards/` holds what is its own (its `mod.rs` lists the files) and the duel calls in:
`setup.rs` deals, `turn.rs` starts and ends a turn, `draw.rs` finds an empty library, `win_conditions.rs` counts
Valor. Without the field each of those is exactly the duel's step, and the field is skipped, so no other game's
hash moves. A purchase is `ActionBody::Buy`, and `jlards::shop::why_buy_refused` is the one check that
`legal_actions`, `reduce` and `PlayerView.jlards` read.

**A test of a card in the mode** starts from any scenario:

```rust
let mut s = scenario(json!({ "p1": { "hand": [ID], "mana": 5 } }));
s.jlards()                              // from here on it is a game of the mode, its shop dealt from the seed
    .stock("jlorejlards-002", 3)        // a pile of 3 Silvers at its printed cost, whatever was dealt
    .set_valor(PlayerId::P1, 9, 2)      // 9 Valor and 2 Prophet, owing no reward
    .buy("jlorejlards-002", false);     // the active player buys one (`true`: a Radiant one)
```

`s.jlards_at(1)` starts it at a complexity level below the whole mode's (§19.9): `jlards/levels.rs` is the one place that says what a
level has, and everything else reads its row (`rules_in(state)`). A new draft card is level 4's until a list there names it.

What `scenario()` set up as mana counts as what the hand gave. `end_turn()` runs the mode's turn end, so to test
"Cast on draw" put the card in the library, end the turn, and read the state: the hand is drawn already.
A script's verbs are in `effects/jlards.rs` and its reads in `jlards/mod.rs` (`valor_of`, `prophet_of`,
`buys_of`, `owned_cards_of`); all of them do nothing, or answer 0, in any other game.

## Constants (CLAUDE.md rule 9)

Every rules number is a named constant in `src/config.rs` (BUILD §2), the "decide" rulings (R1, R4,
R5, R14, R26, R39) and R2's turn cap included, with Duos's team rules (§13.4, §13.7:
`DUOS_OWN_HEALTH`, `DUOS_POOL_HEALTH`, `DUOS_POOL_HEALTH_HARD`, `DUOS_PASS_COST`, `DUOS_PASS_CAP`,
`DUOS_HUMAN_TEAM` and `duos_ai_team(difficulty)`), the Trade's (`TRADES_PER_TURN`, `TRADE_COST`,
R1838000; a player's own figure, `PlayerState.trades_per_turn`, is read in place of the first by
`trade::trades_per_turn_of`), the Resources' (`RESOURCE_TRAY_CAP`, `RESOURCE_RARITY_ODDS`,
R1840000–R1840002, `resources.rs`), the Marketplace's (`MARKETPLACE_TABLE`, ten lots over the three
Stinkyscape sets, R7580000, its offers a turn, its price rule, its spread, its Radiant chance and premium
and its Buff chance, step and bound, never a Nerf, R1853001–R1853005, R3047000–R3047002, R7580001,
`marketplace.rs`; a test registers a fixture table with `testkit::register_marketplace_table`) and #1843's
two endings: `VOTE_TALLY_SIZE`, the votes in one turn that remove a player (R1843000), and `LOSER_DRAWS_REASONS`, the endings that leave the winner's
opponent a draw (`fled`), which `game_over::seat_outcome` reads for every seat's result (R1843004),
and the Anomalies' (`ANOMALY_*`: a scan's chances, their steps per miss and its roll, R1855003).
The ones the web reads are written to `apps/web/src/wire/engineConfig.ts` by `tests/export_config.rs`.

## Generated TypeScript

With `--features ts`, every wire type derives `ts_rs::TS` and its `export_bindings_*` test writes it
to `apps/web/src/wire/generated/`. Those files and `engineConfig.ts` are committed, and each of CI's
`rust (test …)` jobs fails when its run changes them (V20). Regenerate both with the command CI's
error names:

```
cargo test --workspace --features jackioh-engine/testkit,jackioh-engine/ts
```

## Features

| Feature | Default | What |
| --- | --- | --- |
| `testkit` | off | `jackioh_engine::testkit`: `scenario()` and the harness verbs (and, in `duos`, `duos_scenario`, §13), the invariant monitor `jackioh fuzz` runs (every invariant `testkit::invariants` lists, checked at each applicable step), `concealed_copy_findings` (where the scorer's concealed copy blanks a card the invariants' hidden set shows, or shows one it hides, on a fixture state with no prompt open, and the monitor's `hidden()` runs it on each sampled fuzz state at I6's stride, with `hold_concealed_copy_tamper` planting a broken copy for the fuzz's proof, #7231, #7583), the glow helpers, the registry override (and `thread_overrides()`, which hands a thread's override to another thread, #1035), the seed search (`seed_where`, `cursor_where`: a test finds the seed or rng cursor where a pool's roll lands as it needs, #848), the pool shift (`with_pool_shift(0, …)`, `hold_pool_shift`: a test of a pool's content or order reads it as it is under `pool-probe`, #3117), the unique-draws switch (`with_unique_draws`, R3563000: `UNIQUE_RANDOM_DRAWS` is on since the Stinkyscape+ release, #3573), the test seams (`seams.rs`: a test's work handler and stage doubles, I22's record of random target draws and the run record I19 and I21 read, which says what pushed each event of a step, R5432000, R5500000, and the allowance each declared attack was judged with, which I2 reads, R5646000) and the golden replay's pure half (`golden`: the canonical texts, one recorded game's replay to its first `Mismatch`, the hotseat fixture and `HOTSEAT_HASH`, shared by `tests/golden.rs` and `cargo jackioh golden check`, #1641), `Scenario::unit_at`, the sink's parts (`events_and_rng`, #5320), the event and action queries (`collect_events!`, one event shape's fields as a `Vec`, #5320; `events_of`, `last_events_of`, `count`, `last_count`: a `GameEventType` or its string, an unknown one panicking; `offered(seat)`, the seat's `legal_actions`, #3504; `prompt_modes` and `prompt_modes_of`, an open prompt's Mode options, #3796; `plays_of`, `can_play`, `play_targets`, `activations_of` and `attacks_of`, one card's offered actions, with `plays_in` and `is_play_of` for a state or one action, #3913), the pick builders (`pick`: the one-instance ones, #1826, `pick::mode`, #3796, `pick::hero` and the `pick::targets` wrapper, #3827, and `pick::instance_ids`, the instance ids among a `Selection[]`, #3913) `must` (an `Option`'s value, or a panic naming what was expected, #2023), `nonempty` (a `Vec`'s items, or a panic naming what was expected in them, #3914) and the stand-in cards (`stand_in.rs`, #3486: a card a `stand-in (1) 4/4 R12/12` id spells out, which `catalog::find_def` builds on a miss and no pool or query reaches). Every test crate enables it as a dev-dependency |
| `pool-probe` | off | implies `testkit`: every random pool `catalog::query` returns, and each Marketplace lot in catalog order, comes back rotated `POOL_PROBE_SHIFT` (1) place, so each draw lands where one more card in the pool would put it (R380) and a test that pins a roll fails; `sh scripts/pool-probe.sh` runs the cards', AI's, server's and tools' tests under it by hand, and `crates/tools/tests/pool_probe.rs` the cards' daily (#3117, #4181, `testkit/pool_probe.rs`) |
| `ts` | off | the ts-rs derives above |

## Tests

| Binary | Path | What |
| --- | --- | --- |
| `rules` | `tests/rules.rs`, `tests/rules/<x>.rs` from `a` to `o` (`rules/mod.rs`) | one module per rule area; needs `--features testkit` |
| `rules_2` | `tests/rules_2.rs`, `tests/rules/<x>.rs` from `p` through `r` (`rules/mod_2.rs`) | the same, apart so CI compiles the three side by side (#2090, #2957); all three take `rules/fixtures/` |
| `rules_3` | `tests/rules_3.rs`, `tests/rules/<x>.rs` from `s` on (`rules/mod_3.rs`) | the same, apart so CI compiles the three side by side (#2957); all three take `rules/fixtures/` |
| `golden` | `tests/golden.rs`, `tests/golden/` | the hotseat fixture's fold to `fa708f6b` (as `cargo jackioh golden check` folds it), the pre-Equip log (R781000), and both logs folded alike with every card or none in the card metrics' lists (R1846003); the 240 traces recorded from the TypeScript engine were retired in #2578; needs `--features testkit` |
| `export_config` | `tests/export_config.rs` | writes `engineConfig.ts` |

A test that proves a ruling is named after it: `fn r58_…` (CLAUDE.md rule 3).

```
cargo test -p jackioh-engine --features testkit                      # every engine test
cargo test -p jackioh-engine --features testkit --test 'rules*'      # the three rules binaries
cargo test -p jackioh-engine --features testkit --test 'rules*' r58  # the tests whose name holds r58
cargo clippy -p jackioh-engine --all-targets -- -D warnings          # the purity lint
```
