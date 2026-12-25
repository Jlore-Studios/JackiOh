//! Trigger a Cry (docs/classic-sets.md B5 E13, R467): rerun a Unit's Cry, on the field or from a graveyard,
//! for the triggering player, who chooses (R70). A dormant card under a Stack is not on the field (R13). No
//! play: declared choices (R81) are prompts, unsatisfiable ones skipped (§8); no `cardPlayed`, counters (R55,
//! E4), Echo or Combo. From a graveyard "this" finds nothing, pools still exclude the definition (§5.1), and
//! X is 0.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::CRY_TRIGGER_ACTION_CAP;
use crate::multipliers::{Multiplied, extra_runs};
use crate::play_choices::{
    DECLARATION_SLICES_KEY, active_target_decls, declaration_slices, declared_modes, declared_targets,
    legal_selections_for, targets_follow_modes,
};
use crate::prompts::{
    AnswerInput, HookResumableOptions, OpenPromptArgs, ResumeAtArgs, ResumeOptions, cell_option_label,
    hero_option_label, open_prompt, resume_at, run_hook_resumable, run_resume, take_answer,
};
use crate::random_cast::{
    RANDOM_CHOICES_KEY, prefer_enemies, prefer_friends, random_cast_of, random_picks, with_cast_mode,
};
use crate::script::EngineSink;
use crate::state::{
    CardInstance, CastMode, EngineError, GameState, PromptOption, Resume, WorkItem, find_instance,
};
use crate::state_check::state_check;
use crate::stays::{exit_mark, left_field_after};
use crate::wire::{CardType, PlayerId, PromptKind, Row, Selection, TargetAim, Zone, is_player_id};
use crate::work::{RUN_MARKS_KEY, begin_work_cascade, drain_work, engine_resume, paused, push_work};

/// `resume.hook` of this sequence's own prompts.
pub const TRIGGER_CRY_HOOK: &str = "@triggerCry";

/// The run record's key in `resume.data`.
const RUN_KEY: &str = "cry";

/// Where the Unit is; ME-ALTPLAY, R1044: a resolving set Spell is `Backrow`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum CryPlace {
    Field,
    Graveyard,
    Backrow,
}

/// The open prompt's kind.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
enum CryAwaiting {
    Mode,
    Target,
}

/// A triggered Cry part-way through its questions. All JSON (§9.3); field order is the format.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct CryRun {
    instance_id: String,
    controller: PlayerId,
    place: CryPlace,
    /// R174: the field's departures at the start, which a Unit on the field must outlast.
    since: u32,
    targets: Vec<Selection>,
    modes: Vec<String>,
    /// The next target and mode declarations.
    decl_at: usize,
    mode_at: usize,
    /// The open prompt's kind; `null`, not absent, while none is open.
    awaiting: Option<CryAwaiting>,
    /// ME-ALTPLAY, R1045: owed Echo repeats.
    #[serde(default, skip_serializing_if = "is_zero")]
    repeats: u32,
    /// R1855001: every controller choice is random, across pauses. Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    random: Option<bool>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

fn name_of(state: &GameState, def_id: &str) -> String {
    crate::catalog::def_of(Some(state), def_id).name.clone()
}

/// Where a card's Cry could be triggered from: a Unit (B2.7) with a Cry atop its pile, in a backrow zone
/// (R1081000) or graveyard, or a face-up Field Spell with one (R1873003). Vanilla has no text (§6.3).
pub fn cry_place_of(state: &GameState, card: &CardInstance) -> Option<CryPlace> {
    // ME-ALTPLAY, R1044: a resolving set Spell runs from the backrow.
    if matches!(
        card.zone,
        Zone::Field {
            row: Row::Backrow,
            ..
        }
    ) && card.set_as.as_ref().and_then(|set| set.revealing) == Some(true)
    {
        crate::scripts::script_of(state, card).cry.as_ref()?;
        return Some(CryPlace::Backrow);
    }
    let card_type = crate::faces::card_type_of(state, card);
    // R1873003: a face-up Field Spell runs its Cry as itself (R411); a face-down one reads as a Trap.
    if card_type == CardType::FieldSpell
        && matches!(card.zone, Zone::Field { .. })
        // R3556000: none from a Dormant one (R1839000).
        && !crate::slumber::is_slumbering(card)
    {
        crate::scripts::script_of(state, card).cry.as_ref()?;
        return Some(CryPlace::Field);
    }
    if card_type != CardType::Unit {
        return None;
    }
    crate::scripts::script_of(state, card).cry.as_ref()?;
    match card.zone {
        Zone::Graveyard { .. } => Some(CryPlace::Graveyard),
        // R1081000: a Unit in the backrow is on the field.
        Zone::Field { .. }
            if crate::zones::in_units_row_or_standing(state, card)
                && !crate::zones::is_buried(state, card)
                // R1839000: not a Dormant card's Cry.
                && !crate::slumber::is_slumbering(card) =>
        {
            Some(CryPlace::Field)
        }
        _ => None,
    }
}

