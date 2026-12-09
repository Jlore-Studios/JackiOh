//! Every number the AI states (CLAUDE.md rule 9, in the package's own config; SURFACE §9). The weights
//! are tuning defaults: tests pin rankings and puzzle outcomes, never these values. Each constant
//! object is a `const` of a struct named after it (SURFACE §4.2).

use jackioh_engine::config::{
    CN_TECH_MIN_GAMES, HAND_CAP_MAX, HERO_HEALTH, KY_COMPETITION_MAX, MARKETPLACE_CREDITS_PER_MANA,
};
use jackioh_engine::{KeywordKind, SetName};
use serde::{Deserialize, Serialize};

use crate::types::{AiStyle, SearchBudget};

/// The style that always plays the best line it found and never passes over lethal (R1452):
/// `decide`'s own, which takes no draw for it. The ladder bots set their own (the server's
/// `BOT_STRENGTHS`).
pub const AI_STYLE_EXACT: AiStyle = AiStyle {
    temperature: 0.0,
    missed_lethal_chance: 0.0,
};

/// R1563005 (Meditative+ #20 KY's Competition): the chance, in [0, 1], that the AI answers a question
/// of a sequence right, on the base face's three-digit sums and on the Radiant face's one- and two-digit
/// ones; a miss is one of the wrong answers. Drawn from the AI's own stream, never the match's.
pub const AI_KY_COMPETITION_ACCURACY: f64 = 0.85;
pub const AI_KY_COMPETITION_RADIANT_ACCURACY: f64 = 0.93;

/// R1563005 (#2929): the right answers the search expects of the AI's own KY's Competition sequence
/// (`simulate::worked_step`), base face and Radiant: the mean streak `AI_KY_COMPETITION_ACCURACY` and
/// `AI_KY_COMPETITION_RADIANT_ACCURACY` give under `KY_COMPETITION_MAX`, p(1 − p³⁰)/(1 − p), 5.6 and
/// 11.8, rounded. Hard-coded, so a simulation draws nothing; change each with its accuracy.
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
/// scores (`skill::skill_miss_action`): a move 4 points below the best is drawn e⁻¹ times as often. Of
/// 3, 4, 6, 8 and 12 (#2214's plan, 840 turn starts), 4 is the highest that ends a turn with a card it
/// can play under half as often as the random policy (0.038 to 0.096).
pub const AI_SKILL_MISS_TEMPERATURE: f64 = 4.0;

/// The practice AI's budget (SPEC §9.9): the same at every difficulty (R180). R2575000 (#2575): 1200
/// and 300 lethal nodes; a fat state still scales from at most `AI_SEARCH.fat_budget_nodes`, and the
/// server's middle-strength ladder bots and Duos seats keep 600 and 150 (`BOT_MID_STRENGTH_BUDGET`,
/// `DUOS_AI_BUDGET` in `crates/server/src/config.rs`).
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

/// The quality gates' budget, and the shadow-ban sweep's: the browser's own, so that the gates
/// (https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md B28–B31) and the sweep (R186) measure the AI that ships.
pub const AI_GATE_BUDGET: SearchBudget = AI_BUDGET;

/// R3498000: the share of a host's time limit, counted from the host's start, after which the beam
/// explores no further (`AiOptions.wrap_up`, `wrap_up_after_ms`). The rest of the time pays for the open
/// lines' endTurns, the finalists' replies and their scores on the other sampled worlds, which a clock
/// that fired mid-beam would refuse. A judgement that no clocked strength screen has tested; a plain
/// const, not an `AiSearch` field, since that struct derives `Eq`.
pub const AI_WRAP_UP_SHARE: f64 = 0.6;

/// R4608000: a world's score above this share of `AI_EVAL.win` is a game the seat won there (`win − turn`,
/// evaluate.rs `evaluate_priced`; no position comes near it). Not an `AiSearch` field: that derives `Eq`.
pub const AI_WON_SCORE_SHARE: f64 = 0.5;

/// The largest part of the nodes left after the lethal solver that `decide` keeps back from the beam
/// for the finalists' replies and their scores on the other determinizations: `remaining /
/// AI_FINALIST_RESERVE_DIVISOR`, an integer division so that the arithmetic is exact at a "no limit"
/// budget (R4802000). The reserve is the finalists' own need, capped by this. It binds only on a
/// scaled-down budget (R2575000): at `AI_BUDGET` the finalists need 240 of 1,200 nodes. A plain const,
/// not an `AiSearch` field, since that struct derives `Eq`; no strength screen has tuned it.
pub const AI_FINALIST_RESERVE_DIVISOR: usize = 2;

/// R2102000: the stream the practice AI's lethal hint (`lethal::lethal_hint`, SPEC §9.9) draws
/// its worlds from, its own: never the match's, nor the AI's, so asking it moves no other stream.
pub const LETHAL_HINT_SEED: &str = "ai:lethal-hint";

/// R2102000: the hint's worlds and its solver's nodes, the AI's own, so that it proves a lethal as the
/// AI's solver does.
pub const LETHAL_HINT_DETERMINIZATIONS: usize = AI_BUDGET.determinizations;
pub const LETHAL_HINT_NODES: usize = AI_BUDGET.lethal_nodes;

/// R2660000: the stream the ladder bots' concession check (`unstoppable::unstoppable_lethal`) draws
/// its worlds from, its own: never the match's, nor the AI's, so asking it moves no other stream.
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
/// (`duos_decide` at AI_GATE_BUDGET) against each opponent team, §10.7's random policy and the greedy
/// baseline, `duos.rs`'s `duos_gate_game`.
pub const DUOS_GATE_GAMES_SMOKE: usize = 20;

/// #936 B32: the share of its games the Easy AI team must win against the random-policy team. Only
/// wins count; a draw is reported beside them.
pub const DUOS_GATE_WIN_FLOOR: f64 = 0.8;

/// #1760: the share of its games the Easy AI team must win against a team on the 1v1 gates' one-ply
/// greedy baseline (`duos_greedy_action`), B32's second matchup; only wins count. Set as §9.9 sets the
/// 1v1 gates' counts, the most wins of DUOS_GATE_GAMES_SMOKE a team as strong as measured (168 of 200
/// on fresh deals) reaches in 95% of runs: 14 of 20.
pub const DUOS_GATE_GREEDY_WIN_FLOOR: f64 = 0.7;

/// R1127000: the seed of the throwaway determinization `duos_passes` scores a teammate's
/// follow-ups on. Fixed (never the caller's stream), so the same state reproduces the pass order.
pub const DUOS_PASS_PROBE_SEED: &str = "ai:duos-pass";

/// R1127000: the most of the teammate's legal `Play` follow-ups one passed card is scored on, the
/// card's own plays first, then the rest in `legal_actions` order: bounds scoring at one hand of
/// cards times this many single `reduce` calls per `duos_passes` call. It also bounds the hand cards
/// the teammate's baseline is scored on (R1723000). R4932000: when more are listed than the room
/// left, the kept ones are the first plays of the teammate's best-valued hand cards
/// (`hand_card_value`), not the first in list order. The bound is not a hand size, which an effect
/// moves (R1143). Its screen (#4932), `gate --duos --games 40` against the base build: random 39 and
/// 39 won, greedy 36 and 36, 1 of 80 games played differently, 0 decided: inconclusive (R4319000),
/// its scene tests settle it.
pub const DUOS_PASS_MAX_FOLLOWUPS: usize = 8;

/// R1723000: what each crystal of a team's `pass_cost` charges a pass, in `evaluate`'s points: the
/// price of a crystal everywhere else in the evaluation (`AI_EVAL.unspent_mana`).
pub const DUOS_PASS_MARGIN_PER_COST: f64 = 0.8;

/// R1723000: the least a pass must gain past the card's worth in the seat's hand and its price, so a
/// card that would only move from one hand to the other (a tie, up to rounding) stays with the seat.
pub const DUOS_PASS_MIN_GAIN: f64 = 0.5;

