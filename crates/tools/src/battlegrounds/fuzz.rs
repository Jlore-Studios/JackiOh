//! `cargo jackioh battlegrounds fuzz --seeds N [--from M] [--seed X]`: lobbies of bots mixed with
//! forged shop actions, holding every applied step to the log's fold (R9249000), the pool's wholeness
//! (R9249001), singly awarded places (§18.9) and rival-view secrecy (R9249009), and every refusal to the
//! mode's known wording. A failure prints a `reproduce:` line that replays its lobby, and any exits 1.
//!
//! Most steps are `bg_bot_leaning_step`'s, the rest forgeries: a stale-`Ready` round or phase, an action
//! for the wrong phase, unknown card uids and ids, a replayed step, a stale round on `Refresh` or the hero
//! power, a seat handover (sometimes to no valid bot), a malformed `Play` or `TierUp`, an answered find, a
//! conceded seat, and a burst of `Freeze` toggles that runs one shop into `BG_ACTIONS_MAX`. Legal bot steps
//! must apply; a refused one is a fault, since the bots read the same view a person would (R9250000).
//!
//! The stream comes from `Rng::new` over the lobby's seed alone, never from the lobby's own `Stream` rngs,
//! so a `reproduce:` line replays it without moving the game's draws. Nonce replay lives in the server actor
//! above `bg_step`, so the driver replays `BgEntry`s at the `Table` level and never touches it.

use jackioh_engine::rng::Rng;
use jackioh_run::battlegrounds::{
    BgAction, BgContent, BgEntry, BgFile, BgPhase, BgSeatSetup, BgSetup, BgState, BgStep,
    bg_bot_leaning_step, bg_content, bg_create, bg_fold, bg_pool_fault, bg_step, bg_view,
};
use jackioh_run::config::{BG_ACTIONS_MAX, BG_BOT_NOISE, BG_BOT_TASTE_TRIBE, BG_RIVAL_RESULTS};
use rayon::prelude::*;

/// Driver steps of one lobby at most: past it the lobby stops, still folded, never a fault.
const STEPS_MAX: usize = 1_500;
/// Legal bot steps of each hundred driver steps, about.
const LEGAL_SHARE: i32 = 80;
/// What `forge` may name that no lobby holds.
const UNKNOWN_UID: u32 = 900_000;
const UNKNOWN_ID: &str = "bg-gone";

#[derive(clap::Args, Debug)]
pub(crate) struct FuzzArgs {
    /// Lobbies to play.
    #[arg(long)]
    pub(crate) seeds: u32,
    /// The first lobby's number, so runs of one seed share no lobby.
    #[arg(long, default_value_t = 0)]
    pub(crate) from: u32,
    /// What the lobbies' seeds start with.
    #[arg(long, default_value = "fuzz")]
    pub(crate) seed: String,
}

/// One played lobby: its step stream, how many steps applied or were refused, and whether a step met
/// the per-shop action cap.
pub(crate) struct FuzzLobby {
    pub(crate) steps: Vec<BgStep>,
    pub(crate) applied: usize,
    pub(crate) refused: usize,
    pub(crate) capped: bool,
}

/// The `reproduce:` line a failing lobby prints.
pub(crate) fn reproduce_line(seed: &str, index: u32) -> String {
    format!("cargo jackioh battlegrounds fuzz --seed {seed} --from {index} --seeds 1")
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
    let played: Vec<(u32, Result<FuzzLobby, String>)> = (args.from..args.from + args.seeds)
        .into_par_iter()
        .map(|index| (index, play_lobby(&content, &args.seed, index)))
        .collect();
    let mut applied = 0;
    let mut refused = 0;
    let mut faults = 0;
    for (index, played) in &played {
        match played {
            Ok(lobby) => {
                applied += lobby.applied;
                refused += lobby.refused;
            }
            Err(fault) => {
                println!("{fault}");
                println!("  reproduce: {}", reproduce_line(&args.seed, *index));
                faults += 1;
            }
        }
    }
    println!(
        "battlegrounds fuzz: {} lobbies, {applied} steps applied, {refused} refused, {faults} faults",
        played.len(),
    );
    if faults > 0 {
        anyhow::bail!("battlegrounds fuzz: {faults} faults");
    }
    Ok(())
}

