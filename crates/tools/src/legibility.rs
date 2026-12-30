//! `cargo jackioh legibility` (#8518, part 2 of #8516): the legibility benchmark's scenarios, which
//! `e2e/cypress/e2e/64-legibility.cy.ts` plays in a browser. `record` writes them to
//! `e2e/fixtures/legibility/`: the named chains, each the first of a bounded seed search, and the worst
//! chains of a fixed fuzz wave. A fixture freezes the two replay steps and the true tree of its last action,
//! as the seat that did not act is shown it (R8517001): the spec plays them without folding, so a later
//! patch or rule change cannot move a scenario.
//!
//! `streams` (#8520) records the same scenarios into `e2e/fixtures/legibility/streams/`, for the web's
//! per-PR check of the animation plan. These follow the engine instead: the daily test
//! `legibility_every_stream_is_what_the_engine_gives_now` fails on one today's engine no longer gives.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use indexmap::IndexMap;
use jackioh_cards::{catalog_version, register_all};
use jackioh_engine::causes::is_marker;
use jackioh_engine::replay::{FoldArgs, fold};
use jackioh_engine::testkit::preview_every_set;
use jackioh_engine::{
    Action, ActionType, CreateGameOptions, EventCause, GameEvent, GameState, PlayerId, ReplayStep, Rng,
    TURN_CAP_PLAYER_TURNS, begin_game, create_game, find_instance, opponent_of, reduce, subsystems, view_for,
    viewed_of_newest,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::fuzz::{
    self, GameSetup, SHIPPED_FUZZ_POOL, SHIPPED_HANDICAP_POOL, actor_of, fold_args_from_options,
};
use crate::golden::{force_into, radiant_marks, resolve_force};

/// Where the fixtures live, from the repo root.
const FIXTURES: &str = "e2e/fixtures/legibility";
/// Where the streams of the per-PR check live (#8520), from the repo root.
const STREAMS: &str = "e2e/fixtures/legibility/streams";
/// The wave the worst chains come from: `fuzz --from 1 --seeds 200`.
const WORST_FROM: u32 = 1;
const WORST_SEEDS: u32 = 200;
/// How many of the wave's heaviest actions become scenarios.
const WORST_KEPT: usize = 3;
/// The seeds a named scenario's search plays before it gives up.
const SEARCH_SEEDS: u32 = 1500;
/// The most events a named scenario's action emits: a runaway chain is the worst chains' to find.
const NAMED_EVENTS: usize = 200;
/// The most actions one searched game takes.
const SEARCH_ACTIONS: usize = TURN_CAP_PLAYER_TURNS as usize * 40;

const BOX: &str = "classicplus-047";
/// The casts of a Radiant Jogg's Box the search asks for.
const BOX_CASTS: usize = 12;
const EXPLOSIVE_TRAP: &str = "traininggrounds-013";
const FLOOD: &str = "core-017";
/// The units a board wipe destroys at least.
const WIPED: usize = 4;
const DRONE: &str = "infiniteassault-017";
/// The plain turn's events, at most.
const PLAIN_EVENTS: usize = 8;
/// The plain turn comes this late, so there is a board to read.
const PLAIN_TURN: i32 = 7;

#[derive(clap::Args, Debug)]
pub struct Args {
    #[command(subcommand)]
    command: Sub,
}

#[derive(clap::Subcommand, Debug)]
enum Sub {
    /// Records every scenario again into `e2e/fixtures/legibility/`.
    Record,
    /// Records the streams of the per-PR legibility check again into `e2e/fixtures/legibility/streams/`.
    Streams,
}

pub fn run(args: Args) -> Result<()> {
    match args.command {
        Sub::Record => record(&crate::patches::repo_root().join(FIXTURES)),
        Sub::Streams => streams(&crate::patches::repo_root().join(STREAMS)),
    }
}

/// One committed scenario.
#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Fixture {
    name: String,
    about: String,
    /// The fuzz or search seed the game came from.
    seed: u32,
    /// The action's number in the log, one-based.
    step: usize,
    /// The seat that did not take the last action.
    viewer: PlayerId,
    /// The catalog `game` was recorded on: only that build folds it again.
    catalog_version: String,
    /// The setup and log, the log cut at the action.
    game: FoldArgs,
    /// A replay file's two steps, the viewer's views before and after the action.
    steps: Vec<Value>,
    /// The newest action's true tree in the second view.
    tree: Vec<TrueEvent>,
}