/// `AI_SEARCH`'s shape.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiSearch {
    /// Plays identical but for `zone` keep the lowest lane of each placement, or its midlane lane when
    /// it has one (R2203001) (candidates.rs `placement_key`), at most this many (#1014; 3 let a Tribute
    /// play's sets outgrow the lethal allowance), everywhere but the search's root, which keeps every
    /// placement (#1635). In the beam, a line that differs from an earlier one only in where its units or
    /// backrow cards stand (left or right of a standing unit alike, R4132000) is a lane variant, at most
    /// this many of a position; it is closed beside the first (#1797).
    pub zone_variants: i32,
    /// R4793000: `search_signature` signs a card's buffs and granted keywords off the field (a hand
    /// card's from S+ #100 Plesiosize or S+ #23 GIGA-ify), each only when it holds some, so the beam,
    /// the lethal solver and the concession check's walk tell apart which hand card a buff or a grant
    /// went on. false signs neither, as before.
    pub hand_grants_signed: bool,
    /// #1759, R1759000, R2021000: the stand-downs (a switch to Defense Position of a unit an enemy unit
    /// that could attack it next turn would kill and survive) `expand` keeps past its `width`, beside
    /// endTurn: switches are the move order's last tier, so below the root a full board cut every one. A
    /// switch back to Attack is kept only where the width holds it. #2976, R2976000: while the opponent's
    /// board threatens lethal, as many switches to Defense that lower that threat (`wall_switches`) are
    /// kept after them.
    pub position_switches: i32,
    /// R4595002: how many lines one of whose steps played a `discount_def_ids` card and made the seat's
    /// other hand cards cheaper (a "your cards cost less this turn" play) the beam keeps past its width at
    /// each depth, best first, so the plays the discount pays for are searched; the line's end-of-turn
    /// score still judges it.
    pub discount_lines: i32,
    /// R4595002: the cards whose discount `discount_lines` keeps searching: Infinite Assault #72 Overclock
    /// to Infinity, the one the sweep found the beam cutting. A shipped card is not listed, so shipped
    /// decks search as before (#4595's fork screen), but for R5224002's FvH #34 Half-True Craft a Card,
    /// whose fused card reaches the hand at (0): its sweep of record found the beam cutting it too.
    pub discount_def_ids: &'static [&'static str],
    /// R5679001: cards worth their Activate's use the turn they land (S++ #13, #14, #16 Miners): a line
    /// that played one is kept as a `discount_def_ids` card's is, its own prompts' answers too.
    pub activation_line_def_ids: &'static [&'static str],
    /// R5678001: Starship Pieces whose Death price reads their "When launched" (S++ #37, #38); a shipped
    /// piece is not listed, so it is priced as before.
    pub launch_death_def_ids: &'static [&'static str],
    /// R5419001: how many children of a `discount_lines` line whose step answered the seat's own prompt
    /// of a `discount_def_ids` card (the prompt's `resume.def_id`) the beam keeps past its width at each
    /// depth, best first, beside `discount_lines`' own, so that each pick of Half-True Craft a Card's
    /// Discovers (3 × 3 on its base face) reaches the play of the card it makes; the line's end-of-turn
    /// score still judges it. An answer of a card not listed is a step like any other (#5651).
    pub discount_answer_lines: i32,
    /// R5858000: how many lines one of whose steps cast a `clear_def_ids` card the beam keeps past its width
    /// at each depth, best first. A random board clear reads poorly one step in (a card spent, the seat's own
    /// units hit, one sampled split), while what it pays for (the attacks past the cleared board, the reply
    /// it leaves the opponent) shows only further on; the line's end-of-turn score still judges it.
    pub clear_lines: i32,
    /// R5858000: the cards `clear_lines` keeps searching: FvH #104 Dark Skies, whose hits grow with the
    /// caster's hand.
    pub clear_def_ids: &'static [&'static str],
    /// R5419003: how many of a line's steps that answered the seat's own prompt of a listed card after a
    /// listed discount (the steps `discount_answer_lines` keeps) the beam does not count toward
    /// `SearchBudget.max_depth`, so that Half-True Craft a Card's Discovers leave its line the steps the
    /// rest of the turn takes.
    pub discount_answer_depth: i32,
    /// R4595003: a simulated step pays one more node for every this many events it emitted past
    /// `free_events`, so a step that runs a long chain (a summon loop to the engine's cap) costs the
    /// search what it costs the clock (R5679003).
    pub events_per_node: i32,
    /// R4595003: the events a step emits at no extra charge: past any step of an ordinary game (the
    /// heaviest of 200 fuzz games of the Infinite Assault emitted 375; the Drone loop the sweep timed out
    /// on, 2,002), so shipped decks search as before (#4595's fork screen).
    pub free_events: i32,
    /// Opponent prompts auto-answered inside one simulated step before it counts as an error.
    pub max_auto_answers: i32,
    /// R4447000: the most steps a finalist's replay on another determinization plays past the first step
    /// that world does not offer (`search::fill_turn`), on a slice of `steps × (branching + 1)` nodes that
    /// `decide` keeps back per world. 0 keeps the cut: the line ends its turn where it stands.
    pub replay_fill_steps: i32,
    /// Answers tried for each auto-answered prompt before the answerer's best is committed
    /// (`simulate`'s, the opponent's reply's and `own_prompt_score`'s auto-answers, #891): each one
    /// node. A prompt with more answers tries this many drawn from all of them (#1382,
    /// `auto_answer_seed`), but a Plague Counter's placement under a Living Bomb tries every answer
    /// (R4154402).
    pub max_auto_answer_options: i32,
    /// #1382: the stream the answers an auto-answered prompt tries are drawn on, beside the world's
    /// own seed and the prompt's id, when it has more than `max_auto_answer_options`.
    pub auto_answer_seed: &'static str,
    /// Deepest line the lethal solver explores.
    pub lethal_max_depth: i32,
    /// Nodes of the lethal allowance its depth-first walk in move order gets before the best-first walk
    /// takes the rest (lethal.rs). At or above SearchBudget.lethalNodes the walk is depth-first alone.
    pub lethal_quick_nodes: i32,
    /// Moves the best-first lethal walk tries from each position it expands, in move order.
    pub lethal_width: i32,
    /// R5119000: among open positions of the same gap above 0 and the same depth, the best-first lethal
    /// walk expands first the one whose ready attacks would leave the enemy hero least were no Taunt
    /// standing (`lethal::Gaps::taunt_free`, read through an open prompt, which spends no attack), so an
    /// attack on a Taunt the gap already counted its attacker against comes after the moves that keep
    /// the attacker ready. `false` takes them by age alone, as before.
    pub lethal_keep_attacks: bool,
    /// R5119000: the moves the best-first lethal walk may try at and below one child of a position, from
    /// positions no closer to lethal than that position, before it sets the child aside: the open
    /// positions below a set-aside child come after every other open position of their gap. While the
    /// gap stands flat the walk is a dive in move order, and this bounds what one dead child costs it.
    /// Negative sets nothing aside, as before.
    pub lethal_dive_moves: i32,
    /// Lines per first action scored after the opponent's reply on determinization 0.
    pub lines_per_action: i32,
    /// R4788000: on a state whose allowance was scaled down (`fat_*`, below), the lethal solver's best-first
    /// walk goes on past its scaled allowance, up to the budget's own `lethal_nodes` (at most its `nodes`,
    /// R4802000), while it stands at a position whose ready attacks already reach lethal, and finishes the
    /// proof of a line that won on determinization 0 (`lethal::find_lethal_reaching`). `false` stops it at
    /// the scaled allowance, as before.
    pub lethal_reach: bool,
    /// R4791000: a beam its budget cut short leaves its open lines' turns unended. With this on, it
    /// closes on a stop only the frontier line the stop cut short, those after it and their children
    /// (the lines it finished expanding filed their End turn already), ranks a line it could not end the
    /// turn of as a passed one, less its unspent crystals at `AI_EVAL.unspent_mana` (`search.rs`), and
    /// `decide` ends the turn of each shortlisted line still open in the seat's main phase on its own
    /// nodes before it replies to it. A beam its slice never refused decides as before. `false` scores
    /// every such line where it stood, unreplied.
    pub close_cut_lines: bool,
    /// R4797000: every world `decide` samples is played with the opponent's automatic turn end off
    /// (`decide::search_world`, R82, R345), so the seat's End turn stops where the opponent's turn begins,
    /// the crystals it left unspent still in its turn log, and the reply ends that turn. `false` plays
    /// the worlds as sampled, where an opponent with nothing to do ends its turn inside the seat's End
    /// turn, the seat's next turn rebuilding its log, and floating cost a line nothing.
    pub hold_opponent_turn: bool,
    /// Seed of the throwaway determinization that lists candidates for the forced check.
    pub probe_seed: &'static str,
    /// R90, R1282: the most sets a shipped card lists, #55's 3 of ten units.
    pub tribute_sets: i32,
    /// A decision's width (decide.rs `fat_width`) at or under which the searched part of its budget is
    /// spent in full; above it the budget shrinks in inverse proportion, so the slow states of a long
    /// hand and a full board (R186's sweep flags a decision over 2 s) cost about an ordinary one.
    pub fat_reference: i32,
    /// The least the scaled budget ever holds (the lethal walk still gets its depth-first pass and
    /// the beam a few expansions at the widest states), unless the budget's own `nodes` is less
    /// (R4802000).
    pub fat_min_nodes: i32,
    /// The least of the scaled budget the lethal solver's allowance shrinks to, unless the budget's own
    /// `lethal_nodes` is less (R4802000). A state that is not fat keeps the budget's own allowance.
    pub fat_min_lethal: i32,
    /// R2575000: the most nodes a fat state's allowance is scaled from: the practice budget before
    /// issue #2575 doubled it, so a state whose every step costs the most spends what it did.
    pub fat_budget_nodes: i32,
    /// The cards a simulated Play of which `simulate` charges `expensive_def_nodes` for (its
    /// `surcharge_nodes`): resolving one ranks every shipped card for the state (the §10.7 scorer,
    /// R29's Zephyrs faces), about a hundred ordinary reduces. A fused card holding one is charged the
    /// same (`stands_for_any`, #1240), and one a step casts without playing it once the step has run
    /// (`announced_surcharge_nodes`, #1347).
    pub expensive_def_ids: &'static [&'static str],
    /// Nodes a Play of an `expensive_def_ids` card pays beyond the one every `simulate` takes.
    pub expensive_def_nodes: i32,
    /// R5679000: cards whose Start of turn ranks every shipped card (S #147.2 Wardrum Blob): a step that
    /// starts a turn pays `expensive_def_nodes` for each its player's field holds.
    pub turn_scorer_def_ids: &'static [&'static str],
    /// R3575603: the most expensive steps (`simulate::SimMemo`) one decision keeps to answer again: each
    /// holds two states, and a decision meets a few at most.
    pub memo_steps: i32,
    /// The cards an armed backrow copy of which makes a simulated Attack cost `ai_turn_trap_nodes`
    /// (§8.5 core-096: a whole random AI turn inside one reduce), asked only of an attack the trap
    /// would answer, one its own projection calls lethal (`subsystems::is_lethal`, R4809001), so an
    /// ordinary poke or an attack on a Defense Position Unit is not priced like losing the turn. A fused
    /// card holding one is charged the same (`stands_for_any`, #1240).
    pub ai_turn_trap_ids: &'static [&'static str],
    /// Nodes an Attack an armed `ai_turn_trap_ids` card would answer pays beyond the one every
    /// `simulate` takes — the playout's rough share of the nodes it burns.
    pub ai_turn_trap_nodes: i32,
    /// #1240: nodes a Play pays for each card in its player's hand while a card of the other side
    /// judges that player's plays (Pareto Optimality, `subsystems::watching`): the judge runs §10.7's
    /// scorer once per playable card, about 2.3 ordinary steps per card, rounded up.
    pub judged_card_nodes: i32,
}

