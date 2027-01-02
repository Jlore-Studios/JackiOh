//! `cargo jackioh battlegrounds fuzz --seeds N [--from M] [--seed X] [--units IDS] [--heroes IDS]`
//! `[--augments IDS] [--backrow IDS] [--spells IDS]`: lobbies of bots mixed with forged shop actions,
//! holding every applied step to the log's fold (R9249000), the pool's wholeness (R9249001), singly
//! awarded places (§18.9), rival-view secrecy (R9249009), every fight's damage to its parts (R9261001),
//! every seat to its caps (§§18.1–18.4) and its recorded results to the fights they came from (§18.9),
//! and every refusal to the mode's known
//! wording. A fight the engine refused and an offer of the wrong augments are faults too, as in
//! `battlegrounds sim`. A lobby not over at its step bound is a fault. A failure prints a
//! `reproduce:` line that replays its lobby, and any exits 1. The forcing flags deal or pick the named
//! content the way `sim`'s do, so a rotation can hold a changed id, and a forced lobby's step bound is
//! `sim`'s cap.
//!
//! Most steps are `bg_bot_leaning_step`'s, the rest forgeries: a stale-`Ready` round or phase, an action
//! for the wrong phase, unknown card uids and ids, a replayed step, a stale round on `Refresh` or the hero
//! power, a seat handover (sometimes to no valid bot), a malformed `Play` or `TierUp`, an answered find, a
//! conceded seat, a buy the seat has no gold or no room for, a burst of `Freeze` toggles that runs one shop into
//! `BG_ACTIONS_MAX`, and a hoarder that buys until its gold or its hand refuses. Legal bot steps must apply; a refused one is a fault, since the bots read the same view a person would (R9250000).
//!
//! The forged target carriers are owed a refusal in their own check's words, and one that applies is a fault
//! (`Owed`): a find that was never offered, an unknown target of an aimed card or hero power, an aimed power
//! at nobody, a stale round with a target, and a tier at or below the seat's.
//!
//! The stream comes from `Rng::new` over the lobby's seed alone, never from the lobby's own `Stream` rngs,
//! so a `reproduce:` line replays it without moving the game's draws. Nonce replay lives in the server actor
//! above `bg_step`, so the driver replays `BgEntry`s at the `Table` level and never touches it.

use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::agent::panic_message;
use jackioh_engine::rng::Rng;
use jackioh_run::battlegrounds::{
    BgAction, BgCardView, BgContent, BgEntry, BgFile, BgFindTo, BgOwnView, BgPhase, BgSeatSetup, BgSetup,
    BgState, BgStep, BgView, bg_bot_leaning_step, bg_content, bg_create, bg_fold, bg_pool_fault, bg_step,
    bg_view,
};
use jackioh_run::config::{
    BG_ACTIONS_MAX, BG_BACKROW_SLOTS, BG_BACKROW_UNITS, BG_BOT_NOISE, BG_BOT_TASTE_TRIBE, BG_HAND_MAX,
    BG_LANES, BG_RIVAL_RESULTS,
};
use rayon::prelude::*;

/// Driver steps of one unforced lobby at most: past it a lobby still short of over faults. A forced lobby
/// runs to `sim`'s cap instead. Sized with headroom: 200 measured unforced lobbies peak at 1,400 steps.
const STEPS_MAX: usize = 3_000;
/// Legal bot steps of each hundred driver steps, about.
const LEGAL_SHARE: i32 = 80;
/// What `forge` may name that no lobby holds.
pub(crate) const UNKNOWN_UID: u32 = 900_000;
const UNKNOWN_ID: &str = "bg-gone";

/// What the lobbies' seeds start with when `--seed` names nothing.
const DEFAULT_SEED: &str = "fuzz";

#[derive(clap::Args, Debug)]
pub(crate) struct FuzzArgs {
    /// Lobbies to play.
    #[arg(long)]
    pub(crate) seeds: u32,
    /// The first lobby's number, so runs of one seed share no lobby.
    #[arg(long, default_value_t = 0)]
    pub(crate) from: u32,
    /// What the lobbies' seeds start with.
    #[arg(long, default_value = DEFAULT_SEED)]
    pub(crate) seed: String,
    /// The named units dealt into hands in turn each second round, by id.
    #[arg(long, value_delimiter = ',')]
    pub(crate) units: Vec<String>,
    /// The named heroes picked whenever one is among a seat's offered heroes, by id.
    #[arg(long, value_delimiter = ',')]
    pub(crate) heroes: Vec<String>,
    /// The named augments picked whenever one is among a seat's offered augments, by id.
    #[arg(long, value_delimiter = ',')]
    pub(crate) augments: Vec<String>,
    /// The named backrow cards dealt into hands in turn each second round, by id.
    #[arg(long, value_delimiter = ',')]
    pub(crate) backrow: Vec<String>,
    /// The named tavern spells dealt into hands in turn each second round, by id.
    #[arg(long, value_delimiter = ',')]
    pub(crate) spells: Vec<String>,
    /// The wave as one JSON object, with per-seed signatures the merge queue's slice judges.
    #[arg(long)]
    pub(crate) json: bool,
}

/// One played lobby: its step stream, each refused step with what it was owed and its words, and
/// the forced content ids it held: named heroes and augments picked, named units, tavern spells
/// and backrow cards dealt. `file` is its setup and applied entries.
pub(crate) struct FuzzLobby {
    steps: Vec<BgStep>,
    refusals: Vec<Refused>,
    pub(crate) held: Vec<String>,
    file: BgFile,
}

type Refused = (BgStep, Option<Owed>, String);

impl FuzzLobby {
    fn applied(&self) -> usize {
        self.steps.len() - self.refusals.len()
    }
}

/// A forged step the lobby must refuse, by what is wrong with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owed {
    UnknownFind,
    UnknownPlayTarget,
    UnknownPowerTarget,
    PowerAtNobody,
    StalePowerTarget,
    TierNow,
    TierBelow,
}

impl Owed {
    /// Whether `refusal` is its own check's: an earlier one would hide that the check is there. `capped` is
    /// whether the seat has used its actions up, which the lobby answers first to all but a stale round.
    fn answered_by(self, refusal: &str, capped: bool) -> bool {
        let own = match self {
            Self::UnknownFind => matches!(
                refusal,
                "You have nothing to pick." | "That is not one of the options."
            ),
            Self::UnknownPlayTarget | Self::UnknownPowerTarget | Self::PowerAtNobody => {
                matches!(
                    refusal,
                    "That Unit cannot be chosen for this."
                        | "Choose a Unit first."
                        | "The shop has no Unit to use this on."
                ) || refusal.starts_with("Pick one of your ")
                    || (refusal.starts_with("You have no ") && refusal.contains("Unit"))
            }
            Self::StalePowerTarget => return refusal == "That came too late: the game has moved on.",
            Self::TierNow | Self::TierBelow => {
                refusal == "Your tavern is at the top tier." || refusal.starts_with("Your next tier is ")
            }
        };
        own || (capped && refusal == CAP)
    }
}

/// `bg_step`, or a test's stand-in with a fault planted.
pub(crate) type Stepper = fn(&BgState, &BgContent, &BgEntry) -> Result<BgState, String>;

/// `bg_view`, or a test's stand-in with a fault planted, as the check reads it.
type Viewer = fn(&BgState, &BgContent, usize) -> BgView;

/// The `reproduce:` line a failing lobby prints, replaying its lobby with its forcing flags.
pub(crate) fn reproduce_line(args: &FuzzArgs, index: u32) -> String {
    let mut line = format!(
        "cargo jackioh battlegrounds fuzz --seed {} --from {index} --seeds 1",
        args.seed
    );
    for (flag, ids) in [
        ("units", &args.units),
        ("heroes", &args.heroes),
        ("augments", &args.augments),
        ("backrow", &args.backrow),
        ("spells", &args.spells),
    ] {
        if !ids.is_empty() {
            line.push_str(&format!(" --{flag} {}", ids.join(",")));
        }
    }
    line
}

