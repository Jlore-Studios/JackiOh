//! `cargo jackioh fused-pairs [--pair <body>+<text>] [--day N] [--pairs N]` (#2381): each card whose text
//! has a Death, a trigger, a start- or end-of-turn hook, an aura or a fused hook (Field Spells and Traps
//! too) fused onto each fusable Unit, and played until the board settles. A random game meets a given
//! pair by luck, and such pairs were some of a month's worst bugs (#1562, R1121000; #998; R1884003;
//! R1884004; R2197005; R1850000).
//!
//! The body (a `FUSABLE_UNITS` card: no token, no Immutable card, R23, R4353000) takes the text as R77 has it
//! (`fused_into`, R179), plays a fixed script then `PAIR_TURNS` random-policy turns under the invariant
//! monitor and the fuzz's growth bounds, and fails on a panic, an engine cap (the loop cap's `loopCapped`
//! among them, R3925000), a breach, runaway growth, an unanswerable prompt or `PAIR_STEP_BOUND` actions.
//! The daily run plays `daily_pair_count` pairs, `DAILY_PAIR_CYCLE_DAYS` days to the whole walk, drawn
//! from the day's number; a pull request a stride sample of `PR_PAIRS`, the pinned pairs and a planted
//! looping text that must fail. The clock only picks the day's pairs: a pair's game comes from its ids
//! alone, so `--pair` plays a failure again on any day.
//!
//! The pairs grow as texts times bodies, so a fixed-size sample covers a shrinking share. A pull
//! request's `fuzz` gate therefore also plays every pair with a card it changed as its body or its text
//! (`play_changed`, #3113), and the daily sample is a fixed share of the pairs (`daily_pair_count`).
//!
//! ```text
//! cargo jackioh fused-pairs                                    # today's sample
//! cargo jackioh fused-pairs --day 20755 --pairs 500            # another day's, another size
//! cargo jackioh fused-pairs --pairs 100000                     # every pair
//! cargo jackioh fused-pairs --pair traininggrounds-030+stinkyscape-112
//! cargo test -p jackioh-tools --bin jackioh fused_pairs                        # a pull request's
//! cargo test -p jackioh-tools --bin jackioh fused_pairs -- --ignored --nocapture   # the daily one
//! ```

use std::collections::BTreeSet;
use std::panic::{self, AssertUnwindSafe};
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, bail};
use jackioh_cards::{CATALOG, register_all};
use jackioh_engine::scripts::registered_entry;
use jackioh_engine::subsystems::{self, FuseArgs};
use jackioh_engine::testkit::{
    EngineSink, InvariantMonitor, create_invariant_monitor, json, new_instance, preview_every_set, scenario,
};
use jackioh_engine::{
    AI_PLAYOUT_STEP_CAP, Action, ActionBody, AttackHealth, GameEvent, GameState, PLAYER_IDS, PlayerId, Rng,
    Script, Selection, Zone, find_instance, legal_actions, reduce, seat_to_act,
};
use rayon::prelude::*;

use crate::agent::panic_message;
use crate::classify::family;
use crate::fuzz::{FUSABLE_UNITS, acting_card, growth_breach, is_immutable, weigh};

/// The random-policy turns a pair plays after its fixed script.
const PAIR_TURNS: i32 = 6;

/// The actions one pair may take: `PAIR_TURNS` turns of the AI's playout cap each, so it fires only on a
/// turn that never ends, like R1884003's loop.
const PAIR_STEP_BOUND: usize = PAIR_TURNS as usize * AI_PLAYOUT_STEP_CAP;

/// Days the daily samples take to cover every pair once, in expectation (#3113). The pairs grow as texts
/// times bodies, so the day's sample is this share of them, not a count.
const DAILY_PAIR_CYCLE_DAYS: usize = 28;

/// Pairs a day's sample plays out of `total` (#2381, #3113): a fixed share, so a card joining the walk
/// does not lengthen the days between one pair's turns.
fn daily_pair_count(total: usize) -> usize {
    total.div_ceil(DAILY_PAIR_CYCLE_DAYS)
}

/// The most pairs a pull request plays for its changed cards (#3113): one text meets every fusable
/// Unit, so the cap is shared per family (`changed_sample::sample`).
const CHANGED_PAIRS_MAX: usize = 600;

/// The seconds in a day, in which `today` counts the clock.
const SECONDS_PER_DAY: u64 = 86_400;

/// What a body printed at 0 health stands with, as an X Unit is summoned with one: without it Classic+
/// #69 Buff Billy and the Dormant Starship die in the setup, before anything is fused onto them.
const STANDING_STATS: AttackHealth = AttackHealth { attack: 1, health: 1 };

/// Seat 1's Spell in the fixed script: Stockpile, no target.
const P1_SPELL: &str = "core-005";

/// Seat 2's Spell in the fixed script: Hit Job, "Destroy a Unit", cast at the fused Unit.
const P2_SPELL: &str = "core-016";

/// The card on seat 2's board and in both hands: Core's Vanilla, with no text of its own.
const VANILLA: &str = "core-008";

/// What both libraries hold, so a draw has a card to take.
const LIBRARY: [&str; 4] = ["core-008", "core-011", "core-019", "core-005"];

