//! Prompts (BUILD M3-T3; SURFACE §4): `state.pending`, §10.6's kinds (B5 E18's too) and the continuation an
//! answer re-enters.
//!
//! §9.3: "Mid-action choices are state, not callbacks": the paused step is `state.pending.resume`, the rest
//! of its list parked in `state.work` (`work.rs`, R113's cursor). Options live only in
//! `state.pending.options`, the one place §10.8's `view_for` hides. No state check or trigger here
//! (`triggers::settle`, §10.3, R59), but answering drains `state.work` (R113), or a Spell would miss its
//! graveyard.

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::MAX_PROMPT_ANSWERS;
use crate::resolve::{HookOptions, make_context};
use crate::script::{Effect, EffectContext, EffectPart, EngineSink, Hook, Memo, Script};
use crate::state::{
    CardInstance, EngineError, GameState, PendingChoice, PromptOption, Resume, find_instance,
};
use crate::wire::{
    ActionBody, GameEvent, HookKind, Phase, PlayerId, PromptKind, Row, Selection, TargetAim, ZoneName,
    is_player_id,
};
use crate::work::{
    PausedStep, RUN_MARKS_KEY, RunMarks, WorkPlan, begin_work_cascade, card_data, drain_work, park_work,
    paused_of, run_marks_of, script_step_for,
};

/// R89: a Death hook's snapshot of the dying unit, read by its continuations, not R78's reset instance.
pub const SELF_KEY: &str = "__self";

/// §10.6's seventeen kinds; B5 E18 adds `number`, `answer` (R465), `cell`, `reward`, `pick`; ME-CRAFT `craft`
/// (R880); ME-MARKET `market` (R1000). The mulligan is §2.1's own action.
pub const PROMPT_KINDS: &[PromptKind] = &[
    PromptKind::Discover,
    PromptKind::Target,
    PromptKind::Mode,
    PromptKind::Mulligan,
    PromptKind::Hand,
    PromptKind::Zone,
    PromptKind::Tribute,
    PromptKind::Direction,
    PromptKind::X,
    PromptKind::Embiggen,
    PromptKind::Number,
    PromptKind::Answer,
    PromptKind::Cell,
    PromptKind::Reward,
    PromptKind::Pick,
    PromptKind::Craft,
    PromptKind::Market,
];

/// The `Script` key of the step table an answer re-enters.
pub const RESUME_HOOK: &str = "resume";

// R90: answers are bounded (`MAX_PROMPT_ANSWERS`) like `legal_actions`' other lists.

/// §10.6's serializable continuation (never a closure), plus whose sequence it is.
pub type ResumePlan = WorkPlan;

/// `open_prompt`'s argument (data: a test builds it with `json_as`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenPromptArgs {
    pub player: PlayerId,
    pub kind: PromptKind,
    /// R656: whether a target prompt is beneficial or harmful, for targetEnemies.
    pub aim: Option<TargetAim>,
    pub prompt: String,
    pub options: Vec<PromptOption>,
    /// Defaults to one pick (§10.6).
    pub min: Option<i32>,
    pub max: Option<i32>,
    /// B5 E18: a `pick` prompt's budget for its picks' `cost`s.
    pub budget: Option<i32>,
    /// B5 E18: whose sequence the answer continues, if not the asked player's (Classic #8, #9), so "you draw"
    /// stays theirs.
    pub owner: Option<PlayerId>,
    pub resume: Resume,
}

/// B5 E18: the resume-data key holding `OpenPromptArgs.owner`; `resume_self` drops it (one prompt's).
pub const PROMPT_OWNER_KEY: &str = "__owner";

/// R465: the resume-data key of an `answer` prompt's correct option, never sent (§10.8), stripped for the AI
/// (R185); `resume_self` drops it.
pub const ANSWER_KEY: &str = "__answerKey";

/// The controller an answered prompt's step runs as (`PROMPT_OWNER_KEY`), else the player asked.
pub fn prompt_owner_of(pending: &PendingChoice) -> PlayerId {
    is_player_id(pending.resume.data.get(PROMPT_OWNER_KEY)).unwrap_or(pending.player_id)
}

/// R465: the correct option an `answer` prompt's data holds; `None` in the AI's redacted copy (R185).
pub fn answer_key_of(data: &IndexMap<String, Value>) -> Option<String> {
    data.get(ANSWER_KEY).and_then(Value::as_str).map(str::to_string)
}

/// R1184000: a sequence question's Stop key, a `none` pick (as `choose_cell`'s Done, R1000's Leave).
pub const ANSWER_STOP_KEY: &str = "none";

/// R1184001: the open sequence's Stop (Meditative+ #20), a timeout's answer, as at R1002, summoning the Kenny
/// earned.
pub fn stop_answer(state: &GameState) -> Option<ActionBody> {
    let pending = state.pending.as_ref()?;
    if pending.kind != PromptKind::Answer || pending.streak.is_none() {
        return None;
    }
    pending
        .options
        .iter()
        .find(|option| option.key == ANSWER_STOP_KEY)
        .map(|option| ActionBody::Answer {
            choice_id: pending.id.clone(),
            selection: vec![option.selection.clone()],
        })
}

/// R1563006: an open sequence's question (Meditative+ #20) for a host's clock; public, as the prompt is
/// (R1184000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SequenceQuestion {
    pub player: PlayerId,
    pub streak: i32,
    pub prompt_id: String,
}

/// R1563006: the open sequence's question, or `None`; a host's clock starts at streak 0 and stops at `None`.
pub fn sequence_question_of(state: &GameState) -> Option<SequenceQuestion> {
    let pending = state.pending.as_ref()?;
    if pending.kind != PromptKind::Answer {
        return None;
    }
    Some(SequenceQuestion {
        player: pending.player_id,
        streak: pending.streak?,
        prompt_id: pending.id.clone(),
    })
}

/// `data` without `PROMPT_OWNER_KEY` and `ANSWER_KEY`.
pub fn without_prompt_keys(data: &IndexMap<String, Value>) -> IndexMap<String, Value> {
    let mut rest = data.clone();
    rest.shift_remove(PROMPT_OWNER_KEY);
    rest.shift_remove(ANSWER_KEY);
    rest
}