/// B5 E13: trigger `card`'s Cry for `controller`: choices as prompts, then the Cry.
pub fn trigger_cry_of(sink: &mut EngineSink, card: &CardInstance, controller: PlayerId) {
    trigger(sink, card, controller, None);
}

/// R1855001: `trigger_cry_of` with every controller choice random, as R452's cast
/// (`random_cast::RANDOM_CHOICES_KEY`).
pub fn trigger_random_cry_of(sink: &mut EngineSink, card: &CardInstance, controller: PlayerId) {
    trigger(sink, card, controller, Some(true));
}

fn trigger(sink: &mut EngineSink, card: &CardInstance, controller: PlayerId, random: Option<bool>) {
    let Some(place) = cry_place_of(sink.state, card) else {
        return;
    };
    // R9131024
    let triggered = sink.state.cry_triggers.unwrap_or(0);
    if triggered >= CRY_TRIGGER_ACTION_CAP {
        return;
    }
    sink.state.cry_triggers = Some(triggered + 1);
    let run = CryRun {
        instance_id: card.id.clone(),
        controller,
        place,
        since: exit_mark(sink.state),
        targets: Vec::new(),
        modes: Vec::new(),
        decl_at: 0,
        mode_at: 0,
        awaiting: None,
        repeats: 0,
        random,
    };
    continue_run(sink, run);
}

/// ME-ALTPLAY, R1044, R1045: resolve a set Spell from the backrow with `repeats` Echo repeats, at reveal or
/// (R3806000) at set. R703: an unsatisfiable required declaration fizzles it, as a failed play gate does
/// (R1851001).
pub fn reveal_set_spell(sink: &mut EngineSink, card: &CardInstance, controller: PlayerId, repeats: u32) {
    if !crate::alt_play::spell_text_can_resolve(sink.state, controller, card) {
        return;
    }
    let run = CryRun {
        instance_id: card.id.clone(),
        controller,
        place: CryPlace::Backrow,
        since: exit_mark(sink.state),
        targets: Vec::new(),
        modes: Vec::new(),
        decl_at: 0,
        mode_at: 0,
        awaiting: None,
        repeats,
        random: None,
    };
    continue_run(sink, run);
}

/// ME-ALTPLAY, R1045: the hook a paused reveal's repeats wait behind (R113).
pub const SET_REPEAT_HOOK: &str = "@setRepeat";

/// ME-ALTPLAY: an owed Echo repeat.
pub fn run_owed_repeat(sink: &mut EngineSink, item: &WorkItem) {
    if let Some(run) = run_of(&item.resume.data) {
        continue_run(sink, run);
    }
}

/// R3806000: the hook a paused set resolution waits behind (R113), so it goes dormant only once its text has
/// run.
pub const SET_RESOLVED_HOOK: &str = "@setResolved";

/// `SET_RESOLVED_HOOK`'s id key.
const SET_RESOLVED_KEY: &str = "instanceId";

/// R3806000: end an owed set resolution.
pub fn run_owed_set_resolved(sink: &mut EngineSink, item: &WorkItem) {
    if let Some(id) = item.resume.data.get(SET_RESOLVED_KEY).and_then(Value::as_str) {
        crate::alt_play::end_set_resolution(sink.state, id);
    }
}

/// The Unit still on its stay (R174), or in a graveyard.
fn standing(state: &GameState, run: &CryRun) -> Option<CardInstance> {
    let card = find_instance(state, &run.instance_id)?;
    if cry_place_of(state, card) != Some(run.place) {
        return None;
    }
    if run.place == CryPlace::Field && left_field_after(state, run.since, &card.id) {
        return None;
    }
    Some(card.clone())
}