pub const AI_SEARCH: AiSearch = AiSearch {
    zone_variants: 2,
    // R4793000: on. Its fork screen, on improve-dev against the control of R4792000 on 798bc44a80: 200
    // trunk games, 1 fork, 0 live, edge 0.0 (-1.0 to 1.0), inconclusive (R4319000), every game clean; its
    // scene tests (position_model.rs's and unstoppable_lethal.rs's r4793000_ tests) settle it
    // (training/improve.md, A screen).
    hand_grants_signed: true,
    position_switches: 2,
    discount_lines: 1,
    // R5224002: FvH #34 is listed unscreened (training/improve.md, A screen), though it is a shipped
    // card: a line the listing keeps is played on and scored like any other, so only a game that deals
    // #34 can change, and discount_lines.rs's r5224002_ test settles it.
    discount_def_ids: &["infiniteassault-072", "felinorsvshumans-034"],
    // R5679001: unscreened, as R5224002's listing; discount_lines.rs's r5679001_ tests settle it.
    activation_line_def_ids: &[
        "stinkyscapeplusplus-013",
        "stinkyscapeplusplus-014",
        "stinkyscapeplusplus-016",
    ],
    launch_death_def_ids: &["stinkyscapeplusplus-037", "stinkyscapeplusplus-038"],
    // R5419001: unscreened (training/improve.md, A screen): only a listed card's line that answers its own
    // prompts changes, and discount_lines.rs's r5419001_ test settles it.
    discount_answer_lines: 9,
    // R5858000: its deal screen, 400 games on improve-dev, 200-200, edge 0.000 (0.000 to 0.000), 0 decided
    // (0–0), 0 diverged vs control 50923fc0: inconclusive (R4319000), no dev deal reaching a line that casts a
    // listed card, so dark_skies.rs's r5858000_ tests settle it (training/improve.md, A screen).
    clear_lines: 1,
    clear_def_ids: &["felinorsvshumans-104"],
    // R5419003: Half-True Craft a Card's three Discovers on its Radiant face; unscreened as above, and
    // discount_lines.rs's r5419003_ test settles it.
    discount_answer_depth: 3,
    // R5679003: 100 until #5679.
    events_per_node: 4,
    free_events: 1_000,
    max_auto_answers: 8,
    // R4697000: 3, the value R4447000's tests replay with. At 0 a replay cut where its world drew
    // other cards than the line's ended its turn there, which R4608000 read as evidence against a
    // win every draw gives. Fork screen on improve-dev (3 against the control at 0; --forks --extend,
    // 200 trunk games), 207 forks, 107 live, edge +0.038 (+0.007 to +0.070) vs control ad096cc: kept.
    replay_fill_steps: 3,
    max_auto_answer_options: 4,
    auto_answer_seed: "ai:answers",
    lethal_max_depth: 10,
    lethal_quick_nodes: 40,
    lethal_width: 60,
    // R5119000: on, with `lethal_dive_moves`. Both off are the walk before it, node for node. Mirror 26's
    // turn-12 lethal rests on this switch, hard-vs-easy 12's turn 21 on its read through a prompt. Fork
    // screen on improve-dev (both on, this walk on f6ef0c1c88) against the control at f6ef0c1c88: 200
    // trunk games, 10 forks, 3 live, edge +0.028 (-0.236 to +0.292), no faults, inconclusive (R4319000): kept,
    // and its scene tests (lethal.rs's and wide_lethal.rs's r5119000_ tests) settle it (training/improve.md,
    // A screen).
    lethal_keep_attacks: true,
    // R5119000: 75 moves, set after a first sweep counted in nodes (40, 60, 75 and 100 on both logged
    // sets: 40 lost a lethal, 60 to 100 held). Counted in moves, with `lethal_keep_attacks` on, and
    // measured on both logged sets at 40, 50, 60, 65, 75, 90, 120 and 150: every count from 60 to 150
    // holds every lethal there. 40 and 50 lose hard-vs-easy 7's turn-18 lethal (R4788000's, 157 nodes).
    // 200, measured on the three fixtures alone, loses hard-vs-easy 8's turn 12, a named fixture that
    // rests on this bound, so it sets the upper edge. It is a count, not a share of the walk's allowance:
    // a share shrinks with a scaled-down allowance (R2575000), and at 0.15, 0.2, 0.33 and 0.5 it lost
    // R4788000's reach on one of its four logged wide lethals.
    lethal_dive_moves: 75,
    lines_per_action: 2,
    // R4788000: on. Its deal screen, 400 games on improve-dev against the control at 3a83bd7741, read
    // 200-200, edge 0.0 (0.0 to 0.0), inconclusive (R4319000): 0 decided of 200 (won 0, lost 0), 6
    // diverged, every game clean; its scene tests (crates/ai/tests/ai/wide_lethal.rs) settle it
    // (training/improve.md, A screen). false stops every walk at its scaled allowance.
    lethal_reach: true,
    // R4791000: on. 400 games on improve-dev, 200-200, edge 0.000 (-0.024 to +0.024), 6 decided (3-3), 25
    // diverged, every game clean, vs control 5991e8da39: inconclusive (R4319000), kept; its scene tests
    // (crates/ai/tests/ai/budget.rs) settle it (training/improve.md, A screen).
    close_cut_lines: true,
    // R4797000: on. 400 games on improve-dev, 202-198, edge +0.010 (-0.018 to +0.038), 8 decided (5-3), 29
    // diverged, every game clean, vs control 681d5a2bc5 (R4791000): inconclusive (R4319000), kept; its
    // scene tests (crates/ai/tests/ai/float_discount.rs) settle it (training/improve.md, A screen).
    hold_opponent_turn: true,
    probe_seed: "ai:probe",
    tribute_sets: 120,
    fat_reference: 30,
    fat_min_nodes: 150,
    fat_min_lethal: 60,
    fat_budget_nodes: 600,
    expensive_def_ids: &["core-097", "classicplus-027"],
    expensive_def_nodes: 100,
    turn_scorer_def_ids: &["stinkyscape-147-2"],
    memo_steps: 8,
    ai_turn_trap_ids: &["core-096"],
    ai_turn_trap_nodes: 40,
    judged_card_nodes: 3,
};

