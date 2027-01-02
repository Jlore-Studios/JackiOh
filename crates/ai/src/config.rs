//! Every number the AI states (CLAUDE.md rule 9, in the package's own config; SURFACE §9). The weights
//! are tuning defaults: tests pin rankings and puzzle outcomes, never these values. Each constant
//! object is a `const` of a struct named after it (SURFACE §4.2). An untuned start is a value left for
//! the training lanes to move. A screen is training/improve.md's A screen: an inconclusive one (R4319000)
//! leaves a value to its scene tests, named after its ruling, and another value needs a screen of its own.

use jackioh_engine::config::{
    CN_TECH_MIN_GAMES, HAND_CAP_MAX, HERO_HEALTH, KY_COMPETITION_MAX, MARKETPLACE_CREDITS_PER_MANA,
};
use jackioh_engine::{KeywordKind, Rarity, SetName};
use serde::{Deserialize, Serialize};

use crate::types::{AiStyle, SearchBudget};

/// R1452: `decide`'s style, which never strays (`AiStyle`); the ladder bots set their own (the server's
/// `BOT_STRENGTHS`).
pub const AI_STYLE_EXACT: AiStyle = AiStyle {
    temperature: 0.0,
    missed_lethal_chance: 0.0,
};

/// R1563005 (Meditative+ #20 KY's Competition): the chance, in [0, 1], that the AI answers a question
/// right, on the base face's three-digit sums and the Radiant face's one- and two-digit ones; a miss is
/// one of the wrong answers. Drawn from the AI's own stream, never the match's.
pub const AI_KY_COMPETITION_ACCURACY: f64 = 0.85;
pub const AI_KY_COMPETITION_RADIANT_ACCURACY: f64 = 0.93;

/// R1563005 (#2929): the right answers the search expects of the AI's own KY's Competition sequence
/// (`simulate::worked_step`), base and Radiant: the mean streak the two accuracies give under
/// `KY_COMPETITION_MAX`, p(1 − p³⁰)/(1 − p), 5.6 and 11.8, rounded. Hard-coded so a simulation draws
/// nothing: change each with its accuracy.
pub const AI_KY_COMPETITION_EXPECTED_STREAK: i32 = 6;
pub const AI_KY_COMPETITION_RADIANT_EXPECTED_STREAK: i32 = 12;
const _: () =
    assert!(AI_KY_COMPETITION_EXPECTED_STREAK > 0 && AI_KY_COMPETITION_EXPECTED_STREAK < KY_COMPETITION_MAX);
const _: () = assert!(
    AI_KY_COMPETITION_RADIANT_EXPECTED_STREAK > 0
        && AI_KY_COMPETITION_RADIANT_EXPECTED_STREAK < KY_COMPETITION_MAX
);

/// R1563005 (#2929): the chance, in [0, 1], that the AI answers C+ #42 KY's Test's Easy problem (a
/// four-digit sum or difference) right: the base face's rate, the nearest the designer named. Drawn
/// from the AI's own stream.
pub const AI_KY_TEST_ACCURACY: f64 = AI_KY_COMPETITION_ACCURACY;

/// R747000: the skill knob's range (`skill::clamp_skill`): 0.0 plays the skill miss
/// (`skill::skill_miss_action`, R2214000) at every decision, 1.0 follows the AI at every decision.
pub const AI_SKILL_MIN: f64 = 0.0;
pub const AI_SKILL_MAX: f64 = 1.0;

/// R2214000: the softmax temperature, in `evaluate`'s points (GREEDY_EVAL), over a skill miss's one-ply
/// scores: a move 4 points below the best is drawn e⁻¹ times as often. Its note says why 4. 3.0's skill
/// screens at 0.5 on improve-dev (R7673000), 400 games each, both reverted: 202-198, edge +0.010 (-0.071
/// to +0.091), 68 decided (35–33), 192 diverged vs control eafea15c8; after the mana-5 repricing (#9772),
/// 210-189-1, edge +0.053 (-0.027 to +0.132), 67 decided (38–28), 192 diverged vs control a7aa5fb5f.
pub const AI_SKILL_MISS_TEMPERATURE: f64 = 4.0;

/// The practice AI's budget (SPEC §9.9), the same at every difficulty (R180). R2575000 (#2575): 1200 nodes
/// and 300 lethal nodes; a fat state still scales from at most `AI_SEARCH.fat_budget_nodes`; the server's
/// mid-strength ladder bots and Duos seats keep 600 and 150 (`BOT_MID_STRENGTH_BUDGET` in `jackioh-shared`,
/// `DUOS_AI_BUDGET` below).
pub const AI_BUDGET: SearchBudget = SearchBudget {
    nodes: 1200,
    lethal_nodes: 300,
    determinizations: 3,
    beam_width: 4,
    root_branching: 20,
    branching: 6,
    max_depth: 8,
    finalists: 3,
};

/// The 1v1 quality gates' and the shadow-ban sweep's budget: the browser's, so that the gates
/// (https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md B28–B31) and the sweep (R186) measure the AI that ships.
/// The Duos gate plays at `DUOS_GATE_BUDGET` instead (R6467000).
pub const AI_GATE_BUDGET: SearchBudget = AI_BUDGET;

/// R2575000: the search budget of each AI-played Duos seat (the server's `duos::actor`, cut short at its
/// `BOT_DECISION_DEADLINE_MS`): the practice AI's before it doubled, so the server's work per AI step
/// does not double. Written out rather than spread from `AI_BUDGET`, so a change to the practice AI's
/// shape moves no Duos seat. The server re-exports it; no client reads it.
pub const DUOS_AI_BUDGET: SearchBudget = SearchBudget {
    nodes: 600,
    lethal_nodes: 150,
    determinizations: 3,
    beam_width: 4,
    root_branching: 20,
    branching: 6,
    max_depth: 8,
    finalists: 3,
};

/// R1183003: each search of a turn the autopilot plays (Meditative+ #18, Stinkyscape #46 and #47), on the server
/// and in the browser with no clock: a quarter of the practice AI's nodes.
pub const AUTOPILOT_BUDGET: SearchBudget = SearchBudget {
    nodes: 300,
    lethal_nodes: 75,
    determinizations: 3,
    beam_width: 4,
    root_branching: 20,
    branching: 6,
    max_depth: 8,
    finalists: 3,
};

/// R1183003: after this many actions of a turn a search has half `AUTOPILOT_BUDGET`'s nodes, after twice as
/// many a third, and so on.
pub const AUTOPILOT_NODES_HALVED_AFTER: usize = 4;

/// R1183003: the stream the autopilot's worlds are sampled on.
pub const AUTOPILOT_SEED: &str = "autopilot";

/// R6467000: the Duos gate's budget (`duos::duos_gate_game`): the one the server deals every AI-played
/// Duos seat, so the gate measures the co-op AI that ships, as `AI_GATE_BUDGET` follows the browser's.
pub const DUOS_GATE_BUDGET: SearchBudget = DUOS_AI_BUDGET;

/// R3498000: the share of a host's time limit, counted from its start, after which the beam explores no
/// further (`AiOptions.wrap_up`). The rest pays for the open lines' endTurns, the finalists' replies and
/// their scores on the other worlds, which a clock firing mid-beam would refuse. Untested by any clocked
/// strength screen; not an `AiSearch` field, since that derives `Eq`.
pub const AI_WRAP_UP_SHARE: f64 = 0.6;

/// R4608000: a world's score above this share of `AI_EVAL.win` is a game the seat won there (`win − turn`,
/// evaluate.rs `evaluate_priced`; no position comes near it). Not an `AiSearch` field: that derives `Eq`.
pub const AI_WON_SCORE_SHARE: f64 = 0.5;

/// R4802000: `decide` keeps back from the beam at most `remaining / AI_FINALIST_RESERVE_DIVISOR` of the
/// nodes left after the lethal solver, for the finalists' replies and other-world scores. Integer division
/// keeps a "no limit" budget exact. Idle at `AI_BUDGET` (the finalists need 240 of 1,200 nodes), it can
/// bind on a wide state's scaled budget (R2575000), at `DUOS_AI_BUDGET` and on the ladder strengths above
/// the weakest. A plain const since `AiSearch` derives `Eq`. #7452, at 3, the browser AI only: 400 games on
/// improve-dev, 205-195, edge +0.025 (-0.004 to +0.054), 9 decided (7–2), 22 diverged vs control
/// 3a4f8344a: inconclusive (R4319000), so it stays 2.
pub const AI_FINALIST_RESERVE_DIVISOR: usize = 2;

/// R9185000: `decide` runs its pricing probes on at most `nodes / AI_PRICING_SHARE_DIVISOR` of the decision's
/// scaled nodes, so the lethal solver and the beam always keep a share. The probes' own caps (`AI_*_NODES`)
/// add up to more than `AiSearch::fat_min_nodes`. Idle at `AI_BUDGET` and at `DUOS_AI_BUDGET`, whose halves
/// (600 and 300) are past those caps. A plain const since `AiSearch` derives `Eq`.
pub const AI_PRICING_SHARE_DIVISOR: usize = 2;

/// R7066000: the most extra worlds `decide` samples, past `determinizations`, for the finalists whose lines
/// roll or move the seat's library once every finalist loses on every world it was scored on; each is paid
/// from the nodes left, so the decision's budget binds first (at `AI_BUDGET`, 12 worlds in all). Without a
/// cap, a "no limit" budget would sample forever. A plain const since `AiSearch` derives `Eq`. Deal screen
/// of R7066000 as a whole (400 games): inconclusive, edge 0.01 (−0.004 to 0.024), 2 decided. #7885, the
/// extra worlds alone at 0: fork screen on improve-dev, 200 trunk games, 9 forks, 4 live, edge 0.0 (-0.053
/// to +0.053) vs control a48ea080a: inconclusive (R4319000). So it stays 9, settled by the scene tests.
pub const AI_LOST_EXTRA_WORLDS: usize = 9;

/// R5865501: the reseeded copies of each world a lethal line must also win on when a chance crit could roll
/// on its way (`lethal::wins_on`): a line that leans on a crit of odds p passes about p^(worlds × (1 + this)),
/// at `AI_BUDGET`'s 3 worlds p^15, so a sure crit's lethal is taken and a coin flip's is not. #7713, at 2:
/// fork screen on improve-dev (--extend), stopped at 472 of 2,000 trunk games, 0 forks, 0 live vs control
/// 343272e49: inconclusive (R4319000). At 6: fork screen on improve-dev, 200 trunk games, 0 forks, 0 live,
/// edge 0.0 (-1.0 to +1.0) vs control 343272e49: inconclusive (R4319000). So it stays 4, held by the
/// `r5865501_` scenes in `tests/ai/crit.rs` (a sure crit's lethal taken, a coin flip's refused).
pub const AI_CRIT_LETHAL_RESEEDS: usize = 4;

/// R5865501: what a reseeded copy's seed adds to its world's before the copy's number.
pub const AI_CRIT_RESEED_MARK: &str = ":crit-reseed-";

/// R2102000: the stream the practice AI's lethal hint (`lethal::lethal_hint`, SPEC §9.9) draws its
/// worlds from: its own, never the match's nor the AI's, so asking it moves no other stream.
pub const LETHAL_HINT_SEED: &str = "ai:lethal-hint";

/// R2102000: the hint's worlds and solver nodes: the AI's, so it proves a lethal as the AI's solver does.
pub const LETHAL_HINT_DETERMINIZATIONS: usize = AI_BUDGET.determinizations;
pub const LETHAL_HINT_NODES: usize = AI_BUDGET.lethal_nodes;

/// R2660000: the stream the ladder bots' concession check (`unstoppable::unstoppable_lethal`) draws its
/// worlds from: its own, so asking it moves no other stream.
pub const UNSTOPPABLE_LETHAL_SEED: &str = "ai:unstoppable-lethal";

/// R2660000: the worlds the check proves the lethal on, the AI's own; it holds only on all of them.
pub const UNSTOPPABLE_LETHAL_DETERMINIZATIONS: usize = AI_BUDGET.determinizations;
const _: () = assert!(
    UNSTOPPABLE_LETHAL_DETERMINIZATIONS > 0,
    "R2660000: no world proves nothing"
);

/// R2660000: the nodes one whole check may spend, the seat's every line and the opponent's every
/// reply on every world: twice a decision's, since it tries every line where the search tries a beam.
pub const UNSTOPPABLE_LETHAL_NODES: usize = 2 * AI_BUDGET.nodes;

/// R2660000: the nodes one proof of the opponent's lethal may spend, the AI's solver's own.
pub const UNSTOPPABLE_LETHAL_REPLY_NODES: usize = AI_BUDGET.lethal_nodes;

/// #936 B32: the games the Duos gate plays by default (`cargo jackioh gate --duos`): the Easy AI team
/// (`duos_decide` at DUOS_GATE_BUDGET, R6467000) against each opponent team, §10.7's random policy and
/// the greedy baseline, `duos.rs`'s `duos_gate_game`.
pub const DUOS_GATE_GAMES_SMOKE: usize = 20;

/// R6382000: the AI-team decisions a Duos gate game keeps a row of (`DuosGateGame::decisions`) before it keeps
/// only those with a fallback or a panic. Twice the longest of `cargo jackioh gate --duos --games 4`
/// (2026-12-10): 49 to 77 AI-team decisions a game over its eight games; the whole gate's 40 games
/// (`gate --duos`, the same day) reached 106. So it cuts only a runaway game, one played toward
/// `DUOS_GATE_MAX_ACTIONS`.
pub const DUOS_GATE_MAX_DECISION_ROWS: usize = 160;

/// R7024000: the decisions a match keeps a row of (`MatchRecord::decision_rows`) before only fallbacks and
/// panics. About twice the longest of `cargo jackioh gate`'s smoke run (2026-12-13): 49 AI decisions a game
/// against random, 241 against greedy, 141 for Hard against Easy; it cuts only a runaway game.
pub const MATCH_MAX_DECISION_ROWS: usize = 500;

/// #936 B32: the share of its games the Easy AI team must win against the random-policy team. Only
/// wins count; a draw is reported beside them.
pub const DUOS_GATE_WIN_FLOOR: f64 = 0.8;

/// #1760: the share of its games the Easy AI team must win against a team on the 1v1 gates' one-ply
/// greedy baseline (`duos_greedy_action`), B32's second matchup; only wins count. Set as §9.9 sets the
/// 1v1 gates': 14 of DUOS_GATE_GAMES_SMOKE, the most a team as strong as measured (168 of 200 fresh
/// deals) reaches in 95% of runs.
pub const DUOS_GATE_GREEDY_WIN_FLOOR: f64 = 0.7;

/// R6833000: the most the Duos gate's slowest AI-team decision may take, in development-machine ms
/// through the 1v1 perf gate's yardstick normalization (`time_with_yardstick` in `crates/tools`,
/// R977000's path). Set from a measured `cargo jackioh gate --duos` run on `main` (2026-12-28): the
/// slowest re-timed decision over both matchups was 285.1 ms (the random-policy matchup's; the greedy
/// one re-timed 131.1 ms), doubled and rounded up to the next hundred, so a runaway seat fails the gate
/// while machine variance (which the yardstick absorbs) does not. Re-measure if the Duos AI's work
/// changes a lot: a passing run prints no re-timed time, so build with 0.0 here to make it print both.
pub const DUOS_GATE_MAX_DECISION_MS: f64 = 600.0;

/// R10836000: the most a Jlards Hard decision may take, in development-machine ms through the same
/// yardstick normalization at its own tier's budget (`decide_jlards_at` of the slowest decision's
/// policy, `jlards-sim`'s slowest replay). Set from a measured `cargo jackioh jlards-sim --games 8
/// --a hard --b hard` run on `main`: the slowest re-timed decision was 52.9 ms (377.2 ms raw on that
/// machine), doubled and rounded up to the next hundred, so a runaway seat fails the run while
/// machine variance (which the yardstick absorbs) does not. Re-measure if the Jlards AI's work
/// changes a lot: a passing run prints no re-timed time, so build with 0.0 here to make it print both.
pub const JLARDS_GATE_MAX_DECISION_MS: f64 = 200.0;

/// R1127000: the seed of the throwaway determinization `duos_passes` scores a teammate's
/// follow-ups on. Fixed (never the caller's stream), so the same state reproduces the pass order.
pub const DUOS_PASS_PROBE_SEED: &str = "ai:duos-pass";

/// R1127000: the most of the teammate's legal `Play` follow-ups one passed card is scored on, the card's
/// own plays first, then `legal_actions` order, so a `duos_passes` call costs at most a hand of cards
/// times this many `reduce` calls. It also bounds the hand cards the teammate's baseline is scored on
/// (R1723000). R4932000: past the room left, the kept ones are the first plays of the teammate's
/// best-valued hand cards (`hand_card_value`), not list order; #4932's screen was inconclusive
/// (R4319000). Not a hand size, which an effect moves (R1143).
pub const DUOS_PASS_MAX_FOLLOWUPS: usize = 8;

/// R1723000: what each crystal of a team's `pass_cost` charges a pass, in `evaluate`'s points: the
/// price of a crystal everywhere else in the evaluation (`AI_EVAL.unspent_mana`).
pub const DUOS_PASS_MARGIN_PER_COST: f64 = 0.8;

/// R1723000: the least a pass must gain past the card's worth in the seat's hand and its price, so a
/// card that would only move from one hand to the other (a tie, up to rounding) stays with the seat.
/// #8322's Duos screen of 0.25 (R8199000) was inconclusive (R4319000): 0 of 400 deals decided, 4
/// diverged, vs control 5a1c986e4.
pub const DUOS_PASS_MIN_GAIN: f64 = 0.5;

/// `AI_SEARCH`'s shape.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiSearch {
    /// Plays identical but for `zone` keep the lowest lane of each placement, or its midlane lane when it
    /// has one (R2203001, candidates.rs `placement_key`), at most this many (#1014: 3 let a Tribute play's
    /// sets outgrow the lethal allowance), but at the root, which keeps every placement (#1635). In the
    /// beam, a line differing from an earlier one only in where its units or backrow cards stand (either
    /// side of a standing unit alike, R4132000) is a lane variant, at most this many per position, closed
    /// beside the first (#1797).
    pub zone_variants: i32,
    /// R4793000: `search_signature` signs a card's buffs and granted keywords off the field (a hand card's
    /// from S+ #100 Plesiosize or S+ #23 GIGA-ify) when it holds some, so the beam, the lethal solver and
    /// the concession check tell apart which hand card a buff or grant went on. false signs neither.
    pub hand_grants_signed: bool,
    /// #1759, R1759000, R2021000: the stand-downs (a switch to Defense Position of a unit an enemy unit
    /// that could attack it next turn would kill and survive) `expand` keeps past its `width`, beside
    /// endTurn, since switches are the move order's last tier and a full board would cut every one below
    /// the root. A switch back to Attack is kept only within the width. #2976, R2976000: while the
    /// opponent's board threatens lethal, as many switches to Defense that lower that threat
    /// (`wall_switches`) are kept after them.
    pub position_switches: i32,
    /// R7321001: whether the beam ranks a child whose step handed the seat a card below its printed cost at
    /// the better of holding and playing it (`simulate::added_play_score`). false ranks it held.
    pub added_card_play_read: bool,
    /// R4595002: how many lines with a step that played a `discount_def_ids` card and made the seat's
    /// other hand cards cheaper the beam keeps past its width at each depth, best first, so the plays the
    /// discount pays for are searched; the end-of-turn score still judges them.
    pub discount_lines: i32,
    /// R4595002: the cards `discount_lines` reads: Infinite Assault #72 Overclock to Infinity, which the
    /// sweep found the beam cutting, and R5224002's FvH #34 Half-True Craft a Card, whose fused card
    /// reaches the hand at (0) and which its sweep of record found cut too. R7036000: and the Units whose
    /// Cry or Aura cheapens the seat's held cards once played face-up: C #2 The Trickster (its next Trap,
    /// Field Trap or Field Spell), C #6 Cloaked Toe Cracker (Traps and Field Traps; set by its Cloaked, its
    /// Aura is dormant and marks no line), IA #18 and FvH #156 Prompt Engineer (Created cards), IA #58 and
    /// FvH #153 Overclocked Core (Spells), IA #187 Fine-Tuner (cards from the opponent's deck) and IA #237
    /// Thermal Runaway (every card). R5419001's and R5419002's reads of a listed card's own prompt find none
    /// of the eight, which opens none; a listed card that opens one joins them. R7320000: and two Spells whose
    /// play also gives mana back, so a step in it reads as a card spent and no more: Core #78 /fullsend
    /// (Replenish 3, every card (1) less this turn) and FvH #3 KY's Pocket Galaxy (every card in hand and deck
    /// now costs (2); its Radiant face Replenishes all). R8152000: and FvH #92 KY's Patented Log 2 Utility, a
    /// Field Spell whose Aura counts a cost of (3) or more as its binary digits (its Radiant face only yours).
    /// R7988000: and VG #128 Ultimate Bravery, whose five Items reach the hand at (0), as #34's fused card
    /// does, and which the 2026-12-19 sweep of record found Hard never casting on its base face.
    /// Test-pinned: Spells, and each Unit and Field Spell cheapens its scope alone on both faces
    /// (`DISCOUNT_SHAPES`); and each card of the shape is here or in `DISCOUNT_WAIVED` (#7155).
    pub discount_def_ids: &'static [&'static str],
    /// R5679001, R6340000, R6402000, R6420000, R6495000, R8001000: cards worth their Activate's use the turn
    /// they land (S+ #53 Laser Drill, S++ #1, #2 Starpiece Assemblers, #5 Mineral Launcher, #13 to #18 Miners,
    /// #36 Above Sky Hangar, VG #108 War Treads): a line that played one is kept as a `discount_def_ids` card's is, its own
    /// prompts' answers too.
    /// Test-pinned: an Activate on each face; and #6770: every catalog card with an Activate on each face
    /// is listed here or waived with its reason in `ACTIVATION_LINE_WAIVED`.
    pub activation_line_def_ids: &'static [&'static str],
    /// R5678001: Starship Pieces whose Death price reads their "When launched" (S++ #37, #38); a shipped
    /// piece is not listed, so it is priced as before.
    /// Test-pinned: a When launched on each face; #6879: each such card is here or in `LAUNCH_DEATH_WAIVED`.
    pub launch_death_def_ids: &'static [&'static str],
    /// R5419001: how many children of a `discount_lines` line whose step answered the seat's own prompt of a
    /// listed card (the identity of the prompt's `resume.def_id`, R9157000) the beam keeps past its width at
    /// each depth, best first, beside `discount_lines`' own, so each pick of Half-True Craft a Card's Discovers
    /// (3 × 3 on its base face) reaches the play of the card it makes; the end-of-turn score still judges it.
    /// An unlisted card's answer is a step like any other (#5651).
    pub discount_answer_lines: i32,
    /// R5858000: how many lines that cast a `clear_def_ids` card the beam keeps past its width per depth,
    /// best first: a random board clear reads poorly one step in, and what it buys shows only later.
    pub clear_lines: i32,
    /// R5858000: the cards `clear_lines` keeps searching: FvH #104 Dark Skies, whose hits grow with the hand.
    /// Test-pinned: Spells; and each Spell of the shape is here or in `CLEAR_WAIVED` (#7155).
    pub clear_def_ids: &'static [&'static str],
    /// R5868000: lines that played a shipyard the beam keeps past its width per depth, as R5858000's clears.
    pub yard_lines: i32,
    /// R6714001: lines that just gave an own Unit Cleave it can swing into a row this turn the beam keeps past
    /// its width per depth, with `AI_EVAL.cleave_board_read`.
    pub cleave_grant_lines: i32,
    /// R7318000: the lines a step of which paid a Tribute of `tribute_line_units` Units or more that the beam
    /// keeps past its width per depth, as R5858000's clears: what the body buys shows only later.
    pub tribute_lines: i32,
    /// R7318000: the fewest Units a Tribute sacrifices for `tribute_lines` to keep its line.
    pub tribute_line_units: usize,
    /// R5419003: how many of the steps `discount_answer_lines` keeps the beam leaves out of
    /// `SearchBudget.max_depth`, so Half-True Craft a Card's Discovers leave its line the steps the rest
    /// of the turn takes.
    pub discount_answer_depth: i32,
    /// R4595003: a simulated step pays one more node per this many events it emitted past `free_events`,
    /// so a long chain (a summon loop to the engine's cap) costs the search what it costs the clock
    /// (R5679003).
    pub events_per_node: i32,
    /// R4595003: the events a step emits free: more than any ordinary game's step (the heaviest of 200
    /// Infinite Assault fuzz games emitted 375, the Drone loop the sweep timed out on 2,002), so shipped
    /// decks search as before (#4595).
    pub free_events: i32,
    /// R9665002: a simulated step pays one more node per this many cards it cast or played past `free_casts`:
    /// about what each costs the clock beside an ordinary step.
    pub casts_per_node: i32,
    /// R9665002: the cards a step casts or plays free, its own among them, so an ordinary step pays its one node.
    pub free_casts: i32,
    /// R8127000: cards whose Discovers each draw from the whole catalog (an empty query: every registered
    /// definition, sorted and shuffled), each one a step's worth of `reduce` several times over: FvH #34
    /// Half-True Craft a Card. A fused card holding one counts as it (R77).
    /// Test-pinned: each opens a Discover with a resume hook on both faces.
    pub catalog_discover_def_ids: &'static [&'static str],
    /// R8127000: the nodes beyond its one a step pays for each `catalog_discover_def_ids` Discover it ran
    /// (`simulate::announced_surcharge_nodes`).
    pub catalog_discover_nodes: i32,
    /// R8127000: the Discovers a cast of a `catalog_discover_def_ids` card counts when a step casts it without
    /// playing it (a random recast answers them all inside the step): its base face's.
    pub catalog_cast_discovers: i32,
    /// Opponent prompts auto-answered inside one simulated step before it counts as an error.
    pub max_auto_answers: i32,
    /// R4447000: the most steps a finalist's replay on another determinization plays past the first step
    /// that world does not offer (`search::fill_turn`), on a slice of `steps × (branching + 1)` nodes
    /// `decide` keeps back per world. 0 ends the line's turn where it stands.
    pub replay_fill_steps: i32,
    /// Answers tried, one node each, for each auto-answered prompt before the answerer's best is committed
    /// (`simulate`'s, the opponent's reply's and `own_prompt_score`'s, #891). A prompt with more tries this
    /// many drawn from all (#1382, `auto_answer_seed`), but a Plague Counter's placement under a Living
    /// Bomb tries every answer (R4154402).
    pub max_auto_answer_options: i32,
    /// #1382: the stream, beside the world's seed and the prompt's id, that draws the answers a prompt
    /// with more than `max_auto_answer_options` tries.
    pub auto_answer_seed: &'static str,
    /// Deepest line the lethal solver explores.
    pub lethal_max_depth: i32,
    /// Nodes of the lethal allowance its depth-first walk in move order gets before the best-first walk
    /// takes the rest (lethal.rs). At or above SearchBudget.lethalNodes the walk is depth-first alone.
    pub lethal_quick_nodes: i32,
    /// Moves the best-first lethal walk tries from each position it expands, in move order.
    pub lethal_width: i32,
    /// R5119000: among open positions of the same gap above 0 and depth, the best-first lethal walk
    /// expands first the one whose ready attacks would leave the enemy hero least with no Taunt standing
    /// (`lethal::Gaps::taunt_free`, read through an open prompt, which spends no attack), so an attack on a
    /// Taunt the gap already counted its attacker against comes after the moves that keep the attacker
    /// ready. `false` takes them by age alone.
    pub lethal_keep_attacks: bool,
    /// R5119000: the moves the best-first lethal walk may try at and below one child of a position, from
    /// positions no closer to lethal, before it sets the child aside: the open positions below it then come
    /// after every other open position of their gap. While the gap stands flat the walk dives in move
    /// order; this bounds what one dead child costs. Negative sets nothing aside.
    pub lethal_dive_moves: i32,
    /// Lines per first action scored after the opponent's reply on determinization 0.
    pub lines_per_action: i32,
    /// R4788000: on a state whose allowance was scaled down (`fat_*`), the best-first lethal walk goes on
    /// past it, up to the budget's own `lethal_nodes` (at most its `nodes`, R4802000), while it stands where
    /// ready attacks already reach lethal, and finishes the proof of a line that won on determinization 0
    /// (`lethal::find_lethal_reaching`). `false` stops it at the scaled allowance.
    pub lethal_reach: bool,
    /// R4791000: a beam cut short by its budget leaves its open lines' turns unended. On, a stop closes
    /// only the frontier line it cut short, those after it and their children (lines fully expanded filed
    /// their End turn already), ranks a line whose turn it could not end as a passed one, less its unspent
    /// crystals at `AI_EVAL.unspent_mana` (`search.rs`), and `decide` ends the turn of each shortlisted
    /// line still open in the seat's main phase on its own nodes before replying to it. An uncut beam
    /// decides as before. `false` scores every such line where it stood, unreplied.
    pub close_cut_lines: bool,
    /// R4797000: `decide` plays every sampled world with the opponent's automatic turn end off
    /// (`decide::search_world`, R82, R345), so the seat's End turn stops where the opponent's turn begins,
    /// its unspent crystals still in its turn log, and the reply ends that turn. `false` plays worlds as
    /// sampled: an opponent with nothing to do ends its turn inside the seat's End turn, the seat's next
    /// turn rebuilds its log, and floating costs a line nothing.
    pub hold_opponent_turn: bool,
    /// Seed of the throwaway determinization that lists candidates for the forced check.
    pub probe_seed: &'static str,
    /// R90, R1282: the most sets a shipped card lists, #55's 3 of ten units.
    pub tribute_sets: i32,
    /// A decision's width (decide.rs `fat_width`, a card's Tribute sets and an X play's X, modes and
    /// targets counted once in each placement: R7318001, R9185000) at or under which the searched part of
    /// its budget is spent in full; above it the budget shrinks in inverse proportion, so the slow states of
    /// a long hand and a full board (R186's sweep flags a decision over 2 s) cost about an ordinary one.
    pub fat_reference: i32,
    /// The least the scaled budget ever holds (the lethal walk still gets its depth-first pass and
    /// the beam a few expansions at the widest states, the pricing probes being held to their share,
    /// R9185000), unless the budget's own `nodes` is less (R4802000).
    pub fat_min_nodes: i32,
    /// The least of the scaled budget the lethal solver's allowance shrinks to, unless the budget's own
    /// `lethal_nodes` is less (R4802000). A state that is not fat keeps the budget's own allowance.
    pub fat_min_lethal: i32,
    /// R2575000: the most nodes a fat state's allowance is scaled from: the practice budget before
    /// issue #2575 doubled it, so a state whose every step costs the most spends what it did.
    pub fat_budget_nodes: i32,
    /// The cards whose simulated Play `simulate` charges `expensive_def_nodes` (its `surcharge_nodes`):
    /// resolving one ranks every shipped card for the state (the §10.7 scorer, R29's Zephyrs faces), about
    /// a hundred ordinary reduces in a search's world (R9665000). A fused card holding one is charged the same (`stands_for_any`, #1240),
    /// and one a step casts without playing it once the step has run (`announced_surcharge_nodes`, #1347).
    /// Test-pinned: a Cry; each card of the shape is here or in `EXPENSIVE_WAIVED` (#7155), and each whose
    /// script calls the scorer is here or in `turn_scorer_def_ids` (R9665001).
    pub expensive_def_ids: &'static [&'static str],
    /// Nodes a Play of an `expensive_def_ids` card pays beyond the one every `simulate` takes.
    pub expensive_def_nodes: i32,
    /// R8417000: the `expensive_def_ids` cards whose ranking also tries every ranked card for a play (R7407000's
    /// `playableFirst` deal: C+ #27 Zephrys Zealotism). A fused card holding one counts (`stands_for_any`).
    /// Test-pinned: each is an `expensive_def_ids` card.
    pub playable_first_def_ids: &'static [&'static str],
    /// R8417000: the nodes a Play, reveal or unpaid cast of a `playable_first_def_ids` card pays on top of
    /// `expensive_def_nodes`, sized from the sweep of 2026-12-15's replays.
    pub playable_first_nodes: i32,
    /// R5679000: cards whose Start of turn ranks every shipped card (S #147.2 Wardrum Blob, VG #83): a step that
    /// starts a turn pays `expensive_def_nodes` for each its player's field holds.
    /// Test-pinned: a Start of turn on each face; and every catalog card with one on each face is listed or
    /// waived with its reason in `TURN_SCORER_WAIVED` (#6880).
    pub turn_scorer_def_ids: &'static [&'static str],
    /// R3575603: the most expensive steps (`simulate::SimMemo`) one decision keeps to answer again: each
    /// holds two states, and a decision meets a few at most.
    pub memo_steps: i32,
    /// The cards an armed backrow copy of which makes a simulated Attack cost `ai_turn_trap_nodes` (§8.5
    /// core-096: a whole random AI turn inside one reduce), only for an attack the trap would answer, one
    /// its projection calls lethal (`subsystems::is_lethal`, R4809001), so a poke or an attack on a Defense
    /// Position Unit is not priced like losing the turn. A fused card holding one is charged the same
    /// (`stands_for_any`, #1240).
    /// Test-pinned: Traps; and each Trap of the shape is here or in `ATTACK_TRAP_WAIVED` (#7155).
    pub ai_turn_trap_ids: &'static [&'static str],
    /// Nodes an Attack an armed `ai_turn_trap_ids` card would answer pays beyond the one every
    /// `simulate` takes — the playout's rough share of the nodes it burns.
    pub ai_turn_trap_nodes: i32,
    /// #1240: nodes a Play pays for each card in its player's hand while a card of the other side
    /// judges that player's plays (Pareto Optimality, `subsystems::watching`): the judge runs §10.7's
    /// scorer once per playable card, about 2.3 ordinary steps per card, rounded up. R8000001: any step a
    /// set Scout (VG #114, #115) judges after pays it too, for each card in the judged hand.
    pub judged_card_nodes: i32,
}

pub const AI_SEARCH: AiSearch = AiSearch {
    zone_variants: 2,
    // R4793000: on; its screen against R4792000's control was inconclusive (R4319000).
    hand_grants_signed: true,
    position_switches: 2,
    // R7321001: by reasoning, unscreened (issue #7321); hand_value.rs's r7321001_ tests settle it.
    added_card_play_read: true,
    discount_lines: 1,
    // R5224002: #34 unscreened, though shipped: a line the listing keeps is played and scored like any
    // other, so only a game that deals #34 changes.
    // R7036000 (C #2, #6, IA #18, #58, #187, #237, FvH #153, #156): 400 games on improve-dev, 199-199 (2
    // draws), edge +0.000 (+0.000 to +0.000), 0 decided (0–0), 1 diverged vs control dbdc27f94: inconclusive
    // (R4319000); discount_lines.rs's r7036000_ tests settle it.
    discount_def_ids: &[
        "infiniteassault-072",
        "felinorsvshumans-034",
        "classic-002",
        "classic-006",
        "infiniteassault-018",
        "felinorsvshumans-156",
        "infiniteassault-058",
        "felinorsvshumans-153",
        "infiniteassault-187",
        "infiniteassault-237",
        // R7320000: unscreened, as R5224002's listing; enabling_spells.rs's r7320000_ tests settle it.
        "core-078",
        "felinorsvshumans-003",
        // R8152000: forced pairs (stats --force, games 1-100), the holder 50.0% -> 52.0%, paired +0.020
        // (-0.008 to +0.048), 2 decided (2–0) vs control 0f9b698ab: inconclusive (R4319000); discount_lines.rs's
        // r8152000_ tests settle it.
        "felinorsvshumans-092",
        // R7988000: unscreened, as R5224002's listing; vg_k.rs's r7988000_ tests settle it.
        "vainglorious-128",
    ],
    // R5679001, R6340000, R6420000, R6495000: unscreened, as R5224002's listing; discount_lines.rs's
    // r5679001_, r6340000_, r6420000_ and r6495000_ tests settle it.
    // R6402000 (#15, #17, #18): 400 games on improve-dev, 201-199, edge +0.005 (-0.005 to +0.015), 1 decided
    // (1–0), 8 diverged vs control ae2c03fb2: inconclusive (R4319000); discount_lines.rs's r6402000_ tests
    // settle it.
    activation_line_def_ids: &[
        "stinkyscapeplus-053",
        "stinkyscapeplusplus-001",
        "stinkyscapeplusplus-002",
        "stinkyscapeplusplus-005",
        "stinkyscapeplusplus-013",
        "stinkyscapeplusplus-014",
        "stinkyscapeplusplus-015",
        "stinkyscapeplusplus-016",
        "stinkyscapeplusplus-017",
        "stinkyscapeplusplus-018",
        "stinkyscapeplusplus-036",
        // R8001000: unscreened, as the rest; discount_lines.rs's r8001000_ tests settle it.
        "vainglorious-108",
    ],
    launch_death_def_ids: &["stinkyscapeplusplus-037", "stinkyscapeplusplus-038"],
    // R5419001: unscreened: only a listed card's line that answers its own prompts changes.
    discount_answer_lines: 9,
    // R5858000: deal screen inconclusive (R4319000: no dev deal casts a listed card); dark_skies.rs's
    // r5858000_ tests settle it.
    clear_lines: 1,
    clear_def_ids: &["felinorsvshumans-104"],
    // R5868000: screened with `yard_launch_pieces` (its comment).
    yard_lines: 1,
    // R6714001: as `AI_EVAL.cleave_board_read` (its comment); cleave.rs's r6714001_ tests settle it.
    cleave_grant_lines: 1,
    // R7318000: tribute.rs's r7318000_ tests settle it.
    tribute_lines: 1,
    tribute_line_units: 2,
    // R5419003: Half-True Craft a Card's three Discovers on its Radiant face; unscreened.
    discount_answer_depth: 3,
    // R5679003: 100 until #5679.
    events_per_node: 4,
    free_events: 1_000,
    casts_per_node: 2,
    free_casts: 5,
    // R8127000: unscreened, as R5224002's listing: only a listed card's Discovers and its recasts are
    // re-priced; heavy_steps.rs's r8127000_ tests settle it. A step that opens one took 0.32 to 0.37 ms on
    // the builder's runner against 0.045 ms for an ordinary play: about eight steps, so seven more nodes.
    catalog_discover_def_ids: &["felinorsvshumans-034"],
    catalog_discover_nodes: 7,
    catalog_cast_discovers: 2,
    max_auto_answers: 8,
    // R4697000: 3, as R4447000's tests replay. At 0 a replay cut where its world drew other cards than the
    // line's ended its turn there, which R4608000 read as evidence against a win every draw gives; the
    // screen of 3 against 0 kept 3.
    replay_fill_steps: 3,
    max_auto_answer_options: 4,
    auto_answer_seed: "ai:answers",
    lethal_max_depth: 10,
    lethal_quick_nodes: 40,
    lethal_width: 60,
    // R5119000: on, with `lethal_dive_moves` (both off are the old walk, node for node). Mirror 26's
    // turn-12 lethal rests on it, hard-vs-easy 12's turn 21 on its read through a prompt. Screen
    // inconclusive (R4319000).
    lethal_keep_attacks: true,
    // R5119000: 75. Every count from 60 to 150 holds every lethal on both logged sets; 40 and 50 lose
    // hard-vs-easy 7's turn-18 lethal (R4788000's, 157 nodes), and 200 hard-vs-easy 8's turn 12, a named
    // fixture. A count, not a share of the allowance: a share shrinks with a scaled-down allowance
    // (R2575000), and lost R4788000's reach on one of its four logged wide lethals.
    lethal_dive_moves: 75,
    lines_per_action: 2,
    // R4788000: on; screen inconclusive (R4319000).
    lethal_reach: true,
    // R4791000: on; screen inconclusive (R4319000).
    close_cut_lines: true,
    // R4797000: on; its screen against R4791000's control was inconclusive (R4319000).
    hold_opponent_turn: true,
    probe_seed: "ai:probe",
    tribute_sets: 120,
    fat_reference: 30,
    fat_min_nodes: 150,
    fat_min_lethal: 60,
    fat_budget_nodes: 600,
    expensive_def_ids: &["core-097", "classicplus-027", "vaingloriousplus-002"],
    expensive_def_nodes: 100,
    playable_first_def_ids: &["classicplus-027"],
    playable_first_nodes: 100,
    turn_scorer_def_ids: &["stinkyscape-147-2", "vainglorious-083"],
    memo_steps: 8,
    ai_turn_trap_ids: &["core-096"],
    ai_turn_trap_nodes: 40,
    judged_card_nodes: 3,
};

/// Absent from `SHADOW_WATCH`: Hard played it in pass 1 of `training/history/sweep-2026-10-07.md`, unflagged.
const CLEARED_2026_10_07: &str = "Hard plays it: no Hard flag in pass 1 of sweep-2026-10-07.md";
/// Absent from `SHADOW_WATCH`: Hard played it in pass 1 of `training/history/sweep-2026-10-18.md`, unflagged.
const CLEARED_2026_10_18: &str = "Hard plays it: no Hard flag in pass 1 of sweep-2026-10-18.md";
/// Absent from `SHADOW_WATCH`: Hard played it in pass 1 of `training/history/sweep-2026-10-28.md`, unflagged.
const CLEARED_2026_10_28: &str = "Hard plays it: no Hard flag in pass 1 of sweep-2026-10-28.md";
/// Absent from `SHADOW_WATCH`: Hard played it in pass 1 of `training/history/sweep-2026-11-13.md`, unflagged.
const CLEARED_2026_11_13: &str = "Hard plays it: no Hard flag in pass 1 of sweep-2026-11-13.md";
/// Absent from `SHADOW_WATCH`: Hard played it in pass 1 of `training/history/sweep-2026-11-29.md`, unflagged.
const CLEARED_2026_11_29: &str = "Hard plays it: no Hard flag in pass 1 of sweep-2026-11-29.md";
/// Absent from `SHADOW_WATCH`: Hard played it in pass 1 of `training/history/sweep-2026-12-08.md`, unflagged.
const CLEARED_2026_12_08: &str = "Hard plays it: no Hard flag in pass 1 of sweep-2026-12-08.md";

const BATTLEGROUNDS_CARD: &str = "a Battlegrounds card: the AI plays no game that holds one (R9249052)";
const PUZZLE_CARD: &str =
    "played in puzzles alone (R8363000): its set is held from every deck and pack, so no AI game deals it";

/// R9991000: the `reduce` calls the judge spends answering a question a tried play left open: enough for one
/// question of eight answers, twice.
pub const JUDGE_ANSWER_NODES: usize = 16;

/// #6880: the reason each `TURN_SCORER_WAIVED` card is not listed.
const NO_RANKING: &str = "its Start of turn resolves without ranking every shipped card";

/// #6880: the cards with a Start of turn on both faces that `AI_SEARCH.turn_scorer_def_ids` leaves out, each
/// with the reason it is not listed. The AI never reads it. A card is listed (R5679000) when resolving its
/// Start of turn ranks every shipped card for the state (the §10.7 scorer), which `turn_scorer_nodes`
/// (`simulate.rs`) charges `expensive_def_nodes` for on each turn start while the card is on the field. An
/// unlisted scorer is still played, so no sweep flag catches the under-budget; this table is the check.
/// - "its Start of turn resolves without ranking every shipped card": its hook reads the board it
///   changes and never calls the pool ranking, so the surcharge does not apply to it.
///
/// Test-pinned: sorted by id, each reason given, no listed card, a Start of turn on each face; and every
/// catalog card with a Start of turn on each face is listed or here.
pub const TURN_SCORER_WAIVED: &[(&str, &str)] = &[
    ("battlegrounds-004", NO_RANKING),
    ("battlegrounds-009", NO_RANKING),
    ("battlegrounds-013", NO_RANKING),
    ("battlegrounds-016", NO_RANKING),
    ("battlegrounds-017", NO_RANKING),
    ("battlegrounds-018", NO_RANKING),
    ("battlegrounds-020", NO_RANKING),
    ("battlegrounds-024", NO_RANKING),
    ("battlegrounds-035", NO_RANKING),
    ("battlegrounds-037", NO_RANKING),
    ("battlegrounds-097", NO_RANKING),
    ("classic-058", NO_RANKING),
    ("classic-088", NO_RANKING),
    ("classicplus-018", NO_RANKING),
    ("classicplus-039", NO_RANKING),
    ("classicplus-063", NO_RANKING),
    ("classicplus-070", NO_RANKING),
    ("core-006", NO_RANKING),
    ("core-009", NO_RANKING),
    ("core-037", NO_RANKING),
    ("core-040", NO_RANKING),
    ("core-058", NO_RANKING),
    ("core-065", NO_RANKING),
    ("core-091", NO_RANKING),
    ("felinorsvshumans-101", NO_RANKING),
    ("felinorsvshumans-112-6", NO_RANKING),
    ("felinorsvshumans-121", NO_RANKING),
    ("felinorsvshumans-137", NO_RANKING),
    ("felinorsvshumans-138", NO_RANKING),
    ("felinorsvshumans-158", NO_RANKING),
    ("felinorsvshumans-164", NO_RANKING),
    ("felinorsvshumans-167", NO_RANKING),
    ("felinorsvshumans-171", NO_RANKING),
    ("felinorsvshumans-172", NO_RANKING),
    ("felinorsvshumans-189", NO_RANKING),
    ("felinorsvshumans-194", NO_RANKING),
    ("infiniteassault-011", NO_RANKING),
    ("infiniteassault-015", NO_RANKING),
    ("infiniteassault-023", NO_RANKING),
    ("infiniteassault-067", NO_RANKING),
    ("infiniteassault-071", NO_RANKING),
    ("infiniteassault-094", NO_RANKING),
    ("infiniteassault-119", NO_RANKING),
    ("infiniteassault-155", NO_RANKING),
    ("infiniteassault-163", NO_RANKING),
    ("infiniteassault-183", NO_RANKING),
    ("infiniteassault-185", NO_RANKING),
    ("infiniteassault-194", NO_RANKING),
    ("infiniteassault-202", NO_RANKING),
    ("infiniteassault-203", NO_RANKING),
    ("infiniteassault-214", NO_RANKING),
    ("infiniteassault-217", NO_RANKING),
    ("infiniteassault-219", NO_RANKING),
    ("infiniteassault-221", NO_RANKING),
    ("infiniteassault-225", NO_RANKING),
    ("infiniteassault-229", NO_RANKING),
    ("infiniteassault-231", NO_RANKING),
    ("infiniteassault-233", NO_RANKING),
    ("infiniteassault-235", NO_RANKING),
    ("infiniteassault-235-1", NO_RANKING),
    ("infiniteassault-238", NO_RANKING),
    ("jlorejlards-038", NO_RANKING),
    ("meditative-007", NO_RANKING),
    ("meditative-038", NO_RANKING),
    ("meditative-041", NO_RANKING),
    ("meditative-049-2", NO_RANKING),
    ("meditative-049-3", NO_RANKING),
    ("meditative-085", NO_RANKING),
    ("stinkyscape-018-1", NO_RANKING),
    ("stinkyscape-018-2", NO_RANKING),
    ("stinkyscape-018-3", NO_RANKING),
    ("stinkyscape-067", NO_RANKING),
    ("stinkyscape-107", NO_RANKING),
    ("stinkyscape-112", NO_RANKING),
    ("stinkyscape-125", NO_RANKING),
    ("stinkyscapeplus-006", NO_RANKING),
    ("stinkyscapeplus-055", NO_RANKING),
    ("stinkyscapeplus-058", NO_RANKING),
    ("stinkyscapeplus-081", NO_RANKING),
    ("stinkyscapeplus-128", NO_RANKING),
    ("stinkyscapeplus-129", NO_RANKING),
    ("stinkyscapeplus-130", NO_RANKING),
    ("stinkyscapeplus-131", NO_RANKING),
    ("stinkyscapeplus-161", NO_RANKING),
    ("stinkyscapeplus-t-ai-05", NO_RANKING),
    ("stinkyscapeplus-t-alnilam", NO_RANKING),
    ("stinkyscapeplusplus-020", NO_RANKING),
    ("stinkyscapeplusplus-021", NO_RANKING),
    ("stinkyscapeplusplus-024", NO_RANKING),
    ("stinkyscapeplusplus-040", NO_RANKING),
    ("traininggrounds-019", NO_RANKING),
    ("traininggrounds-020", NO_RANKING),
    ("traininggrounds-060", NO_RANKING),
    ("vainglorious-049", NO_RANKING),
    ("vainglorious-150", NO_RANKING),
    ("vainglorious-197", NO_RANKING),
];

/// #6770: the cards with an Activate on both faces that `AI_SEARCH.activation_line_def_ids` leaves out, each
/// with the reason it is not listed. The AI never reads it. A card is listed (R5679001) when Hard never
/// plays it and its worth is its Activate's use on the turn it lands; each listing so far (R6340000,
/// R6420000, R6495000) took a sweep flag, its own ruling and `discount_lines.rs` beam tests, and changes
/// which line takes `discount_lines`' slot in every deck that holds the card. So a reason names its
/// evidence by report and date, never the sweep's present state, which `sweep --write` rewrites:
/// - "Hard plays it": a sweep of record saw Hard play it with its Activate.
/// - "listing candidate": Hard never played it in pass 1 of its set's sweep; listing it is its own change.
/// - "unjudged": its Activate came after its last sweep, so no sweep has flagged it either way.
/// - a token: `discount_played` (`search.rs`) marks a Play from the hand alone, which a token made on the
///   field never is, and the sweep deals no token, so none can carry the flag a listing takes.
/// - R5868000's shipyard keep, which already does for S+ #157 what a listing would.
///
/// Test-pinned: sorted by id, each reason given, no listed card, an Activate on each face; and every
/// catalog card with an Activate on each face is listed or here.
pub const ACTIVATION_LINE_WAIVED: &[(&str, &str)] = &[
    ("classic-007", CLEARED_2026_10_07),
    (
        "classic-015",
        "Hard plays it: sweep-2026-12-08.md pass 2, 30 plays in 63 playable turns",
    ),
    ("classic-020", CLEARED_2026_10_07),
    ("classic-021", CLEARED_2026_10_07),
    ("classic-023", CLEARED_2026_10_07),
    (
        "classic-042",
        "Hard plays it: sweep-2026-12-08.md pass 2, 17 plays in 57 playable turns",
    ),
    (
        "classic-064",
        "unjudged: its Activate came in #1217 (2026-10-18), after its last sweep (sweep-2026-10-07.md), so no sweep flag lists it yet",
    ),
    (
        "classic-074",
        "Hard plays it: sweep-2026-12-08.md pass 2, 13 plays in 62 playable turns",
    ),
    (
        "classic-078",
        "Hard plays it: sweep-2026-12-08.md pass 2, 19 plays in 62 playable turns",
    ),
    ("classic-081", CLEARED_2026_10_07),
    (
        "classicplus-007",
        "unjudged: its Activate came in #1724 (2026-10-23), after its last sweep (sweep-2026-10-07.md), so no sweep flag lists it yet",
    ),
    (
        "classicplus-031",
        "Hard plays it: sweep-2026-12-08.md pass 2, 5 plays in 54 playable turns",
    ),
    (
        "classicplus-034",
        "unjudged: its Activate came in #8341 (2026-12-20), after its last sweep (sweep-2026-12-15.md), so no sweep flag lists it yet",
    ),
    (
        "classicplus-042-1",
        "token that reaches a hand only as C+ #42 KY's Test's reward; the sweep deals no token, so no sweep flag can list it",
    ),
    ("classicplus-060", CLEARED_2026_10_07),
    (
        "classicplus-076-1",
        "token summoned onto the field only (C+ #76 Brother Lar), never played from a hand",
    ),
    (
        "classicplus-078",
        "Hard plays it: sweep-2026-12-08.md pass 2, 12 plays in 127 playable turns",
    ),
    (
        "core-033",
        "unjudged: its Activate came in #3973 (2026-11-15), after its last sweep (sweep-2026-10-07.md), so no sweep flag lists it yet",
    ),
    (
        "core-059",
        "Hard plays it: sweep-2026-12-08.md pass 2, 11 plays in 66 playable turns",
    ),
    (
        "core-079",
        "Hard plays it: sweep-2026-12-08.md pass 2, 8 plays in 32 playable turns; its neverPlayed in pass 1 of sweep-2026-10-07.md predates its Activate (#3125, 2026-11-05)",
    ),
    ("core-098", CLEARED_2026_10_07),
    (
        "felinorsvshumans-019",
        "Hard plays it: sweep-2026-12-08.md pass 2, 11 plays in 69 playable turns",
    ),
    (
        "felinorsvshumans-020",
        "Hard plays it: sweep-2026-12-08.md pass 2, 11 plays in 76 playable turns",
    ),
    (
        "felinorsvshumans-020-1",
        "token summoned onto the field only (FvH #20 Bomb's Activate), never played from a hand",
    ),
    (
        "felinorsvshumans-032",
        "Hard plays it: sweep-2026-12-08.md pass 2, 11 plays in 65 playable turns",
    ),
    ("felinorsvshumans-041", CLEARED_2026_11_29),
    (
        "felinorsvshumans-049-1",
        "token summoned into the backrow only (FvH #49 Candle Master's Cry), never played from a hand",
    ),
    ("felinorsvshumans-050", CLEARED_2026_11_29),
    ("felinorsvshumans-053", CLEARED_2026_11_29),
    ("felinorsvshumans-080", CLEARED_2026_11_29),
    ("felinorsvshumans-085", CLEARED_2026_11_29),
    ("felinorsvshumans-086", CLEARED_2026_11_29),
    (
        "felinorsvshumans-115",
        "Hard plays it: sweep-2026-12-08.md pass 2, 20 plays in 84 playable turns",
    ),
    (
        "meditative-001",
        "unjudged: its Activate came in #4194 (2026-11-18), after its last sweep (sweep-2026-10-12.md), so no sweep flag lists it yet",
    ),
    (
        "meditative-009",
        "unjudged: its Activate came in #4465 (2026-11-22), after its last sweep (sweep-2026-10-12.md), so no sweep flag lists it yet",
    ),
    (
        "meditative-010",
        "unjudged: its Activate came in #4194 (2026-11-18), after its last sweep (sweep-2026-10-12.md), so no sweep flag lists it yet",
    ),
    (
        "meditative-044",
        "unjudged: its Activate came in #3881 (2026-11-14), after its last sweep (sweep-2026-10-12.md), so no sweep flag lists it yet",
    ),
    (
        "meditative-047",
        "unjudged: its Activate came in #4044 (2026-11-16), after its last sweep (sweep-2026-10-12.md), so no sweep flag lists it yet",
    ),
    (
        "meditative-049-2",
        "token summoned onto the opponent's field only (M #49 YileGPT's Cry), never played from a hand",
    ),
    (
        "meditative-069",
        "Hard plays it: sweep-2026-12-08.md pass 2, 14 plays in 105 playable turns",
    ),
    (
        "meditative-075",
        "Hard plays it: sweep-2026-12-08.md pass 2, 7 plays in 43 playable turns",
    ),
    (
        "meditative-083",
        "unjudged: its Activate came in #4356 (2026-11-21), after its last sweep (sweep-2026-10-12.md), so no sweep flag lists it yet",
    ),
    (
        "meditative-097-2",
        "token that reaches a hand only from M #97's Discover or C+ #23's pool; the sweep deals no token, so no sweep flag can list it",
    ),
    (
        "meditative-097-3",
        "token that reaches a hand only from M #97's Discover or C+ #23's pool; the sweep deals no token, so no sweep flag can list it",
    ),
    (
        "meditative-097-4",
        "token that reaches a hand only from M #97's Discover or C+ #23's pool; the sweep deals no token, so no sweep flag can list it",
    ),
    (
        "meditative-097-6",
        "token that reaches a hand only from M #97's Discover or C+ #23's pool; the sweep deals no token, so no sweep flag can list it",
    ),
    (
        "meditative-097-9",
        "token that reaches a hand only from M #97's Discover or C+ #23's pool; the sweep deals no token, so no sweep flag can list it",
    ),
    ("meditativeplus-011", CLEARED_2026_10_18),
    ("meditativeplus-012", CLEARED_2026_10_18),
    (
        "meditativeplus-013",
        "Hard plays it: sweep-2026-12-08.md pass 2, 21 plays in 37 playable turns",
    ),
    (
        "puzzlebox-022",
        "played in puzzles alone (R9689002): its set is held from every deck and pack, so no AI game deals it",
    ),
    (
        "stinkyscape-018-1",
        "token summoned into the backrow only (S #18 Imitated Instrumentality), never played from a hand",
    ),
    (
        "stinkyscape-018-2",
        "token summoned into the backrow only (S #18 Imitated Instrumentality), never played from a hand",
    ),
    (
        "stinkyscape-018-3",
        "token summoned into the backrow only (S #18 Imitated Instrumentality), never played from a hand",
    ),
    ("stinkyscape-050", CLEARED_2026_10_28),
    ("stinkyscape-051", CLEARED_2026_10_28),
    (
        "stinkyscape-052",
        "Hard plays it: sweep-2026-12-08.md pass 2, 22 plays in 96 playable turns",
    ),
    ("stinkyscape-053", CLEARED_2026_10_28),
    ("stinkyscape-054", CLEARED_2026_10_28),
    (
        "stinkyscape-055",
        "Hard plays it: sweep-2026-12-08.md pass 2, 12 plays in 181 playable turns",
    ),
    ("stinkyscape-056", CLEARED_2026_10_28),
    ("stinkyscape-057", CLEARED_2026_10_28),
    (
        "stinkyscape-058",
        "Hard plays it: sweep-2026-12-08.md pass 2, 22 plays in 98 playable turns",
    ),
    (
        "stinkyscape-059",
        "Hard plays it: sweep-2026-12-08.md pass 2, 10 plays in 108 playable turns",
    ),
    ("stinkyscape-060", CLEARED_2026_10_28),
    (
        "stinkyscape-061",
        "Hard plays it: sweep-2026-12-08.md pass 2, 17 plays in 84 playable turns",
    ),
    ("stinkyscape-062", CLEARED_2026_10_28),
    (
        "stinkyscape-063",
        "Hard plays it: sweep-2026-12-08.md pass 2, 26 plays in 97 playable turns",
    ),
    (
        "stinkyscape-064",
        "Hard plays it: sweep-2026-12-08.md pass 2, 14 plays in 124 playable turns",
    ),
    (
        "stinkyscape-065",
        "Hard plays it: sweep-2026-12-08.md pass 2, 5 plays in 135 playable turns",
    ),
    (
        "stinkyscape-066",
        "Hard plays it: sweep-2026-12-08.md pass 2, 2 plays in 64 playable turns",
    ),
    ("stinkyscape-112", CLEARED_2026_10_28),
    ("stinkyscape-116", CLEARED_2026_10_28),
    ("stinkyscape-140", CLEARED_2026_10_28),
    (
        "stinkyscape-141",
        "Hard plays it: sweep-2026-12-08.md pass 2, 14 plays in 133 playable turns",
    ),
    ("stinkyscape-142", CLEARED_2026_10_28),
    ("stinkyscape-143", CLEARED_2026_10_28),
    ("stinkyscape-148", CLEARED_2026_10_28),
    (
        "stinkyscape-168",
        "unjudged: its Activate came in #3125 (2026-11-05), after its last sweep (sweep-2026-10-28.md), so no sweep flag lists it yet",
    ),
    ("stinkyscape-169", CLEARED_2026_10_28),
    ("stinkyscape-170", CLEARED_2026_10_28),
    (
        "stinkyscape-171",
        "listing candidate: Hard never played it in pass 1 of sweep-2026-10-28.md (29 affordable turns); sweep-2026-12-08.md pass 2: 11 plays in 137 playable turns",
    ),
    (
        "stinkyscape-172",
        "Hard plays it: sweep-2026-12-08.md pass 2, 7 plays in 71 playable turns",
    ),
    (
        "stinkyscape-173",
        "listing candidate: Hard never played it in pass 1 of sweep-2026-10-28.md (8 affordable turns); sweep-2026-12-08.md pass 2: 20 plays in 110 playable turns",
    ),
    (
        "stinkyscape-175",
        "Hard plays it: sweep-2026-12-08.md pass 2, 33 plays in 56 playable turns",
    ),
    (
        "stinkyscape-t-propagation-layer",
        "token in the Drone Battleship's pile on the field only (S #36 Drone Core X), never played from a hand",
    ),
    (
        "stinkyscapeplus-008",
        "Hard plays it: sweep-2026-12-08.md pass 2, 16 plays in 66 playable turns",
    ),
    (
        "stinkyscapeplus-009",
        "listing candidate: Hard never played it in pass 1 of sweep-2026-11-13.md (7 affordable turns); sweep-2026-12-08.md pass 2: 40 plays in 121 playable turns",
    ),
    ("stinkyscapeplus-010", CLEARED_2026_11_13),
    ("stinkyscapeplus-011", CLEARED_2026_11_13),
    ("stinkyscapeplus-019", CLEARED_2026_11_13),
    ("stinkyscapeplus-029", CLEARED_2026_11_13),
    ("stinkyscapeplus-035", CLEARED_2026_11_13),
    (
        "stinkyscapeplus-038",
        "Hard plays it: sweep-2026-12-08.md pass 2, 32 plays in 53 playable turns",
    ),
    ("stinkyscapeplus-055", CLEARED_2026_11_13),
    (
        "stinkyscapeplus-057",
        "unjudged: its base face's Activate came in #8341 (2026-12-20), after its last sweep (sweep-2026-12-15.md), so no sweep flag lists it yet",
    ),
    ("stinkyscapeplus-059", CLEARED_2026_11_13),
    (
        "stinkyscapeplus-109",
        "Hard plays it: sweep-2026-12-08.md pass 2, 39 plays in 94 playable turns",
    ),
    ("stinkyscapeplus-124", CLEARED_2026_11_13),
    (
        "stinkyscapeplus-125",
        "Hard plays it: sweep-2026-12-08.md pass 2, 39 plays in 63 playable turns",
    ),
    (
        "stinkyscapeplus-126",
        "listing candidate: Hard never played it in pass 1 of sweep-2026-11-13.md (18 affordable turns); sweep-2026-12-08.md pass 2: 32 plays in 147 playable turns",
    ),
    ("stinkyscapeplus-127", CLEARED_2026_11_13),
    (
        "stinkyscapeplus-136",
        "Hard plays it: sweep-2026-12-08.md pass 2, 10 plays in 89 playable turns",
    ),
    (
        "stinkyscapeplus-143",
        "Hard plays it: sweep-2026-12-08.md pass 2, 6 plays in 122 playable turns",
    ),
    (
        "stinkyscapeplus-144",
        "listing candidate: Hard never played it in pass 1 of sweep-2026-11-13.md (11 affordable turns); sweep-2026-12-08.md pass 2: 21 plays in 209 playable turns",
    ),
    (
        "stinkyscapeplus-145",
        "listing candidate: Hard never played it in pass 1 of sweep-2026-11-13.md (3 affordable turns); sweep-2026-12-08.md pass 2: 12 plays in 95 playable turns",
    ),
    (
        "stinkyscapeplus-146",
        "listing candidate: Hard never played it in pass 1 of sweep-2026-11-13.md (12 affordable turns); sweep-2026-12-08.md pass 2: 12 plays in 144 playable turns",
    ),
    (
        "stinkyscapeplus-147",
        "Hard plays it: sweep-2026-12-08.md pass 2, 27 plays in 148 playable turns",
    ),
    (
        "stinkyscapeplus-148",
        "listing candidate: Hard never played it in pass 1 of sweep-2026-11-13.md (5 affordable turns); sweep-2026-12-08.md pass 2: 8 plays in 100 playable turns",
    ),
    (
        "stinkyscapeplus-157",
        "R5868000's yard_lines already keeps a line that played this shipyard past the width, as a listing would",
    ),
    (
        "stinkyscapeplus-160",
        "listing candidate: Hard never played it in pass 1 of sweep-2026-11-13.md (16 affordable turns); sweep-2026-12-08.md pass 2: 14 plays in 103 playable turns",
    ),
    (
        "stinkyscapeplusplus-003",
        "Hard plays it: sweep-2026-12-08.md pass 2, 3 plays in 21 playable turns",
    ),
    ("stinkyscapeplusplus-004", CLEARED_2026_12_08),
    (
        "stinkyscapeplusplus-006",
        "Hard plays it: sweep-2026-12-08.md pass 2, 1 plays in 16 playable turns",
    ),
    ("stinkyscapeplusplus-019", CLEARED_2026_12_08),
    ("stinkyscapeplusplus-022", CLEARED_2026_12_08),
    (
        "vainglorious-004-4",
        "a token VG #4 Mobile Losers and VG #166 Roll Lock: Support summon onto the field without Rush, so its \
         Alt-Attack waits on an attack it does not have the turn it lands (R5865208), the turn a listing \
         reads; Hard casts Mobile Losers by its text: vg_r_losers_shop.rs's scene (R7995000)",
    ),
    (
        "vainglorious-011",
        "Hard plays it: sweep-2026-12-19.md pass 2, its Activate landed 5 times in 5 plays and 28 playable turns (Radiant 7 in 7 and 15); its End of turn is priced as a Field Spell's (R7980005)",
    ),
    (
        "vainglorious-012",
        "sweep-2026-12-19.md cleared it (no flag on either face in pass 1): its Activate is one Freeze (Radiant: of a permanent), a step the walk reaches unlisted as vainglorious_b.rs's Activate scenes show (R5865662)",
    ),
    (
        "vainglorious-015",
        "Hard plays it: no Hard flag in pass 1 of sweep-2026-12-19.md; its one-step Activate (Rush, Radiant Charge) is reached unlisted, as vainglorious_b.rs's Boots scene shows (R5865662)",
    ),
    (
        "vainglorious-018",
        "Hard plays it: #5865's sweep of 2026-12-15 (pass 1, 8 seeds a face), its Activate used 2 times in 3 plays and 10 playable turns (Radiant 4 in 3 and 4)",
    ),
    (
        "vainglorious-019",
        "Hard plays it: #5865's sweep of 2026-12-15 (pass 1, 8 seeds a face), its Activate used once in 3 plays and 3 playable turns (Radiant 6 in 4 and 4)",
    ),
    (
        "vainglorious-021",
        "Hard plays it: #5865's sweep of 2026-12-15 (pass 1, 8 seeds a face), its Activate used 4 times in 3 plays and 13 playable turns (Radiant 1 in 1 and 6)",
    ),
    (
        "vainglorious-025",
        "Hard plays it: #5865's sweep of 2026-12-15 (pass 1, 8 seeds a face), its Activate used 4 times in 2 plays and 6 playable turns (Radiant 8 in 5 and 6)",
    ),
    (
        "vainglorious-030",
        "unjudged: #10742 (2027-01-01) made its Start of turn an Activate after its last sweep (sweep-2026-12-30.md), a step the walk reaches unlisted as vg_power_items.rs's r10742006_ scene shows",
    ),
    (
        "vainglorious-035",
        "Hard plays it: #5865's sweep of 2026-12-15 (pass 1, 8 seeds a face), its Activate used 0 times in 1 plays and 5 playable turns (Radiant 1 in 3 and 3)",
    ),
    (
        "vainglorious-040",
        "Hard plays it: #5865's sweep of 2026-12-15 (pass 1, 8 seeds a face), its Activate used 4 times in 2 plays and 5 playable turns (Radiant 1 in 1 and 1)",
    ),
    (
        "vainglorious-041",
        "Hard plays it: #5865's sweep of 2026-12-15 (pass 1, 8 seeds a face), its Activate used once in 1 plays and 5 playable turns (Radiant 5 in 1 and 15)",
    ),
    (
        "vainglorious-053",
        "Hard plays it: no Hard flag in pass 1 of sweep-2026-12-19.md",
    ),
    (
        "vainglorious-054",
        "Hard plays it: sweep-2026-12-19.md pass 2, 3 plays in 20 playable turns (Radiant 10 in 14), the Activate its Harmony, Discord or Power Ballad option grants used 7 times (R7985000)",
    ),
    (
        "vainglorious-055",
        "Hard plays it: no Hard flag in pass 1 of sweep-2026-12-19.md",
    ),
    (
        "vainglorious-056",
        "Hard plays it: sweep-2026-12-19.md's pass 2 (24 games a face), its Activate used 10 times in 6 plays (Radiant 16 in 9), past pass 1's watch (1 play in 5 playable turns); laid and poured the same turn unlisted, vg_wave2_items.rs (R7982002)",
    ),
    (
        "vainglorious-057",
        "Hard plays it: no Hard flag in pass 1 of sweep-2026-12-19.md",
    ),
    (
        "vainglorious-058",
        "Hard plays it: sweep-2026-12-19.md pass 2, 5 plays and 12 uses in 23 playable turns (Radiant 5 and 10 in 8)",
    ),
    (
        "vainglorious-059",
        "Hard plays it: sweep-2026-12-19.md pass 2, 5 plays and 13 uses in 41 playable turns (Radiant 3 and 4 in 29); its tax is an open Nerf the evaluation prices (R5246000), one step the walk reaches unlisted (R7983001)",
    ),
    (
        "vainglorious-060",
        "Hard plays it: sweep-2026-12-19.md pass 2, 5 plays and 7 uses in 19 playable turns (Radiant 8 and 14 in 20)",
    ),
    (
        "vainglorious-062",
        "Hard plays it: sweep-2026-12-19.md pass 2, 3 plays and 2 uses in 47 playable turns (Radiant 3 and 5 in 11)",
    ),
    (
        "vainglorious-063",
        "Hard plays it: #5865's sweep of 2026-12-15 (pass 1, 8 seeds a face), its Activate used 3 times in 2 plays and 3 playable turns (Radiant 0 in 2 and 2)",
    ),
    (
        "vainglorious-064",
        "Hard plays it: sweep-2026-12-19.md pass 2, 3 plays and 6 uses in 29 playable turns (Radiant 6 and 13 in 30); its Discover is one step the walk reaches unlisted (R5865662, R7983001)",
    ),
    (
        "vainglorious-069",
        "listing candidate: #5865's sweep of 2026-12-15 (pass 1): Hard played it 3 times in 6 playable turns (Radiant 1 in 2) and never used an Activate, which only its Wolf's Maw or Iron Mandate option grants; listing it is that Heroic choice's question",
    ),
    (
        "vainglorious-070",
        "Hard plays it: #5865's sweep of 2026-12-15 (pass 1, 8 seeds a face), its Activate used 5 times in 2 plays and 14 playable turns (Radiant 6 in 2 and 6)",
    ),
    (
        "vainglorious-072",
        "listing candidate: #5865's sweep of 2026-12-15 (pass 1): Hard played it 7 times and never Embiggened it, the only face with its Activate",
    ),
    (
        "vainglorious-073",
        "Hard plays it: #5865's sweep of 2026-12-15 (pass 1, 8 seeds a face), its Activate used 3 times in 2 plays and 3 playable turns (Radiant 5 in 2 and 5)",
    ),
    (
        "vainglorious-076",
        "Hard plays it: sweep-2026-12-19.md pass 2, its Activate used 11 times in 6 plays and 36 playable turns (Radiant 16 in 6 and 21) (R7987000)",
    ),
    (
        "vainglorious-081-1",
        "token that reaches a hand only from VG #81 The Mimicked Otherworld; the sweep deals no token, so no sweep flag can list it",
    ),
    (
        "vainglorious-081-3",
        "token that reaches a hand only from VG #81 The Mimicked Otherworld; the sweep deals no token, so no sweep flag can list it",
    ),
    (
        "vainglorious-081-4",
        "token that reaches a hand only from VG #81 The Mimicked Otherworld; the sweep deals no token, so no sweep flag can list it",
    ),
    (
        "vainglorious-081-5",
        "token that reaches a hand only from VG #81 The Mimicked Otherworld; the sweep deals no token, so no sweep flag can list it",
    ),
    (
        "vainglorious-084",
        "Hard plays it: #5865's sweep of 2026-12-15 (pass 1, 8 seeds a face), its Activate used 2 times in 3 plays and 1 playable turns (Radiant 0 in 3 and 3)",
    ),
    (
        "vainglorious-089",
        "Hard plays it: #5865's sweep of 2026-12-15 (pass 1, 8 seeds a face), its Activate used 9 times in 5 plays and 12 playable turns (Radiant 1 in 1 and 3)",
    ),
    (
        "vainglorious-097-2",
        "token that reaches a hand only from VG #81 The Mimicked Otherworld; the sweep deals no token, so no sweep flag can list it (R7997005)",
    ),
    (
        "vainglorious-109",
        "Hard plays it: no flag in pass 1 of sweep-2026-12-19.md at either tier or face",
    ),
    (
        "vainglorious-116",
        "Hard plays it: sweep-2026-12-19.md pass 2, its Activate used 4 times in 3 plays and 25 playable turns (Radiant 4 in 4 and 41) (R7989000)",
    ),
    (
        "vainglorious-117",
        "Hard plays it: sweep-2026-12-19.md pass 2, its Activate used 8 times in 6 plays and 28 playable turns (Radiant 12 in 9 and 30) (R7989000)",
    ),
    (
        "vainglorious-126",
        "Hard plays it: pass 2 of sweep-2026-12-19.md, Hard's 7 plays over 24 games with its Activate used 1 time (Radiant 9 plays, 8 uses); its Activate only Tributes it, undoing its own Lock, which the walk reaches in one step",
    ),
    (
        "vainglorious-134",
        "Hard plays it: sweep-2026-12-19.md pass 1, its Activate used 8 times in 4 plays and 6 playable turns; its error flag there was the placeholder panic R7985001 removed (R7989000)",
    ),
    (
        "vainglorious-135",
        "Hard plays it: sweep-2026-12-19.md pass 2, its Activate used 11 times in 6 plays and 31 playable turns (Radiant 15 in 8 and 35) (R7989000)",
    ),
    (
        "vainglorious-152",
        "Hard plays it: sweep-2026-12-19.md pass 2, its Activate used 8 times in 6 plays and 15 playable turns (Radiant 24 in 8 and 13) (R7989000)",
    ),
    (
        "vainglorious-162",
        "Hard plays it: no flag in pass 1 of sweep-2026-12-19.md at either tier or face; its Activates are one step each (a Jump to a lane, a Pierce hit on its own lane), which the walk reaches unlisted",
    ),
    (
        "vainglorious-170",
        "Hard plays it: sweep-2026-12-19.md pass 2, its Activate used 19 times in 6 plays (Radiant 12 in 3), \
         watched and cleared (R7998001)",
    ),
    (
        "vainglorious-172",
        "an Alt-Attack (R5865208), barred the turn it lands as an attack is, for it has no Rush: no line uses it the turn it lands, so a listing (R5679001) would mark none",
    ),
    (
        "vainglorious-180",
        "Hard plays it: sweep-2026-12-19.md cleared it in pass 1; its Activate is one step, a random Minion scored on the board as it lands, and vg_minions.rs's scenes play it and use it the same turn unlisted, on both faces (R7991000)",
    ),
    (
        "vainglorious-183",
        "Hard plays it: sweep-2026-12-19.md cut it short; issue #7991's sweep of 2026-12-20, pass 2, used its Activate 22 times in 8 plays and 14 playable turns (Radiant 18 in 7 and 9), and vg_minions.rs's scenes set it and use it the same turn unlisted, on both faces (R7991000)",
    ),
    (
        "vainglorious-191",
        "Hard plays it: sweep-2026-12-19.md pass 2, its Activate used 19 times in 6 plays and 19 playable turns (Radiant 19 in 9 and 11); each use casts a token Spell the walk scores in one step, and vg_minions.rs's scene casts its Cascade unlisted (R7991000)",
    ),
    (
        "vainglorious-199",
        "its one Activate tributes itself (R384), its way out of the damage each miss deals, which spends the \
         card rather than earning on the turn it lands; Hard plays it: sweep-2026-12-19.md cleared it",
    ),
    (
        "vainglorious-200",
        "Hard plays it: sweep-2026-12-19.md pass 2, its reward's Activate used 3 times in 7 plays (Radiant 3 \
         in 7), watched and cleared (R7998001)",
    ),
    (
        "vainglorious-201",
        "Hard plays it: sweep-2026-12-19.md pass 2, its Activate used 5 times in 2 plays (Radiant 13 in 5), \
         watched and cleared (R7998001)",
    ),
    (
        "vainglorious-202",
        "a one-step Activate (a luck-based card added to hand) the walk reaches unlisted: R7998001's scene, \
         vg_spell_luck_disenchant.rs; sweep-2026-12-19.md cut it short",
    ),
    (
        "vainglorious-214",
        "a one-step Activate (a heal) the walk reaches unlisted: R7980001's scene, vg_defense_items.rs, heals with \
         it the turn the Plate lands",
    ),
    (
        "vainglorious-215-7",
        "token summoned onto the field only (VG #215 Frozen Through Time's last reward), never played from a hand",
    ),
    (
        "vainglorious-216",
        "Hard plays it: sweep-2026-12-19.md pass 2, its Activate used 12 times in 5 plays and 26 playable turns (Radiant 10 in 7 and 34) (R7989000)",
    ),
    (
        "vaingloriousplus-001",
        "Hard plays it: sweep-2026-12-28.md pass 1, its Activate used 5 times in 4 plays (Radiant)",
    ),
    (
        "vaingloriousplus-003",
        "Hard plays it: sweep-2026-12-28.md pass 1, 2 plays in 4 playable turns (Radiant 5 in 5, its Activate used once)",
    ),
];

/// #6879: the cards with a `starshipLaunched` trigger on both faces (a Piece's "When launched" or an answer
/// to any launch) that `AI_SEARCH.launch_death_def_ids` leaves out, with why. Listing one takes a ruling
/// (R5678001). A reason cites a dated report, a ruling or the card's shape; a new card is "unjudged".
/// Test-pinned: sorted, reasoned, unlisted, a launch trigger on each face; every such card is listed or here.
pub const LAUNCH_DEATH_WAIVED: &[(&str, &str)] = &[
    ("battlegrounds-029", BATTLEGROUNDS_CARD),
    ("battlegrounds-098", BATTLEGROUNDS_CARD),
    ("stinkyscape-090", CLEARED_2026_10_28),
    ("stinkyscape-106", CLEARED_2026_10_28),
    (
        "stinkyscape-131",
        "a Piece whose trigger answers a launch only while it stands face-down in its backrow; a copy \
         fused into a Starship adds nothing to the launch",
    ),
    (
        "stinkyscape-133",
        "Hard plays it: sweep-2026-12-08.md pass 2, 27 plays in 74 playable turns",
    ),
    (
        "stinkyscape-136",
        "R5678001 rejects listing it: listing it moved run_sim's elite fights out of their band \
         (R3586001); deaths.rs's r5678001_an_unlisted_piece_is_priced_without_its_launch pins it unlisted",
    ),
    (
        "stinkyscapeplus-075",
        "not a Starship Piece (a Unit): its death fuses nothing into a Dormant Starship (R1852000)",
    ),
    (
        "stinkyscapeplus-087",
        "not a Starship Piece (a Field Spell): its death fuses nothing into a Dormant Starship (R1852000)",
    ),
    ("stinkyscapeplus-154", CLEARED_2026_11_13),
    (
        "stinkyscapeplus-156",
        "Hard plays it: sweep-2026-12-08.md pass 2, 28 plays in 109 playable turns",
    ),
];

/// `AI_EVAL.keyword`: the worth of each keyword in `unitView.keywords` (spent Divine Shield and Reborn
/// are already gone). A kind with no entry here (`of` answers `None`) or one at 0 is in `WAIVED_KEYWORDS`
/// with its reason.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct KeywordWeights {
    #[serde(rename = "Taunt")]
    pub taunt: f64,
    #[serde(rename = "Divine Shield")]
    pub divine_shield: f64,
    #[serde(rename = "Lifesteal")]
    pub lifesteal: f64,
    #[serde(rename = "Poisonous")]
    pub poisonous: f64,
    #[serde(rename = "Reborn")]
    pub reborn: f64,
    #[serde(rename = "Charge")]
    pub charge: f64,
    #[serde(rename = "Rush")]
    pub rush: f64,
    #[serde(rename = "First Strike")]
    pub first_strike: f64,
    #[serde(rename = "Trample")]
    pub trample: f64,
    #[serde(rename = "Cleave")]
    pub cleave: f64,
    /// R346: its hits ignore Armor, worth about what Trample is.
    #[serde(rename = "Pierce")]
    pub pierce: f64,
    #[serde(rename = "Indestructible")]
    pub indestructible: f64,
    #[serde(rename = "Immutable")]
    pub immutable: f64,
    #[serde(rename = "Stack")]
    pub stack: f64,
    #[serde(rename = "Lucky")]
    pub lucky: f64,
    /// E35: no Spell targets it or touches it — protection from removal, and from its owner's buffs.
    #[serde(rename = "Immune to Spells")]
    pub immune_to_spells: f64,
    /// R783000: its attacks take no strike back from a defender that is not Ranged.
    #[serde(rename = "Ranged")]
    pub ranged: f64,
    /// R783002, R783003: in Attack Position only Flying and Ranged attackers may attack it.
    #[serde(rename = "Flying")]
    pub flying: f64,
    /// R783004: a hand card's face-down play; a unit on the field has no use for it.
    #[serde(rename = "Cloaked")]
    pub cloaked: f64,
    /// R783010: the Lock it makes as it arrives; a unit already on the field has made it.
    #[serde(rename = "Crater")]
    pub crater: f64,
    /// R783012: one more play from the graveyard after the unit dies.
    #[serde(rename = "Flashback")]
    pub flashback: f64,
    /// R636: a second attack each turn (`attacks_per_turn`); `face_threat` already counts the second swing
    /// at the next turn's face, so this is the body's worth for it in trades.
    #[serde(rename = "Windfury")]
    pub windfury: f64,
    /// R10098000: a kill of the Unit it attacked frees one more attack (R3543003): the body's worth for it.
    #[serde(rename = "Frenzy")]
    pub frenzy: f64,
    /// R3543002, R4353002: no attack may target it, nor a Spell or Field Spell while it is in play, its
    /// controller's own included, and it never stands in Defense Position.
    #[serde(rename = "Evasive")]
    pub evasive: f64,
    /// R5236010, R5223001: any damage that lowers its Health destroys it. No flat worth: `with_keywords`
    /// takes it as a share of `health`'s worth once per point of health past `AI_FRAGILE_KEPT_HEALTH`, and
    /// not on an Indestructible unit, which a Fragile hit does not destroy (R69): so the more health, the
    /// more it costs, never more than leaves the body of an X/1.
    #[serde(rename = "Fragile")]
    pub fragile: f64,
    /// R5236020, R5223001: each luck roll of the card's counts this much less Lucky, a net below 0 kept as the
    /// worst of the extra rolls. Counted as `lucky` is, once for each entry whatever its n.
    #[serde(rename = "Unlucky")]
    pub unlucky: f64,
    /// R5865500: no flat worth: the share of a crit's expected extra damage (`crits::crit_odds`, doubling's
    /// extra half) priced at `attack`'s weight, by the live odds on the field and the printed Crit in hand.
    #[serde(rename = "Crit")]
    pub crit: f64,
}

impl KeywordWeights {
    /// `weights[kind]`: the entry for a keyword kind, `None` for a kind the table does not name.
    pub fn of(&self, kind: KeywordKind) -> Option<f64> {
        match kind {
            KeywordKind::Taunt => Some(self.taunt),
            KeywordKind::DivineShield => Some(self.divine_shield),
            KeywordKind::Lifesteal => Some(self.lifesteal),
            KeywordKind::Poisonous => Some(self.poisonous),
            KeywordKind::Reborn => Some(self.reborn),
            KeywordKind::Charge => Some(self.charge),
            KeywordKind::Rush => Some(self.rush),
            KeywordKind::FirstStrike => Some(self.first_strike),
            KeywordKind::Trample => Some(self.trample),
            KeywordKind::Cleave => Some(self.cleave),
            KeywordKind::Pierce => Some(self.pierce),
            KeywordKind::Indestructible => Some(self.indestructible),
            KeywordKind::Immutable => Some(self.immutable),
            KeywordKind::Stack => Some(self.stack),
            KeywordKind::Lucky => Some(self.lucky),
            KeywordKind::ImmuneToSpells => Some(self.immune_to_spells),
            KeywordKind::Ranged => Some(self.ranged),
            KeywordKind::Flying => Some(self.flying),
            KeywordKind::Cloaked => Some(self.cloaked),
            KeywordKind::Crater => Some(self.crater),
            KeywordKind::Flashback => Some(self.flashback),
            KeywordKind::Windfury => Some(self.windfury),
            KeywordKind::Frenzy => Some(self.frenzy),
            KeywordKind::Evasive => Some(self.evasive),
            KeywordKind::Fragile => Some(self.fragile),
            KeywordKind::Unlucky => Some(self.unlucky),
            KeywordKind::Crit => Some(self.crit),
            _ => None,
        }
    }
}

/// #10099: each keyword kind `AI_EVAL.keyword` gives no weight, or 0, with what reads it instead or why nothing
/// does. The AI never reads it. Test-pinned: in `KeywordKind::ALL`'s order, no kind with a weight.
pub const WAIVED_KEYWORDS: &[(KeywordKind, &str)] = &[
    (
        KeywordKind::Stack,
        "0.0: a way to play the card (§6.1), which the search tries; a body in play gains nothing",
    ),
    (
        KeywordKind::CantAttack,
        "`can_swing` takes the unit's attack off its worth (§4.2)",
    ),
    (KeywordKind::Armor, "priced by the point, at `armor_point`"),
    (
        KeywordKind::Animated,
        "a backrow card with stats counts `animated_share` of its Unit's worth (R2280000)",
    ),
    (
        KeywordKind::AnimatedOnYourTurn,
        "counts `animated_share` as Animated does (R2280000), and `animating_attackers_read` its attack",
    ),
    (
        KeywordKind::Brittle,
        "`brittle_share` takes its share off the whole card (R3793000: and off the threat)",
    ),
    (KeywordKind::SpellDamage, "priced by the point, at `spell_damage`"),
    (
        KeywordKind::ImmuneToTribalHate,
        "retired: only shipped catalog snapshots print it (R940)",
    ),
    (
        KeywordKind::Windfury,
        "0.0: `face_threat` counts the second swing (R636); #1602's screen of 1.0 was inconclusive (R4319000)",
    ),
    (
        KeywordKind::Temporary,
        "`temporary_discount` off the card in hand; it does nothing in play (R637)",
    ),
    (
        KeywordKind::Deft,
        "`deft_defense_attacks` counts its whole attack in Defense Position (R49)",
    ),
    (
        KeywordKind::Untributable,
        "no worth of its own: it only stops a Tribute or a Sacrifice of the card (R1220)",
    ),
    (
        KeywordKind::Equip,
        "a way to play the card, which the search tries (R1086)",
    ),
    (
        KeywordKind::Cloaked,
        "0.0: a hand card's face-down play, which the search tries (R783004)",
    ),
    (
        KeywordKind::Crater,
        "0.0: a unit in play has already made its Lock (R783010)",
    ),
    (
        KeywordKind::Flashback,
        "0.0: `graveyard_playable` prices the second play, in the graveyard (R783012)",
    ),
    (
        KeywordKind::Tradable,
        "`dead_tradable_discount` in hand, and the search tries its Trade (R4154400)",
    ),
    (
        KeywordKind::Disenchant,
        "a hand card's action, which the search tries (R7760022)",
    ),
    (
        KeywordKind::StarshipPiece,
        "its death is priced by the copy it fuses into the Starship (R2566000)",
    ),
    (
        KeywordKind::Starship,
        "only shipped catalog snapshots print it (R3038001)",
    ),
    (
        KeywordKind::CantDefend,
        "no worth of its own: `legal_actions` offers it no switch to Defense Position (R2657000)",
    ),
    (
        KeywordKind::Evolve,
        "no card prints it: `evolve_price` prices the card's own evolution (R4648000)",
    ),
    (
        KeywordKind::Burn,
        "no card prints it: `afflicted` prices the counter (R3822000)",
    ),
    (
        KeywordKind::Toxic,
        "no card prints it: `afflicted` prices the counter (R3822000)",
    ),
    (
        KeywordKind::Giga,
        "no worth of its own: its zones (R3546000) and Cleave's splash (R4257000) are read off the board",
    ),
    (
        KeywordKind::Flexible,
        "a choice of row as the card is played, which the search tries (R3543000)",
    ),
    (
        KeywordKind::Frenzy,
        "no worth of its own yet: the Taunt walk alone counts its swing back (R3543003, R4402000)",
    ),
    (
        KeywordKind::Woozy,
        "its counter only blurs its owner's own view (R3548001), which the AI does not read",
    ),
    (
        KeywordKind::Durability,
        "no use left prices no Activate (R5223001)",
    ),
    (
        KeywordKind::Wide,
        "no worth of its own: its zones (R10308000) and its missing Defense Position (R10308001) are read off the \
         board and `legal_actions`",
    ),
    (
        KeywordKind::TwoManL,
        "no worth of its own: the pair it makes (R10343020) is read off the board and `legal_actions`",
    ),
    (
        KeywordKind::TwoManR,
        "no worth of its own: the pair it makes (R10343020) is read off the board and `legal_actions`",
    ),
];

/// Every weight `evaluate` reads, as numbers (AI_EVAL's shape without its literal types).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EvalWeights {
    /// won: +win − state.turn; lost: −win + state.turn.
    pub win: f64,
    /// result "draw".
    pub drawn: f64,
    /// heroValue(h) = h <= 0 ? −win : heroHealth × sqrt(h × start): h the hero's `effective_life`, start
    /// its `starting_life` (R964000).
    pub hero_health: f64,
    /// Per point of the enemy hero's health, on top of its concave value: damage to the enemy hero
    /// shortens the race by the same amount whatever its health, and a draw at the turn cap is no win.
    pub enemy_health: f64,
    /// Share of a printed Taunt and a point of Armor that Defense Position's grants are worth (§4.1).
    pub position_grants: f64,
    /// Whether Defense Position's discount (`position_grants`) leaves a unit's own Taunt alone and
    /// takes its Armor off only when Armor is on the body. Off, it takes a Taunt unit's Taunt and a
    /// point of Armor off whatever the Taunt's source.
    pub defense_own_taunt_kept: bool,
    /// Per point of heroArmorOf.
    pub hero_armor: f64,
    /// Per point of unitView.attack.
    pub attack: f64,
    /// The share of a Defense-Position unit's attack that counts (§4.1: it cannot attack until a
    /// switch spends its exertion, but it still strikes back in full).
    pub defense_attack_share: f64,
    /// Whether a Deft unit in Defense Position (R49: it can switch to Attack and attack in the same
    /// turn) keeps its whole attack in `unit_worth` and counts as an attacker in `face_threat`. Off, it
    /// is read as any Defense-Position unit is.
    pub deft_defense_attacks: bool,
    /// R1849005, #3287: whether `face_threat` counts an attack only when `attack_restriction` lets its
    /// unit hit the hero. While The Gauntlet acts, a Unit in its lanes (`GAUNTLET_LANES`) never may, so the
    /// threat and pressure terms, `wall_switches` and the learned features count none of its attacks. Off,
    /// every unit that may swing counts.
    pub gauntlet_bars_face_attacks: bool,
    /// R3793000, #3793: whether `face_threat` and `could_attack_next_turn` (so the threat and pressure
    /// terms, `wall_switches`, `stands_down` and the learned features) leave out a unit its own Brittle tick
    /// destroys at its controller's next turn start, before it can attack (`crumbles_before_swing`); its
    /// Brittle share already discounts `unit_worth`. Off, every unit that may swing counts.
    pub brittle_crumbles_before_swing: bool,
    /// R4065000, #4065: whether the reads `brittle_crumbles_before_swing` names leave out a unit the first
    /// tick of its own Burn and Toxic destroys before its controller's next attacks (a Burn at the turn's
    /// end, R4154000; a Toxic at its controller's turn start; `afflicted_before_swing`). Its affliction
    /// discount already prices `unit_worth` (R3822000). Off, every unit that may swing counts.
    pub affliction_kills_before_swing: bool,
    /// R4170000, #4170: whether `evaluate`'s threat and pressure terms, where they read a side's attacks as
    /// this turn's (`NextSwing` has that side, on turn, swing first), apply the engine's refusals of this
    /// turn: a Frozen unit counts no attack, though it thaws at this turn's cleanup, one summoning sick
    /// without Rush or Charge none, and one with Rush but no Charge none on the hero. `face_threat`'s
    /// end-of-turn read, `could_attack_next_turn`, `can_swing` and `unit_worth` are untouched.
    pub frozen_sick_before_swing: bool,
    /// R5745000, #5745: whether `can_swing` and `face_threat` read a unit its own text keeps summoning sick
    /// (`stays_sick`, R5237004) as sick on its controller's next turn too (`kept_sick_bars`).
    pub kept_sick_read: bool,
    /// R9319000, #9319: whether `face_threat`, `stands_down` and `reveal_chance` count `animating_attackers`.
    pub animating_attackers_read: bool,
    /// R3550001, R3560007, #3909: whether `face_threat` and `damage_past_taunts_with` read the static
    /// attack rules the engine applies outside the plain Taunt walk. A unit that can only attack the Unit
    /// directly across (S+ #37 Scorch) never may hit a hero, so `face_threat` asks `attack_restriction` of
    /// it as of a Unit in The Gauntlet's lanes, landing nothing past the Taunts. An attacker that Ignores
    /// Taunt, printed (S+ #121 Toxopid) or given (R5865963: VG #23 Bonesaw, #80.3 Mechanic Break), is bound
    /// by no Taunt, Defense Position's included, and a carried Taunt (R446, C+ #33 Ivory Tower) binds no
    /// attacker (#9241). Off, none is read.
    pub static_attack_flags_read: bool,
    /// R3937000, #3937: whether `damage_past_taunts_with` (so `face_threat`, the threat and pressure terms,
    /// `wall_switches`, `ready_gap` and the learned features) walks the Taunts as the opponent would: an
    /// attacker a Taunt stops whole (Armor, or a First Strike that destroys it) waits until the Taunt falls,
    /// and the larger of two orders counts, smallest first and each Taunt broken first by the smallest
    /// attacker that destroys it alone. Off, the old order, and a stopped attacker is spent.
    pub best_attack_order_past_taunts: bool,
    /// R1124, R4065001, #4065: whether a hit from a source that exiles what it damages
    /// (`exiles_on_damage`, Meditative #72 The Banisher) reads as a Poisonous one in the AI's combat reads
    /// (`blow` through `Side`, `kills_and_survives`, the Taunt walk of `damage_past_taunts_with` and its
    /// Cleave splash, `breaks_alone`, `falls_to_first_strike`), and `trade_value` prices what it exiles at
    /// its whole `unit_worth`, no Death left and no Reborn body back. Off, it reads as plain damage.
    pub exile_on_damage_read: bool,
    /// R4064000, R4064001, #4064: whether the static reads of a hit (the Taunt walk under
    /// `damage_past_taunts_with` and all that reads it; `blow`, `kills_and_survives`, the reply's `fight`,
    /// `trade_value` and `face_value`; `coming_hero_ticks` and `afflicted`) follow §4.4 steps 3a and 3b: a
    /// hit whose source's damage Burns or is Toxic deals nothing and counts as the counter it adds, and
    /// each side's damage pools (S+ #42 Force Projector, S+ #123 Oct) soak what they have left, once across
    /// its hits in counted order, refilled where that side's turn starts before they land. Off, every hit
    /// is damage and no pool soaks.
    pub pool_and_conversion_read: bool,
    /// R4257000, #4257: whether the static Cleave reads (`cleaved_neighbours_with`: the Taunt walk of
    /// `damage_past_taunts_with` by these weights, the reply's `trade_value` by `AI_EVAL`'s) take the
    /// engine's splash, `query::cleave_struck` less the target: a GIGA is beside the target from either of
    /// its lanes and met once (R3546001), and beside a Unit standing in the backrow only a Unit standing
    /// there is (R1081000). The walk then tries a third order: at a Taunt, the first Cleave attacker that
    /// destroys it alone goes first when its splash meets a later Taunt and the two are not both one lane
    /// wide. Off, the one-lane splash and the two orders.
    pub giga_cleave_read: bool,
    /// R4402000, #4402: whether the Taunt walk of `damage_past_taunts_with` (and all that reads it, the
    /// Duos pool loss included) reads each Taunt's strike back (§4.3), with the §4.4 steps that can stop
    /// it, as `falls_to_first_strike` reads a First Strike one. An attacker the strike back destroys still
    /// lands that hit (R59) but none of its later swings (R636), and the wounds and popped shield a strike
    /// back leaves carry to its next swing; a Ranged attacker takes none from a non-Ranged Taunt (R783000).
    /// A Frenzy attacker that destroys the Taunt it attacked and survives has one swing back, never past
    /// `attacks_per_turn` (R3543003, R9659000); an exiling hit's removal and a Cleave splash's kill free none. Off,
    /// every swing counts and Frenzy frees none.
    pub strike_back_survival_read: bool,
    /// R4805000, #4805: whether the Taunt walk of `damage_past_taunts_with` (so `face_threat`, `ready_gap`
    /// and all that read them) lands a Cleave splash on every unit it strikes: one without Taunt, or a
    /// Taunt the walk has passed, as its earlier hits and splashes left it (gone, or back as its Reborn
    /// body), spending the pools in the engine's order, a Trample attacker's excess going to the hero (§4.4
    /// step 9). Off, a splash on such a unit counts nothing.
    pub splash_trample_read: bool,
    /// #6714: whether `unit_worth` prices Cleave by what its splash can meet (R6714000), the beam keeps
    /// `AI_SEARCH.cleave_grant_lines` (R6714001) and a Cleave Spell's widest picks lead (R6714002). Off, Cleave
    /// is a flat `keyword.cleave`.
    pub cleave_board_read: bool,
    /// R4798000, #4798: whether the body a Reborn unit comes back as (`reborn_return`, so `kill_worth`, the
    /// Taunt walk and `afflicted_before_swing`) is the engine's own (`reborn_body_of`): its keeper's card,
    /// on the side it died on (R2618000), a unit token's summoned X/X kept (R175). Off, it is the unit
    /// reset to its owner with its printed stats.
    pub reborn_body_read: bool,
    /// R5228000, #5228: whether the Taunt walk of `damage_past_taunts_with` (and all that reads it) wears
    /// the defending hero's own Armor 1 per hit it meets (§4.4 step 2, R5183000), Trample excesses first,
    /// then the free hits, through one count per walk (`HeroHitSteps::wearing`); a Pierce
    /// hit, an aura's or a modifier's Armor and a hero immune to damage wear nothing. With it, `face_value`
    /// adds the hero's own Armor the hit wears, at `hero_armor` a point (`armor_wear_value`, R5310000,
    /// #5310). Off, each hit meets the whole Armor and prices no wear.
    pub armor_wear_read: bool,
    /// R9318000, #9318: whether the Taunt walk gives a hit lethal by itself to a face-up guard on the hero's
    /// side (§4.4 step 4a, R1204) and an Indestructible Taunt takes nothing. Off, every hit past the Taunts
    /// lands and such a Taunt wears down. Screen inconclusive, 2 decided (0-2), kept by its scenes.
    pub lethal_guard_read: bool,
    /// R5229000, #5229: whether the static reads of a hit, with `pool_and_conversion_read`, follow §4.4
    /// step 7's riders (R3540002, R4783001, `riders_of`): a hit that leaves its target standing adds the
    /// Burn and the Toxic its source's riders state. `blow` reports them, `trade_value` prices them
    /// (`riders_price`), `face_value` adds their ticks on a hero the hit does not kill
    /// (`hero_ticks_added_by`), and the Taunt walk counts a hero hit's Burn as one more hit at the turn's
    /// end (R4154000). The lethal solver's walk, which never ends the turn, reads it off
    /// (`lethal::LETHAL_WALK`). Off, no hit adds a counter.
    pub damage_rider_read: bool,
    /// R7998002 to R7998004, R9021000, R9091000: whether `material` prices a side's rest-of-game player
    /// modifiers (`lasting_mods_worth`, `lent_hand_worth`).
    pub lasting_player_mods_read: bool,
    /// Per point of unitView.health (current).
    pub health: f64,
    /// Per point of unitView.armor.
    pub armor_point: f64,
    /// R9570000: the share of its Health and Armor a Unit Frozen forever without Taunt still counts in
    /// `unit_worth`: it never acts again, but a Tribute, a Bounce or a Vanilla can still use or free it. At 1
    /// it counts whole.
    pub frozen_forever_share: f64,
    /// Per keyword (`KeywordWeights`).
    pub keyword: KeywordWeights,
    /// E6: per point of Spell Damage a unit has (a Spell its controller casts deals that much more), or a
    /// backrow card acting face-up lends, inside its Brittle share (R7983000).
    pub spell_damage: f64,
    /// B3.3: a card with a Brittle count n is worth (1 − brittleDiscount / n) of itself — half at
    /// Brittle 1, the next tick away from crumbling — on the board, in the backrow and in the own hand.
    pub brittle_discount: f64,
    /// B3.1: a readable backrow card with Animated and stats (R2280000) is a Unit in waiting, worth this
    /// share of its unit face's `unitWorth` on top of its backrow value. Animated, it stands in a unit
    /// zone and is a unit. Its coming attack is the threat term's, as a standing Unit's is (R9319000).
    pub animated_share: f64,
    /// Own hand card: handCard + handPerCost × min(queryCost(def), handCostCap).
    pub hand_card: f64,
    pub hand_per_cost: f64,
    pub hand_cost_cap: f64,
    /// R9124000: whether an own hand card counts one crystal less for each its cost stands past the most the
    /// seat can have (`evaluate::crystals_past_reach`), and no discount until it is within them.
    pub hand_cost_reach: bool,
    /// Added per own Radiant hand card.
    pub radiant_in_hand: f64,
    /// R423: per effect a Radiant Call to Chaos rolls past its base face's one, the share of the card's
    /// per-cost hand price (`hand_per_cost` × min(cost, `hand_cost_cap`)) it adds. Its Radiant text is
    /// then priced at what it does, two more casts of the base face, in place of `radiant_in_hand`'s flat
    /// price when that is more (#1886).
    pub radiant_chaos_effect: f64,
    /// #1143: when both faces of an own hand card are Units, the share that counts of what the face it
    /// will enter with (Radiant when it is, its buffs and tuning) is worth over its printed base face, by
    /// the stat and keyword weights above, none of the field's layers. On top of `radiant_in_hand`, which
    /// prices the Radiant text.
    pub radiant_face_share: f64,
    /// R7993000: whether an own held Trace is priced at its rarity's `trace_cost`, not its X's 0.
    pub trace_cost_read: bool,
    /// Per Plague Counter on a unit (§10.1, R454: Fed Fauci's stored mana engine, a Corpse
    /// Plantation's unspent price), on top of the body's worth and outside its Brittle share.
    pub plague_counter: f64,
    /// Per grade step a readable backrow card's counter has climbed past E (§10.1, R27/R62:
    /// Combo-Index's cascade), plus one for a rise this turn's plays already arm.
    pub grade_counter: f64,
    /// R7980000: per hit of the enemy's hardest-hitting Unit that one of the side's Units survives under its
    /// side's hit cap (VG #9 Slumbering Husk, R5865200) beyond those it survives without it
    /// (`defense_items::capped_hits`, at most `AI_HIT_CAP_HITS_MAX` a Unit).
    pub hit_cap_hit: f64,
    /// B3.4, R65: taken off an own hand card per crystal its `costMod` (a Degrade's +1, an Upgrade's −1)
    /// moves its cost; a cheaper card gains it.
    pub hand_cost_delta: f64,
    /// R637: the share of its worth an own Temporary hand card loses: cleanup discards it unless played.
    pub temporary_discount: f64,
    /// R4154400: the share of its worth an own Tradable hand card loses while neither this turn's crystals
    /// nor its next refresh's pay for it (`evaluate::dead_in_hand`): a Trade swaps it into the deck for a
    /// draw, so holding it is worth less than a playable card. At 0 nothing is read.
    pub dead_tradable_discount: f64,
    /// R4440002: the share of its worth an own hand card that pays Credits as a Resource does as it is
    /// played or discarded (`pays_credits_like_a_resource`, Stinkyscape #89 Spice, R4410000) loses: it is
    /// Credits waiting to be cashed, so its play, the sale, gains the difference (#4440). The seat's own
    /// hand only, which it reads. At 0 nothing is read.
    pub credits_card_discount: f64,
    /// R961, R962: per step a Jade Counter has climbed toward the next threshold it has not crossed. A
    /// crossing's worth is the Jade Beauty it summons or ascends, which `unit_worth` prices.
    pub jade_step: f64,
    /// R437: the share of an enemy unit's `unit_worth` a side banks while its own delayed effect marks it for
    /// anything but a steal with room to land (`allured_share`): a pending destroy, which its controller still
    /// has a turn to answer. A destroy's mark on an Indestructible unit, which it spares (R46), banks nothing.
    pub marked_share: f64,
    /// R9517000: that share for a unit the side has Allured (R963) and has room to take. The steal moves the
    /// unit's worth from one side to the other, so 2.0 is the whole swing; it stays below, as the unit's
    /// controller has a turn to use, trade or Sacrifice it first.
    pub allured_share: f64,
    /// R846: per extra turn owed.
    pub extra_turn: f64,
    /// R846: the share of `extra_turn` an own hand card whose script owes an extra turn adds to its hand
    /// value (`jackioh_engine::is_extra_turn_card`, which the build finds, #3116): the beam sees that turn
    /// only on the turn it can pay for the card (#1886).
    pub extra_turn_in_hand: f64,
    /// R1855003: per miss a side's Scanning Probes have banked (`PlayerState.anomaly_misses`), each
    /// adding its steps to every later scan's chances. Own side only: a miss is silent (#1886).
    pub anomaly_miss: f64,
    /// R2250001, R1853002: per Credit the side holds (`PlayerState.market_credits`), priced at what it
    /// buys: the Marketplace asks `MARKETPLACE_CREDITS_PER_MANA` a mana, which the hand prices at
    /// `hand_per_cost`. Own side only (#2389).
    pub market_credit: f64,
    /// R458: per rest-of-game start-of-turn effect a side holds (`ModifierKind::StartOfTurnEffect`:
    /// Classic+ #52's card each turn, Call to Chaos's eternal cast, R1241), an annuity paid at each of
    /// its holder's turn starts, and each pays its holder. In a decision its turns left count instead
    /// (R9020000, `evaluate::held_effects_worth`).
    pub start_of_turn_effect: f64,
    /// R848, R849: what a side's closest held alternative win (`ModifierKind::AltWin`) is worth at its
    /// threshold. It counts the square of the progress toward it (`alt_win_progress`), so the last
    /// steps weigh most: for its holder a plan, for the holder's enemy a danger.
    pub alt_win: f64,
    /// R7054000: the cliff an enemy alternative win in its next turn's reach costs, as `lethal_threat`.
    pub alt_win_in_reach: f64,
    /// R7054000: a Board win's reach per next-turn crystal, of the lesser total (R849).
    pub alt_win_reach_board: f64,
    /// R7054000: a Health win's reach per next-turn crystal.
    pub alt_win_reach_health: f64,
    /// R7054000: a Graveyard win's reach per next-turn crystal, capped at the hand's count.
    pub alt_win_reach_cards: f64,
    /// B5 E27 (Classic #37 Last Hurrah): the share of its worth a hand card loses while a delayed
    /// discard of its owner's hand waits (`DELAYED_DISCARD_HAND_HOOK`), unless it is played first. A
    /// Temporary card (R637) keeps the smaller of the two shares, not their product.
    pub doomed_hand_discount: f64,
    /// #2928, R454, R65: the share of its hand price (`hand_card_value`) a card counts while it lies in
    /// a graveyard its owner may play it from (`playable_from_graveyard`: its own Flashback, R783012, a
    /// lent one, R1869003, or a field permission such as Second Wind's), either side's, since a
    /// graveyard is public. At 0 nothing is read.
    pub graveyard_playable: f64,
    /// R3951100: while a Feng Shui acts (Meditative #40, R981–R985), the share that counts of what the
    /// seat's next face-up play is worth to it (`evaluate::feng_shui_outlook`): of its own hand's cards a
    /// Feng Shui would judge, the best verdict its last element gives one, a reward at what the card would
    /// gain in hand as Radiant and a punishment at the hit's cost on the hero curve, and no Rock to come (R9280007).
    /// At 0 nothing is read.
    pub feng_shui_outlook: f64,
    /// §3.2, R13, R3695001: the share of its `unit_worth` a card dormant under one of the seat's own
    /// unit piles counts. It resumes when the cards above it leave.
    pub dormant_share: f64,
    /// §3.2, R3695001: per card dormant under a pile the evaluation counts but does not value card by card: the
    /// enemy's unit piles, and every backrow pile, its own and the enemy's.
    pub dormant_card: f64,
    /// R2380000: the share of its awake `unit_worth` a Dormant card on the field (§6.1, R1839000)
    /// keeps per turn left on its countdown, so one that wakes in n of its controller's turns counts
    /// this to the power n of what it will be.
    pub slumber_turn_share: f64,
    /// R2380000: the share of its awake `unit_worth` a Dormant card with no countdown counts, one
    /// that waits for an effect to wake it (the Dormant Starship's launch).
    pub slumber_waiting_share: f64,
    /// R2424000: the share of what a unit's Death leaves its controller (`evaluate::death_price`) that
    /// `unit_worth` adds; `kill_worth` takes the whole price off a kill, as Reborn's body. Below 1, so
    /// killing a unit whose Death pays its owner is worth less than its body. R2687000: `material` adds
    /// the same share for each backrow card the seat can read, either side's, outside its Brittle share.
    pub death: f64,
    /// R2477000, R2565000, R2689000: the share of what a card's turn hooks give its controller
    /// (`evaluate::turn_hook_price`: one firing of each, its start-of-turn and end-of-turn hooks' once
    /// for each time its controller's turn runs them) that `material` adds for each backrow card the seat
    /// can read, either side's, and `unit_worth` adds for each unit on the field.
    pub turn_hook: f64,
    /// R7319000: the share of a staying card's per-turn firing (`evaluate::stay_firings`) each turn past the
    /// next keeps of the one before; at 0 it counts one firing. A held effect's too (R9020000).
    pub stay_turn_share: f64,
    /// R5868000: the pieces a Dormant shipyard is expected to hold at its launch; `evaluate::yard_price`
    /// counts a fuse for each still to come, at least one. At 1 it counts one (R3575402).
    pub yard_launch_pieces: f64,
    /// R2564000: the share of what one use of a unit's Activate gives its controller
    /// (`evaluate::activation_price`) that `unit_worth` adds, inside the Brittle share, the seat's units
    /// and the enemy's alike. R2603000: `material` adds it, inside the card's Brittle share, for each
    /// backrow card the seat can read, on either side.
    pub activation: f64,
    /// R2688000: the share of what a unit's next attack gives its controller through its attack hooks
    /// (`evaluate::attack_hook_price`) that `unit_worth` adds, inside the Brittle share, while the unit
    /// may attack, the seat's units and the enemy's alike.
    pub attack_hook: f64,
    /// R3064000: the share of what a Dormant card's awakening gives its controller through its wake
    /// trigger (`evaluate::awaken_price`) that `slumber_worth` adds, inside its slumber share, the seat's
    /// sleepers and the enemy's alike.
    pub awaken: f64,
    /// R4648000: the share of an unevolved card's probed evolution (`evaluate::evolve_price`: one run of
    /// its Evolve text's price × the runs its text takes now × `evaluate::evolve_closeness`) that
    /// `unit_worth` adds, inside the Brittle share, the seat's units and the enemy's alike. At 0 nothing
    /// reads it and the root spends no probe node on it.
    pub evolve: f64,
    /// R4648000: how close a card counts as standing to evolving when it waits on an event (its own
    /// trigger, a Stack, or a hand the seat cannot see: `evaluate::EvolveCondition::Event`).
    pub evolve_event_share: f64,
    /// R5247000: the share of what the events a unit's text answers give its controller
    /// (`evaluate::trigger_price`: one of each event the root stages that its triggers name, summed) that
    /// `unit_worth` adds, inside the Brittle share, the seat's units and the enemy's alike. At 0 nothing
    /// reads it and the root spends no probe node on it.
    pub trigger: f64,
    /// R7322000: the share of one reveal's worth of an own face-down Trap (`evaluate::trap_prices`), times
    /// its chance (`evaluate::reveal_chance`), that `material` adds. At 0 the root probes nothing.
    pub trap_reveal: f64,
    /// R9126000: the share of an open quest's reward (`evaluate::quest_prices`), times the square of its
    /// progress over its goal, that `material` adds for each face-up quest card, either side's. Below 1, so a
    /// reward taken beats one still to come. At 0 nothing reads it and the root probes nothing.
    pub quest: f64,
    /// R3822000: for each point of damage a unit's Burn and Toxic will deal it over `AI_AFFLICTION_TICKS`
    /// of its controller's turn starts (`evaluate::afflicted`), up to its health, the share of a `health`
    /// point taken off its worth; a Divine Shield a tick takes costs the same share of
    /// `keyword.divine_shield`. At most 1, so more health is never worth less.
    pub unit_affliction: f64,
    /// R3822000: a unit the nth tick of its Burn and Toxic kills keeps (1 − unitDoomed / n) of the rest of
    /// its worth. Brittle n crumbles at the same stage, so the smaller of this share and its Brittle share
    /// (`brittle_discount`) counts.
    pub unit_doomed: f64,
    /// R3822000, R9738000: the share of what the hero's coming Burn and Toxic ticks and the fatigue of its
    /// coming draws past its deck (`evaluate::coming_hero_ticks`) cost on `hero_value`'s curve that its side loses. For the enemy hero, the same share of that life
    /// also counts at `enemy_health`.
    pub hero_affliction: f64,
    /// An unseen hand card is valued as if it cost this (a seen one too with `seen_hand_read` off).
    pub opponent_hand_cost: f64,
    /// Issue #8659: whether `material` and `infinite_mana_freed` read a seen enemy hand card (R7599000) by
    /// its face.
    pub seen_hand_read: bool,
    /// A readable backrow card: backrowBase + backrowPerCost × queryCost(def).
    pub backrow_base: f64,
    pub backrow_per_cost: f64,
    /// R2490000: a Unit standing in the backrow is priced once, as the Unit the unit walk priced
    /// — the backrow walk skips it. Off, it keeps the old backrow price on top.
    pub standing_unit_priced_once: bool,
    /// A backrow card the seat cannot read (on the enemy's side of the ledger).
    pub enemy_face_down: f64,
    /// R8571000: what such a card adds to `enemy_face_down`, per crystal of the cost it shows, for each turn
    /// of the seat's it has stood past the first (`evaluate::standing_face_down`, at most
    /// `AI_STANDING_FACE_DOWN_TURNS`), so a line that reveals or removes a trap the seat has long played
    /// around gains it back. 0 turns it off.
    pub standing_face_down: f64,
    /// Per library card up to libraryComfort.
    pub library_card: f64,
    pub library_comfort: f64,
    /// R5455000: the share of what a Radiant mark or a `costMod` on a card of the seat's own library would be
    /// worth on that card in hand (`evaluate::library_marks_worth`). Below 1, since a deck card may never be
    /// drawn. Only a card that differs from its `knownAs` record counts, and the enemy's library is never read.
    pub library_marks: f64,
    /// R9090000: the share of what a card the searched line shuffled into the deciding seat's own library is
    /// worth, times the chance it is drawn, that it counts (`evaluate::library_created_worth`).
    pub library_created: f64,
    /// Per crystal left at the end of the seat's own turn (terminal only).
    pub unspent_mana: f64,
    /// R3695000: per crystal of a passed line's Float that a "Float reduces cost" card in the seat's own
    /// hand took toward its crystals (`evaluate::float_credit`), each card up to the cost it still owed
    /// above them.
    pub float_discount: f64,
    /// R1224: per mana owed on the coming refreshes (Jlarna's credit line) — a debt is coming
    /// turns' mana spent early.
    pub owed_mana: f64,
    /// R844: per crystal a side will not get from the refreshes it still has to lose past this turn's,
    /// each at its last refresh's crystals (`mana.max`), the first with the rider it spends.
    pub lost_refresh: f64,
    /// §2.3: per crystal a side's next-turn rider moves its coming refresh by, signed, floored as the
    /// refresh floors it, and nothing while that refresh is lost (R844).
    pub next_turn_mana: f64,
    /// R5122000: per crystal of unconditional price hike on the coming turn (`evaluate::coming_cost_hike`),
    /// scaled by `next_turn_mana` and `AI_TAXED_PLAYS`.
    pub cost_hike: f64,
    /// R9125000: per crystal the price Auras take off a side's next plays, signed (`price_auras`), scaled by
    /// `next_turn_mana`.
    pub price_aura: f64,
    /// R9125000: per crystal a side's "until used" price rules still waiting take off its next plays
    /// (`price_auras`), scaled by `next_turn_mana`.
    pub waiting_discount: f64,
    /// R5246000: per open Nerf on an enemy hand card (`evaluate::hand_nerfs`): a crystal its `costMod` made it
    /// dearer, a `TUNE_STAT_TOTAL` of stats below its face, a keyword lost or a harmful one gained, a step a
    /// number moved the worse way. A secret Nerf (R1845000) and an Upgrade count none.
    pub enemy_hand_nerf: f64,
    /// R5246000, R4590001: per live `RandomTargetsNextSpell` on a side (`evaluate::coming_random_targets`,
    /// IA #130 Prompt Injection), taken off that side in `material`.
    pub random_targets: f64,
    /// R5353000: per play the seat's opponent's coming turn loses to Locks on its empty unit zones
    /// (`evaluate::locked_unit_plays`), in crystals, scaled by `next_turn_mana`. The seat's own side is never read.
    pub enemy_zone_lock: f64,
    /// R9571000: the crystals a turn the seat's opponent loses with its whole unit row Locked for good
    /// (`evaluate::lasting_locks`), scaled by `next_turn_mana` and the turns the decision expects, each at
    /// `stay_turn_share` of the one before. The seat's own side is never read.
    pub enemy_lasting_lock: f64,
    /// R7999000: per crystal a side's coming maxima stand above (signed) those its count alone gives while it
    /// holds a max mana upkeep (VG #190's Payday Loan; `evaluate::upkeep_crystals`).
    pub max_mana_upkeep: f64,
    /// R9131020: per deal a side has taken with VG #190 Deal with the Devil (`evaluate::deals_taken`), so the
    /// seat takes one its price would put off.
    pub deal_taken: f64,
    /// R9019000: per crystal a side's coming maxima stand above (signed) those its turns started alone give,
    /// each refresh at `stay_turn_share` of the one before, while it holds no max mana upkeep
    /// (`evaluate::lasting_crystals`: FvH #152, #18 and #72.1, IA #135, Stinkyscape #7, S+ #95).
    pub lasting_max_mana: f64,
    /// R5413000: per crystal an infinite-mana card on a side's field will free it (its hand's cost above
    /// its maximum mana, `evaluate::infinite_mana_worth`), scaled by `next_turn_mana` and the card's
    /// nearness to waking.
    pub infinite_mana: f64,
    /// Per point of faceThreat(enemy) against the seat.
    pub threat_per_damage: f64,
    /// When faceThreat(enemy) >= the seat's life (`effective_life`, R964000), less the pool's coming loss
    /// in a Duos duel (R4188000).
    pub lethal_threat: f64,
    /// R6828000: per point of faceThreat(enemy) past that life, on top of `lethal_threat`.
    pub overkill_per_damage: f64,
    pub pressure_per_damage: f64,
    pub lethal_pressure: f64,
    /// The share of the threat terms that counts when `seat` swings first (evaluate's "seat" frame).
    pub answerable_threat: f64,
    /// Lethal pressure when `seat` swings first: the enemy has no turn left to answer it.
    pub lethal_on_board: f64,
    /// From this turn on, damage on the enemy hero gains value, rising linearly to the turn cap.
    pub closing_from: f64,
    /// The extra value per point of enemy hero damage once the turn cap is reached (a draw scores 0).
    pub closing_weight: f64,
}

/// `AI_EVAL.hand_per_cost`: an own hand card's worth per mana of its cost, which `market_credit` reads
/// too (#2389).
pub const AI_HAND_PER_COST: f64 = 0.3;

/// R7993000: the mean cost of the cards a Common Trace may become, to the half crystal; test-pinned.
pub const AI_TRACE_COST_COMMON: f64 = 1.5;
pub const AI_TRACE_COST_RARE: f64 = 2.0;
pub const AI_TRACE_COST_EPIC: f64 = 3.0;
pub const AI_TRACE_COST_LEGENDARY: f64 = 3.5;
pub const AI_TRACE_COST_MYTHIC: f64 = 4.5;

/// R7993000: a held Trace's price by rarity, never computed per node.
pub const fn trace_cost(rarity: Rarity) -> f64 {
    match rarity {
        Rarity::Common | Rarity::Token => AI_TRACE_COST_COMMON,
        Rarity::Rare => AI_TRACE_COST_RARE,
        Rarity::Epic => AI_TRACE_COST_EPIC,
        Rarity::Legendary => AI_TRACE_COST_LEGENDARY,
        Rarity::Mythic => AI_TRACE_COST_MYTHIC,
    }
}

/// R7998004: the Disenchants an own Disenchant watch (VG #133) is priced at.
pub const AI_DISENCHANT_WATCH_DISENCHANTS: f64 = 1.0;

/// R7998004: the keys of a Disenchant watch's data that hold its Credits, one per rarity.
pub const AI_DISENCHANT_WATCH_CREDIT_KEYS: [&str; 5] = ["common", "rare", "epic", "legendary", "mythic"];

/// R9091000: the Lucky points infinite luck (VG #80.5) is worth, twice Lucky 3's, the most a card gives. By
/// reasoning, unscreened: the best of n + 1 rolls gains n/(n + 1) - 1/2 on the mean, 0.25 at 3 and 0.5 with
/// no end to them.
pub const AI_INFINITE_LUCK_POINTS: f64 = 6.0;

/// R9091000: the key of a summon watch's data that holds the stats it sets (FvH #4).
pub const AI_SUMMON_WATCH_STATS_KEY: &str = "stats";

/// R9021000: the last card a play watch lists, and the unlisted one its play adds.
pub const AI_CHAIN_LAST_CARDS: [(&str, &str); 3] = [
    ("stinkyscapeplus-113", "stinkyscapeplus-114"),
    ("stinkyscapeplus-118", "stinkyscapeplus-119"),
    ("stinkyscapeplus-133-4", "stinkyscapeplus-133-5"),
];

/// R9020000: the firings `start_of_turn_effect` stands for, its holder's next two turns'. One of them is what
/// a firing without a root price counts (R9127000).
pub const AI_HELD_EFFECT_FLAT_FIRINGS: f64 = 2.0;

/// R9131020: VG #190 Deal with the Devil, whose deals taken `EvalWeights::deal_taken` prices.
pub const AI_DEAL_CARD: &str = "vainglorious-190";

/// R9131020: M #26 Alternate Fate, traded away beside the seat's own Field Spell or Field Trap, or while its
/// opponent shows none (`evaluate::dead_in_hand`).
pub const AI_TRADED_BY_FIELD_CARDS: [&str; 1] = ["meditative-026"];

/// R10232011: VG #1 Cataclysm Black, a board clear that discards the hand, traded away unless the seat wants it
/// cast (`evaluate::dead_in_hand`).
pub const AI_TRADED_CLEARS: [&str; 1] = ["vainglorious-001"];
/// R10232011: the other Cast on Discard cards in hand that make such a clear worth its discard.
pub const AI_TRADED_CLEAR_DISCARD_CASTS: usize = 3;
/// R10232011: the most other cards in hand its discard is no loss of.
pub const AI_TRADED_CLEAR_SMALL_HAND: usize = 1;

/// R10742010: VG+ #10 Fufuka, a Death given to one Unit, traded away unless the seat's own field holds a Unit worth
/// bringing back (`evaluate::dead_in_hand`).
pub const AI_TRADED_RESUMMONS: [&str; 1] = ["vaingloriousplus-010"];
/// R10742010: the least printed Cost of such a Unit.
pub const AI_TRADED_RESUMMON_MIN_COST: i32 = 3;

/// R10742019: the cards the AI plays on the other side alone, where its opponent has room: VG #141 Gold Treant, whose
/// Death pays its controller's opponent. Only a face that may go there (`plays_on_either_side`), so not the Radiant.
pub const AI_PLAYED_ACROSS: [&str; 1] = ["vainglorious-141"];

/// R10742009: the quests the AI sees through once their card stands on its field, VG #215 Frozen Through Time, and
/// each one's goals with the hand card whose cast meets it. The evaluation prices no Winter's step (R7996001).
pub const AI_QUESTS_SEEN_THROUGH: &[(&str, &[(&str, &str)])] = &[(
    "vainglorious-215",
    &[
        ("first-winter", "vainglorious-215-1"),
        ("second-winter", "vainglorious-215-2"),
        ("third-winter", "vainglorious-215-3"),
    ],
)];

/// R9127000: the held effects no probe prices, so each firing counts the flat one: both players hold them,
/// and a price for each side would no longer cancel out (R9020000).
pub const AI_UNPRICED_HELD_EFFECTS: [&str; 2] = [
    "stinkyscapeplus-t-tears-of-the-kwzki-tree",
    "stinkyscapeplus-t-the-enigmata",
];

/// R9127000: the firings whose median prices a held effect that draws at random. A mean let one tail set it.
pub const AI_HELD_EFFECT_SAMPLES: usize = 5;

/// R9127000: the most nodes a decision's held-effect probes (`evaluate::held_effect_prices`) spend: a node and
/// its events per firing, `AI_HELD_EFFECT_SAMPLES` at most an effect, and a play for a card in hand.
pub const AI_HELD_EFFECT_PROBE_NODES: usize = 24;

/// R9127000: the hand cards whose play starts a rest-of-game effect, cast at the root to price it.
/// Test-pinned (`crates/tools/tests/tree.rs`): each card that starts one is here or in
/// `HELD_EFFECT_WAIVED`.
pub const AI_HELD_EFFECT_CARDS: &[&str] = &[
    "classicplus-052",
    "stinkyscape-126",
    "stinkyscapeplus-026",
    "stinkyscapeplus-082",
    "stinkyscapeplus-166",
    "vainglorious-102",
    "vainglorious-139",
];

/// R9127000: why the three Calls to Chaos are no `AI_HELD_EFFECT_CARDS`.
const HELD_EFFECT_ONE_ROLL: &str =
    "only one of its random entries starts the effect, so a cast at the root seldom would; priced once held";

/// R9127000: the cards that start a rest-of-game effect not in `AI_HELD_EFFECT_CARDS`, each with why its play
/// is not cast to price it. The AI never reads it.
pub const HELD_EFFECT_WAIVED: &[(&str, &str)] = &[
    ("meditative-095", HELD_EFFECT_ONE_ROLL),
    (
        "stinkyscape-039",
        "its Death starts the effect, not its play; priced once held",
    ),
    ("stinkyscape-151", HELD_EFFECT_ONE_ROLL),
    (
        "stinkyscapeplus-080",
        "a cast at the root all but never changes a play: #9852's forced pairs (stats --force, games 1-400), \
         the holder 45.5% -> 45.2%, paired -0.002 (-0.007 to +0.002), 1 decided (0–1), 2 diverged vs control \
         e20725b2a, inconclusive (R4319000), and a listing was to be kept only on a gain; priced once held",
    ),
    (
        "stinkyscapeplus-t-tears-of-the-kwzki-tree",
        "both players hold its effect (AI_UNPRICED_HELD_EFFECTS)",
    ),
    (
        "stinkyscapeplus-t-the-enigmata",
        "both players hold its effect (AI_UNPRICED_HELD_EFFECTS)",
    ),
    ("traininggrounds-039", HELD_EFFECT_ONE_ROLL),
];

/// R9020000: S+ #82 Endless Expedition, whose held effect fires at every other turn (R5888000).
pub const AI_ALTERNATE_EFFECT: &str = "stinkyscapeplus-082";

/// R9020000: the key of its data that holds its caster's `turns_started` at the cast.
pub const AI_ALTERNATE_EFFECT_START: &str = "startedAt";

/// R6714000: the share of `keyword.cleave` a Cleave unit that may swing keeps whatever its splash meets.
pub const AI_CLEAVE_BASE_SHARE: f64 = 0.5;

/// R6714000: the share of `keyword.cleave` added per neighbour the unit's best splash meets.
pub const AI_CLEAVE_NEIGHBOUR_SHARE: f64 = 0.5;

pub const AI_EVAL: EvalWeights = EvalWeights {
    win: 1_000_000.0,
    drawn: 0.0,
    hero_health: 1.0,
    enemy_health: 1.0,
    position_grants: 0.0,
    defense_own_taunt_kept: true,
    hero_armor: 0.6,
    attack: 1.2,
    defense_attack_share: 0.5,
    deft_defense_attacks: true,
    gauntlet_bars_face_attacks: true,
    brittle_crumbles_before_swing: true,
    affliction_kills_before_swing: true,
    frozen_sick_before_swing: true,
    // #5745: unscreened (training/improve.md, A screen): only Old Grum is kept sick, so a deal screen would
    // decide no deals; tests/ai/kept_sick.rs settles it.
    kept_sick_read: true,
    // #9319: 400 games on improve-dev, 199-201, edge -0.005 (-0.015 to +0.005), 1 decided (0–1), 18 diverged vs
    // control aec28a191: inconclusive (R4319000); animating_attackers.rs's r9319000_ tests settle it.
    animating_attackers_read: true,
    static_attack_flags_read: true,
    best_attack_order_past_taunts: true,
    exile_on_damage_read: true,
    pool_and_conversion_read: true,
    giga_cleave_read: true,
    // #4402: on; screen inconclusive (R4319000).
    strike_back_survival_read: true,
    // #4805: on; screen inconclusive (R4319000).
    splash_trample_read: true,
    // #6714: 400 games on improve-dev, 200-200, edge 0.000 (-0.020 to +0.020), 4 decided (2–2), 35 diverged vs
    // control 07f276796: inconclusive (R4319000); cleave.rs's r6714000_ to r6714002_ tests settle it.
    cleave_board_read: true,
    // #4798: on; its screen changed no decision (R4319000).
    reborn_body_read: true,
    // #5228 and #5310 (R5310000, the wear in `face_value`): on; both screens inconclusive (R4319000).
    armor_wear_read: true,
    lethal_guard_read: true,
    // #5229: on; screen inconclusive (R4319000).
    damage_rider_read: true,
    // #7998: on, by reasoning, unscreened (R7998002 to R7998004); #9091: screen inconclusive (R9091000).
    lasting_player_mods_read: true,
    health: 1.0,
    armor_point: 0.8,
    // R9570000 (issue #9570): 0.1, a 25/25 at 2.5 and an own 14/14 at 1.4, under a live 1/1's 2.2.
    // Forced pairs (stats --force stinkyscape-002, games 1-120), the holder 41.7% -> 43.3%, paired +0.017
    // (-0.023 to +0.057), 6 decided (4–2), 47 diverged vs control b275633fe: inconclusive (R4319000), so
    // freeze.rs's r9570000_ scenes settle it. 1 counts the body whole (GREEDY_EVAL).
    frozen_forever_share: 0.1,
    keyword: KeywordWeights {
        taunt: 1.5,
        divine_shield: 2.0,
        lifesteal: 1.0,
        poisonous: 2.0,
        reborn: 2.0,
        charge: 0.5,
        rush: 0.3,
        first_strike: 1.0,
        trample: 0.5,
        cleave: 1.0,
        pierce: 0.5,
        indestructible: 4.0,
        immutable: 0.3,
        stack: 0.0,
        lucky: 0.2,
        immune_to_spells: 1.0,
        // #841: untuned, conservative starts. R783000: Ranged spares its attacks the strike back, as First
        // Strike spares a kill's, but guards nothing on defense: half First Strike's worth. #8645: 1.0 on
        // 400 games on improve-dev, 211-189, edge +0.055 (-0.001 to +0.111), 33 decided (22–11), 103
        // diverged vs control 6183cae9c: reverted.
        ranged: 0.5,
        // R783002: `face_threat` and the reply already count the reach Flying denies ground attackers, so
        // on its own it is worth what Trample is.
        flying: 0.5,
        cloaked: 0.0,
        crater: 0.0,
        // R783012: 0, though Moonberry (S #21) and Prepare For Liftoff (S #144) print it, Sanctum lends it
        // (R1869003) and a Buff may give it (R2657005): a play from the graveyard is priced in one place,
        // the graveyard, at `graveyard_playable` of the card's hand price (#2928).
        flashback: 0.0,
        // #1602: off; 1.0's screen was inconclusive (R4319000).
        windfury: 0.0,
        // R10098000: 0.5: 400 games on improve-dev, 197-203, edge -0.015 (-0.041 to +0.011), 7 decided (2–5),
        // 34 diverged vs control 125289e3a: inconclusive, reverted.
        frenzy: 0.0,
        // #4761: by reasoning, as Immune to Spells': no removal or attack reaches it, though its owner's
        // Spells can't buff it and it never defends. No screen has shown 1.0 to win: against 0 it was
        // inconclusive, and #10145's 2.0 on 400 games on improve-dev, 201-197 (2 drawn), edge +0.010 (-0.010
        // to +0.030), 4 decided (3–1), 15 diverged vs control d8ec6c72f: inconclusive (R4319000), reverted.
        // Scenes in crates/ai/tests/ai/evasive.rs.
        evasive: 1.0,
        // R5223001: by reasoning (#5223): a Fragile unit's health past its first point soaks no hit
        // (R5236010: any hit that damages it destroys it), and soaking is what `health` prices, so each
        // such point counts none of it. #7422: 400 games on improve-dev, 202-198, edge +0.010 (-0.018 to
        // +0.038), 8 decided (5–3), 30 diverged vs control 617f8782d with it at -0.5: inconclusive
        // (R4319000), so it stays.
        fragile: -1.0,
        // R5223001: by reasoning, unscreened: `lucky` negated, since net luck is Lucky less Unlucky
        // (R5236020) and Lucky 1 with Unlucky 1 rolls as no luck.
        unlucky: -0.2,
        // R5865500: a crit's expected extra damage counts as Attack does. #10147: 0.5: 400 games on
        // improve-dev, 198-202, edge -0.010 (-0.030 to +0.010), 4 decided (1–3), 25 diverged vs control
        // f294ff6e4: inconclusive (R4319000), reverted.
        crit: 1.0,
    },
    spell_damage: 0.5,
    brittle_discount: 0.5,
    animated_share: 0.5,
    hand_card: 1.0,
    hand_per_cost: AI_HAND_PER_COST,
    hand_cost_cap: 6.0,
    // R9124000 (issue #9124): deal screen on improve-dev, stopped by the clock at 164 of 400 games, 82-82, edge
    // 0.000 (-0.034 to +0.034), 2 decided (1–1), 2 diverged vs control 44063c72e: inconclusive (R4319000), so its
    // scenes settle it.
    hand_cost_reach: true,
    radiant_in_hand: 0.5,
    radiant_chaos_effect: 1.0,
    // #1143. #10932: 0.6: 400 games on improve-dev, 201-199, edge +0.005 (-0.033 to +0.043), 15 decided (8–7), 47
    // diverged vs control cdec01743: inconclusive (R4319000), reverted. From 0.65 a scene fails: Hard ends its turn
    // holding a Radiant Whisperer of KY (`tests/ai/fvh_bomb_whisperer_bans.rs`).
    radiant_face_share: 0.5,
    // R7993000. #10963: false: 400 games on improve-dev, 200-199 (1 drawn), edge +0.003 (-0.008 to +0.013), 2
    // decided (1–0, the other a loss and a draw), 9 diverged vs control 3300405e9: inconclusive (R4319000),
    // reverted. Of #7993's tests only the price test fails at false; its play scenes pass (`tests/ai/vg_traces_hand.rs`).
    trace_cost_read: true,
    plague_counter: 0.5,
    grade_counter: 1.5,
    // R7980000: a hit survived keeps the Unit a turn longer, priced at half a point of health so that the cap tips
    // a Husk over a small Unit only against a board that hits past it. #10864: 1.0: 400 games on improve-dev,
    // 199-201, edge -0.005 (-0.022 to +0.012), 3 decided (1–2), 6 diverged vs control dc764c297: inconclusive
    // (R4319000), reverted; its scenes hold 0.5 (at 0.1 one fails).
    hit_cap_hit: 0.5,
    hand_cost_delta: 0.5,
    // #1086: untuned starts: a Jade step as a grade step, a mark as `animated_share`, a Temporary card at
    // Brittle 1's half, an extra turn about a turn's mana at #1086's max of 4 (4 × unspent_mana) plus a draw.
    temporary_discount: 0.5,
    // R4154400: an untuned start, as Temporary's: at a half a dead (5) card (2.5) holds 1.25, under the
    // 1.6 an unseen card is priced at (`opponent_hand_cost`), so the Trade that swaps it reads as a gain.
    dead_tradable_discount: 0.5,
    // R4440002: an untuned start, as Temporary's: a Spice in hand (1.3) holds 0.65, so a cast that brings
    // only its 8 Credits (0.24) gains (0.24 + 0.8, the crystal unspent_mana prices, against 0.65) where at
    // 1.3 it lost.
    credits_card_discount: 0.5,
    jade_step: 1.5,
    marked_share: 0.5,
    // R9517000: three quarters of the 2.0 a steal swings, as `slumber_turn_share` for a turn's wait. Forced pairs on
    // VG #36, the 1.5 arm against a 1.0 arm (not against `main`), both on 006dcf9d3: 80 games, edge +0.012 (-0.030
    // to +0.055), 3 decided (2-1): inconclusive (R4319000). So it stays 1.5, held by the r9517000_ scene tests,
    // which fail at `marked_share`'s 0.5.
    allured_share: 1.5,
    extra_turn: 5.0,
    // #1886: untuned starts. An extra-turn card in hand at half the turn it owes once cast; a banked miss
    // at about the 5 points of find chance it adds to each later scan (ANOMALY_RADIANT_STEP +
    // ANOMALY_PLAIN_STEP) times a find's worth, a 4-cost card in hand (2.2), over a couple of scans.
    extra_turn_in_hand: 0.5,
    anomaly_miss: 0.2,
    market_credit: AI_HAND_PER_COST / MARKETPLACE_CREDITS_PER_MANA as f64,
    // #1722: untuned starts, as #1086's. A start-of-turn effect as about the two cards it adds over its
    // holder's next two turns (2 × (hand_card + hand_per_cost × opponent_hand_cost)), an alternative win
    // at its threshold as three lethal pressures, a doomed hand at Temporary's half.
    start_of_turn_effect: 3.0,
    alt_win: 60.0,
    // R7054000: untuned; board at the median Unit attack per mana. Forced screen inconclusive, 0 of 120
    // decided (R4319000); its scene tests settle it.
    alt_win_in_reach: 150.0,
    alt_win_reach_board: 1.5,
    alt_win_reach_health: 2.0,
    alt_win_reach_cards: 1.0,
    doomed_hand_discount: 0.5,
    // #2928: an untuned start, half a hand card: a card its owner may still play from the graveyard is
    // one more play, once, while its permission lasts. Screen inconclusive (R4319000).
    graveyard_playable: 0.5,
    // R3951100: an untuned start, half, as R2380000's shares are: the next play is judged by the element
    // the seat ends on only if no other card of its comes first. Its scenes (#3951) hold at 0.5.
    feng_shui_outlook: 0.5,
    // R3695001: half, as a turn's wait was for R2380000's shares until R5419000: a card beneath an own
    // Stack pile acts again only once the cards above it leave. At 0 (#1506) casting Drone Core X gained
    // only its Shield Layer, and Hard on 7 crystals cast Genn or Greaser over it; at 0.5 the four Drone
    // Cores' sweep cast X, and the screen of 0.5 against 0 was inconclusive (R4319000).
    dormant_share: 0.5,
    dormant_card: 0.0,
    // R5419000: three quarters per turn a Dormant card waits: nothing reaches it while it waits (§6.1), so
    // the share prices the delay alone, never its removal. At R2380000's untuned 0.5 a base FvH #62 Tubbs
    // counted an eighth of its 12/12, below its card in hand, and Hard played it in 2 of 30 playable
    // turns. Screen inconclusive (R4319000); its scene test holds at 0.75.
    slumber_turn_share: 0.75,
    // R2380000: an untuned start, as #1886's are: an effect's wake at half. #7953, at 0.75: starship_equip.rs's
    // r4799003_ launch scene and miners.rs's Ice Miner Mk5 float scene fail, so it stays 0.5; its fork screen on
    // improve-dev vs control df55b570d stopped unread at 11 of 200 trunk games (13 forks).
    slumber_waiting_share: 0.5,
    // R2424000: an untuned start, as R2380000's shares are. #7975, at 0.75: miners.rs's
    // `ice_miner_mk5_yields_to_float_where_floating_scores_higher` and search.rs's
    // `glowy_jelly_bean_is_cast_on_the_hand_unit_whose_radiant_face_adds_most` scenes fail, so it stays 0.5
    // whatever a screen says; its fork screen on improve-dev (--extend) vs control 4b0e8a977 was stopped
    // unread at 27 of 200 trunk games.
    death: 0.5,
    // R2477000: an untuned start, as R2424000's. At 1.0 Hard against Easy sat on its smoke floor of 16,
    // and #4448's screen at 1.0 was reverted.
    turn_hook: 0.5,
    // R7319000: R5419000's three quarters a turn, read the other way (four firings at most). #7951 at 1.0:
    // reverted, as the backrow lesson's enemy-backrow then went unfound; its fork screen on improve-dev vs
    // control 8e1371942 stopped unread at 21 of 200 trunk games. The r7319000_ scenes hold it.
    stay_turn_share: 0.75,
    // R5868000: 4 left the open-board scene at 4 of 6 seeds. With `yard_lines` and `AI_YARD_PROBES`: 400 games
    // on improve-dev, 199-201, edge -0.005 (-0.015 to 0.005), 1 decided (0-1), 4 diverged vs control 4e8e2fcc6:
    // inconclusive (R4319000); the r5868000_ scene settles it.
    yard_launch_pieces: 6.0,
    // R2564000: an untuned start, as R2477000's; #4448's screen at 1.0 was reverted.
    activation: 0.5,
    // R2688000: an untuned start, as R2564000's. #5007's screen at 1.0 was inconclusive (R4319000); its
    // scenes hold 0.5.
    attack_hook: 0.5,
    // R3064000: 1.0, not the untuned starts' 0.5: the slumber share already discounts the wait, and no
    // effect reaches a Dormant card, so its wake comes. At 0.5, as at 0, Medium ends its turn rather than
    // play a lone Imprisoned Ship Smith and plays a Felinor Token over Imprisoned Cosmality.
    awaken: 1.0,
    // R4648000: untuned starts, as R2688000's: half the evolution a card's closeness reaches, and a card
    // waiting on an event a quarter of the way there. #7976, at 0.75: fork screen on improve-dev, 200
    // trunk games, 1 fork, 1 live, edge -0.250 (-1.000 to +1.000) vs control 157628f10: inconclusive
    // (R4319000); reverted.
    evolve: 0.5,
    evolve_event_share: 0.25,
    // R5247000: an untuned start, as R2688000's: half of what one of each event a unit's text answers
    // gives. #5247's screen at 0.5 was inconclusive (R4319000); its scenes hold 0.5. R7471000's backrow
    // probe at 0.5: 400 games vs 758a93038, 201-199, edge +0.005 (-0.005 to +0.015), 1 decided (1-0), 4
    // diverged: inconclusive; its scenes hold it.
    trigger: 0.5,
    // R7322000: #7921 fork-screened 1.0 on improve-dev, cut 74/200, vs 8918cb8e4: 16 forks, 8 live, -0.051
    // (-0.177..+0.074); 50-game rerun: 15, 8, -0.091. Inconclusive.
    trap_reveal: 0.5,
    // R9126000: an untuned start, as R2688000's. Forced pairs (stats --force classic-090, games 1-40), the
    // holder 55.0% -> 50.0%, paired -0.050 (-0.118 to +0.018), 2 decided (0-2) vs control 7c438b796:
    // inconclusive (R4319000); its scenes hold it.
    quest: 0.5,
    // R3822000: untuned starts. A point of damage still to come at half a point of health now, a hero's
    // coming life at half its cost on the curve, and a unit a tick kills at Brittle's `brittle_discount`,
    // since both ends come at the same stage. #5006's screen of `unit_affliction` at 1.0 was inconclusive
    // (R4319000), its scenes (`tests/ai/affliction_threat.rs`) hold 0.5, and at 1.0 a unit its first tick
    // kills is worth the same at every health, which R3822000's monotone test refuses. #8644's screen of
    // `hero_affliction` at 1.0: 400 games vs 861d5fff9, 201-199, edge +0.005 (-0.017 to +0.027), 5 decided
    // (3-2), 25 diverged: inconclusive; its scenes hold 0.5. #10796's screen of
    // `unit_doomed` at 0.9 (at 1.0 the same monotone test fails): 400 games on improve-dev vs 81c6cb72c,
    // 199-201, edge -0.005 (-0.043 to +0.033), 15 decided (7-8), 48 diverged: inconclusive; reverted.
    unit_affliction: 0.5,
    unit_doomed: 0.5,
    hero_affliction: 0.5,
    opponent_hand_cost: 2.0,
    // #8659: 400 games on improve-dev, 200-200, edge +0.000 (-0.020 to +0.020), 4 decided (2–2), 8 diverged
    // vs control b18020cd8: inconclusive (R4319000), so off.
    seen_hand_read: false,
    backrow_base: 1.5,
    backrow_per_cost: 0.8,
    standing_unit_priced_once: true,
    enemy_face_down: 2.0,
    // R8571000: set by the standing_traps scenes (three Mr. Vanillas against 30 health and a (4), 16 seeds):
    // fresh, the AI swings on 8; four of its turns on it swung on 8 at 0, 12 at 2.0 and 15 at 3.0. #8619, at
    // 6.0: 400 games on improve-dev, 202-198, edge +0.010 (-0.010 to +0.030), 4 decided (3–1), 30 diverged
    // vs control 92d10ce46: inconclusive, kept at 3.0.
    standing_face_down: 3.0,
    library_card: 0.1,
    library_comfort: 10.0,
    // R5455000 (issue #5455): 0.5, untuned; core #42 Selective Breeding, core #28 and FvH #114
    // Kethspiracy's Radiant face write such marks. Its scenes cast Breeding on all 6 seeds at 0.5 and 0.9,
    // on 2 at 0.25 and none at 0; screen inconclusive (R4319000). 0 turns it off (GREEDY_EVAL).
    library_marks: 0.5,
    // R9090000 (issue #9090): the smallest of 0.25, 0.5 and 0.75 that passes every library_created scene; the
    // forced S+ #24 screen +1.1 points (-4.4 to +6.5), 7 decided (4-3) vs control 04af3ca1c: inconclusive.
    library_created: 0.5,
    unspent_mana: 0.8,
    // R3695000: a crystal Floated toward a Float-discount card still above the crystals counts as one left
    // unspent does, the least #3695 allows: on it the line nets the card's `hand_cost_delta` and no more.
    // At 2.4 Hard cast Drone Core X in none of 4 affordable turns.
    float_discount: 0.8,
    // R1224: a debt counts as unspent mana does.
    owed_mana: 0.8,
    // #1224: untuned starts: a crystal a coming refresh will or will not give counts as one left
    // unspent does.
    lost_refresh: 0.8,
    next_turn_mana: 0.8,
    // R5122000 (issue #5122): 1.0: a price hike on the opponent's coming turn (Cost Injection, Total
    // Compromise, Root Kit, Alignment Tax) counts against its next-turn crystals in coming_refreshes.
    // Screen inconclusive (R4319000). 0 turns it off (GREEDY_EVAL).
    cost_hike: 1.0,
    // R9125000 (issue #9125): 0.5 each, untuned: at 0 the AI spares Signal Jammer for its blank twin, at 1.0 a
    // banned card is worth less than none (price_auras.rs). Forced pairs, games 1-40, vs control c8c2d5496: FvH
    // #153's holder 57.5% -> 55.0%, paired -0.025 (-0.111 to +0.061), 3 decided (1–2), 16 diverged; C #77's
    // 52.5% -> 52.5%, 0 decided, 17 diverged: inconclusive (R4319000), so the scenes settle it. 0 turns it off
    // (GREEDY_EVAL).
    price_aura: 0.5,
    waiting_discount: 0.5,
    // R5246000 (issue #5246): 0.5, a crystal's `hand_cost_delta`, the price of the same dearer card in the
    // seat's own hand (IA #137 Patch Tuesday Exploit, IA #233 Model Collapse). Its screen, with
    // `random_targets` at 0, was inconclusive (R4319000). 0 turns it off (GREEDY_EVAL).
    enemy_hand_nerf: 0.5,
    // R5246000 (issue #5246): 1.0, five eighths of the 1.6 an unseen card is priced at (IA #130 Prompt
    // Injection). Its screen, with `enemy_hand_nerf` at 0, was inconclusive (R4319000). 0 turns it off
    // (GREEDY_EVAL).
    random_targets: 1.0,
    // R5353000 (issue #5353): 2.0, about a two-crystal play, untuned (Meditative #98 Showdown, IA #125
    // Zone Lock, S #3 Meteor). Screen inconclusive (R4319000). 0 turns it off (GREEDY_EVAL).
    enemy_zone_lock: 2.0,
    // R9571000 (issue #9571): 0.5, the lowest tried whose half passes zone_lock.rs's scenes too (0.25 to 4.0
    // all pass, 0 fails). Forced pairs (stats --force classicplus-034, games 1-40), the holder 65.0% -> 70.0%,
    // paired +0.050 (-0.048 to +0.148), 4 decided (3-1), 23 diverged vs control 5f70d301c: inconclusive
    // (R4319000), so the scenes settle it. 0 turns it off (GREEDY_EVAL).
    enemy_lasting_lock: 0.5,
    // R7999000: by reasoning, unscreened (#7999): a crystal of a coming turn's maximum at half the crystal
    // `unspent_mana` prices, since a later turn's mana may find nothing to buy. 0 turns it off (GREEDY_EVAL).
    max_mana_upkeep: 0.4,
    // R9131020 (issue #9131): 8.0, asked for by the designer: Metal Flesh breaks even at about 22 Health;
    // devil_deals.rs's scenes settle it. 0 turns it off (GREEDY_EVAL).
    deal_taken: 8.0,
    // R9019000 (issue #9019): 0.2, half `max_mana_upkeep`: a crystal held for good is worth at most 0.8.
    // Forced pairs (stats --force felinorsvshumans-152, games 1-40), the holder 55.0% -> 55.0%, paired +0.000,
    // 0 decided, 3 diverged vs control d9bea5780: inconclusive (R4319000); lasting_mana.rs's r9019000_ tests
    // settle it. 0 turns it off (GREEDY_EVAL).
    lasting_max_mana: 0.2,
    // R5413000 (issue #5413): 2.0, untuned (S+ #56 Impact Reactor); its scenes pass from 0.5 to at least
    // 4.0. Screen inconclusive (R4319000). 0 turns it off (GREEDY_EVAL).
    infinite_mana: 2.0,
    threat_per_damage: 0.4,
    lethal_threat: 150.0,
    // R6828000: 3.0, a partial wall outscores a face attack into `lethal_pressure`. #7135: 400 games
    // on improve-dev, 196-204, edge -0.020 (-0.059 to +0.019), 16 decided (6–10), 122 diverged vs
    // control d6b9ebb1a with it at 0: inconclusive (R4319000), so lethal_walls.rs's scenes settle it.
    // 0 turns it off (GREEDY_EVAL).
    overkill_per_damage: 3.0,
    pressure_per_damage: 0.5,
    lethal_pressure: 20.0,
    answerable_threat: 0.3,
    lethal_on_board: 20.0,
    closing_from: 10.0,
    closing_weight: 3.0,
};

/// R5122000 (issue #5122): the minimum number of plays taxed by an unconditional price hike on
/// a coming turn (`evaluate::coming_cost_hike`). Start at 1.
pub const AI_TAXED_PLAYS: i32 = 1;
const _: () = assert!(AI_TAXED_PLAYS >= 1);

/// R9125000 (issue #9125): the most plays of a side's next turn that price Auras are read to move
/// (`price_auras::price_rules_worth`), as `AI_LOCKED_PLAYS` reads for Locks.
pub const AI_AURA_PLAYS: usize = 2;
const _: () = assert!(AI_AURA_PLAYS >= 1);

/// R9125000: the share of an unseen hand a price rule limited by type, cost or origin is read to reach.
pub const AI_LIMITED_PRICE_SHARE: f64 = 0.5;
const _: () = assert!(AI_LIMITED_PRICE_SHARE >= 0.0 && AI_LIMITED_PRICE_SHARE <= 1.0);

/// R9686000: the share of its worth an own hand card loses for each turn it is still Bound, never below 0.
pub const AI_BOUND_TURN_DISCOUNT: f64 = 0.2;
const _: () = assert!(AI_BOUND_TURN_DISCOUNT > 0.0 && AI_BOUND_TURN_DISCOUNT < 1.0);
const _: () = assert!(AI_EVAL.price_aura >= 0.0 && AI_EVAL.waiting_discount >= 0.0);

/// R5353000 (issue #5353): the most plays a coming turn is read to make, which Locks on its empty unit
/// zones can cost it (`evaluate::locked_unit_plays`). Start at 2.
pub const AI_LOCKED_PLAYS: i32 = 2;
const _: () = assert!(AI_LOCKED_PLAYS >= 1);

/// R9571000 (issue #9571): the share of an empty zone's lasting Lock that one on a filled zone counts
/// (`evaluate::lasting_locks`), since it binds only once what stands there leaves. Start at 0.5.
pub const AI_FILLED_LOCK_SHARE: f64 = 0.5;
const _: () = assert!(AI_FILLED_LOCK_SHARE >= 0.0 && AI_FILLED_LOCK_SHARE <= 1.0);
const _: () = assert!(AI_EVAL.enemy_lasting_lock >= 0.0);

/// R945, R9571000: the resume step of the delay that lifts Meditative #98 Showdown's Locks, and the key of
/// its data listing their zones (`UNLOCK_STEP` in `scripts/meditative/`'s card file).
pub const AI_LIFT_STEP: &str = "unlock";
pub const AI_LIFT_ZONES_KEY: &str = "zones";

/// R7777001, R9571000: the memory key under which VG #126 Entrench lists the unit lanes its Death Unlocks
/// (`LOCKED_KEY` in its card file); a fused ingredient's is this, `@` and its path (R102).
pub const AI_ENTRENCH_LOCKED_KEY: &str = "entrenchLocked";

/// R5413000 (issue #5413): the fewest crystals an infinite-mana card is read to free a side
/// (`evaluate::infinite_mana_freed`), one unseen card's price (`AI_EVAL.opponent_hand_cost`): an empty
/// hand still draws.
pub const AI_INFINITE_MANA_MIN_FREED: f64 = 2.0;
const _: () = assert!(AI_INFINITE_MANA_MIN_FREED >= 0.0);
const _: () = assert!(AI_EVAL.infinite_mana >= 0.0);

const _: () = assert!(AI_EVAL.max_mana_upkeep >= 0.0);
const _: () = assert!(AI_EVAL.lasting_max_mana >= 0.0);
const _: () = assert!(AI_EVAL.library_marks >= 0.0 && AI_EVAL.library_marks < 1.0);
const _: () = assert!(AI_EVAL.library_created >= 0.0 && AI_EVAL.library_created < 1.0);

/// R9090000: the cards whose draw only harms the one who draws them, worth 0 shuffled into the seat's own
/// library: core #90.1 Super-Virus, Meditative #28.1 Ancient Curse and Classic+ #26 Tommy Tempo, whose draw
/// ends the turn.
pub const AI_HARMFUL_DRAWS: &[&str] = &["core-090-1", "meditative-028-1", "classicplus-026"];

/// R7980000: the most hits a Unit counts surviving under its side's hit cap (`defense_items::capped_hits`):
/// the Radiant Husk's 25% gives a full Unit three, and a lower cap, or a cap of 0, counts no more.
pub const AI_HIT_CAP_HITS_MAX: i32 = 3;
const _: () = assert!(AI_HIT_CAP_HITS_MAX > 0);
const _: () = assert!(AI_EVAL.hit_cap_hit >= 0.0);

/// R5223001: the health a Fragile unit's worth keeps whole (`keyword.fragile` takes the rest): its first point,
/// which takes the one hit that damages it, as a 1-health body's does.
pub const AI_FRAGILE_KEPT_HEALTH: i32 = 1;

/// R3822000: the ticks over which the evaluation reads Burn and Toxic (`evaluate::afflicted`,
/// `evaluate::coming_hero_ticks`): Toxic, which never fades, over its controller's next four turn starts;
/// a Burn, which hits once at the end of the turn and is gone (R4154000), on the first alone. A hero's
/// fatigue (R9738000) is read over the same turn starts' draws.
pub const AI_AFFLICTION_TICKS: i32 = 4;
const _: () = assert!(AI_AFFLICTION_TICKS >= 1);
const _: () = assert!(AI_EVAL.unit_affliction >= 0.0 && AI_EVAL.unit_affliction <= 1.0);
const _: () = assert!(AI_EVAL.unit_doomed >= 0.0 && AI_EVAL.unit_doomed <= 1.0);
// R5223001: a Fragile unit's health past its first point counts at most none of its worth, never less.
const _: () = assert!(AI_EVAL.keyword.fragile >= -1.0 && AI_EVAL.keyword.fragile <= 0.0);
const _: () = assert!(AI_FRAGILE_KEPT_HEALTH >= 1);
// R3951100: at most 1, so a reward held in hand is never worth more than the Radiant play that takes it.
const _: () = assert!(AI_EVAL.feng_shui_outlook >= 0.0 && AI_EVAL.feng_shui_outlook <= 1.0);
// R4154400: a share, so a dead Tradable card is never worth less than nothing.
const _: () = assert!(AI_EVAL.dead_tradable_discount >= 0.0 && AI_EVAL.dead_tradable_discount <= 1.0);
// R4440002: a share, so a card that pays Credits is never worth less than nothing in hand.
const _: () = assert!(AI_EVAL.credits_card_discount >= 0.0 && AI_EVAL.credits_card_discount <= 1.0);
// R4648000: a share, so a card waiting on an event never counts for more than its whole evolution.
const _: () = assert!(AI_EVAL.evolve_event_share >= 0.0 && AI_EVAL.evolve_event_share <= 1.0);
// R5247000: a share, so a unit's text never counts for more than what one of each staged event gives.
const _: () = assert!(AI_EVAL.trigger >= 0.0 && AI_EVAL.trigger <= 1.0);
// R9126000: below 1, so a quest's reward counts for more taken than nearly earned.
const _: () = assert!(AI_EVAL.quest >= 0.0 && AI_EVAL.quest < 1.0);

/// R4154402: the cards whose turn hooks destroy every permanent with a Plague Counter that the player whose
/// turn starts controls (Classic #62 Living Bomb, R400): its start-of-turn hook its controller's, its
/// start-of-the-opponent's-turn hook the other side's. While one holds such a hook, a Plague Counter on a
/// permanent that hook reaches is a destroy waiting (`evaluate::plague_doomed`), and the move order tries a
/// placement prompt's enemy permanents first (`candidates::plague_aims_first`).
/// Test-pinned: a start of the opponent's turn on each face; every such card is listed or waived (#6932).
pub const AI_PLAGUE_BOMBS: &[&str] = &["classic-062"];

/// #6932: the cards with a start of the opponent's turn on both faces not in `AI_PLAGUE_BOMBS`, each with why
/// it destroys no Plague-Countered permanent. The AI never reads it; a listing drives `plague_doomed` and
/// `plague_aims_first` (R4154402). Test-pinned: sorted, reasoned, unlisted, of that shape.
pub const PLAGUE_BOMB_WAIVED: &[(&str, &str)] = &[];

/// #7155: a waived card Hard went unplayed with in a sweep.
const LISTING_CANDIDATE: &str = "listing candidate: SHADOW_WATCH (shadow_ban.rs) holds Hard's flag that it \
     went unplayed in a sweep's pass 1";
/// #7155: a discount `discount_played` never sees.
const DISCOUNT_OFF_PLAY: &str = "its price lands off the step that plays it (a turn's start or end, an Activate, \
     a reveal, a Death, a draw, a discard, a quest's reward, a later play or turn, or a card put in the deck), \
     which discount_played never reads, so a listing would mark no line";
/// #7155: a discount on no card.
const DISCOUNT_LAUNCH: &str = "it prices a Starship launch, not a card the seat holds or gets";
/// #7155: a discount in Jlore Jlards' shop.
const DISCOUNT_SHOP: &str = "it prices a pile of the shop (§19.3), not a card the seat holds";
/// #7155: a discount on the opponent's card.
const DISCOUNT_THEIRS: &str = "the card it prices goes to the opponent's hand, not the seat's";
/// #7155: a discount R7036000 leaves alone.
const DISCOUNT_UNFOUND: &str = "a cost changer R7036000 leaves alone: one is listed only with an instance of the \
     beam cutting the line its play opens, and none is recorded for it";

/// #7155: the cards of the test module's `cheapens` shape that `AI_SEARCH.discount_def_ids` leaves out, each
/// with its reason. The AI never reads it. A listing (R4595002, R5224002, R7036000) changes which line takes
/// `discount_lines`' slot in every deck that holds the card, and each so far took its own ruling.
/// Test-pinned: sorted, reasoned, unlisted, of that shape; and every such card is listed or here.
pub const DISCOUNT_WAIVED: &[(&str, &str)] = &[
    ("classic-009", DISCOUNT_OFF_PLAY),
    ("classic-014", DISCOUNT_OFF_PLAY),
    ("classic-017", DISCOUNT_OFF_PLAY),
    ("classic-030", DISCOUNT_OFF_PLAY),
    ("classic-035", DISCOUNT_UNFOUND),
    ("classic-047", DISCOUNT_OFF_PLAY),
    // R8566001: Common Resources prices the cards its turn's start and end draw.
    ("classic-058", DISCOUNT_OFF_PLAY),
    // R7203031: Pile On's Trade discount lands on a Trade, not a play.
    ("classic-060", DISCOUNT_OFF_PLAY),
    ("classic-079", DISCOUNT_UNFOUND),
    ("classic-081", DISCOUNT_OFF_PLAY),
    ("classicplus-012-3", DISCOUNT_UNFOUND),
    ("classicplus-023", DISCOUNT_UNFOUND),
    ("classicplus-029", LISTING_CANDIDATE),
    ("classicplus-042-1", DISCOUNT_OFF_PLAY),
    ("classicplus-043", DISCOUNT_UNFOUND),
    ("classicplus-048", DISCOUNT_OFF_PLAY),
    ("classicplus-049", DISCOUNT_OFF_PLAY),
    ("classicplus-052", DISCOUNT_OFF_PLAY),
    ("classicplus-054", DISCOUNT_UNFOUND),
    ("classicplus-061", DISCOUNT_OFF_PLAY),
    ("classicplus-063", DISCOUNT_OFF_PLAY),
    ("classicplus-065-2", DISCOUNT_UNFOUND),
    ("classicplus-065-3", DISCOUNT_UNFOUND),
    ("classicplus-065-5", DISCOUNT_UNFOUND),
    ("classicplus-068", DISCOUNT_UNFOUND),
    ("classicplus-073", DISCOUNT_UNFOUND),
    ("classicplus-075-1", DISCOUNT_OFF_PLAY),
    ("classicplus-078", DISCOUNT_OFF_PLAY),
    ("classicplus-t-ai-01", DISCOUNT_UNFOUND),
    ("classicplus-t-ai-05", DISCOUNT_UNFOUND),
    ("core-007", LISTING_CANDIDATE),
    ("core-035", DISCOUNT_UNFOUND),
    ("core-037", DISCOUNT_OFF_PLAY),
    ("core-039", DISCOUNT_OFF_PLAY),
    ("core-041", DISCOUNT_OFF_PLAY),
    ("core-054", DISCOUNT_UNFOUND),
    ("core-059", DISCOUNT_OFF_PLAY),
    ("core-072", DISCOUNT_UNFOUND),
    ("core-077", DISCOUNT_UNFOUND),
    ("core-082", DISCOUNT_UNFOUND),
    ("core-087", DISCOUNT_THEIRS),
    ("core-093", DISCOUNT_OFF_PLAY),
    ("core-095", DISCOUNT_UNFOUND),
    ("core-098", DISCOUNT_OFF_PLAY),
    ("core-099", DISCOUNT_UNFOUND),
    ("felinorsvshumans-002", DISCOUNT_UNFOUND),
    ("felinorsvshumans-074-1", DISCOUNT_UNFOUND),
    ("felinorsvshumans-087", LISTING_CANDIDATE),
    ("felinorsvshumans-107", DISCOUNT_UNFOUND),
    ("felinorsvshumans-109", DISCOUNT_OFF_PLAY),
    ("felinorsvshumans-114", LISTING_CANDIDATE),
    ("felinorsvshumans-121", DISCOUNT_OFF_PLAY),
    ("felinorsvshumans-126", DISCOUNT_UNFOUND),
    ("felinorsvshumans-128", DISCOUNT_UNFOUND),
    ("felinorsvshumans-132", DISCOUNT_UNFOUND),
    ("felinorsvshumans-165", DISCOUNT_UNFOUND),
    ("felinorsvshumans-173", LISTING_CANDIDATE),
    // Issue #8566: Plagiarized: Ouroboros Engine prices the graveyard its Death shuffles into the deck.
    ("felinorsvshumans-175", DISCOUNT_OFF_PLAY),
    ("felinorsvshumans-188", LISTING_CANDIDATE),
    ("infiniteassault-005", DISCOUNT_UNFOUND),
    ("infiniteassault-013", DISCOUNT_UNFOUND),
    ("infiniteassault-019", DISCOUNT_OFF_PLAY),
    ("infiniteassault-020", DISCOUNT_UNFOUND),
    ("infiniteassault-023", DISCOUNT_OFF_PLAY),
    ("infiniteassault-048", DISCOUNT_UNFOUND),
    ("infiniteassault-060", DISCOUNT_UNFOUND),
    ("infiniteassault-120", DISCOUNT_UNFOUND),
    ("infiniteassault-169", DISCOUNT_UNFOUND),
    ("infiniteassault-190", DISCOUNT_UNFOUND),
    ("infiniteassault-194", DISCOUNT_OFF_PLAY),
    ("infiniteassault-204", DISCOUNT_UNFOUND),
    ("infiniteassault-235", DISCOUNT_OFF_PLAY),
    ("jlorejlards-019", DISCOUNT_SHOP),
    ("meditative-004", DISCOUNT_UNFOUND),
    ("meditative-007", DISCOUNT_OFF_PLAY),
    ("meditative-008", DISCOUNT_UNFOUND),
    ("meditative-011", DISCOUNT_OFF_PLAY),
    ("meditative-022", DISCOUNT_THEIRS),
    ("meditative-037", DISCOUNT_OFF_PLAY),
    ("meditative-038", DISCOUNT_OFF_PLAY),
    ("meditative-046", DISCOUNT_UNFOUND),
    ("meditative-049-1", DISCOUNT_UNFOUND),
    ("meditative-080", DISCOUNT_OFF_PLAY),
    ("meditative-088", DISCOUNT_UNFOUND),
    ("meditative-095", DISCOUNT_UNFOUND),
    ("meditative-096-1", DISCOUNT_OFF_PLAY),
    ("meditativeplus-003", DISCOUNT_UNFOUND),
    ("meditativeplus-004", DISCOUNT_OFF_PLAY),
    ("meditativeplus-010", DISCOUNT_UNFOUND),
    ("meditativeplus-016", DISCOUNT_UNFOUND),
    ("meditativeplus-016-1", DISCOUNT_UNFOUND),
    ("meditativeplus-019", DISCOUNT_UNFOUND),
    ("meditativeplus-022", DISCOUNT_UNFOUND),
    ("meditativeplus-025", DISCOUNT_UNFOUND),
    ("stinkyscape-004", LISTING_CANDIDATE),
    ("stinkyscape-004-5", DISCOUNT_OFF_PLAY),
    ("stinkyscape-021", LISTING_CANDIDATE),
    ("stinkyscape-112", DISCOUNT_OFF_PLAY),
    ("stinkyscape-121", DISCOUNT_UNFOUND),
    ("stinkyscape-125", DISCOUNT_OFF_PLAY),
    ("stinkyscape-126", DISCOUNT_OFF_PLAY),
    ("stinkyscape-130", LISTING_CANDIDATE),
    ("stinkyscape-137-4", DISCOUNT_UNFOUND),
    ("stinkyscape-144", DISCOUNT_LAUNCH),
    // R8566017: Alteran Reach's Spice Crate node prices the Spice an Activate's travel adds.
    ("stinkyscape-148", DISCOUNT_OFF_PLAY),
    ("stinkyscape-149", DISCOUNT_UNFOUND),
    ("stinkyscape-151", DISCOUNT_UNFOUND),
    ("stinkyscape-154", DISCOUNT_UNFOUND),
    ("stinkyscape-173", DISCOUNT_OFF_PLAY),
    ("stinkyscape-t-ai-03", DISCOUNT_UNFOUND),
    ("stinkyscape-t-ai-05", DISCOUNT_LAUNCH),
    ("stinkyscape-t-ai-06", DISCOUNT_UNFOUND),
    ("stinkyscape-t-cheap-contract", DISCOUNT_UNFOUND),
    ("stinkyscape-t-elite-contract", DISCOUNT_UNFOUND),
    ("stinkyscape-t-professional-contract", DISCOUNT_UNFOUND),
    ("stinkyscape-t-supreme-contract", DISCOUNT_UNFOUND),
    ("stinkyscapeplus-005", LISTING_CANDIDATE),
    ("stinkyscapeplus-039", DISCOUNT_UNFOUND),
    ("stinkyscapeplus-052", DISCOUNT_OFF_PLAY),
    ("stinkyscapeplus-053", DISCOUNT_OFF_PLAY),
    ("stinkyscapeplus-057", DISCOUNT_OFF_PLAY),
    ("stinkyscapeplus-059", DISCOUNT_OFF_PLAY),
    ("stinkyscapeplus-068", LISTING_CANDIDATE),
    ("stinkyscapeplus-069-1", DISCOUNT_UNFOUND),
    ("stinkyscapeplus-075-1", DISCOUNT_OFF_PLAY),
    ("stinkyscapeplus-081", DISCOUNT_OFF_PLAY),
    ("stinkyscapeplus-082", DISCOUNT_OFF_PLAY),
    ("stinkyscapeplus-096", DISCOUNT_UNFOUND),
    ("stinkyscapeplus-097", DISCOUNT_UNFOUND),
    ("stinkyscapeplus-098", DISCOUNT_OFF_PLAY),
    ("stinkyscapeplus-102", DISCOUNT_UNFOUND),
    ("stinkyscapeplus-120", DISCOUNT_OFF_PLAY),
    ("stinkyscapeplus-142", DISCOUNT_UNFOUND),
    ("stinkyscapeplus-166", DISCOUNT_UNFOUND),
    ("stinkyscapeplus-t-ai-06", DISCOUNT_UNFOUND),
    ("stinkyscapeplusplus-007", DISCOUNT_UNFOUND),
    ("stinkyscapeplusplus-020", DISCOUNT_OFF_PLAY),
    ("stinkyscapeplusplus-021", DISCOUNT_OFF_PLAY),
    ("traininggrounds-019", DISCOUNT_OFF_PLAY),
    ("traininggrounds-024", DISCOUNT_OFF_PLAY),
    ("traininggrounds-037", LISTING_CANDIDATE),
    ("traininggrounds-039", DISCOUNT_UNFOUND),
    ("traininggrounds-040", DISCOUNT_UNFOUND),
    ("traininggrounds-055", LISTING_CANDIDATE),
    ("traininggrounds-057", DISCOUNT_OFF_PLAY),
    ("vainglorious-002", DISCOUNT_OFF_PLAY),
    ("vainglorious-049", DISCOUNT_OFF_PLAY),
    ("vainglorious-050", DISCOUNT_UNFOUND),
    ("vainglorious-054", DISCOUNT_UNFOUND),
    ("vainglorious-065", DISCOUNT_OFF_PLAY),
    ("vainglorious-079-1", DISCOUNT_UNFOUND),
    ("vainglorious-081-4", DISCOUNT_OFF_PLAY),
    ("vainglorious-093", DISCOUNT_OFF_PLAY),
    ("vainglorious-097-1", DISCOUNT_OFF_PLAY),
    ("vainglorious-097-2", DISCOUNT_OFF_PLAY),
    (
        "vainglorious-099",
        "its \"the others cost (1) less\" lands as one of its Items is Disenchanted (R7780004), a step of its own the \
         search weighs as a candidate (R7760022) and discount_played never reads, so a listing would mark no line; \
         Hard casts Glory and Disenchants an Item to afford another: vg_r_losers_shop.rs's scenes (R7995002)",
    ),
    (
        "vainglorious-100",
        "its (0) Item lands on the play itself, read at the better of holding and playing it (R7321001), and Hard \
         plays it after a card for its Combo: vg_k.rs's scene (R7988001)",
    ),
    (
        "vainglorious-102",
        "its (0) Items land at its caster's turns' starts, off the step that plays it (the Radiant face's first on \
         the play), and Hard casts it on an open turn on both faces: vg_k.rs's scene (R7988001)",
    ),
    ("vainglorious-109", DISCOUNT_OFF_PLAY),
    ("vainglorious-115", DISCOUNT_THEIRS),
    ("vainglorious-136", DISCOUNT_UNFOUND),
    (
        "vainglorious-139",
        "one (0) Consumable-Item lands on the play and the rest at its caster's turns' starts, and Hard casts it \
         on an open turn on both faces: vg_k.rs's scene (R7988001)",
    ),
    (
        "vainglorious-145",
        "it prices only the Treant it adds, the base face's above that card's printed (1), and Hard plays it: no \
         flag in pass 1 of sweep-2026-12-19.md at either tier or face",
    ),
    ("vainglorious-173", DISCOUNT_UNFOUND),
    ("vainglorious-174", DISCOUNT_UNFOUND),
    ("vainglorious-178", DISCOUNT_OFF_PLAY),
    ("vainglorious-192", DISCOUNT_UNFOUND),
    ("vainglorious-193", DISCOUNT_UNFOUND),
    ("vainglorious-218", DISCOUNT_OFF_PLAY),
    ("vainglorious-t-cheap-covenant", DISCOUNT_UNFOUND),
    ("vainglorious-t-elite-covenant", DISCOUNT_UNFOUND),
    ("vainglorious-t-professional-covenant", DISCOUNT_UNFOUND),
    ("vainglorious-t-supreme-covenant", DISCOUNT_UNFOUND),
    // Its reveal's copy; its cash-out's prize.
    ("vaingloriousplus-020", DISCOUNT_OFF_PLAY),
    ("vaingloriousplus-021", DISCOUNT_UNFOUND),
];

/// #7155: a clear that removes nothing.
const CLEAR_NO_REMOVAL: &str =
    "it takes no Unit off the board and damages none, so no clear is read one step in";
const CLEAR_TRACE_BECOMES: &str = "a Trace, never played as itself (R7767000): its random card of its rarity \
     is the card it becomes in its holder's hand at their turn end (R7767001), so it takes nothing off the board \
     and no clear is read one step in; its worth in hand is R7993000's";
/// #7155: a clear R5858000 leaves alone.
const CLEAR_UNLISTED: &str = "a clear R5858000 leaves unlisted: its keep is Dark Skies' alone, on that card's \
     sweep and scene evidence";

/// R7991000: a token Spell only VG #191 Vain Crystal casts, never played from a hand.
const CLEAR_CAST_BY_VG_191: &str = "a token Spell that only VG #191 Vain Crystal's Activate casts new (R7776004), \
     never a Play from a hand, which is all a clear listing marks: vg_minions.rs's scene casts it unlisted (R7991000)";

/// R7997005: VG #193 Call to Chaos (Glorious Edition), whose "random" is its pick among ten effects.
const CLEAR_VG_193: &str = "its \"random\" is one effect of ten (Radiant: three), none of which takes a Unit \
     off the board itself: a damage it does is that of the random Vainglorious card or Call to Chaos one entry \
     casts, so its line holds no clear a listing (R5858000) could keep for it (R7997005)";

/// R5865662: a sure clear, scored as it lands.
const VG_B_CLEAR: &str = "a sure clear, its board scored one step in: vainglorious_b.rs's scenes cast and hold it \
     unlisted (R5865662)";

/// R7988001: VG #110 Baron's Power Play, a sure clear (every Unit, or the Radiant face's enemy Units).
const VG_K_CLEAR: &str = "a sure clear, its board scored one step in: vg_k.rs's scenes cast it on both faces and \
     hold its base face unlisted (R7988001)";

/// #7155: the Spells of the test module's `clears` shape that `AI_SEARCH.clear_def_ids` leaves out, each with
/// its reason. The AI never reads it. A listing (R5858000) changes which line takes `clear_lines`' slot in
/// every deck that holds the card.
/// Test-pinned: sorted, reasoned, unlisted, of that shape; and every such Spell is listed or here.
pub const CLEAR_WAIVED: &[(&str, &str)] = &[
    ("battlegrounds-059", BATTLEGROUNDS_CARD),
    ("battlegrounds-060", BATTLEGROUNDS_CARD),
    ("classic-008", CLEAR_NO_REMOVAL),
    ("classic-011", CLEAR_NO_REMOVAL),
    ("classic-018", CLEAR_UNLISTED),
    ("classic-025", CLEAR_UNLISTED),
    ("classic-026", CLEAR_NO_REMOVAL),
    ("classic-043", CLEAR_UNLISTED),
    ("classicplus-012-4", CLEAR_UNLISTED),
    ("classicplus-012-6", CLEAR_UNLISTED),
    ("classicplus-021", CLEAR_UNLISTED),
    ("classicplus-024", CLEAR_UNLISTED),
    ("classicplus-025", CLEAR_UNLISTED),
    ("classicplus-029", CLEAR_NO_REMOVAL),
    ("classicplus-032-1", CLEAR_UNLISTED),
    ("classicplus-032-2", CLEAR_UNLISTED),
    ("classicplus-032-3", CLEAR_UNLISTED),
    ("classicplus-036-1", CLEAR_UNLISTED),
    ("classicplus-043", CLEAR_NO_REMOVAL),
    ("classicplus-044", LISTING_CANDIDATE),
    ("classicplus-045", LISTING_CANDIDATE),
    ("classicplus-050", CLEAR_UNLISTED),
    ("classicplus-056", CLEAR_NO_REMOVAL),
    ("classicplus-062", CLEAR_UNLISTED),
    ("classicplus-067", CLEAR_NO_REMOVAL),
    ("classicplus-073", CLEAR_UNLISTED),
    ("classicplus-077", CLEAR_NO_REMOVAL),
    ("classicplus-t-ai-06", CLEAR_UNLISTED),
    ("core-017", CLEAR_UNLISTED),
    ("core-021", CLEAR_NO_REMOVAL),
    ("core-028", CLEAR_NO_REMOVAL),
    ("core-029", CLEAR_NO_REMOVAL),
    ("core-048", CLEAR_NO_REMOVAL),
    ("core-051-1", CLEAR_NO_REMOVAL),
    ("core-057", CLEAR_NO_REMOVAL),
    ("core-080", CLEAR_NO_REMOVAL),
    ("core-088", CLEAR_UNLISTED),
    ("core-095", CLEAR_UNLISTED),
    ("felinorsvshumans-030", CLEAR_UNLISTED),
    ("felinorsvshumans-031", CLEAR_NO_REMOVAL),
    ("felinorsvshumans-061", CLEAR_UNLISTED),
    ("felinorsvshumans-072-2", CLEAR_UNLISTED),
    ("felinorsvshumans-100", CLEAR_UNLISTED),
    ("felinorsvshumans-114", CLEAR_NO_REMOVAL),
    ("felinorsvshumans-123", CLEAR_NO_REMOVAL),
    ("felinorsvshumans-169", CLEAR_UNLISTED),
    ("felinorsvshumans-187", CLEAR_NO_REMOVAL),
    ("felinorsvshumans-188", LISTING_CANDIDATE),
    ("felinorsvshumans-191", CLEAR_NO_REMOVAL),
    ("infiniteassault-012", CLEAR_UNLISTED),
    ("infiniteassault-024", CLEAR_NO_REMOVAL),
    ("infiniteassault-028", CLEAR_NO_REMOVAL),
    ("infiniteassault-034", CLEAR_UNLISTED),
    ("infiniteassault-039", CLEAR_NO_REMOVAL),
    ("infiniteassault-045", CLEAR_NO_REMOVAL),
    ("infiniteassault-061", CLEAR_UNLISTED),
    ("infiniteassault-088", CLEAR_NO_REMOVAL),
    ("infiniteassault-107", CLEAR_UNLISTED),
    ("infiniteassault-120", CLEAR_UNLISTED),
    ("infiniteassault-127", CLEAR_NO_REMOVAL),
    ("infiniteassault-136", CLEAR_UNLISTED),
    ("infiniteassault-144", CLEAR_NO_REMOVAL),
    ("infiniteassault-230", CLEAR_NO_REMOVAL),
    ("infiniteassault-232", CLEAR_UNLISTED),
    ("infiniteassault-234", CLEAR_UNLISTED),
    ("infiniteassault-236", CLEAR_NO_REMOVAL),
    ("meditative-008", CLEAR_UNLISTED),
    ("meditative-022", LISTING_CANDIDATE),
    ("meditative-022-1", CLEAR_UNLISTED),
    ("meditative-032", CLEAR_NO_REMOVAL),
    ("meditative-034", CLEAR_UNLISTED),
    ("meditative-046", CLEAR_NO_REMOVAL),
    ("meditative-053", CLEAR_NO_REMOVAL),
    ("meditative-078", CLEAR_UNLISTED),
    ("meditative-095", CLEAR_UNLISTED),
    ("meditativeplus-001-6", CLEAR_NO_REMOVAL),
    ("meditativeplus-004", LISTING_CANDIDATE),
    ("meditativeplus-005", CLEAR_UNLISTED),
    ("puzzlebox-034", PUZZLE_CARD),
    ("puzzlebox-036", PUZZLE_CARD),
    ("stinkyscape-001", CLEAR_NO_REMOVAL),
    ("stinkyscape-004-1", CLEAR_UNLISTED),
    ("stinkyscape-011-2", CLEAR_UNLISTED),
    ("stinkyscape-011-3", CLEAR_UNLISTED),
    ("stinkyscape-012-3", CLEAR_UNLISTED),
    ("stinkyscape-013", CLEAR_UNLISTED),
    ("stinkyscape-027", CLEAR_NO_REMOVAL),
    ("stinkyscape-097", CLEAR_UNLISTED),
    ("stinkyscape-117", LISTING_CANDIDATE),
    ("stinkyscape-118", CLEAR_NO_REMOVAL),
    ("stinkyscape-119", CLEAR_NO_REMOVAL),
    ("stinkyscape-120", LISTING_CANDIDATE),
    ("stinkyscape-137-1", CLEAR_UNLISTED),
    ("stinkyscape-137-3", CLEAR_UNLISTED),
    ("stinkyscape-146", CLEAR_NO_REMOVAL),
    ("stinkyscape-150", LISTING_CANDIDATE),
    (
        "stinkyscape-151",
        "it clears no enemy Unit: of its ten random effects, two replace or exile its own side and one lands its \
         Interceptors on top of cards, so the beam has no sure clear to keep",
    ),
    ("stinkyscape-t-anomaly-found", CLEAR_UNLISTED),
    ("stinkyscape-t-korrelite", CLEAR_UNLISTED),
    ("stinkyscapeplus-020", CLEAR_UNLISTED),
    ("stinkyscapeplus-023", CLEAR_NO_REMOVAL),
    ("stinkyscapeplus-032", CLEAR_UNLISTED),
    ("stinkyscapeplus-070", CLEAR_NO_REMOVAL),
    ("stinkyscapeplus-079", CLEAR_UNLISTED),
    ("stinkyscapeplus-142", CLEAR_UNLISTED),
    ("stinkyscapeplus-158", CLEAR_UNLISTED),
    ("stinkyscapeplus-164", CLEAR_UNLISTED),
    ("stinkyscapeplus-t-supernova", CLEAR_UNLISTED),
    ("stinkyscapeplus-t-tears-of-the-kwzki-tree", CLEAR_NO_REMOVAL),
    ("stinkyscapeplusplus-008", CLEAR_NO_REMOVAL),
    ("stinkyscapeplusplus-009", LISTING_CANDIDATE),
    ("stinkyscapeplusplus-012", LISTING_CANDIDATE),
    ("stinkyscapeplusplus-042", CLEAR_NO_REMOVAL),
    ("traininggrounds-010", CLEAR_UNLISTED),
    ("traininggrounds-039", CLEAR_UNLISTED),
    ("vainglorious-001", VG_B_CLEAR),
    ("vainglorious-031", CLEAR_NO_REMOVAL),
    ("vainglorious-054-2", CLEAR_UNLISTED),
    ("vainglorious-078-2", CLEAR_UNLISTED),
    ("vainglorious-087-1", CLEAR_NO_REMOVAL),
    ("vainglorious-091", CLEAR_NO_REMOVAL),
    ("vainglorious-110", VG_K_CLEAR),
    // R7783002: the ARAMs' "random Vainglorious Units" are summoned, not taken off the board.
    ("vainglorious-129", CLEAR_NO_REMOVAL),
    ("vainglorious-130", CLEAR_NO_REMOVAL),
    ("vainglorious-155", CLEAR_TRACE_BECOMES),
    ("vainglorious-156", CLEAR_TRACE_BECOMES),
    ("vainglorious-157", CLEAR_TRACE_BECOMES),
    ("vainglorious-158", CLEAR_TRACE_BECOMES),
    ("vainglorious-159", CLEAR_TRACE_BECOMES),
    ("vainglorious-168", CLEAR_NO_REMOVAL),
    ("vainglorious-169", CLEAR_NO_REMOVAL),
    ("vainglorious-176", CLEAR_UNLISTED),
    ("vainglorious-191-1", CLEAR_CAST_BY_VG_191),
    ("vainglorious-191-2", CLEAR_CAST_BY_VG_191),
    ("vainglorious-193", CLEAR_VG_193),
    ("vainglorious-215-3", CLEAR_NO_REMOVAL),
];

/// #7155: the cards of the test module's `perfect` shape that `AI_SEARCH.expensive_def_ids` leaves out. The
/// AI never reads it.
/// Test-pinned: sorted, reasoned, unlisted, of that shape; and every such card is listed or here.
pub const EXPENSIVE_WAIVED: &[(&str, &str)] = &[
    (
        "felinorsvshumans-112",
        "its \"perfect\" names the Perfect Module it may Discover; its Cry offers Modules by cost, from the four \
         dearest, and never calls the §10.7 scorer",
    ),
    (
        "vainglorious-083",
        "its Play ranks nothing: its Start of turn ranks every shipped card, which turn_scorer_def_ids lists",
    ),
    (
        "vainglorious-168",
        "its \"perfect team\" is one random Unit of each Roll Lock (R7779002), never ranked by the §10.7 scorer",
    ),
];

/// #7155: an answer that plays out no turn.
const ANSWER_IN_STEP: &str = "its answer resolves inside the attack's step and plays out no turn, which is what \
     ai_turn_trap_nodes prices (§8.5 core-096: the rest of the attacker's turn played at random)";

/// #7155: the cards of the test module's `answers_attacks` shape that `AI_SEARCH.ai_turn_trap_ids` leaves out.
/// The AI never reads it.
/// Test-pinned: sorted, reasoned, unlisted, of that shape; and every such card is listed or here.
pub const ATTACK_TRAP_WAIVED: &[(&str, &str)] = &[
    ("battlegrounds-044", ANSWER_IN_STEP),
    ("battlegrounds-048", ANSWER_IN_STEP),
    ("battlegrounds-050", ANSWER_IN_STEP),
    ("battlegrounds-063", ANSWER_IN_STEP),
    ("battlegrounds-091", ANSWER_IN_STEP),
    ("battlegrounds-095", ANSWER_IN_STEP),
    ("classicplus-001", ANSWER_IN_STEP),
    ("classicplus-002", ANSWER_IN_STEP),
    ("felinorsvshumans-124", ANSWER_IN_STEP),
    ("felinorsvshumans-136", ANSWER_IN_STEP),
    ("felinorsvshumans-148", ANSWER_IN_STEP),
    ("infiniteassault-025-1", ANSWER_IN_STEP),
    ("infiniteassault-029", ANSWER_IN_STEP),
    ("infiniteassault-047", ANSWER_IN_STEP),
    ("infiniteassault-068", ANSWER_IN_STEP),
    ("infiniteassault-087", ANSWER_IN_STEP),
    ("infiniteassault-148", ANSWER_IN_STEP),
    ("infiniteassault-154", ANSWER_IN_STEP),
    ("infiniteassault-164", ANSWER_IN_STEP),
    ("infiniteassault-165", ANSWER_IN_STEP),
    ("infiniteassault-228", ANSWER_IN_STEP),
    ("meditative-064", ANSWER_IN_STEP),
    ("puzzlebox-007", ANSWER_IN_STEP),
    ("stinkyscape-022", ANSWER_IN_STEP),
    ("stinkyscape-174", ANSWER_IN_STEP),
    ("stinkyscape-t-ai-04", ANSWER_IN_STEP),
    ("traininggrounds-013", ANSWER_IN_STEP),
];

/// R4783040: the cards the AI keeps for a last resort (issue #4783): Classic #37 Last Hurrah, which draws its
/// whole deck, the hand cap burning the rest, and Stinkyscape+ #79 A Glimpse into the Endless Sea, which
/// exiles its deck and every permanent for a countdown to a win. The search priced either far above its
/// cost (a fatigue draw counted nothing until R9738000; a countdown to a win counts a share of the win,
/// R3696000), so one is a candidate only while the seat's times are dire or it has no other play
/// (`candidates::hold_last_resorts`).
/// Test-pinned: Spells; every card of its shape is listed or waived (#7209).
pub const AI_LAST_RESORT: &[&str] = &["classic-037", "stinkyscapeplus-079"];

/// #7209: the cards that draw, exile, discard or destroy their whole deck not in `AI_LAST_RESORT`, each with
/// why the hold's premise fails for it. The AI never reads it; a listing is its own change and ruling.
/// Test-pinned: sorted, reasoned, unlisted, of that shape.
pub const LAST_RESORT_WAIVED: &[(&str, &str)] = &[
    (
        "classic-028",
        "listing candidate: its Cry empties the deck, and the search counts only the next few turns' fatigue \
         after (R9738000), but it is played for an Aura that gives the cards in its graveyard \
         Flashback and more mana each turn, so whether to hold it is a ruling of its own",
    ),
    (
        "classic-052",
        "a Trap whose Radiant face draws the deck only when a hit would bring its hero to 0 or less: its \
         reveal already waits for the last resort, so setting it early holds nothing back",
    ),
    (
        "classic-064",
        "its play draws nothing: its Radiant face draws the deck whenever its controller discards, which its \
         Activate or another card times, and the hold sees only a play (held_play)",
    ),
    (
        "core-095",
        "the whole-deck draw is one of its random effects, and that one shuffles 25 cards back into the deck, \
         so its play neither counts on fatigue nor leaves the deck empty",
    ),
    (
        "stinkyscape-004-1",
        "a token of S #4 Olivian Expanse's Terminus Discover whose Radiant face exiles both hands and both \
         decks alike: the fatigue after, which the search counts for the next few turns (R9738000), falls on \
         both seats, and it starts no countdown to a win (R3696000), so R4783040's one-sided mispricing does \
         not reach it",
    ),
    (
        "stinkyscapeplus-080",
        "listing candidate: it exiles its caster's hand, deck, graveyard and board, and the search counts only \
         the next few turns' fatigue after (R9738000), but it starts no countdown to a win (R3696000): it \
         is played for the Terminus Starships it summons and launches one a turn, so whether to hold it is a \
         ruling of its own",
    ),
    (
        "vainglorious-054",
        "listing candidate: only its Mighty play discards the deck, and the search counts only the next few \
         turns' fatigue after (R9738000), but it is played for all four Heroic options at once, a play \
         `legal_actions` lists and the search weighs with no list (R5865020), so whether to hold it is a ruling \
         of its own",
    ),
    (
        "vainglorious-096-1",
        "listing candidate: its Cry exiles its controller's hand, deck, graveyard and board and the search counts \
         only the next few turns' fatigue after (R9738000), but it is played for the Heroic option it summons or \
         adds, a play `legal_actions` lists and the search weighs with no list (R5865020), so whether to hold it \
         is a ruling of its own",
    ),
    (
        "vainglorious-096-2",
        "listing candidate: its Cry exiles its controller's deck after taking The Last Hero from it, its only \
         way to reach that card (R7760011), so whether to hold it is a ruling of its own",
    ),
];

/// R4783040: the cards of `AI_LAST_RESORT` the seat may also play while it holds a way to put cards back into
/// its deck (`candidates::refills_own_deck`): A Glimpse into the Endless Sea, which empties it.
/// Test-pinned: each also in `AI_LAST_RESORT`; every one of its shape is listed or waived (#7209).
pub const AI_LAST_RESORT_REFILLED: &[&str] = &["stinkyscapeplus-079"];

/// #7209: the `AI_LAST_RESORT` cards that empty their deck undrawn not in `AI_LAST_RESORT_REFILLED`, each
/// with why a refill does not free it. The AI never reads it; a listing is its own change and ruling.
/// Test-pinned: sorted, reasoned, unlisted, of that shape.
pub const LAST_RESORT_REFILLED_WAIVED: &[(&str, &str)] = &[];

/// R4783040: the life at or under which the seat's times are dire and it may play a last-resort card, a
/// third of a hero's starting `HERO_HEALTH`: one Feng Shui punishment (`FENG_SHUI_DAMAGE`) from dead.
pub const AI_LAST_RESORT_DIRE_LIFE: i32 = HERO_HEALTH / 3;

/// R5691020: the cards whose start-of-turn text Tributes them unless a condition holds, and whose field glow
/// (R195, the script's `conditionMet` on the field) lights while it fails (issue #5691): Classic+ #18
/// Gullible Treatler, Tributed at its controller's start of turn unless they control a Field Spell or Trap,
/// on its Radiant face unless any player does. A play of one is a candidate only while that glow, read as if
/// the card stood on the seat's field now, is off (`candidates::hold_doomed`); its Trade stays one.
/// Test-pinned: a field glow on each face; every card of its shape is listed or waived (#7209).
pub const AI_HELD_WHILE_DOOMED: &[&str] = &["classicplus-018"];

/// #7209: the cards with a field glow and a start-of-turn hook on one face, or a printed start-of-turn
/// Tribute, destroy or exile of itself, not in `AI_HELD_WHILE_DOOMED`, each with why its glow does not mean
/// it is gone at its next start of turn. The AI never reads it; a listing is its own change and ruling.
/// Test-pinned: sorted, reasoned, unlisted, of that shape.
pub const HELD_WHILE_DOOMED_WAIVED: &[(&str, &str)] = &[
    (
        "classicplus-019-5",
        "its glow marks it Berserk (R195), when its Start of turn and End of turn make it attack its own hero; \
         it stays on the field, and its Radiant face can't go Berserk",
    ),
    (
        "core-093",
        "its glow lights on its controller's turn while its End of turn would raise its grade, not when it \
         leaves; its Radiant face's Start of turn adds a Combo-Fodder",
    ),
];

/// R5691021: the cards the AI holds back unless a card of its hand would give a Unit Taunt or more stats
/// (`candidates::supports_in_hand`) or it has no other card to play (issue #5691): Felinors vs Humans #37
/// Old Grum, a 20/20 GIGA that never takes Defense Position and is summoning sick until it is Reborn, so
/// alone it neither attacks nor draws an attack (`candidates::hold_unsupported`).
/// Test-pinned: Units; every card of its shape is listed or waived (#7209).
pub const AI_HELD_UNSUPPORTED: &[&str] = &["felinorsvshumans-037"];

/// #7209: the cards with a Unit face that can neither attack (Can't attack, or summoning sick until
/// something) nor defend (Can't Defend, Evasive, or always in Attack Position) and has no Taunt, not in
/// `AI_HELD_UNSUPPORTED`, each with why it pays off alone. The AI never reads it; a listing is its own change
/// and ruling. Test-pinned: sorted, reasoned, unlisted, of that shape.
pub const HELD_UNSUPPORTED_WAIVED: &[(&str, &str)] = &[
    ("meditative-039-5", UNSUPPORTED_END_OF_TURN),
    (
        "meditative-049-2",
        "a token Meditative #49 YileGPT's Cry summons for the opponent, whose Start of turn hits its own \
         controller's hero and neighbours: a Unit to be rid of, not one held for support",
    ),
    (
        "meditative-097-7",
        "unjudged (#10308): Wide took its Defense Position (R10308003), so only Meditative #97's Discover deals this \
         token and only a Taunt or attack from elsewhere puts its 50 health to use",
    ),
    ("stinkyscape-116", UNSUPPORTED_ACTIVATE),
    ("stinkyscape-169", UNSUPPORTED_ACTIVATE),
    ("stinkyscape-170", UNSUPPORTED_ACTIVATE),
    ("stinkyscape-171", UNSUPPORTED_ACTIVATE),
    ("stinkyscape-172", UNSUPPORTED_ACTIVATE),
    ("stinkyscape-173", UNSUPPORTED_ACTIVATE),
    (
        "stinkyscapeplus-121-1",
        "a token Stinkyscape+ #121 Toxopid's Cry summons into its Legs' zones: it reaches no hand, so no hold can \
         reach it, and its worth is the Toxopid it keeps Indestructible",
    ),
    ("stinkyscapeplus-122", UNSUPPORTED_END_OF_TURN),
    ("stinkyscapeplus-123", UNSUPPORTED_END_OF_TURN),
    ("stinkyscapeplus-126", UNSUPPORTED_ACTIVATE),
    ("stinkyscapeplus-127", UNSUPPORTED_ACTIVATE),
    ("vainglorious-149", UNSUPPORTED_END_OF_TURN),
];

/// #7209: an unsupported Unit whose Activate pays it off alone.
const UNSUPPORTED_ACTIVATE: &str = "its value is its Activate (and a Death, where it has one), which it uses \
     from the field alone, so a Taunt or stats to attack or guard with adds nothing it plays for";
/// #7209: an unsupported Unit whose End of turn pays it off alone.
const UNSUPPORTED_END_OF_TURN: &str = "its value is its End of turn (and an Aura, where it has one), which \
     works from the field alone, so a Taunt or stats to attack or guard with adds nothing it plays for";

/// R2424000, R2687000: the most nodes a decision's Death probes (`evaluate::death_prices`) spend: two
/// per field unit or readable backrow card with a Death, three per own hand Field Spell with one, three
/// or four per own hand Unit with one; R5678001: two more per Dormant Starship a launch answer leaves.
pub const AI_DEATH_PROBE_NODES: usize = 24;

/// R5460000: the most nodes a decision's piece-grant probes (`evaluate::piece_grant_prices`) spend, after
/// the Death probes' own `AI_DEATH_PROBE_NODES`: one play, and what its step costs past it, for each
/// castable hand Spell, two for each own field or backrow card it leaves a Starship Piece, and a spawn,
/// the play again and two for each own hand Unit or Field Spell it leaves one.
pub const AI_PIECE_GRANT_PROBE_NODES: usize = 24;

/// R2477000, R2565000: the most nodes a decision's turn-hook probes (`evaluate::turn_hook_prices`)
/// spend: one per turn hook of each card on either board the seat can read with one, one more per answer
/// tried to a prompt it opens (R9457000), and a spawn (three nodes on a full unit row) more per own hand Unit
/// or Field Spell with one. 24, as the Death probes', for a board with a few engines on both sides and the
/// hand's.
pub const AI_TURN_HOOK_PROBE_NODES: usize = 24;

/// R9457000: the most prompts one probed turn-hook firing answers, each at its best; one still open past them
/// leaves the hook unpriced. FvH #171 Plagiarized: Deep Crawler's Radiant asks three times.
pub const AI_TURN_HOOK_PROBE_ANSWERS: usize = 4;

/// #10125, R7981005: the Field Spells whose turn hook reads the backrow zones beside them, each with why no price
/// by zone reads it. None: VG #30 Thieves Gloves was the one, until #10742 made it an Activate. The AI never reads it.
pub const LANE_HOOK_WAIVED: &[(&str, &str)] = &[];

/// R7981005, R10126000: the Field Spells whose turn hook reads the Units in its lane and beside it, so a hand copy
/// is priced in each backrow zone it can take (`evaluate::lane_hook_probes`): S+ #40 Mender.
/// Deal screen with R10126001, 400 games on improve-dev, 200-200, edge 0.000 (0.000 to 0.000), 0 decided (0–0), 0
/// diverged vs control f7beb6cdf: inconclusive (R4319000), so mender_lanes.rs's scenes settle it.
pub const AI_LANE_UNIT_HOOKS: &[&str] = &["stinkyscapeplus-040"];

/// R10126000: the firings chained in each lane, the first included: a heal leaves the second nothing (R7391001).
pub const AI_LANE_UNIT_HOOK_FIRINGS: usize = 2;

/// R10126000: the nodes `AI_TURN_HOOK_PROBE_NODES` grows by for each such hand card: a spawn, a firing and the
/// chain in five lanes.
pub const AI_LANE_UNIT_HOOK_PROBE_NODES: usize = 20;

/// R7391001: the firings of a staying card's turn hooks a root probes in a chain, the first included.
pub const AI_STAY_FIRING_PROBES: usize = 4;

/// R7391001: the most nodes a decision's chained firings spend, apart from `AI_TURN_HOOK_PROBE_NODES`.
pub const AI_STAY_FIRING_PROBE_NODES: usize = 8;

/// R7391001: the evaluation points within which a chained second firing repeats the first, ending the chain.
pub const AI_STAY_FIRING_REPEAT: f64 = 0.5;

/// R2564000, R2603000: the most nodes a decision's activation probes (`evaluate::activation_prices`)
/// spend: two turn ends and `AI_REPLY.visible_activations` uses for each of about four cards, units and
/// face-up backrow cards together.
pub const AI_ACTIVATION_PROBE_NODES: usize = 20;

/// R5678000, R10343012: the most prompts of its user's own one probed use answers, each at its best: S++ #14
/// Precision Miner mk5 Discovers twice.
pub const AI_ACTIVATION_PROBE_ANSWERS: usize = 2;

/// R3575400, R3575404: the most nodes a decision's re-keyed Activate probes (`evaluate::activation_prices`)
/// spend on the seat's own hand cards with an ability and its own Dormant cards acting for their
/// awakening, priced as the seat holds them now: a spawn (two nodes on a full unit row) for a hand card,
/// then two turn ends and `AI_REPLY.visible_activations` uses, for about two such cards. A slice of its
/// own beside `AI_ACTIVATION_PROBE_NODES`, so a hand full of Activates cannot starve the board's prices.
pub const AI_HAND_ACTIVATION_PROBE_NODES: usize = 16;

/// R5868000: the random pieces whose mean prices a shipyard's fuse and launch at the root. At 1, one.
pub const AI_YARD_PROBES: usize = 4;

/// R5868000: the nodes the Activate probes' slice grows by per launch probe past a shipyard's first.
pub const AI_YARD_LAUNCH_PROBE_NODES: usize = 4;

/// R4197000: the most nodes a decision's prompt-pick probe (`evaluate::prompt_activation_prices`) spends
/// at the seat's own open prompt whose card can take a power: one answer, two turn ends and
/// `AI_REPLY.visible_activations` uses for each of the three answers a Discover of a power offers. A slice
/// of its own, since `AI_ACTIVATION_PROBE_NODES`' probes price nothing while a prompt is open.
pub const AI_PROMPT_ACTIVATION_PROBE_NODES: usize = 24;

/// R2688000: the most nodes a decision's attack-hook probes (`evaluate::attack_hook_prices`) spend: two
/// turn ends, and two attacks (the unit's and its hookless twin's) for each of about five units with an
/// attack hook, on either field.
pub const AI_ATTACK_HOOK_PROBE_NODES: usize = 24;

/// R3064000: the most nodes a decision's awakening probes (`evaluate::awaken_prices`) spend: two wakes
/// (the card's and its hookless twin's) for each Dormant card with a wake trigger on either field and
/// each own hand Unit with one, and a spawn more per such hand Unit (one node, two on a full unit row).
pub const AI_AWAKEN_PROBE_NODES: usize = 16;

/// R4648000: the most nodes a decision's evolution probes (`evaluate::evolve_prices`) spend: one evolve
/// for each unevolved Evolve card on either field, and a spawn (one node, two on a full unit row) and an
/// evolve for each own hand Unit with an Evolve text.
pub const AI_EVOLVE_PROBE_NODES: usize = 16;

/// R9126000: the most nodes a decision's quest probes (`evaluate::quest_prices`) spend: about two quests whose
/// rewards ask.
pub const AI_QUEST_PROBE_NODES: usize = 16;

/// R5247000: the most nodes a decision's trigger probes (`evaluate::trigger_prices`) spend: two (the
/// unit's and its hookless twin's) per staged summon, play or hit its text answers, three per staged death
/// (the victim's spawn, then two destroys), and a spawn more per own hand Unit: about three engines, on
/// either field or in the seat's hand. R7471000: backrow cards and hand Field Spells spend what is left.
pub const AI_TRIGGER_PROBE_NODES: usize = 24;

/// R5247000: the Unit the trigger probes summon, play and destroy, Core #8 Mr. Vanilla, a (1) 4/4 with no
/// text, so nothing but the unit priced answers its arrival or its death.
/// Test-pinned: a Unit with no text or keyword on either face.
pub const AI_TRIGGER_PROBE_UNIT: &str = "core-008";

/// R5247000: the Spell the trigger probes cast for the unit's opponent, Core #10 Rapid Replenish, cast
/// Vanilla, so its own text runs nothing.
/// Test-pinned: a Spell.
pub const AI_TRIGGER_PROBE_SPELL: &str = "core-010";

/// R5247000: the damage the trigger probes deal the unit itself, the least hit there is.
pub const AI_TRIGGER_PROBE_DAMAGE: i32 = 1;

/// R7404000: the most nodes a decision's play trigger probes (`evaluate::play_trigger_prices`) spend: two
/// casts (the Field Spell's and its hookless twin's) and their events per own Field Spell answering a play,
/// and a spawn more per one in hand: about two such Field Spells.
pub const AI_PLAY_TRIGGER_PROBE_NODES: usize = 8;

/// R8571000: the most turns of the seat's an enemy face-down card's standing price counts
/// (`evaluate::standing_face_down`). #8619, at 4 and at 16: each 400 games on improve-dev, 200-200, edge
/// 0.000 (0.000 to 0.000), 0 decided (0–0), 1 and 0 diverged vs control 92d10ce46: inconclusive
/// (R4319000), kept at 8.
pub const AI_STANDING_FACE_DOWN_TURNS: i32 = 8;

/// R7322000: the most nodes a decision's Trap reveal probes (`evaluate::trap_prices`) spend: about two
/// Traps, one prompting. R7470000: the seat's own casts take what the other events leave.
pub const AI_TRAP_PROBE_NODES: usize = 16;

/// R7470000: the most own casts a Trap probe stages in a row (C #38's count); 0 stages none, and a
/// degraded Auctioneer goes unpriced.
/// Screen: 400 games on improve-dev, 201-199, edge +0.005 (-0.005 to +0.015), 1 decided (1–0), 1 diverged vs
/// control d811c9872: inconclusive, kept; the scenes settle it (R4319000).
pub const AI_TRAP_PROBE_OWN_PLAYS: usize = 3;

/// R7322000: the most prompts one staged reveal answers by their first answer (`evaluate::answered_out`).
pub const AI_TRAP_PROBE_ANSWERS: usize = 4;

/// R7992000: the most probe Units a Trap probe casts for the opponent in a row, the next only while the Trap
/// stays armed (VG #195 Black Hands reveals on the second).
pub const AI_TRAP_PROBE_ENEMY_UNIT_PLAYS: usize = 2;

/// The greedy baseline's own evaluation (baselines.rs): AI_EVAL exactly as it stood when the quality
/// gates were fixed on the seed series `gate:v2`, frozen, so tuning AI_EVAL changes the AI and never its
/// yardstick. Every term and keyword AI_EVAL gained since (R346, #1602, #1886, …) is 0 here (a share of
/// what it already counted, `frozen_forever_share`, is 1), and every flag that opts into a later reading
/// is off. The skill miss reads it too, so a change here (or to GREEDY_MULLIGAN) gets the skill screen
/// (R7673000).
pub const GREEDY_EVAL: EvalWeights = EvalWeights {
    win: 1_000_000.0,
    drawn: 0.0,
    hero_health: 1.0,
    enemy_health: 1.0,
    position_grants: 0.0,
    defense_own_taunt_kept: false,
    hero_armor: 0.6,
    attack: 1.2,
    defense_attack_share: 0.5,
    deft_defense_attacks: false,
    gauntlet_bars_face_attacks: false,
    brittle_crumbles_before_swing: false,
    affliction_kills_before_swing: false,
    frozen_sick_before_swing: false,
    kept_sick_read: false,
    animating_attackers_read: false,
    static_attack_flags_read: false,
    best_attack_order_past_taunts: false,
    exile_on_damage_read: false,
    pool_and_conversion_read: false,
    giga_cleave_read: false,
    strike_back_survival_read: false,
    splash_trample_read: false,
    cleave_board_read: false,
    reborn_body_read: false,
    armor_wear_read: false,
    lethal_guard_read: false,
    damage_rider_read: false,
    lasting_player_mods_read: false,
    health: 1.0,
    armor_point: 0.8,
    frozen_forever_share: 1.0,
    keyword: KeywordWeights {
        taunt: 1.5,
        divine_shield: 2.0,
        lifesteal: 1.0,
        poisonous: 2.0,
        reborn: 2.0,
        charge: 0.5,
        rush: 0.3,
        first_strike: 1.0,
        trample: 0.5,
        cleave: 1.0,
        pierce: 0.0,
        indestructible: 4.0,
        immutable: 0.3,
        stack: 0.0,
        lucky: 0.2,
        immune_to_spells: 0.0,
        ranged: 0.0,
        flying: 0.0,
        cloaked: 0.0,
        crater: 0.0,
        flashback: 0.0,
        windfury: 0.0,
        frenzy: 0.0,
        evasive: 0.0,
        fragile: 0.0,
        unlucky: 0.0,
        crit: 0.0,
    },
    spell_damage: 0.0,
    brittle_discount: 0.0,
    animated_share: 0.0,
    hand_card: 1.0,
    hand_per_cost: 0.3,
    hand_cost_cap: 6.0,
    hand_cost_reach: false,
    radiant_in_hand: 0.5,
    radiant_chaos_effect: 0.0,
    radiant_face_share: 0.0,
    trace_cost_read: false,
    plague_counter: 0.0,
    grade_counter: 0.0,
    hit_cap_hit: 0.0,
    hand_cost_delta: 0.0,
    temporary_discount: 0.0,
    dead_tradable_discount: 0.0,
    credits_card_discount: 0.0,
    jade_step: 0.0,
    marked_share: 0.0,
    allured_share: 0.0,
    extra_turn: 0.0,
    extra_turn_in_hand: 0.0,
    anomaly_miss: 0.0,
    market_credit: 0.0,
    start_of_turn_effect: 0.0,
    alt_win: 0.0,
    alt_win_in_reach: 0.0,
    alt_win_reach_board: 0.0,
    alt_win_reach_health: 0.0,
    alt_win_reach_cards: 0.0,
    doomed_hand_discount: 0.0,
    graveyard_playable: 0.0,
    feng_shui_outlook: 0.0,
    dormant_share: 0.0,
    dormant_card: 0.0,
    slumber_turn_share: 0.0,
    slumber_waiting_share: 0.0,
    death: 0.0,
    turn_hook: 0.0,
    stay_turn_share: 0.0,
    yard_launch_pieces: 0.0,
    activation: 0.0,
    attack_hook: 0.0,
    awaken: 0.0,
    evolve: 0.0,
    evolve_event_share: 0.0,
    trigger: 0.0,
    trap_reveal: 0.0,
    quest: 0.0,
    unit_affliction: 0.0,
    unit_doomed: 0.0,
    hero_affliction: 0.0,
    opponent_hand_cost: 2.0,
    seen_hand_read: false,
    backrow_base: 1.5,
    backrow_per_cost: 0.8,
    standing_unit_priced_once: false,
    enemy_face_down: 2.0,
    standing_face_down: 0.0,
    library_card: 0.1,
    library_comfort: 10.0,
    library_marks: 0.0,
    library_created: 0.0,
    unspent_mana: 0.8,
    float_discount: 0.0,
    owed_mana: 0.0,
    lost_refresh: 0.0,
    next_turn_mana: 0.0,
    cost_hike: 0.0,
    price_aura: 0.0,
    waiting_discount: 0.0,
    enemy_hand_nerf: 0.0,
    random_targets: 0.0,
    enemy_zone_lock: 0.0,
    enemy_lasting_lock: 0.0,
    max_mana_upkeep: 0.0,
    deal_taken: 0.0,
    lasting_max_mana: 0.0,
    infinite_mana: 0.0,
    threat_per_damage: 0.4,
    lethal_threat: 150.0,
    overkill_per_damage: 0.0,
    pressure_per_damage: 0.5,
    lethal_pressure: 20.0,
    answerable_threat: 0.3,
    lethal_on_board: 20.0,
    closing_from: 10.0,
    closing_weight: 3.0,
};

/// `AI_REPLY`'s shape.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiReply {
    /// Engine steps one reply's turn may take: plays, Activates, switches, attacks, prompt answers and
    /// its own endTurn, then up to `close_steps` more (R4810000).
    pub max_steps: i32,
    /// R4810000: the most of `max_steps` that known plays (reply.rs `known_play`) and visible
    /// Activates (`visible_activation`) take together. Past it a step tries neither, so a card with
    /// many uses, or one whose every use gains a card the reply then plays (S #66 Miner mk5), leaves
    /// the attacks the rest.
    pub play_steps: i32,
    /// R4810000: the steps past `max_steps` a reply whose steps ran out with the opponent still on
    /// turn takes to end that turn: its endTurn and the prompts the turn's end opens, answered as
    /// every reply prompt is. The line is then scored at the seat's next decision.
    pub close_steps: i32,
    /// Nodes `decide` reserves per reply when it splits the budget (a typical reply, not the most).
    pub reserve_steps: i32,
    /// Plays of cards the line put in the opponent's hand, or of a hand the seat's Ground Truth reveals
    /// (R7235000), that one reply step tries, in move order.
    pub known_plays: i32,
    /// Activations of cards the seat can see on the field that one reply step tries, in reply.rs
    /// `ordered_tries`' order.
    pub visible_activations: i32,
    /// The opponent's value per point of damage its attack would deal the seat's hero.
    pub face_per_damage: f64,
    /// Per point an attack deals a unit it does not kill.
    pub chip_per_damage: f64,
    /// The share of a cleaved neighbour's payoff the reply counts (R63): of its `unit_worth` for a kill,
    /// of the Divine Shield weight for a popped shield. Board-dependent kills only: the Cleave body itself
    /// stays priced by `AI_EVAL.keyword.cleave`.
    pub cleave_share: f64,
    /// R4792000: an attack whose target the engine draws (`RANDOM_ATTACK_TARGET`, while a Mayor acts,
    /// R1200) is worth the mean of a hit on each target it draws from (`candidates.rs` `drawn_attack`),
    /// in the reply and in the move order, and counts in `lethal::ready_gap` only when the enemy hero is
    /// its only target; false prices it at nothing and counts it on the hero.
    pub drawn_attacks: bool,
    /// #1696: switches to Defense Position that one reply step tries once no attack is worth making,
    /// of the opponent's units in Attack Position whose switch `legal_actions` lists, in that order.
    /// R4187000: also the most walls (`wall_switches`) a step facing lethal weighs against its best attack.
    pub defense_switches: i32,
    /// R4433000: switches back to Attack Position that one reply step tries once no attack is worth
    /// making, of the opponent's units in Defense Position without Deft whose switch `legal_actions`
    /// lists, in that order, after the `defense_switches` tries and weighed with them; 0 turns them off.
    pub attack_switches: i32,
    /// #1995: per turn a countdown (R1181000) still waits past its owner's next turn start, the share of
    /// what its firing changes that `reply_score` counts. Countdowns fire at the seat's next turn start on
    /// copies of the line, the soonest first, each group of one wait adding `share^wait` times its score
    /// less the group's before it (R8980000).
    pub countdown_share: f64,
    /// R8980000: the most groups of countdowns `reply_score` prices apart, a reply each: past it the later
    /// ones fire with the last group, at the farthest wait. At 1 all are weighed at the farthest.
    pub countdown_groups: usize,
}

/// The opponent's reply that the best lines are scored after (reply.rs, SPEC §9.9).
pub const AI_REPLY: AiReply = AiReply {
    max_steps: 12,
    // R4810000: 6, so the 12 steps keep an attack for each of the engine's `UNIT_ZONES` (5) Units and
    // the endTurn. Its screen, with `close_steps`, was inconclusive (R4319000).
    play_steps: 6,
    // R4810000: 3, the endTurn and two prompts its turn's end may open.
    close_steps: 3,
    // #7586, at 8, the browser AI only: 400 games on improve-dev, 199-201, aShare 0.498, edge -0.005
    // (-0.022 to +0.012), 3 decided (1–2), 5 diverged vs control b972f705e: inconclusive (R4319000), so
    // it stays 5.
    reserve_steps: 5,
    known_plays: 8,
    visible_activations: 4,
    face_per_damage: 1.0,
    chip_per_damage: 0.3,
    cleave_share: 1.0,
    // R4792000: on; screen inconclusive (R4319000).
    drawn_attacks: true,
    // #1696: on; screen inconclusive (R4319000). 0 turns it off.
    defense_switches: 4,
    // R4433000: on; screen inconclusive (R4319000).
    attack_switches: 4,
    // #1995: 0.5; #4286's screens of 0 and 0.25 kept neither (R4319000). At 0.75 or 1.0 the AI casts
    // Supply Drop before a Vanilla in meditative_plus.rs's R3696000 and R4159000 test.
    countdown_share: 0.5,
    // R8980000: 3. Forced pairs on 5 Year Plan, games 1 to 100: 48% to 47%, paired -0.010 (-0.062 to +0.042),
    // 7 decided (3–4) vs control 6dc74c0a4: inconclusive (R4319000), kept by its scenes.
    countdown_groups: 3,
};

/// R3696001: the stream the reply's one guess against a secret of the seat's is drawn on, beside the
/// world's seed and the guessing card's id: its own, so the guess moves no other stream.
pub const AI_GUESS_SEED: &str = "ai:guess";

/// `AI_MULLIGAN`'s shape, and `GREEDY_MULLIGAN`'s (the same one field).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiMulligan {
    pub keep_max_cost: i32,
}

/// The mulligan's bound for a seat with no mana bonus: `mulligan_keep_curved` raises it by the seat's
/// bonus, within its mana cap (`mulligan_keep_bound`, R2977000).
pub const AI_MULLIGAN: AiMulligan = AiMulligan { keep_max_cost: 3 };

/// The greedy baseline's mulligan, frozen with GREEDY_EVAL for the same reason. No mana bonus raises it
/// (R2977000).
pub const GREEDY_MULLIGAN: AiMulligan = AiMulligan { keep_max_cost: 3 };

/// `AI_MULLIGAN_CURVE`'s shape (#993).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiMulliganCurve {
    /// The switch: false makes the AI's mulligan `mulligan_keep_plain` at the seat's bound
    /// (`mulligan_keep_bound`, R2977000).
    pub on: bool,
    /// A card costing at most this is a first-turn play. The mana bonus (R181) does not raise it: the
    /// cap is on the cheapest bodies, so a Hard seat's two-drops are not capped.
    pub first_turn_max_cost: i32,
    /// The most first-turn plays the mulligan keeps; the rest go back for a later turn's play. Those
    /// `hand_card_value` prices highest stay (R4110000).
    pub max_first_turn: usize,
    /// An early play costs at most this turn's crystals: the turn's number, plus the seat's mana
    /// bonus (R181) and its copies of The Coin (`OPENING_COINS`, R244).
    pub early_turn: i32,
    /// A hand without an early play keeps at most this many of its cheap cards, the cheapest, of equal
    /// cost those `hand_card_value` prices highest (R4110000), so the redraw digs for one.
    pub keep_without_early: usize,
}

/// #993: the curve the AI's mulligan keeps its cheap cards to (`mulligan_keep_curved`). The greedy
/// baseline's mulligan never reads it. It sends held cards back first (R8583000): 400 games on improve-dev,
/// 202-198, edge +0.010 (-0.004 to +0.024), 2 decided (2–0), 4 diverged vs control 156ab1b22: inconclusive
/// (R4319000), kept by its scenes.
pub const AI_MULLIGAN_CURVE: AiMulliganCurve = AiMulliganCurve {
    on: true,
    first_turn_max_cost: 1,
    // #9853, at 1, after the mana-5 repricing: 400 games on improve-dev, 192-208, edge -0.040 (-0.108 to
    // +0.028), 48 decided (20–28), 130 diverged vs control 63a9ad132: reverted.
    max_first_turn: 2,
    early_turn: 2,
    // #7343, at 2: 400 games on improve-dev, 200-200, edge +0.000 (+0.000 to +0.000), 0 decided (0–0),
    // 1 diverged vs control 760527f70: inconclusive (R4319000), so it stays 1 and decide.rs's curve_
    // tests settle it.
    keep_without_early: 1,
};

/// R3936000: what a Tribute card's units add to its mulligan cost (`mulligan_cost`): a card that asks
/// for X units to sacrifice costs the AI's mulligan at least X plus this, the turn after one unit a turn
/// has laid X down. The greedy baseline's mulligan never reads it. No screen can measure it (#9853): after
/// the mana-5 repricing, 0 and 2 change a keep in 16 and 14 of improve-dev's deals 1 to 1,000, all a screen
/// with `--extend` plays, and a deal whose keeps match is never decided, so neither reaches 20 decided
/// (R4319000) and its scenes settle it.
pub const AI_MULLIGAN_TRIBUTE_ALLOWANCE: i32 = 1;

/// `AI_DETERMINIZE`'s shape.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiDeterminize {
    /// Catalog ids never sampled into a hidden slot: #98 keeps its rolled power in memory (R43). Ids,
    /// not indexes, since an index repeats across sets (B2.2, R387).
    /// Test-pinned: in the catalog, and each face, once played and its prompt answered, holds the power
    /// `power_of` reads from its memory.
    pub exclude_def_ids: &'static [&'static str],
}

pub const AI_DETERMINIZE: AiDeterminize = AiDeterminize {
    exclude_def_ids: &["core-098"],
};

/// R1390: the soft gate: the sets the AI's randomized decks are never dealt from, whatever ships or a
/// thread previews (R1420): `build_ai_deck`'s default `gated_sets`, while a player's random deck
/// (`gated_sets: Some(vec![])`) is dealt from every set. A lean on a gated set leans on the newest
/// ungated set instead. A set stays gated until a sweep measures the AI on it (#732, R1885000, R3574000,
/// R5223002, R5678002). R8144000: Vainglorious shipped gated (#8144) until its wave 2's sweep of record
/// lifted it (#8000, R8000000), and Vainglorious+ (R9663000) until its own (R9664000).
pub const AI_DECK_GATED_SETS: &[SetName] = &[];

/// The most times the AI plays one card instance in a turn; past it the card is no candidate until the
/// next turn. Only a card that comes back after each play reaches it (#1885: Classic #90 In Too Deep's
/// reward, a (0) Spell castable again from the graveyard, was cast to the match's action cap).
pub const AI_SAME_CARD_PLAYS_PER_TURN: usize = 3;

/// R5865936: the AI's uses of one free unlimited Activate a turn.
pub const AI_FREE_ACTIVATES_PER_TURN: usize = 3;

/// R5224001: the most cards the AI plays in one turn, whatever their instances (`turnLog.cardsPlayed`);
/// past it no play is a candidate until the next turn, and the turn's attacks, abilities and End turn
/// are left. A card that hands back a fresh copy of itself dodges `AI_SAME_CARD_PLAYS_PER_TURN`: S+ #83
/// Offworld Replicant, under IA #72 Overclock to Infinity, was played 559 times in one turn (FvH #144
/// Plagiarized: Doomsday Clock's `timeout` ban). Sized as every card of the largest hand (`HAND_CAP_MAX`)
/// played the most times one card may be, so only a loop reaches it. Unscreened: it changes only a turn
/// that has played 42 cards.
pub const AI_PLAYS_PER_TURN: usize = HAND_CAP_MAX as usize * AI_SAME_CARD_PLAYS_PER_TURN;

/// `AI_WIN_RATE`'s shape: how a deal's `strength` leans the draw on the win-rate table it is handed
/// (`AiDeckOptions::win_rates`, R3049002).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AiWinRate {
    /// The in-deck games a card's row needs before its rate moves its weight (R377's figures).
    pub min_games: i32,
    /// The most a card's weight is multiplied by at strength 1 and a 100% rate, above the 1.0 a 50%
    /// rate keeps.
    pub max_boost: f64,
    /// The least a card's weight is multiplied by, however low its rate.
    pub floor: f64,
}

/// #750 (R1454): a ladder bot's random decks lean on the cards that win, by its `strength` (0 to 1;
/// `deck.rs`'s `win_rate_weight` holds the formula), so a deal with no strength is the one the seed
/// always dealt. 20 games is CN Tech's floor and the public stats' (`CARD_STATS_MIN_SAMPLE`); 3.0 sits
/// under `AI_DECK.themeBoost` (4.0), so a win rate never outweighs the theme or the curve.
pub const AI_WIN_RATE: AiWinRate = AiWinRate {
    min_games: CN_TECH_MIN_GAMES,
    max_boost: 3.0,
    floor: 0.25,
};

// R645: the AI's emote personas live in `jackioh-shared` (`bots::persona`, R5269000): they are
// cosmetic only, and none of them reaches the engine, the action log or a game record.

/// R6823000 (issue #6823): the points a card's AI competence loses, out of `full`, per complexity level
/// (R5558000) and per shadow-ban sweep verdict (R186, R390).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCompetenceWeights {
    pub full: u8,
    pub standard: u8,
    pub involved: u8,
    pub complicated: u8,
    pub busted: u8,
    pub watched: u8,
    /// R8631000: a watch row whose every face and tier pass 2 cleared (`sweep::PASS2_CLEARED`).
    pub watched_cleared: u8,
    pub lifted: u8,
    pub banned: u8,
}

/// R6823000: the steps follow the sweep's at-risk rate by level at issue #6823; the worst verdict alone counts.
/// R8631000: a watch pass 2 cleared everywhere takes half the watch points, its doubt one more sweep's (R600).
pub const AI_COMPETENCE: AiCompetenceWeights = AiCompetenceWeights {
    full: 100,
    standard: 10,
    involved: 20,
    complicated: 30,
    busted: 40,
    watched: 20,
    watched_cleared: 10,
    lifted: 30,
    banned: 40,
};
const _: () = assert!(
    AI_COMPETENCE.standard <= AI_COMPETENCE.involved
        && AI_COMPETENCE.involved <= AI_COMPETENCE.complicated
        && AI_COMPETENCE.complicated <= AI_COMPETENCE.busted
        && AI_COMPETENCE.watched_cleared < AI_COMPETENCE.watched
        && AI_COMPETENCE.watched <= AI_COMPETENCE.lifted
        && AI_COMPETENCE.lifted <= AI_COMPETENCE.banned
        && AI_COMPETENCE.banned < AI_COMPETENCE.full
        && AI_COMPETENCE.busted < AI_COMPETENCE.full - AI_COMPETENCE.banned
);

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::{clear_overrides, json, register_catalog, scenario};
    use jackioh_engine::{
        CardDef, CardFace, CardType, GameEventType, GameState, Keyword, PlayerId, Script, find_def,
        play_cost, registered_catalog, registered_entry, subsystems,
    };

    /// `KeywordWeights::of` answers each kind the entry its wire name (`KeywordKind::as_str`) names in
    /// the table's serde form, and `None` for a kind with no entry; made-up values, each its own, show a
    /// dropped or swapped arm.
    #[test]
    fn keyword_weights_of_answers_each_kind_its_own_entry() {
        let serde_json::Value::Object(names) =
            serde_json::to_value(AI_EVAL.keyword).expect("the table serializes")
        else {
            panic!("the table serializes as an object");
        };
        let made_up: serde_json::Map<String, serde_json::Value> = names
            .keys()
            .enumerate()
            .map(|(i, name)| (name.clone(), serde_json::json!(i as f64 + 2.0)))
            .collect();
        let weights: KeywordWeights =
            serde_json::from_value(serde_json::Value::Object(made_up.clone())).expect("it reads back");
        for kind in KeywordKind::ALL {
            let entry = made_up.get(kind.as_str()).and_then(serde_json::Value::as_f64);
            assert_eq!(weights.of(*kind), entry, "{kind:?}");
        }
        let named = KeywordKind::ALL
            .iter()
            .filter(|kind| weights.of(**kind).is_some())
            .count();
        assert_eq!(named, made_up.len(), "every entry is some kind's");
    }

    fn keyword_priced(weights: &KeywordWeights, kind: KeywordKind) -> bool {
        weights.of(kind).is_some_and(|weight| weight != 0.0)
    }

    /// #10099: the kinds with no weight, or 0, in `weights` that `waived` does not name.
    fn unpriced_keywords(weights: &KeywordWeights, waived: &[(KeywordKind, &str)]) -> Vec<KeywordKind> {
        KeywordKind::ALL
            .iter()
            .copied()
            .filter(|kind| !keyword_priced(weights, *kind))
            .filter(|kind| !waived.iter().any(|(waived, _)| waived == kind))
            .collect()
    }

    /// #10099: a keyword ships with a weight or a written reason for none, never as a silent blind spot.
    #[test]
    fn every_keyword_kind_is_priced_or_waived() {
        let missing = unpriced_keywords(&AI_EVAL.keyword, WAIVED_KEYWORDS);
        assert!(
            missing.is_empty(),
            "keyword kinds with no weight in AI_EVAL.keyword and no line in WAIVED_KEYWORDS: {missing:?}. Give \
             one a weight (its own ruling, as R5865500) or waive it with what reads it instead"
        );
    }

    #[test]
    fn keyword_coverage_names_a_kind_neither_priced_nor_waived() {
        for (at, (kind, _)) in WAIVED_KEYWORDS.iter().enumerate() {
            let rest = [&WAIVED_KEYWORDS[..at], &WAIVED_KEYWORDS[at + 1..]].concat();
            assert_eq!(unpriced_keywords(&AI_EVAL.keyword, &rest), [*kind]);
        }
        let zeroed = KeywordWeights {
            taunt: 0.0,
            ..AI_EVAL.keyword
        };
        assert_eq!(
            unpriced_keywords(&zeroed, WAIVED_KEYWORDS),
            [KeywordKind::Taunt],
            "a weight of 0 needs a reason too"
        );
    }

    /// #10099: a kind that gains a weight takes its stale waiver with it.
    #[test]
    fn keyword_waivers_are_ordered_reasoned_and_unpriced() {
        let place = |kind: KeywordKind| KeywordKind::ALL.iter().position(|each| *each == kind);
        for (kind, reason) in WAIVED_KEYWORDS {
            assert!(!reason.trim().is_empty(), "{kind:?} is waived without a reason");
            assert!(
                !keyword_priced(&AI_EVAL.keyword, *kind),
                "{kind:?} is waived, and AI_EVAL.keyword prices it"
            );
        }
        for pair in WAIVED_KEYWORDS.windows(2) {
            assert!(
                place(pair[0].0) < place(pair[1].0),
                "WAIVED_KEYWORDS lists {:?} before {:?}: out of KeywordKind::ALL's order or duplicated",
                pair[0].0,
                pair[1].0
            );
        }
    }

    fn listed(list: &str, id: &str) -> &'static CardDef {
        jackioh_cards::register_all();
        find_def(None, id).unwrap_or_else(|| panic!("{list} names {id}, which the catalog does not hold"))
    }

    fn of_type(list: &str, ids: &[&str], type_: CardType) {
        for id in ids {
            assert_eq!(listed(list, id).type_, type_, "{list} names {id}");
        }
    }

    fn on_both_faces(list: &str, ids: &[&str], shape: &str, holds: fn(&Script) -> bool) {
        for id in ids {
            listed(list, id);
            let scripts = registered_entry(id)
                .unwrap_or_else(|| panic!("{list} names {id}, which no script registers"));
            assert!(
                holds(&scripts.base) && holds(&scripts.radiant),
                "{list} names {id}, without {shape}"
            );
        }
    }

    /// R7036000: a `discount_def_ids` card's shape: a Spell (R4595002, R5224002), or a Unit that, played
    /// face-up beside `cheapened` and `full` (a hand entry each), prices the first lower and the second as
    /// before. `created`: `cheapened` is Created (R943); `stolen`: it started in the opponent's deck; `full`
    /// is `None` for a Unit that cheapens every card. R8152000: or a Field Spell whose Aura does the same.
    enum DiscountShape {
        Spell,
        Unit {
            cheapened: &'static str,
            created: bool,
            stolen: bool,
            full: Option<&'static str>,
        },
        FieldSpell {
            cheapened: &'static str,
            full: &'static str,
        },
    }

    const A_TRAP: &str = "core-085"; // (3) Trap
    const A_SPELL: &str = "core-070"; // (2) Spell
    const A_UNIT: &str = "core-012"; // (2) Unit

    const fn unit(cheapened: &'static str, full: &'static str) -> DiscountShape {
        DiscountShape::Unit {
            cheapened,
            created: false,
            stolen: false,
            full: Some(full),
        }
    }

    const DISCOUNT_SHAPES: [(&str, DiscountShape); 14] = [
        ("infiniteassault-072", DiscountShape::Spell),
        ("felinorsvshumans-034", DiscountShape::Spell),
        // The Trickster's Cry: the next Trap, Field Trap or Field Spell.
        ("classic-002", unit(A_TRAP, A_UNIT)),
        // Cloaked Toe Cracker's Aura: Traps and Field Traps.
        ("classic-006", unit(A_TRAP, A_SPELL)),
        // Prompt Engineer's Aura, both printings: Created cards.
        (
            "infiniteassault-018",
            DiscountShape::Unit {
                cheapened: A_UNIT,
                created: true,
                stolen: false,
                full: Some(A_UNIT),
            },
        ),
        (
            "felinorsvshumans-156",
            DiscountShape::Unit {
                cheapened: A_UNIT,
                created: true,
                stolen: false,
                full: Some(A_UNIT),
            },
        ),
        // Overclocked Core's Aura, both printings: Spells.
        ("infiniteassault-058", unit(A_SPELL, A_UNIT)),
        ("felinorsvshumans-153", unit(A_SPELL, A_UNIT)),
        // Fine-Tuner's Aura: cards that started in the opponent's deck.
        (
            "infiniteassault-187",
            DiscountShape::Unit {
                cheapened: A_UNIT,
                created: false,
                stolen: true,
                full: Some(A_UNIT),
            },
        ),
        // Thermal Runaway's Aura: every card.
        (
            "infiniteassault-237",
            DiscountShape::Unit {
                cheapened: A_UNIT,
                created: false,
                stolen: false,
                full: None,
            },
        ),
        // R7320000: /fullsend and KY's Pocket Galaxy.
        ("core-078", DiscountShape::Spell),
        ("felinorsvshumans-003", DiscountShape::Spell),
        // R8152000: KY's Patented Log 2 Utility's Aura: a (3) or dearer cost as its binary digits.
        (
            "felinorsvshumans-092",
            DiscountShape::FieldSpell {
                cheapened: A_TRAP,
                full: A_UNIT,
            },
        ),
        // R7988000: Ultimate Bravery, whose five Items it adds cost (0).
        ("vainglorious-128", DiscountShape::Spell),
    ];

    /// R7036000: `play_cost` (what `discount_played` reads) of the held cards at `cheapened` and `full`,
    /// before and after `id` is played from hand on `radiant`'s face with `play`'s options.
    fn prices_around_a_play(
        id: &str,
        radiant: bool,
        shape: &DiscountShape,
        play: serde_json::Value,
    ) -> ((i32, i32), Option<(i32, i32)>) {
        let (cheapened, created, stolen, full) = match shape {
            DiscountShape::Unit {
                cheapened,
                created,
                stolen,
                full,
            } => (cheapened, created, stolen, *full),
            DiscountShape::FieldSpell { cheapened, full } => (cheapened, &false, &false, Some(*full)),
            DiscountShape::Spell => panic!("{id} is a Spell"),
        };
        jackioh_cards::register_all();
        let mut hand = vec![
            json!({ "def": id, "radiant": radiant }),
            json!({ "def": cheapened, "created": created }),
        ];
        hand.extend(full.map(|full| json!(full)));
        let mut s = scenario(json!({ "seed": "r7036000", "p1": { "hand": hand, "mana": 10 } }));
        if *stolen {
            let card = &mut s.state_mut().players[PlayerId::P1].hand[1];
            card.created = None;
            card.started_in = Some(PlayerId::P2);
        }
        let held: Vec<String> = s.state().players[PlayerId::P1].hand[1..]
            .iter()
            .map(|card| card.id.clone())
            .collect();
        let price = |state: &GameState, at: usize| {
            let card = state.players[PlayerId::P1]
                .hand
                .iter()
                .find(|card| card.id == held[at])
                .expect("still held");
            play_cost(state, card)
        };
        let before = s.state().clone();
        let granter = before.players[PlayerId::P1].hand[0].id.clone();
        s.play(granter.as_str(), play);
        let after = s.state();
        (
            (price(&before, 0), price(after, 0)),
            full.map(|_| (price(&before, 1), price(after, 1))),
        )
    }

    #[test]
    fn r7036000_each_listed_discount_unit_cheapens_its_scope_alone_on_both_faces() {
        for (id, shape) in &DISCOUNT_SHAPES {
            let play = match shape {
                DiscountShape::Spell => continue,
                DiscountShape::Unit { .. } => json!({ "zone": 1 }),
                DiscountShape::FieldSpell { .. } => json!({}),
            };
            for radiant in [false, true] {
                let ((was, now), full) = prices_around_a_play(id, radiant, shape, play.clone());
                assert!(
                    now < was,
                    "{id} (radiant {radiant}) leaves its scope at ({was}), now ({now})"
                );
                if let Some((was, now)) = full {
                    assert_eq!(
                        now, was,
                        "{id} (radiant {radiant}) cheapens a card outside its scope"
                    );
                }
            }
        }
    }

    /// R7036000: a Cloaked Toe Cracker set face-down by its Cloaked has a dormant Aura, so the held Trap
    /// keeps its price and `discount_played` marks no line.
    #[test]
    fn r7036000_a_cloaked_toe_cracker_set_face_down_cheapens_no_held_trap() {
        let (_, cracker) = DISCOUNT_SHAPES
            .iter()
            .find(|(id, _)| *id == "classic-006")
            .expect("listed");
        for radiant in [false, true] {
            let set = json!({ "zone": 1, "row": "backrow", "faceDown": "cloaked" });
            let ((was, now), _) = prices_around_a_play("classic-006", radiant, cracker, set);
            assert_eq!(
                now, was,
                "set face-down (radiant {radiant}), the Trap stays at ({was})"
            );
        }
    }

    /// R8152000, R5237011: KY's Patented Log 2 Utility played, a held (3) costs (2), 3 being two binary digits,
    /// and a held (2) stays at (2), on either face.
    #[test]
    fn r8152000_log_2_utility_cheapens_a_held_three_and_keeps_a_two_on_both_faces() {
        let (_, utility) = DISCOUNT_SHAPES
            .iter()
            .find(|(id, _)| *id == "felinorsvshumans-092")
            .expect("listed");
        for radiant in [false, true] {
            let prices = prices_around_a_play("felinorsvshumans-092", radiant, utility, json!({}));
            assert_eq!(prices, ((3, 2), Some((2, 2))), "radiant {radiant}");
        }
    }

    /// #6414, R43: played on `radiant`'s face and its prompt answered, the copy holds the power
    /// `power_of` reads from its memory, which a sampled copy's empty memory would lack.
    fn keeps_a_power_once_played(id: &str, radiant: bool) -> bool {
        let mut s = scenario(json!({
            "seed": "ai-6414",
            "p1": { "hand": [{ "def": id, "radiant": radiant }], "mana": 8 },
        }));
        s.play(id, json!({ "zone": 1 }));
        if s.state().pending.is_some() {
            let first = s
                .prompt_modes()
                .into_iter()
                .next()
                .expect("the prompt offers something");
            s.answer(json!(first));
        }
        s.state().players[PlayerId::P1]
            .backrow
            .iter()
            .flatten()
            .any(|copy| copy.def_id == id && subsystems::power_of(copy).is_some())
    }

    /// The frozen fixture pool's banned ids (`FIXTURE_BANNED_IDS`) each name a catalog card, stay sorted
    /// without a duplicate, and stay out of the live shadow ban. `deal_deck` drops a
    /// banned id the catalog lacks without a word, so a rename would re-deal every seeded fixture that
    /// id was banned from; this fails with the id instead.
    #[test]
    fn fixture_banned_ids_name_catalog_cards_sorted_and_outside_the_shadow_ban() {
        use crate::shadow_ban::{FIXTURE_BANNED_IDS, SHADOW_BAN_IDS};
        for id in FIXTURE_BANNED_IDS {
            listed("FIXTURE_BANNED_IDS", id);
            assert!(
                !SHADOW_BAN_IDS.contains(id),
                "FIXTURE_BANNED_IDS names {id}, which SHADOW_BAN holds"
            );
        }
        for pair in FIXTURE_BANNED_IDS.windows(2) {
            assert!(
                pair[0] < pair[1],
                "FIXTURE_BANNED_IDS lists {} before {}: not sorted or duplicated",
                pair[0],
                pair[1]
            );
        }
    }

    /// #6697: the greedy baseline's evaluation and mulligan bound are frozen (SPEC §9.9, `09-practice-ai.md`:
    /// the greedy baseline plays with evaluation weights that tuning never moves), since every quoted
    /// strength number was measured against them and the ladder's miss path scores with them too. Each
    /// field is written down here as a literal, the zeros and the off flags with the rest, and both
    /// destructures name every field with no `..`, so a field `EvalWeights` or `KeywordWeights` gains
    /// later fails to compile here until it is pinned. Moving one on purpose takes its own ruling, the
    /// gates re-based, and these asserts changed with it.
    #[test]
    fn greedy_baseline_weights_are_frozen() {
        let EvalWeights {
            win,
            drawn,
            hero_health,
            enemy_health,
            position_grants,
            defense_own_taunt_kept,
            hero_armor,
            attack,
            defense_attack_share,
            deft_defense_attacks,
            gauntlet_bars_face_attacks,
            brittle_crumbles_before_swing,
            affliction_kills_before_swing,
            frozen_sick_before_swing,
            kept_sick_read,
            animating_attackers_read,
            static_attack_flags_read,
            best_attack_order_past_taunts,
            exile_on_damage_read,
            pool_and_conversion_read,
            giga_cleave_read,
            strike_back_survival_read,
            splash_trample_read,
            cleave_board_read,
            reborn_body_read,
            armor_wear_read,
            lethal_guard_read,
            damage_rider_read,
            lasting_player_mods_read,
            health,
            armor_point,
            frozen_forever_share,
            keyword,
            spell_damage,
            brittle_discount,
            animated_share,
            hand_card,
            hand_per_cost,
            hand_cost_cap,
            hand_cost_reach,
            radiant_in_hand,
            radiant_chaos_effect,
            radiant_face_share,
            trace_cost_read,
            plague_counter,
            grade_counter,
            hit_cap_hit,
            hand_cost_delta,
            temporary_discount,
            dead_tradable_discount,
            credits_card_discount,
            jade_step,
            marked_share,
            allured_share,
            extra_turn,
            extra_turn_in_hand,
            anomaly_miss,
            market_credit,
            start_of_turn_effect,
            alt_win,
            alt_win_in_reach,
            alt_win_reach_board,
            alt_win_reach_health,
            alt_win_reach_cards,
            doomed_hand_discount,
            graveyard_playable,
            feng_shui_outlook,
            dormant_share,
            dormant_card,
            slumber_turn_share,
            slumber_waiting_share,
            death,
            turn_hook,
            stay_turn_share,
            yard_launch_pieces,
            activation,
            attack_hook,
            awaken,
            evolve,
            evolve_event_share,
            trigger,
            trap_reveal,
            quest,
            unit_affliction,
            unit_doomed,
            hero_affliction,
            opponent_hand_cost,
            seen_hand_read,
            backrow_base,
            backrow_per_cost,
            standing_unit_priced_once,
            enemy_face_down,
            standing_face_down,
            library_card,
            library_comfort,
            library_marks,
            library_created,
            unspent_mana,
            float_discount,
            owed_mana,
            lost_refresh,
            next_turn_mana,
            cost_hike,
            price_aura,
            waiting_discount,
            enemy_hand_nerf,
            random_targets,
            enemy_zone_lock,
            enemy_lasting_lock,
            max_mana_upkeep,
            deal_taken,
            lasting_max_mana,
            infinite_mana,
            threat_per_damage,
            lethal_threat,
            overkill_per_damage,
            pressure_per_damage,
            lethal_pressure,
            answerable_threat,
            lethal_on_board,
            closing_from,
            closing_weight,
        } = GREEDY_EVAL;
        assert_eq!(win, 1_000_000.0, "win");
        assert_eq!(drawn, 0.0, "drawn");
        assert_eq!(hero_health, 1.0, "hero_health");
        assert_eq!(enemy_health, 1.0, "enemy_health");
        assert_eq!(position_grants, 0.0, "position_grants");
        assert!(!defense_own_taunt_kept, "defense_own_taunt_kept");
        assert_eq!(hero_armor, 0.6, "hero_armor");
        assert_eq!(attack, 1.2, "attack");
        assert_eq!(defense_attack_share, 0.5, "defense_attack_share");
        assert!(!deft_defense_attacks, "deft_defense_attacks");
        assert!(!gauntlet_bars_face_attacks, "gauntlet_bars_face_attacks");
        assert!(!brittle_crumbles_before_swing, "brittle_crumbles_before_swing");
        assert!(!affliction_kills_before_swing, "affliction_kills_before_swing");
        assert!(!frozen_sick_before_swing, "frozen_sick_before_swing");
        assert!(!kept_sick_read, "kept_sick_read");
        assert!(!animating_attackers_read, "animating_attackers_read");
        assert!(!static_attack_flags_read, "static_attack_flags_read");
        assert!(!best_attack_order_past_taunts, "best_attack_order_past_taunts");
        assert!(!exile_on_damage_read, "exile_on_damage_read");
        assert!(!pool_and_conversion_read, "pool_and_conversion_read");
        assert!(!giga_cleave_read, "giga_cleave_read");
        assert!(!strike_back_survival_read, "strike_back_survival_read");
        assert!(!splash_trample_read, "splash_trample_read");
        assert!(!cleave_board_read, "cleave_board_read");
        assert!(!reborn_body_read, "reborn_body_read");
        assert!(!armor_wear_read, "armor_wear_read");
        assert!(!lethal_guard_read, "lethal_guard_read");
        assert!(!damage_rider_read, "damage_rider_read");
        assert!(!lasting_player_mods_read, "lasting_player_mods_read");
        assert_eq!(health, 1.0, "health");
        assert_eq!(armor_point, 0.8, "armor_point");
        assert_eq!(frozen_forever_share, 1.0, "frozen_forever_share");
        assert_eq!(spell_damage, 0.0, "spell_damage");
        assert_eq!(brittle_discount, 0.0, "brittle_discount");
        assert_eq!(animated_share, 0.0, "animated_share");
        assert_eq!(hand_card, 1.0, "hand_card");
        assert_eq!(hand_per_cost, 0.3, "hand_per_cost");
        assert_eq!(hand_cost_cap, 6.0, "hand_cost_cap");
        assert!(!hand_cost_reach, "hand_cost_reach");
        assert_eq!(radiant_in_hand, 0.5, "radiant_in_hand");
        assert_eq!(radiant_chaos_effect, 0.0, "radiant_chaos_effect");
        assert_eq!(radiant_face_share, 0.0, "radiant_face_share");
        assert!(!trace_cost_read, "trace_cost_read");
        assert_eq!(plague_counter, 0.0, "plague_counter");
        assert_eq!(grade_counter, 0.0, "grade_counter");
        assert_eq!(hit_cap_hit, 0.0, "hit_cap_hit");
        assert_eq!(hand_cost_delta, 0.0, "hand_cost_delta");
        assert_eq!(temporary_discount, 0.0, "temporary_discount");
        assert_eq!(dead_tradable_discount, 0.0, "dead_tradable_discount");
        assert_eq!(credits_card_discount, 0.0, "credits_card_discount");
        assert_eq!(jade_step, 0.0, "jade_step");
        assert_eq!(marked_share, 0.0, "marked_share");
        assert_eq!(allured_share, 0.0, "allured_share");
        assert_eq!(extra_turn, 0.0, "extra_turn");
        assert_eq!(extra_turn_in_hand, 0.0, "extra_turn_in_hand");
        assert_eq!(anomaly_miss, 0.0, "anomaly_miss");
        assert_eq!(market_credit, 0.0, "market_credit");
        assert_eq!(start_of_turn_effect, 0.0, "start_of_turn_effect");
        assert_eq!(alt_win, 0.0, "alt_win");
        assert_eq!(alt_win_in_reach, 0.0, "alt_win_in_reach");
        assert_eq!(alt_win_reach_board, 0.0, "alt_win_reach_board");
        assert_eq!(alt_win_reach_health, 0.0, "alt_win_reach_health");
        assert_eq!(alt_win_reach_cards, 0.0, "alt_win_reach_cards");
        assert_eq!(doomed_hand_discount, 0.0, "doomed_hand_discount");
        assert_eq!(graveyard_playable, 0.0, "graveyard_playable");
        assert_eq!(feng_shui_outlook, 0.0, "feng_shui_outlook");
        assert_eq!(dormant_share, 0.0, "dormant_share");
        assert_eq!(dormant_card, 0.0, "dormant_card");
        assert_eq!(slumber_turn_share, 0.0, "slumber_turn_share");
        assert_eq!(slumber_waiting_share, 0.0, "slumber_waiting_share");
        assert_eq!(death, 0.0, "death");
        assert_eq!(turn_hook, 0.0, "turn_hook");
        assert_eq!(stay_turn_share, 0.0, "stay_turn_share");
        assert_eq!(yard_launch_pieces, 0.0, "yard_launch_pieces");
        assert_eq!(activation, 0.0, "activation");
        assert_eq!(attack_hook, 0.0, "attack_hook");
        assert_eq!(awaken, 0.0, "awaken");
        assert_eq!(evolve, 0.0, "evolve");
        assert_eq!(evolve_event_share, 0.0, "evolve_event_share");
        assert_eq!(trigger, 0.0, "trigger");
        assert_eq!(trap_reveal, 0.0, "trap_reveal");
        assert_eq!(quest, 0.0, "quest");
        assert_eq!(unit_affliction, 0.0, "unit_affliction");
        assert_eq!(unit_doomed, 0.0, "unit_doomed");
        assert_eq!(hero_affliction, 0.0, "hero_affliction");
        assert_eq!(opponent_hand_cost, 2.0, "opponent_hand_cost");
        assert!(!seen_hand_read, "seen_hand_read");
        assert_eq!(backrow_base, 1.5, "backrow_base");
        assert_eq!(backrow_per_cost, 0.8, "backrow_per_cost");
        assert!(!standing_unit_priced_once, "standing_unit_priced_once");
        assert_eq!(enemy_face_down, 2.0, "enemy_face_down");
        assert_eq!(standing_face_down, 0.0, "standing_face_down");
        assert_eq!(library_card, 0.1, "library_card");
        assert_eq!(library_comfort, 10.0, "library_comfort");
        assert_eq!(library_marks, 0.0, "library_marks");
        assert_eq!(library_created, 0.0, "library_created");
        assert_eq!(unspent_mana, 0.8, "unspent_mana");
        assert_eq!(float_discount, 0.0, "float_discount");
        assert_eq!(owed_mana, 0.0, "owed_mana");
        assert_eq!(lost_refresh, 0.0, "lost_refresh");
        assert_eq!(next_turn_mana, 0.0, "next_turn_mana");
        assert_eq!(cost_hike, 0.0, "cost_hike");
        assert_eq!(price_aura, 0.0, "price_aura");
        assert_eq!(waiting_discount, 0.0, "waiting_discount");
        assert_eq!(enemy_hand_nerf, 0.0, "enemy_hand_nerf");
        assert_eq!(random_targets, 0.0, "random_targets");
        assert_eq!(enemy_zone_lock, 0.0, "enemy_zone_lock");
        assert_eq!(enemy_lasting_lock, 0.0, "enemy_lasting_lock");
        assert_eq!(max_mana_upkeep, 0.0, "max_mana_upkeep");
        assert_eq!(deal_taken, 0.0, "deal_taken");
        assert_eq!(lasting_max_mana, 0.0, "lasting_max_mana");
        assert_eq!(infinite_mana, 0.0, "infinite_mana");
        assert_eq!(threat_per_damage, 0.4, "threat_per_damage");
        assert_eq!(lethal_threat, 150.0, "lethal_threat");
        assert_eq!(overkill_per_damage, 0.0, "overkill_per_damage");
        assert_eq!(pressure_per_damage, 0.5, "pressure_per_damage");
        assert_eq!(lethal_pressure, 20.0, "lethal_pressure");
        assert_eq!(answerable_threat, 0.3, "answerable_threat");
        assert_eq!(lethal_on_board, 20.0, "lethal_on_board");
        assert_eq!(closing_from, 10.0, "closing_from");
        assert_eq!(closing_weight, 3.0, "closing_weight");

        let KeywordWeights {
            taunt,
            divine_shield,
            lifesteal,
            poisonous,
            reborn,
            charge,
            rush,
            first_strike,
            trample,
            cleave,
            pierce,
            indestructible,
            immutable,
            stack,
            lucky,
            immune_to_spells,
            ranged,
            flying,
            cloaked,
            crater,
            flashback,
            windfury,
            frenzy,
            evasive,
            fragile,
            unlucky,
            crit,
        } = keyword;
        assert_eq!(taunt, 1.5, "taunt");
        assert_eq!(divine_shield, 2.0, "divine_shield");
        assert_eq!(lifesteal, 1.0, "lifesteal");
        assert_eq!(poisonous, 2.0, "poisonous");
        assert_eq!(reborn, 2.0, "reborn");
        assert_eq!(charge, 0.5, "charge");
        assert_eq!(rush, 0.3, "rush");
        assert_eq!(first_strike, 1.0, "first_strike");
        assert_eq!(trample, 0.5, "trample");
        assert_eq!(cleave, 1.0, "cleave");
        assert_eq!(pierce, 0.0, "pierce");
        assert_eq!(indestructible, 4.0, "indestructible");
        assert_eq!(immutable, 0.3, "immutable");
        assert_eq!(stack, 0.0, "stack");
        assert_eq!(lucky, 0.2, "lucky");
        assert_eq!(immune_to_spells, 0.0, "immune_to_spells");
        assert_eq!(ranged, 0.0, "ranged");
        assert_eq!(flying, 0.0, "flying");
        assert_eq!(cloaked, 0.0, "cloaked");
        assert_eq!(crater, 0.0, "crater");
        assert_eq!(flashback, 0.0, "flashback");
        assert_eq!(windfury, 0.0, "windfury");
        assert_eq!(frenzy, 0.0, "frenzy");
        assert_eq!(evasive, 0.0, "evasive");
        assert_eq!(fragile, 0.0, "fragile");
        assert_eq!(unlucky, 0.0, "unlucky");
        assert_eq!(crit, 0.0, "crit");

        let AiMulligan { keep_max_cost } = GREEDY_MULLIGAN;
        assert_eq!(keep_max_cost, 3, "GREEDY_MULLIGAN.keep_max_cost");
    }

    /// #6770: the shape `activation_line_def_ids` pins, and `ACTIVATION_LINE_WAIVED` with it: the face
    /// declares an Activate. One predicate for the list, the waiver and the coverage check between them.
    fn has_activate(script: &Script) -> bool {
        !script.activations.is_empty()
    }

    /// #6770: every registered catalog card, tokens included, with an Activate on both faces that is
    /// neither `listed` nor `waived`, in catalog order.
    fn unlisted_activates(listed: &[&str], waived: &[(&str, &str)]) -> Vec<&'static str> {
        jackioh_cards::register_all();
        registered_catalog()
            .keys()
            .map(String::as_str)
            .filter(|id| {
                registered_entry(id)
                    .is_some_and(|scripts| has_activate(&scripts.base) && has_activate(&scripts.radiant))
            })
            .filter(|id| !listed.contains(id) && !waived.iter().any(|(waived, _)| waived == id))
            .collect()
    }

    /// #6770: the reverse of #6258's check of `activation_line_def_ids`: every card with an Activate on
    /// both faces is listed or waived with its reason, so a new set's Activate cards are judged as they
    /// ship instead of found unplayed by a later sweep (R6340000, R6420000, R6495000 each listed one so).
    #[test]
    fn every_activate_card_is_listed_or_waived() {
        let missing = unlisted_activates(AI_SEARCH.activation_line_def_ids, ACTIVATION_LINE_WAIVED);
        assert!(
            missing.is_empty(),
            "cards with an Activate on both faces in neither AI_SEARCH.activation_line_def_ids nor \
             ACTIVATION_LINE_WAIVED: {missing:?}. List one (its own ruling and discount_lines.rs beam \
             tests, as R6495000) or waive it with the reason it is not listed"
        );
    }

    /// #6770: the coverage check fails on a card in neither list: one waiver or one listing taken out, it
    /// names exactly that card.
    #[test]
    fn activate_coverage_names_a_card_in_neither_list() {
        let (first_waived, _) = ACTIVATION_LINE_WAIVED[0];
        assert_eq!(
            unlisted_activates(AI_SEARCH.activation_line_def_ids, &ACTIVATION_LINE_WAIVED[1..]),
            [first_waived]
        );
        let (first_listed, rest_listed) = AI_SEARCH
            .activation_line_def_ids
            .split_first()
            .expect("activation_line_def_ids lists a card");
        assert_eq!(
            unlisted_activates(rest_listed, ACTIVATION_LINE_WAIVED),
            [*first_listed]
        );
    }

    /// #6770: `ACTIVATION_LINE_WAIVED` stays sorted without a duplicate, gives each card a reason, names
    /// no listed card, and names only cards with an Activate on both faces, so a card that loses its
    /// Activate takes its stale waiver with it.
    #[test]
    fn activation_line_waivers_are_sorted_reasoned_and_unlisted() {
        waivers_hold(
            "ACTIVATION_LINE_WAIVED",
            ACTIVATION_LINE_WAIVED,
            "activation_line_def_ids",
            AI_SEARCH.activation_line_def_ids,
            |id| {
                registered_entry(id)
                    .is_some_and(|scripts| has_activate(&scripts.base) && has_activate(&scripts.radiant))
            },
        );
    }

    /// #6879: a trigger on a Starship launch; one predicate for the list, its waivers and its coverage.
    fn has_launch_trigger(script: &Script) -> bool {
        script
            .triggers
            .iter()
            .any(|trigger| trigger.on.contains(&GameEventType::StarshipLaunched))
    }

    fn unlisted_launches(listed: &[&str], waived: &[(&str, &str)]) -> Vec<&'static str> {
        jackioh_cards::register_all();
        registered_catalog()
            .keys()
            .map(String::as_str)
            .filter(|id| {
                registered_entry(id).is_some_and(|scripts| {
                    has_launch_trigger(&scripts.base) && has_launch_trigger(&scripts.radiant)
                })
            })
            .filter(|id| !listed.contains(id) && !waived.iter().any(|(waived, _)| waived == id))
            .collect()
    }

    /// #6879: a new launch card is judged as it ships, not when a later sweep flags it.
    #[test]
    fn every_launch_card_is_listed_or_waived() {
        let missing = unlisted_launches(AI_SEARCH.launch_death_def_ids, LAUNCH_DEATH_WAIVED);
        assert!(
            missing.is_empty(),
            "cards with a starshipLaunched trigger on both faces in neither \
             AI_SEARCH.launch_death_def_ids nor LAUNCH_DEATH_WAIVED: {missing:?}. List one (its own \
             ruling and a re-screen, as R5678001) or waive it with the reason it is not listed"
        );
    }

    #[test]
    fn launch_coverage_names_a_card_in_neither_list() {
        let (first_waived, _) = LAUNCH_DEATH_WAIVED[0];
        assert_eq!(
            unlisted_launches(AI_SEARCH.launch_death_def_ids, &LAUNCH_DEATH_WAIVED[1..]),
            [first_waived]
        );
        let (first_listed, rest_listed) = AI_SEARCH
            .launch_death_def_ids
            .split_first()
            .expect("launch_death_def_ids lists a card");
        assert_eq!(
            unlisted_launches(rest_listed, LAUNCH_DEATH_WAIVED),
            [*first_listed]
        );
    }

    /// #6879: a card that loses its launch trigger takes its stale waiver with it.
    #[test]
    fn launch_death_waivers_are_sorted_reasoned_and_unlisted() {
        waivers_hold(
            "LAUNCH_DEATH_WAIVED",
            LAUNCH_DEATH_WAIVED,
            "launch_death_def_ids",
            AI_SEARCH.launch_death_def_ids,
            |id| {
                registered_entry(id).is_some_and(|scripts| {
                    has_launch_trigger(&scripts.base) && has_launch_trigger(&scripts.radiant)
                })
            },
        );
    }

    /// #6880: the shape `turn_scorer_def_ids` pins, and `TURN_SCORER_WAIVED` with it: the face declares a
    /// Start of turn. One predicate for the list, the waiver and the coverage check between them.
    fn has_start_of_turn(script: &Script) -> bool {
        script.start_of_turn.is_some()
    }

    /// #6880: every registered catalog card, tokens included, with a Start of turn on both faces that is
    /// neither `listed` nor `waived`, in catalog order.
    fn unlisted_start_of_turns(listed: &[&str], waived: &[(&str, &str)]) -> Vec<&'static str> {
        jackioh_cards::register_all();
        registered_catalog()
            .keys()
            .map(String::as_str)
            .filter(|id| {
                registered_entry(id).is_some_and(|scripts| {
                    has_start_of_turn(&scripts.base) && has_start_of_turn(&scripts.radiant)
                })
            })
            .filter(|id| !listed.contains(id) && !waived.iter().any(|(waived, _)| waived == id))
            .collect()
    }

    /// #6880: the reverse of #6258's check of `turn_scorer_def_ids`: every card with a Start of turn on
    /// both faces is listed or waived with its reason, so a card whose turn start ranks every shipped card
    /// is named as it ships instead of under-budgeted silently (it is still played, so no sweep flags it).
    #[test]
    fn every_turn_scorer_card_is_listed_or_waived() {
        let missing = unlisted_start_of_turns(AI_SEARCH.turn_scorer_def_ids, TURN_SCORER_WAIVED);
        assert!(
            missing.is_empty(),
            "cards with a Start of turn on both faces in neither AI_SEARCH.turn_scorer_def_ids nor \
             TURN_SCORER_WAIVED: {missing:?}. List one whose Start of turn ranks every shipped card (its own \
             ruling, as R5679000) or waive it with the reason it needs no surcharge"
        );
    }

    /// #6880: the coverage check fails on a card in neither list: one waiver or one listing taken out, it
    /// names exactly that card.
    #[test]
    fn turn_scorer_coverage_names_a_card_in_neither_list() {
        let (first_waived, _) = TURN_SCORER_WAIVED
            .first()
            .expect("TURN_SCORER_WAIVED waives a card");
        assert_eq!(
            unlisted_start_of_turns(AI_SEARCH.turn_scorer_def_ids, &TURN_SCORER_WAIVED[1..]),
            [*first_waived]
        );
        let (first_listed, rest_listed) = AI_SEARCH
            .turn_scorer_def_ids
            .split_first()
            .expect("turn_scorer_def_ids lists a card");
        assert_eq!(
            unlisted_start_of_turns(rest_listed, TURN_SCORER_WAIVED),
            [*first_listed]
        );
    }

    /// #6880: `TURN_SCORER_WAIVED` stays sorted without a duplicate, gives each card a reason, names no
    /// listed card, and names only cards with a Start of turn on both faces, so a card that loses its
    /// Start of turn takes its stale waiver with it.
    #[test]
    fn turn_scorer_waivers_are_sorted_reasoned_and_unlisted() {
        waivers_hold(
            "TURN_SCORER_WAIVED",
            TURN_SCORER_WAIVED,
            "turn_scorer_def_ids",
            AI_SEARCH.turn_scorer_def_ids,
            |id| {
                registered_entry(id).is_some_and(|scripts| {
                    has_start_of_turn(&scripts.base) && has_start_of_turn(&scripts.radiant)
                })
            },
        );
    }

    /// #6932: the shape `AI_PLAGUE_BOMBS` and `PLAGUE_BOMB_WAIVED` pin.
    fn has_start_of_opponent_turn(script: &Script) -> bool {
        script.start_of_opponent_turn.is_some()
    }

    /// #6932: the catalog's cards, tokens included, of that shape on both faces in neither list.
    fn unlisted_plague_bombs(listed: &[&str], waived: &[(&str, &str)]) -> Vec<&'static str> {
        jackioh_cards::register_all();
        registered_catalog()
            .keys()
            .map(String::as_str)
            .filter(|id| {
                registered_entry(id).is_some_and(|scripts| {
                    has_start_of_opponent_turn(&scripts.base) && has_start_of_opponent_turn(&scripts.radiant)
                })
            })
            .filter(|id| !listed.contains(id) && !waived.iter().any(|(waived, _)| waived == id))
            .collect()
    }

    #[test]
    fn every_plague_bomb_card_is_listed_or_waived() {
        let missing = unlisted_plague_bombs(AI_PLAGUE_BOMBS, PLAGUE_BOMB_WAIVED);
        assert!(
            missing.is_empty(),
            "cards with a start of the opponent's turn on both faces in neither AI_PLAGUE_BOMBS nor \
             PLAGUE_BOMB_WAIVED: {missing:?}. List one whose start of the opponent's turn destroys every \
             Plague-Countered permanent (its own ruling, as R4154402) or waive it with the reason it does not"
        );
    }

    /// #6932: a waiver or listing dropped names exactly it; a listing moved to a waiver names none.
    #[test]
    fn plague_bomb_coverage_names_a_card_in_neither_list() {
        if let Some(((first_waived, _), rest_waived)) = PLAGUE_BOMB_WAIVED.split_first() {
            assert_eq!(
                unlisted_plague_bombs(AI_PLAGUE_BOMBS, rest_waived),
                [*first_waived]
            );
        }
        let (first_listed, rest_listed) = AI_PLAGUE_BOMBS
            .split_first()
            .expect("AI_PLAGUE_BOMBS lists a card");
        assert_eq!(
            unlisted_plague_bombs(rest_listed, PLAGUE_BOMB_WAIVED),
            [*first_listed]
        );
        let moved = [(*first_listed, "a made-up waiver")];
        assert_eq!(unlisted_plague_bombs(rest_listed, &moved), Vec::<&str>::new());
    }

    #[test]
    fn plague_bomb_waivers_are_sorted_reasoned_and_unlisted() {
        waivers_hold(
            "PLAGUE_BOMB_WAIVED",
            PLAGUE_BOMB_WAIVED,
            "AI_PLAGUE_BOMBS",
            AI_PLAGUE_BOMBS,
            |id| {
                registered_entry(id).is_some_and(|scripts| {
                    has_start_of_opponent_turn(&scripts.base) && has_start_of_opponent_turn(&scripts.radiant)
                })
            },
        );
    }

    /// #7155: a face's text, lowercased, as clauses of words, cut at full stops, line ends, commas,
    /// semicolons and colons.
    fn clauses(text: &str) -> Vec<Vec<String>> {
        let mut clauses = Vec::new();
        for sentence in text.to_lowercase().split(['.', '\n']) {
            let mut clause = Vec::new();
            for word in sentence.split_whitespace() {
                clause.push(word.to_owned());
                if word.ends_with([',', ';', ':']) {
                    clauses.push(std::mem::take(&mut clause));
                }
            }
            if !clause.is_empty() {
                clauses.push(clause);
            }
        }
        clauses
    }

    /// #7155's review: a face's text with every `{name|singular|plural}` placeholder as its singular, then as
    /// its plural; a `{name}` stays as written.
    fn printed(text: &str) -> [String; 2] {
        let mut forms = [String::new(), String::new()];
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('{') {
            let Some((inner, after)) = after.split_once('}') else {
                break;
            };
            let alternatives: Vec<&str> = inner.split('|').collect();
            for (form, alternative) in forms.iter_mut().zip([1, 2]) {
                form.push_str(before);
                match alternatives[..] {
                    [_, _, _] => form.push_str(alternatives[alternative]),
                    _ => {
                        form.push('{');
                        form.push_str(inner);
                        form.push('}');
                    }
                }
            }
            rest = after;
        }
        for form in &mut forms {
            form.push_str(rest);
        }
        forms
    }

    /// #7155: a word without the punctuation and braces around it.
    fn word(raw: &str) -> &str {
        raw.trim_matches(|c: char| ",;:\"(){}".contains(c))
    }

    /// #7155: whether either face of `id` holds a clause `holds` reads, as the lists are read on either face.
    fn either_face_reads(id: &str, holds: fn(&[String]) -> bool) -> bool {
        find_def(None, id).is_some_and(|def| a_face_reads(def, holds))
    }

    /// #7155: whether `def`'s base or Radiant face holds a clause `holds` reads.
    fn a_face_reads(def: &CardDef, holds: fn(&[String]) -> bool) -> bool {
        [&def.base, &def.radiant].iter().any(|face| {
            printed(&face.text)
                .iter()
                .any(|form| clauses(form).iter().any(|clause| holds(clause)))
        })
    }

    /// #7155: the catalog's cards of `type_` (any for `None`) with a face `holds` reads, in neither list.
    fn unlisted_readings(
        type_: Option<CardType>,
        holds: fn(&[String]) -> bool,
        listed: &[&str],
        waived: &[(&str, &str)],
    ) -> Vec<&'static str> {
        jackioh_cards::register_all();
        registered_catalog()
            .iter()
            .filter(|(_, def)| type_.is_none_or(|type_| def.type_ == type_) && a_face_reads(def, holds))
            .map(|(id, _)| id.as_str())
            .filter(|id| !listed.contains(id) && !waived.iter().any(|(waived, _)| waived == id))
            .collect()
    }

    /// #7155: a waiver table is sorted with no duplicate, reasoned, unlisted, and each of its shape.
    fn waivers_hold(
        name: &str,
        waived: &[(&str, &str)],
        list: &str,
        listed: &[&str],
        shaped: impl Fn(&str) -> bool,
    ) {
        jackioh_cards::register_all();
        for (id, reason) in waived {
            assert!(!reason.trim().is_empty(), "{name} waives {id} without a reason");
            assert!(!listed.contains(id), "{name} waives {id}, which {list} lists");
            assert!(shaped(id), "{name} waives {id}, which is not of its shape");
        }
        for pair in waived.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "{name} lists {} before {}: not sorted or duplicated",
                pair[0].0,
                pair[1].0
            );
        }
    }

    /// #7155: each waiver or listing taken out alone is named; a listing moved into the waivers is not.
    fn coverage_names_each(
        listed: &[&str],
        waived: &[(&str, &str)],
        unlisted: impl Fn(&[&str], &[(&str, &str)]) -> Vec<&'static str>,
    ) {
        assert!(!listed.is_empty(), "the list lists a card");
        for at in 0..waived.len() {
            let rest: Vec<(&str, &str)> = [&waived[..at], &waived[at + 1..]].concat();
            assert_eq!(
                unlisted(listed, &rest),
                [waived[at].0],
                "{} dropped",
                waived[at].0
            );
        }
        for at in 0..listed.len() {
            let rest: Vec<&str> = [&listed[..at], &listed[at + 1..]].concat();
            assert_eq!(unlisted(&rest, waived), [listed[at]], "{} dropped", listed[at]);
            let moved: Vec<(&str, &str)> = [waived, &[(listed[at], "a made-up waiver")]].concat();
            assert_eq!(
                unlisted(&rest, &moved),
                Vec::<&str>::new(),
                "{} moved to a waiver",
                listed[at]
            );
        }
    }

    /// #7155: the shape of `discount_def_ids` and `DISCOUNT_WAIVED`: a cost word followed by "less", "to" or
    /// a "(N)" not followed by "more" or "or", or "reduce(s)" before a cost. Left out: the card's own price
    /// (no subject, or "this"), and the opponent's ("opponent" or "enemy" in the subject before any relative
    /// word). Both of R5224002's arms count. No verb list (#5654's review). R8152000: or a cost word the clause
    /// later says "count(s) as" of (FvH #92's binary digits: never above n for n ≥ 1, R5237011).
    fn cheapens(clause: &[String]) -> bool {
        const OPPONENT: [&str; 5] = ["opponent", "opponent's", "enemy", "enemies", "enemy's"];
        const RELATIVE: [&str; 4] = ["that", "which", "who", "whose"];
        let words: Vec<&str> = clause.iter().map(|raw| word(raw)).collect();
        let theirs = |subject: &[&str]| {
            subject
                .iter()
                .take_while(|word| !RELATIVE.contains(word))
                .any(|word| OPPONENT.contains(word))
        };
        for (at, &cost) in words.iter().enumerate() {
            if matches!(cost, "cost" | "costs") {
                let next = clause.get(at + 1).map_or("", String::as_str);
                let after = words.get(at + 2).copied().unwrap_or("");
                let counted = words[at + 1..]
                    .windows(2)
                    .any(|pair| matches!(pair[0], "count" | "counts") && pair[1] == "as");
                let priced = counted
                    || if next.starts_with('(') {
                        !matches!(after, "more" | "or")
                    } else {
                        matches!(word(next), "less" | "to")
                    };
                let subject = &words[..at];
                if priced && subject.first().is_some_and(|first| *first != "this") && !theirs(subject) {
                    return true;
                }
            }
            if matches!(cost, "reduce" | "reduces") {
                let object = &words[at + 1..];
                let of_cost = object.iter().any(|word| matches!(*word, "cost" | "costs"));
                if of_cost && object != ["cost"] && !theirs(object) {
                    return true;
                }
            }
        }
        false
    }

    #[test]
    fn every_discount_card_is_listed_or_waived() {
        let missing = unlisted_readings(None, cheapens, AI_SEARCH.discount_def_ids, DISCOUNT_WAIVED);
        assert!(
            missing.is_empty(),
            "cards whose text prices cards the seat holds or gets in neither AI_SEARCH.discount_def_ids nor \
             DISCOUNT_WAIVED: {missing:?}. List one whose play leaves a held card cheaper or hands one below \
             its printed cost (its own ruling and discount_lines.rs beam tests, as R7036000) or waive it with \
             its reason"
        );
        for id in AI_SEARCH.discount_def_ids {
            assert!(
                either_face_reads(id, cheapens),
                "discount_def_ids lists {id}, which prices no card"
            );
        }
    }

    #[test]
    fn discount_coverage_names_a_card_in_neither_list() {
        coverage_names_each(AI_SEARCH.discount_def_ids, DISCOUNT_WAIVED, |listed, waived| {
            unlisted_readings(None, cheapens, listed, waived)
        });
    }

    #[test]
    fn discount_waivers_are_sorted_reasoned_and_unlisted() {
        waivers_hold(
            "DISCOUNT_WAIVED",
            DISCOUNT_WAIVED,
            "discount_def_ids",
            AI_SEARCH.discount_def_ids,
            |id| either_face_reads(id, cheapens),
        );
    }

    /// #7155: the shape of `clear_def_ids` and `CLEAR_WAIVED`: "all", "every", "each" or "random" governing a
    /// Unit, enemy, permanent or card, not the seat's own ("your", "friendly") nor in a zone its phrase names
    /// (hand, deck, graveyard, exile). The object is read, not the verb (#5654's review).
    fn clears(clause: &[String]) -> bool {
        const QUANTIFIERS: [&str; 4] = ["all", "every", "each", "random"];
        const BOARD_NOUNS: [&str; 8] = [
            "unit",
            "units",
            "enemy",
            "enemies",
            "permanent",
            "permanents",
            "card",
            "cards",
        ];
        const OWN: [&str; 2] = ["your", "friendly"];
        const ZONES: [&str; 7] = [
            "hand",
            "hands",
            "deck",
            "decks",
            "graveyard",
            "graveyards",
            "exile",
        ];
        const ZONE_PREPOSITIONS: [&str; 3] = ["in", "from", "to"];
        let words: Vec<&str> = clause.iter().map(|raw| word(raw)).collect();
        for (at, quantifier) in words.iter().enumerate() {
            if !QUANTIFIERS.contains(quantifier) {
                continue;
            }
            let Some(noun) = (at + 1..words.len()).find(|&noun| BOARD_NOUNS.contains(&words[noun])) else {
                continue;
            };
            if words[at.saturating_sub(1)..noun]
                .iter()
                .any(|word| OWN.contains(word))
            {
                continue;
            }
            let phrase_end = (noun + 1..words.len())
                .find(|&next| matches!(words[next], "and" | "or") || QUANTIFIERS.contains(&words[next]))
                .unwrap_or(words.len());
            let zoned = (noun + 1..phrase_end).any(|preposition| {
                ZONE_PREPOSITIONS.contains(&words[preposition])
                    && words[preposition + 1..(preposition + 4).min(phrase_end)]
                        .iter()
                        .any(|word| ZONES.contains(word))
            });
            let a_held_card = matches!(words[noun], "card" | "cards")
                && words[..at]
                    .iter()
                    .any(|word| *word != "exile" && ZONES.contains(word));
            if !zoned && !a_held_card {
                return true;
            }
        }
        false
    }

    #[test]
    fn every_clear_card_is_listed_or_waived() {
        let missing = unlisted_readings(
            Some(CardType::Spell),
            clears,
            AI_SEARCH.clear_def_ids,
            CLEAR_WAIVED,
        );
        assert!(
            missing.is_empty(),
            "Spells whose text reaches all, every, each or random Units, enemies, permanents or cards on the \
             board in neither AI_SEARCH.clear_def_ids nor CLEAR_WAIVED: {missing:?}. List one the beam cuts \
             before what its clear buys shows (its own ruling and dark_skies.rs beam tests, as R5858000) or \
             waive it with its reason"
        );
        for id in AI_SEARCH.clear_def_ids {
            assert!(
                listed("clear_def_ids", id).type_ == CardType::Spell && either_face_reads(id, clears),
                "clear_def_ids lists {id}, which clears no board"
            );
        }
    }

    #[test]
    fn clear_coverage_names_a_card_in_neither_list() {
        coverage_names_each(AI_SEARCH.clear_def_ids, CLEAR_WAIVED, |listed, waived| {
            unlisted_readings(Some(CardType::Spell), clears, listed, waived)
        });
    }

    #[test]
    fn clear_waivers_are_sorted_reasoned_and_unlisted() {
        waivers_hold(
            "CLEAR_WAIVED",
            CLEAR_WAIVED,
            "clear_def_ids",
            AI_SEARCH.clear_def_ids,
            |id| listed("CLEAR_WAIVED", id).type_ == CardType::Spell && either_face_reads(id, clears),
        );
    }

    /// #7155's review: S #4.1 Farewell's zone names a later noun.
    #[test]
    fn clears_scopes_a_zone_to_its_own_noun() {
        let reads = |text: &str| clauses(text).iter().any(|clause| clears(clause));
        assert!(reads("Exile all permanents and every card in both graveyards."));
        assert!(!reads("Exile every card in both graveyards."));
        assert!(!reads("Shuffle all Units in your hand into your deck."));
    }

    /// #7155's review: Meditative #8's clear is inside a placeholder.
    #[test]
    fn clears_reads_a_placeholder_as_it_prints() {
        let reads = |text: &str| {
            printed(text)
                .iter()
                .any(|form| clauses(form).iter().any(|clause| clears(clause)))
        };
        assert!(reads(
            "Ascent 4: Exile {exiles|random enemy permanent|random enemy permanents}."
        ));
        assert!(!reads("Add {cards|random KY card|random KY cards} to your hand."));
        assert_eq!(
            printed("Deal {damage} damage to {n|a random Unit|all Units}."),
            [
                "Deal {damage} damage to a random Unit.".to_owned(),
                "Deal {damage} damage to all Units.".to_owned()
            ]
        );
    }

    /// #7155: the shape of `expensive_def_ids` and `EXPENSIVE_WAIVED`: "perfect", the word §8 prints for what
    /// the §10.7 scorer picks. Blind spot: S #147.2, which the turn-scorer hold carries.
    fn perfect(clause: &[String]) -> bool {
        clause.iter().any(|raw| word(raw) == "perfect")
    }

    #[test]
    fn every_expensive_card_is_listed_or_waived() {
        let missing = unlisted_readings(None, perfect, AI_SEARCH.expensive_def_ids, EXPENSIVE_WAIVED);
        assert!(
            missing.is_empty(),
            "cards whose text says \"perfect\" in neither AI_SEARCH.expensive_def_ids nor EXPENSIVE_WAIVED: \
             {missing:?}. List one whose resolution ranks every shipped card (its own ruling, as R29's \
             Zephrys faces) or waive it with the reason it ranks none"
        );
        for id in AI_SEARCH.expensive_def_ids {
            assert!(
                either_face_reads(id, perfect),
                "expensive_def_ids lists {id}, whose text says no \"perfect\""
            );
        }
    }

    /// R8417000: a playable-first charge is paid only on top of a ranking's.
    #[test]
    fn every_playable_first_card_is_an_expensive_card() {
        for id in AI_SEARCH.playable_first_def_ids {
            assert!(
                AI_SEARCH.expensive_def_ids.contains(id),
                "playable_first_def_ids lists {id}, which expensive_def_ids does not"
            );
        }
    }

    #[test]
    fn expensive_coverage_names_a_card_in_neither_list() {
        coverage_names_each(AI_SEARCH.expensive_def_ids, EXPENSIVE_WAIVED, |listed, waived| {
            unlisted_readings(None, perfect, listed, waived)
        });
    }

    #[test]
    fn expensive_waivers_are_sorted_reasoned_and_unlisted() {
        waivers_hold(
            "EXPENSIVE_WAIVED",
            EXPENSIVE_WAIVED,
            "expensive_def_ids",
            AI_SEARCH.expensive_def_ids,
            |id| either_face_reads(id, perfect),
        );
    }

    /// #7155: the shape of `ai_turn_trap_ids` and `ATTACK_TRAP_WAIVED`: a Trap or Field Trap with a trigger on
    /// `GameEventType::AttackDeclared`.
    fn answers_attacks(id: &str) -> bool {
        let backrow =
            find_def(None, id).is_some_and(|def| matches!(def.type_, CardType::Trap | CardType::FieldTrap));
        backrow
            && registered_entry(id).is_some_and(|scripts| {
                [&scripts.base, &scripts.radiant].iter().any(|script| {
                    script
                        .triggers
                        .iter()
                        .any(|trigger| trigger.on.contains(&GameEventType::AttackDeclared))
                })
            })
    }

    /// #7155: the catalog's attack-answering Traps in neither list.
    fn unlisted_attack_traps(listed: &[&str], waived: &[(&str, &str)]) -> Vec<&'static str> {
        jackioh_cards::register_all();
        registered_catalog()
            .keys()
            .map(String::as_str)
            .filter(|id| answers_attacks(id))
            .filter(|id| !listed.contains(id) && !waived.iter().any(|(waived, _)| waived == id))
            .collect()
    }

    #[test]
    fn every_attack_trap_card_is_listed_or_waived() {
        let missing = unlisted_attack_traps(AI_SEARCH.ai_turn_trap_ids, ATTACK_TRAP_WAIVED);
        assert!(
            missing.is_empty(),
            "Traps answering an attack in neither AI_SEARCH.ai_turn_trap_ids nor ATTACK_TRAP_WAIVED: \
             {missing:?}. List one whose answer plays out a turn inside the attack's reduce (its own ruling, \
             as R4809001) or waive it with the reason it does not"
        );
        for id in AI_SEARCH.ai_turn_trap_ids {
            listed("ai_turn_trap_ids", id);
            assert!(
                answers_attacks(id),
                "ai_turn_trap_ids lists {id}, which answers no attack"
            );
        }
    }

    #[test]
    fn attack_trap_coverage_names_a_card_in_neither_list() {
        coverage_names_each(
            AI_SEARCH.ai_turn_trap_ids,
            ATTACK_TRAP_WAIVED,
            unlisted_attack_traps,
        );
    }

    #[test]
    fn attack_trap_waivers_are_sorted_reasoned_and_unlisted() {
        waivers_hold(
            "ATTACK_TRAP_WAIVED",
            ATTACK_TRAP_WAIVED,
            "ai_turn_trap_ids",
            AI_SEARCH.ai_turn_trap_ids,
            answers_attacks,
        );
    }

    /// #7209: a text's lowercased sentences as printed words, so a list crosses the commas `clauses` cuts at.
    fn sentences(text: &str) -> Vec<Vec<String>> {
        text.to_lowercase()
            .split(['.', '\n'])
            .map(|sentence| sentence.split_whitespace().map(str::to_owned).collect::<Vec<_>>())
            .filter(|sentence| !sentence.is_empty())
            .collect()
    }

    /// #7209: the items a verb governs: cut at commas and "and", up to a semicolon or colon.
    fn object_items(words: &[String]) -> Vec<Vec<&str>> {
        let mut items = vec![Vec::new()];
        for raw in words {
            match word(raw) {
                "and" => items.push(Vec::new()),
                "" => {}
                bare => {
                    if let Some(item) = items.last_mut() {
                        item.push(bare);
                    }
                }
            }
            if raw.ends_with(',') {
                items.push(Vec::new());
            }
            if raw.ends_with([';', ':']) {
                break;
            }
        }
        items.retain(|item| !item.is_empty());
        items
    }

    /// #7209: whether an item is a whole deck, or a bare "deck" once an earlier item is `owned` ("your hand,
    /// deck and board"); not a part ("all cards in your deck that cost (2) or less").
    fn whole_deck_item(item: &[&str], owned: bool) -> bool {
        let item = match item {
            ["every", "card", "in", rest @ ..] | ["all", "cards", "in", rest @ ..] => rest,
            _ => item,
        };
        matches!(
            item,
            ["your", "deck"] | ["your", "whole" | "entire", "deck"] | ["both", "decks"]
        ) || (owned && matches!(item, ["deck" | "decks"]))
    }

    /// #7209: whether an item names whose zone it is.
    fn owned_item(item: &[&str]) -> bool {
        let item = match item {
            ["every", "card", "in", rest @ ..] | ["all", "cards", "in", rest @ ..] => rest,
            _ => item,
        };
        matches!(item, ["your" | "both", ..])
    }

    /// #7209: whether one of `verbs` governs a whole deck, not a deck named otherwise ("Swap decks").
    fn empties_a_deck_by(sentence: &[String], verbs: &[&str]) -> bool {
        (0..sentence.len()).any(|at| {
            verbs.contains(&word(&sentence[at]))
                && object_items(&sentence[at + 1..])
                    .iter()
                    .scan(false, |owned, item| {
                        let whole = whole_deck_item(item, *owned);
                        *owned |= owned_item(item);
                        Some(whole)
                    })
                    .any(|whole| whole)
        })
    }

    /// #7209: the verbs that empty a deck without drawing it.
    const UNDRAWN_EMPTYING: [&str; 6] = ["exile", "exiles", "discard", "discards", "destroy", "destroys"];

    /// #7209: whether a sentence draws, exiles, discards or destroys a whole deck.
    fn empties_whole_deck(sentence: &[String]) -> bool {
        empties_a_deck_by(sentence, &["draw", "draws"]) || empties_a_deck_by(sentence, &UNDRAWN_EMPTYING)
    }

    /// #7209: whether a sentence exiles, discards or destroys a whole deck, which a refill puts back.
    fn empties_whole_deck_undrawn(sentence: &[String]) -> bool {
        empties_a_deck_by(sentence, &UNDRAWN_EMPTYING)
    }

    /// #7209: whether `text` holds a sentence `holds` reads.
    fn text_reads(text: &str, holds: fn(&[String]) -> bool) -> bool {
        printed(text)
            .iter()
            .any(|form| sentences(form).iter().any(|sentence| holds(sentence)))
    }

    /// #7209: whether either face of `id` does.
    fn either_face_says(id: &str, holds: fn(&[String]) -> bool) -> bool {
        find_def(None, id).is_some_and(|def| {
            [&def.base, &def.radiant]
                .iter()
                .any(|face| text_reads(&face.text, holds))
        })
    }

    /// #7209: `LAST_RESORT_WAIVED`'s shape, on any card type. Blind spot: another verb, or a deck worded as a
    /// part ("every card from your deck").
    fn last_resort_shape(id: &str) -> bool {
        either_face_says(id, empties_whole_deck)
    }

    /// #7209: `LAST_RESORT_REFILLED_WAIVED`'s shape.
    fn refilled_shape(id: &str) -> bool {
        AI_LAST_RESORT.contains(&id) && either_face_says(id, empties_whole_deck_undrawn)
    }

    /// #7209: whether a start-of-turn sentence Tributes, destroys or exiles "this"; by sentence, as `clauses`
    /// cuts "Start of turn:" from what it does.
    fn tributes_itself_at_start(text: &str) -> bool {
        printed(text).iter().any(|form| {
            form.to_lowercase().split(['.', '\n']).any(|sentence| {
                let words: Vec<&str> = sentence.split_whitespace().map(word).collect();
                let at_start = sentence.contains("start of turn") || sentence.contains("start of your turn");
                at_start
                    && words.windows(2).any(|pair| {
                        matches!(
                            pair[0],
                            "tribute" | "tributes" | "destroy" | "destroys" | "exile" | "exiles"
                        ) && pair[1] == "this"
                    })
            })
        })
    }

    /// #7209: `HELD_WHILE_DOOMED_WAIVED`'s shape, either half alone (glow R195), so a self-Tributing card
    /// with no glow to hold it by still shows. Blind spot: a self-Tribute worded otherwise with no glow.
    fn doomed_shape(id: &str) -> bool {
        let scripted = registered_entry(id).is_some_and(|scripts| {
            [&scripts.base, &scripts.radiant]
                .iter()
                .any(|script| script.condition_met.is_some() && script.start_of_turn.is_some())
        });
        scripted
            || find_def(None, id).is_some_and(|def| {
                [&def.base, &def.radiant]
                    .iter()
                    .any(|face| tributes_itself_at_start(&face.text))
            })
    }

    /// #7209: whether a face alone neither attacks nor draws an attack (R5691021's premise; §1.1: Defense
    /// Position's Taunt draws one). Blind spot: a lock worded otherwise.
    fn unsupported_face(def: &CardDef, face: &CardFace) -> bool {
        let keyed = |kind: KeywordKind| face.keywords.iter().any(|keyword| keyword.kind() == kind);
        let text = face.text.to_lowercase();
        face.type_.unwrap_or(def.type_) == CardType::Unit
            && (keyed(KeywordKind::CantAttack) || text.contains("summoning sick until"))
            && (keyed(KeywordKind::CantDefend)
                || keyed(KeywordKind::Evasive)
                || keyed(KeywordKind::Wide)
                || text.contains("always in attack position"))
            && !keyed(KeywordKind::Taunt)
    }

    /// #7209: `HELD_UNSUPPORTED_WAIVED`'s shape.
    fn unsupported_shape(id: &str) -> bool {
        find_def(None, id).is_some_and(|def| {
            [&def.base, &def.radiant]
                .iter()
                .any(|face| unsupported_face(def, face))
        })
    }

    /// #7209: the catalog's cards, tokens included, `shaped` reads, in neither list.
    fn unlisted_shapes(
        shaped: fn(&str) -> bool,
        listed: &[&str],
        waived: &[(&str, &str)],
    ) -> Vec<&'static str> {
        jackioh_cards::register_all();
        registered_catalog()
            .keys()
            .map(String::as_str)
            .filter(|id| shaped(id))
            .filter(|id| !listed.contains(id) && !waived.iter().any(|(waived, _)| waived == id))
            .collect()
    }

    /// #7209: the `AI_LAST_RESORT` cards of the refilled shape in neither refilled list.
    fn unlisted_refilled(listed: &[&str], waived: &[(&str, &str)]) -> Vec<&'static str> {
        AI_LAST_RESORT
            .iter()
            .copied()
            .filter(|id| refilled_shape(id))
            .filter(|id| !listed.contains(id) && !waived.iter().any(|(waived, _)| waived == id))
            .collect()
    }

    #[test]
    fn every_last_resort_card_is_listed_or_waived() {
        let missing = unlisted_shapes(last_resort_shape, AI_LAST_RESORT, LAST_RESORT_WAIVED);
        assert!(
            missing.is_empty(),
            "cards that draw, exile, discard or destroy a whole deck in neither AI_LAST_RESORT nor \
             LAST_RESORT_WAIVED: {missing:?}. List one the search prices far above its cost (its own ruling, \
             as R4783040) or waive it with the reason the hold's premise fails for it"
        );
        for id in AI_LAST_RESORT {
            listed("AI_LAST_RESORT", id);
            assert!(
                last_resort_shape(id),
                "AI_LAST_RESORT lists {id}, which empties no whole deck"
            );
        }
    }

    #[test]
    fn last_resort_coverage_names_a_card_in_neither_list() {
        coverage_names_each(AI_LAST_RESORT, LAST_RESORT_WAIVED, |listed, waived| {
            unlisted_shapes(last_resort_shape, listed, waived)
        });
    }

    #[test]
    fn last_resort_waivers_are_sorted_reasoned_and_unlisted() {
        waivers_hold(
            "LAST_RESORT_WAIVED",
            LAST_RESORT_WAIVED,
            "AI_LAST_RESORT",
            AI_LAST_RESORT,
            last_resort_shape,
        );
    }

    #[test]
    fn every_refilled_last_resort_is_listed_or_waived() {
        let missing = unlisted_refilled(AI_LAST_RESORT_REFILLED, LAST_RESORT_REFILLED_WAIVED);
        assert!(
            missing.is_empty(),
            "AI_LAST_RESORT cards that exile, discard or destroy a whole deck in neither \
             AI_LAST_RESORT_REFILLED nor LAST_RESORT_REFILLED_WAIVED: {missing:?}. List one a refill frees \
             (its own ruling, as R4783040) or waive it with the reason it does not"
        );
        for id in AI_LAST_RESORT_REFILLED {
            assert!(
                refilled_shape(id),
                "AI_LAST_RESORT_REFILLED lists {id}, which empties no deck undrawn"
            );
        }
    }

    #[test]
    fn refilled_coverage_names_a_card_in_neither_list() {
        coverage_names_each(
            AI_LAST_RESORT_REFILLED,
            LAST_RESORT_REFILLED_WAIVED,
            unlisted_refilled,
        );
    }

    #[test]
    fn refilled_waivers_are_sorted_reasoned_and_unlisted() {
        waivers_hold(
            "LAST_RESORT_REFILLED_WAIVED",
            LAST_RESORT_REFILLED_WAIVED,
            "AI_LAST_RESORT_REFILLED",
            AI_LAST_RESORT_REFILLED,
            refilled_shape,
        );
    }

    /// #7209: S #4's last line and C+ #73's swap name a deck without emptying it; core-042 exiles a part. The
    /// review: S+ #80's and S #4.1's lists cross commas to their deck.
    #[test]
    fn last_resort_reads_the_whole_deck_not_a_part() {
        let reads = |text: &str| text_reads(text, empties_whole_deck);
        assert!(reads(
            "Exile your hand, deck, graveyard and board, Dormant cards included."
        ));
        assert!(reads(
            "Exile all permanents and every card in both graveyards, both hands and both decks."
        ));
        assert!(reads("Exile every card in your deck."));
        assert!(!reads("Exile a Unit, then shuffle it into your deck."));
        assert!(!reads("Exile your hand, then draw a card."));
        assert!(!reads("Discard a card: your deck costs (1) less."));
        assert!(reads(
            "Tradable\nDraw your deck. Give all cards in your hand Flashback."
        ));
        assert!(reads("Exile your deck and every permanent."));
        assert!(reads("Cry: Discard your hand and exile your deck."));
        assert!(reads("Cry: Discard your hand and your deck."));
        assert!(reads("Discard your hand and deck."));
        assert!(reads("Draw your whole deck and gain 4 mana."));
        assert!(reads("Destroy your entire deck."));
        assert!(reads("Exile both decks."));
        assert!(!reads("Draw a card from your deck."));
        assert!(!reads("Exile the top card of your deck."));
        assert!(!reads("Shuffle a Coin into your deck."));
        assert!(!reads("Exile all cards in your deck that cost (2) or less."));
        assert!(!reads("If your deck is empty, win the game."));
        assert!(!reads(
            "Aura: Every card in your deck and graveyard has Flashback."
        ));
        assert!(!reads("Swap decks with your opponent."));
        assert!(!reads("Replace your deck with random Legendaries."));
        assert!(!reads("Discard your hand."));
        let undrawn = |text: &str| text_reads(text, empties_whole_deck_undrawn);
        assert!(undrawn("Exile your deck and every permanent."));
        assert!(undrawn("Exile your hand, deck, graveyard and board."));
        assert!(!undrawn("Draw your deck."));
    }

    #[test]
    fn every_doomed_card_is_listed_or_waived() {
        let missing = unlisted_shapes(doomed_shape, AI_HELD_WHILE_DOOMED, HELD_WHILE_DOOMED_WAIVED);
        assert!(
            missing.is_empty(),
            "cards with a field glow and a start-of-turn hook on one face, or a printed start-of-turn \
             self-Tribute, in neither AI_HELD_WHILE_DOOMED nor HELD_WHILE_DOOMED_WAIVED: {missing:?}. List \
             one whose glow says it is gone at its next start of turn (its own ruling, as R5691020) or waive \
             it with the reason it is not"
        );
        for id in AI_HELD_WHILE_DOOMED {
            listed("AI_HELD_WHILE_DOOMED", id);
            assert!(
                doomed_shape(id),
                "AI_HELD_WHILE_DOOMED lists {id}, which is not of its shape"
            );
        }
    }

    #[test]
    fn doomed_coverage_names_a_card_in_neither_list() {
        coverage_names_each(
            AI_HELD_WHILE_DOOMED,
            HELD_WHILE_DOOMED_WAIVED,
            |listed, waived| unlisted_shapes(doomed_shape, listed, waived),
        );
    }

    #[test]
    fn doomed_waivers_are_sorted_reasoned_and_unlisted() {
        waivers_hold(
            "HELD_WHILE_DOOMED_WAIVED",
            HELD_WHILE_DOOMED_WAIVED,
            "AI_HELD_WHILE_DOOMED",
            AI_HELD_WHILE_DOOMED,
            doomed_shape,
        );
    }

    /// #7209: C+ #18's two faces Tribute themselves at the start of turn; an End of turn, an Activate or a
    /// start of turn that exiles another card does not.
    #[test]
    fn doomed_reads_a_start_of_turn_self_tribute() {
        assert!(tributes_itself_at_start(
            "Tradable\nStart of turn: If you control no Field Spell or Trap, Tribute this."
        ));
        assert!(tributes_itself_at_start(
            "Tradable\nStart of turn: If no player controls a Field Spell or Trap, Tribute this."
        ));
        assert!(tributes_itself_at_start(
            "At the start of your turn, destroy this."
        ));
        assert!(!tributes_itself_at_start(
            "End of turn: Tribute this if you didn't use it."
        ));
        assert!(!tributes_itself_at_start("Activate: Tribute this."));
        assert!(!tributes_itself_at_start(
            "Start of turn: Exile a random enemy permanent."
        ));
        assert!(!tributes_itself_at_start(
            "Start of turn: Draw a card.\nActivate: Tribute this."
        ));
    }

    #[test]
    fn every_unsupported_card_is_listed_or_waived() {
        let missing = unlisted_shapes(unsupported_shape, AI_HELD_UNSUPPORTED, HELD_UNSUPPORTED_WAIVED);
        assert!(
            missing.is_empty(),
            "Units that alone neither attack nor draw an attack in neither AI_HELD_UNSUPPORTED nor \
             HELD_UNSUPPORTED_WAIVED: {missing:?}. List one worth nothing until something supports it (its \
             own ruling, as R5691021) or waive it with the reason it pays off alone"
        );
        for id in AI_HELD_UNSUPPORTED {
            listed("AI_HELD_UNSUPPORTED", id);
            assert!(
                unsupported_shape(id),
                "AI_HELD_UNSUPPORTED lists {id}, which attacks or draws an attack"
            );
        }
    }

    #[test]
    fn unsupported_coverage_names_a_card_in_neither_list() {
        coverage_names_each(AI_HELD_UNSUPPORTED, HELD_UNSUPPORTED_WAIVED, |listed, waived| {
            unlisted_shapes(unsupported_shape, listed, waived)
        });
    }

    #[test]
    fn unsupported_waivers_are_sorted_reasoned_and_unlisted() {
        waivers_hold(
            "HELD_UNSUPPORTED_WAIVED",
            HELD_UNSUPPORTED_WAIVED,
            "AI_HELD_UNSUPPORTED",
            AI_HELD_UNSUPPORTED,
            unsupported_shape,
        );
    }

    /// R5888008: a new Tradable card of the unsupported shape needs no list of its own to be judged: the
    /// unsupported hold's check names it.
    #[test]
    fn r5888008_a_tradable_card_of_the_unsupported_shape_is_still_named() {
        const TRADABLE_GRUM: &str = "test-tradable-grum";
        jackioh_cards::register_all();
        let mut catalog = registered_catalog().clone();
        let mut def = listed("AI_HELD_UNSUPPORTED", AI_HELD_UNSUPPORTED[0]).clone();
        def.id = TRADABLE_GRUM.to_string();
        def.index = TRADABLE_GRUM.to_string();
        for face in [&mut def.base, &mut def.radiant] {
            face.keywords.push(Keyword::Tradable);
        }
        catalog.insert(def.id.clone(), def);
        register_catalog(catalog);
        let missing = unlisted_shapes(unsupported_shape, AI_HELD_UNSUPPORTED, HELD_UNSUPPORTED_WAIVED);
        clear_overrides();
        assert_eq!(missing, [TRADABLE_GRUM]);
    }

    /// #10125: whether a line holds a turn hook and the zones beside "this". Blind spot: "beside it".
    fn hooks_beside(text: &str) -> bool {
        printed(&text.to_lowercase()).iter().any(|form| {
            form.lines().any(|line| {
                let words: Vec<&str> = line
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|word| !word.is_empty())
                    .collect();
                let turn_hook = (0..words.len()).any(|at| match words[at..] {
                    ["start" | "end", "of", ref rest @ ..] => {
                        rest.contains(&"turn") || rest.contains(&"turns")
                    }
                    _ => false,
                });
                let beside = (0..words.len()).any(|at| match words[at..] {
                    ["beside", "this", ..]
                    | ["adjacent" | "next", "to", "this", ..]
                    | ["left" | "right", "of", "this", ..] => true,
                    ["adjacent", noun, ..] => !["to", "lane", "lanes"].contains(&noun),
                    _ => false,
                });
                turn_hook && beside
            })
        })
    }

    /// #10125: `LANE_HOOK_WAIVED`'s shape.
    fn lane_hook_shape(id: &str) -> bool {
        find_def(None, id).is_some_and(|def| {
            [&def.base, &def.radiant].iter().any(|face| {
                face.type_.unwrap_or(def.type_) == CardType::FieldSpell && hooks_beside(&face.text)
            })
        })
    }

    #[test]
    fn r7981005_every_lane_hook_card_is_waived() {
        let missing = unlisted_shapes(lane_hook_shape, &[], LANE_HOOK_WAIVED);
        assert!(
            missing.is_empty(),
            "Field Spells whose turn hook reads the zones beside them, not in LANE_HOOK_WAIVED: {missing:?}. Price one \
             whose worth is the backrow zone it takes by that zone (its own ruling, as R7981005 and R10126000) or \
             waive it with the reason it is not"
        );
    }

    /// #10125: a new card is named by its text, on one face alone and with no script registered.
    #[test]
    fn lane_hook_coverage_names_a_new_card_of_the_shape() {
        const NEW_HOOK: &str = "test-lane-hook";
        jackioh_cards::register_all();
        let mut catalog = registered_catalog().clone();
        let mut def = listed("AI_LANE_UNIT_HOOKS", AI_LANE_UNIT_HOOKS[0]).clone();
        def.id = NEW_HOOK.to_string();
        def.index = NEW_HOOK.to_string();
        def.base.text = String::new();
        def.radiant.text =
            "Tradable\nEnd of turn: Draw a card. Bounce each card adjacent to this.".to_string();
        catalog.insert(def.id.clone(), def);
        register_catalog(catalog);
        let missing = unlisted_shapes(lane_hook_shape, &[], LANE_HOOK_WAIVED);
        let waived = unlisted_shapes(lane_hook_shape, &[], &[(NEW_HOOK, "a made-up waiver")]);
        clear_overrides();
        assert_eq!(missing, [NEW_HOOK]);
        assert_eq!(waived, Vec::<&str>::new());
    }

    #[test]
    fn lane_hook_waivers_are_sorted_reasoned_and_unlisted() {
        waivers_hold(
            "LANE_HOOK_WAIVED",
            LANE_HOOK_WAIVED,
            "AI_LANE_UNIT_HOOKS",
            AI_LANE_UNIT_HOOKS,
            lane_hook_shape,
        );
    }

    /// #10125: S+ #40 Mender reads the lanes of Units, not the backrow zones beside it.
    #[test]
    fn lane_hook_reads_a_turn_hook_on_the_zones_beside_it() {
        for text in [
            "Start of turn: Exile the cards beside this and replace each with a random Item.",
            "Start of turn: Exile the cards beside this and replace each with a random Radiant Item.",
            "End of turn: Buff the cards adjacent to this.",
            "End of turn: Destroy the card next to this.",
            "End of turn: Destroy the {cards|card|cards} to the right of this.",
            "Start of turn: Draw a card. Exile the cards beside this.",
            "Exile the cards beside this at the end of each of your turns.",
            "At the start of your opponent's turn: Bounce each adjacent Field Spell.",
        ] {
            assert!(hooks_beside(text), "{text}");
        }
        for text in [
            "End of turn: Heal your Units in this lane and adjacent lanes to full.",
            "End of turn: Heal your Units in this lane and adjacent lanes to full and give them Divine Shield.",
            "Cry: Exile the cards beside this.",
            "Aura: The cards beside this are Immutable.",
            "Start of turn: Draw a card.\nActivate: Exile the cards beside this.",
            "End of turn: Damage a random Unit and the Units adjacent to it.",
            "Start of turn: Exile a random enemy permanent.",
        ] {
            assert!(!hooks_beside(text), "{text}");
        }
    }

    /// #6258: each card an AI list names is a catalog card of the shape its comment pins, so renaming,
    /// removing or reworking it fails here instead of quietly dropping the AI's handling of it.
    #[test]
    fn ai_card_lists_name_catalog_cards_of_their_shape() {
        let shaped: Vec<&str> = DISCOUNT_SHAPES.iter().map(|(id, _)| *id).collect();
        assert_eq!(
            shaped, AI_SEARCH.discount_def_ids,
            "R7036000: each discount_def_ids card has its shape in DISCOUNT_SHAPES"
        );
        for (id, shape) in DISCOUNT_SHAPES {
            match shape {
                DiscountShape::Spell => of_type("discount_def_ids", &[id], CardType::Spell),
                DiscountShape::Unit { .. } => of_type("discount_def_ids", &[id], CardType::Unit),
                DiscountShape::FieldSpell { .. } => of_type("discount_def_ids", &[id], CardType::FieldSpell),
            }
        }
        on_both_faces(
            "activation_line_def_ids",
            AI_SEARCH.activation_line_def_ids,
            "an Activate",
            has_activate,
        );
        on_both_faces(
            "launch_death_def_ids",
            AI_SEARCH.launch_death_def_ids,
            "a When launched",
            has_launch_trigger,
        );
        of_type("clear_def_ids", AI_SEARCH.clear_def_ids, CardType::Spell);
        // R9665001: a Unit ranks as its Cry resolves, in its play's own step as a Spell does.
        on_both_faces(
            "expensive_def_ids",
            AI_SEARCH.expensive_def_ids,
            "a Cry",
            |script| script.cry.is_some(),
        );
        on_both_faces(
            "turn_scorer_def_ids",
            AI_SEARCH.turn_scorer_def_ids,
            "a Start of turn",
            has_start_of_turn,
        );
        of_type("ai_turn_trap_ids", AI_SEARCH.ai_turn_trap_ids, CardType::Trap);
        // R8127000: a Cry that opens its first Discover and the resume hooks that open the rest; heavy_steps.rs's
        // r8127000_ tests read the Discovers themselves.
        on_both_faces(
            "catalog_discover_def_ids",
            AI_SEARCH.catalog_discover_def_ids,
            "a Cry and resume hooks",
            |script| script.cry.is_some() && !script.resume.is_empty(),
        );
        on_both_faces(
            "AI_PLAGUE_BOMBS",
            AI_PLAGUE_BOMBS,
            "a start of the opponent's turn",
            has_start_of_opponent_turn,
        );
        of_type("AI_LAST_RESORT", AI_LAST_RESORT, CardType::Spell);
        for id in AI_LAST_RESORT_REFILLED {
            assert!(
                AI_LAST_RESORT.contains(id),
                "AI_LAST_RESORT_REFILLED names {id}, not in AI_LAST_RESORT"
            );
        }
        on_both_faces(
            "AI_HELD_WHILE_DOOMED",
            AI_HELD_WHILE_DOOMED,
            "a field glow",
            |script| script.condition_met.is_some(),
        );
        of_type("AI_HELD_UNSUPPORTED", AI_HELD_UNSUPPORTED, CardType::Unit);
        of_type("AI_LANE_UNIT_HOOKS", AI_LANE_UNIT_HOOKS, CardType::FieldSpell);
        of_type("AI_TRIGGER_PROBE_UNIT", &[AI_TRIGGER_PROBE_UNIT], CardType::Unit);
        let probe = listed("AI_TRIGGER_PROBE_UNIT", AI_TRIGGER_PROBE_UNIT);
        for face in [&probe.base, &probe.radiant] {
            assert!(
                face.text.is_empty() && face.keywords.is_empty(),
                "{AI_TRIGGER_PROBE_UNIT} has text"
            );
        }
        of_type(
            "AI_TRIGGER_PROBE_SPELL",
            &[AI_TRIGGER_PROBE_SPELL],
            CardType::Spell,
        );
        for id in AI_DETERMINIZE.exclude_def_ids {
            listed("exclude_def_ids", id);
            for radiant in [false, true] {
                let face = if radiant { "radiant" } else { "base" };
                assert!(
                    keeps_a_power_once_played(id, radiant),
                    "exclude_def_ids names {id}, whose {face} face keeps no power once played"
                );
            }
        }
    }

    /// R10126000: a new Field Spell whose turn hook reads where it stands fails here until a list names it.
    #[test]
    fn r10126000_every_lane_reading_field_spell_is_listed() {
        jackioh_cards::register_all();
        const PHRASES: [&str; 5] = ["this lane", "its lane", "adjacent", "beside this", "next to this"];
        let mut found: Vec<&str> = jackioh_cards::CATALOG
            .iter()
            .filter(|(_, def)| def.type_ == CardType::FieldSpell)
            .filter(|(_, def)| {
                [&def.base, &def.radiant]
                    .iter()
                    .any(|face| PHRASES.iter().any(|phrase| face.text.contains(phrase)))
            })
            .filter(|(id, _)| {
                registered_entry(id).is_some_and(|scripts| {
                    [&scripts.base, &scripts.radiant].iter().any(|script| {
                        script.start_of_turn.is_some()
                            || script.end_of_turn.is_some()
                            || script.start_of_opponent_turn.is_some()
                    })
                })
            })
            .map(|(id, _)| id.as_str())
            .collect();
        found.sort_unstable();
        assert_eq!(
            found, AI_LANE_UNIT_HOOKS,
            "AI_LANE_UNIT_HOOKS names every Field Spell whose turn hook reads where it stands"
        );
    }

    /// The streak a simulation plans for a quiz sequence at accuracy `p`: the expected run of right
    /// answers under the cap, p(1 − p^max)/(1 − p), rounded to the nearest whole.
    fn expected_streak(p: f64) -> (f64, i32) {
        let raw = p * (1.0 - p.powi(KY_COMPETITION_MAX)) / (1.0 - p);
        (raw, raw.round() as i32)
    }

    /// Each hard-coded expected streak is the rounded formula of its accuracy and the engine's
    /// `KY_COMPETITION_MAX` (R1563005), so retuning an accuracy fails here until its streak moves too.
    #[test]
    fn ky_competition_expected_streaks_are_the_rounded_formula_of_their_accuracies() {
        let (raw, streak) = expected_streak(AI_KY_COMPETITION_ACCURACY);
        assert_eq!(
            AI_KY_COMPETITION_EXPECTED_STREAK, streak,
            "AI_KY_COMPETITION_ACCURACY {AI_KY_COMPETITION_ACCURACY} gives {raw}"
        );
        let (raw, streak) = expected_streak(AI_KY_COMPETITION_RADIANT_ACCURACY);
        assert_eq!(
            AI_KY_COMPETITION_RADIANT_EXPECTED_STREAK, streak,
            "AI_KY_COMPETITION_RADIANT_ACCURACY {AI_KY_COMPETITION_RADIANT_ACCURACY} gives {raw}"
        );
    }

    /// R7991000: VG-N's eight cards and six tokens (#7991) leave no waiver "unjudged" in any table.
    #[test]
    fn r7991000_no_vg_n_waiver_reads_unjudged() {
        const VG_N: [&str; 14] = [
            "vainglorious-180",
            "vainglorious-180-1",
            "vainglorious-180-2",
            "vainglorious-180-3",
            "vainglorious-180-4",
            "vainglorious-181",
            "vainglorious-182",
            "vainglorious-183",
            "vainglorious-184",
            "vainglorious-185",
            "vainglorious-186",
            "vainglorious-191",
            "vainglorious-191-1",
            "vainglorious-191-2",
        ];
        let tables: [(&str, &[(&str, &str)]); 12] = [
            ("TURN_SCORER_WAIVED", TURN_SCORER_WAIVED),
            ("ACTIVATION_LINE_WAIVED", ACTIVATION_LINE_WAIVED),
            ("LAUNCH_DEATH_WAIVED", LAUNCH_DEATH_WAIVED),
            ("PLAGUE_BOMB_WAIVED", PLAGUE_BOMB_WAIVED),
            ("DISCOUNT_WAIVED", DISCOUNT_WAIVED),
            ("CLEAR_WAIVED", CLEAR_WAIVED),
            ("EXPENSIVE_WAIVED", EXPENSIVE_WAIVED),
            ("ATTACK_TRAP_WAIVED", ATTACK_TRAP_WAIVED),
            ("LAST_RESORT_WAIVED", LAST_RESORT_WAIVED),
            ("LAST_RESORT_REFILLED_WAIVED", LAST_RESORT_REFILLED_WAIVED),
            ("HELD_WHILE_DOOMED_WAIVED", HELD_WHILE_DOOMED_WAIVED),
            ("HELD_UNSUPPORTED_WAIVED", HELD_UNSUPPORTED_WAIVED),
        ];
        let mut judged = 0;
        for (name, table) in tables {
            for (id, reason) in table.iter().filter(|(id, _)| VG_N.contains(id)) {
                assert!(
                    !reason.starts_with("unjudged"),
                    "{name} still leaves {id} unjudged: {reason}"
                );
                judged += 1;
            }
        }
        assert!(
            judged >= 5,
            "the Activates of VG #180, #183 and #191 and the clears of #191's two tokens are waived"
        );
    }

    /// R7997005: VG-T's ten cards and two tokens (#7997) leave no waiver "unjudged" in any table, and
    /// #193's clear waiver and #97.2's Activate waiver say what each does instead.
    #[test]
    fn r7997005_no_vg_t_waiver_reads_unjudged() {
        const VG_T: [&str; 12] = [
            "vainglorious-091",
            "vainglorious-097",
            "vainglorious-097-1",
            "vainglorious-097-2",
            "vainglorious-106",
            "vainglorious-107",
            "vainglorious-123",
            "vainglorious-124",
            "vainglorious-177",
            "vainglorious-178",
            "vainglorious-179",
            "vainglorious-193",
        ];
        let tables: [(&str, &[(&str, &str)]); 12] = [
            ("TURN_SCORER_WAIVED", TURN_SCORER_WAIVED),
            ("ACTIVATION_LINE_WAIVED", ACTIVATION_LINE_WAIVED),
            ("LAUNCH_DEATH_WAIVED", LAUNCH_DEATH_WAIVED),
            ("PLAGUE_BOMB_WAIVED", PLAGUE_BOMB_WAIVED),
            ("DISCOUNT_WAIVED", DISCOUNT_WAIVED),
            ("CLEAR_WAIVED", CLEAR_WAIVED),
            ("EXPENSIVE_WAIVED", EXPENSIVE_WAIVED),
            ("ATTACK_TRAP_WAIVED", ATTACK_TRAP_WAIVED),
            ("LAST_RESORT_WAIVED", LAST_RESORT_WAIVED),
            ("LAST_RESORT_REFILLED_WAIVED", LAST_RESORT_REFILLED_WAIVED),
            ("HELD_WHILE_DOOMED_WAIVED", HELD_WHILE_DOOMED_WAIVED),
            ("HELD_UNSUPPORTED_WAIVED", HELD_UNSUPPORTED_WAIVED),
        ];
        for (name, table) in tables {
            for (id, reason) in table.iter().filter(|(id, _)| VG_T.contains(id)) {
                assert!(
                    !reason.starts_with("unjudged"),
                    "{name} still leaves {id} unjudged: {reason}"
                );
            }
        }
        fn reason(table: &'static [(&'static str, &'static str)], id: &str) -> Option<&'static str> {
            table
                .iter()
                .find(|(waived, _)| *waived == id)
                .map(|(_, reason)| *reason)
        }
        assert_eq!(reason(CLEAR_WAIVED, "vainglorious-193"), Some(CLEAR_VG_193));
        assert!(
            reason(ACTIVATION_LINE_WAIVED, "vainglorious-097-2")
                .is_some_and(|reason| reason.starts_with("token that reaches a hand only from VG #81")),
            "Mimicked Deathstalker is waived as the Otherworld's other tokens are"
        );
    }

    /// R7993000: half the half-crystal step the prices round to.
    const TRACE_COST_PIN_SLACK: f64 = 0.25;

    /// R7993000: each price stands near its pool's mean cost, the pool read as `trace_transform` reads it.
    #[test]
    fn r7993000_trace_costs_track_the_pool() {
        jackioh_cards::register_all();
        for rarity in [
            Rarity::Common,
            Rarity::Rare,
            Rarity::Epic,
            Rarity::Legendary,
            Rarity::Mythic,
        ] {
            let pool: Vec<&CardDef> = jackioh_engine::query(&jackioh_engine::CatalogQueryArgs {
                rarity: Some(jackioh_engine::OneOrMany::One(rarity)),
                token: Some(false),
                ..jackioh_engine::CatalogQueryArgs::default()
            })
            .into_iter()
            .filter(|def| !jackioh_engine::never_played_def(&def.id))
            .collect();
            assert!(!pool.is_empty(), "no {rarity:?} card for a Trace to become");
            let total: i32 = pool.iter().map(|def| jackioh_engine::query_cost(def)).sum();
            let mean = f64::from(total) / pool.len() as f64;
            assert!(
                (mean - trace_cost(rarity)).abs() <= TRACE_COST_PIN_SLACK,
                "a {rarity:?} Trace is priced at {} but its {} cards' mean cost is {mean:.3}",
                trace_cost(rarity),
                pool.len()
            );
        }
    }
}