/// R8688001: the card a Cry or set-Spell run's prompt asks for (its run record's `instanceId`); `None` for
/// any other prompt.
pub(crate) fn running_card(resume: &Resume) -> Option<&str> {
    if resume.hook != TRIGGER_CRY_HOOK {
        return None;
    }
    resume.data.get(RUN_KEY)?.get("instanceId")?.as_str()
}

fn resume_for(run: &CryRun) -> Resume {
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(
        RUN_KEY.to_string(),
        serde_json::to_value(run).unwrap_or(Value::Null),
    );
    engine_resume(TRIGGER_CRY_HOOK, "choose", data)
}

fn label_of(state: &GameState, selection: &Selection, chooser: PlayerId) -> String {
    match selection {
        Selection::Instance { instance_id } => match find_instance(state, instance_id) {
            None => instance_id.clone(),
            Some(card) => name_of(state, &card.def_id),
        },
        Selection::Hero { player } => hero_option_label(*player, chooser),
        Selection::Zone { player, row, lane } => cell_option_label(*player, *row, *lane, chooser),
        Selection::Mode { option } => option.clone(),
        Selection::Craft { recipe } => recipe.name(),
        Selection::None => "nothing".to_string(),
    }
}

/// A prompt's title, for a Cry or a set Spell at reveal (R1044) or set (R3806000).
fn title_of(state: &GameState, run: &CryRun, card: &CardInstance) -> String {
    let name = name_of(state, &card.def_id);
    match run.place {
        CryPlace::Backrow if crate::alt_play::resolving_at_set(card) => format!("Set: {name}"),
        CryPlace::Backrow => format!("Reveal: {name}"),
        CryPlace::Field | CryPlace::Graveyard => format!("Cry: {name}"),
    }
}

/// False while a mode declaration waits (R81).
fn ask_modes(sink: &mut EngineSink, run: &mut CryRun, card: &CardInstance) -> bool {
    let modes = declared_modes(sink.state, card);
    let title = title_of(sink.state, run, card);
    for (at, decl) in modes.iter().enumerate().skip(run.mode_at) {
        run.mode_at = at + 1;
        if decl.options.is_empty() {
            continue;
        }
        // R452: a random cast's mode is drawn.
        if random_cast_of(sink.state, run.controller).is_some() {
            if let Some(option) = sink.rng.pick(&decl.options).cloned() {
                run.modes.push(option);
            }
            continue;
        }
        run.awaiting = Some(CryAwaiting::Mode);
        let options: Vec<PromptOption> = decl
            .options
            .iter()
            .map(|option| PromptOption {
                key: format!("mode:{option}"),
                label: option.clone(),
                selection: Selection::Mode {
                    option: option.clone(),
                },
                cost: None,
                radiant: None,
            })
            .collect();
        let opened = open_prompt(
            sink,
            OpenPromptArgs {
                player: run.controller,
                kind: decl.kind,
                aim: None,
                prompt: title.clone(),
                options,
                min: None,
                max: None,
                budget: None,
                owner: None,
                resume: resume_for(run),
            },
        );
        if opened.is_some() {
            return false;
        }
        run.awaiting = None;
    }
    true
}