/// `AI_EVAL.keyword`: the worth of each keyword in `unitView.keywords` (spent Divine Shield and Reborn
/// are already gone). A keyword kind with no entry here (Armor, Deft, …) is worth nothing of its
/// own; `of` answers `None` for it.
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
    /// R636: a second attack each turn (`attacks_per_turn`). `face_threat` already counts the second
    /// swing at the next turn's face; this is what the body is worth for it beyond that, in trades.
    #[serde(rename = "Windfury")]
    pub windfury: f64,
    /// R3543002, R4353002: no attack may target it, nor a Spell or Field Spell while it is in play, its
    /// controller's own included, and it never stands in Defense Position.
    #[serde(rename = "Evasive")]
    pub evasive: f64,
    /// R5236010, R5223001: any damage that lowers its Health destroys it. No flat worth: `with_keywords` takes it
    /// once for each point of health the unit holds past `AI_FRAGILE_KEPT_HEALTH`, as a share of `health`'s
    /// worth, and nothing on an Indestructible unit, which a Fragile hit does not destroy (R69). So it costs a
    /// unit more the more health it has, and never more than leaves it the body of an X/1.
    #[serde(rename = "Fragile")]
    pub fragile: f64,
    /// R5236020, R5223001: each luck roll of the card's counts this much less Lucky, a net below 0 kept as the
    /// worst of the extra rolls. Counted as `lucky` is, once for each entry whatever its n.
    #[serde(rename = "Unlucky")]
    pub unlucky: f64,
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
            KeywordKind::Evasive => Some(self.evasive),
            KeywordKind::Fragile => Some(self.fragile),
            KeywordKind::Unlucky => Some(self.unlucky),
            _ => None,
        }
    }
}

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
    /// unit hit the hero. While The Gauntlet acts, a Unit in its lanes (`GAUNTLET_LANES`) never may, so
    /// its attacks land nothing, and the threat and pressure terms, `wall_switches` and the learned
    /// features count none of them. Off, every unit that may swing counts, as before.
    pub gauntlet_bars_face_attacks: bool,
    /// R3793000, #3793: whether `face_threat` and `could_attack_next_turn` (so the threat and pressure
    /// terms, `wall_switches`, `stands_down` and the learned features) leave out a unit its own Brittle tick
    /// destroys at the start of its controller's next turn, before it can attack (`crumbles_before_swing`).
    /// `unit_worth` is untouched: its Brittle share already discounts the unit. Off, every unit that may
    /// swing counts, as before.
    pub brittle_crumbles_before_swing: bool,
    /// R4065000, #4065: whether `face_threat` and `could_attack_next_turn` (so the threat and pressure terms,
    /// `wall_switches`, `stands_down` and the learned features) leave out a unit the first tick of its own Burn
    /// and Toxic destroys before its controller's next attacks (a Burn at the end of the turn, R4154000; a
    /// Toxic at its controller's turn start), before it can attack
    /// (`afflicted_before_swing`). `unit_worth` is untouched: its affliction discount already prices the unit
    /// (R3822000). Off, every unit that may swing counts, as before.
    pub affliction_kills_before_swing: bool,
    /// R4170000, #4170: whether `evaluate`'s threat and pressure terms, where they read a side's attacks as this
    /// turn's (`NextSwing` has that side, on turn, swing first), apply the engine's refusals of this turn: a Frozen
    /// unit counts no attack, though it thaws at this turn's cleanup, one summoning sick without Rush or Charge
    /// none, and one with Rush but no Charge none on the hero. `face_threat`'s end-of-turn read,
    /// `could_attack_next_turn`, `can_swing` and `unit_worth` are untouched. Off, such a unit counts as before.
    pub frozen_sick_before_swing: bool,
    /// R5745000, #5745: whether `can_swing` and `face_threat` read a unit its own text keeps summoning sick
    /// (`stays_sick`, R5237004) as sick on its controller's next turn too (`kept_sick_bars`).
    pub kept_sick_read: bool,
    /// R3550001, R3560007, #3909: whether `face_threat` and `damage_past_taunts_with` read the two static
    /// attack flags the engine applies outside the plain Taunt walk. A unit that can only attack the Unit
    /// directly across (S+ #37 Scorch) never may hit a hero, so `face_threat` asks `attack_restriction` of
    /// it as of a Unit in The Gauntlet's lanes and its swings land nothing past the Taunts. An attacker
    /// that Ignores Taunt (S+ #121 Toxopid) is bound by no Taunt, Defense Position's included. Off, both
    /// count as before.
    pub static_attack_flags_read: bool,
    /// R3937000, #3937: whether `damage_past_taunts_with` (so `face_threat`, the threat and pressure terms,
    /// `wall_switches`, `ready_gap` and the learned features) walks the Taunts as the opponent would: an
    /// attacker a Taunt stops whole (Armor, or a First Strike that destroys it) waits until the Taunt falls,
    /// and the larger of two orders counts, smallest first and each Taunt broken first by the smallest
    /// attacker that destroys it alone. Off, the old order, and a stopped attacker is spent.
    pub best_attack_order_past_taunts: bool,
    /// R1124, R4065001, #4065: whether a hit from a source that exiles what it damages (`exiles_on_damage`,
    /// Meditative #72 The Banisher) reads as a Poisonous one in the AI's combat reads (`blow` through `Side`,
    /// `kills_and_survives`, the Taunt walk of `damage_past_taunts_with` and its Cleave splash, `breaks_alone`,
    /// `falls_to_first_strike`), and whether `trade_value` prices what it exiles at its whole `unit_worth`,
    /// with no Death left behind and no Reborn body back. Off, such a hit reads as plain damage, as before.
    pub exile_on_damage_read: bool,
    /// R4064000, R4064001, #4064: whether the static reads of a hit (the Taunt walk under
    /// `damage_past_taunts_with`, so `face_threat`, the threat and pressure terms, `wall_switches`,
    /// `ready_gap` and the learned features; `blow`, `kills_and_survives`, the reply's `fight`, `trade_value`
    /// and `face_value`; `coming_hero_ticks` and `afflicted`) follow §4.4 steps 3a and 3b. A hit from a
    /// source whose damage Burns or is Toxic deals nothing and counts as the counter it adds, and each side's
    /// damage pools (S+ #42 Force Projector, S+ #123 Oct) soak what they have left, once across its hits in
    /// the order they are counted, refilled where that side's turn starts before they land. Off, every hit
    /// is damage and no pool soaks, as before.
    pub pool_and_conversion_read: bool,
    /// R4257000, #4257: whether the static Cleave reads (`cleaved_neighbours_with`: the Taunt walk of
    /// `damage_past_taunts_with` by these weights, the reply's `trade_value` by `AI_EVAL`'s) take the
    /// engine's splash, `query::cleave_struck` less the target: a GIGA is beside the target from either of
    /// its lanes and met once (R3546001), and beside a Unit standing in the backrow only a Unit standing
    /// there is (R1081000). The walk then tries a third order: at a Taunt, the first Cleave attacker that
    /// destroys it alone goes in first when its splash meets a later Taunt and the two are not both one lane
    /// wide. Off, the one-lane splash and the two orders, as before.
    pub giga_cleave_read: bool,
    /// R4402000, #4402: whether the Taunt walk of `damage_past_taunts_with` (so `face_threat`, the threat and
    /// pressure terms, `wall_switches_priced`, `ready_gap`, the Duos pool loss and the learned features) reads
    /// each Taunt's strike back (§4.3), with the §4.4 steps that can stop it, as `falls_to_first_strike` reads
    /// a First Strike one. An attacker the strike back destroys still lands that hit (R59) but makes none of
    /// its later swings (R636), and the wounds and the popped shield a strike back leaves carry to its next
    /// swing; a Ranged attacker takes none from a non-Ranged Taunt (R783000). A Frenzy attacker whose hit
    /// destroys the Taunt it attacked, and that survives, has its swings back to `attacks_per_turn`
    /// (R3543003); an exiling hit's removal and a Cleave splash's kill free none. Off, every swing counts and
    /// Frenzy frees none, as before.
    pub strike_back_survival_read: bool,
    /// R4805000, #4805: whether the Taunt walk of `damage_past_taunts_with` (so `face_threat`, `ready_gap` and
    /// all that read them) lands a Cleave splash on every unit it strikes: one without Taunt, or a Taunt the
    /// walk has passed, as its earlier hits and splashes left it (gone, or back as its Reborn body), spending the
    /// pools in the engine's order, a Trample attacker's excess going to the hero (§4.4 step 9). Off, a splash
    /// on such a unit counts nothing, as before.
    pub splash_trample_read: bool,
    /// R4798000, #4798: whether the body a Reborn unit comes back as (`reborn_return`, so `kill_worth`, the
    /// Taunt walk and `afflicted_before_swing`) is the engine's own (`reborn_body_of`): its keeper's card, on
    /// the side it died on (R2618000), and a unit token's summoned X/X kept (R175). Off, the body is the unit
    /// reset to its owner with its printed stats, as before.
    pub reborn_body_read: bool,
    /// R5228000, #5228: whether the Taunt walk of `damage_past_taunts_with` (so `face_threat`, the threat and
    /// pressure terms, `wall_switches_priced` and `ready_gap`) wears the defending hero's own Armor 1 per hit it
    /// meets (§4.4 step 2, R5183000), Trample excesses first and then the free hits, through one count per walk
    /// (`subsystems::projected_hero_damage_worn`); a Pierce hit, an aura's or a modifier's Armor and a hero
    /// immune to damage wear nothing. With it, the reply's and the move order's price of a hit on a hero
    /// (`face_value`) adds the Armor of the hero's own the hit wears, at `hero_armor` a point
    /// (`armor_wear_value`, R5310000, #5310). Off, each hit meets the whole Armor and prices no wear, as before.
    pub armor_wear_read: bool,
    /// R5229000, #5229: whether the static reads of a hit, read with `pool_and_conversion_read`, follow
    /// §4.4 step 7's riders (R3540002, R4783001, `riders_of`): a hit that leaves its target standing adds
    /// the Burn and the Toxic its source's riders state for what it dealt. `blow` reports them on a target
    /// it leaves standing (`Side.riders`, `Blow.rider_burn`, `Blow.rider_toxic`); `trade_value` prices them
    /// on the struck unit, its strike back's and its splashes' (`riders_price`); `face_value` adds the life
    /// their ticks take of a hero the hit does not kill (`hero_ticks_added_by`); and the Taunt walk of
    /// `damage_past_taunts_with` (so `face_threat`, `ready_gap` and the walls) counts the Burn its hero hits
    /// leave as one more hit at the turn's end (R4154000). The lethal solver's own walk reads it off, since
    /// the solver never ends the turn (`lethal::LETHAL_WALK`). Off, no hit adds a counter, as before.
    pub damage_rider_read: bool,
    /// Per point of unitView.health (current).
    pub health: f64,
    /// Per point of unitView.armor.
    pub armor_point: f64,
    /// Per keyword in unitView.keywords (spent Divine Shield and Reborn are already gone).
    pub keyword: KeywordWeights,
    /// E6: per point of Spell Damage a unit has (a Spell its controller casts deals that much more).
    pub spell_damage: f64,
    /// B3.3: a card with a Brittle count n is worth (1 − brittleDiscount / n) of itself — half at
    /// Brittle 1, the next tick away from crumbling — on the board, in the backrow and in the own hand.
    pub brittle_discount: f64,
    /// B3.1: a readable backrow card with Animated and stats (R2280000) is a Unit in waiting, worth this
    /// share of its unit face's `unitWorth` on top of its backrow value. Animated, it stands in a unit
    /// zone and is a unit.
    pub animated_share: f64,
    /// Own hand card: handCard + handPerCost × min(queryCost(def), handCostCap).
    pub hand_card: f64,
    pub hand_per_cost: f64,
    pub hand_cost_cap: f64,
    /// Added per own Radiant hand card.
    pub radiant_in_hand: f64,
    /// R423: per effect a Radiant Call to Chaos rolls past its base face's one, the share of the card's
    /// per-cost hand price (`hand_per_cost` × min(cost, `hand_cost_cap`)) it adds. Its Radiant text is
    /// then priced at what it does, two more casts of the base face, in place of `radiant_in_hand`'s flat
    /// price when that is more (#1886).
    pub radiant_chaos_effect: f64,
    /// #1143: when both faces of an own hand card are Units, the share that counts of what the face
    /// it will enter with (its Radiant face when it is Radiant, its buffs and tuning) is worth over its
    /// printed base face, by the stat and keyword weights above and none of the field's layers. On top
    /// of `radiant_in_hand`, which prices the Radiant text.
    pub radiant_face_share: f64,
    /// Per Plague Counter on a unit (§10.1, R454: Fed Fauci's stored mana engine, a Corpse
    /// Plantation's unspent price), on top of the body's worth and outside its Brittle share.
    pub plague_counter: f64,
    /// Per grade step a readable backrow card's counter has climbed past E (§10.1, R27/R62:
    /// Combo-Index's cascade), plus one for a rise this turn's plays already arm.
    pub grade_counter: f64,
    /// B3.4, R65: taken off an own hand card per crystal its `costMod` (a Degrade's +1, an Upgrade's −1)
    /// moves its cost; a cheaper card gains it.
    pub hand_cost_delta: f64,
    /// R637: the share of its worth an own Temporary hand card loses: cleanup discards it unless played.
    pub temporary_discount: f64,
    /// R4154400: the share of its worth an own Tradable hand card loses while neither this turn's crystals
    /// nor its next refresh's pay for it (`evaluate::dead_in_hand`): a Trade turns it into a card drawn and
    /// puts it back in the deck, so holding it is worth less than a card the seat can play. At 0 nothing
    /// is read.
    pub dead_tradable_discount: f64,
    /// R4440002: the share of its worth an own hand card that pays Credits as a Resource does as it is
    /// played or discarded (`pays_credits_like_a_resource`, Stinkyscape #89 Spice, R4410000) loses: it is
    /// Credits waiting to be cashed, so holding it is worth less than a card kept for its play, and its
    /// play, the sale, gains the difference (issue #4440, "AI likes to sell spice more often"). The seat's
    /// own hand only, which it reads. At 0 nothing is read.
    pub credits_card_discount: f64,
    /// R961, R962: per step a Jade Counter has climbed toward the next threshold it has not crossed. A
    /// crossing's worth is the Jade Beauty it summons or ascends, which `unit_worth` prices.
    pub jade_step: f64,
    /// R437: the share of an enemy unit's `unit_worth` a side banks while its own delayed effect marks
    /// it. Every shipped mark is a pending steal or destroy its controller still has a turn to answer;
    /// a destroy's mark on an Indestructible unit, which it spares (R46), banks nothing.
    pub marked_share: f64,
    /// R846: per extra turn owed.
    pub extra_turn: f64,
    /// R846: the share of `extra_turn` an own hand card whose script owes an extra turn counts on top of
    /// its hand value (`jackioh_engine::is_extra_turn_card`, which the build finds, #3116): a turn it
    /// owes once cast, which the beam sees only on the turn it can pay for it (#1886).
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
    /// its holder's turn starts. Every shipped one pays its holder.
    pub start_of_turn_effect: f64,
    /// R848, R849: what a side's closest held alternative win (`ModifierKind::AltWin`) is worth at its
    /// threshold. It counts the square of the progress toward it (`alt_win_progress`), so the last
    /// steps weigh most: for its holder a plan, for the holder's enemy a danger.
    pub alt_win: f64,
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
    /// gain in hand as Radiant and a punishment at the hit's cost on the hero curve. While a Feng Shui of
    /// the seat's own acts, the Auspicious Rock its Activate adds next turn is one more such card
    /// (`AI_FENG_SHUI_ROCK`, R4783041). At 0 nothing is read.
    pub feng_shui_outlook: f64,
    /// §3.2, R13, R3695001: the share of its `unit_worth` a card dormant under one of the seat's own
    /// unit piles counts. It resumes when the cards above it leave.
    pub dormant_share: f64,
    /// §3.2, R447: per card dormant under a pile the seat counts but does not read card by card: the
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
    /// R3822000: for each point of damage a unit's Burn and Toxic will deal it over `AI_AFFLICTION_TICKS`
    /// of its controller's turn starts (`evaluate::afflicted`), up to its health, the share of a `health`
    /// point taken off its worth; a Divine Shield a tick takes costs the same share of
    /// `keyword.divine_shield`. At most 1, so more health is never worth less.
    pub unit_affliction: f64,
    /// R3822000: a unit the nth tick of its Burn and Toxic kills keeps (1 − unitDoomed / n) of the rest of
    /// its worth. Brittle n crumbles at the same stage, so the smaller of this share and its Brittle share
    /// (`brittle_discount`) counts.
    pub unit_doomed: f64,
    /// R3822000: the share of what the hero's coming Burn and Toxic ticks (`evaluate::coming_hero_ticks`)
    /// cost on `hero_value`'s curve that its side loses. For the enemy hero, the same share of that life
    /// also counts at `enemy_health`.
    pub hero_affliction: f64,
    /// An unseen hand card is valued as if it cost this.
    pub opponent_hand_cost: f64,
    /// A readable backrow card: backrowBase + backrowPerCost × queryCost(def).
    pub backrow_base: f64,
    pub backrow_per_cost: f64,
    /// R2490000: a Unit standing in the backrow is priced once, as the Unit the unit walk priced
    /// — the backrow walk skips it. Off, it keeps the old backrow price on top.
    pub standing_unit_priced_once: bool,
    /// A backrow card the seat cannot read (on the enemy's side of the ledger).
    pub enemy_face_down: f64,
    /// Per library card up to libraryComfort.
    pub library_card: f64,
    pub library_comfort: f64,
    /// R5455000: the share of what a Radiant mark or a `costMod` on a card of the seat's own library would be
    /// worth on that card in hand (`evaluate::library_marks_worth`). Below 1, since a deck card may never be
    /// drawn. Only a card that differs from its `knownAs` record counts, and the enemy's library is never read.
    pub library_marks: f64,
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
    /// R5413000: per crystal an infinite-mana card on a side's field will free it
    /// (`evaluate::infinite_mana_worth`), scaled by `next_turn_mana` and the card's nearness to waking.
    pub infinite_mana: f64,
    /// Per point of faceThreat(enemy) against the seat.
    pub threat_per_damage: f64,
    /// When faceThreat(enemy) >= the seat's life (`effective_life`, R964000), less the pool's coming loss
    /// in a Duos duel (R4188000).
    pub lethal_threat: f64,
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
    static_attack_flags_read: true,
    best_attack_order_past_taunts: true,
    exile_on_damage_read: true,
    pool_and_conversion_read: true,
    giga_cleave_read: true,
    // #4402: on. Its screen, 400 games on improve-dev against the control at 90cb03f196, read 200-200,
    // edge 0.0 (-0.028 to 0.028); inconclusive (R4319000): 8 decided of 200 (won 4, lost 4), 33 diverged;
    // its scene tests settle it (training/improve.md, A screen).
    strike_back_survival_read: true,
    // #4805: on. Its screen, 400 games on improve-dev against the control at cf1fb68fd9 with this flag off,
    // read 200-200, edge 0.0 (0.0 to 0.0); inconclusive (R4319000): 0 decided of 200 (won 0, lost 0), 1
    // diverged; its scene tests settle it (training/improve.md, A screen).
    splash_trample_read: true,
    // #4798: on. Its fork screen on improve-dev against the control at 61758a8b61 read 200 trunk games,
    // 0 forks, 0 live, edge 0.0 (-1.0 to 1.0); inconclusive (R4319000), the change altering no decision
    // there; its scene tests (crates/ai/tests/ai/reborn_body.rs) settle it (training/improve.md, A
    // screen). A deal screen started first was cut by the session's two-hour limit before its tally, with
    // nothing read, so the fork screen, which resumes after a cut, is its one screen.
    reborn_body_read: true,
    // #5228: on. Its screen, 400 games on improve-dev against the control at 50dd7c8e75, read 198-202, edge
    // -0.01 (-0.03 to 0.01); inconclusive (R4319000): 4 decided of 200 (won 1, lost 3), 29 diverged; its scene
    // tests (crates/ai/tests/ai/armor_wear.rs) settle it (training/improve.md, A screen). #5310 (R5310000, the
    // wear in `face_value`): its screen, 400 games on improve-dev against the control at 11514b5a66, read
    // 199-201, edge -0.005 (-0.027 to 0.017); inconclusive (R4319000): 5 decided of 200 (won 2, lost 3), 15
    // diverged; its scene tests (crates/ai/tests/ai/armor_wear.rs) settle it (training/improve.md, A screen).
    armor_wear_read: true,
    // #5229: on. Its screen, 400 games on improve-dev against the control at cce57d1033, read 201-199,
    // edge 0.005 (-0.028 to 0.038); inconclusive (R4319000): 11 decided of 200 (won 6, lost 5), 35
    // diverged; its scene tests settle it (training/improve.md, A screen).
    damage_rider_read: true,
    health: 1.0,
    armor_point: 0.8,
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
        // #841: untuned, conservative starts for the training lanes to move. R783000:
        // Ranged spares its attacks the strike back, as First Strike spares a kill's, but guards
        // nothing on defense, so half First Strike's worth.
        ranged: 0.5,
        // R783002: the reach Flying denies ground attackers is counted by `face_threat` and the reply
        // already, so on its own it is worth what Trample is.
        flying: 0.5,
        cloaked: 0.0,
        crater: 0.0,
        // R783012: Moonberry (S #21) and Prepare For Liftoff (S #144) print it, Sanctum lends it (R1869003)
        // and a Buff may give it (R2657005). It stays 0, so a play from the graveyard is priced in one
        // place: in the graveyard, at `graveyard_playable` of the card's hand price (#2928).
        flashback: 0.0,
        // #1602: off. At 1.0 its screen read 201-199, edge 0.005 (-0.005 to 0.015), which keeps nothing
        // (training/improve.md, A screen); inconclusive (R4319000): 1 decided of 200 (won 1, lost 0).
        windfury: 0.0,
        // #4761: an untuned start, as Immune to Spells': removal can't reach it either, nor can any
        // attack, though its owner's Spells can't buff it and it never defends. Its fork screen on
        // improve-dev, 200 trunk games, 6 forks, 2 live, edge 0.0 (0.0 to 0.0), no faults, vs control
        // 80415dd992: inconclusive (R4319000), 2 live forks; its scene tests
        // (crates/ai/tests/ai/evasive.rs) settle it.
        evasive: 1.0,
        // R5223001: by reasoning, unscreened (#5223 ran no screen). A Fragile unit's health past its first
        // point soaks no hit that damages it (R5236010: any such hit destroys it), and soaking damage is what
        // `health` prices, so each such point counts none of it: the whole share. Its first point still takes
        // a hit, as a 1-health body's does, and its scene tests (crates/ai/tests/ai/keyword_costs.rs) settle it.
        fragile: -1.0,
        // R5223001: by reasoning, unscreened (#5223 ran no screen). Unlucky X is Lucky X's opposite: the net
        // luck is Lucky less Unlucky (R5236020), so Lucky 1 and Unlucky 1 roll as no luck at all and their
        // entries cancel, `lucky` negated; its scene tests (crates/ai/tests/ai/keyword_costs.rs) settle it.
        unlucky: -0.2,
    },
    spell_damage: 0.5,
    brittle_discount: 0.5,
    animated_share: 0.5,
    hand_card: 1.0,
    hand_per_cost: AI_HAND_PER_COST,
    hand_cost_cap: 6.0,
    radiant_in_hand: 0.5,
    radiant_chaos_effect: 1.0,
    // #1143: an untuned start for the training lanes, as `animated_share` and `marked_share` are.
    radiant_face_share: 0.5,
    plague_counter: 0.5,
    grade_counter: 1.5,
    hand_cost_delta: 0.5,
    // #1086: untuned starts for the training lanes. A Jade step as a grade step, a mark as
    // `animated_share`, a Temporary card at Brittle 1's half, an extra turn about a turn's mana at
    // MAX_MANA (4 × unspent_mana) plus a draw.
    temporary_discount: 0.5,
    // R4154400: an untuned start, as Temporary's. At a half a dead (5) card (2.5) holds 1.25, under the
    // 1.6 an unseen card is priced at (`opponent_hand_cost`), so the Trade that swaps it reads as a gain.
    dead_tradable_discount: 0.5,
    // R4440002: an untuned start, as Temporary's and a dead Tradable card's. At a half a Spice in hand
    // (1.3) holds 0.65, so a cast with a crystal to spare gains 0.65 more than it did, and one that brings
    // only its Credits (8 of them, 0.24) gains where it lost: 0.24 + 0.8 (the crystal unspent_mana
    // prices) against 0.65, where it was against 1.3.
    credits_card_discount: 0.5,
    jade_step: 1.5,
    marked_share: 0.5,
    extra_turn: 5.0,
    // #1886: untuned starts for the training lanes. An extra-turn card in hand at half the turn it
    // owes once cast; a banked miss at about the 5 points of find chance it adds to each later scan
    // (ANOMALY_RADIANT_STEP + ANOMALY_PLAIN_STEP) times a find's worth, a 4-cost card in hand (2.2),
    // over a couple of scans.
    extra_turn_in_hand: 0.5,
    anomaly_miss: 0.2,
    market_credit: AI_HAND_PER_COST / MARKETPLACE_CREDITS_PER_MANA as f64,
    // #1722: untuned starts for the training lanes, as #1086's are. A start-of-turn effect as about
    // the two cards it adds over its holder's next two turns (2 × (hand_card + hand_per_cost ×
    // opponent_hand_cost)), an alternative win at its threshold as three lethal pressures, a doomed
    // hand at Temporary's half.
    start_of_turn_effect: 3.0,
    alt_win: 60.0,
    doomed_hand_discount: 0.5,
    // #2928: an untuned start, half a hand card: a card its owner may still play from the graveyard is
    // one more play, once, and only while its permission lasts. At 0.5 its screen read 202-198, edge 0.01
    // (-0.021 to 0.041), against the control (training/improve.md, A screen); inconclusive (R4319000):
    // 10 decided of 200 (won 6, lost 4).
    graveyard_playable: 0.5,
    // R3951100: an untuned start, half, as R2380000's shares are: the next play is judged by the element
    // the seat ends on only if no other card of its comes first. Issue #3951's scenes in
    // `tests/ai/feng_shui.rs` hold at 0.5.
    feng_shui_outlook: 0.5,
    // R3695001: half, as a turn's wait was for R2380000's shares until R5419000: a card beneath an own
    // Stack pile acts again only once the cards above it leave. #1506 had it off (at 0.5 and 1.0 its
    // screen read 200-200, edge 0.0, -0.024 to 0.024; inconclusive (R4319000): 6 decided of 200 (won 3,
    // lost 3)), so casting Drone Core X gained only its Shield Layer and
    // Hard on 7 crystals cast Genn or Greaser over it. At 0.5 the smoke gate read 19, 16 and 20 of 20,
    // as at 0, its screen against 0 read 200-200, edge 0.0 (0.0 to 0.0; inconclusive (R4319000): 0
    // decided of 200), and the sweep of the four Drone
    // Cores cast X once in Hard's 3 affordable pass-2 turns, where 0 cast it in none (R3695001).
    dormant_share: 0.5,
    dormant_card: 0.0,
    // R5419000: three quarters for each turn a Dormant card waits. Nothing reaches a Dormant card while it
    // waits (§6.1), so the share prices the delay alone, never its removal. At R2380000's untuned 0.5 a
    // base FvH #62 Tubbs counted an eighth of its 12/12, below its card in hand, and Hard played it 2
    // times in 30 playable pass-2 turns of the sweep of record. Its deal screen on improve-dev against
    // the control at 990c476a35: 400 games, 200-200, edge 0.000 (-0.024 to +0.024), 6 decided (3–3), 34
    // diverged; inconclusive (R4319000), so slumber.rs's r5419000_ scene test, which holds at 0.75,
    // settles it (training/improve.md, A screen).
    slumber_turn_share: 0.75,
    // R2380000: an untuned start for the training lanes, as #1886's are: an effect's wake at half.
    slumber_waiting_share: 0.5,
    // R2424000: an untuned start for the training lanes, as R2380000's shares are.
    death: 0.5,
    // R2477000: an untuned start for the training lanes, as R2424000's is. At 0.5 the smoke gate read
    // 20, 16 and 17 of 20; at 1.0, 19, 16 and 16, Hard against Easy on its floor of 16. #4448's fork
    // screen on improve-dev (--extend) at 1.0, against the control at 99a9c84d7f: 200 trunk games, 155
    // forks, 59 live, edge -0.001 (-0.024 to 0.023); reverted (training/improve.md, A screen).
    turn_hook: 0.5,
    // R2564000: an untuned start for the training lanes, as R2477000's is. At 0.5 the smoke gate read
    // 20, 16 and 20 of 20; at 0, 19, 16 and 20. #4448's fork screen on improve-dev (--extend) at 1.0,
    // against the control at 99a9c84d7f, turn_hook at 0.5 as its screen left it: 200 trunk games, 205
    // forks, 99 live, edge -0.002 (-0.032 to 0.027); reverted (training/improve.md, A screen).
    activation: 0.5,
    // R2688000: an untuned start for the training lanes, as R2564000's is. At 0.5 the smoke gate read
    // 20, 20 and 20 of 20; at 0, 20, 20 and 20. #5007 screened it at 1.0 (training/improve.md, A
    // screen): 400 games on improve-dev, 200-200, edge +0.000 (-0.031 to +0.031), 10 decided (5-5), 22
    // diverged vs control d7f8bbf22c, every game clean: inconclusive (R4319000), so its scenes settle it,
    // and those in `tests/ai/attack_hooks.rs` hold 0.5. Another arm is a screen of its own.
    attack_hook: 0.5,
    // R3064000: 1.0, not the untuned starts' 0.5: the slumber share already discounts the wait, and no
    // effect reaches a Dormant card, so its wake comes. At 0.5, as at 0, Medium ends its turn rather than
    // play a lone Imprisoned Ship Smith and plays a Felinor Token over Imprisoned Cosmality. At 1.0 the
    // smoke gate read 20, 19 and 20 of 20; at 0, 20, 19 and 20.
    awaken: 1.0,
    // R4648000: untuned starts for the training lanes, as R2688000's are: half of the evolution a card's
    // closeness reaches, and a card waiting on an event at a quarter of the way there. At 0.5 and 0.25 the
    // smoke gate read 20, 16 and 18 of 20.
    evolve: 0.5,
    evolve_event_share: 0.25,
    // R5247000: an untuned start, as R2688000's is: half of what one of each event a unit's text answers
    // gives. #5247 screened it at 0.5 (training/improve.md, A screen): 400 games on improve-dev, 203-197,
    // edge +0.015 (-0.007 to +0.037), 5 decided (4-1), 23 diverged vs control 69aeca9e0b, every game
    // clean: inconclusive (R4319000), so its scenes settle it, and those in `tests/ai/triggers.rs` hold
    // 0.5. Another arm is a screen of its own.
    trigger: 0.5,
    // R3822000: untuned starts. A point of damage still to come at half a point of health now, a hero's
    // coming life at half its cost on the curve, and a unit a tick kills at Brittle's own `brittle_discount`,
    // since both ends come at the same stage. At 0.5 the smoke gate read 20, 18 and 18 of 20; at 0, 19, 18
    // and 18. After #3574's sweep, #5006 screened `unit_affliction` at 1.0 (training/improve.md, A screen):
    // 400 games on improve-dev, 202-198, edge +0.010 (-0.021 to +0.041), 10 decided (6-4), 33 diverged vs
    // control 0f3e8f961e: inconclusive (R4319000), so its scenes settle it, and those in
    // `tests/ai/affliction_threat.rs` hold 0.5. At 1.0 a unit its first tick kills is worth the same at
    // every health, which R3822000's monotone test refuses. `unit_doomed` and `hero_affliction` are
    // unscreened, and another arm of any of the three is a screen of its own.
    unit_affliction: 0.5,
    unit_doomed: 0.5,
    hero_affliction: 0.5,
    opponent_hand_cost: 2.0,
    backrow_base: 1.5,
    backrow_per_cost: 0.8,
    standing_unit_priced_once: true,
    enemy_face_down: 2.0,
    library_card: 0.1,
    library_comfort: 10.0,
    // R5455000 (issue #5455): 0.5, untuned. A Radiant mark or a discount a line writes on a card of the seat's
    // own library (core #42 Selective Breeding, core #28, FvH #114 Kethspiracy's Radiant face) counts at half
    // what it would on the card in hand, since the card may never be drawn. Its scenes
    // (crates/ai/tests/ai/library_marks.rs): with Breeding and a 2/2 in hand over ten 3/3s, Breeding is cast on
    // 0 of 6 seeds at 0, 2 at 0.25, and 6 at 0.5 and at 0.9; over ten (3) Spells the 2/2 is played on all 6 at
    // each of those. Its screen, 400 games on improve-dev against the control fc45bb5360, read 200-200, edge 0.0
    // (-0.024 to +0.024); inconclusive (R4319000): 6 decided of 200 (won 3, lost 3), 18 diverged; its scene tests
    // settle it (training/improve.md, A screen). 0 turns it off (GREEDY_EVAL).
    library_marks: 0.5,
    unspent_mana: 0.8,
    // R3695000: a crystal Floated toward a Float-discount card still above the crystals counts as one
    // left unspent does, the least issue #3695 allows: on such a crystal the line nets the card's
    // `hand_cost_delta` and no more. The smoke gate read 19, 16 and 20 of 20 at 0.8 as at 0, and Drone
    // Core X's pass-1 sweep 2 casts at Easy where 0 had 1; at 2.4 it read none at Hard in 4 affordable
    // turns (R3695000).
    float_discount: 0.8,
    // R1224: a debt counts as unspent mana does.
    owed_mana: 0.8,
    // #1224: untuned starts: a crystal a coming refresh will or will not give counts as one left
    // unspent does.
    lost_refresh: 0.8,
    next_turn_mana: 0.8,
    // R5122000 (issue #5122): 1.0. A price hike on the opponent's coming turn (Cost Injection, Total
    // Compromise, Root Kit, Alignment Tax) counts in coming_refreshes against that player's next-turn
    // crystals. At 1.0 its screen, 400 games on improve-dev against the control, read 200-200, edge
    // 0.0 (-0.024 to 0.024); inconclusive (R4319000): 0 decided of 200 (won 0, lost 0), 0 diverged;
    // its scene tests settle it (training/improve.md, A screen). 0 turns it off (GREEDY_EVAL).
    cost_hike: 1.0,
    // R5246000 (issue #5246): 0.5, a crystal's `hand_cost_delta`, the price of the same dearer card in the
    // seat's own hand. Each Nerf a line leaves on an enemy hand card (IA #137 Patch Tuesday Exploit, IA #233
    // Model Collapse) counts against that player. Its screen, 400 games on improve-dev against the control
    // 593066692e (`random_targets` at 0), read 201-199, edge +0.005 (-0.005 to +0.015); inconclusive (R4319000):
    // 1 decided of 200 (won 1, lost 0), 8 diverged; its scene tests settle it (training/improve.md, A screen).
    // 0 turns it off (GREEDY_EVAL).
    enemy_hand_nerf: 0.5,
    // R5246000 (issue #5246): 1.0, five eighths of the 1.6 an unseen card is priced at. A misfire waiting on a
    // side's next Spell (IA #130 Prompt Injection) counts against that side. Its screen, 400 games on improve-dev
    // against the control 593066692e (`enemy_hand_nerf` at 0), read 200-200, edge 0.0 (0.0 to 0.0);
    // inconclusive (R4319000): 0 decided of 200 (won 0, lost 0), 0 diverged; its scene tests settle it
    // (training/improve.md, A screen). 0 turns it off (GREEDY_EVAL).
    random_targets: 1.0,
    // R5353000 (issue #5353): 2.0, about a two-crystal play, untuned. Each play the opponent's coming turn
    // loses to Locks on its empty unit zones (Meditative #98 Showdown, IA #125 Zone Lock, S #3 Meteor) counts
    // against that player, at next-turn crystals' worth. Its fork screen on improve-dev against the control
    // at 409e6785d7 read 200 trunk games, 7 forks, 2 live, edge +0.188 (-0.150 to +0.525); inconclusive
    // (R4319000), so its scene tests (crates/ai/tests/ai/zone_lock.rs) settle it (training/improve.md, A
    // screen). 0 turns it off (GREEDY_EVAL).
    enemy_zone_lock: 2.0,
    // R5413000 (issue #5413): 2.0, untuned. Each crystal an infinite-mana card on a side's field (S+ #56 Impact
    // Reactor) will free it, its hand's cost above its maximum mana, counts for that side at next-turn crystals'
    // worth, shared by the Dormant turns the card has left. Its scenes (crates/ai/tests/ai/infinite_mana.rs) pass
    // from 0.5 to at least 4.0; at 0.25 a 4/4 beats the Reactor beside 21 crystals of 7-drops on every seed. Its
    // screen, 400 games on improve-dev against the control b5f64a3db3, read 200-200, edge +0.000 (+0.000 to
    // +0.000); inconclusive (R4319000): 0 decided of 200 (won 0, lost 0), 1 diverged; its scene tests settle it
    // (training/improve.md, A screen). 0 turns it off (GREEDY_EVAL).
    infinite_mana: 2.0,
    threat_per_damage: 0.4,
    lethal_threat: 150.0,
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