/// §10.2's `answer` action, minus what the reducer already checked.
#[derive(Clone, Debug, PartialEq)]
pub struct AnswerInput {
    pub player_id: PlayerId,
    pub choice_id: String,
    pub selection: Vec<Selection>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResumeOptions {
    /// The answering player for a prompt, the owner for parked work.
    pub controller: Option<PlayerId>,
    pub targets: Option<Vec<Selection>>,
    pub modes: Option<Vec<String>>,
    /// R174, §10.6: when `targets` were picked (an answer's picks, as offered).
    pub chosen_from: Option<u32>,
    /// R3182000: a `self`-less hook's card (a graveyard Cry, R467), for `hookResolving`; `None` is
    /// `instance_id`. Never stored.
    pub hook_card: Option<String>,
    /// R5189000: the kind to mark a run no hook name marks (a delayed effect's step); never stored.
    pub mark: Option<HookKind>,
    /// R8517000: `HookOptions.parent`; never stored.
    pub parent: Option<usize>,
}

// The stored records

/// A stored continuation, copied (serde refuses missing fields).
pub fn resume_of(resume: &Resume) -> Resume {
    Resume {
        def_id: resume.def_id.clone(),
        hook: resume.hook.clone(),
        step: resume.step.clone(),
        radiant: resume.radiant,
        instance_id: resume.instance_id.clone(),
        data: resume.data.clone(),
    }
}

/// `resume_at`'s argument (data: a card builds it with `json_as`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResumeAtArgs {
    pub def_id: String,
    pub step: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<IndexMap<String, Value>>,
}

/// §10.6: a step names itself, so a card file says `step: "picked"` and nothing more.
pub fn resume_at(args: ResumeAtArgs) -> Resume {
    Resume {
        def_id: args.def_id,
        hook: args.hook.unwrap_or_else(|| RESUME_HOOK.to_string()),
        step: args.step,
        radiant: args.radiant == Some(true),
        instance_id: args.instance_id,
        data: card_data(&args.data.unwrap_or_default()),
    }
}

/// The running script's continuation plus this step's data. B5 E14, R546: its script is `ctx.def_id` (set
/// with no instance, R127, R113), so a copier (Classic #57 Echo) comes back to the copied text.
pub fn resume_self(ctx: &EffectContext<'_>, step: &str, data: IndexMap<String, Value>) -> Resume {
    let self_ = ctx.self_.as_ref();
    // B5 E18, R465: the owner and answer key are the asking prompt's, not the run's.
    let mut merged = without_prompt_keys(&card_data(&ctx.data));
    for (key, value) in data {
        merged.insert(key, value);
    }
    let built = resume_at(ResumeAtArgs {
        def_id: ctx
            .def_id
            .clone()
            .or_else(|| self_.map(|card| crate::subsystems::unit_text::text_def_of(card).0.to_string()))
            .unwrap_or_default(),
        step: step.to_string(),
        hook: None,
        radiant: Some(ctx.radiant),
        instance_id: self_.map(|card| card.id.clone()),
        data: Some(merged),
    });
    // R113, §10.6: the same run, with its stays (R174) and summons (R136); a delayed effect isn't.
    let mut data = built.data.clone();
    data.insert(RUN_MARKS_KEY.to_string(), marks_json(&run_marks(ctx)));
    Resume { data, ..built }
}

/// R136: the units a run has summoned, earlier actions' first.
pub fn summoned_so_far(ctx: &EffectContext<'_>) -> Vec<String> {
    let mut out: Vec<String> = ctx.summoned.clone().unwrap_or_default();
    for event in ctx.events.iter().skip(ctx.events_from) {
        if let GameEvent::Summoned { instance_id, .. } = event {
            out.push(instance_id.clone());
        }
    }
    out
}

/// R5239000 (FvH #64, #74.1): cards this run put into any hand, once each, in order (`events_from`, R136),
/// draws in, burns out (R4).
pub fn added_to_hand_so_far(ctx: &EffectContext<'_>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for event in ctx.events.iter().skip(ctx.events_from) {
        if let GameEvent::AddedToHand { instance_id, .. } = event
            && !out.contains(instance_id)
        {
            out.push(instance_id.clone());
        }
    }
    out
}

/// What a continuation of this run carries of it.
fn run_marks(ctx: &EffectContext<'_>) -> RunMarks {
    let summoned = summoned_so_far(ctx);
    RunMarks {
        exits_from: Some(
            ctx.exits_from
                .unwrap_or_else(|| crate::stays::exit_mark(&*ctx.state)),
        ),
        summoned: if summoned.is_empty() { None } else { Some(summoned) },
        resolving: if ctx.self_resolving == Some(true) {
            Some(true)
        } else {
            None
        },
        event_stay: ctx.event_stay.clone(),
    }
}

/// A `RunMarks` as `RUN_MARKS_KEY`'s JSON (present keys only).
fn marks_json(marks: &RunMarks) -> Value {
    serde_json::to_value(marks).expect("run marks are plain JSON (§9.3)")
}

// Opening and closing

fn clamp(value: i32, low: i32, high: i32) -> i32 {
    low.max(high.min(value))
}

/// R5710000: `holder` is asked off turn: not active, and setup is over (R265, R224).
pub fn asked_off_turn(state: &GameState, holder: PlayerId) -> bool {
    // R9249020
    if state.skirmish.is_some() {
        return true;
    }
    holder != state.active && !matches!(state.phase, Phase::Setup | Phase::Mulligan)
}

/// R5710000, R656: an off-turn aimed pick favors its holder; a target pick with no aim harms (R5762000).
fn off_turn_aimed(state: &GameState, args: &OpenPromptArgs, options: Vec<PromptOption>) -> Vec<PromptOption> {
    if !asked_off_turn(state, args.player) {
        return options;
    }
    let max = clamp(args.max.unwrap_or(1), 0, options.len() as i32);
    let required = clamp(args.min.unwrap_or(1), 0, max);
    let selection_of = |option: &PromptOption| option.selection.clone();
    let aim = args
        .aim
        .or((args.kind == PromptKind::Target).then_some(TargetAim::Harm));
    match aim {
        Some(TargetAim::Help) => {
            crate::random_cast::prefer_friends(state, args.player, &options, selection_of, required)
        }
        Some(TargetAim::Harm) => {
            crate::random_cast::prefer_enemies(state, args.player, &options, selection_of, required)
        }
        None => options,
    }
}

/// Open §10.1's one prompt; `None` with no options (it fizzles, §6.3) or one open (never overwritten).
pub fn open_prompt(sink: &mut EngineSink<'_>, args: OpenPromptArgs) -> Option<PendingChoice> {
    if sink.state.pending.is_some() {
        return None;
    }
    if args.options.is_empty() {
        return None;
    }
    // B5 E12, R452: a random cast's caster is answered at once (`cast_prompt_shape`).
    let args = cast_prompt_shape(sink, args)?;
    // B5 E5, R450: a `target` prompt offers only what its chooser may target.
    let options: Vec<PromptOption> = crate::targeting_point::targetable_options(sink.state, &args);
    if options.is_empty() {
        return None;
    }
    let options = off_turn_aimed(sink.state, &args, options);

    let max = clamp(args.max.unwrap_or(1), 0, options.len() as i32);
    let owned = args.owner.is_some_and(|owner| owner != args.player);
    let resume = match args.owner {
        Some(owner) if owned => {
            let mut resume = args.resume.clone();
            resume.data.insert(
                PROMPT_OWNER_KEY.to_string(),
                Value::String(owner.as_str().to_string()),
            );
            resume
        }
        _ => args.resume.clone(),
    };
    let pending = PendingChoice {
        id: format!("q{}", sink.state.next_id),
        player_id: args.player,
        kind: args.kind,
        prompt: args.prompt.clone(),
        options,
        min: clamp(args.min.unwrap_or(1), 0, max),
        max,
        budget: args.budget.map(|budget| budget.max(0)),
        craft_mode: None,
        craft_offer: None,
        streak: None,
        money: None,
        resume,
    };

    sink.state.next_id += 1;
    sink.state.pending = Some(pending.clone());
    // R7599000: what it shows of the other seat's hand stays seen.
    crate::revealed_hand::mark_offered(sink.state, &pending);
    sink.events.push(GameEvent::PromptOpened {
        player: args.player,
        choice_id: Some(pending.id.clone()),
        kind: Some(args.kind),
    });
    Some(pending)
}