/// False while a target declaration waits (R81, R90).
fn ask_targets(sink: &mut EngineSink, run: &mut CryRun, card: &CardInstance) -> bool {
    let decls = active_target_decls(&declared_targets(sink.state, card), &run.modes);
    let title = title_of(sink.state, run, card);
    for (at, decl) in decls.iter().enumerate().skip(run.decl_at) {
        run.decl_at = at + 1;
        let options = legal_selections_for(sink.state, run.controller, card, decl);
        if decl.kind == PromptKind::Tribute {
            // A Tribute is a play's price; no play, so its slots stay empty (R90, R123).
            let slots = (decl.min.max(0) as usize).min(options.len());
            for _ in 0..slots {
                run.targets.push(Selection::None);
            }
            continue;
        }
        if options.is_empty() {
            continue;
        }
        // R1200: a Mayor draws `target` picks at random.
        if decl.kind == PromptKind::Target && crate::random_targets::targets_random(sink.state) {
            let picks = crate::random_targets::draw_picks(
                sink.state,
                &mut *sink.rng,
                run.controller,
                &options,
                decl.min,
                decl.max,
                crate::targeting::target_aim(decl),
            );
            // I22 (#4540): the fuzz monitor checks this draw.
            #[cfg(feature = "testkit")]
            crate::testkit::seams::record_target_draw(
                sink.state,
                Some(card),
                run.controller,
                crate::testkit::seams::TargetDrawBy::Mayor,
                &picks,
            );
            run.targets.extend(picks);
            continue;
        }
        // R452: a random cast's picks are drawn, aimed when it targets enemies (R656).
        if let Some(cast) = random_cast_of(sink.state, run.controller) {
            let pool = if cast.friends_only == Some(true) && decl.kind == PromptKind::Target {
                // R1850004: friendly casts pick friends only.
                crate::random_cast::friends_only(sink.state, run.controller, &options, Selection::clone)
            } else if cast.target_enemies {
                let required = decl.min.min(options.len() as i32);
                if crate::targeting::target_aim(decl) == TargetAim::Help {
                    prefer_friends(sink.state, run.controller, &options, Selection::clone, required)
                } else {
                    prefer_enemies(sink.state, run.controller, &options, Selection::clone, required)
                }
            } else {
                options
            };
            let picks = random_picks(sink.rng, &pool, decl.min, decl.max);
            // I22 (#4540): `target` picks only.
            #[cfg(feature = "testkit")]
            if decl.kind == PromptKind::Target {
                crate::testkit::seams::record_target_draw(
                    sink.state,
                    Some(card),
                    run.controller,
                    crate::testkit::seams::TargetDrawBy::RandomCast,
                    &picks,
                );
            }
            run.targets.extend(picks);
            continue;
        }
        run.awaiting = Some(CryAwaiting::Target);
        let prompt_options: Vec<PromptOption> = options
            .iter()
            .map(|selection| PromptOption {
                key: crate::prompts::option_key(selection),
                label: label_of(sink.state, selection, run.controller),
                selection: selection.clone(),
                cost: None,
                radiant: None,
            })
            .collect();
        let opened = open_prompt(
            sink,
            OpenPromptArgs {
                player: run.controller,
                kind: decl.kind,
                aim: decl.aim,
                prompt: title.clone(),
                options: prompt_options,
                min: Some(decl.min),
                max: Some(decl.max),
                budget: None,
                owner: None,
                resume: resume_for(run),
            },
        );
        if opened.is_some() {
            return false;
        }
        run.awaiting = None;
    }
    true
}

/// `ask_modes` or `ask_targets`.
type Asker = fn(&mut EngineSink, &mut CryRun, &CardInstance) -> bool;

/// Ask what remains, then run the Cry; a prompt's answer returns here.
fn continue_run(sink: &mut EngineSink, run: CryRun) {
    // R1855001: random as a cast is (R452).
    let mode = (run.random == Some(true)).then(|| CastMode {
        instance_id: run.instance_id.clone(),
        player: run.controller,
        random: true,
        target_enemies: false,
        casts: 0,
        friends_only: None,
    });
    with_cast_mode(sink, mode, |sink| ask_and_run(sink, run));
}

/// `continue_run` under the mode in force.
fn ask_and_run(sink: &mut EngineSink, mut run: CryRun) {
    let Some(card) = standing(sink.state, &run) else {
        return;
    };
    // Order matters: the second asks only once the first is done.
    let (first, second): (Asker, Asker) = if targets_follow_modes(&declared_targets(sink.state, &card)) {
        (ask_modes, ask_targets)
    } else {
        (ask_targets, ask_modes)
    };
    let asked = first(sink, &mut run, &card) && second(sink, &mut run, &card);
    if !asked {
        return;
    }
    run_cry(sink, &run, &card);
}

/// The Cry: the card's resumable hook (R113), then the extra runs its multiplier owes (R823), read at the
/// first run. A revealing set Spell (R1044) is no Cry, so runs once (R822), plus its Echo (R1045).
fn run_cry(sink: &mut EngineSink, run: &CryRun, card: &CardInstance) {
    // R174: aimed at the board the choices saw.
    let exits_from = exit_mark(sink.state);
    let extra = if run.place == CryPlace::Backrow {
        0
    } else {
        extra_runs(sink.state, run.controller, Multiplied::CryAndDeath).max(0) as u32
    };
    run_cry_once(sink, run, card, exits_from);
    run_extra_cries(sink, run, extra, exits_from);
}