/// One stream of the per-PR check (#8520): a scenario's game and the two steps around its last action.
/// No catalog version and no `defs` (card text): the planner reads neither, and a wording patch must not
/// make a stream stale.
#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Stream {
    name: String,
    about: String,
    /// The fuzz or search seed the game came from.
    seed: u32,
    /// The action's number in the log, one-based.
    step: usize,
    /// The seat that did not take the last action.
    viewer: PlayerId,
    /// The setup and log, the log cut at the action.
    game: FoldArgs,
    steps: Vec<Value>,
}

/// `steps` without each view's card definitions.
fn without_defs(mut steps: Vec<Value>) -> Vec<Value> {
    for step in &mut steps {
        if let Some(view) = step.get_mut("view").and_then(Value::as_object_mut) {
            view.remove("defs");
        }
    }
    steps
}

/// A card or a hero an event names.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Subject {
    /// The card's instance id; `None` for a hero.
    instance: Option<String>,
    /// A hero's side, `you` being the viewer.
    side: Option<String>,
    name: Option<String>,
}

/// One event of the newest action, as the viewer is shown it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrueEvent {
    at: usize,
    kind: String,
    depth: u32,
    parent: Option<usize>,
    /// It has a parent, is no marker, and the viewer can read both its cause and its target.
    scored: bool,
    cause: Option<Subject>,
    target: Option<Subject>,
}

/// Folds `game` to the step before its last action, takes the action, and reads both as `viewer`: the two
/// replay steps and the action's true tree.
fn take(name: &str, game: &FoldArgs, viewer: PlayerId) -> Result<(Vec<Value>, Vec<TrueEvent>)> {
    let mut game = game.clone();
    let Some(last) = game.log.pop() else {
        bail!("{name}: the log is empty");
    };
    let folded = fold(&game);
    if let Some(first) = folded.errors.first() {
        bail!(
            "{name}: the fold refused {} action(s), first {}: {}",
            folded.errors.len(),
            first.nonce,
            first.error
        );
    }
    let before = folded.state;
    let taken = reduce(&before, &last);
    if let Some(error) = taken.error {
        bail!("{name}: the last action was refused: {error}");
    }
    let after = taken.state;
    let steps = [&before, &after]
        .into_iter()
        .enumerate()
        .map(|(step, state)| {
            serde_json::to_value(ReplayStep {
                step,
                turn: state.turn,
                view: view_for(state, viewer),
            })
        })
        .collect::<Result<_, _>>()?;
    Ok((steps, true_tree(&before, &after, viewer)))
}

/// The newest action's events in `viewer`'s view of `after`, each with its cause and target.
fn true_tree(before: &GameState, after: &GameState, viewer: PlayerId) -> Vec<TrueEvent> {
    let view = view_for(after, viewer);
    let fresh = after.applied.last().map_or(0, |entry| entry.events.len());
    let newest = viewed_of_newest(after, viewer, fresh).min(view.events.len());
    let start = view.events.len() - newest;
    let events = &view.events[start..];
    let mut causes: Vec<EventCause> = Vec::with_capacity(newest);
    for at in 0..newest {
        let mut cause = view.causes.get(start + at).cloned().unwrap_or_default();
        cause.parent = cause
            .parent
            .and_then(|parent| (parent as usize).checked_sub(start))
            .filter(|parent| *parent < at)
            .map(|parent| parent as u32);
        cause.depth = cause.parent.map_or(0, |parent| causes[parent as usize].depth + 1);
        causes.push(cause);
    }
    let reader = Reader {
        before,
        after,
        viewer,
        events,
        causes: &causes,
        defs: defs_named(events),
    };
    (0..newest)
        .map(|at| {
            let parent = causes[at].parent.map(|parent| parent as usize);
            let (cause, target) = (reader.cause(at), reader.target(at));
            TrueEvent {
                at,
                kind: events[at].event_type().as_str().to_string(),
                depth: causes[at].depth,
                parent,
                // What the seat may not read cannot count as unseen.
                scored: parent.is_some() && !is_marker(&events[at]) && cause.is_some() && target.is_some(),
                cause,
                target,
            }
        })
        .collect()
}