/// Clear the open prompt and say so (§10.10 animates `promptAnswered`).
pub fn close_prompt(sink: &mut EngineSink<'_>) -> Option<PendingChoice> {
    let pending = sink.state.pending.take()?;
    sink.events.push(GameEvent::PromptAnswered {
        player: pending.player_id,
        choice_id: Some(pending.id.clone()),
    });
    Some(pending)
}

// Answering

fn same_selection(a: &Selection, b: &Selection) -> bool {
    match (a, b) {
        (Selection::Instance { instance_id: x }, Selection::Instance { instance_id: y }) => x == y,
        (Selection::Hero { player: x }, Selection::Hero { player: y }) => x == y,
        (Selection::Mode { option: x }, Selection::Mode { option: y }) => x == y,
        (
            Selection::Zone {
                player: p,
                row: r,
                lane: l,
            },
            Selection::Zone {
                player: q,
                row: s,
                lane: m,
            },
        ) => p == q && r == s && l == m,
        (Selection::Craft { recipe: x }, Selection::Craft { recipe: y }) => x == y,
        (Selection::None, Selection::None) => true,
        _ => false,
    }
}

/// §10.6, §10.8: an option's key, from its selection, never its label: same-named cards are two options
/// (R177).
pub fn option_key(selection: &Selection) -> String {
    match selection {
        Selection::Instance { instance_id } => format!("instance:{instance_id}"),
        Selection::Hero { player } => format!("hero:{player}"),
        Selection::Zone { player, row, lane } => format!("zone:{player}:{row}:{lane}"),
        Selection::Mode { option } => format!("mode:{option}"),
        // ME-CRAFT (R880): a recipe names its definition, as its prompt's option key does.
        Selection::Craft { recipe } => crate::subsystems::craft::craft_id(recipe),
        Selection::None => "none".to_string(),
    }
}

/// §10.6: "Your" or "Enemy" to the chooser, the only one sent options (R81), never a seat id; as the client's
/// `selectionLabel` (apps/web/src/game/Prompt.tsx).
pub fn hero_option_label(player: PlayerId, chooser: PlayerId) -> String {
    format!("{} hero", if player == chooser { "Your" } else { "Enemy" })
}

/// §10.6: a board cell, named as `hero_option_label` names a hero ("Enemy Unit lane 3").
pub fn cell_option_label(player: PlayerId, row: Row, lane: i32, chooser: PlayerId) -> String {
    format!(
        "{} {} lane {lane}",
        if player == chooser { "Your" } else { "Enemy" },
        if row == Row::Units { "Unit" } else { "Backrow" },
    )
}

fn name_of(selection: &Selection, chooser: PlayerId) -> String {
    match selection {
        Selection::Instance { instance_id } => instance_id.clone(),
        Selection::Hero { player } => hero_option_label(*player, chooser),
        Selection::Mode { option } => option.clone(),
        Selection::Zone { player, row, lane } => cell_option_label(*player, *row, *lane, chooser),
        Selection::Craft { recipe } => recipe.name(),
        Selection::None => "nothing".to_string(),
    }
}

/// Why an `answer` is refused (SURFACE §4.4.9): offered options only, each once, within `min`/`max` (M3-T3;
/// R60).
pub fn why_answer_refused(pending: &PendingChoice, answer: &AnswerInput) -> Result<(), EngineError> {
    if pending.kind == PromptKind::Mulligan {
        return Err(EngineError::new(
            "a mulligan is answered with the mulligan action (§2.1)",
        ));
    }
    if answer.choice_id != pending.id {
        return Err(EngineError::new(format!(
            "no prompt {} is open",
            answer.choice_id
        )));
    }
    if pending.player_id != answer.player_id {
        return Err(EngineError::new("that prompt belongs to the other player"));
    }

    let picks = &answer.selection;
    let count = picks.len() as i32;
    if count < pending.min || count > pending.max {
        return Err(EngineError::new(if pending.min == pending.max {
            format!(
                "that prompt takes exactly {} pick{}, got {count}",
                pending.min,
                if pending.min == 1 { "" } else { "s" },
            )
        } else {
            format!(
                "that prompt takes {} to {} picks, got {count}",
                pending.min, pending.max
            )
        }));
    }

    // ME-CRAFT (R880): a `craft` answer is a recipe, checked against the budget, not membership.
    if pending.kind == PromptKind::Craft {
        let Some(Selection::Craft { recipe }) = picks.first() else {
            return Err(EngineError::new("that prompt takes a crafted recipe"));
        };
        // R1182000, R1182002: in the mode's frame; R1563007: of the offer's blocks.
        return match crate::subsystems::craft::validate_answer(
            recipe,
            pending.budget.unwrap_or(-1),
            pending.craft_mode,
            pending.craft_offer.as_ref(),
        ) {
            Ok(()) => Ok(()),
            Err(reasons) => Err(EngineError::new(format!(
                "that recipe cannot be crafted: {}",
                reasons.join("; ")
            ))),
        };
    }

    let mut used: IndexSet<usize> = IndexSet::new();
    for pick in picks {
        let matches: Vec<usize> = pending
            .options
            .iter()
            .enumerate()
            .filter(|(_, option)| same_selection(&option.selection, pick))
            .map(|(index, _)| index)
            .collect();
        if matches.is_empty() {
            return Err(EngineError::new(format!(
                "{} is not one of the options offered",
                name_of(pick, pending.player_id)
            )));
        }
        let Some(free) = matches.into_iter().find(|index| !used.contains(index)) else {
            return Err(EngineError::new(format!(
                "{} is picked twice",
                name_of(pick, pending.player_id)
            )));
        };
        used.insert(free);
    }
    // B5 E18: a `pick` prompt's picks together cost at most its budget (Classic #44).
    if let Some(budget) = pending.budget {
        let spent: i32 = used
            .iter()
            .map(|&index| {
                pending
                    .options
                    .get(index)
                    .and_then(|option| option.cost)
                    .unwrap_or(0)
            })
            .sum();
        if spent > budget {
            return Err(EngineError::new(format!(
                "those picks cost {spent} together, over the budget of {budget}"
            )));
        }
    }
    Ok(())
}