/// R5353000 (issue #5353): the most plays a coming turn is read to make, which Locks on its empty unit
/// zones can cost it (`evaluate::locked_unit_plays`). Start at 2.
pub const AI_LOCKED_PLAYS: i32 = 2;
const _: () = assert!(AI_LOCKED_PLAYS >= 1);

/// R5413000 (issue #5413): the fewest crystals an infinite-mana card is read to free a side
/// (`evaluate::infinite_mana_freed`), one unseen card's price (`AI_EVAL.opponent_hand_cost`): an empty
/// hand still draws.
pub const AI_INFINITE_MANA_MIN_FREED: f64 = 2.0;
const _: () = assert!(AI_INFINITE_MANA_MIN_FREED >= 0.0);
const _: () = assert!(AI_EVAL.infinite_mana >= 0.0);
const _: () = assert!(AI_EVAL.library_marks >= 0.0 && AI_EVAL.library_marks < 1.0);

/// R5223001: the health a Fragile unit's worth keeps whole (`keyword.fragile` takes the rest): its first point,
/// which takes the one hit that damages it, as a 1-health body's does.
pub const AI_FRAGILE_KEPT_HEALTH: i32 = 1;

/// R3822000: the ticks over which the evaluation reads Burn and Toxic (`evaluate::afflicted`,
/// `evaluate::coming_hero_ticks`): Toxic, which never fades, over its controller's next four turn starts;
/// a Burn, which hits once at the end of the turn and is gone (R4154000), on the first alone.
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