/// Instance id to definition id, as the events say: a card that ceased to exist is in no state.
fn defs_named(events: &[GameEvent]) -> IndexMap<String, String> {
    events
        .iter()
        .filter_map(|event| {
            let value = serde_json::to_value(event).ok()?;
            let id = value["instanceId"].as_str()?.to_string();
            Some((id, value["defId"].as_str()?.to_string()))
        })
        .collect()
}

/// The keys an event names what it acts on by, the first present taken.
const TARGET_KEYS: [&str; 5] = ["targetId", "instanceId", "resultInstanceId", "attackerId", "toId"];
/// The id a view shows in place of a card its viewer may not read (R97).
const HIDDEN: &str = "hidden";

struct Reader<'a> {
    before: &'a GameState,
    after: &'a GameState,
    viewer: PlayerId,
    events: &'a [GameEvent],
    causes: &'a [EventCause],
    defs: IndexMap<String, String>,
}

impl Reader<'_> {
    fn side(&self, player: &str) -> String {
        if player == self.viewer.as_str() {
            "you"
        } else {
            "opponent"
        }
        .to_string()
    }

    fn name(&self, id: &str) -> Option<String> {
        let def_id = find_instance(self.after, id)
            .or_else(|| find_instance(self.before, id))
            .map(|card| card.def_id.clone())
            .or_else(|| self.defs.get(id).cloned())?;
        jackioh_engine::catalog::find_def(Some(self.after), &def_id)
            .or_else(|| jackioh_engine::catalog::find_def(Some(self.before), &def_id))
            .map(|def| def.name.clone())
    }

    fn subject(&self, id: &str) -> Option<Subject> {
        if id == HIDDEN {
            return None;
        }
        Some(match id.strip_prefix("hero-") {
            Some(player) => Subject {
                instance: None,
                side: Some(self.side(player)),
                name: None,
            },
            None => Subject {
                instance: Some(id.to_string()),
                side: None,
                name: self.name(id),
            },
        })
    }

    /// What the event acts on. An event naming only a player, or a card the viewer may not read beside one,
    /// acts on that player's hero; a card the viewer may not read and no player is `None`, never scored.
    fn target(&self, at: usize) -> Option<Subject> {
        let value = serde_json::to_value(&self.events[at]).ok()?;
        let named = TARGET_KEYS
            .iter()
            .find_map(|key| value[*key].as_str())
            .or_else(|| value["instanceIds"][0].as_str());
        named.and_then(|id| self.subject(id)).or_else(|| {
            let player = value["player"].as_str()?;
            Some(Subject {
                instance: None,
                side: Some(self.side(player)),
                name: None,
            })
        })
    }

    /// The card that did it: the cause's source, else what the parent event says acted.
    fn cause(&self, at: usize) -> Option<Subject> {
        if let Some(source) = &self.causes[at].source_id {
            return self.subject(source);
        }
        let parent = self.causes[at].parent? as usize;
        let actor = match &self.events[parent] {
            GameEvent::AttackDeclared { attacker_id, .. } => Some(attacker_id.as_str()),
            GameEvent::Damage { source_id, .. } => source_id.as_deref(),
            GameEvent::CardPlayed { instance_id, .. }
            | GameEvent::TrapFired { instance_id, .. }
            | GameEvent::Activated { instance_id, .. } => Some(instance_id.as_str()),
            _ => None,
        };
        match actor {
            Some(id) => self.subject(id),
            None => self.cause(parent).or_else(|| self.target(parent)),
        }
    }
}

// Recording

/// What one action of a searched game did.
struct Moment<'a> {
    action: &'a Action,
    after: &'a GameState,
    events: &'a [GameEvent],
    causes: &'a [EventCause],
}

impl Moment<'_> {
    /// Whether `above` is an ancestor of `at`.
    fn descends(&self, at: usize, above: usize) -> bool {
        let mut next = self.causes.get(at).and_then(|cause| cause.parent);
        while let Some(parent) = next {
            if parent as usize == above {
                return true;
            }
            next = self.causes.get(parent as usize).and_then(|cause| cause.parent);
        }
        false
    }

    fn under(&self, above: usize) -> impl Iterator<Item = (usize, &GameEvent)> {
        self.events
            .iter()
            .enumerate()
            .filter(move |(at, _)| self.descends(*at, above))
    }

    fn played(&self, def: &str) -> Option<usize> {
        self.events
            .iter()
            .position(|event| matches!(event, GameEvent::CardPlayed { def_id, .. } if def_id == def))
    }
}