/// R122, R113: an engine sequence's own prompt (§10.5 steps 4 and 6) names it as `resume.hook`, which no card
/// holds, so `answer_owned` calls that owner (SURFACE §6.6).
fn has_answerer(hook: &str) -> bool {
    matches!(
        hook,
        "play" | "plague:placement" | "@triggerCry" | "@attackSummon"
    )
}

/// The answer of the engine sequence a prompt's hook names, or `None` when a card's own step owns it.
fn answer_owned(
    sink: &mut EngineSink<'_>,
    hook: &str,
    answer: &AnswerInput,
) -> Option<Result<(), EngineError>> {
    match hook {
        // `play_steps::PLAY_WORK_KIND`: the play pipeline's own questions (§10.5).
        "play" => Some(crate::play_steps::answer_play_prompt(sink, answer)),
        // `PLAGUE_PLACEMENT_HOOK`: B5 E19's placement pick.
        "plague:placement" => Some(crate::effects::plague::answer_placement(sink, answer)),
        // `TRIGGER_CRY_HOOK`: a Cry a trigger fires.
        "@triggerCry" => Some(crate::cry_trigger::answer_cry_prompt(sink, answer)),
        _ => None,
    }
}

/// R450, R122 (#4815): every answerer takes an answer here, through the targeting point: validated, put in
/// offered order (R221), refused past the chooser's discards; then closed, paid in random discards (R682),
/// intercepted. On `Err` nothing changed.
pub fn take_answer(
    sink: &mut EngineSink<'_>,
    pending: &PendingChoice,
    answer: &AnswerInput,
) -> Result<Vec<Selection>, EngineError> {
    why_answer_refused(pending, answer)?;
    let picks = in_offered_order(pending, &answer.selection);
    // B5 E5, R450: picks costing more discards than their chooser holds are no answer.
    crate::targeting_point::why_target_answer_refused(sink.state, pending, &picks)?;
    close_prompt(sink);
    // B5 E5, E9, R450: the cost first, then the pick an interception moves.
    Ok(crate::targeting_point::target_answer(sink, pending, &picks))
}

/// §10.6: "`answer` re-invokes the script with the selection." Validate, close, re-enter the step with
/// `ctx.targets`, then drain in R113's order to the next prompt, so one answer finishes one sequence; the
/// state check and triggers stay with `triggers::settle` (R59). Every prompt is answered here, an engine
/// sequence's by its answerer (R122).
pub fn answer_prompt(sink: &mut EngineSink<'_>, answer: &AnswerInput) -> Result<(), EngineError> {
    let Some(pending) = sink.state.pending.clone() else {
        return Err(EngineError::new("no prompt is open"));
    };

    if let Some(answered) = answer_owned(sink, &pending.resume.hook, answer) {
        return answered;
    }

    let targeted = take_answer(sink, &pending, answer)?;
    note_prompt_targets(sink.state, pending.kind, &pending.resume, &targeted);
    continue_answer(sink, &pending, &targeted);
    Ok(())
}

/// R1180005: a Spell's own `target` prompt targets its picks, by hand or at random (R1200, R452).
fn note_prompt_targets(state: &mut GameState, kind: PromptKind, resume: &Resume, picks: &[Selection]) {
    if kind == PromptKind::Target
        && let Some(asking) = resume.instance_id.as_deref()
    {
        crate::targeted::note_spell_targets(state, asking, picks);
    }
}

/// After the prompt closes: re-enter the step with the picks, then drain (R113, R122); also R450's cost path.
pub fn continue_answer(sink: &mut EngineSink<'_>, pending: &PendingChoice, picks: &[Selection]) {
    // R113, R122: the cursor resets, so a pause in the re-entered step parks its tail ahead of all owed work.
    begin_work_cascade(sink);
    let chosen_from = crate::stays::exit_mark(sink.state);
    run_resume(
        sink,
        &resume_of(&pending.resume),
        ResumeOptions {
            // B5 E18: an answer to the other player's prompt continues as the asking card's controller.
            controller: Some(prompt_owner_of(pending)),
            targets: Some(picks.to_vec()),
            modes: None,
            // R174, §10.6: the picks as offered, on their current stays.
            chosen_from: Some(chosen_from),
            hook_card: None,
            mark: None,
            parent: None,
        },
    );
    drain_work(sink);
}

// The targeting point (B5 E5, E9, E35; R450): `targeting_point.rs`.

/// R221: picks are a set (R60) taken in offered order, as `reduce` accepts any listing of a set
/// `legal_actions` offers once (#26's Radiant Echo repeat; R354, #80 Zao Gao).
pub fn in_offered_order(pending: &PendingChoice, selection: &[Selection]) -> Vec<Selection> {
    let mut used: IndexSet<usize> = IndexSet::new();
    let mut placed: Vec<(usize, Selection)> = Vec::with_capacity(selection.len());
    for pick in selection {
        let at =
            pending.options.iter().enumerate().position(|(index, option)| {
                !used.contains(&index) && same_selection(&option.selection, pick)
            });
        if let Some(at) = at {
            used.insert(at);
        }
        placed.push((at.unwrap_or(usize::MAX), pick.clone()));
    }
    placed.sort_by_key(|a| a.0);
    placed.into_iter().map(|(_, pick)| pick).collect()
}

/// One `answer` action naming these options of the open prompt.
fn answer_of(pending: &PendingChoice, indices: &[usize]) -> ActionBody {
    ActionBody::Answer {
        choice_id: pending.id.clone(),
        selection: indices
            .iter()
            .filter_map(|&index| pending.options.get(index))
            .map(|option| option.selection.clone())
            .collect(),
    }
}

/// `prompt_answers`' walk over `size`-sets from `start`, in offered order; false at the bound.
fn walk_answers(
    pending: &PendingChoice,
    start: usize,
    chosen: &mut Vec<usize>,
    size: usize,
    out: &mut Vec<ActionBody>,
) -> bool {
    if chosen.len() == size {
        out.push(answer_of(pending, chosen));
        return out.len() < MAX_PROMPT_ANSWERS;
    }
    for index in start..pending.options.len() {
        chosen.push(index);
        let more = walk_answers(pending, index + 1, chosen, size, out);
        chosen.pop();
        if !more {
            return false;
        }
    }
    true
}