pub(crate) fn run(args: &FuzzArgs) -> anyhow::Result<()> {
    if args.seeds == 0 {
        anyhow::bail!("battlegrounds fuzz: --seeds must be at least 1");
    }
    if args.from.checked_add(args.seeds).is_none() {
        anyhow::bail!("battlegrounds fuzz: --from and --seeds go past the last lobby's number");
    }
    jackioh_cards::register_all();
    let content = bg_content();
    super::check_forcing("fuzz", &content, &forcing_as_sim(args, 0))?;
    let (played, faults) = play_wave(&content, args, bg_step);
    if args.json {
        println!("{}", serde_json::to_string_pretty(&wave_json(args, &faults))?);
    } else {
        for fault in &faults {
            println!("{}", fault.display(args));
        }
    }
    let applied: usize = played.iter().map(FuzzLobby::applied).sum();
    let refused: usize = played.iter().map(|lobby| lobby.refusals.len()).sum();
    let faults_count = faults.len();
    if !args.json {
        println!(
            "battlegrounds fuzz: {} lobbies, {applied} steps applied, {refused} refused, {faults_count} faults",
            args.seeds,
        );
    }
    if faults_count > 0 {
        anyhow::bail!("battlegrounds fuzz: {faults_count} faults");
    }
    Ok(())
}

/// A lobby that did not hold: its number and the fault, without the `reproduce:` line the text
/// report prints last.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BgFault {
    seed: u32,
    message: String,
}

impl BgFault {
    /// What the text report prints for this fault, its `reproduce:` line last.
    pub(crate) fn display(&self, args: &FuzzArgs) -> String {
        format!(
            "{}\n  reproduce: {}",
            self.message,
            reproduce_line(args, self.seed)
        )
    }
}

/// A Battlegrounds failure's signature, blanked as the 1v1 and Duos waves' are (#6342); never empty.
fn bg_signature(message: &str) -> String {
    format!("[bg] {}", crate::fuzz::blank_message(message))
}

/// The driver step a fault names (`step N, ...` or `step N: ...`), if any.
fn fault_step(message: &str) -> Option<usize> {
    let at = message.find("step ")?.checked_add("step ".len())?;
    let rest = &message[at..];
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    rest[..digits].parse().ok()
}

/// `--json`: the wave as one object, mirroring the Duos wave's (`from`, `ran`, `passed`, `failures`)
/// so the merge queue's slice judges it the same way. Each failure carries its lobby's number as
/// `seed`, the fault as `message`, its `signature`, its `stage` and the driver `step` it names, if
/// any. The top-level `seed` prefix with a failure's `seed` replays it:
/// `--seed <prefix> --from <seed> --seeds 1`.
fn wave_json(args: &FuzzArgs, faults: &[BgFault]) -> serde_json::Value {
    serde_json::json!({
        "from": args.from,
        "ran": args.seeds,
        "passed": args.seeds as usize - faults.len(),
        "seed": args.seed,
        "failures": faults.iter().map(|fault| serde_json::json!({
            "seed": fault.seed,
            "message": fault.message,
            "signature": bg_signature(&fault.message),
            "stage": "bg",
            "step": fault_step(&fault.message),
        })).collect::<Vec<_>>(),
    })
}

/// The sim's forcing view of `args`: lobby `index` of its seed, so the driver reuses the sim's
/// forcing mechanics verbatim (`forced_step`, `maybe_force_deal`, `fold_forced`).
fn forcing_as_sim(args: &FuzzArgs, index: u32) -> super::SimArgs {
    super::SimArgs::forced(
        args.seed.clone(),
        index,
        args.units.clone(),
        args.heroes.clone(),
        args.augments.clone(),
        args.backrow.clone(),
        args.spells.clone(),
    )
}

/// The lobbies `args` names: those that held, and each that did not.
pub(crate) fn play_wave(
    content: &BgContent,
    args: &FuzzArgs,
    stepper: Stepper,
) -> (Vec<FuzzLobby>, Vec<BgFault>) {
    play_viewed_wave(content, args, stepper, bg_view)
}

/// `play_wave`, its rival views read from `view`.
fn play_viewed_wave(
    content: &BgContent,
    args: &FuzzArgs,
    stepper: Stepper,
    view: Viewer,
) -> (Vec<FuzzLobby>, Vec<BgFault>) {
    let played: Vec<(u32, Result<FuzzLobby, String>)> = (args.from..args.from + args.seeds)
        .into_par_iter()
        .map(|index| (index, play_lobby(content, args, index, stepper, view)))
        .collect();
    let mut held = Vec::new();
    let mut faults = Vec::new();
    for (index, lobby) in played {
        match lobby {
            Ok(lobby) => held.push(lobby),
            Err(message) => faults.push(BgFault { seed: index, message }),
        }
    }
    (held, faults)
}

/// Lobby `index` of the default seed with nothing forced, as `battlegrounds fuzz --from index --seeds 1`
/// plays and checks it, for `golden record --bg-seed`: its file, or the fault.
pub(crate) fn lobby_file(content: &BgContent, index: u32) -> Result<BgFile, String> {
    let args = FuzzArgs {
        seeds: 1,
        from: index,
        seed: DEFAULT_SEED.to_string(),
        units: Vec::new(),
        heroes: Vec::new(),
        augments: Vec::new(),
        backrow: Vec::new(),
        spells: Vec::new(),
        json: false,
    };
    play_lobby(content, &args, index, bg_step, bg_view).map(|lobby| lobby.file)
}

/// Lobby `index` of `args`' seed, a panic in it a fault like any other.
fn play_lobby(
    content: &BgContent,
    args: &FuzzArgs,
    index: u32,
    stepper: Stepper,
    view: Viewer,
) -> Result<FuzzLobby, String> {
    let seed = &args.seed;
    let mut steps = Vec::new();
    catch_unwind(AssertUnwindSafe(|| {
        play_steps(content, args, index, stepper, view, &mut steps)
    }))
    .unwrap_or_else(|payload| {
        let (at, last) = (steps.len(), steps.last());
        let message = panic_message(&*payload);
        Err(format!(
            "{seed}-{index}: panic after {at} steps, the last {last:?}: {message}"
        ))
    })
    .map(|(refusals, held, file)| FuzzLobby {
        steps,
        refusals,
        held,
        file,
    })
}

/// Lobby `index`'s bots: 2 to 8 seats.
fn lobby_setup(lobby_seed: &str, index: u32) -> BgSetup {
    BgSetup {
        seed: lobby_seed.to_string(),
        seats: (0..2 + index as usize % 7)
            .map(|seat| BgSeatSetup {
                name: format!("Seat {}", seat + 1),
                bot: Some((seat + index as usize) % BG_BOT_NOISE.len() + 1),
                ..BgSeatSetup::default()
            })
            .collect(),
        ..BgSetup::default()
    }
}