struct Search {
    name: &'static str,
    about: &'static str,
    /// Cards forced into both decks.
    cards: &'static [&'static str],
    /// Whether those are pinned Radiant.
    radiant: bool,
    matches: fn(&Moment<'_>) -> bool,
}

const SEARCHES: [Search; 5] = [
    Search {
        name: "joggs-box",
        about: "A Radiant Jogg's Box casting at least twelve Spells.",
        cards: &[BOX],
        radiant: true,
        matches: |moment| {
            moment.after.result.is_none()
                && moment.played(BOX).is_some_and(|opened| {
                    moment
                        .under(opened)
                        .filter(|(at, event)| {
                            matches!(event, GameEvent::CardPlayed { .. })
                                && moment.causes[*at].parent == Some(opened as u32)
                        })
                        .count()
                        >= BOX_CASTS
                })
        },
    },
    Search {
        name: "trap-chain",
        about: "A trap that fires and then destroys a unit or sets off another trap.",
        cards: &[EXPLOSIVE_TRAP],
        radiant: false,
        matches: |moment| {
            moment.events.iter().enumerate().any(|(fired, event)| {
                matches!(event, GameEvent::TrapFired { .. })
                    && moment.under(fired).count() >= 3
                    && moment.under(fired).any(|(_, under)| {
                        matches!(under, GameEvent::Destroyed { .. } | GameEvent::TrapFired { .. })
                    })
            })
        },
    },
    Search {
        name: "board-wipe",
        about: "A Radiant Flood destroying at least four units.",
        cards: &[FLOOD],
        radiant: true,
        matches: |moment| {
            moment.played(FLOOD).is_some_and(|opened| {
                moment
                    .under(opened)
                    .filter(|(_, event)| matches!(event, GameEvent::Destroyed { .. }))
                    .count()
                    >= WIPED
            })
        },
    },
    Search {
        name: "death-chain",
        about: "A Death whose effect kills a unit, whose own Death then does something.",
        cards: &[DRONE],
        radiant: false,
        matches: |moment| {
            moment.events.iter().enumerate().any(|(second, event)| {
                let GameEvent::Destroyed { instance_id, .. } = event else {
                    return false;
                };
                moment.events.iter().enumerate().any(|(first, above)| {
                    matches!(above, GameEvent::Destroyed { .. }) && moment.descends(second, first)
                }) && moment
                    .under(second)
                    .any(|(at, _)| moment.causes[at].source_id.as_ref() == Some(instance_id))
            })
        },
    },
    Search {
        name: "plain-turn",
        about: "The baseline: one attack that deals its damage, destroys what it kills and does nothing else.",
        cards: &[],
        radiant: false,
        matches: |moment| {
            moment.action.action_type() == ActionType::Attack
                && moment.after.turn >= PLAIN_TURN
                && moment.events.len() <= PLAIN_EVENTS
                && plain_attack(moment.events, moment.causes)
        },
    },
];

/// An attack and nothing more: its declaration, combat's own damage (a root, R8517000) and at least one
/// kill, which is its only caused event. No Death, trap, trigger or fusion.
fn plain_attack(events: &[GameEvent], causes: &[EventCause]) -> bool {
    events.iter().zip(causes).all(|(event, cause)| match event {
        GameEvent::AttackDeclared { .. } | GameEvent::Damage { .. } => cause.parent.is_none(),
        GameEvent::Destroyed { .. } => true,
        _ => false,
    }) && events
        .iter()
        .zip(causes)
        .any(|(event, cause)| matches!(event, GameEvent::Destroyed { .. }) && cause.parent.is_some())
}

/// The first seed of `search` whose fuzz-policy game takes an action it matches, with the log to it.
fn find(search: &Search) -> Result<(u32, FoldArgs, PlayerId)> {
    let forced: Vec<String> = search.cards.iter().map(|id| (*id).to_string()).collect();
    let forced = resolve_force(&forced)?;
    for seed in 1..=SEARCH_SEEDS {
        let setup = GameSetup::plain(seed);
        let decks = setup.decks_from(forced.len(), (&SHIPPED_FUZZ_POOL, &SHIPPED_HANDICAP_POOL));
        let decks = (force_into(&decks.0, &forced), force_into(&decks.1, &forced));
        let mut options = setup.create_options(decks);
        if search.radiant {
            options.deck_marks = radiant_marks(forced.len());
        }
        if let Some((log, viewer)) = play_until(&setup, &options, search.matches) {
            return Ok((seed, fold_args_from_options(&options, log), viewer));
        }
    }
    bail!("{}: no seed of 1..{SEARCH_SEEDS} played it", search.name)
}