/// Every answer the open prompt accepts, for `legal_actions` and §10.7's policy (M3-T3), in offered order, so
/// deterministic; not the mulligan.
pub fn prompt_answers(pending: &PendingChoice) -> Vec<ActionBody> {
    if pending.kind == PromptKind::Mulligan {
        return Vec::new();
    }
    if pending.kind == PromptKind::Pick {
        return pick_answers(pending);
    }

    let mut out: Vec<ActionBody> = Vec::new();
    let mut size = pending.min;
    while size <= pending.max {
        // A negative size never fills, so it lists nothing.
        if size >= 0 && !walk_answers(pending, 0, &mut Vec::new(), size as usize, &mut out) {
            break;
        }
        size += 1;
    }
    out
}

/// R90, R8353002: whether `MAX_PROMPT_ANSWERS` may have cut `prompt_answers(pending)`: a list at the bound
/// reads as cut, since the walk stops there without looking further.
pub fn prompt_answers_truncated(pending: &PendingChoice) -> bool {
    pending.kind != PromptKind::Mulligan && prompt_answers(pending).len() >= MAX_PROMPT_ANSWERS
}

/// `pick_answers`' state: answers and sets listed so far.
struct PickWalk<'a> {
    pending: &'a PendingChoice,
    out: Vec<ActionBody>,
    seen: IndexSet<String>,
}

impl PickWalk<'_> {
    fn cost_of(&self, index: usize) -> i32 {
        self.pending
            .options
            .get(index)
            .and_then(|option| option.cost)
            .unwrap_or(0)
    }

    fn fits(&self, spent: i32) -> bool {
        self.pending.budget.is_none_or(|budget| spent <= budget)
    }

    fn emit(&mut self, indices: &[usize]) -> bool {
        let mut sorted = indices.to_vec();
        sorted.sort();
        let key = sorted.iter().map(usize::to_string).collect::<Vec<_>>().join(",");
        if self.seen.insert(key) {
            self.out.push(answer_of(self.pending, &sorted));
        }
        self.out.len() < MAX_PROMPT_ANSWERS
    }

    /// The rest, smallest sets first; costs are never negative, so an over-budget branch is cut.
    fn walk(&mut self, start: usize, chosen: &mut Vec<usize>, spent: i32, size: usize) -> bool {
        if chosen.len() == size {
            return self.emit(chosen);
        }
        for index in start..self.pending.options.len() {
            let cost = spent + self.cost_of(index);
            if !self.fits(cost) {
                continue;
            }
            chosen.push(index);
            let more = self.walk(index + 1, chosen, cost, size);
            chosen.pop();
            if !more {
                return false;
            }
        }
        true
    }
}

/// B5 E18: a `pick` prompt's answers within budget, `min` to `max` options, at most `MAX_PROMPT_ANSWERS`
/// (R90). A cut drops sets, never a card: each option's fullest set first (wrapping), then smallest first;
/// once each, offered order (R221).
fn pick_answers(pending: &PendingChoice) -> Vec<ActionBody> {
    let count = pending.options.len();
    let mut walk = PickWalk {
        pending,
        out: Vec::new(),
        seen: IndexSet::new(),
    };

    // Every option, each in the fullest set that starts with it.
    let mut start = 0;
    while start < count && pending.max > 0 {
        if walk.fits(walk.cost_of(start)) {
            let mut set = vec![start];
            let mut spent = walk.cost_of(start);
            let mut step = 1;
            while step < count && (set.len() as i32) < pending.max {
                let next = (start + step) % count;
                if walk.fits(spent + walk.cost_of(next)) {
                    set.push(next);
                    spent += walk.cost_of(next);
                }
                step += 1;
            }
            if (set.len() as i32) >= pending.min && !walk.emit(&set) {
                return walk.out;
            }
        }
        start += 1;
    }

    // The rest, smallest sets first.
    let mut size = pending.min;
    while size <= pending.max {
        if size >= 0 && !walk.walk(0, &mut Vec::new(), 0, size as usize) {
            break;
        }
        size += 1;
    }
    walk.out
}

// Re-entering a script

fn face_of(state: &GameState, def_id: &str, radiant: bool) -> crate::scripts::ScriptRef {
    crate::scripts::face_ref(state, def_id, radiant)
}

/// A continuation's hook (table step, own hook or event trigger); `None` if unregistered, no error (§10.6).
fn hook_for(script: &Script, resume: &Resume) -> Option<Hook> {
    script_step_for(script, resume)
}

/// R89: a Death-paused continuation's card: the Death pass's snapshot (`stateCheck.runDeathPass`), as R78
/// reset the instance (or a Reborn holds the id).
pub(crate) fn self_snapshot_of(data: &IndexMap<String, Value>) -> Option<CardInstance> {
    let raw = data.get(SELF_KEY)?;
    let card = raw.as_object()?;
    let named =
        card.get("id").is_some_and(Value::is_string) && card.get("defId").is_some_and(Value::is_string);
    if !named {
        return None;
    }
    serde_json::from_value::<CardInstance>(raw.clone()).ok()
}

/// How an effect list ended: `done`; `parked` on `state.work` by a prompt; `asked` at its last effect,
/// nothing parked; `over` (R216).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ListStatus {
    Done,
    Parked,
    Asked,
    Over,
}

/// One list of the walk; a composed list's part nests inside its holder.
struct Frame {
    effects: Vec<Effect>,
    at: usize,
}

/// What a resumed part at `level` hands its rebuild (`PausedStep.memo`).
fn memo_at(step: &PausedStep, level: usize) -> Memo {
    step.memo.as_ref().and_then(|memo| memo.get(level)).cloned()
}

/// Apply an effect list so a prompt pauses it, parking the rest as a work item naming this continuation and
/// resume point (§9.3, R113); true when all ran. Hooks are pure builders (CLAUDE.md rule 5), so re-entering
/// and skipping what ran continues exactly; parked effects would be closures (§9.3). A composed list (R102)
/// builds each part when reached (`Effect.expand`). A pause parks ONE item for the stack (`PausedStep.part`,
/// `from`), or a Death pass's rest is owed twice.
pub fn apply_resumable(
    ctx: &mut EffectContext<'_>,
    plan: &ResumePlan,
    effects: Vec<Effect>,
    paused: Option<PausedStep>,
) -> bool {
    run_resumable_list(ctx, plan, effects, paused) == ListStatus::Done
}