/// A pair the sweep knows fails, and the open issue that owns its fix. The fix removes the entry, so the
/// list only shrinks, as the fuzz's `POOL_EXCLUSIONS` does; the pair leaves `all_pairs`.
pub struct KnownOpen {
    /// The Unit the text is fused onto.
    pub body: &'static str,
    /// The card whose text is fused.
    pub text: &'static str,
    pub issue: u32,
    pub why: &'static str,
}

/// Every pair known to fail, each with its open issue.
pub const KNOWN_OPEN: &[KnownOpen] = &[];

/// Whether `script` has a text a fusion carries onto a Unit: a Death, a trigger, a start- or end-of-turn
/// hook, an aura or a fused hook.
fn has_fused_text(script: &Script) -> bool {
    script.death.is_some()
        || script.start_of_turn.is_some()
        || script.end_of_turn.is_some()
        || script.aura.is_some()
        || script.fused_into.is_some()
        || !script.triggers.is_empty()
}

/// The cards whose text a pair fuses: every card with a fused text on either face (a Spell, Trap, Field
/// Spell or token included), no Immutable one (R23). Sorted by catalog id.
pub static FUSED_TEXTS: LazyLock<Vec<String>> = LazyLock::new(|| {
    register_all();
    let mut texts: Vec<String> = CATALOG
        .iter()
        .filter(|(_, def)| !is_immutable(def))
        .filter(|(id, _)| {
            registered_entry(id)
                .is_some_and(|entry| has_fused_text(&entry.base) || has_fused_text(&entry.radiant))
        })
        .map(|(id, _)| id.clone())
        .collect();
    texts.sort();
    texts
});

/// Every pair, body-major, but the `KNOWN_OPEN` ones.
fn all_pairs() -> Vec<(String, String)> {
    FUSABLE_UNITS
        .iter()
        .flat_map(|body| FUSED_TEXTS.iter().map(move |text| (body.clone(), text.clone())))
        .filter(|(body, text)| {
            !KNOWN_OPEN
                .iter()
                .any(|open| open.body == body && open.text == text)
        })
        .collect()
}

/// Every pair with a card of `changed` as its body or its text, a token as its own family and any other
/// card as itself (R1365000), in `all_pairs`' order (#3113).
fn pairs_holding(changed: &[String]) -> Vec<(String, String)> {
    let families: BTreeSet<String> = changed.iter().map(|id| family(id)).collect();
    all_pairs()
        .into_iter()
        .filter(|(body, text)| families.contains(&family(body)) || families.contains(&family(text)))
        .collect()
}

/// `pairs_holding` capped per changed family at `max`, its total, and the families left out.
fn changed_pairs(changed: &[String], max: usize) -> (Vec<(String, String)>, usize, Vec<String>) {
    let holding = pairs_holding(changed);
    let total = holding.len();
    let families: BTreeSet<String> = changed.iter().map(|id| family(id)).collect();
    let held: Vec<((String, String), Vec<String>)> = holding
        .into_iter()
        .map(|pair| {
            let held: Vec<String> = [family(&pair.0), family(&pair.1)]
                .into_iter()
                .filter(|held| families.contains(held))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            (pair, held)
        })
        .collect();
    let (sample, omitted) = crate::changed_sample::sample(held, max);
    (sample, total, omitted)
}

/// Plays the fused pairs of the cards a pull request changed (#3113), up to `CHANGED_PAIRS_MAX`: prints
/// how many it played and, when a pair failed, its report, and fails.
pub(crate) fn play_changed(changed: &[String]) -> anyhow::Result<()> {
    register_all();
    let (sample, total, omitted) = changed_pairs(changed, CHANGED_PAIRS_MAX);
    if sample.is_empty() {
        println!("changed fused pairs: none, no changed card is a fusable Unit or has a text to fuse");
        return Ok(());
    }
    let (failures, actions) = tally_pairs(play_pairs_watched(&sample));
    println!(
        "changed fused pairs: played {} of {total} ({actions} actions), {} failed{}",
        sample.len(),
        failures.len(),
        crate::changed_sample::omitted_suffix(&omitted)
    );
    if !failures.is_empty() {
        println!("{}", report(&failures));
        bail!(
            "{} of {} changed fused pairs failed",
            failures.len(),
            sample.len()
        );
    }
    Ok(())
}

/// `size` of the pairs, in the order `day` shuffles them to: one day's sample, the same on every call.
fn daily_sample(day: u64, size: usize) -> Vec<(String, String)> {
    let mut rng = Rng::new(&format!("jackioh-fused-pairs-day-{day}"), 0);
    rng.shuffle(&all_pairs()).into_iter().take(size).collect()
}

/// Today's number: the days since the epoch. The one reading of the clock here and in the daily runs'
/// weeks (`fuzz.rs`, R9227000), which only picks the pairs or the seeds.
pub(crate) fn today() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() / SECONDS_PER_DAY)
}

/// The seed of the pair's game, from its ids alone.
fn pair_seed(body: &str, text: &str) -> String {
    format!("jackioh-fused-pair-{body}+{text}")
}