/// The lobby from its first step to its end, checking every step and leaving each in `steps` before it is
/// taken. The `Err` names the seed, the step and what broke, as the sim's faults name their game.
fn play_steps(
    content: &BgContent,
    args: &FuzzArgs,
    index: u32,
    stepper: Stepper,
    view: Viewer,
    steps: &mut Vec<BgStep>,
) -> Result<(Vec<Refused>, Vec<String>, BgFile), String> {
    let lobby_seed = format!("{}-{index}", args.seed);
    let forcing = forcing_as_sim(args, index);
    let setup = lobby_setup(&lobby_seed, index);
    let fault = |detail: String| format!("{lobby_seed}: {detail}");
    let mut state = bg_create(&setup, content).map_err(fault)?;
    let mut driver = Driver {
        rng: Rng::new(&format!("bg-fuzz-{lobby_seed}"), 0),
        last_ok: None,
        drained: false,
        drain_seat: None,
        hoarder: None,
        hoarded: 0,
    };
    let mut entries: Vec<BgEntry> = Vec::new();
    let mut folded = state.clone();
    let mut refusals: Vec<Refused> = Vec::new();
    let mut held: Vec<String> = Vec::new();
    let forces = super::has_forcing(&forcing);
    let cap = if forces { super::STEPS_MAX } else { STEPS_MAX };
    while state.phase != BgPhase::Over && steps.len() < cap {
        let forced = super::forced_step(&state, &forcing);
        let is_forced = forced.is_some();
        let (step, owed) = match forced {
            Some(step) => (step, None),
            None => next_step(&mut driver, &state, content),
        };
        let at = steps.len();
        steps.push(step.clone());
        let entry = BgEntry {
            salt: format!("fuzz-{at}"),
            step: step.clone(),
        };
        match stepper(&state, content, &entry) {
            Ok(after) => {
                if let Some(owed) = owed {
                    return Err(fault(format!(
                        "step {at}, {step:?}: a forged {owed:?} was not refused"
                    )));
                }
                let mut after = after;
                let mut folded_after = stepper(&folded, content, &entry)
                    .map_err(|error| fault(format!("step {at}: the log folds elsewhere: {error}")))?;
                if step == BgStep::EndPhase {
                    held.extend(super::maybe_force_deal(&mut after, content, &forcing));
                    super::maybe_force_deal(&mut folded_after, content, &forcing);
                }
                if is_forced
                    && let BgStep::Act {
                        action: BgAction::PickHero { id } | BgAction::PickAugment { id },
                        ..
                    } = &step
                {
                    held.push(id.clone());
                }
                check_after(&state, &after, &step, content, view, at).map_err(fault)?;
                if folded_after != after {
                    return Err(fault(format!("step {at}: its log folds to another state")));
                }
                state = after;
                folded = folded_after;
                entries.push(entry);
                driver.last_ok = Some(step);
            }
            Err(refusal) => {
                let legal =
                    is_forced || (matches!(step, BgStep::Act { .. }) && is_bot_step(&state, content, &step));
                if legal && !(seat_capped(&state, &step) && refusal == CAP) {
                    return Err(fault(format!(
                        "step {at}, {step:?}: a bot step refused: {refusal}"
                    )));
                }
                driver.refused(state.round);
                check_refusal(&refusal).map_err(|detail| fault(format!("step {at}, {step:?}: {detail}")))?;
                if let Some(owed) = owed
                    && !owed.answered_by(&refusal, seat_capped(&state, &step))
                {
                    return Err(fault(format!(
                        "step {at}, {step:?}: a forged {owed:?} refused for another reason: {refusal}"
                    )));
                }
                refusals.push((step, owed, refusal));
            }
        }
    }
    if state.phase != BgPhase::Over {
        return Err(fault(format!(
            "no end after {cap} driver steps, {} applied, in round {}",
            steps.len() - refusals.len(),
            state.round
        )));
    }
    let file = BgFile {
        setup,
        steps: entries,
    };
    let refolded = if forces {
        super::fold_forced(&file, content, &forcing)
    } else {
        bg_fold(&file, content)
    }
    .map_err(fault)?;
    if refolded != state {
        return Err(fault("its log folds to another state".into()));
    }
    Ok((refusals, held, file))
}

/// Whether `step` is what the bots would play now, rather than a forgery.
fn is_bot_step(state: &BgState, content: &BgContent, step: &BgStep) -> bool {
    bg_bot_leaning_step(state, content, BG_BOT_TASTE_TRIBE).as_ref() == Some(step)
}

/// Whether `step` acts for a seat that has used its shop's actions up.
fn seat_capped(state: &BgState, step: &BgStep) -> bool {
    let BgStep::Act { seat, .. } = step else {
        return false;
    };
    state
        .seats
        .get(*seat)
        .is_some_and(|own| own.counts.actions >= BG_ACTIONS_MAX)
}

/// What the driver remembers across a lobby's steps.
struct Driver {
    rng: Rng,
    /// The last applied step, for replaying verbatim.
    last_ok: Option<BgStep>,
    /// Whether the freeze burst has run its course.
    drained: bool,
    /// The seat the burst is toggling, while it runs.
    drain_seat: Option<usize>,
    /// The seat, a person's, that buys all it can and plays only to make room.
    hoarder: Option<usize>,
    /// The last round whose shop the hoarder is done with.
    hoarded: i32,
}

impl Driver {
    /// A refusal ends the burst that ran into it, whatever its words.
    fn refused(&mut self, round: i32) {
        self.drained |= self.drain_seat.take().is_some();
        self.hoarded = round;
    }

    /// The hoarder's next step, `None` once its shop is done. It buys while it has gold and room, then what it
    /// cannot afford or hold; a find waits until its hand is full.
    fn hoard(&mut self, state: &BgState, content: &BgContent) -> Option<BgStep> {
        let seat = self.hoarder?;
        let held = &state.seats[seat];
        if !held.alive() || held.bot.is_some() {
            self.hoarder = None;
            return None;
        }
        if state.phase != BgPhase::Shop || self.hoarded == state.round {
            return None;
        }
        let own = bg_view(state, content, seat).own;
        if own.hand.len() < BG_HAND_MAX {
            let card = on_sale(&own).min_by_key(|card| card.gold)?;
            return Some(act(seat, BgAction::Buy { uid: card.uid }));
        }
        if let Some(find) = own.finds.first().filter(|find| find.to != BgFindTo::Cast) {
            let uid = find.options.first()?.uid;
            return Some(act(seat, BgAction::PickFind { uid }));
        }
        if self.rng.coin() {
            let uid = on_sale(&own).next()?.uid;
            return Some(act(seat, BgAction::Buy { uid }));
        }
        let card = self.rng.pick(&own.hand)?;
        let free = held.board.iter().position(Option::is_none);
        let target = card.targets.as_ref().and_then(|targets| targets.first()).copied();
        Some(act(
            seat,
            BgAction::Play {
                uid: card.uid,
                lane: free.map(|lane| lane as i32 + 1),
                target,
            },
        ))
    }
}

/// Every card `own`'s shop sells, each with its price.
fn on_sale(own: &BgOwnView) -> impl Iterator<Item = &BgCardView> {
    let shop = &own.shop;
    shop.units.iter().chain(&shop.spell).chain(&shop.backrow)
}

/// The lobby's next step: mostly the bots', sometimes a forgery, the host's phase end when no bot acts. With it,
/// the refusal it is owed, if a forgery that must not apply.
fn next_step(driver: &mut Driver, state: &BgState, content: &BgContent) -> (BgStep, Option<Owed>) {
    if let Some(seat) = driver.drain_seat {
        let open = state
            .seats
            .get(seat)
            .is_some_and(|own| own.alive() && state.phase == BgPhase::Shop);
        if open {
            let on = !state.seats[seat].shop.frozen;
            return (act(seat, BgAction::Freeze { on }), None);
        }
        driver.drain_seat = None;
        driver.drained = true;
    }
    if !driver.drained
        && state.phase == BgPhase::Shop
        && state.round >= 1
        && driver.rng.int(30) == 0
        && let Some(seat) = state.seats.iter().position(|own| own.alive())
    {
        driver.drain_seat = Some(seat);
        let on = !state.seats[seat].shop.frozen;
        return (act(seat, BgAction::Freeze { on }), None);
    }
    if let Some(step) = driver.hoard(state, content) {
        return (step, None);
    }
    if driver.hoarder.is_none() && state.phase == BgPhase::Shop && driver.rng.int(30) == 0 {
        let bots: Vec<usize> = (0..state.seats.len())
            .filter(|seat| state.seats[*seat].alive() && state.seats[*seat].bot.is_some())
            .collect();
        driver.hoarder = driver.rng.pick(&bots).copied();
        if let Some(seat) = driver.hoarder {
            return (BgStep::Seat { seat, bot: None }, None);
        }
    }
    if driver.rng.int(100) >= LEGAL_SHARE
        && let Some(forged) = forge(&mut driver.rng, state, content, &driver.last_ok)
    {
        return forged;
    }
    let step = bg_bot_leaning_step(state, content, BG_BOT_TASTE_TRIBE);
    (step.unwrap_or(BgStep::EndPhase), None)
}