/// `resume.hook` of a triggered Cry's owed extra runs (R823).
pub const EXTRA_CRY_HOOK: &str = "@extraCry";

/// R823 (Meditative #10): `left` more runs, each closed by the state check (R59), reusing its answers (R467)
/// and stays (R174), while the Unit stays put. A pause owes the rest as one item (R117) behind the paused
/// run's tail (R113).
fn run_extra_cries(sink: &mut EngineSink, run: &CryRun, mut left: u32, exits_from: u32) {
    while left > 0 {
        if sink.state.result.is_some() {
            return;
        }
        if paused(sink) {
            owe_extra_cries(sink, run, left, exits_from);
            return;
        }
        state_check(sink);
        if sink.state.result.is_some() {
            return;
        }
        if paused(sink) {
            owe_extra_cries(sink, run, left, exits_from);
            return;
        }
        let Some(card) = standing(sink.state, run) else {
            return;
        };
        left -= 1;
        run_cry_once(sink, run, &card, exits_from);
    }
}

fn owe_extra_cries(sink: &mut EngineSink, run: &CryRun, left: u32, exits_from: u32) {
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(
        RUN_KEY.to_string(),
        serde_json::to_value(run).unwrap_or(Value::Null),
    );
    data.insert(EXTRA_LEFT_KEY.to_string(), json!(left));
    data.insert(EXTRA_EXITS_KEY.to_string(), json!(exits_from));
    push_work(
        sink,
        engine_resume(EXTRA_CRY_HOOK, "run", data),
        Some(run.controller),
    );
}

/// The count of owed extra runs, beside their stays.
const EXTRA_LEFT_KEY: &str = "left";
const EXTRA_EXITS_KEY: &str = "exitsFrom";

/// `work.rs`'s handler for `EXTRA_CRY_HOOK` (R113).
pub fn run_owed_extra_cries(sink: &mut EngineSink, item: &WorkItem) {
    let Some(run) = run_of(&item.resume.data) else {
        return;
    };
    let number = |key: &str| {
        item.resume
            .data
            .get(key)
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
    };
    let left = number(EXTRA_LEFT_KEY).unwrap_or(0);
    let exits_from = number(EXTRA_EXITS_KEY).unwrap_or_else(|| exit_mark(sink.state));
    run_extra_cries(sink, &run, left, exits_from);
}

/// One run of the Cry, aimed at the choices' stays.
fn run_cry_once(sink: &mut EngineSink, run: &CryRun, card: &CardInstance, exits_from: u32) {
    // R90, R102: each fused ingredient gets its own choices.
    let mut data: IndexMap<String, Value> = IndexMap::new();
    if sink.state.transient_defs.contains_key(&card.def_id) {
        let slices = declaration_slices(sink.state, run.controller, card, &run.targets, &run.modes);
        data.insert(DECLARATION_SLICES_KEY.to_string(), json!(slices));
    }
    // R1855001: random in every continuation.
    if run.random == Some(true) {
        data.insert(RANDOM_CHOICES_KEY.to_string(), json!(run.controller));
    }
    if run.place == CryPlace::Field || run.place == CryPlace::Backrow {
        let ran = run_hook_resumable(
            sink,
            card,
            "cry",
            HookResumableOptions {
                controller: Some(run.controller),
                targets: Some(run.targets.clone()),
                modes: Some(run.modes.clone()),
                data: Some(data),
                exits_from: Some(exits_from),
                parent: None,
            },
        );
        // ME-ALTPLAY, R1045: fresh-prompt Echo repeats after the parked tail (R113).
        if run.place == CryPlace::Backrow && run.repeats > 0 {
            let next = CryRun {
                instance_id: run.instance_id.clone(),
                controller: run.controller,
                place: CryPlace::Backrow,
                since: exit_mark(sink.state),
                targets: Vec::new(),
                modes: Vec::new(),
                decl_at: 0,
                mode_at: 0,
                awaiting: None,
                repeats: run.repeats - 1,
                random: run.random,
            };
            if !ran {
                let mut repeat_data: IndexMap<String, Value> = IndexMap::new();
                repeat_data.insert(
                    RUN_KEY.to_string(),
                    serde_json::to_value(&next).unwrap_or(Value::Null),
                );
                let resume = engine_resume(SET_REPEAT_HOOK, "repeat", repeat_data);
                crate::work::owe(sink, resume);
            } else {
                continue_run(sink, next);
            }
        } else if run.place == CryPlace::Backrow
            && find_instance(sink.state, &run.instance_id).is_some_and(crate::alt_play::resolving_at_set)
        {
            // R3806000: its set run is over, or will be after its parked tail. A reveal takes no new work
            // number.
            if ran {
                crate::alt_play::end_set_resolution(sink.state, &run.instance_id);
            } else {
                let mut data: IndexMap<String, Value> = IndexMap::new();
                data.insert(SET_RESOLVED_KEY.to_string(), json!(run.instance_id));
                crate::work::owe(sink, engine_resume(SET_RESOLVED_HOOK, "end", data));
            }
        }
        return;
    }
    // From a graveyard "this" finds nothing (R127).
    let mut resume = resume_at(ResumeAtArgs {
        def_id: card.def_id.clone(),
        step: String::new(),
        hook: Some("cry".to_string()),
        radiant: Some(card.radiant),
        instance_id: None,
        data: Some(data),
    });
    resume
        .data
        .insert(RUN_MARKS_KEY.to_string(), json!({ "exitsFrom": exits_from }));
    run_resume(
        sink,
        &resume,
        ResumeOptions {
            controller: Some(run.controller),
            targets: Some(run.targets.clone()),
            modes: Some(run.modes.clone()),
            // R3182000: the marker names the card; the view hides it.
            hook_card: Some(card.id.clone()),
            ..Default::default()
        },
    );
}