/// The log up to the first matching action, and the seat that did not take it.
fn play_until(
    setup: &GameSetup,
    options: &CreateGameOptions,
    matches: fn(&Moment<'_>) -> bool,
) -> Option<(Vec<Action>, PlayerId)> {
    let mut state = begin_game(&create_game(options)).state;
    let mut policy = Rng::new(&setup.stream("policy-"), 0);
    let mut order = Rng::new(&setup.stream("policy-order-"), 0);
    let mut log: Vec<Action> = Vec::new();
    while state.result.is_none() && log.len() < SEARCH_ACTIONS {
        let player = actor_of(&state, &mut order);
        let chosen = subsystems::choose_action(&state, player, &mut policy)?;
        let action = Action::new(chosen, player, format!("fuzz-{}", log.len()));
        let result = reduce(&state, &action);
        if result.error.is_some() {
            return None;
        }
        state = result.state;
        let entry = state.applied.last()?;
        let moment = Moment {
            action: &action,
            after: &state,
            events: &entry.events,
            causes: &entry.causes,
        };
        let matched = moment.events.len() <= NAMED_EVENTS && matches(&moment);
        let viewer = opponent_of(player);
        log.push(jackioh_engine::subsystems::recorded(action, &state));
        if matched {
            return Some((log, viewer));
        }
    }
    None
}

/// The seeds and steps of the heaviest actions of a `fuzz --json`, deepest chain first, then most events,
/// then the lower seed and step.
fn pick_worst(report: &Value) -> Result<Vec<(u32, usize)>> {
    let mut heavy: Vec<(u64, i64, u32, usize)> = report["heaviest"]["events"]
        .as_array()
        .context("the report has no `heaviest.events`")?
        .iter()
        .map(|entry| {
            Ok((
                entry["depth"].as_u64().context("an entry has no `depth`")?,
                entry["value"].as_i64().context("an entry has no `value`")?,
                u32::try_from(entry["seed"].as_u64().context("an entry has no `seed`")?)?,
                usize::try_from(entry["step"].as_u64().context("an entry has no `step`")?)?,
            ))
        })
        .collect::<Result<_>>()?;
    heavy.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(b.1.cmp(&a.1))
            .then(a.2.cmp(&b.2))
            .then(a.3.cmp(&b.3))
    });
    Ok(heavy
        .into_iter()
        .take(WORST_KEPT)
        .map(|(_, _, seed, step)| (seed, step))
        .collect())
}

/// A scenario found on today's engine.
struct Scenario {
    name: String,
    about: String,
    seed: u32,
    game: FoldArgs,
    viewer: PlayerId,
}

/// Searches every scenario and hands each to `write`: the named chains, then the wave's worst.
fn scenarios(mut write: impl FnMut(Scenario) -> Result<()>) -> Result<()> {
    register_all();
    let _preview = preview_every_set();
    for search in &SEARCHES {
        let (seed, game, viewer) = find(search)?;
        write(Scenario {
            name: search.name.to_string(),
            about: search.about.to_string(),
            seed,
            game,
            viewer,
        })?;
    }
    let report = fuzz::plain_wave_json(WORST_FROM, WORST_SEEDS);
    for (rank, (seed, step)) in pick_worst(&report)?.into_iter().enumerate() {
        let (options, mut log) = fuzz::gate_log(seed)?;
        log.truncate(step);
        let Some(last) = log.last() else {
            bail!("seed {seed}: step {step} is outside the log");
        };
        let viewer = opponent_of(last.player_id);
        let game = fold_args_from_options(&options, log);
        write(Scenario {
            name: format!("worst-{}", rank + 1),
            about: format!(
                "Number {} of the worst chains of the fuzz wave --from {WORST_FROM} --seeds {WORST_SEEDS}.",
                rank + 1
            ),
            seed,
            game,
            viewer,
        })?;
    }
    Ok(())
}