/// `apply_resumable`, saying how the list ended (`ListStatus`).
pub fn run_resumable_list(
    ctx: &mut EffectContext<'_>,
    plan: &ResumePlan,
    effects: Vec<Effect>,
    paused: Option<PausedStep>,
) -> ListStatus {
    let mut stack: Vec<Frame> = Vec::new();
    let mut memos: Vec<Memo> = Vec::new();
    let mut list = effects;
    // A resumed walk rebuilds only the parts the pause stood in; those before have run.
    if let Some(step) = &paused {
        for (level, &at) in step.part.iter().flatten().enumerate() {
            let part = list.get(at).and_then(|effect| effect.expand.clone());
            stack.push(Frame { effects: list, at });
            let built = match part {
                None => EffectPart::default(),
                Some(expand) => expand(ctx, &memo_at(step, level)),
            };
            memos.push(built.memo);
            list = built.effects;
        }
    }
    let from = paused.as_ref().map_or(0, |step| step.from);
    stack.push(Frame {
        effects: list,
        at: from,
    });

    loop {
        let Some(top) = stack.last() else {
            return ListStatus::Done;
        };
        if top.at >= top.effects.len() {
            // A part is done: its holder goes on.
            stack.pop();
            memos.pop();
            let Some(parent) = stack.last_mut() else {
                return ListStatus::Done;
            };
            parent.at += 1;
            continue;
        }
        // R216: the game ended in this list (a draw's cast's state check): nothing more resolves or parks.
        if ctx.state.result.is_some() {
            return ListStatus::Over;
        }
        // R3925000: at the loop cap card text is off: the rest is done, not over (a combat stops on `Over`).
        if crate::loop_cap::capped(&ctx.sink) {
            return ListStatus::Done;
        }

        let effect = top.effects[top.at].clone();
        if let Some(expand) = &effect.expand {
            let built = expand(ctx, &None);
            memos.push(built.memo);
            stack.push(Frame {
                effects: built.effects,
                at: 0,
            });
            continue;
        }

        // A prompt's id is minted from `next_id` as it opens, so this effect opened one if the id changed.
        let before = ctx.state.pending.as_ref().map(|pending| pending.id.clone());
        (effect.apply)(ctx);
        crate::trail::note(&mut ctx.sink, crate::trail::Moment::Effect);
        let last = stack.len() - 1;
        stack[last].at += 1;
        let top_at = stack[last].at;
        let opened = match &ctx.state.pending {
            None => false,
            Some(pending) => Some(&pending.id) != before.as_ref(),
        };
        if !opened {
            continue;
        }

        let left = stack.iter().enumerate().any(|(level, frame)| {
            if level == last {
                frame.at < frame.effects.len()
            } else {
                frame.at + 1 < frame.effects.len()
            }
        });
        if !left {
            return ListStatus::Asked;
        }
        let marks = run_marks(ctx);
        let nested = stack.len() > 1;
        let step = PausedStep {
            from: top_at,
            targets: ctx.targets.clone(),
            modes: ctx.modes.clone(),
            part: if nested {
                Some(stack[..last].iter().map(|frame| frame.at).collect())
            } else {
                None
            },
            memo: if nested {
                Some(
                    memos
                        .iter()
                        .map(|memo| memo.clone().unwrap_or(Value::Null))
                        .collect(),
                )
            } else {
                None
            },
            exits_from: marks.exits_from,
            chosen_from: ctx.chosen_from,
            summoned: marks.summoned,
            resolving: marks.resolving,
            event_stay: marks.event_stay,
        };
        park_work(ctx, plan, &step);
        return ListStatus::Parked;
    }
}

/// Re-enter a `Resume` and apply its step (an answered prompt, a delayed effect at R62, a queued trigger, a
/// parked tail); false if paused again. It runs the pause's face (§5.2); a ceased instance has no `self`, so
/// a step carries what it needs in `data`.
pub fn run_resume(sink: &mut EngineSink<'_>, resume: &Resume, options: ResumeOptions) -> bool {
    // R216: once the game is over, nothing more resolves.
    if sink.state.result.is_some() {
        return true;
    }
    // R1855001: a random-choice run stays random in its continuations.
    let mode = crate::random_cast::random_choices_of(resume);
    crate::random_cast::with_cast_mode(sink, mode, |sink| run_resume_now(sink, resume, options))
}

/// `run_resume`, under whatever mode is in force.
fn run_resume_now(sink: &mut EngineSink<'_>, resume: &Resume, options: ResumeOptions) -> bool {
    let paused = paused_of(&resume.data);
    // R113: an answered step (`resume_self`) and a parked tail (`PausedStep`) continue the run.
    let run = run_marks_of(&resume.data);
    let exits_from = paused
        .as_ref()
        .and_then(|step| step.exits_from)
        .or_else(|| run.as_ref().and_then(|marks| marks.exits_from));
    // A tail's picks were chosen with its list's; fresh ones, when an answer made them.
    let chosen_from = if options.targets.is_none() {
        paused.as_ref().and_then(|step| step.chosen_from)
    } else {
        options.chosen_from
    };
    let summoned = paused
        .as_ref()
        .and_then(|step| step.summoned.clone())
        .or_else(|| run.as_ref().and_then(|marks| marks.summoned.clone()));
    // R98: self only while in the resolving zone (not a Spell returned to hand before asking).
    let resolving = paused.as_ref().is_some_and(|step| step.resolving == Some(true))
        || run.as_ref().is_some_and(|marks| marks.resolving == Some(true));
    // R174, R212: a queued trigger's continuation judges its event's cards from the event.
    let event_stay = paused
        .as_ref()
        .and_then(|step| step.event_stay.clone())
        .or_else(|| run.as_ref().and_then(|marks| marks.event_stay.clone()));
    let data = card_data(&resume.data);
    let found: Option<CardInstance> = resume
        .instance_id
        .as_deref()
        .and_then(|id| find_instance(sink.state, id))
        .cloned();
    let instance: Option<CardInstance> = match self_snapshot_of(&data) {
        Some(snapshot) => Some(snapshot),
        None => {
            let still_resolving = found
                .as_ref()
                .is_some_and(|card| card.zone.z() == ZoneName::Resolving);
            if resolving && !still_resolving {
                None
            } else {
                found
            }
        }
    };

    // R5237006: the card's own End of turn, then each grant's, one list, rebuilt alike on a resume
    // (`grants::end_of_turn_hook_of`).
    let granted = match instance.as_ref() {
        Some(card)
            if resume.hook == crate::resolve::HookName::EndOfTurn.as_str()
                && crate::grants::has_end_of_turn_grant(card) =>
        {
            crate::grants::end_of_turn_hook_of(sink.state, card)
        }
        _ => None,
    };
    let Some(hook) =
        granted.or_else(|| hook_for(&face_of(sink.state, &resume.def_id, resume.radiant), resume))
    else {
        return true;
    };

    // R2783000: a first run is marked before its effects, outside the R136 window (`make_context`); not a
    // continued run. R5189000: but a delayed effect's step, re-entered at its R62 point, is its own (`mark`).
    let kind = match options.mark {
        Some(kind) => Some(kind),
        None if resume.step.is_empty() => crate::hook_marks::hook_kind_of(&resume.hook),
        None => None,
    };
    if paused.is_none()
        && let Some(kind) = kind
    {
        let marked_from = sink.events.len();
        match instance.as_ref() {
            Some(card) => {
                let controller = options.controller.unwrap_or(card.controller);
                crate::hook_marks::mark_hook(sink, card, controller, kind);
            }
            None => {
                if let Some(controller) = options.controller {
                    // R3182000: named by its card when there is one, hidden with its events (R97).
                    let card = options.hook_card.as_deref().or(resume.instance_id.as_deref());
                    crate::hook_marks::mark_cardless_hook(sink, card, &resume.def_id, controller, kind);
                }
            }
        }
        // R8517000: the marker answers what its run answers.
        if options.parent.is_some() && sink.events.len() == marked_from + 1 {
            crate::causes::anchor_last(sink, options.parent);
        }
    }

    let targets = options
        .targets
        .clone()
        .or_else(|| paused.as_ref().map(|step| step.targets.clone()))
        .unwrap_or_default();
    let modes = options
        .modes
        .clone()
        .or_else(|| paused.as_ref().map(|step| step.modes.clone()))
        .unwrap_or_default();
    let mut ctx = make_context(
        sink,
        instance.as_ref(),
        HookOptions {
            controller: options
                .controller
                .or(instance.as_ref().map(|card| card.controller)),
            targets: Some(targets),
            modes: Some(modes),
            data: Some(data.clone()),
            parent: options.parent,
        },
    );
    // R8517000, R3182000: a run whose card is gone is still named by it.
    if instance.is_none() {
        let named = options.hook_card.clone().or(resume.instance_id.clone());
        crate::causes::name_source(&mut ctx.sink, ctx.frame_at, named);
    }
    ctx.radiant = resume.radiant;
    // R127: the named script, asked again even with no instance.
    ctx.def_id = Some(resume.def_id.clone());
    // R174, R113: a paused list is the same run, so it keeps its mark.
    if let Some(exits_from) = exits_from {
        ctx.exits_from = Some(exits_from);
    }
    if let Some(chosen_from) = chosen_from {
        ctx.chosen_from = Some(chosen_from);
    }
    // R136: and reads the units its head summoned, in any action.
    if let Some(summoned) = summoned.filter(|summoned| !summoned.is_empty()) {
        ctx.summoned = Some(summoned);
    }
    // R98: and stays the resolving card's run across a further pause, card or no card.
    if resolving {
        ctx.self_resolving = Some(true);
    }
    if let Some(event_stay) = event_stay {
        ctx.event_stay = Some(event_stay);
    }

    let plan: ResumePlan = WorkPlan::new(
        Resume {
            data,
            ..resume.clone()
        },
        ctx.controller,
    );
    // A composed list (a fused hook, R102) continues in its part, then the rest.
    let effects = hook(&mut ctx);
    apply_resumable(&mut ctx, &plan, effects, paused)
}