/// A stage a pair failed in, and what it found.
type Broke = (&'static str, String);

/// One pair that failed.
#[derive(Debug)]
pub struct PairFailure {
    body: String,
    text: String,
    stage: &'static str,
    message: String,
}

impl PairFailure {
    /// Both ids, the seed, the stage and what it found, and the command that plays the pair alone.
    fn report(&self) -> String {
        format!(
            "fused pair {} + {} (seed \"{}\"): {}: {}\n  reproduce: cargo jackioh fused-pairs --pair {}+{}",
            self.body,
            self.text,
            pair_seed(&self.body, &self.text),
            self.stage,
            self.message,
            self.body,
            self.text,
        )
    }
}

/// R77: `text` fused onto the card `body_id` on the field, which keeps its instance, and its `fused_into`
/// runs. The fused card's id, or `None` when the fusion is refused.
fn fuse_card_onto(state: &mut GameState, body_id: &str, text: &str) -> Option<String> {
    let body = find_instance(state, body_id)?.clone();
    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = Rng::new(&state.seed, state.rng_cursor);
    let made = {
        let text_card = new_instance(
            &mut *state,
            text,
            body.controller,
            Zone::Gone {
                player: body.controller,
            },
        );
        let mut sink = EngineSink::new(&mut *state, &mut events, &mut rng);
        subsystems::fuse(
            &mut sink,
            FuseArgs {
                ingredients: vec![body.clone(), text_card],
                target: Some(body),
                ..FuseArgs::default()
            },
        )
    };
    state.rng_cursor = rng.cursor();
    made.map(|card| card.id)
}

/// One pair's game in progress: its state, the invariant monitor, the policy's stream and the actions taken.
struct PairRun {
    state: GameState,
    monitor: InvariantMonitor,
    policy: Rng,
    actions: usize,
}

impl PairRun {
    /// Takes `body` as `seat` under every check: step bound, monitor before and after, the engine's own
    /// refusal, the loop cap (R3925000) and the growth bounds.
    fn step(&mut self, seat: PlayerId, body: ActionBody) -> Result<(), Broke> {
        if self.actions >= PAIR_STEP_BOUND {
            return Err((
                "step bound",
                format!(
                    "{PAIR_STEP_BOUND} actions taken and the game not over (turn {}, phase \"{}\")",
                    self.state.turn, self.state.phase
                ),
            ));
        }
        if let Some(first) = self.monitor.before(&self.state, seat, &body).first() {
            return Err(("invariant", first.clone()));
        }
        let card = acting_card(&self.state, &body);
        let action = Action::new(body, seat, format!("fused-pair-{}", self.actions));
        let action_type = action.action_type().as_str().to_string();
        let result = reduce(&self.state, &action);
        if let Some(error) = &result.error {
            return Err(("play", format!("reduce refused \"{action_type}\": {error}")));
        }
        self.state = result.state;
        self.actions += 1;
        // R3925000: a loop stops at the loop cap instead of panicking; this sweep finds a pair's loop, so
        // the cap is a failure here.
        if let Some(GameEvent::LoopCapped { player }) = result
            .events
            .iter()
            .find(|event| matches!(event, GameEvent::LoopCapped { .. }))
        {
            return Err((
                "loop cap",
                format!(
                    "\"{action_type}\" by {seat} reached the loop cap for {player}'s interaction (turn {}, R3925000)",
                    self.state.turn
                ),
            ));
        }
        let mut broken = self.monitor.after(&result.events, &self.state);
        broken.extend(self.monitor.hidden(&self.state));
        broken.extend(self.monitor.unlisted(&self.state));
        if let Some(first) = broken.first() {
            return Err(("invariant", first.clone()));
        }
        let weights = weigh(&result.events, &self.state);
        match growth_breach(&weights, &self.state, self.actions, &action_type, card.as_deref()) {
            Some(message) => Err(("growth", message)),
            None => Ok(()),
        }
    }

    fn seat(&self) -> PlayerId {
        seat_to_act(&self.state).unwrap_or(self.state.active)
    }

    /// The policy's action for the seat the game waits on; a stall when it has none.
    fn chosen(&mut self) -> Result<(PlayerId, ActionBody), Broke> {
        let seat = self.seat();
        match subsystems::choose_action(&self.state, seat, &mut self.policy) {
            Some(body) => Ok((seat, body)),
            None => Err((
                "stall",
                format!(
                    "no action for {seat} while the game is live (turn {}, phase \"{}\")",
                    self.state.turn, self.state.phase
                ),
            )),
        }
    }

    fn settle_prompts(&mut self) -> Result<(), Broke> {
        while self.state.result.is_none() && self.state.pending.is_some() {
            let (seat, body) = self.chosen()?;
            self.step(seat, body)?;
        }
        Ok(())
    }

    /// `seat` casts `spell` at nothing, or at the fused Unit `fused_id`: the first play the engine lists
    /// that does; nothing when it lists none.
    fn cast(&mut self, seat: PlayerId, spell: &str, fused_id: &str) -> Result<(), Broke> {
        let chosen = legal_actions(&self.state, seat).into_iter().find(|action| match action {
            ActionBody::Play { instance_id, targets, .. } => {
                find_instance(&self.state, instance_id).is_some_and(|card| card.def_id == spell)
                    && targets.as_deref().unwrap_or_default().iter().all(
                        |target| matches!(target, Selection::Instance { instance_id } if instance_id == fused_id),
                    )
            }
            _ => false,
        });
        match chosen {
            Some(body) => self.step(seat, body),
            None => Ok(()),
        }
    }
}

/// Plays `text` fused onto `body`: its fixed script, then `PAIR_TURNS` random-policy turns. `prepare`
/// changes the state before the fusion. The actions taken.
fn play_pair_with(body: &str, text: &str, prepare: fn(&mut GameState)) -> Result<usize, PairFailure> {
    register_all();
    // R1420: the fuzz pool holds the sets that have not shipped, so this thread previews every set.
    let _preview = preview_every_set();
    let failed = |(stage, message): Broke| PairFailure {
        body: body.to_string(),
        text: text.to_string(),
        stage,
        message,
    };
    let seed = pair_seed(body, text);
    let caught = panic::catch_unwind(AssertUnwindSafe(|| -> Result<usize, Broke> {
        let standing = CATALOG.get(body).and_then(|def| def.base.health).unwrap_or(1) <= 0;
        let entry = if standing {
            json!({ "def": body, "statsOverride": STANDING_STATS })
        } else {
            json!(body)
        };
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "field": [entry], "hand": [P1_SPELL, VANILLA], "library": LIBRARY },
            "p2": { "field": [VANILLA], "hand": [P2_SPELL, VANILLA], "library": LIBRARY },
        }));
        prepare(s.state_mut());
        let body_id = s.unit_at(PlayerId::P1, 1).id;
        let fused_id = fuse_card_onto(s.state_mut(), &body_id, text)
            .ok_or(("fuse", "subsystems.fuse refused the pair".to_string()))?;

        // The monitor starts empty, so the setup's cards are entered here, as
        // crates/cards/tests/cross/invariants.rs does.
        let mut state = s.state().clone();
        let turn = state.turn;
        let mut on_field: Vec<String> = Vec::new();
        for player in PLAYER_IDS {
            let side = &mut state.players[player];
            for card in side
                .units
                .iter_mut()
                .flatten()
                .flatten()
                .chain(side.backrow.iter_mut().flatten())
            {
                card.summoned_turn = Some(turn);
                on_field.push(card.id.clone());
            }
        }
        let mut monitor = create_invariant_monitor(&state);
        for id in &on_field {
            monitor.enter(id);
        }
        let mut run = PairRun {
            state,
            monitor,
            policy: Rng::new(&format!("{seed}-policy"), 0),
            actions: 0,
        };

        let script = [
            (PlayerId::P1, Some(P1_SPELL)),
            (PlayerId::P1, None),
            (PlayerId::P2, Some(P2_SPELL)),
            (PlayerId::P2, None),
            (PlayerId::P1, None),
        ];
        for (seat, spell) in script {
            run.settle_prompts()?;
            if run.state.result.is_some() || seat_to_act(&run.state) != Some(seat) {
                continue;
            }
            match spell {
                Some(spell) => run.cast(seat, spell, &fused_id)?,
                None => run.step(seat, ActionBody::EndTurn)?,
            }
        }
        let until = run.state.turn + PAIR_TURNS;
        while run.state.result.is_none() && run.state.turn < until {
            let (seat, body) = run.chosen()?;
            run.step(seat, body)?;
        }
        Ok(run.actions)
    }));
    match caught {
        Ok(played) => played.map_err(failed),
        Err(payload) => Err(failed(("panic", panic_message(&*payload)))),
    }
}