/// Lobby `index` of `seed` from its first step to its end, checking every step. The `Err` names the seed,
/// the step and what broke, as the sim's faults name their game.
pub(crate) fn play_lobby(content: &BgContent, seed: &str, index: u32) -> Result<FuzzLobby, String> {
    let lobby_seed = format!("{seed}-{index}");
    let seats = 2 + index as usize % 7;
    let setup = BgSetup {
        seed: lobby_seed.clone(),
        seats: (0..seats)
            .map(|seat| BgSeatSetup {
                name: format!("Seat {}", seat + 1),
                bot: Some((seat + index as usize) % BG_BOT_NOISE.len() + 1),
                ..BgSeatSetup::default()
            })
            .collect(),
        ..BgSetup::default()
    };
    let fault = |detail: String| format!("{lobby_seed}: {detail}");
    let mut state = bg_create(&setup, content).map_err(fault)?;
    let mut driver = Driver {
        rng: Rng::new(&format!("bg-fuzz-{lobby_seed}"), 0),
        last_ok: None,
        drained: false,
        drain_seat: None,
    };
    let mut entries: Vec<BgEntry> = Vec::new();
    let mut folded = state.clone();
    let mut lobby = FuzzLobby {
        steps: Vec::new(),
        applied: 0,
        refused: 0,
        capped: false,
    };
    while state.phase != BgPhase::Over && lobby.steps.len() < STEPS_MAX {
        let step = next_step(&mut driver, &state, content);
        let at = lobby.steps.len();
        let entry = BgEntry {
            salt: format!("fuzz-{at}"),
            step: step.clone(),
        };
        match bg_step(&state, content, &entry) {
            Ok(after) => {
                check_after(&after, content, at).map_err(fault)?;
                folded = bg_step(&folded, content, &entry)
                    .map_err(|error| fault(format!("step {at}: the log folds elsewhere: {error}")))?;
                if folded != after {
                    return Err(fault(format!("step {at}: its log folds to another state")));
                }
                state = after;
                entries.push(entry);
                driver.last_ok = Some(step.clone());
                lobby.applied += 1;
            }
            Err(refusal) => {
                let legal = matches!(step, BgStep::Act { .. }) && is_bot_step(&state, content, &step);
                if legal && !(seat_capped(&state, &step) && refusal == CAP) {
                    return Err(fault(format!(
                        "step {at}, {step:?}: a bot step refused: {refusal}"
                    )));
                }
                if end_of_burst(&mut driver, &refusal) {
                    lobby.capped |= refusal == CAP;
                    lobby.steps.push(step);
                    lobby.refused += 1;
                    continue;
                }
                check_refusal(&refusal).map_err(|detail| fault(format!("step {at}, {step:?}: {detail}")))?;
                lobby.capped |= refusal == CAP;
                lobby.refused += 1;
            }
        }
        lobby.steps.push(step);
    }
    let file = BgFile {
        setup,
        steps: entries,
    };
    let refolded = bg_fold(&file, content).map_err(fault)?;
    if refolded != state {
        return Err(fault("its log folds to another state".into()));
    }
    Ok(lobby)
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

/// The burst's end: a `Freeze` refused while draining takes the burst with it, whatever the words.
fn end_of_burst(driver: &mut Driver, refusal: &str) -> bool {
    if driver.drain_seat.is_none() {
        return false;
    }
    driver.drain_seat = None;
    driver.drained = true;
    check_refusal(refusal).is_ok()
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
}

/// The lobby's next step: mostly the bots', sometimes a forgery, the host's phase end when no bot acts.
fn next_step(driver: &mut Driver, state: &BgState, content: &BgContent) -> BgStep {
    if let Some(seat) = driver.drain_seat {
        let open = state
            .seats
            .get(seat)
            .is_some_and(|own| own.alive() && state.phase == BgPhase::Shop);
        if open {
            let on = !state.seats[seat].shop.frozen;
            return BgStep::Act {
                seat,
                action: BgAction::Freeze { on },
            };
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
        return BgStep::Act {
            seat,
            action: BgAction::Freeze { on },
        };
    }
    if driver.rng.int(100) < LEGAL_SHARE {
        if let Some(step) = bg_bot_leaning_step(state, content, BG_BOT_TASTE_TRIBE) {
            return step;
        }
        return BgStep::EndPhase;
    }
    forge(&mut driver.rng, state, content, &driver.last_ok)
        .or_else(|| bg_bot_leaning_step(state, content, BG_BOT_TASTE_TRIBE))
        .unwrap_or(BgStep::EndPhase)
}

/// One forged step, or nothing when what the draw wants needs what the lobby has not got.
fn forge(rng: &mut Rng, state: &BgState, content: &BgContent, last_ok: &Option<BgStep>) -> Option<BgStep> {
    let seats = state.seats.len();
    let living: Vec<usize> = (0..seats).filter(|seat| state.seats[*seat].alive()).collect();
    match rng.int(11) {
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
        // An option of the first find, refused with a full hand.
        9 => {
            let at = living.into_iter().find(|seat| {
                state.seats[*seat]
                    .finds
                    .first()
                    .is_some_and(|find| !find.options.is_empty())
            })?;
            let uid = rng.pick(&state.seats[at].finds[0].options)?.uid;
            Some(act(at, BgAction::PickFind { uid }))
        }
        // Seldom a concede, else a freeze toggle: refused past the shop's end or its cap.
        _ if rng.int(6) == 0 => Some(act(rng.pick(&living).copied()?, BgAction::Concede)),
        _ => {
            let at = rng.pick(&living).copied()?;
            let on = !state.seats[at].shop.frozen;
            Some(act(at, BgAction::Freeze { on }))
        }
    }
}

fn act(seat: usize, action: BgAction) -> BgStep {
    BgStep::Act { seat, action }
}

/// The pool whole, every place awarded once, and one rival view leaking nothing, after step `at`.
fn check_after(state: &BgState, content: &BgContent, at: usize) -> Result<(), String> {
    if let Some(fault) = bg_pool_fault(state, content) {
        return Err(format!("step {at}: the pool is not whole: {fault}"));
    }
    check_places(state, at)?;
    check_view(state, content, at)?;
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
/// names (R9249009): no hero or armor while heroes are picked, no last warband before the end, few results,
/// and no hand, shop, gold, find, offer, backrow or pool in the bargain.
fn check_view(state: &BgState, content: &BgContent, at: usize) -> Result<(), String> {
    let viewer = at % state.seats.len();
    let view = bg_view(state, content, viewer);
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

    /// Lobbies the pull request's run plays: dozens of seeds, under a minute.
    const PR_SEEDS: u32 = 24;
    /// Lobbies the daily wave plays.
    const DAILY_SEEDS: u32 = 300;

    fn content() -> BgContent {
        jackioh_cards::register_all();
        bg_content()
    }

    fn play(seed: &str, index: u32) -> (Vec<BgStep>, usize, usize) {
        let lobby = play_lobby(&content(), seed, index)
            .unwrap_or_else(|fault| panic!("lobby {seed}-{index}: {fault}"));
        let steps = lobby.steps.to_vec();
        (steps, lobby.applied, lobby.refused)
    }

    fn lobbies(seeds: u32) {
        let content = content();
        let played: Vec<(u32, Result<FuzzLobby, String>)> = (0..seeds)
            .map(|index| (index, play_lobby(&content, "fuzz", index)))
            .collect();
        for (index, played) in &played {
            if let Err(fault) = played {
                panic!(
                    "lobby fuzz-{index}: {fault}\n  reproduce: {}",
                    reproduce_line("fuzz", *index)
                );
            }
        }
        let (applied, refused) = played.iter().fold((0, 0), |(applied, refused), (_, played)| {
            let lobby = played.as_ref().expect("counted above");
            (applied + lobby.applied, refused + lobby.refused)
        });
        assert!(refused > 0, "no forged step was refused in {seeds} lobbies");
        assert!(applied > refused, "{applied} applied and {refused} refused");
        assert!(
            played
                .iter()
                .any(|(_, played)| played.as_ref().is_ok_and(|lobby| lobby.capped)),
            "no shop ran into its action cap in {seeds} lobbies"
        );
    }

    #[test]
    fn fuzz_random_shops_hold_fold_pool_places_and_views() {
        lobbies(PR_SEEDS);
    }

    #[test]
    fn fuzz_seed_replays_from_its_reproduce_line() {
        let (first, applied, refused) = play("replay", 3);
        assert!(!first.is_empty(), "an empty lobby replays nothing");
        assert!(applied > 0 && refused > 0, "a quiet lobby proves no refusal");
        let line = reproduce_line("replay", 3);
        let words: Vec<&str> = line.split_whitespace().collect();
        let seed = words
            .iter()
            .position(|word| *word == "--seed")
            .and_then(|at| words.get(at + 1))
            .expect("the line names its seed");
        let from: u32 = words
            .iter()
            .position(|word| *word == "--from")
            .and_then(|at| words.get(at + 1))
            .expect("the line names its first lobby")
            .parse()
            .expect("a number");
        assert_eq!((seed.to_string(), from), ("replay".to_string(), 3));
        let (second, _, _) = play(seed, from);
        assert_eq!(first, second, "the reproduce line replays the same steps");
        assert_eq!(play("replay", 3).0, first, "a lobby replays itself");
    }

    #[test]
    #[ignore = "daily: 300 seeded random-action lobbies; fuzz_random_shops_hold_fold_pool_places_and_views keeps the invariants per pull request"]
    fn fuzz_daily_wave() {
        lobbies(DAILY_SEEDS);
    }
}