/// The card a hook runs for, nameable without the instance (an activation).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HookInstance {
    pub id: String,
    pub def_id: String,
    pub controller: PlayerId,
    pub radiant: bool,
}

impl From<&CardInstance> for HookInstance {
    fn from(card: &CardInstance) -> HookInstance {
        // R1850000: a copier's hooks are the copied text's, and their continuations name it.
        let (def_id, radiant) = crate::subsystems::unit_text::text_def_of(card);
        HookInstance {
            id: card.id.clone(),
            def_id: def_id.to_string(),
            controller: card.controller,
            radiant,
        }
    }
}

/// `run_hook_resumable`'s options.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HookResumableOptions {
    pub controller: Option<PlayerId>,
    pub targets: Option<Vec<Selection>>,
    pub modes: Option<Vec<String>>,
    pub data: Option<IndexMap<String, Value>>,
    /// R174: the stays of a play's declared targets (§10.5 step 1), so a card that left the field by the hook
    /// (step 2's Tribute, step 4's trap) is gone for it.
    pub exits_from: Option<u32>,
    /// R8517000: `HookOptions.parent`; never stored.
    #[serde(skip)]
    pub parent: Option<usize>,
}

/// `resolve::run_hook` for a card's own hook whose effects may open a prompt (a Cry, a trigger, an activate);
/// true when all ran.
pub fn run_hook_resumable(
    sink: &mut EngineSink<'_>,
    instance: impl Into<HookInstance>,
    hook_name: &str,
    options: HookResumableOptions,
) -> bool {
    let instance: HookInstance = instance.into();
    let mut resume = resume_at(ResumeAtArgs {
        def_id: instance.def_id.clone(),
        step: String::new(),
        hook: Some(hook_name.to_string()),
        radiant: Some(instance.radiant),
        instance_id: Some(instance.id.clone()),
        data: Some(options.data.unwrap_or_default()),
    });
    if let Some(exits_from) = options.exits_from {
        let marks = RunMarks {
            exits_from: Some(exits_from),
            summoned: None,
            resolving: None,
            event_stay: None,
        };
        resume.data.insert(RUN_MARKS_KEY.to_string(), marks_json(&marks));
    }
    run_resume(
        sink,
        &resume,
        ResumeOptions {
            controller: Some(options.controller.unwrap_or(instance.controller)),
            targets: options.targets,
            modes: options.modes,
            chosen_from: None,
            hook_card: None,
            mark: None,
            parent: options.parent,
        },
    )
}

/// R151, §9.3: a card's start-of-game clause (§6.2, R43), run as it arrives where seen (hand, library, field)
/// and at §2.1's game start. It may Choose (§10.9), so it pauses what follows (R113, R122); false when
/// paused, the caller owing its rest behind.
pub fn run_start_of_game(sink: &mut EngineSink<'_>, card: &CardInstance, controller: PlayerId) -> bool {
    // A Vanilla card has no text (§6.3); one without the clause, nothing to run.
    if crate::scripts::script_of(sink.state, card)
        .start_of_game
        .is_none()
    {
        return true;
    }
    run_hook_resumable(
        sink,
        card,
        "startOfGame",
        HookResumableOptions {
            controller: Some(controller),
            ..HookResumableOptions::default()
        },
    )
}

/// R781004: a `fusedInto` hook, run once a Fuse fuses its text into a card (`subsystems::fuse::fuse`);
/// resumable.
pub fn run_fused_into(sink: &mut EngineSink<'_>, card: &CardInstance, controller: PlayerId) -> bool {
    if crate::scripts::script_of(sink.state, card).fused_into.is_none() {
        return true;
    }
    run_hook_resumable(
        sink,
        card,
        "fusedInto",
        HookResumableOptions {
            controller: Some(controller),
            ..HookResumableOptions::default()
        },
    )
}

/// R1849001: a Unit's `evolve` hook (Stinkyscape #91), run by `effects::evolve`; resumable.
pub fn run_evolve(sink: &mut EngineSink<'_>, card: &CardInstance, controller: PlayerId) -> bool {
    if crate::scripts::script_of(sink.state, card).evolve.is_none() {
        return true;
    }
    run_hook_resumable(
        sink,
        card,
        "evolve",
        HookResumableOptions {
            controller: Some(controller),
            ..HookResumableOptions::default()
        },
    )
}