/// Plays `text` fused onto `body` as the sweep does.
fn play_pair(body: &str, text: &str) -> Result<usize, PairFailure> {
    play_pair_with(body, text, |_| {})
}

/// The command a pair failure's report names for the pair at `at` (#6809): the watch's stall line
/// names the stalled pair the same way, so a hung changed rotation names its pair.
fn pair_reproduce(pairs: &[(String, String)], at: u32) -> String {
    let (body, text) = &pairs[at as usize];
    format!("cargo jackioh fused-pairs --pair {body}+{text}")
}

/// Plays every pair under the seed watch (#6809): a heartbeat while it works and, past
/// `SEED_STALL_BOUND_SECS`, the stalled pair's reproduce command. Results come back in `pairs`'
/// order, as `play_pairs`' `par_iter().collect()` does. Only the changed-cards rotation uses this;
/// the daily sweep stays on the bare `par_iter` below.
fn play_pairs_watched(pairs: &[(String, String)]) -> Vec<Result<usize, PairFailure>> {
    register_all();
    let ran = u32::try_from(pairs.len()).expect("more changed pairs than a u32 counts");
    let owned = pairs.to_vec();
    crate::seed_watch::watched(
        "fused pairs changed",
        0,
        ran,
        |at| pair_reproduce(pairs, at),
        move |at| {
            let (body, text) = &owned[at as usize];
            play_pair(body, text)
        },
    )
    .into_complete_or_exit()
}

/// Tallies played pairs: the failures in `pairs`' order and the actions taken.
fn tally_pairs(played: Vec<Result<usize, PairFailure>>) -> (Vec<PairFailure>, usize) {
    let mut failures = Vec::new();
    let mut actions = 0;
    for result in played {
        match result {
            Ok(taken) => actions += taken,
            Err(failure) => failures.push(failure),
        }
    }
    (failures, actions)
}

/// Plays every pair, across the cores: the failures in `pairs`' order and the actions taken.
fn play_pairs(pairs: &[(String, String)]) -> (Vec<PairFailure>, usize) {
    register_all();
    let played: Vec<Result<usize, PairFailure>> = pairs
        .par_iter()
        .map(|(body, text)| play_pair(body, text))
        .collect();
    tally_pairs(played)
}