/// One forged step, with the refusal it is owed, or nothing when what the draw wants needs what the lobby has
/// not got.
fn forge(
    rng: &mut Rng,
    state: &BgState,
    content: &BgContent,
    last_ok: &Option<BgStep>,
) -> Option<(BgStep, Option<Owed>)> {
    let seats = state.seats.len();
    let living: Vec<usize> = (0..seats).filter(|seat| state.seats[*seat].alive()).collect();
    let step = match rng.int(16) {
        // A Ready for another round: too late, or too early, either way refused.
        0 => {
            let delta = *rng.pick(&[-2, -1, 1, 2])?;
            Some(act(
                rng.int(seats as i32 + 1) as usize,
                BgAction::Ready {
                    round: state.round + delta,
                    phase: state.phase,
                },
            ))
        }
        // A Ready for another phase.
        1 => {
            let phase = match state.phase {
                BgPhase::Hero => BgPhase::Shop,
                BgPhase::Shop => BgPhase::Combat,
                _ => BgPhase::Shop,
            };
            Some(act(
                rng.int(seats as i32 + 1) as usize,
                BgAction::Ready {
                    round: state.round,
                    phase,
                },
            ))
        }
        // An action for the wrong phase.
        2 if state.phase == BgPhase::Hero => Some(act(
            rng.pick(&living).copied()?,
            BgAction::Refresh { round: state.round },
        )),
        2 => Some(act(
            rng.pick(&living).copied()?,
            BgAction::PickHero {
                id: UNKNOWN_ID.into(),
            },
        )),
        // A card no shop, hand or board holds.
        3 => {
            let uid = UNKNOWN_UID + rng.int(9_000) as u32;
            let action = match rng.int(4) {
                0 => BgAction::Buy { uid },
                1 => BgAction::Play {
                    uid,
                    lane: Some(1),
                    target: None,
                },
                2 => BgAction::Sell { uid },
                _ => BgAction::Move { uid, lane: 1 },
            };
            Some(act(rng.pick(&living).copied()?, action))
        }
        // An id no offer holds.
        4 if state.phase == BgPhase::Shop => Some(act(
            rng.pick(&living).copied()?,
            if rng.coin() {
                BgAction::PickAugment {
                    id: UNKNOWN_ID.into(),
                }
            } else {
                BgAction::SwapAugment {
                    id: UNKNOWN_ID.into(),
                }
            },
        )),
        4 => Some(act(
            rng.pick(&living).copied()?,
            BgAction::PickHero {
                id: UNKNOWN_ID.into(),
            },
        )),
        // The last applied step verbatim: a pick twice, a buy of what is gone.
        5 => last_ok.clone(),
        // A stale round on what names one.
        6 if state.phase == BgPhase::Shop => Some(act(
            rng.pick(&living).copied()?,
            if rng.coin() {
                BgAction::Refresh {
                    round: state.round + 5,
                }
            } else {
                BgAction::HeroPower {
                    round: state.round - 3,
                    target: None,
                }
            },
        )),
        6 => Some(act(
            rng.pick(&living).copied()?,
            BgAction::Refresh { round: state.round },
        )),
        // A seat handover: a bot's strength, a person's, none that a bot has, or no such seat.
        7 => match rng.int(4) {
            0 => Some(BgStep::Seat {
                seat: rng.pick(&living).copied()?,
                bot: Some(rng.int(BG_BOT_NOISE.len() as i32 + 1) as usize),
            }),
            1 => Some(BgStep::Seat {
                seat: rng.pick(&living).copied()?,
                bot: None,
            }),
            2 => Some(BgStep::Seat {
                seat: rng.pick(&living).copied()?,
                bot: Some(BG_BOT_NOISE.len() + 9),
            }),
            _ => Some(BgStep::Seat {
                seat: seats + 2,
                bot: None,
            }),
        },
        // Malformed: a Unit with no lane, a lane past the board, or a tier past the next.
        8 => {
            let at = rng.pick(&living).copied()?;
            let hand = state.seats[at]
                .hand
                .iter()
                .find(|card| !content.spells.contains_key(&card.id))
                .map(|card| card.uid);
            match (hand, rng.int(3)) {
                (Some(uid), 0) => Some(act(
                    at,
                    BgAction::Play {
                        uid,
                        lane: None,
                        target: None,
                    },
                )),
                (Some(uid), _) => Some(act(
                    at,
                    BgAction::Play {
                        uid,
                        lane: Some(99),
                        target: None,
                    },
                )),
                _ => Some(act(
                    at,
                    BgAction::TierUp {
                        tier: state.seats[at].tier + 9,
                    },
                )),
            }
        }
        // An option of the first find, by a seat whose hand is full if one has any.
        9 => {
            let at = living
                .into_iter()
                .filter(|seat| {
                    state.seats[*seat]
                        .finds
                        .first()
                        .is_some_and(|find| !find.options.is_empty())
                })
                .max_by_key(|seat| state.seats[*seat].hand.len())?;
            let uid = rng.pick(&state.seats[at].finds[0].options)?.uid;
            Some(act(at, BgAction::PickFind { uid }))
        }
        // A card a shop does sell, to a seat with no gold or no room for it if there is one.
        10 if state.phase == BgPhase::Shop => {
            let mut owed = Vec::new();
            let mut sold = Vec::new();
            for seat in living {
                let own = bg_view(state, content, seat).own;
                for card in on_sale(&own) {
                    let refused = own.hand.len() >= BG_HAND_MAX || own.gold < card.gold;
                    if refused { &mut owed } else { &mut sold }.push((seat, card.uid));
                }
            }
            let (seat, uid) = *rng.pick(if owed.is_empty() { &sold } else { &owed })?;
            Some(act(seat, BgAction::Buy { uid }))
        }
        draw @ 11..=14 => {
            return forge_target(rng, state, content, &living, draw).map(|(step, owed)| (step, Some(owed)));
        }
        // Seldom a concede, else a freeze toggle: refused past the shop's end or its cap.
        _ if rng.int(6) == 0 => Some(act(rng.pick(&living).copied()?, BgAction::Concede)),
        _ => {
            let at = rng.pick(&living).copied()?;
            let on = !state.seats[at].shop.frozen;
            Some(act(at, BgAction::Freeze { on }))
        }
    };
    step.map(|step| (step, None))
}

/// A target carrier's refused form, `draw` naming which. Only in a shop: outside one the phase refuses first.
fn forge_target(
    rng: &mut Rng,
    state: &BgState,
    content: &BgContent,
    living: &[usize],
    draw: i32,
) -> Option<(BgStep, Owed)> {
    if state.phase != BgPhase::Shop {
        return None;
    }
    let unknown = UNKNOWN_UID + rng.int(9_000) as u32;
    let own = |seat: usize| bg_view(state, content, seat).own;
    match draw {
        // A find never offered, to a seat with one open if any has, so the options are what refuses it.
        11 => {
            let open: Vec<usize> = living
                .iter()
                .copied()
                .filter(|seat| !state.seats[*seat].finds.is_empty())
                .collect();
            let seat = *rng.pick(if open.is_empty() { living } else { &open })?;
            Some((act(seat, BgAction::PickFind { uid: unknown }), Owed::UnknownFind))
        }
        // An aimed card at no Unit there is. A Unit takes a free lane, since the lane is checked first.
        12 => {
            let mut plays = Vec::new();
            for &seat in living {
                let free = state.seats[seat].board.iter().position(Option::is_none);
                for card in own(seat).hand.iter().filter(|card| card.targets.is_some()) {
                    if card.id.as_ref().is_some_and(|id| content.spells.contains_key(id)) {
                        plays.push((seat, card.uid, None));
                    } else if let Some(lane) = free {
                        plays.push((seat, card.uid, Some(lane as i32 + 1)));
                    }
                }
            }
            let (seat, uid, lane) = *rng.pick(&plays)?;
            let target = Some(unknown);
            Some((
                act(seat, BgAction::Play { uid, lane, target }),
                Owed::UnknownPlayTarget,
            ))
        }
        // An aimed hero power that could be used now, at no Unit there is or at nobody.
        13 => {
            let ready: Vec<usize> = living
                .iter()
                .copied()
                .filter(|&seat| {
                    let own = own(seat);
                    own.power_targets.is_some() && own.power_refusal.is_none()
                })
                .collect();
            let seat = *rng.pick(&ready)?;
            let (target, owed) = if rng.coin() {
                (Some(unknown), Owed::UnknownPowerTarget)
            } else {
                (None, Owed::PowerAtNobody)
            };
            let round = state.round;
            Some((act(seat, BgAction::HeroPower { round, target }), owed))
        }
        // A target under a stale round, or a tier the seat is at or past.
        _ => {
            let seat = *rng.pick(living)?;
            let tier = state.seats[seat].tier;
            let (action, owed) = match rng.int(3) {
                0 => (
                    BgAction::HeroPower {
                        round: state.round + *rng.pick(&[-3, -1, 1, 5])?,
                        target: Some(unknown),
                    },
                    Owed::StalePowerTarget,
                ),
                1 => (BgAction::TierUp { tier }, Owed::TierNow),
                _ => (BgAction::TierUp { tier: rng.int(tier) }, Owed::TierBelow),
            };
            Some((act(seat, action), owed))
        }
    }
}

fn act(seat: usize, action: BgAction) -> BgStep {
    BgStep::Act { seat, action }
}