/// MD-B18, R925: "When this enters your hand", after R151's clause (`draw::run_arrival_hooks`); resumable.
pub fn run_enters_hand(sink: &mut EngineSink<'_>, card: &CardInstance, controller: PlayerId) -> bool {
    if crate::scripts::script_of(sink.state, card).enters_hand.is_none() {
        return true;
    }
    run_hook_resumable(
        sink,
        card,
        "entersHand",
        HookResumableOptions {
            controller: Some(controller),
            ..HookResumableOptions::default()
        },
    )
}

// Prompts inside a cast (B5 E12, R452): play pipeline B's random-answer mode

/// R452: a prompt opened while driving a random or enemy-targeting cast: the random caster's is answered at
/// once (uniform over `prompt_answers`), an enemy-targeting cast's offers only enemies when any; others open
/// as they are.
fn cast_prompt_shape(sink: &mut EngineSink<'_>, args: OpenPromptArgs) -> Option<OpenPromptArgs> {
    if has_answerer(&args.resume.hook) {
        return Some(args);
    }
    // R450, R452: targeting point first, so random answers are pickable and aimed casts count legal targets.
    let options = crate::targeting_point::targetable_options(sink.state, &args);
    if options.is_empty() {
        return None;
    }
    let args = OpenPromptArgs { options, ..args };
    // R1200: under a Mayor a `target` prompt is answered at random for either player, past the targeting
    // point (as R452); R1201: Lucky rerolls.
    if args.kind == PromptKind::Target && crate::random_targets::targets_random(sink.state) {
        let luck = crate::random_targets::mayor_luck(sink.state, args.player);
        answer_at_random(sink, &args, luck);
        return None;
    }
    let Some(mode) =
        crate::random_cast::cast_mode_for_prompt(sink.state, args.player, args.resume.instance_id.as_deref())
    else {
        return Some(args);
    };
    let max = clamp(args.max.unwrap_or(1), 0, args.options.len() as i32);
    let required = clamp(args.min.unwrap_or(1), 0, max);
    let options: Vec<PromptOption> = if mode.friends_only && args.kind == PromptKind::Target {
        // R1850004: a cast for its caster's side targets only there; with none there the question passes.
        let friends = crate::random_cast::friends_only(
            sink.state,
            args.player,
            &args.options,
            |option: &PromptOption| option.selection.clone(),
        );
        if friends.is_empty() {
            return None;
        }
        friends
    } else if mode.target_enemies {
        if args.aim == Some(TargetAim::Help) {
            crate::random_cast::prefer_friends(
                sink.state,
                args.player,
                &args.options,
                |option: &PromptOption| option.selection.clone(),
                required,
            )
        } else {
            crate::random_cast::prefer_enemies(
                sink.state,
                args.player,
                &args.options,
                |option: &PromptOption| option.selection.clone(),
                required,
            )
        }
    } else {
        args.options.clone()
    };
    let shaped = OpenPromptArgs { options, ..args };
    if !mode.random {
        return Some(shaped);
    }
    answer_at_random(sink, &shaped, 0);
    None
}

/// R452: answer a never-opened prompt with a `prompt_answers` answer drawn uniformly from the match rng,
/// re-entering its step inside the asking effect (a parked tail's order, R113); nothing is emitted. R1201:
/// `luck` rerolls, keeping more picks on the aim side. Runs as `OpenPromptArgs.owner`, else the asked player
/// (R4814000).
fn answer_at_random(sink: &mut EngineSink<'_>, args: &OpenPromptArgs, luck: i32) {
    let max = clamp(args.max.unwrap_or(1), 0, args.options.len() as i32);
    let probe = PendingChoice {
        id: String::new(),
        player_id: args.player,
        kind: args.kind,
        prompt: args.prompt.clone(),
        options: args.options.clone(),
        min: clamp(args.min.unwrap_or(1), 0, max),
        max,
        // B5 E18: `open_prompt`'s budget, so a random answer is one a player could pick.
        budget: args.budget.map(|budget| budget.max(0)),
        craft_mode: None,
        craft_offer: None,
        streak: None,
        money: None,
        resume: args.resume.clone(),
    };
    let answers = prompt_answers(&probe);
    if answers.is_empty() {
        return;
    }
    let state: &GameState = sink.state;
    let sided = |at: i32| -> usize {
        usize::try_from(at)
            .ok()
            .and_then(|at| answers.get(at))
            .map(|answer| match answer {
                ActionBody::Answer { selection, .. } => selection
                    .iter()
                    .filter(|pick| {
                        if args.aim == Some(TargetAim::Help) {
                            crate::random_cast::is_friendly_pick(state, args.player, pick)
                        } else {
                            crate::random_cast::is_enemy_pick(state, args.player, pick)
                        }
                    })
                    .count(),
                _ => 0,
            })
            .unwrap_or(0)
    };
    let drawn = sink.rng.lucky(
        luck,
        |rng| rng.int(answers.len() as i32),
        |first, second| {
            if sided(second) > sided(first) {
                second
            } else {
                first
            }
        },
    );
    let Some(ActionBody::Answer { selection, .. }) =
        usize::try_from(drawn).ok().and_then(|at| answers.get(at))
    else {
        return;
    };
    let targets = in_offered_order(&probe, selection);
    // I22 (#4540): the fuzz monitor holds this draw to the targeting rules (`testkit::seams`).
    #[cfg(feature = "testkit")]
    if args.kind == PromptKind::Target {
        let by = if crate::random_targets::targets_random(state) {
            crate::testkit::seams::TargetDrawBy::Mayor
        } else {
            crate::testkit::seams::TargetDrawBy::RandomCast
        };
        let source = args
            .resume
            .instance_id
            .as_deref()
            .and_then(|id| find_instance(state, id));
        crate::testkit::seams::record_target_draw(state, source, args.player, by, &targets);
    }
    note_prompt_targets(sink.state, args.kind, &args.resume, &targets);
    let chosen_from = crate::stays::exit_mark(sink.state);
    run_resume(
        sink,
        &resume_of(&probe.resume),
        ResumeOptions {
            // R4814000: the holder picks; the asking card's controller continues (`continue_answer`, B5 E18).
            controller: Some(args.owner.unwrap_or(args.player)),
            targets: Some(targets),
            modes: None,
            chosen_from: Some(chosen_from),
            hook_card: None,
            mark: None,
            parent: None,
        },
    );
}

/// R5718000: each option's board place, derived for the chooser's view (`at`), never held in state.
pub fn prompt_places(pending: &PendingChoice) -> Option<IndexMap<String, crate::state::BoardPlace>> {
    crate::effects::geometry::slash_lane_places(pending)
        .or_else(|| crate::effects::geometry::line_places(pending))
        .or_else(|| crate::subsystems::papaya::papaya_places(pending))
}