fn record(out: &Path) -> Result<()> {
    fs::create_dir_all(out)?;
    scenarios(|scenario| write_fixture(out, scenario))
}

fn streams(out: &Path) -> Result<()> {
    fs::create_dir_all(out)?;
    scenarios(|scenario| {
        let stream = stream_of(scenario)?;
        let path = out.join(format!("{}.json", stream.name));
        fs::write(&path, layout(&serde_json::to_value(&stream)?))?;
        println!("{}: seed {}, step {}", stream.name, stream.seed, stream.step);
        Ok(())
    })
}

fn stream_of(scenario: Scenario) -> Result<Stream> {
    let Scenario {
        name,
        about,
        seed,
        game,
        viewer,
    } = scenario;
    let (steps, _) = take(&name, &game, viewer)?;
    Ok(Stream {
        name,
        about,
        seed,
        step: game.log.len(),
        viewer,
        game,
        steps: without_defs(steps),
    })
}

fn write_fixture(out: &Path, scenario: Scenario) -> Result<()> {
    let Scenario {
        name,
        about,
        seed,
        game,
        viewer,
    } = scenario;
    let (steps, tree) = take(&name, &game, viewer)?;
    let scored = tree.iter().filter(|event| event.scored).count();
    let depth = tree.iter().map(|event| event.depth).max().unwrap_or(0);
    if scored == 0 {
        bail!("{name}: seed {seed}'s action has no caused event the viewer reads");
    }
    let fixture = Fixture {
        name: name.clone(),
        about,
        seed,
        step: game.log.len(),
        viewer,
        catalog_version: catalog_version().to_string(),
        game,
        steps,
        tree,
    };
    let path = out.join(format!("{name}.json"));
    fs::write(&path, layout(&serde_json::to_value(&fixture)?))?;
    println!(
        "{name}: seed {seed}, step {}, {scored} scored events, depth {depth}",
        fixture.step
    );
    Ok(())
}