/// Every failure's report, one after another.
fn report(failures: &[PairFailure]) -> String {
    failures
        .iter()
        .map(PairFailure::report)
        .collect::<Vec<_>>()
        .join("\n")
}

/// `cargo jackioh fused-pairs [--pair <body>+<text>] [--day N] [--pairs N]` (#2381).
#[derive(clap::Args, Debug)]
pub struct Args {
    /// Play this one pair alone, `<body>+<text>`, the command a failure's report names.
    #[arg(long, conflicts_with_all = ["day", "pairs"])]
    pub pair: Option<String>,
    /// The day whose sample is drawn, as a number of days since the epoch: today's by default. The
    /// same day draws the same pairs.
    #[arg(long)]
    pub day: Option<u64>,
    /// How many pairs the sample holds, at least 1: `daily_pair_count`, a 28th of the pairs, by default.
    /// A number past the pairs there are plays every one. A zero is refused, with `--pair` too.
    #[arg(long)]
    pub pairs: Option<usize>,
}

/// Plays the day's sample, or with `--pair` one pair; prints how many it played, the known-open
/// pairs and, when a pair failed, its report, and fails (exit 1).
pub fn run(args: Args) -> anyhow::Result<()> {
    if let Some(pairs) = args.pairs.filter(|&n| n < 1) {
        bail!("fused-pairs: --pairs must be at least 1, not {pairs}");
    }
    register_all();
    let sample = match &args.pair {
        Some(pair) => {
            let (body, text) = pair.split_once('+').context("--pair takes <body>+<text>")?;
            if !FUSABLE_UNITS.iter().any(|id| id == body) {
                bail!("--pair: \"{body}\" is no fusable Unit (no token, no Immutable card)");
            }
            if !FUSED_TEXTS.iter().any(|id| id == text) {
                bail!("--pair: \"{text}\" has no Death, trigger, turn hook, aura or fused hook to fuse");
            }
            vec![(body.to_string(), text.to_string())]
        }
        None => {
            let day = args.day.unwrap_or_else(today);
            println!("day {day}");
            daily_sample(
                day,
                args.pairs.unwrap_or_else(|| daily_pair_count(all_pairs().len())),
            )
        }
    };
    let (failures, actions) = play_pairs(&sample);
    println!(
        "fused pairs: played {} of {} ({} bodies x {} texts), {actions} actions, {} failed",
        sample.len(),
        all_pairs().len(),
        FUSABLE_UNITS.len(),
        FUSED_TEXTS.len(),
        failures.len(),
    );
    for open in KNOWN_OPEN {
        println!(
            "known open: {}+{} (#{}: {})",
            open.body, open.text, open.issue, open.why
        );
    }
    if !failures.is_empty() {
        println!("{}", report(&failures));
        bail!("{} of {} fused pairs failed", failures.len(), sample.len());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use jackioh_engine::effects::{DestroyArgs, SummonArgs, TargetSpec, destroy, summon};
    use jackioh_engine::testkit::{
        CardDef, CardScripts, CardType, hook, json_as, register_scripts, registered_scripts,
    };

    use super::*;

    /// The pairs a pull request plays: a stride of the whole walk, about 2.5 s on one thread.
    const PR_PAIRS: usize = 32;

    fn pr_sample() -> Vec<(String, String)> {
        let pairs = all_pairs();
        let stride = (pairs.len() / PR_PAIRS).max(1);
        pairs.into_iter().step_by(stride).take(PR_PAIRS).collect()
    }

    /// Regressions that failed once: #2356 (R2197005) and #1884 (R1884004).
    const PINNED: [(&str, &str); 2] = [
        ("traininggrounds-030", "stinkyscape-112"),
        ("meditative-047", "stinkyscape-112"),
    ];

    /// A text whose Death summons its own card back and destroys it again, planted by the test.
    const LOOPING: &str = "test-fused-pairs-loop";

    #[test]
    fn the_pull_requests_sample_of_fused_pairs_settles() {
        let sample = pr_sample();
        assert_eq!(
            sample.len(),
            PR_PAIRS,
            "the stride sample is short: {}",
            all_pairs().len()
        );
        let (failures, actions) = play_pairs(&sample);
        assert!(failures.is_empty(), "{}", report(&failures));
        assert!(actions > 0, "the sample took no action");
    }

    #[test]
    fn the_pinned_pairs_settle() {
        for (body, text) in PINNED {
            if let Err(failure) = play_pair(body, text) {
                panic!("{}", failure.report());
            }
        }
    }

    #[test]
    fn pair_reproduce_matches_failure_report() {
        let pairs = vec![("traininggrounds-030".to_string(), "stinkyscape-112".to_string())];
        let command = pair_reproduce(&pairs, 0);
        assert_eq!(
            command,
            "cargo jackioh fused-pairs --pair traininggrounds-030+stinkyscape-112"
        );
        let failure = PairFailure {
            body: pairs[0].0.clone(),
            text: pairs[0].1.clone(),
            stage: "play",
            message: "reduce refused \"Play\": boom".to_string(),
        };
        assert!(
            failure.report().contains(&format!("reproduce: {command}")),
            "the watch names another command than the report: {}",
            failure.report()
        );
    }

    #[test]
    fn changed_pairs_play_in_order_through_watch() {
        register_all();
        let sample: Vec<(String, String)> = PINNED
            .iter()
            .map(|(body, text)| ((*body).to_string(), (*text).to_string()))
            .collect();
        let watched = play_pairs_watched(&sample);
        assert_eq!(watched.len(), sample.len(), "a pair's result went missing");
        let direct: Vec<Result<usize, PairFailure>> =
            sample.iter().map(|(body, text)| play_pair(body, text)).collect();
        for (at, (got, want)) in watched.iter().zip(direct.iter()).enumerate() {
            match (got, want) {
                (Ok(got), Ok(want)) => assert_eq!(got, want, "pair {at} moved"),
                (Err(got), Err(want)) => {
                    assert_eq!(got.report(), want.report(), "pair {at} moved");
                }
                _ => panic!("pair {at}: the watch played {got:?}, direct {want:?}"),
            }
        }
        let (failures, actions) = tally_pairs(watched);
        assert!(failures.is_empty(), "{}", report(&failures));
        assert!(actions > 0, "the pairs took no action");
    }

    /// The planted text's Unit def: a 1/1, as `cross::fixture` makes one.
    fn planted_def() -> CardDef {
        let face = json!({ "attack": 1, "health": 1, "keywords": [], "text": LOOPING });
        json_as(json!({
            "id": LOOPING,
            "index": LOOPING,
            "name": LOOPING,
            "set": "Core",
            "type": CardType::Unit,
            "tags": [],
            "rarity": "Common",
            "token": false,
            "cost": 0,
            "base": face.clone(),
            "radiant": face,
        }))
    }

    /// `LOOPING`'s def in the state, as the planted pair's setup.
    fn plant(state: &mut GameState) {
        state.transient_defs.insert(LOOPING.to_string(), planted_def());
    }

    #[test]
    fn a_planted_text_that_loops_on_its_own_death_fails_naming_both_ids_and_the_seed() {
        register_all();
        // The fixture's script goes in the testkit's thread-local registry: no rayon.
        let script = Script {
            death: Some(hook(|ctx| {
                let Some(me) = ctx.self_.clone() else {
                    return vec![];
                };
                vec![
                    summon(SummonArgs {
                        instance: Some(TargetSpec::Instance {
                            instance_id: me.id.clone(),
                        }),
                        ..SummonArgs::default()
                    }),
                    destroy(DestroyArgs {
                        target: TargetSpec::Instance { instance_id: me.id },
                    }),
                ]
            })),
            ..Script::default()
        };
        let mut scripts = registered_scripts();
        scripts.insert(
            LOOPING.to_string(),
            CardScripts {
                base: script.clone(),
                radiant: script,
            },
        );
        register_scripts(scripts);

        let failure =
            play_pair_with(VANILLA, LOOPING, plant).expect_err("a text that loops on its own death settled");
        assert_eq!(
            failure.stage,
            "loop cap",
            "the loop failed some other way: {}",
            failure.report()
        );
        let text = failure.report();
        for needle in [
            VANILLA,
            LOOPING,
            pair_seed(VANILLA, LOOPING).as_str(),
            "cargo jackioh fused-pairs --pair core-008+test-fused-pairs-loop",
        ] {
            assert!(text.contains(needle), "the report lacks {needle:?}: {text}");
        }
    }

    #[test]
    fn the_bodies_and_texts_follow_their_rules() {
        for body in ["traininggrounds-030", "meditative-047"] {
            assert!(FUSABLE_UNITS.iter().any(|id| id == body), "{body} is no body");
        }
        for id in ["core-019", "core-t-rush"] {
            assert!(!FUSABLE_UNITS.iter().any(|body| body == id), "{id} is a body");
        }
        for text in ["stinkyscape-112", "stinkyscape-139"] {
            assert!(FUSED_TEXTS.iter().any(|id| id == text), "{text} is no text");
        }
        assert!(
            !FUSED_TEXTS.iter().any(|id| id == VANILLA),
            "{VANILLA} has no text to fuse"
        );
    }

    #[test]
    fn known_open_entries_name_an_issue_and_a_pair_the_sweep_has() {
        let pairs = all_pairs();
        for (at, open) in KNOWN_OPEN.iter().enumerate() {
            let pair = format!("{}+{}", open.body, open.text);
            assert!(
                open.issue > 0 && !open.why.is_empty(),
                "{pair} names no open issue and no why"
            );
            assert!(
                FUSABLE_UNITS.iter().any(|id| id == open.body),
                "{pair}: no such body"
            );
            assert!(
                FUSED_TEXTS.iter().any(|id| id == open.text),
                "{pair}: no such text"
            );
            assert!(
                !KNOWN_OPEN[..at]
                    .iter()
                    .any(|earlier| earlier.body == open.body && earlier.text == open.text),
                "{pair} is listed twice"
            );
            assert!(
                !pairs
                    .iter()
                    .any(|(body, text)| body == open.body && text == open.text),
                "{pair} is on the list and still in the walk"
            );
        }
    }

    #[test]
    fn the_days_sample_is_its_days_alone() {
        let day = 20_000;
        let sample = daily_sample(day, 10);
        assert_eq!(
            sample,
            daily_sample(day, 10),
            "a day's sample moved between two calls"
        );
        assert_ne!(sample, daily_sample(day + 1, 10), "two days drew the same sample");
        let mut distinct = sample.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), 10, "a pair was drawn twice: {sample:?}");
    }

    #[test]
    fn the_changed_pairs_hold_every_pair_with_a_changed_card_as_body_or_text_and_stop_at_the_cap() {
        let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<String>>();
        let changed = ids(&["stinkyscape-112"]);
        let (all, total, _) = changed_pairs(&changed, usize::MAX);
        assert_eq!(all.len(), total);
        assert!(
            all.len() >= FUSABLE_UNITS.len(),
            "the text is fused onto every body: {} of {}",
            all.len(),
            FUSABLE_UNITS.len()
        );
        assert!(
            all.iter()
                .all(|(body, text)| body == "stinkyscape-112" || text == "stinkyscape-112"),
            "a pair without the changed card: {all:?}"
        );
        let (body, _, _) = changed_pairs(&ids(&["traininggrounds-030"]), usize::MAX);
        assert!(body.len() >= FUSED_TEXTS.len(), "{}", body.len());
        assert!(body.iter().any(|(b, _)| b == "traininggrounds-030"));
        let (capped, capped_total, _) = changed_pairs(&changed, 5);
        assert!((1..=5).contains(&capped.len()), "{}", capped.len());
        assert_eq!(
            capped_total, total,
            "the cap leaves the count of pairs held alone"
        );
        assert!(changed_pairs(&[], usize::MAX).0.is_empty());
        assert!(changed_pairs(&ids(&["no-such-card"]), usize::MAX).0.is_empty());
        let (sample, _, _) = changed_pairs(&FUSABLE_UNITS, CHANGED_PAIRS_MAX);
        assert!(
            (1..=CHANGED_PAIRS_MAX).contains(&sample.len()),
            "{}",
            sample.len()
        );

        let (failures, _) = play_pairs(&changed_pairs(&ids(&["traininggrounds-030"]), 3).0);
        assert!(failures.is_empty(), "{}", report(&failures));
    }

    /// Greatest common divisor: the stride test needs it.
    fn gcd(mut a: usize, mut b: usize) -> usize {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    }

    #[test]
    fn changed_pairs_samples_every_changed_text_once() {
        // #6385: m collides with the old stride (36 today); the assert fails loudly when it stops.
        let bodies = FUSABLE_UNITS.len();
        let mut body_families = BTreeSet::new();
        for body in FUSABLE_UNITS.iter() {
            body_families.insert(family(body));
        }
        let mut text_runs: BTreeMap<String, usize> = BTreeMap::new();
        for id in FUSED_TEXTS.iter() {
            *text_runs.entry(family(id)).or_default() += 1;
        }
        // Solo text-only families: each is one text against every body.
        let texts: Vec<String> = FUSED_TEXTS
            .iter()
            .filter(|id| {
                let held = family(id);
                text_runs.get(&held).is_some_and(|run| *run == 1) && !body_families.contains(&held)
            })
            .cloned()
            .collect();
        let m = (2..=texts.len())
            .find(|m| gcd((bodies * m).div_ceil(CHANGED_PAIRS_MAX), *m) > 1)
            .expect("no text-only count collides with the stride on today's catalog");
        let stride = (bodies * m).div_ceil(CHANGED_PAIRS_MAX);
        assert!(
            gcd(stride, m) > 1,
            "bodies {bodies}, texts {m}: the stride no longer collides"
        );
        let changed = texts[..m].to_vec();
        let (sample, total, omitted) = changed_pairs(&changed, CHANGED_PAIRS_MAX);
        assert_eq!(total, bodies * m, "a changed text pairs against every body");
        assert!(omitted.is_empty(), "no family is left out: {omitted:?}");
        assert!(
            sample.len() <= CHANGED_PAIRS_MAX,
            "{} pairs over the cap",
            sample.len()
        );
        for id in &changed {
            assert!(
                sample.iter().any(|(_, text)| text == id),
                "{id} never plays fused with stride {stride} over {m} texts"
            );
        }
    }

    #[test]
    fn changed_pairs_covers_bodies_texts_and_units_with_text_within_cap() {
        // #6385: bodies, text-only cards and Units with text each keep a pair.
        let pure_bodies: Vec<String> = FUSABLE_UNITS
            .iter()
            .filter(|id| !FUSED_TEXTS.contains(id))
            .take(2)
            .cloned()
            .collect();
        let texts: Vec<String> = FUSED_TEXTS
            .iter()
            .filter(|id| !FUSABLE_UNITS.contains(id))
            .take(2)
            .cloned()
            .collect();
        let units_with_text: Vec<String> = FUSABLE_UNITS
            .iter()
            .filter(|id| FUSED_TEXTS.contains(id))
            .take(2)
            .cloned()
            .collect();
        assert!(
            pure_bodies.len() == 2 && texts.len() == 2 && units_with_text.len() == 2,
            "the catalog holds no two of some kind: {} pure bodies, {} texts, {} Units with text",
            pure_bodies.len(),
            texts.len(),
            units_with_text.len()
        );
        let changed: Vec<String> = pure_bodies
            .iter()
            .chain(texts.iter())
            .chain(units_with_text.iter())
            .cloned()
            .collect();
        let families: BTreeSet<String> = changed.iter().map(|id| family(id)).collect();
        assert_eq!(
            families.len(),
            changed.len(),
            "two changed cards share a family: {changed:?}"
        );
        let (sample, total, omitted) = changed_pairs(&changed, CHANGED_PAIRS_MAX);
        assert_eq!(total, pairs_holding(&changed).len());
        assert!(omitted.is_empty(), "no family is left out: {omitted:?}");
        assert!(
            sample.len() <= CHANGED_PAIRS_MAX,
            "{} pairs over the cap",
            sample.len()
        );
        for id in &changed {
            let held = family(id);
            assert!(
                sample
                    .iter()
                    .any(|(body, text)| family(body) == held || family(text) == held),
                "{id} (family {held}) never plays fused"
            );
        }
    }

    #[test]
    fn one_changed_card_plays_its_full_share_evenly_spread() {
        // #8816: a text-only card, and a Unit with a text.
        let (text_only, both) = ("stinkyscape-112", "traininggrounds-030");
        assert!(!FUSABLE_UNITS.iter().any(|id| id == text_only));
        assert!(FUSABLE_UNITS.iter().any(|id| id == both));
        assert!(FUSED_TEXTS.iter().any(|id| id == both));
        for id in [text_only, both] {
            let changed = vec![id.to_string()];
            let holding = pairs_holding(&changed);
            let (sample, total, omitted) = changed_pairs(&changed, CHANGED_PAIRS_MAX);
            assert!(omitted.is_empty(), "{id}: no family is left out");
            assert_eq!(total, holding.len(), "{id}: the cap leaves the count alone");
            assert_eq!(sample.len(), CHANGED_PAIRS_MAX, "{id}: of {total}");
            let picks: Vec<usize> = sample
                .iter()
                .filter_map(|pair| holding.iter().position(|held| held == pair))
                .collect();
            assert_eq!(picks.len(), sample.len(), "{id}: a pair it does not hold");
            let ends = picks.iter().skip(1).copied().chain([total]);
            let gaps: BTreeSet<usize> = ends
                .zip(&picks)
                .map(|(next, at)| {
                    assert!(next > *at, "{id}: a repeat or out of order at {at}");
                    next - at
                })
                .collect();
            let spread = gaps.last().zip(gaps.first()).map(|(wide, narrow)| wide - narrow);
            assert!(spread <= Some(1), "{id}: gaps {gaps:?}");
        }
    }

    #[test]
    fn the_daily_sample_is_a_fixed_share_of_the_pairs_whatever_their_number() {
        let share = 1_981;
        assert_eq!(daily_pair_count(DAILY_PAIR_CYCLE_DAYS * share), share);
        assert_eq!(daily_pair_count(4 * DAILY_PAIR_CYCLE_DAYS * share), 4 * share);
        assert_eq!(
            daily_pair_count(55_476),
            share + 1,
            "a share rounds up, never to nothing"
        );
        assert_eq!(daily_pair_count(0), 0);
        assert_eq!(daily_pair_count(1), 1);
        let today = daily_pair_count(all_pairs().len());
        assert!(
            (1..=all_pairs().len()).contains(&today),
            "the daily sample is {today} of {}",
            all_pairs().len()
        );
    }

    #[test]
    fn a_zero_pair_count_is_refused() {
        for pair in [None, Some("traininggrounds-030+stinkyscape-112".to_string())] {
            let zero = Args {
                pair,
                day: None,
                pairs: Some(0),
            };
            let err = run(zero).expect_err("a --pairs 0 was taken").to_string();
            assert!(
                err.contains("--pairs"),
                "the refusal does not name the flag: {err}"
            );
        }
    }

    #[test]
    fn the_command_plays_one_pair_and_refuses_a_malformed_one() {
        let one = Args {
            pair: Some("traininggrounds-030+stinkyscape-112".into()),
            day: None,
            pairs: None,
        };
        run(one).expect("the pinned pair");
        let malformed = Args {
            pair: Some(VANILLA.into()),
            day: None,
            pairs: None,
        };
        assert!(run(malformed).is_err(), "a --pair with no text was taken");
    }

    #[test]
    #[ignore = "daily: daily_pair_count fused pairs, a new random sample each day; the pull request's stride sample, the pinned pairs, the planted loop and the changed cards' pairs hold the sweep per pull request"]
    fn the_days_sample_of_fused_pairs_settles() {
        let day = today();
        let sample = daily_sample(day, daily_pair_count(all_pairs().len()));
        let (failures, actions) = play_pairs(&sample);
        println!(
            "day {day}: played {} of {} fused pairs, {actions} actions",
            sample.len(),
            all_pairs().len()
        );
        assert!(failures.is_empty(), "day {day}:\n{}", report(&failures));
    }

    /// #8815: `scripts/failures.py` reads a pair's report by `FUSED_PAIR` and its `reproduce:` line.
    #[test]
    fn a_pair_report_matches_failures_py_reader() {
        let failure = PairFailure {
            body: "core-001".to_string(),
            text: "classic-039".to_string(),
            stage: "step bound",
            message: "no end".to_string(),
        };
        let report = failure.report();
        let pattern = crate::fuzz::tests::failures_py_pattern("FUSED_PAIR");
        let caught = pattern
            .captures(report.lines().next().expect("a first line"))
            .unwrap_or_else(|| panic!("FUSED_PAIR rejects the report: {report}"));
        assert_eq!(
            (&caught[1], &caught[2], &caught[3]),
            ("core-001", "classic-039", "step bound: no end")
        );
        let replay = "  reproduce: cargo jackioh fused-pairs --pair core-001+classic-039";
        assert!(report.lines().any(|line| line == replay), "{report}");
    }
}