/// R4154402: the cards whose turn hooks destroy every permanent with a Plague Counter that the player whose
/// turn starts controls (Classic #62 Living Bomb, R400): its start-of-turn hook its controller's, its
/// start-of-the-opponent's-turn hook the other side's. While one holds such a hook, a Plague Counter on a
/// permanent that hook reaches is a destroy waiting (`evaluate::plague_doomed`), and the move order tries a
/// placement prompt's enemy permanents first (`candidates::plague_aims_first`).
pub const AI_PLAGUE_BOMBS: &[&str] = &["classic-062"];

/// R4783040: the cards the AI keeps for a last resort (issue #4783): Classic #37 Last Hurrah, which draws its
/// whole deck, the hand cap burning the rest, and Stinkyscape+ #79 A Glimpse into the Endless Sea, which
/// exiles its deck and every permanent for a countdown to a win. The search prices either far above what it
/// costs (a fatigue draw counts nothing, `AI_EVAL.fatigue_draw`, and a countdown to a win counts a share of the
/// win, R3696000), so a play of one is a candidate only while the seat's times are dire or it has no other
/// play (`candidates::hold_last_resorts`).
pub const AI_LAST_RESORT: &[&str] = &["classic-037", "stinkyscapeplus-079"];

/// R4783040: the cards of `AI_LAST_RESORT` the seat may also play while it holds a way to put cards back into
/// its deck (`candidates::refills_own_deck`): A Glimpse into the Endless Sea, which empties it.
pub const AI_LAST_RESORT_REFILLED: &[&str] = &["stinkyscapeplus-079"];