/// The fixture as text: a key a line, and a log's action, a replay step or a tree's event a line.
fn layout(value: &Value) -> String {
    fn write(value: &Value, indent: usize, key: &str, out: &mut String) {
        let inner = "  ".repeat(indent + 1);
        let close = "  ".repeat(indent);
        match value {
            Value::Object(map) if key.is_empty() || key == "game" => {
                out.push_str("{\n");
                for (index, (name, field)) in map.iter().enumerate() {
                    out.push_str(&format!("{inner}{}: ", json!(name)));
                    write(field, indent + 1, name, out);
                    out.push_str(if index + 1 < map.len() { ",\n" } else { "\n" });
                }
                out.push_str(&format!("{close}}}"));
            }
            Value::Array(items) if matches!(key, "log" | "steps" | "tree") => {
                let lines: Vec<String> = items.iter().map(|item| format!("{inner}{item}")).collect();
                out.push_str(&format!("[\n{}\n{close}]", lines.join(",\n")));
            }
            other => out.push_str(&other.to_string()),
        }
    }
    let mut out = String::new();
    write(value, 0, "", &mut out);
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// What re-records the fixtures, named by every failure that needs it.
    const RECORD: &str = "cargo jackioh legibility record";

    /// What records the streams again, named by every stale one.
    const STREAM: &str = "cargo jackioh legibility streams";

    /// The files of `dir` (folders skipped), each parsed, by name; `command` records them again.
    fn recordings<T: serde::de::DeserializeOwned>(dir: &str, command: &str) -> Vec<(String, T)> {
        let dir = crate::patches::repo_root().join(dir);
        let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("{}: {e}: `{command}`", dir.display()))
            .map(|entry| entry.expect("a directory entry").path())
            .filter(|path| path.is_file())
            .collect();
        paths.sort();
        paths
            .into_iter()
            .map(|path| {
                let text = fs::read_to_string(&path).expect("a fixture is read");
                let fixture = serde_json::from_str(&text)
                    .unwrap_or_else(|e| panic!("{}: {e}: `{command}`", path.display()));
                (path.file_stem().unwrap().to_string_lossy().into_owned(), fixture)
            })
            .collect()
    }

    fn fixtures() -> Vec<(String, Fixture)> {
        recordings(FIXTURES, RECORD)
    }

    /// The names of the scenarios are the searches' and the worst chains', no more and no fewer.
    fn assert_the_eight(names: &[&str], command: &str) {
        for search in &SEARCHES {
            assert!(
                names.contains(&search.name),
                "{} is missing: `{command}`",
                search.name
            );
        }
        assert_eq!(names.len(), SEARCHES.len() + WORST_KEPT, "{names:?}: `{command}`");
    }

    /// Why today's engine does not give the stream's steps from its own game, or `None`.
    fn stale(stream: &Stream) -> Option<String> {
        let now = take(&stream.name, &stream.game, stream.viewer).map(|(steps, _)| without_defs(steps));
        let why = match now {
            Err(error) => error.to_string(),
            Ok(steps) if steps != stream.steps => "the engine gives other steps".to_string(),
            Ok(_) => return None,
        };
        Some(format!(
            "{STREAMS}/{}.json is stale: {why}: run `{STREAM}`",
            stream.name
        ))
    }

    /// Two steps numbered in order, and a tree whose parents come first and give each depth.
    fn assert_whole(name: &str, steps: &[Value], tree: &[TrueEvent], viewer: PlayerId) {
        assert_eq!(steps.len(), 2, "{name}");
        for (index, step) in steps.iter().enumerate() {
            assert_eq!(step["step"], json!(index), "{name}");
            assert_eq!(step["view"]["viewer"], json!(viewer), "{name}");
        }
        for (index, event) in tree.iter().enumerate() {
            assert_eq!(event.at, index, "{name}");
            assert!(
                event.parent.is_none_or(|parent| parent < event.at),
                "{name}: {event:?}"
            );
            assert_eq!(
                event.depth,
                event.parent.map_or(0, |parent| tree[parent].depth + 1),
                "{name}: {event:?}"
            );
        }
    }

    #[test]
    fn legibility_picks_the_same_worst_chains_by_depth_then_length() {
        let heavy = |seed: u32, step: usize, value: i64, depth: u32| json!({ "seed": seed, "step": step, "value": value, "depth": depth });
        let report = json!({ "heaviest": { "events": [
            heavy(5, 2, 90, 1),
            heavy(7, 9, 40, 3),
            heavy(4, 3, 40, 3),
            heavy(4, 1, 40, 3),
            heavy(2, 4, 60, 2),
        ] } });
        assert_eq!(pick_worst(&report).unwrap(), vec![(4, 1), (4, 3), (7, 9)]);
        assert!(pick_worst(&json!({})).is_err());
    }

    #[test]
    fn legibility_fixtures_are_whole_recordings() {
        let found = fixtures();
        let names: Vec<&str> = found.iter().map(|(name, _)| name.as_str()).collect();
        assert_the_eight(&names, RECORD);
        for (name, fixture) in found {
            assert_eq!(fixture.name, name);
            assert_eq!(fixture.step, fixture.game.log.len(), "{name}");
            assert_whole(&name, &fixture.steps, &fixture.tree, fixture.viewer);
            assert!(fixture.tree.iter().any(|event| event.scored), "{name}");
            for event in fixture.tree.iter().filter(|event| event.scored) {
                assert!(
                    event.cause.is_some() && event.target.is_some(),
                    "{name}: a scored event no watcher could ever read: {event:?}"
                );
            }
            if name == "plain-turn" {
                for event in &fixture.tree {
                    let allowed = match event.kind.as_str() {
                        "attackDeclared" | "damage" => event.parent.is_none(),
                        kind => kind == "destroyed",
                    };
                    assert!(allowed, "the plain turn does more than attack: {event:?}");
                }
            }
        }
    }

    #[test]
    fn legibility_streams_are_the_eight_scenarios_and_an_altered_one_is_stale() {
        let found = recordings::<Stream>(STREAMS, STREAM);
        let names: Vec<&str> = found.iter().map(|(name, _)| name.as_str()).collect();
        assert_the_eight(&names, STREAM);
        for (name, stream) in &found {
            assert_eq!(&stream.name, name);
            assert_eq!(stream.step, stream.game.log.len(), "{name}");
            assert_whole(name, &stream.steps, &[], stream.viewer);
        }
        register_all();
        let _preview = preview_every_set();
        let search = SEARCHES
            .iter()
            .find(|search| search.name == "trap-chain")
            .expect("the trap chain is searched for");
        let (seed, game, viewer) = find(search).unwrap();
        let mut stream = stream_of(Scenario {
            name: search.name.to_string(),
            about: search.about.to_string(),
            seed,
            game,
            viewer,
        })
        .unwrap();
        assert!(stream.steps.iter().all(|step| step["view"].get("defs").is_none()));
        // As committed: through the file's text and back.
        let text = layout(&serde_json::to_value(&stream).unwrap());
        assert_eq!(stale(&serde_json::from_str(&text).unwrap()), None);
        stream.steps[1]["turn"] = json!(0);
        let said = stale(&stream).expect("an altered step is stale");
        assert!(
            said.contains("streams/trap-chain.json") && said.contains(STREAM),
            "{said}"
        );
    }

    #[test]
    #[ignore = "daily: a card change moves the random picks; per pull request legibility_streams_are_the_eight_scenarios_and_an_altered_one_is_stale holds the comparison"]
    fn legibility_every_stream_is_what_the_engine_gives_now() {
        register_all();
        let _preview = preview_every_set();
        let found = recordings::<Stream>(STREAMS, STREAM);
        assert!(!found.is_empty(), "no stream: `{STREAM}`");
        let wrong: Vec<String> = found.iter().filter_map(|(_, stream)| stale(stream)).collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn legibility_recording_has_two_steps_and_a_tree_of_the_newest_action_only() {
        register_all();
        let _preview = preview_every_set();
        let search = SEARCHES
            .iter()
            .find(|search| search.name == "trap-chain")
            .expect("the trap chain is searched for");
        let (_, game, viewer) = find(search).unwrap();
        let (steps, tree) = take(search.name, &game, viewer).unwrap();
        assert_whole(search.name, &steps, &tree, viewer);
        let folded = fold(&game);
        assert!(folded.errors.is_empty(), "{:?}", folded.errors);
        let newest = folded.state.applied.last().expect("an action").events.len();
        assert_eq!(tree.len(), newest, "no earlier action's events");
        assert!(tree.iter().any(|event| event.scored), "{tree:?}");
    }

    #[test]
    fn legibility_true_tree_leaves_out_a_source_the_viewer_may_not_read() {
        register_all();
        let _preview = preview_every_set();
        let scenario = jackioh_engine::testkit::scenario(json!({
            "p1": { "hand": [FLOOD], "field": ["core-008"], "library": ["core-010"], "mana": 10 },
            "p2": { "field": ["core-019"], "library": ["core-010"] },
        }));
        let flood = scenario.card(FLOOD).id.clone();
        let mut after = scenario.state().clone();
        let events = vec![
            GameEvent::CardPlayed {
                player: PlayerId::P1,
                instance_id: flood.clone(),
                def_id: FLOOD.to_string(),
                cost_paid: 0,
                x: None,
                embiggened: None,
                modes: None,
                former_id: None,
                from: None,
                arrived_during: None,
                exits_from: None,
                on_draw: None,
                from_hand: None,
                runs: None,
            },
            GameEvent::HealthLost {
                player: PlayerId::P2,
                amount: 1,
            },
        ];
        // A source that never reaches the other seat: p1's card in hand, naming itself.
        let hidden = EventCause {
            source_id: Some(flood.clone()),
            parent: Some(0),
            depth: 1,
        };
        after.applied.push(jackioh_engine::AppliedAction {
            nonce: "hidden-source".to_string(),
            events: events.clone(),
            causes: vec![EventCause::default(), hidden],
        });
        let seen = true_tree(scenario.state(), &after, PlayerId::P2);
        assert_eq!(seen.len(), 2);
        assert_eq!((seen[1].parent, seen[1].scored), (None, false), "{seen:?}");
        let own = true_tree(scenario.state(), &after, PlayerId::P1);
        assert_eq!((own[1].parent, own[1].scored), (Some(0), true), "{own:?}");

        // A card the viewer may not read, naming no player: a parent and a cause, but no target to see.
        let last = after.applied.last_mut().expect("the action just pushed");
        last.events[1] = GameEvent::EnteredGraveyard {
            instance_id: "hidden".to_string(),
            def_id: "hidden".to_string(),
            owner: PlayerId::P1,
        };
        let own = true_tree(scenario.state(), &after, PlayerId::P1);
        assert_eq!((own[1].parent, own[1].scored), (Some(0), false), "{own:?}");
    }
}