/// The pool whole, no fight refused, every open augment offer right, every fight's damage its parts under
/// the round's cap, every place awarded once, one rival view leaking nothing, every seat inside its caps
/// and its results its fights', after step `at`, which took `before` to `state`.
fn check_after(
    before: &BgState,
    state: &BgState,
    step: &BgStep,
    content: &BgContent,
    view: Viewer,
    at: usize,
) -> Result<(), String> {
    if let Some(fault) = bg_pool_fault(state, content) {
        return Err(format!("step {at}: the pool is not whole: {fault}"));
    }
    if let Some(error) = state.fights.iter().find_map(|fight| fight.refused.as_ref()) {
        return Err(format!(
            "step {at}: round {}, a fight refused: {error}",
            state.round
        ));
    }
    if let Some(fault) = super::offer_fault(state, content) {
        return Err(format!("step {at}: {fault}"));
    }
    check_places(state, at)?;
    check_view(state, content, view, at)?;
    check_caps(state, content, at)?;
    if let Some(fault) = super::damage_fault(state, content) {
        return Err(format!("step {at}: {fault}"));
    }
    if let Some(fault) = super::result_fault(before, state, step) {
        return Err(format!("step {at}: {fault}"));
    }
    Ok(())
}

/// No two seats share a place, and once the game is over the places run 1 to its seats (§18.9).
fn check_places(state: &BgState, at: usize) -> Result<(), String> {
    let mut held = std::collections::BTreeSet::new();
    for (seat, own) in state.seats.iter().enumerate() {
        if let Some(place) = own.place {
            if !(1..=state.seats.len() as i32).contains(&place) {
                return Err(format!("step {at}: seat {seat} placed {place}"));
            }
            if !held.insert(place) {
                return Err(format!("step {at}: place {place} awarded twice"));
            }
        }
    }
    if state.phase == BgPhase::Over {
        let want: Vec<i32> = (1..=state.seats.len() as i32).collect();
        let mut have: Vec<i32> = held.into_iter().collect();
        have.sort_unstable();
        if have != want {
            return Err(format!("step {at}: the game is over with places {have:?}"));
        }
    }
    Ok(())
}

/// What one rival view lets out: one seat's view of every seat holds of the others only what §18.10
/// names (R9249009): no hero or armor while heroes are picked, no last warband before the end, the last few
/// results, and no hand, shop, gold, find, offer, backrow or pool in the bargain.
fn check_view(state: &BgState, content: &BgContent, view: Viewer, at: usize) -> Result<(), String> {
    let viewer = at % state.seats.len();
    let view = view(state, content, viewer);
    for (other, rival) in view.seats.iter().enumerate() {
        if other != viewer && state.phase == BgPhase::Hero && rival.hero.is_some() {
            return Err(format!("step {at}: seat {other}'s hero shows in the heroes"));
        }
        if rival.finish.is_some() != (state.phase == BgPhase::Over) {
            return Err(format!("step {at}: seat {other}'s last warband shows too soon"));
        }
        if other != viewer && rival.results.len() > BG_RIVAL_RESULTS {
            return Err(format!(
                "step {at}: seat {other} shows more than its last results"
            ));
        }
        let had = &state.seats[other].results;
        if other != viewer && rival.results != had[had.len().saturating_sub(BG_RIVAL_RESULTS)..] {
            return Err(format!(
                "step {at}: seat {other} shows other results than its last ones"
            ));
        }
        if other != viewer && state.phase == BgPhase::Hero && rival.armor != 0 {
            return Err(format!("step {at}: seat {other}'s armor shows in the heroes"));
        }
    }
    let shown = serde_json::to_value(&view).map_err(|error| format!("step {at}: no view: {error}"))?;
    for rival in shown["seats"].as_array().cloned().unwrap_or_default() {
        for hidden in ["hand", "shop", "gold", "finds", "offer", "backrow", "pool"] {
            if rival.get(hidden).is_some_and(|held| !held.is_null()) {
                return Err(format!("step {at}: a rival view holds {hidden}"));
            }
        }
    }
    if shown.get("pool").is_some_and(|held| !held.is_null()) {
        return Err(format!("step {at}: a view holds the pool"));
    }
    Ok(())
}

/// Every seat inside what the shop, the round and the board allow, after step `at` (SPEC §§18.1–18.4):
/// a hand holds at most `BG_HAND_MAX`, gold never drops below empty (a seat dealt ten that sells holds
/// eleven, so the round-start maximum is no upper bound here), a board holds at most `BG_LANES` zones,
/// a backrow holds no card past its tier's open slots and at most `BG_BACKROW_UNITS` Units (R9948000
/// scopes that cap to Units), a shop takes at most `BG_ACTIONS_MAX` actions, and results hold at most
/// one combat per round played. Beside the pool's wholeness (R9249001), the places and the rival view
/// (R9249009): `check_after` runs it after those, so a lobby that breaks both still reports the pool.
fn check_caps(state: &BgState, content: &BgContent, at: usize) -> Result<(), String> {
    for (seat, own) in state.seats.iter().enumerate() {
        if own.hand.len() > BG_HAND_MAX {
            return Err(format!(
                "step {at}: seat {seat} holds {} cards past its hand of {BG_HAND_MAX}",
                own.hand.len()
            ));
        }
        if own.gold < 0 {
            return Err(format!(
                "step {at}: seat {seat} holds {} gold below empty",
                own.gold
            ));
        }
        if own.board.len() > BG_LANES {
            return Err(format!(
                "step {at}: seat {seat} holds {} lanes past its {BG_LANES} lanes",
                own.board.len()
            ));
        }
        let open = usize::try_from(own.tier)
            .ok()
            .and_then(|tier| tier.checked_sub(1))
            .and_then(|tier| BG_BACKROW_SLOTS.get(tier))
            .copied();
        let Some(open) = open else {
            return Err(format!("step {at}: seat {seat} sits at tier {}", own.tier));
        };
        if own
            .backrow
            .iter()
            .enumerate()
            .skip(open)
            .any(|(_, slot)| slot.is_some())
        {
            return Err(format!(
                "step {at}: seat {seat} holds a card past its {open} open backrow slots"
            ));
        }
        let units = own
            .backrow
            .iter()
            .take(open)
            .flatten()
            .filter(|card| content.units.contains_key(&card.id))
            .count();
        if units > BG_BACKROW_UNITS {
            return Err(format!(
                "step {at}: seat {seat} holds {units} Units past its backrow of {BG_BACKROW_UNITS}"
            ));
        }
        if own.counts.actions > BG_ACTIONS_MAX {
            return Err(format!(
                "step {at}: seat {seat} took {} actions past its {BG_ACTIONS_MAX}",
                own.counts.actions
            ));
        }
        let rounds = state.round.max(0) as usize;
        if own.results.len() > rounds {
            return Err(format!(
                "step {at}: seat {seat} holds {} results past its {rounds} rounds",
                own.results.len()
            ));
        }
    }
    Ok(())
}

const CAP: &str = "You have done all that one shop has time for.";

/// Why a refusal is owed: every sentence `bg_step` answers a refused action with. A refusal the set holds
/// no form of fails the lobby, so a new wording lands in the same change as the wave that found it.
fn check_refusal(refusal: &str) -> Result<(), String> {
    if refusal.is_empty() {
        return Err("a refusal with no words".into());
    }
    if KNOWN_REFUSALS.contains(&refusal) || KNOWN_FORMS.iter().any(|form| form(refusal)) {
        return Ok(());
    }
    Err(format!("an unknown refusal: {refusal}"))
}

/// Every fixed refusal `bg_step` owes.
const KNOWN_REFUSALS: &[&str] = &[
    "There is no such seat.",
    "That came too late: the game has moved on.",
    "The game is over.",
    "You are out of this game.",
    "Heroes are picked before the first shop.",
    "The shop is closed.",
    CAP,
    "You have picked your hero.",
    "That is not one of the options.",
    "You have no augment to pick.",
    "You have swapped that one already.",
    "There is no other augment left to swap to.",
    "That card is not in your shop.",
    "Your hand is full.",
    "Your hand is full: play or sell a card first.",
    "That card is not there anymore.",
    "Choose a lane.",
    "There is no such lane.",
    "That backrow slot opens at a higher tavern tier.",
    "A Unit stands there: move it first.",
    "Only Units and Field Spells can be sold.",
    "Only a Unit can move to a lane.",
    "You have no shop this round.",
    "Your tavern is at the top tier.",
    "You have nothing to pick.",
    "The shop has no Unit to use this on.",
    "You have no Unit to use this on.",
    "Choose a Unit first.",
    "That Unit cannot be chosen for this.",
    "Only a Unit with Flexible or Flying can stand in the backrow.",
    "That lane is taken.",
    "That Unit is Dormant: equip it once it wakes.",
    "Your backrow has no empty slot.",
    "No Trap is left to arm.",
];