/// R4783040: the life at or under which the seat's times are dire and it may play a last-resort card, a
/// third of a hero's starting `HERO_HEALTH`: one Feng Shui punishment (`FENG_SHUI_DAMAGE`) from dead.
pub const AI_LAST_RESORT_DIRE_LIFE: i32 = HERO_HEALTH / 3;

/// R5691020: the cards whose start-of-turn text Tributes them unless a condition holds, and whose field glow
/// (R195, the script's `conditionMet` on the field) lights while it fails (issue #5691): Classic+ #18
/// Gullible Treatler, Tributed at its controller's start of turn unless they control a Field Spell or Trap,
/// on its Radiant face unless any player does. A play of one is a candidate only while that glow, read as if
/// the card stood on the seat's field now, is off (`candidates::hold_doomed`); its Trade stays one.
pub const AI_HELD_WHILE_DOOMED: &[&str] = &["classicplus-018"];

/// R5691021: the cards the AI holds back unless a card of its hand would give a Unit Taunt or more stats
/// (`candidates::supports_in_hand`) or it has no other card to play (issue #5691): Felinors vs Humans #37
/// Old Grum, a 20/20 GIGA that never takes Defense Position and is summoning sick until it is Reborn, so
/// alone it neither attacks nor draws an attack (`candidates::hold_unsupported`).
pub const AI_HELD_UNSUPPORTED: &[&str] = &["felinorsvshumans-037"];

/// R5888008: the Tradable cards the AI counts dead in hand until something frees them
/// (`candidates::frees_held`): Felinors vs Humans #37 Old Grum.
pub const AI_TRADED_UNFREED: &[&str] = &["felinorsvshumans-037"];

/// R4783041: the card a Feng Shui's Activate adds to its controller's hand, Meditative #39.1 Auspicious Rock
/// (水), Radiant on the Radiant face. While a Feng Shui of the seat's own acts, the one its next turn's
/// Activate adds is a card its next play may be (`evaluate::feng_shui_outlook`), and a play that leaves an
/// element generating a card of its hand bridges to it (`candidates::Auspice::Bridge`).
pub const AI_FENG_SHUI_ROCK: &str = "meditative-039-1";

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
/// spend: one per turn hook of each card on either board the seat can read with one, and a spawn
/// (three nodes on a full unit row) more per own hand Unit or Field Spell with one. 24, as the Death
/// probes', for a board with a few engines on both sides and the hand's.
pub const AI_TURN_HOOK_PROBE_NODES: usize = 24;

/// R2564000, R2603000: the most nodes a decision's activation probes (`evaluate::activation_prices`)
/// spend: two turn ends and `AI_REPLY.visible_activations` uses for each of about four cards, units and
/// face-up backrow cards together.
pub const AI_ACTIVATION_PROBE_NODES: usize = 20;

/// R3575400, R3575404: the most nodes a decision's re-keyed Activate probes
/// (`evaluate::activation_prices`) spend: the seat's own hand cards with an ability, and its own Dormant
/// cards acting for their awakening, whose price is keyed by the card as the seat holds it now. A spawn
/// (two nodes on a full unit row) for a hand card, then two turn ends and `AI_REPLY.visible_activations`
/// uses, for each of about two such cards. A slice of its own beside `AI_ACTIVATION_PROBE_NODES`, so a
/// hand full of Activates cannot starve the board's prices.
pub const AI_HAND_ACTIVATION_PROBE_NODES: usize = 16;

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

/// R5247000: the most nodes a decision's trigger probes (`evaluate::trigger_prices`) spend: two (the
/// unit's and its hookless twin's) per staged summon, play or hit its text answers, three per staged death
/// (the victim's spawn, then two destroys), and a spawn more per own hand Unit: about three engines, on
/// either field or in the seat's hand.
pub const AI_TRIGGER_PROBE_NODES: usize = 24;

/// R5247000: the Unit the trigger probes summon, play and destroy, Core #8 Mr. Vanilla, a (1) 4/4 with no
/// text, so nothing but the unit priced answers its arrival or its death.
pub const AI_TRIGGER_PROBE_UNIT: &str = "core-008";

/// R5247000: the Spell the trigger probes cast for the unit's opponent, Core #10 Rapid Replenish, cast
/// Vanilla, so its own text runs nothing.
pub const AI_TRIGGER_PROBE_SPELL: &str = "core-010";

/// R5247000: the damage the trigger probes deal the unit itself, the least hit there is.
pub const AI_TRIGGER_PROBE_DAMAGE: i32 = 1;

/// The greedy baseline's own evaluation (baselines.rs): AI_EVAL exactly as it stood when the quality
/// gates were fixed on the seed series `gate:v2`, frozen here, so tuning AI_EVAL changes the AI and never
/// its yardstick. Every term and keyword AI_EVAL gained after that (R346, #1602, #1886, …) is 0 here, and
/// each flag that opts into a later reading (`defense_own_taunt_kept`, `deft_defense_attacks`,
/// `gauntlet_bars_face_attacks`, `standing_unit_priced_once`, `brittle_crumbles_before_swing`,
/// `affliction_kills_before_swing`, `frozen_sick_before_swing`, `kept_sick_read`, `static_attack_flags_read`,
/// `best_attack_order_past_taunts`, `exile_on_damage_read`, `pool_and_conversion_read`,
/// `giga_cleave_read`, `strike_back_survival_read`, `splash_trample_read`, `reborn_body_read`,
/// `armor_wear_read`, `damage_rider_read`) is off.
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
    static_attack_flags_read: false,
    best_attack_order_past_taunts: false,
    exile_on_damage_read: false,
    pool_and_conversion_read: false,
    giga_cleave_read: false,
    strike_back_survival_read: false,
    splash_trample_read: false,
    reborn_body_read: false,
    armor_wear_read: false,
    damage_rider_read: false,
    health: 1.0,
    armor_point: 0.8,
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
        evasive: 0.0,
        fragile: 0.0,
        unlucky: 0.0,
    },
    spell_damage: 0.0,
    brittle_discount: 0.0,
    animated_share: 0.0,
    hand_card: 1.0,
    hand_per_cost: 0.3,
    hand_cost_cap: 6.0,
    radiant_in_hand: 0.5,
    radiant_chaos_effect: 0.0,
    radiant_face_share: 0.0,
    plague_counter: 0.0,
    grade_counter: 0.0,
    hand_cost_delta: 0.0,
    temporary_discount: 0.0,
    dead_tradable_discount: 0.0,
    credits_card_discount: 0.0,
    jade_step: 0.0,
    marked_share: 0.0,
    extra_turn: 0.0,
    extra_turn_in_hand: 0.0,
    anomaly_miss: 0.0,
    market_credit: 0.0,
    start_of_turn_effect: 0.0,
    alt_win: 0.0,
    doomed_hand_discount: 0.0,
    graveyard_playable: 0.0,
    feng_shui_outlook: 0.0,
    dormant_share: 0.0,
    dormant_card: 0.0,
    slumber_turn_share: 0.0,
    slumber_waiting_share: 0.0,
    death: 0.0,
    turn_hook: 0.0,
    activation: 0.0,
    attack_hook: 0.0,
    awaken: 0.0,
    evolve: 0.0,
    evolve_event_share: 0.0,
    trigger: 0.0,
    unit_affliction: 0.0,
    unit_doomed: 0.0,
    hero_affliction: 0.0,
    opponent_hand_cost: 2.0,
    backrow_base: 1.5,
    backrow_per_cost: 0.8,
    standing_unit_priced_once: false,
    enemy_face_down: 2.0,
    library_card: 0.1,
    library_comfort: 10.0,
    library_marks: 0.0,
    unspent_mana: 0.8,
    float_discount: 0.0,
    owed_mana: 0.0,
    lost_refresh: 0.0,
    next_turn_mana: 0.0,
    cost_hike: 0.0,
    enemy_hand_nerf: 0.0,
    random_targets: 0.0,
    enemy_zone_lock: 0.0,
    infinite_mana: 0.0,
    threat_per_damage: 0.4,
    lethal_threat: 150.0,
    pressure_per_damage: 0.5,
    lethal_pressure: 20.0,
    answerable_threat: 0.3,
    lethal_on_board: 20.0,
    closing_from: 10.0,
    closing_weight: 3.0,
};

