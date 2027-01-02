# `jackioh-ai`

The computer opponent of practice games (spec §9.9). It plays one seat of an ordinary engine game:
it reads a state, returns one `ActionBody`, and the caller reduces it. It also plays the AI team of a
Duos game, both seats, on the server (§13.7, [Duos](#duos-137) below). The design is
`https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md`; this file is the contract the WASM module, the tools and the training lanes
rely on.

## Purity

Pure and seeded like the engine (CLAUDE.md rule 4): its `Cargo.toml` depends on the engine, `serde`,
`serde_json` and `indexmap` only, and its `clippy.toml` is the engine's (no clock, no I/O, no
environment, no threads, no `HashMap`, no `RefCell`). Every random draw comes from an `Rng` the
caller passes in. The clock arrives only as a callback (`AiOptions::should_stop` and `wrap_up`,
`SweepOptions`'s `now`); a decision the sweep's clock found slow goes out the same way, to `SweepOptions`'s `retime`
(R977000), which `cargo jackioh sweep` answers against the perf gate's yardstick. A node counter keeps its tallies in `Cell`, which the lint allows.
The Death, the turn-hook, the activation, the attack-hook and the awakening prices of a decision (R2424000,
R2477000, R2564000, R2688000, R3064000), the evolution prices (R4648000), the trigger prices (R5247000), the Trap reveal prices (R7322000), the quest prices (R9126000), each side's crystals an infinite-mana card frees it (R5413000), and the turns its root expects the game to run on (R7319000), travel with it as one value, `evaluate::Prices`, passed by reference from `decide`
through the search to the scorers that read them. `decide` takes them from `decision_prices` on its `probe_world`.
Any call outside a decision passes
`Prices::NONE` (plain `evaluate`, the probes, the baselines) and prices nothing (R5413000's term then reads the state it scores). The crate holds no thread-local.

`src/judge.rs` hands the engine §10.7's judge (R9991000): `evaluate`, asked by every card that ranks, picks or
plays for a player (Zephrys, Pareto Optimality, the Scouts, the autopilot and the rest). A change to `evaluate`
or `AI_EVAL` makes those cards judge better with it, and claims none of them. Verdicts already given stay as
they were (R9991001). It also hands over the search: `autopilot_action`, `decide` on `AUTOPILOT_BUDGET` and a stream of its
own, plays each action of a turn the autopilot plays (R1183003). Such a turn is one `reduce` with no clock, so
`autopilot_budget` shrinks with the actions taken and a ranking of cards in it tries fewer (R9665000), and on it
the candidate pool (`pool`) keeps only plays, attacks, answers and End turn.

`src/` never depends on `jackioh-cards`, which depends on it to register that judge. Callers call `jackioh_cards::register_all()` first: the WASM
module, the `jackioh` tools, and this crate's tests (dev-dependency).

Every AI number is a named constant (CLAUDE.md rule 9): `AI_BUDGET`, `AI_GATE_BUDGET`, `AUTOPILOT_BUDGET`, `AI_SEARCH`,
`AI_DETERMINIZE`, `AI_MULLIGAN`, `AI_MULLIGAN_CURVE`, `AI_MULLIGAN_TRIBUTE_ALLOWANCE`, `AI_DEATH_PROBE_NODES`, `AI_TURN_HOOK_PROBE_NODES`, `AI_TURN_HOOK_PROBE_ANSWERS`
and `AI_ACTIVATION_PROBE_NODES`, `AI_WRAP_UP_SHARE`, `AI_WON_SCORE_SHARE`, `AI_FINALIST_RESERVE_DIVISOR`, `AI_PRICING_SHARE_DIVISOR` and `AI_LOST_EXTRA_WORLDS` in `src/config.rs`, and
the deck, gate, sweep and development-run numbers in their modules (`AI_DECK` in `deck.rs`, `AI_GATE` in `gate.rs`,
`AI_SWEEP` in `sweep.rs`, `AI_DEV_RUN` in `dev_run.rs`), with the Duos gate's `DUOS_GATE_GAMES_SMOKE`,
`DUOS_GATE_WIN_FLOOR` and `DUOS_GATE_GREEDY_WIN_FLOOR` in `src/config.rs`, beside the Duos AI seats' `DUOS_AI_BUDGET`
(R2575000, which the server re-exports) and the Duos gate's `DUOS_GATE_BUDGET`, the same budget (R6467000). The tiers are the engine's (`AI_DIFFICULTY`, `AI_TUTORIAL`
and Duos's `duos_ai_team` in `crates/engine/src/config.rs`).

## `decide` reads only `redact`

```rust
pub fn decide(state: &GameState, seat: PlayerId, options: &mut AiOptions) -> Option<Decision>;
pub fn decide_styled(state: &GameState, seat: PlayerId, options: &mut AiOptions, style: &AiStyle) -> Option<Decision>;
pub fn decide_with_pool_loss(state: &GameState, seat: PlayerId, options: &mut AiOptions, pool_loss: i32) -> Option<Decision>;   // R4188000, Duos
pub struct AiStyle { pub temperature: f64, pub missed_lethal_chance: f64 }
pub struct AiOptions<'a> {
    pub rng: Rng,
    pub budget: SearchBudget,
    pub should_stop: Option<&'a dyn Fn() -> bool>,
    pub wrap_up: Option<&'a dyn Fn() -> bool>, // R3498000: the beam's earlier stop
}
```

`decide` is the one entry point (a panic in its `ai_to_act` check comes back as an endTurn fallback counted
in `sim_panics`, not as `None`, #7793). It reads the true `GameState` only through `ai_to_act` and `redact`
(R185): `redact` blanks what the seat may not know (the opponent's hand (its Resources among it,
R2250000) but each card in it the seat has seen, which keeps its face and its place (R7599000), and library,
which of the seat's own cards the opponent saw, the backrow cards it cannot read, an enemy face-down card its own prompt offers among
them (its option reads the view's `Face-down card`, R177), its own library's order, the cards in
it that came from the opponent or that it was never shown (R312), what changed on its other cards there, each read
as its owner's list shows it, by the definition and face it went in with and its Created mark, unless its own
prompt offers it (R2691000), the seed, the event history, how many ids the game has handed out (its id counter restarts one past the highest id the redaction names, R4824000), every card's hidden Nerfs, its own
hand's too (R1845000), what the opponent bought at the Marketplace (R1853004), the opponent's Marketplace lots and the Buffs rolled on them (R2250002, R7580003), the opponent's Created cards' generators (R1956001), every Created card's maker, the game record's alone (R4672001), each held win's card, which names an alt-win's card before it wins (R7053001), and what the opponent's play counts say of their face-down plays: a hidden card on their backrow takes its tags and its set off their counts and counts as a Trap among this turn's plays (R4804000)), and strips from the events its queues keep (an interrupted trap firing's under `data.firing` among them) what `view_for` strips of a
hidden card. It keeps a match-made definition (a fused, crafted or past-version card's) while a string
left in the redacted state names it, as `view_for` ships them (R243, R5666000). Every simulation runs on a `determinize`d copy whose hidden cards are resampled from the
non-token cards of every set their own side has not shown (R185, R380, R2826000: the opponent's hidden
cards and a card of the seat's library from the opponent's deck, R73, against what the opponent shows,
every other hidden card of its library against what the seat shows), a hidden backrow card from the
traps alone, minus any whose live aura would change a shown stat (R602), and of the shown cost while
an unseen trap of that cost is left (R351, R762). So two states that differ only in hidden cards give the same decision under
the same rng. The caller reads `options.rng.cursor()` back afterwards.

The AI never concedes and never offers a draw, and it declines every draw offer at once (R188). It
answers its mulligan as soon as the mulligans open (R265, R266): `mulligan_keep_curved` sends back
every card costing more than `mulligan_keep_bound`, `AI_MULLIGAN.keep_max_cost` plus the seat's mana
bonus within its mana cap (R2977000; the engine's `mana_cap_of`, so a cap raised for the rest of the game
counts, R5223000), nothing dearer (R4110000), and keeps the cheap ones to
`AI_MULLIGAN_CURVE` (#993): at most two one-drops, and only the cheapest card when none is an early
play, counted in the seat's crystals (its mana bonus and, going second, The Coin), ranked by
`hand_card_value` under `AI_EVAL`, ties in hand order (R4110000). Before the curve ranks, the cheap
cards the first turn's holds would keep unplayed go back (`candidates::sent_back_at_mulligan`,
R8583000): a last resort always, a Gullible Treatler whose glow is on, and an Old Grum no other card
the curve keeps supports or frees. A card's cost there is its
`mulligan_cost` (R3936000): its mana cost, or, while it has Tribute X (`tribute_cost_of`, Nerfs,
Buffs and Floats counted), the larger of that and X plus `AI_MULLIGAN_TRIBUTE_ALLOWANCE`, so a
Tribute 3 three-drop goes back and a one-mana Tribute 2 card is neither a one-drop nor an early play.
The greedy baseline's `mulligan_keep` reads mana alone. Nothing here reads a difficulty, and a handicap only as the seat's mana (the
mulligan's bonus and cap): the tiers change the AI seat's resources only (R180), and the tutorial's
opponent is the same AI on `AI_TUTORIAL` with the lesson's fixed deck (R290, R291).

It keeps Classic #37 Last Hurrah and Stinkyscape+ #79 A Glimpse into the Endless Sea (`AI_LAST_RESORT`) for a
last resort (R4783040): the candidate pool (`hold_last_resorts`, which every caller of the move list reads)
drops a play of either unless the seat's times are dire (its life at most `AI_LAST_RESORT_DIRE_LIFE`, or
`face_threat` of the enemy's board reaching it) or it has no other play (no card played this turn, and no
legal play of any other card), and keeps A Glimpse (`AI_LAST_RESORT_REFILLED`) too while a card of its own in
its hand or on its field shuffles cards into its own deck by its running face's text (`refills_own_deck`).
The Trade of a Tradable Last Hurrah stays. It reads only the seat's own hand, field and turn and the public
board, so every determinization keeps the same plays.

The same pool holds back two more plays (`hold_back` runs the holds in this order, so a play one drops is no
other play for the next). Classic+ #18 Gullible Treatler (`AI_HELD_WHILE_DOOMED`, R5691020) is played only
while its field glow, read as if it stood on the seat's field now (`condition_active`), is off: its own
script's reading of "control a Field Spell or Trap", either player's on its Radiant face. Its Trade stays.
Felinors vs Humans #37 Old Grum (`AI_HELD_UNSUPPORTED`, R5691021) may be traded while it is held (R7403000)
and is played only while a card of the seat's hand or field frees it, by vanillaing a Unit or
making one attack by its running face's text (`FREEING_PHRASES`, `frees_held`, R5888008), a card of the
seat's hand gives a Unit Taunt or more stats by its running face's text (`SUPPORT_PHRASES`,
`supports_in_hand`) or no other card can be played, at any point of the turn.

Last, while the seat can play a Created card of its hand that pays Credits as a Resource does (S #89 Spice,
the five S #173 Abandoned Spice Tower's Death adds among them; `owed_sale`), those plays are the pool alone
(`sell_owed_first`, R5347012), so the AI sells every one it can pay for before anything else. The lethal
solver's list is the exception (`lethal_candidate_actions`, R7234000): `lethal_moves` reads the pool without
that filter, so a win this turn that a sale's crystal pays for is found, and the lethal hint with it. When
the one candidate is an owed sale beside other moves, `decide`'s Forced shortcut waits for the solver, and
with no lethal to play it sells the Spice as Forced, with no beam.

A question of a sequence (Meditative+ #20 KY's Competition, R1184000) is answered at once, before
any search, with the option its redacted statement works out to (`ky_competition::worked_answer`),
never Stop: the redacted copy judges no answer right (R465), so a search would rank the answers alike
and spend a decision's budget on a guess up to thirty times a turn, and worked out each answer costs
one redaction (R1184002); and so is C+ #42 KY's Test's Easy problem (#2929). Ahead, a simulated step
answers such a question of the AI's own the same way, judged right on its world, a sequence until
`AI_KY_COMPETITION_EXPECTED_STREAK` (6, Radiant 12) and then Stop (`simulate::worked_step`,
R1563005); the greedy baseline's simulation does not.
R4797000: `decide` plays each sampled world with the opponent's automatic turn end off (`search_world`,
R82, R345, as `unstoppable.rs` does), so a line's End turn stops where the opponent's turn begins, the
crystals it left unspent still in the seat's turn log for `passed_score` and `reply_score`, even against an
opponent with nothing to do, and the reply ends that turn (`AI_SEARCH.hold_opponent_turn`).

`decide` runs a bounded lethal solver (`lethal.rs`), then a turn-level beam search, scoring the best
lines one turn deeper after the opponent's reply (`reply.rs`: the cards it watched arrive or a hand its
Ground Truth reveals, R7235000, or cards of it the seat saw, R7599000, the Activates
it can see on the field (the AI's hero first, then dealt over every card and ability at its most valuable
cards, R4515000), then its attacks, a kill priced at what it removes (a unit with Reborn unspent
less the body it comes back as, #1796, the engine's own read ahead of that body, `reborn_body_of`: its
keeper's card on the side it died on and a unit token at its summoned X/X, `reborn_body_read`, R4798000,
#4798, off in `GREEDY_EVAL`, and less what its Death leaves behind, R2424000; plus a Trample
attacker's excess on the hero and a Lifesteal attacker's heal, #1820, which its hit on the hero counts
too, #3858; an attacker a First Strike defender destroys first earning no chip and no shield pop, since
`fight` reads a blow that never lands as none, R4171000; its blows and `splashes`' Cleave hits meet
near-attack Armor and Immunity and are raised by Spell Damage as the combat forecast's are, R9320000), and
once none is worth making, or facing lethal against its best attack (R4187000), the switches to Defense
Position its own evaluation prefers, and in the first case its switches back to Attack Position of units without Deft too, up to
`AI_REPLY.attack_switches`, R4433000; known plays and Activates together take at most
`AI_REPLY.play_steps` of its `AI_REPLY.max_steps` steps, so its attacks keep the rest, and a reply
whose steps run out still ends its turn, in up to `AI_REPLY.close_steps` more, R4810000) on every
determinization, and plays the first action of the best mean. When none
of the lines `shortlist_lines` takes for the reply hands the turn over with an effect of the seat's own
waiting that the root did not hold (a countdown, a next-turn reward), the best line that does is replied
to as well, last, on a slice of the counter that leaves the other determinizations' share of the
reserve alone, and not once the host's wrap-up has fired (`payoff_score`, R3696000). In the reply, a known card guessing an unrevealed secret of the seat's (a
Fortify Mind) is tried with one guess, drawn on its own stream (`one_guess_per_card`, `AI_GUESS_SEED`)
before anything is weighed, and while a known card would be discarded by the opponent's cleanup,
`known_play` judges each play and standing still after its turn ends (R3696001). A kept secret is
part of a position's signature (its owner, choice and revealed flag, never its minted id), so the
three choices of one Mind Games are three lines the beam weighs (R3772000). A line
leaving a countdown waiting (an effect "in N turns" with its public badge, R1181000) is replied to again
on copies whose countdowns come due at the seat's next turn start, the soonest first (#1995, R8980000):
each group of one wait adds what its firing changes, at `AI_REPLY.countdown_share` per turn it still waits
past its owner's next turn start, and past `AI_REPLY.countdown_groups` groups the later ones count with the
last, at the farthest wait. With none waiting, or the game over in the reply, nothing changes. A reply that ends on
the seat's own start-of-turn prompt, a countdown's copy included, is scored with it answered (`at_next_decision`,
R9457000). A Dormant card (R1839000) acts in no line and threatens no face until
it wakes, but the evaluation counts it as the unit it wakes as, `slumber_turn_share` of it per turn left
on its countdown, or `slumber_waiting_share` with none (R2380000), and a hand card's face uplift (#1143)
counts at the share of the countdown it would enter with (`landing_share`, R5224003). A Unit standing in the backrow
(R1081000) counts once, as the Unit it is, never again as a backrow card (`standing_unit_priced_once`,
R2490000; off in `GREEDY_EVAL`). A Unit in The Gauntlet's lanes threatens no face while The Gauntlet
acts, since it may attack no hero: `face_threat` asks `attack_restriction`, as the lethal solver does
(`gauntlet_bars_face_attacks`, R1849005, #3287; off in `GREEDY_EVAL`). A unit its own Brittle tick
destroys at its controller's next start, before it can attack, threatens no face and makes no stand-down:
`face_threat` and `could_attack_next_turn` ask `crumbles_before_swing`, which reads the engine's
`brittle_due_by`; a side the evaluation reads as swinging first on its own turn keeps its units
(`brittle_crumbles_before_swing`, R3793000, #3793; off in `GREEDY_EVAL`). Nor does one the first tick of
its own Burn and Toxic destroys there: they ask `afflicted_before_swing` too, which reads the tick through
`tick_damage`, the reading `afflicted` prices it by, and keeps a unit whose Reborn body has Charge, or Rush
where only a Unit is the target, or that a Burn alone kills, its body back before its controller's turn (R4154000) (`affliction_kills_before_swing`, R4065000, #4065; off in `GREEDY_EVAL`). A
side the evaluation reads as swinging this turn (the seat at its turn start after the reply, the enemy on
turn in a passed line) counts no attack from a Frozen unit, though `frozen_next_turn` says it thaws at this
turn's cleanup, none from a unit summoning sick without Rush or Charge, and none on a hero from one with
Rush alone; `face_threat`'s end-of-turn read, `can_swing` and `unit_worth` are untouched
(`frozen_sick_before_swing`, R4170000, #4170; off in `GREEDY_EVAL`). A unit Frozen forever counts only
`frozen_forever_share` of its Health and Armor in `unit_worth`, in every term that adds or takes off either
(`body_share`), unless it has Taunt, Defense Position's included, and a card Frozen forever has no Activate left
in `activation_price` (R9570000, #9570; the share is 1 in `GREEDY_EVAL`). A unit its own text keeps summoning
sick (the engine's `stays_sick`, R5237004: FvH #37 Old Grum until it is Reborn) is read as sick on its
controller's next turn too: `can_swing` (so `unit_worth`, its attack hooks and `could_attack_next_turn`) lets
it through only with Rush or Charge, and `face_threat` and `could_attack_next_turn` land none of its attacks
on a hero without Charge (`kept_sick_bars`, `kept_sick_read`, R5745000, #5745; off in `GREEDY_EVAL`). An
"Animated on your turn" card in the backrow of the player not on turn (VG #22 Sorrow Blade) attacks from its
next turn's start (R383, R1062), so `face_threat`, `stands_down` and `reveal_chance` count it as the Unit it
becomes: `animating_attackers` copies each into the unit zone the engine would move it to, a Locked one last
(R688) and none when the row is full, by its own stats with no aura (`animating_attackers_read`, R9319000,
#9319; off in `GREEDY_EVAL`). A
hit from a source that exiles what it damages (M #72 The Banisher) reads as a Poisonous one in `blow`,
`kills_and_survives`, the Taunt walk and its Cleave splash, `breaks_alone` and `falls_to_first_strike`
(`exiles_what_it_damages`), and `trade_value` prices what it exiles at its whole `unit_worth`, with no Death
and no Reborn body (`exile_on_damage_read`, R4065001, #4065; off in `GREEDY_EVAL`). A Fragile unit falls to
any hit that deals it 1 or more, as to a Poisonous one (R5236010): in `blow` (so `fight`, `kills_and_survives`
and the walk's Cleave splash), on a Taunt the walk hits and in `breaks_alone`, and on an attacker a First Strike
Taunt or a strike back damages (`falls_to_first_strike`, `strike_back_spares`), and to its own Burn or Toxic
tick that deals it 1 or more (`tick_destroys`, so `afflicted` and `afflicted_before_swing`); a Divine Shield, an
Armor or a pool that takes the hit whole, and Indestructible, hold it, as in the engine (no flag: the keyword is
newer than every flag's yardstick, so `GREEDY_EVAL`'s walk reads it too). Its worth has no flat entry:
`unit_worth` takes `AI_EVAL.keyword.fragile` (−1.0) of a `health` point for each point of health a Fragile unit
holds past its first, since those soak nothing, and none on an Indestructible unit (R5223001); Unlucky counts
`keyword.unlucky` (−0.2), Lucky's worth negated, once for each entry as Lucky does, so Lucky 1 and Unlucky 1
count as no luck (R5236020). `GREEDY_EVAL` gives both nothing. A unit that can only
attack the Unit directly across from it (S+ #37 Scorch) threatens no face either, and an attacker that Ignores Taunt
(printed, S+ #121 Toxopid, or given, VG #23 Bonesaw and #80.3 Mechanic Break, R5865963) is bound by no
Taunt, Defense Position's included, nor does a carried Taunt (C+ #33 Ivory Tower, R446) bind any: `face_threat` asks
`attack_restriction` of the first, as of a Unit in The Gauntlet's lanes, and `damage_past_taunts_with`
leaves the second unbound and the carried Taunt out, by the engine's own `ignores_taunt` and
`carried_out_of_combat` (`static_attack_flags_read`, R3550001, R3560007, #3909, #9241; off in `GREEDY_EVAL`).
`damage_past_taunts`, which the lethal solver's `ready_gap` reads, takes `AI_EVAL`'s flag. Each Taunt is
walked as the opponent would attack it: the larger of two orders counts, smallest first and the smallest
attacker that destroys it alone first, and an attacker its Armor or First Strike would stop whole waits
until it falls, then goes on to the next Taunt or the hero (`best_attack_order_past_taunts`, R3937000,
#3937; off in `GREEDY_EVAL`). Every static Cleave splash (`cleaved_neighbours`, the walk's and the reply's)
is the engine's `query::cleave_struck` less the target: a GIGA beside the target from either of its lanes,
met once, and beside a Unit standing in the backrow only standing Units (R3546001, R1081000). Where such a
splash through a GIGA meets a later Taunt, the walk tries a third order, that Cleave attacker first
(`giga_cleave_read`, R4257000, #4257; off in `GREEDY_EVAL`, whose walk keeps the one-lane splash).
With `cleave_board_read` (#6714; off in `GREEDY_EVAL`, whose Cleave stays a flat `keyword.cleave`),
`unit_worth` prices a unit's Cleave once, at `keyword.cleave` times `AI_CLEAVE_BASE_SHARE` (0.5) plus
`AI_CLEAVE_NEIGHBOUR_SHARE` (0.5) per neighbour its splash meets on the opposing Unit it may attack whose
splash meets the most (`cleave_price`; Taunt and readiness unread), and at nothing when it cannot swing or
its Cleave comes only from this turn's buff or timed grants spent by its controller's next turn start
(`cleave_lapses`, R63, R6714000). The hand face's uplift keeps the flat price.
On a slashed board a Taunt binds only the attackers on its own half: the walk asks `attack_restriction`,
which refuses a Unit across the slash and lets a hero be attacked from either half, so a Taunt across the
slash walls nothing in `face_threat`, `ready_gap` or `wall_switches` (R3554003, #4725; no flag, so
`GREEDY_EVAL`'s walk reads it too).
Each hit in the walk takes the Taunt's strike back (§4.3), read through the §4.4 steps that can stop it as a
First Strike one is: an attacker it destroys still lands that hit but makes none of its later swings, a
Windfury one's second included, and the wounds and popped shield it leaves carry to the attacker's next
swing; a Ranged attacker takes none from a non-Ranged Taunt (R783000). A Frenzy attacker whose hit destroys
the Taunt it attacked, and that survives, has its swings back to `attacks_per_turn`, each with the hit's own
hero permission; an exiled Taunt and one a Cleave splash destroys free none (R3543003)
(`strike_back_survival_read`, R4402000, #4402; off in `GREEDY_EVAL`).
An attack on a hero ends a Devastation Flail unit's attacks (R8389002), so `face_threat`, `ready_gap` and the
walk's Frenzy swings let one of its swings at the hero (`hero_swings`) and send the rest at Units; a unit an Iron
Mandate rotation barred from heroes this turn (R8389001) lands none there in this turn's reads
(`barred_from_hero`). Neither has a flag: they are the engine's rules, so `GREEDY_EVAL` reads them too.
A Cleave splash in the walk lands on every unit it strikes. A unit without Taunt, or a Taunt the walk has
passed, is met as its earlier hits and splashes left it: gone once destroyed, or back as its Reborn body. Each
splash spends the pools in the engine's order, and a Trample attacker's sends what it deals beyond the unit's
health to the hero (§4.4 step 9) (`splash_trample_read`, R4805000, #4805; off in `GREEDY_EVAL`).
A hit in the walk that would kill the hero by itself goes to a guard on its side (§4.4 step 4a, R1204):
a face-up Unit atop its pile whose first `LethalHit` replacement redirects to itself (`guards_lethal_hits`:
Unan, the Drone Battleship's Shield Layer, and any Unit that copies or fuses that text), through that guard's
own Armor, wearing none of the hero's and spending the pools at the guard. A guard the hit would destroy
passes it to the next one, and a Trample excess past the guard comes back to the hero. Smaller hits land, and so
does every hit once the guards are gone. A guard makes the order matter, so where one catches a hit the
attacks left after the Taunts are read in five orders and the largest counts: smallest first, largest first,
and each guard attacked first by the smallest attackers, by the smallest that breaks it alone, or by all but
the smallest killing blow (`FreeOrder`). A backrow card is never read, so a face-down Final Gambit changes
nothing. An Indestructible Taunt (Mechanic Break mk3's walls, R5865966) is walked last, takes no damage and
gives no Trample excess (`lethal_guard_read`, R9318000, #9318; off in `GREEDY_EVAL`).
Each hit on the defending hero in the walk meets the Armor its earlier hits have worn off it (R5183000); a
Pierce hit, an aura's Armor and a hero immune to damage wear nothing (`armor_wear_read`, R5228000, #5228; off
in `GREEDY_EVAL`). The reply's and the move order's price of a hit on that hero (`face_value`) adds `hero_armor`
at `face_per_damage` for the point of Armor the hit wears, a hit the Armor takes whole included, when the hit
leaves the hero life (`armor_wear_value`, R5310000, #5310). It counts a crit and a pending first-attack rider as
`trade_value` does, through one read (`crits::StrikeRead`): a sure crit or a rider's doubles the hit with Pierce,
the rider's damage added first, and a chance crit is the mean of its two outcomes, each through the hero's Armor,
caps and pools; one lethal only by the roll counts its points, never the win. The Trample excess a trade sends the
hero reads them too (`trampled_excess`, R9321000, #9321).
A hit on a Taunt, its Cleave splash and a First Strike Taunt's strike back are
each capped after Armor by the struck unit's own guard (C+ #11 Anime Armor, R2179005), as `blow` caps the
static trader's. Past the caps, every static read of a hit takes §4.4 steps 3a, 3b and 4's friendly taker (R9663010)
(`pool_and_conversion_read`, R4064000, R4064001, #4064; off in `GREEDY_EVAL`). A hit from a source whose
damage Burns or is Toxic (S+ #153 Noxious Rounds; #151 Volcanic Rounds through v0.6.13h, whose hits since
issue #4783 land and also Burn, R4783001; `converts_to`) deals nothing, kills
nothing and heals nothing, though a Divine Shield still takes it: the walk's attacker waits at its Taunt, and
the reply prices the counter instead, on a unit by `counter_price` (what `afflicted` takes off it with that
much more on) and on a hero by `hero_ticks_added`. Each side's damage pools (S+ #42 Force Projector, #123
Oct) soak what they have left (`query::damage_pool_of`), one pool a side spent once across a read's hits in
the order it counts them (`Side.pool`, `Blow.soaked`, the walk's `WalkPools`): as they stand now for this
turn's attacks, refilled where that side's turn starts before the hits land. With those, the riders of
§4.4 step 7 count too (`damage_rider_read`, R5229000, #5229; off in `GREEDY_EVAL`): a hit from a source
whose damage also Burns N, also applies Toxic N, or whose damage dealt also Burns (S+ #37 Scorch, #111 Mace,
#114 Reign, the Rounds pieces and the Starships they fuse into) adds those counters to a target it deals
something and leaves standing, as the engine's `ride_damage` reads them (`query::riders_of`,
`Side.riders`, `Blow.rider_burn` and `Blow.rider_toxic`; none after a kill, a shield, an Indestructible or a
hit the pools soak whole). The reply prices them on the unit as the blow leaves it (`riders_price`, so a
Burn that finishes the hit reads as the kill), the strike back's on the attacker and each Cleave splash's at
its share, and on a hero the hit leaves life by `hero_ticks_added_by`. The walk adds the Burn its hero hits
leave as one more unpierced hit after them, the tick at the turn's end, so `face_threat`, `ready_gap` and
the walls read it; no Toxic is walked, since it ticks at the hero's own turn start, and the lethal solver's
own gaps leave the tick out (`LETHAL_WALK`), since it never ends the turn. A unit's Death
counts by what it leaves behind (R2424000): at the root `death_prices` prices, within `AI_DEATH_PROBE_NODES`, each live
Death on the field and in the seat's hand (spawned first, R923001) as its controller's evaluation after
the sandbox's destroy less after its remove (R923003), once for each controller, so each side's copy reads
the price of its own board (R4024000); a card fused since the root reads the sum of its ingredients' prices and one made
Radiant its base face's (`changed_death`, R9740000); `unit_worth` adds `AI_EVAL.death` of it,
`kill_worth` takes all of it off a kill. A Starship Piece is priced the same way, by the copy its death
fuses into its owner's Starship, its probe after every Death's, so pieces never take a Death's nodes
(R2566000). A card a castable Spell in the seat's hand would make a piece is priced the same
way, after every other, within `AI_PIECE_GRANT_PROBE_NODES` of its own, by playing the Spell once on the
sandbox (`piece_grant_prices`), so a line that plays it counts what its pieces are worth (R5460000).
A backrow card's Death counts the same way (R2687000): after the units, `death_prices`
probes each backrow card the seat can read on either side (never a face-down enemy card nor a Unit
standing there), then the hand's Units and Field Spells (set first), within the same budget, and
`material` adds `AI_EVAL.death` of it outside the Brittle share, a crumble being a destroy. A destroy is
read by the card having left the field (`left_field_after`), so a card its Death returns is priced.
A card's start-of-turn, end-of-turn and start-of-the-opponent's-turn hooks count
by one firing each (R2477000, R2565000, R2689000): at the root `turn_hook_prices` fires, within
`AI_TURN_HOOK_PROBE_NODES`, each such hook of the units on either field, of the backrow cards the seat can
read on either side (a face-down enemy card is never probed) and of the seat's hand's Field Spells and
Units (set or placed first, R923001; a card that enters GIGA at the anchor a play would take, the Units
its Tribute pays removed first when only they block one, R5309000) through the engine's trigger queue, and
prices it as its controller's evaluation after less before, each crystal gained at `next_turn_mana`, once
for each controller (R4024000); the first two count once for each
time its controller's turn runs them (`multipliers::extra_runs`, Joint Filing's extra runs, R821), read on
the state evaluated, and the third once; `material` adds `AI_EVAL.turn_hook` of it for a readable
backrow card, and `unit_worth` for a unit, so an enemy engine is worth more to answer and an own one more to keep.
A prompt a firing opens is answered at its best for its holder (`answered_out`, at most
`AI_TURN_HOOK_PROBE_ANSWERS`, each answer tried a node of the same slice), and a staying card's answered
firing never prices above 0 (R9457000); a prompt left open leaves the hook unpriced.
A hook of a card that prints a `chance` (`rolled_odds`) fires twice instead, a node each, its `chance` tuned
to its floor and to certain (`odds_firing_price`), and prices `(1 − p)·miss + p·hit` at the chance as it
reads now, a hit that ends the game in its controller's loss at `-AI_EVAL.lethal_threat` (R7388000): one
firing priced a roll as it came out, so S+ #55 Thorium Reactor's 12% blow-up for 30 never showed.
A staying card's hooks are also fired in a chain (`chained_firings`, R7391001), up to `AI_STAY_FIRING_PROBES`
within `AI_STAY_FIRING_PROBE_NODES`; where the second firing's gain differs from the first's by more than
`AI_STAY_FIRING_REPEAT`, `TurnHookPrice::later` keeps the later gains and `stay_hook_value` counts each
turn's own firing from those already run since the root (`priced_on`). The Field Spells a hand card names
in its `refs` are priced the same, set first (`summoned_field_spells`, R7391000): S+ #61 Jayaad's Shawarma
Law. A hand Field Spell whose hook reads its controller's Units in its lane and beside it (`AI_LANE_UNIT_HOOKS`,
S+ #40 Mender) is set instead in each open backrow zone that reaches one, within `AI_LANE_UNIT_HOOK_PROBE_NODES`
more, and each price keyed by that lane (`TurnHookPrice::lane`), so a play reads the price of the zone it takes and
a zone that reaches none reads none (R7981005). Each lane's
firing followed by a second (`AI_LANE_UNIT_HOOK_FIRINGS`), since a heal leaves the next turn's nothing to do
(R10126000). `collapse_zones` lists such a card's lanes best price first, before its cap, so the beam keeps the
best two rather than the first two (R10126001).
A unit holding an End of turn another card granted it (FvH #79's, R5237006) is priced the same, as the
engine runs it as the unit's own, its price kept apart from a bare copy's of the same card (R5436000).
A unit's Activate counts by one use (R2564000), and so does a face-up backrow card's, a Field Spell's
(R2603000): at the root `activation_prices` ends the seat's turn and then the enemy's, within
`AI_ACTIVATION_PROBE_NODES`; at the start of each player's next turn it tries that player's units' uses,
then its face-up backrow cards' (`activate_sources`), as the reply does (`visible_activation`), and
prices the best as the controller's evaluation after less before, each crystal at `next_turn_mana`;
`unit_worth` adds `AI_EVAL.activation` of it for both sides' units, and `material` for each readable
backrow card, inside its Brittle share, while it has a use left: a Unit whose Durability is spent prices none,
whatever its root priced its key at (R5223001, R5236001). Durability is no keyword weight: the evaluation
counts uses. A Field Spell's Activate that leaves it fused with another definition (Ever Growing Tree,
R7405000) adds what the fused text brings on the state after the use: one firing of each of its turn hooks
and one use of its own Activate; a use the reply leaves unplayed for its rise alone is played out for the
price. Once used, the fused card reads an ingredient's entry in `priced_entry`, so the lines after the use keep
the price (R7405001). A card a line fuses into or makes Radiant after the root (`Prices::changed_from`, which
finds its id and controller in `Prices::root_cards` with its former definition or face) reads in every table the
entry it read there, then an ingredient's, nested or on the base face too; a fused one's Evolve then waits on an
event, and its quests read the kept card's entries alone (R9740000). Every other card reads as before, so a line
that changes none scores the same to the bit. A backrow card that stays, a Field Spell or a Field Trap, counts its turn hooks' firing and its
Activate's use once for each turn its decision's root expects the game to run on (R7319000): `decision_prices`
reads `expected_turns_left` once on its probe world into `Prices::stay_turns` (the fewer of the turns each hero
lasts at the other board's `face_threat` and of the turns each player has before the turn cap), and
`stay_firings` counts each turn past the next at `AI_EVAL.stay_turn_share` of the one before, never past its
Brittle count; a unit, a Trap and any call outside a decision count one. An Activate counts by `stay_uses`:
only the turns its cooldown lets it be used, each at that turn's own share, and never more uses than its
Durability left (R9458000).
A rest-of-game effect either side holds (`ModifierKind::StartOfTurnEffect`, R458) counts over the same turns
at the same share (R9020000): `held_effects_worth` prices one firing at `AI_EVAL.start_of_turn_effect` over
`AI_HELD_EFFECT_FLAT_FIRINGS` (1.5), leaves out the first turn once the effect has run, since the reply played
that firing, and counts S+ #82's only at the turns it fires on. Outside a decision and in `GREEDY_EVAL`
each effect keeps the flat weight. In a decision one firing counts what it
gives instead (R9127000): last of the root's probes, within `AI_HELD_EFFECT_PROBE_NODES`, `held_effect_prices`
fires each effect either player holds up to `AI_HELD_EFFECT_SAMPLES` times on a sandbox copy and keeps the
median gain, keyed by holder, card face and step, then does the same for what each castable
`AI_HELD_EFFECT_CARDS` card of the seat's hand starts, cast first. An effect both players hold
(`AI_UNPRICED_HELD_EFFECTS`) and a firing with no price count the 1.5.
`activate_sources` lists each Dormant card acting for its
awakening alone too (R3575404, R1839002: a Dormant Starship's launch, and the `wakesBy` ability a hull's
text names, R3539000), and for that use alone the card need not be the instance left standing, since a
shipyard's launch exiles the hull and stands a fresh Starship in its place. `slumber_worth` counts
that awakening use in full: it puts back what the awake copy's own Activate does not count of the
sleeper's, so a Dormant Starship whose pieces print only keywords, which has its launch only while it
slumbers, counts the launch whole (R4799003). Then, within
`AI_HAND_ACTIVATION_PROBE_NODES` of its own, each Unit and Field Spell in the seat's own hand with an
ability, and each Dormant card of the seat's acting to awaken, is priced the same way and keyed by the
card as the seat holds it now (R3575400, R923001: a hand card is spawned where a play would put it
first), so a play worth the Activate it leaves reads it the moment it lands, not a turn later; the
enemy's hand is never probed. At the seat's own open prompt whose card acts on its side with an Activate
its face declares (#98 Heroic Power's Discover of its power, R3134002), `prompt_activation_prices`
simulates each answer once, in `action_key` order, within `AI_PROMPT_ACTIVATION_PROBE_NODES`, and prices
the power an answer leaves that card the same way; every price is keyed by the power its card holds
(`memory.power`, R43), so a lasting pick reads what each power keeps giving (R4197000). A shipyard's turn-start fuse (R3539004) is no hook of its script, so
`turn_hook_prices` prices it by one run of the engine's own yard step, for each Dormant shipyard on
either field and each in the seat's hand, and `slumber_worth` adds `AI_EVAL.turn_hook` of it outside the
slumber share, which that probe's own evaluation already applied (R3575402), once for each piece the hull
is still expected to take before its launch: `AI_EVAL.yard_launch_pieces` (6) less the pieces it holds,
never fewer than one, and one fewer where a piece it holds gave it a turn hook, whose price stands for its
next fuse (R5868000). The fuse and the shipyard's launch (`activation_prices`) are each the mean over
`AI_YARD_PROBES` (4) random pieces, each probe on the random stream where the last left off, on slices grown
by the extra probes' nodes (`AI_YARD_LAUNCH_PROBE_NODES` per launch); the walk leaves the seat's own
shipyards to that mean (`price_own_uses`). The beam keeps `AI_SEARCH.yard_lines` (1) line that played a
shipyard past its width at each depth, as R5858000's clears, since its fuses and launch come after the
reply (R5868000). With `AI_EVAL.cleave_board_read` it keeps `AI_SEARCH.cleave_grant_lines` (1) line whose
last step gave an own Unit Cleave it lacked on the field, when that Unit has a legal attack this turn on an
enemy Unit whose splash meets a neighbour, the Unit's best such attack by `trade_value` first, then the
score (`cleave_granted`, R6714001): a grant reads as a card spent one step in. It keeps too
`AI_SEARCH.discount_lines` (1) line one of whose steps played a listed discount card (`AI_SEARCH.discount_def_ids`)
and left a held card at a lower `play_cost` (`discount_played`, R4595002); listed among them, Core #78 /fullsend and
FvH #3 KY's Pocket Galaxy, whose casts give mana back too, read a step in as a card spent (R7320000).
Listed too, FvH #92 KY's Patented Log 2 Utility, a Field Spell whose Aura counts each cost as its binary digits,
so a (3) or dearer costs less (R8152000), and VG #128 Ultimate Bravery, whose five Items reach the hand at (0)
(`added_below_printed`, R7988000).
It keeps `AI_SEARCH.tribute_lines` (1) line one of whose steps played a card for a Tribute set of
`AI_SEARCH.tribute_line_units` (2) Units or more, best first (`tribute_paid`, R7318000): one step in, the
play reads as the Units it sacrificed.
A unit's "when this attacks" and "after this attacks" hooks count by one attack (R2688000; Frenzy is
none, since the twin below holds it too, R4799002, and its own weight, `keyword.frenzy`, stays 0, 0.5's screen
having shown no gain, R10098000):
`attack_hook_prices` walks the same two turns, within `AI_ATTACK_HOOK_PROBE_NODES`; at the start of each
player's next turn it plays each of that player's units with a hook at the enemy hero, or at the first
target `legal_actions` lists, beside the same attack by the unit's hookless twin (Vanilla, granted its
printed keywords and every other keyword the unit holds, a lent one among them, R4811000; a unit already
Vanilla is its own twin; its text given back before scoring), and prices the controller's evaluation
after the one attack less after the other, each crystal gained at `next_turn_mana`; `unit_worth` adds
`AI_EVAL.attack_hook` of it for both sides' units, inside the Brittle share, while the unit may attack.
A Dormant card's "When this awakens" counts by its awakening (R3064000): `awaken_prices` wakes each Dormant
card with a wake trigger on either field, and each Unit with one in the seat's own hand, placed first
(R923001), on a sandbox copy within `AI_AWAKEN_PROBE_NODES`, beside the same wake of its hookless twin, and
prices the controller's evaluation after the one wake less after the other, each crystal gained at
`next_turn_mana`; `slumber_worth` adds `AI_EVAL.awaken` of it for both sides' sleepers, inside the slumber
share, and `GREEDY_EVAL` keeps 0.
An unevolved card's Evolve text counts by its evolution (R4648000): `evolve_prices` evolves each unit on
either field that can still evolve, and each such Unit in the seat's own hand, placed first (R923001), on a
sandbox copy within `AI_EVOLVE_PROBE_NODES`, and prices the controller's evaluation after it less before
it, each crystal gained at `next_turn_mana`, split over the runs its text took (R3536003). The same root
reads the card's road there (`EvolveCondition`) on throwaway copies: its "Evolves when" holding once its
side's empty unit zones are filled, once the seat's own hand gains (0) Cost cards, or once it is left on 1
health, and an event otherwise (its own trigger, a Stack, an enemy's hand). `unit_worth` adds
`AI_EVAL.evolve` of the price, once for each run its text would take now, times how close the card stands:
the share of its side's zones filled, of the free cards it needs that the hand holds, or of its health
lost, and `evolve_event_share` for an event, inside the Brittle share, for both sides' units. A card its
own turn or attack text evolves (the Wasp, Space Invader, Lantern Distiller) counts through that text's
price, the enemy's hand is never probed, and `GREEDY_EVAL` keeps 0.
A unit's text that answers an event counts by one of each event the root can stage (R5247000):
`trigger_prices` takes each unit on either field whose triggers name one, and each such Unit in the seat's
own hand, placed first (R923001), and on a sandbox copy within `AI_TRIGGER_PROBE_NODES` stages each event its
triggers name: a Mr. Vanilla summoned on either side, one destroyed on either side, a Mr. Vanilla and a
Vanilla Rapid Replenish cast by the unit's opponent, and 1 damage dealt to the unit, each beside the same
event with the unit as its hookless twin. It prices the controller's evaluation after the one less after
the other, each crystal gained at `next_turn_mana`, summed over the events; `unit_worth` adds
`AI_EVAL.trigger` of it for both sides' units, inside the Brittle share. R7471000: after them, each awake
non-Unit, non-Trap card the seat can read in either backrow (Warp Disruptor) and each such Field Spell in
its hand, set first, staged alike but for the hit, and `material` adds it once to the backrow card, inside
its Brittle share. A trigger on any other event, a card
that can still evolve (R4648000), a hit that would kill the unit and the enemy's hand are never probed, and
`GREEDY_EVAL` keeps 0.
A Field Spell of the seat's own whose text answers a play counts by its first play of a turn (R7404000):
`play_trigger_prices` takes each one acting face-up in its backrow and each one in its hand it could play now,
set first, and on a sandbox copy within `AI_PLAY_TRIGGER_PROBE_NODES` casts a Mr. Vanilla for the seat on a
fresh turn's log beside the same cast with the Field Spell as its hookless twin. The price is kept apart from
the trigger prices, which can key the same card (R7471000), and `material` adds `AI_EVAL.trigger` of it, never below 0, over the Field Spell's stay (R7319000).
An open quest counts by how far it has come (R9126000): `quest_prices` takes each open quest of a face-up quest
card on either side that can stand partway, completes it alone (`subsystems::complete_quest`) on a sandbox copy
at its controller's turn within `AI_QUEST_PROBE_NODES`, answers the reward's prompts at their best, and prices
the controller's evaluation after it less before it, never below 0. A card its own reward spends (Cull) is
taken off the copy before too, so its standing worth is not charged to the reward. A reward that is an Activate
(In Pursuit of Arcane Dust) counts `AI_EVAL.activation` of one use, and that use joins the activation prices,
which the finished card reads. `material` adds `AI_EVAL.quest` of the price times the square of the progress
the card shows over its goal (R9022000), inside its Brittle share. A goal of 1, a deed, or different costs in
one turn counts nothing; a quest a line opens has no price until the next decision; `GREEDY_EVAL` keeps 0.
A face-down Trap of the seat's own counts by what one reveal gives it (R7322000): `trap_prices` takes each
of its set Traps and Field Traps whose triggers answer an event it can stage, and each such card in its hand
it could set now, set first (R923001), and on a sandbox copy within `AI_TRAP_PROBE_NODES` stages each one:
an attack by a Mr. Vanilla of the opponent's, a Mr. Vanilla and a Vanilla Rapid Replenish cast by the
opponent, one of its own destroyed, the Trap's `chance` tuned to certain and the prompts its reveal opens
answered by their first answer (at most `AI_TRAP_PROBE_ANSWERS`), each beside the same event with the Trap as
its hookless twin; its price is the mean over the events that revealed it. A Mr. Vanilla cast by the opponent
that leaves the Trap armed is followed by another, at most `AI_TRAP_PROBE_ENEMY_UNIT_PLAYS` in a row, the twin
staged with as many, so a Trap that reveals on the second Unit play of a turn (VG #195 Black Hands) is priced
and one the first reveals keeps its price (R7992000). After every Trap's other events it
stages the seat's own casts (R7470000): Mr. Vanillas, and apart Vanilla Rapid Replenishes, one at a time from
a fresh turn log, up to as many of its hand's cards (a hand Trap's own aside) as its next refresh's crystals
pay cheapest first, at most `AI_TRAP_PROBE_OWN_PLAYS`, the revealing cast priced against the twin's from the
same lead-in. `material` adds
`AI_EVAL.trap_reveal` of that price, never below 0, times `reveal_chance` (R1849009: certain without a printed
chance, else one roll for each Unit the opponent could attack with, rolled again for luck), inside the Brittle
share. The reply fires a set Trap on the attacks it plays, never on a hidden card's play, which is why the
price is static. An enemy face-down card is never probed, and `GREEDY_EVAL` keeps 0.
An enemy face-down card counts `AI_EVAL.enemy_face_down` against the seat, plus `AI_EVAL.standing_face_down`
per crystal of the cost it shows (R351) for each of the seat's turns begun since it was set (its public
`summonedTurn`), the first aside, at most `AI_STANDING_FACE_DOWN_TURNS` (`standing_face_down`, R8571000). A line
that reveals or removes it takes that off the ledger with it, so waiting out a trap the seat cannot remove
is not free: sooner or later the AI swings into it, or spends the removal it holds on it first. `GREEDY_EVAL`
keeps 0.
A passed line's Float counts toward the seat's own "Float reduces cost" cards (R3695000): the engine's
`float_cuts_in_hand` reads what the Float took off each of them, and `float_credit` pays
`AI_EVAL.float_discount` for each crystal that went toward one still above the seat's crystals (its
`mana.max`, never the handicap's), in `passed_score` and `replied_score` alike; `GREEDY_EVAL` keeps 0.
An unconditional price hike on the coming turn (IA #123 Cost Injection, IA #144 Total Compromise, IA #225 Root Kit, C+ T-AI-7 Alignment Tax) counts in `coming_refreshes` as harm against that player's next-turn crystals (`coming_cost_hike`, R5122000): each crystal of the hike is priced at `next_turn_mana` times `AI_TAXED_PLAYS` (1), weighted by `cost_hike` in `AI_EVAL` (1.0), and preserved across reply scoring in `replied_score`; `GREEDY_EVAL` keeps 0.
An acting price Aura (`Script.cost_aura`: IA #58 Overclocked Core, IA #129 Signal Jammer, C #68 Small Card Lobbyist) and an "until used" price rule still waiting (C #2 The Trickster, Core #77 Professor Curvature) count at the end of `score_board`, the seat's side less its opponent's (`price_auras::price_rules_worth`, R9125000): the crystals they take off each side's next plays, at `next_turn_mana` times `price_aura` or `waiting_discount` (0.5 each in `AI_EVAL`, 0 in `GREEDY_EVAL`). The seat's hand is read card by card, over the `AI_AURA_PLAYS` (2) cards the Auras move most; the opponent's by its size alone, a rule that reaches only some cards at `AI_LIMITED_PRICE_SHARE` (0.5). It is no part of `coming_mana`, so a source the reply kills keeps no credit.
A Lock on the opponent's empty unit zones (Meditative #98 Showdown, IA #125 Zone Lock, S #3 Meteor) counts in `coming_refreshes` for the seat's opponent only, before its turn starts (`locked_unit_plays`, R5353000): of the `min(hand, AI_LOCKED_PLAYS)` (2) plays its coming turn is expected to make, those beyond its open unit zones are lost, each priced at `next_turn_mana` times `enemy_zone_lock` in `AI_EVAL` (2.0), and preserved across reply scoring in `replied_score`; the seat's own Locks are never read, and `GREEDY_EVAL` keeps 0.
A Lock there that lasts also counts in `material` (`lasting_locks`, R9571000), so the AI uses C+ #34 Memory Leak's free Lock from the start: an empty zone's counts 1, a filled one's `AI_FILLED_LOCK_SHARE` (0.5), and their sum `held` shuts `held × (held + 1)` over 30 of the row, so each Lock counts more than the one before. That share is priced at `next_turn_mana` times `enemy_lasting_lock` in `AI_EVAL` (0.5) for each turn of `Prices::stay_turns`, each at `stay_turn_share` of the one before. Locks a card lifts count nothing here: those a pending Meditative #98 Showdown lists (R945) and those a VG #126 Entrench on that side remembers (R7777001). Nor do backrow Locks, those in the void or the hole, or the seat's own. It is no part of `coming_mana`, since the Locks outlast the reply, and `GREEDY_EVAL` keeps 0.
A Nerf on a card in the enemy's hand counts against that player in `material` at `enemy_hand_nerf` (0.5) a step
(`hand_nerfs`, R5246000): a crystal its `costMod` made it dearer, a `TUNE_STAT_TOTAL` of stats below its face, a
keyword lost or a harmful one gained, a step a number moved the worse way, never a secret Nerf (R1845000) nor what
an Upgrade wrote. Each live `RandomTargetsNextSpell` on a side (IA #130 Prompt Injection) counts against it at
`random_targets` (1.0) (`coming_random_targets`), beside `coming_refreshes` rather than in it, so a reply that
spends one keeps no credit. `GREEDY_EVAL` keeps both at 0.
An enemy Unit a side's own delayed effect marks (R437) banks a share of its `unit_worth` for that side in `material`
(`marked_enemy_worth`), once however many marks it wears: `marked_share` (0.5) for a pending destroy,
`allured_share` (1.5, of the 2.0 a steal swings) for an Allure with room to land (R9517000). Room is the
engine's rule for a steal (`steal_lands`): an open zone of the Unit's row, else an empty Locked one, a GIGA's or
wide Unit's whole span, spent in the order the steals resolve; one with none is a destroy (R4205000).
`GREEDY_EVAL` keeps both at 0.
A card on a side's field whose flags hold `infinite_mana` (S+ #56 Impact Reactor, R3548004) counts for that side in
`material` (`infinite_mana_worth`, R5413000): the crystals it frees (`infinite_mana_freed`: the hand's cost above the
side's `mana.max`, the seat's own card by card without the infinite-mana cards in it, an enemy's by its size at
`opponent_hand_cost`, R185, never below `AI_INFINITE_MANA_MIN_FREED`, 2.0) at `next_turn_mana` each, times
`infinite_mana` (2.0), times each such card's nearness to waking: 1 awake, `slumber_turn_share` to the power of its
Dormant turns left, `slumber_waiting_share` with no countdown (R2380000's shares). A decision reads the freed
crystals once on its probe world (`Prices::infinite_freed`), so no line's own plays move them and keeping a card in
hand earns nothing; outside a decision the term reads the state it scores. `GREEDY_EVAL` keeps 0.
An own hand card under a `costOverride` (R65) reads `hand_cost_delta` a crystal its own price (`own_cost`) stands
from its printed one, each within `hand_cost_cap` (`price_shift`, R7320001), as a `costMod` does; with none, the
`costMod` alone (`cost_shift`).
An own hand card in `material` counts one crystal of its cost less, never below 0, for each its own cost (or its
printed one, if lower) stands past the most crystals the seat can count on (`crystals_past_reach`, R9124000), taken
off a cost at that most, not off `hand_cost_cap` past it (R9280009), 0 when
its price now is within them; a price Aura that leaves it past them moves nothing here or in `price_auras`: the
largest of this turn's `mana.max`, its cap (`MAX_MANA` with its raise, `perm_mod` and the crystals stolen past it) and
`next_turn_crystals`, never the handicap. While any is owed a discount on the card earns nothing. A "Float reduces
cost" card (`float_credit`), a Cast on Discard card, an X cost and a dead Tradable card keep their price, and no
other reader of `hand_card_value` (the mulligan, a library mark, a seen enemy card) reads the reach. The switch is
`hand_cost_reach`; `GREEDY_EVAL` keeps it off.
A Radiant mark, a `costMod` or a `costOverride` a line writes on a card of the seat's own library (core #42
Selective Breeding's rolls, core #28's picks, FvH #114 Kethspiracy's Radiant discount, FvH #3 KY's Pocket Galaxy's
"now costs (2)", R7320001) counts for it in `material` (`library_marks_worth`, R5455000): each library card that
has a `knownAs` record and differs from it by a Radiant face the record does not show, a nonzero `costMod` or a
`costOverride` adds `hand_card_value` of the card less `hand_card_value` of the same card on the record's face
with neither, times `library_marks` in `AI_EVAL` (0.5), since a deck card
may never be drawn. Only the seat's own recorded cards are read, never the enemy's library, and a decision's root
reads 0, since `redact` rebuilds each own library card from its record (R2691000): only a searched line's own
plays write a mark. `GREEDY_EVAL` keeps 0.
A card the searched line shuffles into the deciding seat's own library (S+ #24 Forced Propagation's copies, C+ #36
Conjure Bones' Bone Storms) counts `library_created` (0.5) of its worth times the chance it is drawn: the root's
`expected_turns_left` at `stay_turn_share`, at most 4 draws, over the library's size, capped at 1
(`library_created_worth`, R9090000). A Cast on draw card, which draws again, is worth its whole `hand_card_value` on its
record's face; any other takes another card's draw, so only what it gives past the library's mean card at the root
(`draw_worth`), never below 0; an `AI_HARMFUL_DRAWS` card (Super-Virus, Ancient Curse, Tommy Tempo) 0.
`Prices::created_since` (`CreatedSince`) tells it from a card already there: Created, with a `knownAs` record and an id
numbered from the root's `next_id` on, so a card that goes back in, a redealt deck and a card never shown count as
before, and it names the seat, so the opponent's scoring under the same prices reads no library. The Death and turn-hook
probes carry it too, so a Prime's Death and Sentient Cat Ears' Love Bombs have a price; the other probes do not.
`GREEDY_EVAL` keeps 0.
A card beneath one of the seat's own Stack piles counts `AI_EVAL.dormant_share`, a half, of its
`unit_worth` (`dormant_worth`, R3695001), so the Drone Battleship counts its two lower layers; the
enemy's count `dormant_card` each, and `GREEDY_EVAL` keeps 0.
A card in either graveyard that its owner may still play from there (`playable_from_graveyard`: its own
Flashback, R783012, Sanctum's lent one, R1869003, or a field permission such as Second Wind's, R454)
counts `AI_EVAL.graveyard_playable` of its hand price, the enemy's too, since a graveyard is public; a
spent Flashback counts nothing (R783013). `keyword.flashback` stays 0, so the play is priced once, and
`GREEDY_EVAL` keeps 0 (#2928).
Burn and Toxic count by the ticks still to come over `AI_AFFLICTION_TICKS` of their controller's turn starts
(R3822000, R3540001). `afflicted` takes `AI_EVAL.unit_affliction` of a `health` point off a unit for each
point they will deal it, up to its health, and a Divine Shield they spend costs that share of its keyword
worth; Armor meets Burn, Toxic pierces it, the unit's own cap holds both, and an Indestructible unit takes
none. A unit the nth tick kills keeps `1 − unit_doomed / n` of itself, or its Brittle share if that is
smaller; a Fragile unit's first tick that deals it anything kills it (R5236010), and takes no more of its health
than the one point its worth counts (`counted_health`, R5223001). `coming_hero_ticks` reads a hero's ticks through `HeroHitSteps` and its side's refilled
pools (R4064000), as `afflicted` reads a unit's, and with them the fatigue of the turn draws its deck will not cover over the same turn starts (`coming_empty_draws`, R9738000: the seat's own
draws a turn, draw limits and Armor wear included; nothing for an immune seat, under a face-up Infinite Reserves, or while the deck outlasts them), leaving it at least 1 life, and `hero_side` loses `hero_affliction` of that life's cost on the hero curve; the enemy's also counts
at `enemy_health`. The reply already plays one tick a side. `GREEDY_EVAL` keeps all three at 0, and the
learned features leave both counters out until a refit (R3535002).
While a Feng Shui acts on either side (Meditative #40, R984), the seat's next face-up play counts by the
verdict its last element gives it (R3951100): `feng_shui_outlook` takes, of the cards in the seat's own hand
a Feng Shui would judge, the best verdict `subsystems::feng_shui::verdicts` gives one now, a reward at what
the card would gain in hand as Radiant (`hand_card_value` of its Radiant copy less its own) and a punishment
at every judge's hit on the hero curve, life held at 1 or more, and `material` adds `AI_EVAL.feng_shui_outlook`
of it. The best alone, since only the first play is judged by that element, so a hand of rewarded cards is no
reason to hold them back; the turn's own verdicts the search already plays through `reduce`. In tier 2 of the
move order a play its card would be rewarded for comes first and one it would be punished for last, each group
by cost (`Auspice`), so a level's `branching` cut keeps the play that chains the elements, and the seat's last
element is part of `search_signature`, so two orders of the same plays that end on different elements stay
two positions; with no Feng Shui acting neither changes. `GREEDY_EVAL` keeps 0.
Its Cry adds the one Auspicious Rock it gives, so the outlook counts no Rock to come (R9280007). While a Feng
Shui of the seat's own acts, a play no Feng Shui judges whose element generates another hand card's is a bridge (`Auspice::Bridge`), tried after
the rewarded plays and before the other plain ones (R4783041).
A Tradable card in the seat's own hand whose own cost is above the crystals its next refresh brings (this
turn's `mana.max`, one more while its crystal count under the cap, `mana.max` less `perm_mod` and the crystals
stolen past the cap, is under `MAX_MANA` (R4812000) raised by the seat's `mana_cap_bonus` (R5223000), moved by
the rider; never the handicap) is dead
(`dead_in_hand`): `material` holds it at `AI_EVAL.dead_tradable_discount` off its hand price, and its Trade
is tried before the plays, so a line can play what it draws (R4154400). S #89 Spice in the seat's own
hand is priced as any (1) card, and the Credits it pays as it is played or discarded count at
`market_credit` once gained, as a Resource's do (R4410001). A permanent a Living Bomb (`AI_PLAGUE_BOMBS`) will destroy at its controller's next
turn start (`plague_doomed`: a Plague Counter, not Indestructible, and the bomb's hook that fires then
registered where the engine's `trigger_holders_with_hook` finds it) keeps Brittle 1's share, its counters
banking nothing, and a placement prompt under one tries the enemy's permanents first, every answer when
auto-answered (`plague_aims_first`, R4154402). `GREEDY_EVAL` keeps all three off (its `brittle_discount`
is 0).
It re-plans after every action, so a
lethal the solver proves is played trimmed to the actions it needs
(`trim_lethal`: its shortest suffix that still wins on every determinization, then less each other action
it still wins without, R1965000; none, when the budget or the clock stops the trim before it has that
suffix). A free play (a (0) Spell back from the graveyard under In Too Deep's reward L, R454, or The Coin)
could otherwise open the same lethal at every decision. Each line tries its moves in move order
(`candidates.rs`): attacks on the enemy hero, kills the attacker survives and each attacker's best kill
(its target, or with Cleave a neighbour, #1821) at an even trade or better by the opponent model's own
read (`reply.rs`'s `trade_value`, #1779), these three ranked together by that model's values, best
first, ties in that order (#2825): a kill by `trade_value`, a hit on the hero by `face_value`
(`reply_face_value` of what it deals through the hero's Armor, plus the Armor of its own it wears, R5310000, its crit and first-attack rider counted, R9321000, plus a Lifesteal attacker's heal of it
unless the hit is lethal, #3858), and every hit on the hero first while
the seat's ready attacks reach the face together (`ready_gap`); then the Trades of dead Tradable cards (R4154400), the plays round-robin, answers,
then a held card's Trade (any other Tradable card is kept for its play, R7403000), each Disenchant (R7760022), the
buys at the Marketplace (R1853004), the other attacks, position switches and End Turn; the root expands its first `root_branching` and each deeper step
its first `branching`, End Turn always among them. Inside one card's plays, each way of being played (its
X, Embiggen, Equip, face-down set, Tribute set) gets its first variant before any way gets a second lane or
target, the dearest way first, then the cheapest, then the rest dearest first, Tribute sets cheapest units
first (#1778). With `AI_EVAL.cleave_board_read`, a Spell with Cleave's enemy picks and its other picks are
each sorted, stably, by how many permanents the pick and those beside it hold (the engine's
`query::permanents_beside`, R2198003), most first (`cleave_spread`, R6714002). Its root tries a play in every distinct placement (the zones beside its lane and
across it, a zone a GIGA covers read as the GIGA, and the half of a slashed board its lane is on,
R4799001), each in its lowest lane, or its midlane lane when it has one, which a Cry may read (R2203001);
deeper levels, the lethal solver and the reply try the first `AI_SEARCH.zone_variants` (#1635). The beam
drops an open line whose position an earlier one reached (two orders of the same moves into the same lanes
are one position). A position also holds the last Spell played while a card that copies it (C #57 Echo) is
in the seat's hand or graveyard, and each unit's Blood Bonder chain; its units' lanes include a Dormant card's
lane and an animated card's home zone (R4808000). It holds, each while there is one, what a Unit was given that
its view does not show (a running containment, granted abilities and tags, the Heroic options it resolved
with, its attack ramp, the first-attack rider of an attack that waits on a prompt), a side's tripwires, lane
sigils and bulwarks, and the slashed lane, so containing one enemy Unit and
another are two positions; `simulate.rs`'s tests list every card and side field as signed or left out with a
reason, so a new one does not build until it is judged (R8786000). A card off the field signs its buffs and granted
keywords, each only when it holds some and the keywords sorted (`sign_grants`,
`AI_SEARCH.hand_grants_signed`), so which hand card an S+ #100 Plesiosize or an S+ #23 GIGA-ify went on is
part of the position, for the beam, the lethal solver and the concession check's walk (R4793000). It signs its
Vanilla mark and its Brittle count too, each only while held, so a Radiant C+ #9 Silence on one backrow card and on
another are two positions (R8786000). The beam's own signatures (`SignatureParts::since`, `lane_free_since`) also say
the cards made since the root in the seat's library, counted by definition and face, while there are any, so Forced
Propagation on two cards is two positions (R9090000); the solver's walks score no library and leave them out. A line that differs from an earlier one only in where its cards stand is a lane variant
(#1797; R4132000: a backrow card's lane, and which side of a standing unit a new one goes, included, read off
`lane_free_signature`, which sorts each side's units and backrow cards and leaves out its empty zones): the
evaluation reads no lane but through a unit's stats, which that signature keeps, and a Cleave unit's
neighbours (R6714000), so it takes no place in the beam, but when the beam keeps the earlier line, the first `AI_SEARCH.zone_variants` - 1 of them end their
turn where they stand after it, below that line on a tie. So the placements the beam tries reach the reply,
which prices a Cleave into a unit's neighbours; a lane the reply scores the same as a better one of that
play is not a finalist of its own. The beam
also drops an idle cast (`simulate::idle_cast`, R9739000): a play that paid mana and changed nothing but its card, the
mana and the play's own records, read against the state it was cast from, or, when it ended the turn (R82), against the
state that line's End turn reaches, so such a line is filed and taken out once End turn is simulated
(`drop_idle_casts`). It spends no node. The
lethal solver's visited set reads a position with its units' lanes, as the concession check's walk does
(`simulate::position_key`, R4806000): a play tried in two lanes reaches two positions, so a lethal that
stands only in the second (across a slash, outside The Gauntlet) is found. Position
switches are the last tier of the move order, so a level's `branching` cut drops them from a busy board;
the first `AI_SEARCH.position_switches` stand-downs (Attack to Defense of a unit an enemy unit that could attack it next turn would kill and survive, `kills_and_survives`; R2021000) it cuts are
kept (#1759), so a unit that cannot win its next fight can stand down however many earlier moves the board offers. While the
opponent's board threatens lethal (`face_threat` reaching the seat's `effective_life`, less the pool's coming
loss in a Duos duel, R4188000, where the evaluation's `lethal_threat` applies), up to `AI_SEARCH.position_switches` more switches to Defense Position that lower that
threat are kept after them, stand-downs or not (`wall_switches_priced`: each tried on a copy of the state with the unit's
position set, the least threat left first; #2976, R2976000). Past that point the evaluation's threat term
keeps a slope: each point of `face_threat` past that life costs `AI_EVAL.overkill_per_damage` (3.0) on top of
`lethal_threat` (R6828000; 0 in `GREEDY_EVAL`), so a wall, a kill or a heal that lowers a lethal threat without
ending it scores above standing still, and the beam keeps the first step of a block that takes two or more (two
walls, or a kill and a wall), where the flat cliff dropped it for a face attack. The reply's walls
(R4187000) are judged by the same evaluation, so the opponent's partial walls count too. An action the
true state refuses (a cost no determinization could see) is never submitted: `submitted` sends the
first action of the next finalist the true state accepts, best mean first, with the search's reason, and
only when none is accepted falls back (`DecisionReason::Fallback`) to `replacements_for`'s endTurn, answer
or other legal action (#1575). A trial that panics is refused too and counted in the decision's
`sim_panics` (#1429), so it fails the gates; a refusal counts nothing.

R4792000: while a Mayor acts (R1200) `legal_actions` lists one attack per attacker, naming
`RANDOM_ATTACK_TARGET`, and the engine draws its target. Such an attack is worth the mean of a hit on each
target it may draw (`candidates::drawn_attack`: `attack_targets`, each as likely, a hit on the hero by
`face_value` and on a unit by `trade_value`), in the reply's `ranked_attacks` and the move order's
`front_value` alike. The move order puts it with the attacks on the hero when the enemy hero is its only
target, otherwise with the even trades when some draw hits the hero or kills and the mean is 0 or more
(`Drawn::even`), otherwise among the other attacks. `ready_gap` counts it only when the hero is its only
target (`draws_only_hero`), and only then does `face_is_lethal` make its hit the win. A Radiant Mayor's
Lucky (R1201) is not read. `AI_REPLY.drawn_attacks` off prices it at nothing and counts it on the hero,
as before.

`decide_styled` is `decide` under an `AiStyle` (R1452), the server's ladder bots' strength knob beside
their budget: a `missed_lethal_chance` to pass over the lethal line the solver found (the search then
keeps off every line that wins this turn, `lines_missing_lethal`, or it would find the same lethal),
and a softmax
`temperature`, in evaluation points, over the finalists' means (`pick_finalist`) instead of always the
best. Each takes one draw from `options.rng` when it is above zero and none at zero, so `decide`,
which is `decide_styled` at `AI_STYLE_EXACT`, draws only for its determinizations, as it always has.

R4608000: a finalist whose line won on determinization 0, the one searched, and on no other scored world
(a score above `AI_WON_SCORE_SHARE` of `AI_EVAL.win`) takes its mean on those others (`finalist_means`).
Every other finalist keeps the plain mean, added in world order.
The solver, the hint and the concession check never read the means.

R7066000: when every finalist, scored on two worlds or more, loses (below minus `AI_WON_SCORE_SHARE` of
`AI_EVAL.win`) on every world its R4608000 mean counts (`plays_for_outs`), the finalists whose line on
determinization 0 rolled or moved the seat's library (`unstoppable.rs`'s `sure_step`) are scored on up to
`AI_LOST_EXTRA_WORLDS` extra worlds, drawn from `options.rng` after the first ones, each only while the nodes
left pay for it; every finalist is then ranked by its share of worlds not lost, then its plain mean
(`pick_out`). The test takes no node and no draw, so a seat not lost decides as before. Each extra world
counts in `determinizations`, each finished one in `worldsScored`.

## The lethal hint (R2102000, R2291000, R7233000)

```rust
pub fn lethal_hint(state: &GameState, seat: PlayerId, should_stop: Option<&dyn Fn() -> bool>) -> bool;
pub fn lethal_hint_counted(state: &GameState, seat: PlayerId, should_stop: Option<&dyn Fn() -> bool>, tally: &dyn NodeCounter) -> bool;
pub const LETHAL_HINT_SEED: &str;                  // "ai:lethal-hint"
pub const LETHAL_HINT_DETERMINIZATIONS: usize;     // AI_BUDGET.determinizations
pub const LETHAL_HINT_NODES: usize;                // AI_BUDGET.lethal_nodes
```

Whether `seat` has a sure win this turn by what it can see, for the lethal hint of every game the
practice worker plays against the AI (§9.9): the practice worker asks it for the human's seat. Like `decide` it reads the true state only
through `redact`, so two states that differ only in what the seat cannot see give one answer. It
fills the redaction in as `LETHAL_HINT_DETERMINIZATIONS` worlds drawn from `LETHAL_HINT_SEED`'s
stream, a stream of its own (never the match's or a caller's), and answers whether `find_lethal`'s
walk proves a line that wins on every one of them within `LETHAL_HINT_NODES` nodes. R7233000: that walk
takes only sure steps (`unstoppable.rs`'s `sure_step`, for `seat`, on every world): a step that draws a
random number, moves `seat`'s library or rolls the board back is a dead end, so a win that needs a roll or
a draw to fall well keeps it dark. `find_lethal` itself, and so `decide`, walks every step. It is false outside
`seat`'s own main phase with no prompt open, once the game is over, when the search panics, and
when `should_stop` (the browser's clock, as the AI's) stops the search before it proves a line.
`lethal_hint_counted` answers the same and counts each panic it caught, in a simulation or around the
walk, on `tally` as the one-ply probes do (R7672000); `lethal_hint` is it on a fresh tally.
`decide` never calls it, so it changes no decision and no game. Its moves are the solver's, so a Created
Spice the human holds stands beside their other moves rather than alone (R7234000).

## The unstoppable lethal (R2660000)

```rust
pub fn unstoppable_lethal(state: &GameState, seat: PlayerId, should_stop: Option<&dyn Fn() -> bool>) -> bool;
pub fn unstoppable_lethal_counted(state: &GameState, seat: PlayerId, should_stop: Option<&dyn Fn() -> bool>, tally: &dyn NodeCounter) -> bool;
pub const UNSTOPPABLE_LETHAL_SEED: &str;                // "ai:unstoppable-lethal"
pub const UNSTOPPABLE_LETHAL_DETERMINIZATIONS: usize;   // AI_BUDGET.determinizations
pub const UNSTOPPABLE_LETHAL_NODES: usize;              // 2 × AI_BUDGET.nodes, the whole check's
pub const UNSTOPPABLE_LETHAL_REPLY_NODES: usize;        // AI_BUDGET.lethal_nodes, one proof of the opponent's lethal
```

Whether `seat`, at its own turn, faces a lethal showing on the opponent's board that nothing it does
this turn stops. Like `lethal_hint` it reads the true state only through `redact`, and it counts only
what shows: the opponent's hand, face-down cards and unrevealed secrets are taken out, so no unseen
trap stops the seat's answer and no unseen card or guessed secret makes the lethal (a secret's reward
finds no choice and does nothing, R4796000). It fills the rest in as
`UNSTOPPABLE_LETHAL_DETERMINIZATIONS` worlds from `UNSTOPPABLE_LETHAL_SEED`'s stream and, on each,
plays every line of the seat's turn through the engine (every legal action but R84's and the
mulligan, "end turn" first, a position once), and for each line that hands the turn over asks
`find_lethal` for the opponent's lethal on the board alone, the card it drew dropped, then plays that
line again. It holds only when every line on every world ends lost. Every doubt answers false: a cut
walk (`UNSTOPPABLE_LETHAL_NODES`, `should_stop`), a failed step, a step that rolls the game's random
numbers or moves a card of the seat's library (one outcome of a roll, one guessed order, could hide
the escape), a step that returns the board to a snapshot (its `rolledBack`: the worlds' board history
is one stand-in snapshot, the field as it shows, for the one `redact` drops, so a seat that can play a
Rollback plays on, R4796000), an opponent's lethal that rolls, moves a card of its own library or opens a prompt for
the seat, a panic, and every moment but the seat's own main phase with no prompt open. A turn that ends with the
Marketplace open ends without it, so the opponent's turn start rolls no offers (R1853000), and a lethal
that needs the opponent's turn to end is not counted: both err only towards playing on. `decide` never
calls it; the ladder bots ask it before conceding. `unstoppable_lethal_counted` answers the same and
counts each panic it caught, in a simulation or around the walk, on `tally` as `lethal_hint_counted`
does; `unstoppable_lethal` is it on a fresh tally.

## Budgets

A decision's cost is counted in nodes: one node is one `reduce` call the AI makes, the reply's
included, or one turn hook its root fires (R2477000, R2565000). A step whose `reduce` does far more work than most is charged extra nodes up front
(`surcharge_nodes`: a play that ranks every shipped card, an attack an armed My Pawn would answer, one
its own projection calls lethal (`subsystems::is_lethal`, R4809001), a fused card holding either, and a
play the other side's Pareto Optimality judges, per card held; #1240),
and once a step has run, for each such card it cast without playing it, from a graveyard or at random
(`announced_surcharge_nodes`, read off its `cardAnnounced` events; #1347).
While a Scout (VG #114, #115) stands face-down, any step that leaves a main phase open pays
`judged_card_nodes` for each card in the hand it judged, once it has run (`scouted_surcharge_nodes`, R8000001).
Once it has run, a step also pays `AI_SEARCH.catalog_discover_nodes` for each whole-catalog Discover of a
`catalog_discover_def_ids` card (Half-True Craft a Card) it ran: once for a Discover it left open, and
`catalog_cast_discovers` times for each cast of one it announced without playing it (R8127000).
A Play or reveal of a `playable_first_def_ids` card (Zephrys Zealotism) pays `playable_first_nodes` up front on top of
the ranking's, and an unpaid cast of one after the step, for the playable-first deal (R8417000). A step that leaves a
new Discover of an `expensive_def_ids` card open, when neither its action's up-front charge nor an announced cast
paid for the ranking (an answer to a Zephyrs' half prompt or to its Discover), pays `expensive_def_nodes` after it
(R8417001). A decision's turn-hook probes fire a `turn_scorer_def_ids` card's Start of turn once for each controller,
noted in its `SimMemo`: the stay probe's chained firings and later probes leave it unfired (R8417002).
A step whose surcharge the counter cannot pay is refused in the beam (`simulate` answers `Some(Err)` and
the beam tries the next), but cuts the opponent's reply (`simulate_reply` answers `None`, as for a spent
counter: `reduce_for`, `best_try`), since a skipped reply step reads as an opponent who passed it up
(R4809000). A finalist's replay on another determinization (`replay_line`) that meets such a step it
offers answers `None` too, so `decide` leaves that world out for every finalist alike, rather than
scoring the line as the turn that held the card (R7236000).
The lethal solver's first walk, depth-first on `AI_SEARCH.lethal_quick_nodes`, skips such a
step too (`simulate`'s refusal is `UNPAID_SURCHARGE`), and a line whose replay on another
determinization meets one, but then ends cut rather than searched, so the best-first walk still runs on
the rest of the solver's allowance (R4807000).
Such a step, once run, is kept for the rest of its decision (`SimMemo` on the root counter, at most
`AI_SEARCH.memo_steps`), and the same step from the same state, nonce records aside, is answered from
it without the engine, its nonce record rebuilt as the engine builds it and its nodes charged as before,
so the search and its decision are unchanged and only the time it takes falls (R3575603).
The steps the lethal solver's walks take from a world are kept too (`SimMemo::walk_from`): its best-first walk and the
beam, which start from the same world, read a line already walked instead of stepping it again, their nodes charged
as before. All of the quick walk's are kept and then the root's own alone, since a state is about 144 KB: keeping
every step made a game 2% slower than that, not faster. The beam takes a kept step out, and `forget_walk`
drops the rest.
A prompt answered ahead inside a simulation (`best_auto_answer`: the other seat's in a step, the
reply's, and the beam's look past the seat's own; #891, #1112), but the seat's own question it works
out (`worked_step`, #2929), tries at most
`AI_SEARCH.max_auto_answer_options` answers, one node each: all of them, in `action_key` order, when
there are no more, and otherwise that many drawn from the whole set on a stream of the world's seed
and the prompt's id (`AI_SEARCH.auto_answer_seed`; #1382), so neither a late place in the list nor
its order keeps an answer from being tried.
A beam child whose step, its own prompts answered (`own_prompt_answered`), handed the seat a card it did
not hold below its printed cost (`added_below_printed`) ranks at the better of holding that card and playing it
at once (`added_play_score`, one more node from the same counter), whatever card made it, so Core #99 Craft a
Card's fused (0) card is played on rather than cut a step in (R7321001, `AI_SEARCH.added_card_play_read`).
Every simulated step goes through `reduce_unpiloted`, which leaves a turn the autopilot owes
(Cognitive Offloading, R1183002) owed instead of playing it by a search inside the step, a turn My Pawn's playout ends included: a line
that hands a turn over is scored where that turn begins (#1337).
One evaluation (`evaluate_priced`) works out each Unit's view once (§10.4's layers, every aura applied) and lends it
to all that ask: its worth, its threat, its crits and Pierce and the Taunt walk (`AuraTable::with_units`, which lives
for that call alone, #8787). An altered copy, such as a Reborn body or a Unit with its Burn taken off, is read
afresh. A side's graveyard is read in one pass through that table (`playable_in_graveyard`), a Taunt walk reads the
hero's Armor, divisor, cut and cap at its first hit on the hero alone (`HeroHitSteps`), and the turns left are
estimated only for a side holding a max mana upkeep (#8928). A beam child's two signatures come from one build of its
parts through one such table (`SignatureParts`), and its line keeps the lane-free one.
`AI_BUDGET` is what the browser plays with; `AI_GATE_BUDGET`, the 1v1 gates' and the sweep's, is the
same budget, so both measure the AI that ships. The Duos gate plays its AI team at `DUOS_GATE_BUDGET`,
which is `DUOS_AI_BUDGET`, the budget the server deals every AI-played Duos seat (R6467000). The same state, seed and budget always give the
same `Decision`. The browser's wall-clock cap arrives as `should_stop` (the WASM binding's deadline),
which ends the search early with the best line found. R3498000: every host with a clock also passes
`wrap_up`, fired at `AI_WRAP_UP_SHARE` of its limit (`wrap_up_after_ms`), which stops the beam's slice
of the counter and skips the payoff line R3696000 adds: the beam's open lines end their turn and the reply and the other determinizations
run on until `should_stop`. R4801000: it is first polled once the beam has tried every move at its
root (`NodeCounter::end_root`), however many nodes those cost (a surcharged play, its auto-answers),
so a wrap-up that fired before the beam still leaves it lines, the root's End turn among them.
R4604014: so is the slice's own limit (`create_beam_counter`): the root's moves draw on the decision's
counter however many nodes they cost, so a root move dearer than the whole slice still closes a line;
the decision's own limit and clock still stop it.
R4791000: a beam whose slice refused a node, to its budget or the wrap-up, closes on its stop only the
frontier line the stop cut short, those after it and the children (a line it finished expanding filed its
End turn already), and ranks a line whose End turn was refused, open in the seat's main phase, as a passed
one, its hand eval less `AI_EVAL.unspent_mana` a crystal (`closed_score`); `decide` then ends the turn of
each such shortlisted line on the decision's own nodes before `reply_score`, and a node refused there ends
the replies. A beam its slice never refused decides node for node as before (`AI_SEARCH.close_cut_lines`).
`SearchStats.replied` and `worldsScored` say how far they got, and
`Decision::fell_short` names a decision that left its finalists unscored on a sampled world. With no
clock, or a wrap-up that never fires, a decision is node for node what it was.

R7318001: the width that scales a decision's budget down (`fat_width`, R2575000) counts a Play's Tribute
sets as one candidate in each placement (`counted_width`): which Units a play sacrifices makes no
step dearer. R9185000: a Play that carries an X counts once in each placement too, whatever its X, modes and
targets; a Play without one still counts each of its modes and targets.

R9185000: `plan` runs `decision_prices` on a slice of at most `1 / AI_PRICING_SHARE_DIVISOR` (2) of the
scaled nodes, since the probes' own caps add up to more than the 150 of `AI_SEARCH.fat_min_nodes` and could
leave the solver and the beam none. What the probes do not spend of it goes to the search, and a probe group
the slice cuts keeps the prices it has. At `AI_BUDGET` and `DUOS_AI_BUDGET` the slice (600 and 300) is past
those caps, so a decision of ordinary width is node for node what it was.

R4788000: on a decision whose budget was scaled down (a width past `AI_SEARCH.fat_reference`, R2575000),
the lethal solver has a reach, the caller's own `lethal_nodes` (at most its `nodes`, R4802000): its walks
spend the scaled allowance as before, and past it the best-first walk goes on only from a position whose
ready attacks already reach
lethal (`ready_gap` at or under 0), and the proof on the other determinizations of a line that won on the
first is always finished (`find_lethal_reaching`). What the walk spends past the scaled allowance is added
to the searched section, so the beam and the replies keep their nodes, and no decision passes its caller's
`nodes`. A state of ordinary width, and a wide one whose walk never reads as lethal, decide node for node
as before; `lethal_hint` and `unstoppable_lethal` call `find_lethal` and have no reach;
`AI_SEARCH.lethal_reach` off stops every walk at its scaled allowance.
R5119000: among open positions of the same gap above 0 and the same depth, the best-first walk takes
first the one whose ready attacks leave the enemy hero least were no Taunt standing (`Gaps::taunt_free`,
read through an open prompt, whose answer spends no attack; `AI_SEARCH.lethal_keep_attacks`), and once
it has tried `AI_SEARCH.lethal_dive_moves` (75) moves at and below one child, from positions no closer
than that child's parent, it sets the child aside: the open positions below it come after the others of
their gap. Both off are the walk before it, node for node.

R4447000: `decide` replays each finalist's world-0 line on the other determinizations with
`replay_line`, which says whether the line was cut there: whether it met a step that world does not
offer (a card the line drew is another card there, since each world shuffles the seat's own library,
or a random effect rolled otherwise), an answer to the seat's own prompt (#1636) aside.
`SearchStats.replaysCut` counts those cuts over the worlds every finalist was scored on. With
`AI_SEARCH.replay_fill_steps` above 0, a cut replay drops the rest of its line and plays that world's
turn on greedily (`fill_turn`: up to that many steps, each the best by `static_score` of the first
`branching` candidates that are not endTurn, taken only when it beats standing still, never one that
leaves the seat's own prompt open or an idle cast, R9739000), on a slice of `steps × (branching + 1)` nodes, which `decide` keeps
back beside each other world's reserve. It ships at 3 (R4697000), so `decide` keeps up to 126 more of
`AI_BUDGET`'s 1,200 nodes back from the beam (21 for each of three finalists on two other worlds); at 0 a
cut replay ends its turn where it stands and a decision is node for node what it was before R4447000.

`decide` splits the nodes left after the lethal solver in two (step 6, `beam_split`). The reserve is what
the finalists need (each one's replies and its scores on the other determinizations, R4447000's fill
slice included), capped at `1 / AI_FINALIST_RESERVE_DIVISOR` of the nodes left (`AI_FINALIST_RESERVE_DIVISOR`,
2, an integer division); the beam's slice is what is left after the reserve. At `AI_BUDGET` the finalists
need 240 of 1,200 nodes, under the cap, so the cap is idle; it binds on a budget scaled down for a wide
state (R2575000), where it decides how many nodes the beam gets and how many the replies get.

## Decks and the shadow ban (R184, R186, R390, R1370, R4784000, R1390, R817000, R976000, R6368000, R8416000, R9288000)

`build_ai_deck(rng, size, &AiDeckOptions)` deals `size` distinct non-token ids from every set by
weighted sampling without replacement (`AI_DECK`), leaving out `SHADOW_BAN_IDS` unless `banned` says
otherwise. `lean_set` (R1370) names a set at least `AI_DECK.lean_min_share` of the deck comes from, a
hard floor kept together with the units' and the theme's; absent, the draw is the one it always was,
except that a card which would leave the theme's and the units' floors out of reach together is drawn
again from the same roll (R4784000), so only a deck that lost the units' floor deals differently.
`build_ai_deck_traced` also counts the picks that floor forced, the measurement `lean_boost` was
chosen by. Every deck holds at most `AI_DECK.max_quickdraw` (2) Quickdraw cards, an `include`d one
counted and always dealt, and Quickdraw is never a theme (R817000). `gated_sets` (R1390) names the sets the draw never deals from: its default is the soft gate
`AI_DECK_GATED_SETS` in `src/config.rs`, so every AI deck holds none of them whatever ships or a
thread previews, and a lean on a gated set leans on the newest ungated set that ships (`ungated_lean`).
A player's random deck passes `Some(vec![])` beside `banned: Some(vec![])`; an `include` still forces a
gated card in by name. Emptying the list lifts the gate and deals every deck as before it, which issue
#732 did once it had measured the AI on the Meditative set, the list's one set until then. It held the
Stinkyscape set from its release (issue #1884) until issue #1885 measured the AI on it: gating a set that
ships before the AI is trained on it is listing it there. It held the Stinkyscape+ set from its release
(issue #3573) until fullsend 2's sweep of record measured the AI on it (issue #3574, R3574000), and the
Felinors vs Humans set from its release (issue #5222, R5222000) until wave 2's sweep of record measured the
AI on it (issue #5223, R5223002), and the Stinkyscape++ set from its release (issue #5677, R5677000) until
wave 2's sweep of record measured the AI on it (issue #5678, R5678002), and the Vainglorious set from its
release (issue #8144, R8144000) until wave 2's sweep of record measured the AI on it (issue #8000,
R8000000), and the Vainglorious+ set from its release (issue #9663, R9663000) until its sweep of record
measured the AI on it (issue #9664, R9664000). `format`
(R6368000) names a format of the engine's `FORMAT_TABLE`: only its sets' cards are dealt, on top of the
gate, exactly the deck and rng cursor that gating every shipped set outside it would deal, and absent it
deals from every set as before. A `lean_set` or an `include` outside the format is refused (a panic), and
a lean on a gated set of the format leans on the format's newest ungated set (`ungated_lean_in`), never
on one outside it. The floors give way on a small pool as they do on a gated one. No deal is shaped: the unban lane's dealt-quality table and the option that read it are
removed (R4702001), so practice, the quality gates and both seats of an arena deal by one rule (R976000).
A sweep timeout counts a decision re-timed over `AI_SWEEP.decision_ms` × `retime_margin` (1.25, 2,500 ms)
and, apart in `capped_games`, a game past `max_actions` (R5248000); the reason prints the two apart.
A face pass 2 never played on `ban_affordable_turns` (6) playable turns is banned `neverPlayed` only
when no play was unlikely at the rate its other face was played at that tier, `(1 - p)^n` at or below
`AI_SWEEP.never_played_odds` (0.05), and is watched otherwise, its reason giving the odds; with no such
rate (the other face never played, or on fewer than 6 turns) it is banned as before (R8416000). Pass 2's
filler deals only base faces, so a Radiant face has only its own 24 games to speak for it.
A card on a hold list (`AI_LAST_RESORT`, `AI_HELD_WHILE_DOOMED`, `AI_HELD_UNSUPPORTED`) is never flagged
`neverPlayed`, at any strength, face or tier (R10405000): listing a card there also exempts it, so a hold that
never releases shows only in the hold's own scene tests and in the report's counts. Its other flags stand.
A player's random deck is `AiDeckOptions::player()`: nothing banned, no gate, and `primed` (R9288000). Its
first `AI_DECK.primers` cards (`primers_leaning` beside a `lean_set`) are each of another set family, and
each pick after them draws a set evenly, a primed family weighing `primed_boost` sets until the deck holds
`primed_cards` of it, then a card of it by the weights above; a leaned set stops at its floor. It adds no
rng draw, and an unprimed deal, every one of the AI's own, is what it was.
`src/shadow_ban.rs` holds `SHADOW_BAN` (each card with the sweep flags that banned it) and
`SHADOW_WATCH` (cards found at risk and cleared). Both are decided by the sweep, never by hand, and
never copied in by hand either: `cargo jackioh sweep --write <report>…` rewrites the file's header block
and both tables from the reports of record (`training/history/sweep-<date>.md`, the output of `--report`,
oldest first), and `cargo jackioh sweep --check` and a `jackioh-tools` test fail on any difference.
A card takes the row of the latest report that lists it, in either table (R1186000), and none when the
latest report to sweep it cleared it (R1675000); `SHADOW_BAN` keeps the rows of the sets with a shadow-ban share in the set table
(`crates/engine/src/wire/catalog_types.rs`): Meditative, Meditative+, Stinkyscape, Training Grounds,
Stinkyscape+, Felinors vs Humans, Stinkyscape++, Vainglorious and Vainglorious+,
less `SHADOW_UNBANNED`, the unban lane's removals (`--write` takes none out but those and the cleared).
The ban governs AI deck
building and nothing else: a banned card stays legal for every player. Since #732 the ban holds
Meditative cards only, at most half of the set (R732000), and since #1186 Meditative+ cards too, each
set held to its own half (R1186000), and since #1885 Stinkyscape cards, at most a fifth of them
(R1885000), and since #2203 Training Grounds cards, at most half of them (R2203000), each set's share
written in its row of the set table and its ceiling that share of its non-token cards (R3114001): no
sweep, lane or person adds a card of an
earlier set, and the unban lane, retired by #4701, only ever removed entries.

**When it is swept** (R1678000): every push to `main` that moves `generation.json`'s `generation`
(every promotion writes it) or adds a set to `SHIPPED_SETS` starts a sweep of record on GitHub's
runners, `.github/workflows/sweep.yml`. `cargo jackioh sweep --due <base>` names the cards: the bans and
the watched cards of the sets the ban may hold when the AI changed, every non-token card of a set that
ships now and did not. Its report goes under `training/history/`, `--write` reads it last, and a
changed table arrives as a `Patch: the shadow ban swept again after …` pull request with auto-merge
on, `generation.json`'s `shadowBan` and the practice-claim fixture with it. So the sweep after a
promotion may ban a card of those sets again when the new AI is slow with it, within each
set's ceiling; a record `--write` refuses opens an issue for a person instead. A change that retires or replaces part of what the generation names (its evaluation or its search) moves the generation by hand, in lane `hand`, under an issue and a ruling of its own and with no gate numbers (generation 14, R4921000; `training/README.md`, Reading the history); an ordinary fix to the AI keeps the generation.

`FIXTURE_BANNED_IDS` (issue #1113) is the frozen fixture pool: a copy of the table as it stood
when the seeded fixtures were dealt from it. It is never updated with the table; a fixture that
needs a new deal changes its seed instead. R290's tier games, the `cargo test` gate smokes behind
`fixture_game_config`, and the named practice seeds (R265's mulligan
seeds, B34's walk, R677's glitch-swap) and spec 13's URL games deal the AI from it. `gate --full`,
promotion, sweep and live practice keep the live table.

## Matches and the quality gates

`play_match(&MatchConfig, &mut MatchHooks) -> MatchRecord` plays one whole game between two
controllers (the AI, `greedy_action` or `random_action`, §10.7's random policy) and returns its log,
hash and bookkeeping; `play_ai_turn` plays one AI turn out. A turn that reaches `AI_MATCH.turn_actions` (100)
is ended for its player, with no decision asked, so an endless combo still leaves a result (R9700000).
The gates (`AI_GATE`, played by `cargo jackioh gate` through `play_gate_game`) are two matchups (`Matchup::GATES`, R10153000) whose subject alternates seats, every game folded back to its hash. A run of n games
against greedy needs `gate_needed(matchup, n)` wins, which `AI_GATE.measured` alone sets (SPEC §9.9, R8719000, last measured in R9890000);
`hard-vs-easy` counts none (`gate_needed` is `None`) and is held to clean games alone. `ai-vs-random` is no gate: the perf
yardstick and `cargo jackioh trace` still play it.

| Matchup | Subject | Opponent | Full run | Smoke run |
| --- | --- | --- | --- | --- |
| `ai-vs-greedy` | the AI on Easy | greedy baseline on Easy | 37 of 50 | 14 of 20 |
| `hard-vs-easy` | the AI on Hard | the AI on Easy | 4 clean games | 4 clean games |

The perf gate times every decision of one ai-vs-greedy game in a smoke run and six in a full run;
both also time two hand-built wide boards. It holds them within the node budget and under
`AI_GATE.max_decision_ms`, and its four pinned fixtures (`tests/fixtures/pinned-*.json`, #1240; `x-cost-width`
with every set previewed, as the sweep that found it plays, R9185000) under `AI_GATE.pinned_decision_ms`.
Tuning changes the weights in `src/config.rs`, never the floors or the seed counts. The gates see only a broken AI; whether a change made it
stronger is a screen's question (`training/improve.md`, How you measure), and whether the AI is better or worse than an older
version of itself is `cargo jackioh compare-ai`'s (R10153001, `crates/tools/README.md`).

Every gate game is clean (B31): nothing refused or thrown, no fallback, a result, a log that folds to
its hash, and no panic caught in an AI's search (`SearchStats.sim_panics`, summed in `MatchRecord`,
#1429), nor in the greedy baseline's or a skill miss's one-ply probes (R7672000). In the browser such a
panic is a WebAssembly trap that loses the whole decision. A failure names the seed, the seat and the
first message (`Decision::first_sim_panic`, native only).

`play_match` also keeps a `MatchDecisionRow` per AI decision of either seat, per step the random
policy stood in for, and per greedy or skill-miss step whose probes panicked (R7672000), in
`MatchRecord::decision_rows` (R7024000): `at` (the match's action number, the `m{at}` nonce), `seat`, the
decision's `action`, `reason` and `stats` (nodes, determinizations, lines; `None` when the controller
answered nothing, and `reason` and `stats` `None` on a probe's row, whose `action` is the controller's
own), `fallback` and `sim_panics`. A match keeps its first
`MATCH_MAX_DECISION_ROWS` and past them only the rows that fell back or caught a panic, counting the rest in
`decision_rows_cut`, so the flagged rows add up to `fallbacks` and `sim_panics` (with no override hook).
`GateGame::subject_rows` is the subject's own. No count or verdict reads them: `cargo jackioh gate`
(`crates/tools/src/gate_timing.rs`) times each subject decision on the tool side through `play_gate_game`'s
`MatchHooks`, never in this crate, and names a failing game's flagged rows and its slowest decision.

A seat the AI plays has a skill (R747000): `SeatController::Ai { budget, skill }`, the chance in
`[0, 1]` that each decision follows the AI, the rest being the skill miss (`skill::skill_miss_action`,
R2214000): a softmax at `AI_SKILL_MISS_TEMPERATURE` over the greedy baseline's one-ply scores of the
candidates the probe world lists (`decide::probe_world` of `redact(state, seat)`, as `decide` lists
its own, R4216000), read on one determinization of what the seat sees at the shown costs (R762). The
greedy baseline and the miss simulate each candidate on a counter of its own, sized to its one node, its
surcharge and `max_auto_answers` answers (`one_ply_step`, R4799000), so a surcharged play (a Zephrys, a
play Pareto Optimality judges) is simulated whatever the candidates before it took. A probe that panics
is skipped (the miss scores it as standing still), and its panic is counted on the caller's tally too
(`greedy_action_counted`, `skill_miss_action_counted`, `one_ply_scores_counted`, R7672000), which
`play_match` adds to the record's `sim_panics` and `decide_jlards_at` puts in its `Decision`; the
uncounted names pick and draw the same.
`None` is `AI_SKILL_MAX`: full skill, which takes no draw, so a seat without one plays as it did
before the knob; `AI_SKILL_MIN` is the miss at every decision, with no search. In
between, `skill::plays_best(skill, rng)` rolls the seat's own seeded stream once per decision
(`skill::clamp_skill` pins the range, a NaN reading as full), so a seeded run reproduces. The knob
knows nothing of cards or sets: it keeps meaning the same when the AI improves or a set ships. The
arena (`crates/tools/README.md`) and the server's ladder-bot seat (`crates/server/README.md`) roll it
the same way, and the skill-to-Elo curve is measured with the arena.

`MatchConfig.setup` (`MatchSetup`: `dealt`, `lastBoards`, `glitchBoards`, `deckMarks`, written beside
the config's other keys) carries the setup inputs `create_game` takes beyond the decks and handicaps
(R433, R417, R564, R678, R2702000), and `MatchConfig::fold_args` folds a record with all of them
(#1697). Unset, a game is created, played and folded exactly as before. No gate sets it.
`SweepOptions.face` (`SweepFace`, base when absent) picks the face the forced card is dealt on: the
Radiant one sets a `deckMarks` entry for it on the AI's seat (R2702000), and `cargo jackioh sweep`
plays both (#4466). `pass2_game` deals one pass-2 game as `sweep_at_risk` does, on the same seed, for a tool
that watches its positions (`cargo jackioh declined`, #9816). A sweep line carries `firstFailure` (its first
game that erred or timed out: the seed and the game's first error), `firstSlow` (its first decision still slow
when re-timed: the seed, the turn and which of the AI seat's decisions in that game it was, from 1; absent when
there is none, and never in the ban's `reason`) and a suspect `firstError`, to replay that
one game: `cargo jackioh sweep --replay <seed> --from-report <report>` plays it from the report alone, a pass-2
game too, since the report prints pass 2's at-risk list and its pass-1 error and timeout flags; triage only,
read by no flag, threshold or ban. `cargo jackioh run-sim` sets `deckMarks` for a dungeon run's fight (#3065).

## AI competence (R6823000)

`ai_competence(def_id)` (`src/competence.rs`) is a card's AI competence, the card statistics' figure for how
well this AI can be expected to use it (SPEC §9.11): `AI_COMPETENCE.full` (100) less the points its
complexity level takes (R5558000, `complexity_of`) and the points the worst of the shadow ban's verdicts
takes (`sweep_standing`: `SHADOW_BAN`, else `SHADOW_UNBANNED`, else `SHADOW_WATCH`, else clear), every
number in `AI_COMPETENCE` (`src/config.rs`). A watched card whose row pass 2 cleared on every face and tier
(`pass_2_cleared_everywhere`, reading the `PASS2_CLEARED` phrase `sweep_verdict` writes) takes
`watched_cleared` (10), not `watched` (20), by `card_sweep_penalty` (R8631000). A vanilla unit is 100%; a definition with no level (a fused or
crafted one) is `None`. It needs the catalog registered, reaches the client through the WebAssembly
module's `ai_competence`, and nothing in the AI reads it, so it changes no decision and no deal; a sweep of
record that rewrites the tables, or an edit that moves a script's level, moves it.

## Development runs for the card statistics (R378)

`dev_game_config` and `dev_game_record` deal and play game n of a development run as All Random
deals a live game (R258), both seats AI on the spec's resources at `AI_BUDGET`, filed as a game
record of source `dev` under the patch the run tests, id `dev:<patch>:<seed>` (`dev_record_id`).
`cargo jackioh stats --out <file>` writes a run; `jackioh-server stats-import <file>` loads it.
`forced_dev_game_config`, which `DevRunOptions.force` selects, deals the same game with one card in one
seat's deck, p1's in odd games and p2's in even ones (R1284000). Both decks are dealt with the card
banned, and the holder's card at the slot `${seed}:force` picks is replaced by it.
`even_dev_game_config`, which `DevRunOptions.even` selects, deals both decks as an even sample of the
pool (`AiDeckOptions.even`), the `new_cards` it names `DEV_NEW_CARD_WEIGHT` (2) times as often: the
gather lane's deal (R9133000).
`dev_run_config` deals game n of the run its options describe, so a record stays a pure function of
its number.

R4552000, R4552002: `swing_turns` (`src/swing_turns.rs`) replays a finished game's log from the engine's
own start and steps (`recorded_start`, `read_steps`, as `summarize_game` does) and writes, at the start of
every turn, one row for its seat: the turn counter, `evaluate` of the seat (`NextSwing::Seat`) less its
opponent's (`NextSwing::Enemy`) in thousandths, read off the true state, and the cards acting on each
field, a Created card with the card that made it (none when a hand held it; a copy an effect cast names
the card that cast it). `attach_swing_turns` files the rows in the record (`SeatSummary.swing_turns`).
The writers read the summary and the rows off one fold of the log (#2213), `summarize_with_swing_turns`
(the engine's `summarize_game_with` with a `SwingReader` beside it): `dev_game_record` and the
server's record filing (`crates/server/src/api/game_records.rs`) both call it.
Decisiveness is read off them (`crates/engine/src/wire/stats/swing.rs`).

## The learned evaluation and the policy prior (retired)

The learned evaluation (#466, #1010) and the policy prior (#1171) are retired (#4159, R4159000): the
search scores every line and finalist with the hand eval (`evaluate_priced` over `AI_EVAL`) and expands
each line's moves in `candidate_actions`' order. The crate has no build script, compiles no weights and
extracts no features (#4702, R4702000). `git show d40d3a45:docs/learned-eval.md` is the record.

## Jlore Jlards (§19.7)

`decide` plays a game of the mode as it plays a duel, buying among its moves. What is the mode's own is
`src/jlards.rs`, and every call into it stands behind `state.jlards`, so no other game's decisions read it:

- **The score** (R10374000). `evaluate_priced` scores the board with the hand's, library's and graveyard's weights at 0
  (`mode_weights`) and adds `mode_worth`: each side's Valor, Glory and Prophet and `deck_worth`, what its whole deck
  gives over the turns left. A card dearer than the mana beside it in a hand counts for less, by how surely it goes
  unplayed (`mana_spread`), and Attack counts for more while the other side has little in its way (`open_attack`). `card_read` reads a card's mana, Valor, cost and worth when played from the catalog, so a
  new pool card needs no entry here. While the seat's turn is open, `turn_potential` adds what the mana and Buys left
  can still do. Unspent mana costs nothing (`unspent_price`).
- **The shop.** `JlardsPrices::root` prices every pile once a decision, on both faces, by what a copy adds to the deck.
  The search tries the best `JLARDS_ROOT_BUYS` at its root and `JLARDS_STEP_BUYS` after it (`ranked_buys`), and every
  Prophet card it can pay for. A lethal line skips a card bought with mana, which goes to the graveyard.
- **The next hand** (R10374002). `settle_deal` takes the Valor a simulated End turn's deal gave back off.
- **Hidden cards** (R10374001). `unseen_deck` counts the opponent's deck from its purchases; `determinize` deals it.
- **Strengths** (R10374003). `decide_jlards(state, seat, options, difficulty)` is the practice game's call:
  `jlards_tier` holds each strength's budget, style and skill. A purchase's worth strays by `JLARDS_BUY_ERROR` for each
  point of the style's temperature, so a ladder bot, which calls `decide_styled`, strays with no setting of its own.

- **Levels** (R10807000). It reads the game's own (`rules_in`): a level's cards fill its guesses, and Glory and Radiant copies weigh
  nothing where there are none.

`src/jlards_play.rs` plays whole games between two `JlardsPolicy`s (`play_jlards`) for `cargo jackioh jlards-sim`, or on
at a complexity level or a shop given to it (`play_jlards_at`), as `cargo jackioh perf` plays its pinned games: the
AI at a strength, a baseline plan (`JlardsPlan`: Resources and Valor alone, no Valor, draft and Prophet cards alone) or
random play. A policy may name weights of its own (`ai@quick:deck=0.8`), so tuning needs no build. The weights are
`JLARDS_WEIGHTS`; tune them with the simulation and hold the result in `tests/ai/jlards_gate.rs`.
Each game keeps one `JlardsDecisionRow` per decision (R10634000): turn, seat, the action chosen, reason, nodes,
determinizations, whether it fell back and the panics its search or its skill miss's probes caught. No count or
verdict reads them; `load_jlards` (`analysis/`) does. `play_jlards_on_with_hook` hands each AI policy's decision to a `JlardsHooks` closure,
so `jlards-sim` times it with a clock of its own; a hook only watches, and the game plays the same (R10836000).

A decision of Hard took 39 ms on average with buys among its moves, over 200 whole games (146 nodes, 1,200 at most),
where the duel gate's took 131 to 233 ms on the same machine.

## Duos (§13.7)

`src/duos.rs` plays a seat of a Duos game (`jackioh_engine::duos`): one AI plays both seats of team B,
and any human seat the server hands it after a disconnect (§13.8).

```rust
pub fn duos_decide(state: &DuosState, seat: DuosSeat, options: &mut AiOptions) -> Option<DuosActionBody>;
pub fn duos_decision(state: &DuosState, seat: DuosSeat, options: &mut AiOptions) -> Option<DuosDecision>;   // { body, fallback, sim_panics, first_sim_panic, pool_panic, pass_panic, decision }
pub fn duos_passes(state: &DuosState, seat: DuosSeat) -> Vec<String>;
pub fn duos_pool_loss(state: &DuosState, seat: DuosSeat) -> i32;   // R4188000
pub fn duos_gate_game(n: usize, series: &str, opponent: DuosOpponent) -> DuosGateGame;
pub fn duos_gate_report(opponent: DuosOpponent, played: &[DuosGateGame]) -> DuosGateReport;   // { opponent, games, wins, draws, rejected, fallbacks, sim_panics, pool_panics, pass_panics, replay_errors, thrown }
pub fn duos_greedy_action(state: &DuosState, seat: DuosSeat, rng: &mut Rng) -> Option<DuosActionBody>;
```

- `duos_decide` is `decide` on the seat's own duel (`decide_with_pool_loss`, given `duos_pool_loss`): its mulligan and its prompts as a 1v1 seat answers
  them, and its own turn by the same search. When `decide` would end the turn, it first sends the
  passes `duos_passes` names, one action at a time, then the `endTurn`. `None` when the seat owes
  nothing. The same state and options give the same action.
- `duos_decision` is `duos_decide` with where its action came from: `fallback` is true when the
  wrapper's own fallback picked it (`decide` answered nothing the seat may send) or `decide` itself
  fell back (`DecisionReason::Fallback`); `sim_panics` and `first_sim_panic` are the panics `decide`'s
  search caught and the first one's message (#1429); `pool_panic` is the message of a panic caught while
  counting `duos_pool_loss`, which then counted 0 and the seat played on (B32, #1429), and `pass_panic`
  likewise the first caught counting `duos_passes`, which then named none, or those a skipped follow-up or R1127000's
  cost order left; `decision` is the `Decision` `decide_with_pool_loss`
  answered, kept when the wrapper sent something else (a `Pass` before its `endTurn`, or its own fallback),
  `None` when it answered nothing (R6382000).
- `duos_passes` names the hand cards to pass now, best first: a card its teammate can play this
  turn whether or not the seat can play it itself (a round seat that has not ended, can afford it
  and has a place for it: an open zone of its row or, failing that, any play of it the engine
  lists, onto a Stack, into the backrow with Flying, onto an Equip host or a stack base, or into a
  zone its Tribute frees), when the seat can pay the pass; with `pass_cost` 0 also a card the
  teammate can afford next turn and the seat cannot, each side's next refresh read as its turn's
  start gives it, a "+N mana per turn" (R4440052) and a credit line's instalment (R1224) counted;
  this turn's price is the engine's `can_pay` (credit and infinite mana counted, R3548004), and
  next turn a side with infinite mana acting on its field now affords any price, a Dormant giver
  counting for nothing (R6148000);
  never more than the passes left or the teammate's free hand slots. Immediate passes rank by the teammate's best bounded follow-up
  (R1127000; at most `DUOS_PASS_MAX_FOLLOWUPS` plays on a fixed-seed probe, past it the first plays
  of the teammate's best-valued hand cards, R4932000), ties by cost then hand order; free-pass
  next-turn cards keep cost order. An immediate pass is named only when it is
  worth it (R1723000): the teammate's best follow-up with the card, also tried after the teammate's
  own best play (each a real engine step under a nonce of its own, a step that changed nothing
  skipped), beats its best without it by more than the card's `hand_card_value` in the seat's
  hand, `DUOS_PASS_MARGIN_PER_COST` per crystal of `pass_cost` and `DUOS_PASS_MIN_GAIN`. A card the
  seat can play itself is named only when that gain also beats what the seat's own best bounded play
  of the card gains it in its own duel (R2827000): gain against gain, never one duel's score against
  the other's.
- It knows what its team knows and nothing more: its own duel through `decide`'s `redact` and
  `determinize` (R185), and its teammate's own state and duel as the teammate sees them (`redact` from
  the teammate's seat), which a team shares (§13.6). An opponent's
  hidden card never changes a decision.
- A seat's life is the engine's `effective_life` (own HP and the team's pool while unspent, §13.4)
  everywhere the AI reads one: the evaluation, `ready_gap`, the reply's `reply_face_value` and the My
  Pawn surcharge. The hero value and `closing` are anchored at `starting_life` (`DUOS_OWN_HEALTH` plus
  the pool's cap). A 1v1 seat reads its hero's health and `HERO_HEALTH`, as before (R964000).
- `duos_pool_loss` is what the enemy board in the teammate's duel is about to take off the pool next
  round (R4188000): `face_threat` on that duel redacted for the teammate, less the teammate's own HP
  while unspent, at least 0, at most the pool, and 0 unless that duel is on the teammate's turn with no
  extra turn owed to it (R846). A panic in the count answers 0, and `duos_decision` keeps its message in
  `pool_panic` (B32, #1429). `decide_with_pool_loss` carries it in `Prices::pool_loss`, keyed to the
  deciding seat (`Prices::pool_loss_of`), and only two places subtract it from the seat's life: the
  evaluation's threat term and `wall_switches_priced`'s gate. The lethal solver, the hero value, the
  race, `closing` and the reply read the whole life, and a 1v1 decision carries no loss.
- The tiers are `duos_ai_team(difficulty)` for the team (Easy the humans' rules, Medium free passing,
  Hard free passing and a `DUOS_POOL_HEALTH_HARD` pool) and `AI_DIFFICULTY` for each AI seat's
  handicap, which the caller sets in `DuosCreateOptions`; nothing here reads a difficulty. The AI
  never concedes (R188), so it neither offers nor confirms a team's concede.
- `duos_gate_game` plays game n of the Easy AI team, at `DUOS_GATE_BUDGET` (R6467000), against one `DuosOpponent`: a team on §10.7's random policy
  (seeds `${series}:${n}`) or a team on the 1v1 gates' greedy baseline (#1760): `duos_greedy_action`
  plays each seat's own duel with `greedy_action`, never passes, and draws only on its seat's stream
  (seeds `${series}:greedy:${n}`). A matchup passes at its opponent's floor, `DUOS_GATE_WIN_FLOOR`
  (0.8) against random and `DUOS_GATE_GREEDY_WIN_FLOOR` (0.7) against greedy, of
  `DUOS_GATE_GAMES_SMOKE` (20) games with no action of either team refused, no AI action off a
  fallback path, no panic an AI seat's search, pool-loss or pass count caught (`DuosGateGame::sim_panics`,
  `pool_panics`, `pass_panics`, each with its first seat and message), no game that fails to replay and no thrown
  error (`cargo jackioh gate --duos` plays both). A seat's choice or `duos_reduce` panicking (caught as `match_.rs`
  catches them), no seat sending anything while the game is live, or a refused action no replacement survives stops the
  game with `first_thrown` (`DuosThrownError`: seat and message), the run playing on; the report counts such games in
  `thrown` (#7853).
  Each game logs the actions `duos_reduce` accepted (a refused one's random replacement, not the refused one) and folds
  the log once with `duos_fold` after it ends: a refusal in the fold, or an end hash (`duos_hash`) that is not the live
  state's, counts in `replay_errors` (the fold's hash is `replay_hash`);
  `duos_gate_game_with` plays a game at another budget or with a stand-in decider (`DuosGateDecider`)
  for the AI team, which the tests use to show the gate catching a weakened pass.
- Each `DuosGateGame` also keeps the AI team's decisions as `decisions` (R6382000), one `DuosDecisionRow` per
  decision counted beside `fallbacks`, `sim_panics`, `pool_panics` and `pass_panics`: `at` (the game's action number), `seat`,
  the `body` sent and the 1v1 decision's `action`, `reason` and `stats` (`None` when it answered nothing), with
  the decision's `fallback`, `sim_panics`, `pool_panic` and `pass_panic` (whether its pool-loss or pass count
  panicked; the messages stay in `first_pool_panic` and `first_pass_panic`). A game keeps its first
  `DUOS_GATE_MAX_DECISION_ROWS` and past them only the rows that fell back or caught a panic in the search, the
  pool-loss or the pass count, counting the rest in `decisions_cut`, so the rows always sum to the game's
  `fallbacks`, `sim_panics`, `pool_panics` and `pass_panics`. No count,
  report or verdict reads them; `load_duos_gate` (`analysis/`) does.

## A new set's cards

**The holds.** `src/config.rs`'s tests hold every registered catalog entry, tokens included, to the AI's
lists: a card of a shape is on its list or on that list's waiver with the reason it is not (#6770, #6879,
#6880, #6932, #7155, #7209, #10125). They read `registered_catalog()`, every set whatever its stage, so a held set's
card is held to them from the day its entry or its script lands. Those that read the printed text fail on
the catalog entry; those that read the script fail on the script, so a stub fails none of them until its
real script lands:

| Test (`config.rs`) | Shape | Reads | List | Waiver |
| --- | --- | --- | --- | --- |
| `every_activate_card_is_listed_or_waived` | an Activate on both faces | script | `AI_SEARCH.activation_line_def_ids` | `ACTIVATION_LINE_WAIVED` |
| `every_launch_card_is_listed_or_waived` | a `starshipLaunched` trigger on both faces | script | `AI_SEARCH.launch_death_def_ids` | `LAUNCH_DEATH_WAIVED` |
| `every_turn_scorer_card_is_listed_or_waived` | a Start of turn on both faces | script | `AI_SEARCH.turn_scorer_def_ids` | `TURN_SCORER_WAIVED` |
| `every_plague_bomb_card_is_listed_or_waived` | a start of the opponent's turn on both faces | script | `AI_PLAGUE_BOMBS` | `PLAGUE_BOMB_WAIVED` |
| `every_discount_card_is_listed_or_waived` | a price clause on the seat's cards | text | `AI_SEARCH.discount_def_ids` | `DISCOUNT_WAIVED` |
| `every_clear_card_is_listed_or_waived` | a Spell whose "all", "every", "each" or "random" reaches the board | text | `AI_SEARCH.clear_def_ids` | `CLEAR_WAIVED` |
| `every_expensive_card_is_listed_or_waived` | "perfect" | text | `AI_SEARCH.expensive_def_ids` | `EXPENSIVE_WAIVED` |
| `every_attack_trap_card_is_listed_or_waived` | a Trap or Field Trap triggered by an attack | script | `AI_SEARCH.ai_turn_trap_ids` | `ATTACK_TRAP_WAIVED` |
| `every_last_resort_card_is_listed_or_waived`, `every_refilled_last_resort_is_listed_or_waived` | a whole deck drawn, exiled, discarded or destroyed | text | `AI_LAST_RESORT`, `AI_LAST_RESORT_REFILLED` | `LAST_RESORT_WAIVED`, `LAST_RESORT_REFILLED_WAIVED` |
| `every_doomed_card_is_listed_or_waived` | a field glow beside a start-of-turn hook, or a start-of-turn end of itself | text and script | `AI_HELD_WHILE_DOOMED` | `HELD_WHILE_DOOMED_WAIVED` |
| `every_unsupported_card_is_listed_or_waived` | a Unit that can neither attack nor defend and has no Taunt, Tradable or not | text and script | `AI_HELD_UNSUPPORTED` | `HELD_UNSUPPORTED_WAIVED` |
| `r7981005_every_lane_hook_card_is_waived` | a Field Spell whose turn hook reads the zones beside it | text | none (VG #30 left it in #10742) | `LANE_HOOK_WAIVED` |

A card of a held set has no sweep yet, so it is waived as "unjudged" with its issue (or with what it does
instead, when it only words like the shape), and a listing is a change of its own with a ruling and beam
tests (`docs/ADDING_CARDS.md` §4). Each waiver table is sorted by id, so a new entry goes in its place. A card
reworded out of a shape fails until its waiver goes.

`candidates.rs`'s `text_hold_pins` hold the phrase lists the holds read (`SUPPORT_PHRASES` for a card that
gives a Unit Taunt or a "+", `FREEING_PHRASES` for one that vanillas a Unit or makes the seat's Units attack)
to a word-by-word reading of every face. A new face either side counts differently fails them: add its
phrase when the reading is right (Vainglorious #6's "your units and hero gain"), or narrow the reading when
it misreads (#43's "freeze what they attack" makes nothing attack).

**Teaching the AI a card.** The search plays every card through the engine, so a card the AI should play by
its text needs nothing; a card's own AI reading goes in one of these, each with its ruling and scene tests in
`tests/ai/`:
- A list above, when the card's worth comes after the beam's depth (`discount_def_ids` for a play that
  cheapens held cards, `clear_def_ids` for a random board clear, `activation_line_def_ids` for an Activate
  used the turn it lands, `launch_death_def_ids`, `turn_scorer_def_ids`), a hold (`AI_LAST_RESORT`,
  `AI_HELD_WHILE_DOOMED`, `AI_HELD_UNSUPPORTED`) for one it should keep back, or
  `AI_DETERMINIZE.exclude_def_ids` for one no hidden slot may sample. For example, a Vainglorious Activate
  card lands with `("vainglorious-019", "unjudged: #5865, no sweep yet")` in `ACTIVATION_LINE_WAIVED`.
  A list names a card by what it is (`identity_of`, R9157000): a listed card with something fused into it is
  still listed, and so is its prompt, while a Fused token made of one is not. A scan
  (`crates/scans/tests/acceptance.rs`, R9455000) fails a list or a named constant asked a raw `def_id`.
- A keyword's worth, in `KeywordWeights` (`AI_EVAL.keyword`, with `GREEDY_EVAL`'s 0 and its pin), and its
  reading in `evaluate.rs`'s `unit_worth`, `face_worth` or the combat reads, as Crit's (R5865500,
  `crits.rs`). A kind with no weight, or 0, has a line in `WAIVED_KEYWORDS` saying what reads it instead or why
  nothing does; `every_keyword_kind_is_priced_or_waived` fails on a new kind with neither (#10099).
- A mechanic's reading of a card's static flags in `evaluate.rs` (Cast on Discard's in
  `doomed_hand_card_value`, R5865502; a held Trace's, priced at its rarity's `trace_cost`, the mean cost of the
  cards it may become, behind `EvalWeights::trace_cost_read`, R7993000), or in a module beside it with one call site there (a hit cap's,
  `defense_items.rs`: the hits of the enemy's hardest hitter a side's Units survive under their cap, priced by
  `EvalWeights::hit_cap_hit`, R7980000; the price Auras', `price_auras.rs`, R9125000).
- A player modifier's reading in `evaluate.rs`'s `lasting_mods_worth` (`AI_EVAL.lasting_player_mods_read`,
  off in `GREEDY_EVAL`): a rest-of-game Spell Damage at `spell_damage` a point (R7998002), a `PlayerLucky`
  at `keyword.lucky` a point (R7998003), the seat's own Disenchant watch at one Disenchant's mean Credits
  (R7998004) and its own play watch at the cards its chain still brings past the first one in hand
  (`chain_worth`, R9021000; a card whose watch leaves out the last card it adds joins
  `AI_CHAIN_LAST_CARDS`), infinite luck at `AI_INFINITE_LUCK_POINTS` Lucky points (R9091000); a "this turn"
  modifier is spent by the reply and read by none. The match names every `ModifierKind`, with no catch-all, so
  a new kind needs an arm with its price or its reason for 0. The kinds that change each Unit the seat fields
  later (a `SummonWatch` that sets stats, `UnitsStats`, `UnitsHaveKeyword`, `CardsHaveKeyword`) are read
  together in `lent_hand_worth`, on the Units in its own hand (R9091000). A held max mana upkeep (VG #190's
  Payday Loan) is read apart, in `upkeep_crystals` (`AI_EVAL.max_mana_upkeep`, 0 in `GREEDY_EVAL`,
  R7999000): its side's coming maxima over the turns the root expects the game to run on (R7319000), against
  those its crystal count alone would give, so the loan's burst above `MAX_MANA` and its drain both count.
  Every other lasting max mana (a crystal stolen, moved or gained, a raised cap) is read in `lasting_crystals`
  (`AI_EVAL.lasting_max_mana`, 0 in `GREEDY_EVAL`, R9019000), against the maxima the side's turns started alone
  would give, each later refresh discounted as a Field Spell's turns are; a card that changes max mana needs
  nothing more.
A Heroic card's options and its Mighty play are moves `legal_actions` lists (R5865020), so the search
weighs each with no list; a premium paid as the Mighty version resolves is the simulation's.

**Its release.** No pool or deck deals a held set's card (`query` leaves it out, R380), so the AI deals itself
none before the set ships and its determinizations sample none. The release that turns the row `Shipped` adds
the set to `AI_DECK_GATED_SETS` beside it, as R5677000 did for Stinkyscape++ and R8144000 for Vainglorious
(`tests/ai/deck.rs`'s gate test pins the list, empty since R9664000, and changes with it): players' decks hold the set and the AI answers every card,
while the AI's own randomized decks deal none of it until the sweep of record the release sets off
(`.github/workflows/sweep.yml`, R1678000) measures the AI on it; the issue that reads that sweep empties the
list, `cargo jackioh sweep --write` writing its bans within the set's shadow-ban share, as R5678002,
R8000000 and R9664000 did.

## Commands

```
cargo test -p jackioh-ai                      # every AI test (the unit tests, tests/ai.rs, ai_slow.rs) but the ignored ones
cargo test -p jackioh-ai -- --include-ignored # and the daily ones: the many-game sweeps, `#[ignore = "daily: …"]`
cargo test -p jackioh-ai --test ai_slow       # one binary: CI gives each its own job (#873); the fast tests per PR (`rust (test ai slow)`), the many-game and sweep tests are `#[ignore = "daily: …"]`, run by `-- --ignored`
cargo jackioh gate                            # the gates and the perf gate at smoke size
cargo jackioh gate --full                     # at full size (the daily super run plays it in shards)
cargo jackioh gate --duos                     # the Duos gate: the Easy AI team against a random team and a greedy team (--games N)
cargo jackioh gate --measure                  # measure the AI's win rate against greedy on fresh tuning deals (--games N)
cargo jackioh compare-ai                      # today's AI against the last release's, on today's cards (R10153001)
cargo jackioh gate --full --shard 1/4 --out ai-gate-shards && cargo jackioh gate merge ai-gate-shards
cargo jackioh trace ai-vs-greedy 3            # one gate game, turn by turn
cargo jackioh sweep core-011 classic-020      # the shadow-ban sweep over these ids (no ids: every card)
cargo jackioh stats --games 50 --from 51 --out dev.jsonl   # a slice of a development run
```