/// The run record from a prompt's data, read defensively after JSON (§10.1, SURFACE §4.4.10).
fn run_of(data: &IndexMap<String, Value>) -> Option<CryRun> {
    let raw = data.get(RUN_KEY)?.as_object()?;
    let instance_id = raw.get("instanceId")?.as_str()?.to_string();
    let controller = is_player_id(raw.get("controller"))?;
    let place = match raw.get("place").and_then(Value::as_str) {
        Some("field") => CryPlace::Field,
        Some("graveyard") => CryPlace::Graveyard,
        Some("backrow") => CryPlace::Backrow,
        _ => return None,
    };
    let number = |key: &str| raw.get(key).and_then(Value::as_f64);
    Some(CryRun {
        instance_id,
        controller,
        place,
        since: number("since").map_or(0, |n| n.max(0.0) as u32),
        targets: raw
            .get("targets")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| serde_json::from_value::<Selection>(item.clone()).ok())
                    .collect()
            })
            .unwrap_or_default(),
        modes: raw
            .get("modes")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        decl_at: number("declAt").map_or(0, |n| n.max(0.0) as usize),
        mode_at: number("modeAt").map_or(0, |n| n.max(0.0) as usize),
        awaiting: match raw.get("awaiting").and_then(Value::as_str) {
            Some("mode") => Some(CryAwaiting::Mode),
            Some("target") => Some(CryAwaiting::Target),
            _ => None,
        },
        repeats: number("repeats").map_or(0, |n| n.max(0.0) as u32),
        random: (raw.get("random").and_then(Value::as_bool) == Some(true)).then_some(true),
    })
}

/// R122: answer a `TRIGGER_CRY_HOOK` prompt (SURFACE §6.6) via `prompts::take_answer` (R221's order, R450),
/// then ask on or run the Cry, draining in R113's order.
pub fn answer_cry_prompt(sink: &mut EngineSink, answer: &AnswerInput) -> Result<(), EngineError> {
    let Some(pending) = sink.state.pending.clone() else {
        return Err(EngineError::new("no prompt is open"));
    };
    let run = run_of(&pending.resume.data);
    // R450, R467: a targeting (#4815).
    let picks = take_answer(sink, &pending, answer)?;
    begin_work_cascade(sink);
    if let Some(mut run) = run {
        for pick in picks {
            match pick {
                Selection::Mode { option } if run.awaiting == Some(CryAwaiting::Mode) => {
                    run.modes.push(option)
                }
                other => run.targets.push(other),
            }
        }
        run.awaiting = None;
        continue_run(sink, run);
    }
    drain_work(sink);
    Ok(())
}