/// The refusals with a number or a name in them: a price, a tier, a power, a Trap or a tribe's want.
const KNOWN_FORMS: &[fn(&str) -> bool] = &[
    |refusal| refusal.starts_with("Not enough gold: this costs "),
    |refusal| refusal.starts_with("Your next tier is "),
    |refusal| refusal.starts_with("You can use your hero power again "),
    |refusal| refusal.starts_with("Pick one of your "),
    |refusal| refusal.starts_with("You have no "),
    |refusal| refusal.ends_with(" works on its own.") || refusal.ends_with(" is spent for this game."),
    |refusal| refusal.ends_with(" is already set: one of each Trap at a time."),
    |refusal| refusal.starts_with("Only ") && refusal.ends_with(" Units fit in your backrow."),
    |refusal| refusal.starts_with("There is no bot strength "),
    |refusal| refusal.starts_with("A lobby has "),
];

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_run::battlegrounds::{BgCard, BgOutcome, BgResult};
    use jackioh_run::config::BG_SEATS_MAX;

    /// Lobbies the pull request's run plays: dozens of seeds, under a minute.
    const PR_SEEDS: u32 = 24;
    /// Lobbies the daily wave plays.
    const DAILY_SEEDS: u32 = 300;

    fn content() -> BgContent {
        jackioh_cards::register_all();
        bg_content()
    }

    /// `FuzzArgs` forcing nothing: an unforced lobby of `seed`'s lobbies.
    fn unforced(seed: &str, from: u32, seeds: u32) -> FuzzArgs {
        FuzzArgs {
            seeds,
            from,
            seed: seed.to_string(),
            units: Vec::new(),
            heroes: Vec::new(),
            augments: Vec::new(),
            backrow: Vec::new(),
            spells: Vec::new(),
            json: false,
        }
    }

    fn play(seed: &str, index: u32) -> FuzzLobby {
        play_lobby(&content(), &unforced(seed, 0, 1), index, bg_step, bg_view)
            .unwrap_or_else(|fault| panic!("{fault}"))
    }

    fn wave(seed: &str, from: u32, seeds: u32, stepper: Stepper) -> (Vec<FuzzLobby>, Vec<BgFault>) {
        play_wave(&content(), &unforced(seed, from, seeds), stepper)
    }

    /// The seed and the first lobby a fault's `reproduce:` line names.
    fn reproduced(fault: &str) -> (String, u32) {
        let (_, line) = fault.split_once("\n  reproduce: ").expect("a reproduce line");
        let words: Vec<&str> = line.split_whitespace().collect();
        let after = |flag: &str| {
            let at = words.iter().position(|word| *word == flag).expect("the flag");
            words[at + 1]
        };
        assert_eq!(after("--seeds"), "1");
        (
            after("--seed").to_string(),
            after("--from").parse().expect("a number"),
        )
    }

    const OWED: [Owed; 7] = [
        Owed::UnknownFind,
        Owed::UnknownPlayTarget,
        Owed::UnknownPowerTarget,
        Owed::PowerAtNobody,
        Owed::StalePowerTarget,
        Owed::TierNow,
        Owed::TierBelow,
    ];

    fn lobbies(seeds: u32) {
        let (played, faults) = wave("fuzz", 0, seeds, bg_step);
        assert!(faults.is_empty(), "{faults:?}");
        let applied: usize = played.iter().map(FuzzLobby::applied).sum();
        let refusals: Vec<&Refused> = played.iter().flat_map(|lobby| &lobby.refusals).collect();
        let refused = refusals.len();
        assert!(applied > refused, "{applied} applied and {refused} refused");
        let met = |what: fn(&BgAction) -> bool, words: &str| {
            let any = refusals.iter().any(|(step, _, refusal)| {
                matches!(step, BgStep::Act { action, .. } if what(action)) && refusal.starts_with(words)
            });
            assert!(any, "nothing was refused with '{words}' in {seeds} lobbies");
        };
        let buys = |action: &BgAction| matches!(action, BgAction::Buy { .. });
        met(|_| true, CAP);
        met(buys, "Not enough gold: this costs ");
        met(buys, "Your hand is full.");
        met(
            |action| matches!(action, BgAction::PickFind { .. }),
            "Your hand is full: play or sell a card first.",
        );
        for owed in OWED {
            let any = refusals.iter().any(|(_, forged, _)| *forged == Some(owed));
            assert!(any, "no {owed:?} was forged in {seeds} lobbies");
        }
    }

    #[test]
    fn fuzz_random_shops_hold_fold_pool_places_and_views() {
        lobbies(PR_SEEDS);
    }

    #[test]
    fn fuzz_forges_every_target_refusal() {
        let content = content();
        let mut missing = OWED.to_vec();
        for index in 0..PR_SEEDS {
            let seed = format!("forged-{index}");
            let mut state = bg_create(&lobby_setup(&seed, index), &content).expect("a lobby");
            let mut rng = Rng::new(&seed, 0);
            for at in 0..STEPS_MAX {
                if missing.is_empty() {
                    return;
                }
                if state.phase == BgPhase::Over {
                    break;
                }
                if let Some((step, Some(owed))) = forge(&mut rng, &state, &content, &None) {
                    let before = state.clone();
                    let capped = seat_capped(&state, &step);
                    let entry = BgEntry {
                        salt: format!("forged-{at}"),
                        step,
                    };
                    let refusal = bg_step(&state, &content, &entry).expect_err("a forgery applied");
                    assert_eq!(
                        bg_step(&state, &content, &entry),
                        Err(refusal.clone()),
                        "{owed:?}"
                    );
                    assert!(owed.answered_by(&refusal, capped), "{owed:?}: {refusal}");
                    assert!(state == before, "{owed:?} changed the state");
                    missing.retain(|left| *left != owed);
                }
                let step = bg_bot_leaning_step(&state, &content, BG_BOT_TASTE_TRIBE);
                let entry = BgEntry {
                    salt: format!("walk-{at}"),
                    step: step.unwrap_or(BgStep::EndPhase),
                };
                state = bg_step(&state, &content, &entry).expect("a bot's step");
            }
        }
        panic!("never forged: {missing:?}");
    }

    /// What `entry` has a seat do.
    fn acted(entry: &BgEntry) -> Option<(usize, &BgAction)> {
        match &entry.step {
            BgStep::Act { seat, action } => Some((*seat, action)),
            _ => None,
        }
    }

    /// A lobby that applies the steps `wrong` picks, changing nothing.
    macro_rules! accepting {
        ($wrong:expr) => {
            |state, content, entry| {
                let wrong: fn(&BgState, &BgContent, usize, &BgAction) -> bool = $wrong;
                if acted(entry).is_some_and(|(seat, action)| wrong(state, content, seat, action)) {
                    return Ok(state.clone());
                }
                bg_step(state, content, entry)
            }
        };
    }

    #[test]
    fn fuzz_a_wrongly_applied_forgery_prints_its_reproduce_line() {
        let planted: [(Owed, Stepper); 7] = [
            (
                Owed::UnknownFind,
                accepting!(|_, _, _, action| matches!(
                    action,
                    BgAction::PickFind { uid } if *uid >= UNKNOWN_UID
                )),
            ),
            (
                Owed::UnknownPlayTarget,
                accepting!(|_, _, _, action| matches!(
                    action,
                    BgAction::Play { target: Some(target), .. } if *target >= UNKNOWN_UID
                )),
            ),
            (
                Owed::UnknownPowerTarget,
                accepting!(|state, _, _, action| matches!(
                    action,
                    BgAction::HeroPower { round, target: Some(target) }
                        if *round == state.round && *target >= UNKNOWN_UID
                )),
            ),
            (
                Owed::PowerAtNobody,
                accepting!(|state, content, seat, action| {
                    let BgAction::HeroPower { round, target: None } = action else {
                        return false;
                    };
                    let own = bg_view(state, content, seat).own;
                    *round == state.round && own.power_targets.is_some() && own.power_refusal.is_none()
                }),
            ),
            (
                Owed::StalePowerTarget,
                accepting!(|state, _, _, action| matches!(
                    action,
                    BgAction::HeroPower { round, target: Some(_) } if *round != state.round
                )),
            ),
            (
                Owed::TierNow,
                accepting!(|state, _, seat, action| matches!(
                    action,
                    BgAction::TierUp { tier } if *tier == state.seats[seat].tier
                )),
            ),
            (
                Owed::TierBelow,
                accepting!(|state, _, seat, action| matches!(
                    action,
                    BgAction::TierUp { tier } if *tier < state.seats[seat].tier
                )),
            ),
        ];
        for (owed, stepper) in planted {
            let says = format!("a forged {owed:?} was not refused");
            let (_, faults) = wave("planted", 0, PR_SEEDS, stepper);
            let fault = faults.iter().find(|fault| fault.message.contains(&says));
            let fault = fault.unwrap_or_else(|| panic!("no '{says}' in {faults:?}"));
            let (seed, from) = reproduced(&fault.display(&unforced("planted", 0, PR_SEEDS)));
            assert_eq!(
                wave(&seed, from, 1, stepper).1,
                std::slice::from_ref(fault),
                "the line replays the fault"
            );
        }
    }

    #[test]
    fn fuzz_a_view_of_a_rivals_wrong_results_prints_its_reproduce_line() {
        let planted: [Viewer; 2] = [
            // Its first results, as many as it is owed.
            |state, content, seat| {
                let mut view = bg_view(state, content, seat);
                for (other, rival) in view.seats.iter_mut().enumerate() {
                    if other != seat {
                        rival.results = state.seats[other].results[..rival.results.len()].to_vec();
                    }
                }
                view
            },
            // One fewer than it is owed.
            |state, content, seat| {
                let mut view = bg_view(state, content, seat);
                for (other, rival) in view.seats.iter_mut().enumerate() {
                    if other != seat && !rival.results.is_empty() {
                        rival.results.remove(0);
                    }
                }
                view
            },
        ];
        let content = content();
        let says = "shows other results than its last ones";
        for view in planted {
            let (_, faults) = play_viewed_wave(&content, &unforced("fuzz", 0, 3), bg_step, view);
            let fault = faults.iter().find(|fault| fault.message.contains(says));
            let fault = fault.unwrap_or_else(|| panic!("no '{says}' in {faults:?}"));
            let (seed, from) = reproduced(&fault.display(&unforced("fuzz", 0, 3)));
            assert_eq!(
                play_viewed_wave(&content, &unforced(&seed, from, 1), bg_step, view).1,
                std::slice::from_ref(fault),
                "the line replays the fault"
            );
        }
    }

    #[test]
    fn fuzz_seed_replays_from_its_reproduce_line() {
        let first = play("replay", 3);
        assert!(first.applied() > 0 && !first.refusals.is_empty(), "a quiet lobby");
        let line = format!("\n  reproduce: {}", reproduce_line(&unforced("replay", 0, 1), 3));
        let (seed, from) = reproduced(&line);
        assert_eq!((seed.as_str(), from), ("replay", 3));
        let second = play(&seed, from);
        assert_eq!(
            first.steps, second.steps,
            "the reproduce line replays the same steps"
        );
        assert_eq!(first.refusals, second.refusals);
    }

    /// Lobby `planted-1` alone meets `fault`, at step 5.
    fn planted(fault: Stepper, says: &str) {
        let (held, faults) = wave("planted", 0, 3, fault);
        assert_eq!((held.len(), faults.len()), (2, 1), "{faults:?}");
        assert!(faults[0].message.starts_with("planted-1: "), "{:?}", faults[0]);
        assert!(faults[0].message.contains(says), "{:?}", faults[0]);
        let (seed, from) = reproduced(&faults[0].display(&unforced("planted", 0, 3)));
        assert_eq!((seed.as_str(), from), ("planted", 1));
        assert_eq!(
            wave(&seed, from, 1, fault).1,
            faults,
            "the line replays the fault"
        );
    }

    fn is_planted(state: &BgState, entry: &BgEntry) -> bool {
        state.seed == "planted-1" && entry.salt == "fuzz-5"
    }

    #[test]
    fn fuzz_a_panicking_lobby_prints_its_reproduce_line() {
        planted(
            |state, content, entry| {
                assert!(!is_planted(state, entry), "a planted panic");
                bg_step(state, content, entry)
            },
            "a planted panic",
        );
    }

    #[test]
    fn fuzz_a_wrongly_refused_step_prints_its_reproduce_line() {
        planted(
            |state, content, entry| {
                if is_planted(state, entry) {
                    return Err("A planted refusal.".into());
                }
                bg_step(state, content, entry)
            },
            "A planted refusal.",
        );
    }

    #[test]
    fn fuzz_a_lobby_past_its_step_bound_fails_with_its_reproduce_line() {
        let stuck: Stepper = |state, _, _| Ok(state.clone());
        let (held, faults) = wave("bound", 0, 1, stuck);
        assert_eq!((held.len(), faults.len()), (0, 1), "{faults:?}");
        assert!(faults[0].message.starts_with("bound-0: "), "{:?}", faults[0]);
        let rendered = faults[0].display(&unforced("bound", 0, 1));
        for want in [
            &format!("no end after {STEPS_MAX}"),
            "applied, in round",
            &reproduce_line(&unforced("bound", 0, 1), 0),
        ] {
            assert!(rendered.contains(want), "{rendered}: {want}");
        }
        let (seed, from) = reproduced(&rendered);
        assert_eq!((seed.as_str(), from), ("bound", 0));
        assert_eq!(
            wave(&seed, from, 1, stuck).1,
            faults,
            "the line replays the fault"
        );
    }

    /// A card outside the pool (SPEC §18.2): a tavern spell or a backrow card, holding no copies
    /// out of it, so a planted over-cap hand or backrow still folds whole and faults as a cap.
    fn off_pool(content: &BgContent) -> BgCard {
        let id = content
            .spells
            .keys()
            .chain(content.backrow.keys())
            .next()
            .expect("a spell or a backrow card")
            .clone();
        BgCard {
            id,
            uid: UNKNOWN_UID,
            ..BgCard::default()
        }
    }

    #[test]
    fn fuzz_a_hand_past_its_cap_prints_its_reproduce_line() {
        planted(
            |state, content, entry| {
                if !is_planted(state, entry) {
                    return bg_step(state, content, entry);
                }
                let mut after = bg_step(state, content, entry).unwrap_or_else(|_| state.clone());
                let card = off_pool(content);
                while after.seats[0].hand.len() <= BG_HAND_MAX {
                    let uid = UNKNOWN_UID + after.seats[0].hand.len() as u32;
                    after.seats[0].hand.push(BgCard { uid, ..card.clone() });
                }
                Ok(after)
            },
            "past its hand of",
        );
    }

    #[test]
    fn fuzz_negative_gold_prints_its_reproduce_line() {
        planted(
            |state, content, entry| {
                if !is_planted(state, entry) {
                    return bg_step(state, content, entry);
                }
                let mut after = bg_step(state, content, entry).unwrap_or_else(|_| state.clone());
                after.seats[0].gold = -1;
                Ok(after)
            },
            "gold below empty",
        );
    }

    #[test]
    fn fuzz_a_board_past_its_lanes_prints_its_reproduce_line() {
        planted(
            |state, content, entry| {
                if !is_planted(state, entry) {
                    return bg_step(state, content, entry);
                }
                let mut after = bg_step(state, content, entry).unwrap_or_else(|_| state.clone());
                after.seats[0].board.push(None);
                Ok(after)
            },
            "lanes past its",
        );
    }

    #[test]
    fn fuzz_a_backrow_past_its_slots_prints_its_reproduce_line() {
        planted(
            |state, content, entry| {
                if !is_planted(state, entry) {
                    return bg_step(state, content, entry);
                }
                let mut after = bg_step(state, content, entry).unwrap_or_else(|_| state.clone());
                let open = BG_BACKROW_SLOTS[after.seats[0].tier as usize - 1];
                let card = off_pool(content);
                while after.seats[0].backrow.len() <= open {
                    after.seats[0].backrow.push(None);
                }
                after.seats[0].backrow[open] = Some(card);
                Ok(after)
            },
            "open backrow slots",
        );
    }

    #[test]
    fn fuzz_a_backrow_past_its_units_prints_its_reproduce_line() {
        planted(
            |state, content, entry| {
                if !is_planted(state, entry) {
                    return bg_step(state, content, entry);
                }
                let mut after = bg_step(state, content, entry).unwrap_or_else(|_| state.clone());
                after.seats[0].tier = BG_BACKROW_SLOTS.len() as i32;
                let id = content.units.keys().next().expect("a unit").clone();
                for (slot, held) in after.seats[0]
                    .backrow
                    .iter_mut()
                    .enumerate()
                    .take(BG_BACKROW_UNITS + 1)
                {
                    let uid = UNKNOWN_UID + slot as u32;
                    *held = Some(BgCard {
                        id: id.clone(),
                        uid,
                        ..BgCard::default()
                    });
                }
                Ok(after)
            },
            "Units past its backrow",
        );
    }

    #[test]
    fn fuzz_actions_past_their_cap_prints_its_reproduce_line() {
        planted(
            |state, content, entry| {
                if !is_planted(state, entry) {
                    return bg_step(state, content, entry);
                }
                let mut after = bg_step(state, content, entry).unwrap_or_else(|_| state.clone());
                after.seats[0].counts.actions = BG_ACTIONS_MAX + 1;
                Ok(after)
            },
            "actions past its",
        );
    }

    #[test]
    fn fuzz_results_past_the_rounds_print_its_reproduce_line() {
        planted(
            |state, content, entry| {
                if !is_planted(state, entry) {
                    return bg_step(state, content, entry);
                }
                let mut after = bg_step(state, content, entry).unwrap_or_else(|_| state.clone());
                while after.seats[0].results.len() <= after.round.max(0) as usize {
                    after.seats[0].results.push(Default::default());
                }
                Ok(after)
            },
            "results past its",
        );
    }

    /// Lobby `planted-1`'s step, `wrong` done to the first line a combat's end records that it changes.
    fn misrecorded(
        state: &BgState,
        content: &BgContent,
        entry: &BgEntry,
        wrong: fn(&mut BgResult),
    ) -> Result<BgState, String> {
        let mut after = bg_step(state, content, entry)?;
        let ends = state.phase == BgPhase::Combat && entry.step == BgStep::EndPhase;
        if state.seed == "planted-1" && ends {
            for (was, own) in state.seats.iter().zip(&mut after.seats) {
                let fresh = own.results.len() > was.results.len();
                let Some(line) = own.results.last_mut().filter(|_| fresh) else {
                    continue;
                };
                let right = *line;
                wrong(line);
                if *line != right {
                    break;
                }
            }
        }
        Ok(after)
    }

    #[test]
    fn fuzz_a_result_that_is_not_its_fights_prints_its_reproduce_line() {
        let flipped: Stepper = |state, content, entry| {
            misrecorded(state, content, entry, |line| {
                line.outcome = match line.outcome {
                    BgOutcome::Won => BgOutcome::Lost,
                    BgOutcome::Lost => BgOutcome::Won,
                    BgOutcome::Tied => BgOutcome::Tied,
                };
            })
        };
        // A seat no lobby holds.
        let foe: Stepper =
            |state, content, entry| misrecorded(state, content, entry, |line| line.foe.seat += BG_SEATS_MAX);
        let stale: Stepper =
            |state, content, entry| misrecorded(state, content, entry, |line| line.round -= 1);
        for fault in [flipped, foe, stale] {
            planted(fault, ", seat ");
            let (_, faults) = wave("planted", 1, 1, fault);
            assert!(faults[0].message.contains(": round "), "{}", faults[0].message);
            assert!(
                faults[0].message.contains(" recorded [BgResult"),
                "{}",
                faults[0].message
            );
        }
    }

    #[test]
    #[ignore = "daily: 300 seeded random-action lobbies; fuzz_random_shops_hold_fold_pool_places_and_views keeps the invariants per pull request"]
    fn fuzz_daily_wave() {
        lobbies(DAILY_SEEDS);
    }

    #[test]
    fn bg_failure_signature_blanks_lobby_and_step_numbers() {
        let one = "fuzz-3: step 41: the pool is not whole: R9249001";
        let two = "fuzz-97: step 5: the pool is not whole: R9249001";
        let one_sig = bg_signature(one);
        assert_eq!(one_sig, bg_signature(two), "one lobby's number is not its bug");
        assert!(one_sig.starts_with("[bg] "), "{one_sig}");
        assert!(one_sig.contains("the pool is not whole"), "{one_sig}");
        assert!(
            one_sig.contains("R9249001"),
            "a ruling cite survives blanking: {one_sig}"
        );
        assert!(
            !one_sig.contains("fuzz-3") && !one_sig.contains("step 41"),
            "lobby and step numbers blank out: {one_sig}"
        );
    }

    #[test]
    fn bg_wave_json_lists_failures_with_signatures_the_slice_judges() {
        let args = FuzzArgs {
            json: true,
            ..unforced("fuzz", 7, 4)
        };
        let faults = vec![
            BgFault {
                seed: 8,
                message: "fuzz-8: step 12: place 2 awarded twice".into(),
            },
            BgFault {
                seed: 10,
                message: "fuzz-10: its log folds to another state".into(),
            },
        ];
        let json = wave_json(&args, &faults);
        assert_eq!(json["from"], serde_json::json!(7));
        assert_eq!(json["ran"], serde_json::json!(4));
        assert_eq!(json["passed"], serde_json::json!(2));
        let failures = json["failures"].as_array().expect("failures is an array");
        assert_eq!(failures.len(), 2);
        for (failure, fault) in failures.iter().zip(&faults) {
            assert_eq!(failure["seed"], serde_json::json!(fault.seed));
            assert_eq!(failure["message"], serde_json::json!(fault.message));
            assert_eq!(failure["stage"], serde_json::json!("bg"));
            let signature = failure["signature"].as_str().expect("a string signature");
            assert!(!signature.is_empty(), "{failure}");
            assert_eq!(signature, bg_signature(&fault.message), "{failure}");
        }
        assert_eq!(failures[0]["step"], serde_json::json!(12));
        assert!(failures[1]["step"].is_null(), "no step named: {}", failures[1]);
    }

    /// Named content is dealt or picked within a few forced lobbies, unknown ids error, and the
    /// same seed twice folds to the same steps, fault-free (#10682).
    #[test]
    fn forced_fuzz_lobby_holds_named_pieces() {
        let content = content();
        let named = || FuzzArgs {
            seeds: 8,
            from: 0,
            seed: "forced".into(),
            units: vec!["bg-jewelosco-scarab".into()],
            heroes: vec!["bg-hero-gary".into()],
            augments: vec!["bg-aug-stimmycheck".into()],
            backrow: vec!["bg-plagiarized-false-positive".into()],
            spells: vec!["bg-the-coin".into()],
            json: false,
        };
        assert!(super::super::check_forcing("fuzz", &content, &forcing_as_sim(&named(), 0)).is_ok());
        for (flag, ids) in [
            ("units", vec!["bg-no-such-unit".to_string()]),
            ("heroes", vec!["bg-hero-nope".to_string()]),
            ("augments", vec!["bg-aug-nope".to_string()]),
            ("backrow", vec!["bg-backrow-nope".to_string()]),
            ("spells", vec!["bg-spell-nope".to_string()]),
        ] {
            let mut wrong = named();
            match flag {
                "units" => wrong.units = ids,
                "heroes" => wrong.heroes = ids,
                "augments" => wrong.augments = ids,
                "backrow" => wrong.backrow = ids,
                _ => wrong.spells = ids,
            }
            let error = super::super::check_forcing("fuzz", &content, &forcing_as_sim(&wrong, 0))
                .expect_err("an unknown id fails fast");
            assert!(
                error
                    .to_string()
                    .starts_with(&format!("battlegrounds fuzz: --{flag} names no such")),
                "{error}"
            );
        }
        let (played, faults) = play_wave(&content, &named(), bg_step);
        assert!(faults.is_empty(), "{faults:?}");
        let mut held: Vec<String> = played
            .iter()
            .flat_map(|lobby| lobby.held.iter().cloned())
            .collect();
        held.sort();
        held.dedup();
        for id in [
            "bg-jewelosco-scarab",
            "bg-hero-gary",
            "bg-aug-stimmycheck",
            "bg-plagiarized-false-positive",
            "bg-the-coin",
        ] {
            assert!(held.contains(&id.to_string()), "{id} was never held: {held:?}");
        }
        let (again, faults) = play_wave(&content, &named(), bg_step);
        assert!(faults.is_empty(), "{faults:?}");
        assert_eq!(played.len(), again.len());
        for (first, second) in played.iter().zip(&again) {
            assert_eq!(first.steps, second.steps, "the same seed replays the same steps");
            assert_eq!(first.refusals, second.refusals);
            assert_eq!(first.held, second.held);
        }
    }
}