/// The opponent's reply that the best lines are scored after (reply.rs, SPEC §9.9). `AI_REPLY`'s shape.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiReply {
    /// Engine steps one reply's turn may take: plays, Activates, switches, attacks, prompt answers and
    /// its own endTurn. R4810000: a turn whose steps run out with the opponent still on turn is ended
    /// in up to `close_steps` more.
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
    /// Plays of cards the line put in the opponent's hand that one reply step tries, in move order.
    pub known_plays: i32,
    /// Activations of cards the seat can see on the field that one reply step tries, in reply.rs
    /// `ordered_tries`' order.
    pub visible_activations: i32,
    /// The opponent's value per point of damage its attack would deal the seat's hero.
    pub face_per_damage: f64,
    /// Per point an attack deals a unit it does not kill.
    pub chip_per_damage: f64,
    /// The share of a cleaved neighbour's payoff the reply counts (R63): a killed neighbour at
    /// this share of its `unit_worth`, a popped neighbour shield at this share of the Divine
    /// Shield weight. Board-dependent kills only — the Cleave body itself stays priced by
    /// `AI_EVAL.keyword.cleave`.
    pub cleave_share: f64,
    /// R4792000: an attack whose target the engine draws (`RANDOM_ATTACK_TARGET`, while a Mayor acts,
    /// R1200) is worth the mean of a hit on each target it draws from (`candidates.rs` `drawn_attack`),
    /// in the reply and in the move order, and counts in `lethal::ready_gap` only when the enemy hero is
    /// its only target; false prices it at nothing and counts it on the hero, as before.
    pub drawn_attacks: bool,
    /// #1696: switches to Defense Position that one reply step tries once no attack is worth making,
    /// of the opponent's units in Attack Position whose switch `legal_actions` lists, in that order.
    /// R4187000: also the most walls (`wall_switches`) a step facing lethal weighs against its best attack.
    pub defense_switches: i32,
    /// R4433000: switches back to Attack Position that one reply step tries once no attack is worth
    /// making, of the opponent's units in Defense Position without Deft whose switch `legal_actions`
    /// lists, in that order, after the `defense_switches` tries and weighed with them; 0 turns them off.
    pub attack_switches: i32,
    /// #1995: per turn a countdown (R1181000) still waits past its owner's next turn start, the share
    /// of a line's second score, the one with every countdown fired at the seat's next turn start, that
    /// `reply_score` blends in: `first + share^wait · (second − first)`.
    pub countdown_share: f64,
}

/// The opponent's reply that the best lines are scored after (reply.rs, SPEC §9.9).
pub const AI_REPLY: AiReply = AiReply {
    max_steps: 12,
    // R4810000: 6, so the 12 steps keep one attack for each of the engine's `UNIT_ZONES` (5) Units and
    // the endTurn. With `close_steps` its screen, 400 games on improve-dev against the control at
    // e3fe5705e3, read 199-201, edge -0.005 (-0.022 to 0.012); inconclusive (R4319000): 3 decided of 200
    // (won 1, lost 2), 17 diverged, every game clean; its scene tests settle it (training/improve.md,
    // A screen).
    play_steps: 6,
    // R4810000: 3, the endTurn and two prompts its turn's end may open.
    close_steps: 3,
    reserve_steps: 5,
    known_plays: 8,
    visible_activations: 4,
    face_per_damage: 1.0,
    chip_per_damage: 0.3,
    cleave_share: 1.0,
    // R4792000: on. Its fork screen, on improve-dev against the control at 798bc44a80: 200 trunk games, 12
    // forks, 6 live, edge -0.039 (-0.157 to 0.079), inconclusive (R4319000), every game clean; its scene
    // tests (candidates.rs's and reply.rs's r4792000_ tests) settle it (training/improve.md, A screen).
    drawn_attacks: true,
    // #1696: on. Its screen read 199-199 with deal 136 aborted at the action cap in both seatings (the
    // parent aborts it against itself too), edge 0.0 (-0.057 to 0.057), every other game clean
    // (training/improve.md, A screen); about 34 decided (17-17, R4319000); 0 turns it off.
    defense_switches: 4,
    // R4433000: on. Its screen, 400 games on improve-dev against the control at 7201a2687e, read 198-202,
    // edge -0.01 (-0.044 to 0.024); inconclusive (R4319000): 12 decided of 200 (won 5, lost 7), 66
    // diverged, every game clean; its scene tests settle it (training/improve.md, A screen). 0 turns it
    // off.
    attack_switches: 4,
    // #1995: 0.5. #4286's screens (training/improve.md, A screen), each 400 games on improve-dev against
    // the 0.5 control at ae977ece3e, kept no other value: 0 read 200-200, edge 0.0 (-0.02 to 0.02),
    // inconclusive (R4319000), 4 decided of 200 (won 2, lost 2); 0.25 read 200-200, edge 0.0
    // (-0.014 to 0.014), inconclusive (R4319000), 2 decided of 200 (won 1, lost 1). 0.75 and 1.0
    // were not screened: at either, the AI casts
    // Supply Drop before a Vanilla in meditative_plus.rs's R3696000 and R4159000 test.
    countdown_share: 0.5,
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
    /// bonus (R181) and its copies of The Coin (`OPENING_COINS`, R244); a mana curve's seat reads its curve
    /// at this turn (R6063000) and a seat whose handicap sets its Coins counts those (R6063002).
    pub early_turn: i32,
    /// A hand without an early play keeps at most this many of its cheap cards, the cheapest, of equal
    /// cost those `hand_card_value` prices highest (R4110000), so the redraw digs for one.
    pub keep_without_early: usize,
}

/// #993: the curve the AI's mulligan keeps its cheap cards to (`mulligan_keep_curved`). The greedy
/// baseline's mulligan never reads it.
pub const AI_MULLIGAN_CURVE: AiMulliganCurve = AiMulliganCurve {
    on: true,
    first_turn_max_cost: 1,
    max_first_turn: 2,
    early_turn: 2,
    keep_without_early: 1,
};

/// R3936000: what a Tribute card's units add to its mulligan cost (`mulligan_cost`): a card that asks
/// for X units to sacrifice costs the AI's mulligan at least X plus this, the turn after one unit a turn
/// has laid X down. The greedy baseline's mulligan never reads it.
pub const AI_MULLIGAN_TRIBUTE_ALLOWANCE: i32 = 1;

/// `AI_DETERMINIZE`'s shape.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiDeterminize {
    /// Catalog ids never sampled into a hidden slot: #98 keeps its rolled power in memory (R43). Ids,
    /// not indexes, since an index repeats across sets (B2.2, R387).
    pub exclude_def_ids: &'static [&'static str],
}

pub const AI_DETERMINIZE: AiDeterminize = AiDeterminize {
    exclude_def_ids: &["core-098"],
};

/// R1390: the soft gate. The sets the AI's randomized decks are never dealt from, whatever ships or a
/// thread previews (R1420): `build_ai_deck`'s default `gated_sets`, while a player's random deck
/// (`gated_sets: Some(vec![])`) is dealt from every set. A lean on a gated set leans on the newest
/// ungated set instead. Meditative was gated until #732 (MN08 of #496), Stinkyscape from #1884 until
/// #1885's sweep (R1885000), and Stinkyscape+ from its release (#3573) until fullsend 2's sweep (#3574,
/// R3574000) measured the AI on it, and Felinors vs Humans from its release (wave 1, #5222, R5222000)
/// until wave 2's sweep of record (#5223, R5223002) measured the AI on it. Stinkyscape++ is gated from its
/// release (wave 1, #5677, R5677000) until wave 2's sweep of record (#5678) measures the AI on it.
pub const AI_DECK_GATED_SETS: &[SetName] = &[SetName::StinkyscapePlusPlus];

/// The most times the AI plays one card (one instance) in a turn; past it the card is no candidate
/// until the next turn. Only a card that comes back after each play reaches it: a (0) Spell castable
/// again from the graveyard (Classic #90 In Too Deep's reward) scored a little better each cast than
/// ending the turn, so the AI cast it until the match's action cap (#1885).
pub const AI_SAME_CARD_PLAYS_PER_TURN: usize = 3;

/// R5224001: the most cards the AI plays in one turn, whatever their instances (`turnLog.cardsPlayed`);
/// past it no play is a candidate until the next turn, and the turn's attacks, abilities and End turn are
/// left. `AI_SAME_CARD_PLAYS_PER_TURN` caps one instance, so a card that hands back a fresh copy of itself
/// as it is played dodges it: S+ #83 Offworld Replicant, Stacked on its own lane while IA #72 Overclock to
/// Infinity made every card cost (0), evolved and added a new Replicant to the hand each play, each play
/// scoring a little better than ending the turn, and the Hard AI played 559 of them in one turn, to the
/// sweep's action cap (FvH #144 Plagiarized: Doomsday Clock's `timeout` ban, game
/// `sweep:hard:felinorsvshumans-144:radiant:6`). A backstop sized as every card the largest hand holds
/// (`HAND_CAP_MAX`) played the most times one card may be: a turn that plays its hand, refills it and
/// plays it again comes nowhere near it, and only a loop reaches it. Unscreened (training/improve.md, A
/// screen): it changes only a turn that has played 42 cards, so plays_per_turn.rs's tests settle it.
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

#[cfg(test)]
mod tests {
    use super::*;

    /// `KeywordWeights::of` answers each kind the entry its wire name (`KeywordKind::as_str`) names
    /// in the table's serde form, and `None` for a kind with no entry. The values are made up, each
    /// its own, so a dropped or swapped arm shows; the weights stay the training lanes'.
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
}
