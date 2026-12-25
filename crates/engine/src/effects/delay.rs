//! Delayed effects (SPEC §2.2's turn loop, §10.1, §10.6, R62, R68, R76): "at the start of your next turn" and
//! "end of turn" are §2.2's points in the turn, not triggers, in R62's order; `modifiers` stores them (R68's
//! order), `turn` re-enters them, this is the verb (scripts write no state, CLAUDE.md rule 5).
//!
//! WHAT IS STORED IS A `Resume`, NEVER A CLOSURE (§9.3, §10.6; §5.2), for JSON and replay; a card keeps what
//! it needs in `data`, not `ctx.self`, as #50's steal fires after it died (R76).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::COIN_DEF_ID;
use crate::effects::add_to_hand::{AddToHandArgs, add_to_hand};
use crate::effects::destroy::{DestroyArgs, destroy, destroy_all};
use crate::effects::move_::{DiscardHandArgs, DiscardRandomArgs, discard_hand, discard_random};
use crate::effects::radiant::{RadiantTarget, set_radiant};
use crate::effects::steal::{StealTarget, steal};
use crate::effects::targets::{
    BoardScope, PlayerSpec, TargetSpec, cards_in_scope_aimed, instance_by_id_or_spec, instance_of, player_of,
    stands_since_script_began,
};
use crate::marks::{mark_delayed, sync_marks};
use crate::modifiers::{add_lane_watch, add_play_watch, add_start_of_turn_effect, schedule_delayed};
use crate::prompts::{RESUME_HOOK, SELF_KEY, resume_self};
use crate::random_cast::RANDOM_CHOICES_KEY;
use crate::resolve::{HookOptions, make_context};
use crate::script::{Effect, EffectContext, EngineSink};
use crate::state::{CardInstance, DelayedAt, DelayedEffect, GameState, Resume, find_instance, is_turn_of};
use crate::wire::{CardMark, GameEvent, Phase, PlayerId, Row, ZoneName, opponent_of};
use crate::work::RUN_MARKS_KEY;
use crate::zones::{card_at, slots_of, standing_units_of};

/// The `Script` key a continuation lands on at its R62 point unless named (e.g. `RESUME_HOOK`).
pub const DELAYED_HOOK: &str = "delayed";

/// R350: `DelayAt.player` for whoever's turn is running.
pub const THIS_TURN: &str = "turn";

/// R1140: the `ctx.data` key of a hand watch's still-watched cards, in pick order.
pub const HAND_WATCH_KEY: &str = "handWatch";

/// `DelayAt.player`: a `PlayerSpec`, or `"turn"` (`THIS_TURN`): whoever's turn runs as it is made.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum DelayPlayer {
    #[serde(rename = "self")]
    SelfSide,
    #[serde(rename = "enemy")]
    Enemy,
    #[serde(rename = "turn")]
    Turn,
}

impl DelayPlayer {
    fn spec(self) -> Option<PlayerSpec> {
        match self {
            DelayPlayer::SelfSide => Some(PlayerSpec::SelfSide),
            DelayPlayer::Enemy => Some(PlayerSpec::Enemy),
            DelayPlayer::Turn => None,
        }
    }
}

/// When a delayed effect comes due (§2.2); `"turn"` is R350's "end of this turn", whoever's (#90.1).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DelayAt {
    /// Only `Phase::Start` or `Phase::End`.
    pub phase: Phase,
    pub player: DelayPlayer,
}

/// The player a `DelayAt` waits for; in setup "turn" is p1's (§2.1).
fn delay_player(ctx: &EffectContext<'_>, at: &DelayAt) -> PlayerId {
    match at.player.spec() {
        None => ctx.sink.state.active,
        Some(spec) => player_of(ctx, spec),
    }
}

/// `delay`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DelayArgs {
    pub at: DelayAt,
    /// The step the continuation re-enters (§10.6: "script id + step + captured data").
    pub step: String,
    /// The step's `Script` key; `DELAYED_HOOK` by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,
    /// What the continuation carries: its only storage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<IndexMap<String, Value>>,
    /// R174: the field card this is aimed at; forgotten once it leaves, so never hitting a returner (#50).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watch: Option<String>,
    /// B5 E27, R458: "your *next* turn": skips this turn's boundary (`DelayedEffect.notBefore`; Classic #37
    /// Radiant); R241 keeps one made on the other's turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<bool>,
    /// R437: the watched card's mark in both views while this waits (#50's purple `steal`); needs `watch` or
    /// `handWatch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<CardMark>,
    /// R1140 (ME-HANDMARK, Meditative #76): hand cards aimed at, each watched for its stay (R174): dropped as
    /// it leaves, the effect with the last. Ones not in hand now are left out. `mark` marks each (R1141); the
    /// step reads `HAND_WATCH_KEY`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand_watch: Option<Vec<String>>,
    /// R1181000 (Meditative+ #4): "in N turns": `at.player`'s Nth own turn from now (extra turns count,
    /// R846), skipping this one as `next` does; R241 keeps an end-of-turn one made on the other's turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<i32>,
    /// R1181000, R169: with `turns`, the controller's countdown badge caption, in both views.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// §6.2's "start of your next turn" and "end of turn" (#39, #50, #78). `owner` runs it and orders it by R68's
/// `seq`. It never fizzles: the card may leave in the same list (#39) and the entry stays (R76, R86).
pub fn delay(args: DelayArgs) -> Effect {
    Effect::new("delay", move |ctx| {
        // R174, R76: aimed at the target's stay; one already gone (#52, #22) fizzles it, not its id's next
        // card (R78, R83).
        if let Some(watch) = &args.watch
            && !stands_since_script_began(ctx, watch)
        {
            return;
        }
        // R241: "End of turn" is the controller's end of this turn (§6.2, #39, #78): one made on the other's
        // turn (R70; R155) is not scheduled.
        if args.next != Some(true) && args.turns.is_none() && ends_other_players_turn(ctx, &args.at) {
            return;
        }
        let hand_watch: Option<Vec<String>> = args.hand_watch.as_ref().map(|ids| {
            ids.iter()
                .filter(|id| find_instance(ctx.state, id).is_some_and(|card| card.zone.z() == ZoneName::Hand))
                .cloned()
                .collect()
        });
        if hand_watch.as_ref().is_some_and(Vec::is_empty) {
            return;
        }
        let resume = delayed_resume(
            ctx,
            &args.step,
            args.data.clone().unwrap_or_default(),
            args.hook.as_deref().unwrap_or(DELAYED_HOOK),
        );
        let at = DelayedAt {
            phase: args.at.phase,
            player: delay_player(ctx, &args.at),
        };
        // R1181000: due at this many of `at.player`'s turns started.
        let due_own_turn = args
            .turns
            .map(|turns| ctx.sink.state.players[at.player].turns_started + turns);
        let not_before = if args.next == Some(true) {
            Some(next_turn_mark(ctx))
        } else {
            None
        };
        let controller = ctx.controller;
        let entry = schedule_delayed(ctx, controller, at, resume, args.watch.clone(), not_before);
        let mut countdown = false;
        if let Some(stored) = ctx.state.delayed.iter_mut().find(|due| due.id == entry.id) {
            if let Some(ids) = &hand_watch {
                stored.hand_watch = Some(ids.clone());
            }
            stored.due_own_turn = due_own_turn;
            stored.label = due_own_turn.and(args.label.clone());
            countdown = crate::modifiers::has_countdown(stored);
        }
        // R1181000, R169: a countdown badge while it waits.
        if countdown {
            ctx.events.push(GameEvent::ModifierChanged {
                player: controller,
                modifier_id: entry.id.clone(),
                added: true,
            });
        }
        // R437: the watched card wears the mark; R1141: each watched hand card too.
        if let Some(mark) = &args.mark {
            match &hand_watch {
                Some(ids) => sync_marks(ctx, &entry.id, mark, ids),
                None => mark_delayed(ctx, &entry, mark),
            }
        }
    })
}

/// R1140: a due entry's `Resume`, with a hand watch's cards under `HAND_WATCH_KEY`.
pub fn due_resume(entry: &DelayedEffect) -> Resume {
    let mut resume = entry.resume.clone();
    if let Some(ids) = &entry.hand_watch {
        resume
            .data
            .insert(HAND_WATCH_KEY.to_string(), Value::from(ids.clone()));
    }
    resume
}

/// This script's step as a delayed run. R127: re-enters as what is left of its card, minus a Death snapshot
/// (R89), run marks (`RUN_MARKS_KEY`; see `watch`, R174) and random choices (R1855001).
pub(crate) fn delayed_resume(
    ctx: &EffectContext<'_>,
    step: &str,
    data: IndexMap<String, Value>,
    hook: &str,
) -> Resume {
    let mut built = resume_self(ctx, step, data);
    built.data.shift_remove(SELF_KEY);
    built.data.shift_remove(RUN_MARKS_KEY);
    built.data.shift_remove(RANDOM_CHOICES_KEY);
    Resume {
        hook: hook.to_string(),
        ..built
    }
}

/// R458: the first turn a "next turn" clause may run on.
fn next_turn_mark(ctx: &EffectContext<'_>) -> i32 {
    ctx.sink.state.turn + 1
}

/// R241: the controller's end-of-turn clause made on another's turn, or setup's (`active` is p1, §2.1).
fn ends_other_players_turn(ctx: &EffectContext<'_>, at: &DelayAt) -> bool {
    // R350: "this turn" is whoever's runs; none is missed.
    let Some(spec) = at.player.spec() else {
        return false;
    };
    at.phase == Phase::End
        && player_of(ctx, spec) == ctx.controller
        && !is_turn_of(ctx.sink.state, ctx.controller)
}

// Verbs: activate and turn (B5 E27 delayed kinds, E28 rest of the game).

/// B5 E27: hooks the engine resolves itself (`run_engine_delayed`); others re-enter their card's step (R126).
pub const DELAYED_DESTROY_HOOK: &str = "@delayedDestroy";
pub const DELAYED_DISCARD_HAND_HOOK: &str = "@delayedDiscardHand";
/// R963, MD-C4 (Meditative #39.5): an Allure steal's hook.
pub const DELAYED_ALLURE_HOOK: &str = "@delayedAllure";
/// R963: an Allured Unit's mark (R437).
pub const ALLURE_MARK: &str = "allure";
pub const ALLURE_MARK_COLOR: &str = "pink";
/// R1850001 (Stinkyscape #110): a delayed Make Radiant's hook.
pub const DELAYED_RADIANT_HOOK: &str = "@delayedRadiant";
/// R1850001: a Duo'd or Squad'd permanent's mark (R437).
pub const DUO_MARK: &str = "duo";
pub const DUO_MARK_COLOR: &str = "gold";
/// R2321001: an end-of-turn destroy's mark (R437; TG #15's Rush Tokens, R2198002).
pub const END_OF_TURN_MARK: &str = "endOfTurn";
/// R2321001: its color, a fuse's ember.
pub const END_OF_TURN_MARK_COLOR: &str = "orange";
/// R3550006 (Stinkyscape+ #94): a kill deadline's hook.
pub const DELAYED_KILL_DEADLINE_HOOK: &str = "@delayedKillDeadline";
/// R3550006: a kill deadline's mark (R437).
pub const DEADLINE_MARK: &str = "deadline";
/// R3550006: its color, a final warning's.
pub const DEADLINE_MARK_COLOR: &str = "crimson";

/// An engine delayed effect's def id and face, `ctx.def_id` first (B5 E14, R546).
fn maker_of(ctx: &EffectContext<'_>) -> (String, bool) {
    let def_id = ctx
        .def_id
        .clone()
        .or_else(|| ctx.self_.as_ref().map(|card| card.def_id.clone()))
        .unwrap_or_default();
    (def_id, ctx.radiant)
}

/// `destroyAtNextTurnStart`'s argument: a unit, or a scope read on resolving. No card uses `Scope` since
/// R8148000 (Classic #20's Radiant face now dooms each Unit there at activation, as `Target`); it stays for the
/// replays of the versions before, and for the engine's own tests (R767000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum DestroyAtNextTurnStartArgs {
    Scope {
        scope: BoardScope,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mark: Option<CardMark>,
    },
    Target {
        target: TargetSpec,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mark: Option<CardMark>,
    },
}

/// B5 E27, R458, R174 (Classic #20): destroy `target`'s unit at its controller's next turn start (§6.3;
/// Indestructible ignores it, R46; R59), watching its stay (R76, R83). A kept `scope` reads on resolving;
/// R750: its Units wear `mark` (`refresh_scope_marks`).
pub fn destroy_at_next_turn_start(args: DestroyAtNextTurnStartArgs) -> Effect {
    Effect::new("destroyAtNextTurnStart", move |ctx| {
        let (def_id, radiant) = maker_of(ctx);
        let controller = ctx.controller;
        let at = DelayedAt {
            phase: Phase::Start,
            player: controller,
        };
        match &args {
            DestroyAtNextTurnStartArgs::Scope { scope, mark } => {
                let mut data: IndexMap<String, Value> = IndexMap::new();
                data.insert(
                    "scope".to_string(),
                    serde_json::to_value(scope).expect("a board scope is JSON"),
                );
                if let Some(mark) = mark {
                    data.insert(
                        "mark".to_string(),
                        serde_json::to_value(mark).expect("a card mark is JSON"),
                    );
                }
                let resume = Resume {
                    def_id,
                    hook: DELAYED_DESTROY_HOOK.to_string(),
                    step: "scope".to_string(),
                    radiant,
                    instance_id: None,
                    data,
                };
                schedule_delayed(ctx, controller, at, resume, None, None);
            }
            DestroyAtNextTurnStartArgs::Target { target, mark } => {
                let Some(unit) = instance_of(ctx, target) else {
                    return;
                };
                if unit.zone.z() != ZoneName::Field {
                    return;
                }
                let mut data: IndexMap<String, Value> = IndexMap::new();
                data.insert("instanceId".to_string(), Value::String(unit.id.clone()));
                let resume = Resume {
                    def_id,
                    hook: DELAYED_DESTROY_HOOK.to_string(),
                    step: "unit".to_string(),
                    radiant,
                    instance_id: None,
                    data,
                };
                let entry = schedule_delayed(ctx, controller, at, resume, Some(unit.id.clone()), None);
                // R437: the watched unit wears the mark (Classic #20's red aura).
                if let Some(mark) = mark {
                    mark_delayed(ctx, &entry, mark);
                }
            }
        }
    })
}

/// `kill_deadline`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct KillDeadlineArgs {
    pub target: TargetSpec,
    /// Radiant: this many The Coins to the owner's hand if it fails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coins_on_fail: Option<i32>,
    /// R3557006: "They have N turns": the end of the controller's Nth turn. Absent or below 1: the next.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<i32>,
}

/// R3550006 (Stinkyscape+ #94): destroy `target`'s Unit at its controller's next turn end unless it kills
/// first (`meet_kill_deadlines`; credited kills count, R42, R412). A destroy (§6.3; Indestructible ignores
/// it, R46) watching its stay (R76, R83) with the `deadline` mark (R437); gone, it fails nothing (R174).
pub fn kill_deadline(args: KillDeadlineArgs) -> Effect {
    Effect::new("killDeadline", move |ctx| {
        let (def_id, radiant) = maker_of(ctx);
        let Some(unit) = instance_of(ctx, &args.target) else {
            return;
        };
        if unit.zone.z() != ZoneName::Field {
            return;
        }
        // R458: "next turn" waits past the turn it is made on.
        let at = DelayedAt {
            phase: Phase::End,
            player: unit.controller,
        };
        let mut data: IndexMap<String, Value> = IndexMap::new();
        data.insert("instanceId".to_string(), Value::String(unit.id.clone()));
        if let Some(coins) = args.coins_on_fail {
            data.insert("coins".to_string(), Value::from(coins));
        }
        let resume = Resume {
            def_id,
            hook: DELAYED_KILL_DEADLINE_HOOK.to_string(),
            step: "unit".to_string(),
            radiant,
            instance_id: None,
            data,
        };
        let owner = ctx.controller;
        // R3557006: each turn past the first is one more round of both players' turns.
        let not_before = next_turn_mark(ctx) + 2 * (args.turns.unwrap_or(1).max(1) - 1);
        let entry = schedule_delayed(ctx, owner, at, resume, Some(unit.id.clone()), Some(not_before));
        mark_delayed(
            ctx,
            &entry,
            &CardMark {
                mark: DEADLINE_MARK.to_string(),
                color: DEADLINE_MARK_COLOR.to_string(),
            },
        );
    })
}

/// R3550006: a kill credited to `killer_id` (R42, R412) drops its deadlines; the sweep takes their marks.
pub fn meet_kill_deadlines(state: &mut GameState, killer_id: &str) {
    state.delayed.retain(|entry| {
        !(entry.resume.hook == DELAYED_KILL_DEADLINE_HOOK && entry.watch.as_deref() == Some(killer_id))
    });
}

/// R963, MD-C4 (Meditative #39.5): "Allure every enemy Unit" (pile tops, R446, R13), one entry each (R174,
/// R437, R76); a Spell's skips the Immune to Spells (R4453000).
pub fn allure_enemy_units() -> Effect {
    Effect::new("allureEnemyUnits", move |ctx| {
        let owner = ctx.controller;
        for unit in allure_candidates(ctx, owner) {
            schedule_allure(ctx, owner, &unit.id);
        }
    })
}

/// R963: what `owner`'s Allure may mark: pile tops by lane, then backrow Units (R1081000); never Dormant
/// (R1839000), nor, for a Spell's, Immune to Spells (S #150, R4453000).
fn allure_candidates(ctx: &EffectContext<'_>, owner: PlayerId) -> Vec<CardInstance> {
    let state: &GameState = &*ctx.state;
    let mut units: Vec<CardInstance> = slots_of(opponent_of(owner), Row::Units)
        .into_iter()
        .filter_map(|slot| card_at(state, slot).cloned())
        .collect();
    units.extend(standing_units_of(state, opponent_of(owner)).into_iter().cloned());
    units.retain(|unit| !crate::restrictions::unaffected_by(ctx, unit));
    units
}

/// R963: one Allure: steal `unit_id` at `owner`'s next turn start (R174, R437), outliving the Allurer (R76).
fn schedule_allure(ctx: &mut EffectContext<'_>, owner: PlayerId, unit_id: &str) {
    let (def_id, radiant) = maker_of(ctx);
    let at = DelayedAt {
        phase: Phase::Start,
        player: owner,
    };
    let mark = CardMark {
        mark: ALLURE_MARK.to_string(),
        color: ALLURE_MARK_COLOR.to_string(),
    };
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert("instanceId".to_string(), Value::String(unit_id.to_string()));
    let resume = Resume {
        def_id,
        hook: DELAYED_ALLURE_HOOK.to_string(),
        step: "unit".to_string(),
        radiant,
        instance_id: None,
        data,
    };
    let entry = schedule_delayed(ctx, owner, at, resume, Some(unit_id.to_string()), None);
    mark_delayed(ctx, &entry, &mark);
}

/// R8190007: `owner`'s Allure of `unit_id`, if `allure_enemy_units` would mark it now.
pub fn allure_arriving(ctx: &mut EffectContext<'_>, owner: PlayerId, unit_id: &str) {
    if allure_candidates(ctx, owner)
        .iter()
        .any(|unit| unit.id == unit_id)
    {
        schedule_allure(ctx, owner, unit_id);
    }
}

/// `allureUnit`'s argument: a Unit by id, or a random enemy.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AllureUnitArgs {
    /// The enemy Unit; one `allure_enemy_units` would not mark is not Allured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    /// No `instanceId`: a random one by match rng (none: no draw, R129).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random_enemy: Option<bool>,
}

/// R5238008: Allure one Unit (named or random) as `allure_enemy_units` does (R963), its controller the
/// Allurer (a granted hook's holder's controller).
pub fn allure_unit(args: AllureUnitArgs) -> Effect {
    Effect::new("allureUnit", move |ctx| {
        let owner = ctx.controller;
        let candidates = allure_candidates(ctx, owner);
        let unit: Option<String> = match (&args.instance_id, args.random_enemy) {
            (Some(id), _) => candidates
                .iter()
                .find(|unit| unit.id == *id)
                .map(|unit| unit.id.clone()),
            (None, Some(true)) => ctx.rng.pick(&candidates).map(|unit| unit.id.clone()),
            (None, _) => None,
        };
        if let Some(unit) = unit {
            schedule_allure(ctx, owner, &unit);
        }
    })
}

/// R5865600 (VG #16): the running card Allured by its controller's opponent.
pub fn allured_by_enemy() -> Effect {
    Effect::new("alluredByEnemy", move |ctx| {
        let Some(me) = ctx.self_.as_ref().map(|card| card.id.clone()) else {
            return;
        };
        let allurer = opponent_of(ctx.controller);
        if allure_candidates(ctx, allurer).iter().any(|unit| unit.id == me) {
            schedule_allure(ctx, allurer, &me);
        }
    })
}

/// R5238009: the `data` key of who placed a `watch_deaths`, as the step runs as the dead card's controller
/// (R1882004).
pub const DEATH_WATCH_HOLDER_KEY: &str = "holder";
/// R5238009: a watch placed with this `data` key gets the dead card's definition id under it.
pub const DEATH_WATCH_DEF_KEY: &str = "defId";

/// `watchDeaths`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WatchDeathsArgs {
    /// The tag a dead card must print.
    pub tag: crate::wire::Tag,
    pub step: String,
    /// Its holder's badge (R169).
    pub label: String,
    /// The step's `Script` key; `RESUME_HOOK` by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<IndexMap<String, Value>>,
}

/// R5238009: "for the rest of the game, after a <tag> card dies, …": a lasting `ModifierKind::DeathWatch`
/// (R1882004) queuing `step` (under `hook`) after each `destroyed` card printing `tag`, either side's, once
/// its check has run (its Death first). Runs as the dead card's controller with `instanceId`, `watcher`,
/// `DEATH_WATCH_HOLDER_KEY` and, asked for, `DEATH_WATCH_DEF_KEY`; no `self` (R127). Several stack.
pub fn watch_deaths(args: WatchDeathsArgs) -> Effect {
    Effect::new("watchDeaths", move |ctx| {
        let player = ctx.controller;
        let mut data = args.data.clone().unwrap_or_default();
        data.insert(
            DEATH_WATCH_HOLDER_KEY.to_string(),
            Value::String(player.as_str().to_string()),
        );
        let mut resume = delayed_resume(ctx, &args.step, data, args.hook.as_deref().unwrap_or(RESUME_HOOK));
        resume.instance_id = None;
        crate::modifiers::add_death_watch(ctx, player, args.tag, resume, &args.label);
    })
}

/// R1876002 (Stinkyscape #37): "Remove every Allure on the field": waiting Allures on field cards are
/// forgotten, marks going at the next sweep (R437); one on a hand card (R1140) stays.
pub fn remove_allures() -> Effect {
    Effect::new("removeAllures", move |ctx| {
        let state = &*ctx.state;
        let withdrawn: Vec<String> = state
            .marks
            .iter()
            .flatten()
            .filter(|record| {
                record.mark == ALLURE_MARK
                    && find_instance(state, &record.instance_id)
                        .is_some_and(|card| card.zone.z() == ZoneName::Field)
            })
            .map(|record| record.delayed_id.clone())
            .collect();
        if withdrawn.is_empty() {
            return;
        }
        ctx.state.delayed.retain(|entry| !withdrawn.contains(&entry.id));
    })
}

/// `duoRadiant`'s argument (default the first chosen).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DuoRadiantArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
}

/// R1850001: make a permanent Radiant at `owner`'s next turn start, watching its stay (R174), public `duo`
/// mark (R437). Face-up Radiant is skipped; face-down is marked whatever its face, hidden from the other seat
/// (R177).
fn schedule_radiant(ctx: &mut EffectContext<'_>, card: &CardInstance) {
    if card.radiant && !crate::preview::is_face_down(ctx.state, card) {
        return;
    }
    let (def_id, radiant) = maker_of(ctx);
    let owner = ctx.controller;
    let at = DelayedAt {
        phase: Phase::Start,
        player: owner,
    };
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert("instanceId".to_string(), Value::String(card.id.clone()));
    let resume = Resume {
        def_id,
        hook: DELAYED_RADIANT_HOOK.to_string(),
        step: "permanent".to_string(),
        radiant,
        instance_id: None,
        data,
    };
    let entry = schedule_delayed(ctx, owner, at, resume, Some(card.id.clone()), None);
    let mark = CardMark {
        mark: DUO_MARK.to_string(),
        color: DUO_MARK_COLOR.to_string(),
    };
    mark_delayed(ctx, &entry, &mark);
}

/// R1850001 (Stinkyscape #110): `schedule_radiant` for `target` on the field, either side, even after its
/// maker left (R76).
pub fn duo_radiant(args: DuoRadiantArgs) -> Effect {
    Effect::new("duoRadiant", move |ctx| {
        let Some(card) = instance_by_id_or_spec(ctx, None, args.target.as_ref()) else {
            return;
        };
        if !crate::zones::acts_on_field(ctx.state, &card) {
            return;
        }
        schedule_radiant(ctx, &card);
    })
}

/// R1850001 (#110 Radiant): `schedule_radiant` for each of the controller's non-Dormant field permanents.
pub fn squad_radiant() -> Effect {
    Effect::new("squadRadiant", move |ctx| {
        let owner = ctx.controller;
        let cards: Vec<CardInstance> = slots_of(owner, Row::Units)
            .into_iter()
            .chain(slots_of(owner, Row::Backrow))
            .filter_map(|slot| card_at(ctx.state, slot).cloned())
            .filter(|card| !crate::slumber::is_slumbering(card))
            .collect();
        for card in cards {
            schedule_radiant(ctx, &card);
        }
    })
}

/// `discardHandAtTurnEnd`'s `turn`: this turn's end or the controller's next.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum DiscardHandTurn {
    This,
    Next,
}

impl DiscardHandTurn {
    /// The literal, the stored continuation's step.
    fn as_str(self) -> &'static str {
        match self {
            DiscardHandTurn::This => "this",
            DiscardHandTurn::Next => "next",
        }
    }
}

/// R3134000: the `Resume.data` key of a delayed discard's count; absent (older entries), the whole hand.
pub const DISCARD_COUNT_KEY: &str = "count";

/// `discardHandAtTurnEnd`'s argument.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscardHandAtTurnEndArgs {
    pub turn: DiscardHandTurn,
    /// R3134000: this many random cards (R682), all if fewer (Classic #37). Absent: the whole hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
}

/// B5 E27, R458, R3134000 (Classic #37): the controller discards their hand (or `count` random cards) at the
/// end of `this` turn, whoever's (R350), or their `next` (Radiant): a discard (§6.3), seen card by card.
pub fn discard_hand_at_turn_end(args: DiscardHandAtTurnEndArgs) -> Effect {
    Effect::new("discardHandAtTurnEnd", move |ctx| {
        let (def_id, radiant) = maker_of(ctx);
        let mut data = IndexMap::new();
        if let Some(count) = args.count {
            data.insert(DISCARD_COUNT_KEY.to_string(), Value::from(count));
        }
        let resume = Resume {
            def_id,
            hook: DELAYED_DISCARD_HAND_HOOK.to_string(),
            step: args.turn.as_str().to_string(),
            radiant,
            instance_id: None,
            data,
        };
        let controller = ctx.controller;
        if args.turn == DiscardHandTurn::This {
            let at = DelayedAt {
                phase: Phase::End,
                player: ctx.sink.state.active,
            };
            schedule_delayed(ctx, controller, at, resume, None, None);
            return;
        }
        let at = DelayedAt {
            phase: Phase::End,
            player: controller,
        };
        let not_before = next_turn_mark(ctx);
        schedule_delayed(ctx, controller, at, resume, None, Some(not_before));
    })
}

fn scope_in(data: &IndexMap<String, Value>) -> Option<BoardScope> {
    match data.get("scope") {
        Some(raw @ Value::Object(_)) => serde_json::from_value::<BoardScope>(raw.clone()).ok(),
        _ => None,
    }
}

/// R750: a scoped delayed destroy's mark, if any.
fn mark_in(data: &IndexMap<String, Value>) -> Option<CardMark> {
    let Some(Value::Object(raw)) = data.get("mark") else {
        return None;
    };
    match (raw.get("mark"), raw.get("color")) {
        (Some(Value::String(mark)), Some(Value::String(color))) => Some(CardMark {
            mark: mark.clone(),
            color: color.clone(),
        }),
        _ => None,
    }
}

/// R750, R437: each waiting marked scoped destroy marks its scope's Units now, as `run_engine_delayed` reads
/// them; before `marks::sweep_marks` (`triggers::collect_events`).
pub fn refresh_scope_marks(sink: &mut EngineSink<'_>) {
    // Read first: neither the context nor `sync_marks` touches `state.delayed`.
    let waiting: Vec<(String, PlayerId, BoardScope, CardMark)> = sink
        .state
        .delayed
        .iter()
        .filter(|entry| entry.resume.hook == DELAYED_DESTROY_HOOK)
        .filter_map(|entry| {
            let scope = scope_in(&entry.resume.data)?;
            let mark = mark_in(&entry.resume.data)?;
            Some((entry.id.clone(), entry.owner, scope, mark))
        })
        .collect();
    for (id, owner, scope, mark) in waiting {
        let ids: Vec<String> = {
            let ctx = make_context(
                sink,
                None,
                HookOptions {
                    controller: Some(owner),
                    ..HookOptions::default()
                },
            );
            // MD-B1, R940: harmful — an immune card in a tribal scope is skipped.
            cards_in_scope_aimed(&ctx, &scope, crate::wire::TargetAim::Harm)
                .iter()
                .map(|card| card.id.clone())
                .collect()
        };
        sync_marks(sink, &id, &mark, &ids);
    }
}

/// Run an engine delayed kind as its owner; false for a card's step, re-entered by the caller (R126).
pub fn run_engine_delayed(sink: &mut EngineSink<'_>, effect: &DelayedEffect) -> bool {
    let mut ctx = make_context(
        sink,
        None,
        HookOptions {
            controller: Some(effect.owner),
            ..HookOptions::default()
        },
    );
    let data = &effect.resume.data;
    match effect.resume.hook.as_str() {
        DELAYED_DESTROY_HOOK => {
            if let Some(scope) = scope_in(data) {
                (destroy_all(scope).apply)(&mut ctx);
            } else if let Some(instance_id) = data.get("instanceId").and_then(Value::as_str) {
                let target = TargetSpec::Instance {
                    instance_id: instance_id.to_string(),
                };
                (destroy(DestroyArgs { target }).apply)(&mut ctx);
            }
            true
        }
        DELAYED_DISCARD_HAND_HOOK => {
            // R3134000: a count goes through `discard_random`, every "discard N"'s path (R682); none, the
            // whole hand.
            let discard = match data.get(DISCARD_COUNT_KEY).and_then(Value::as_i64) {
                Some(count) => discard_random(DiscardRandomArgs {
                    count: Some(crate::capped_i32(count)),
                    player: Some(PlayerSpec::SelfSide),
                    lucky_prefers: None,
                }),
                None => discard_hand(DiscardHandArgs {
                    player: Some(PlayerSpec::SelfSide),
                }),
            };
            (discard.apply)(&mut ctx);
            true
        }
        DELAYED_RADIANT_HOOK => {
            if let Some(instance_id) = data.get("instanceId").and_then(Value::as_str) {
                let target = RadiantTarget {
                    instance_id: Some(instance_id.to_string()),
                    target: None,
                };
                (set_radiant(target).apply)(&mut ctx);
            }
            true
        }
        DELAYED_ALLURE_HOOK => {
            if let Some(instance_id) = data.get("instanceId").and_then(Value::as_str) {
                let target = StealTarget {
                    instance_id: Some(instance_id.to_string()),
                    ..StealTarget::default()
                };
                (steal(target).apply)(&mut ctx);
            }
            true
        }
        // R5238013: an `untilEndOfTurn` hand swap's return.
        crate::effects::swap::DELAYED_SWAP_BACK_HOOK => {
            crate::effects::swap::swap_back(&mut ctx, effect);
            true
        }
        DELAYED_KILL_DEADLINE_HOOK => {
            if let Some(instance_id) = data.get("instanceId").and_then(Value::as_str) {
                let target = TargetSpec::Instance {
                    instance_id: instance_id.to_string(),
                };
                (destroy(DestroyArgs { target }).apply)(&mut ctx);
            }
            // Radiant: one The Coin per coin.
            let coins = data.get("coins").and_then(Value::as_i64).unwrap_or(0).max(0);
            for _ in 0..coins {
                (add_to_hand(AddToHandArgs {
                    def_id: Some(COIN_DEF_ID.into()),
                    ..Default::default()
                })
                .apply)(&mut ctx);
            }
            true
        }
        _ => false,
    }
}

/// `forRestOfGame`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ForRestOfGameArgs {
    pub step: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<IndexMap<String, Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// R1861002: at each of your turn ends instead (Stinkyscape #39).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_end: Option<bool>,
}

/// B5 E28, R458 (Classic+ #52): "For the rest of the game: at the start of your turn, …": `step` at each of
/// `player`'s turn starts from the next (R62's delayed stage, creation order); with `atEnd` (R1861002) at
/// each end, this one's too if early enough. No `self` (R127); `label`: badge (R169).
pub fn for_rest_of_game(args: ForRestOfGameArgs) -> Effect {
    Effect::new("forRestOfGame", move |ctx| {
        let mut resume = delayed_resume(
            ctx,
            &args.step,
            args.data.clone().unwrap_or_default(),
            args.hook.as_deref().unwrap_or(DELAYED_HOOK),
        );
        resume.instance_id = None;
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        add_start_of_turn_effect(ctx, player, resume, &args.label, args.at_end == Some(true));
    })
}

/// `watchLaneThisTurn`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WatchLaneArgs {
    pub lane: i32,
    pub step: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<IndexMap<String, Value>>,
}

/// MD-B22, R946 (Meditative #98 Radiant): a `thisTurn` watcher re-entering `step` (under `hook`, default
/// `RESUME_HOOK`) after a play or summon puts a controller's card in `lane`.
pub fn watch_lane_this_turn(args: WatchLaneArgs) -> Effect {
    Effect::new("watchLaneThisTurn", move |ctx| {
        let mut resume = delayed_resume(
            ctx,
            &args.step,
            args.data.clone().unwrap_or_default(),
            args.hook.as_deref().unwrap_or(RESUME_HOOK),
        );
        resume.instance_id = None;
        let player = ctx.controller;
        add_lane_watch(ctx, player, args.lane, resume, &args.label);
    })
}

/// `watchSummons`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WatchSummonsArgs {
    pub step: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<IndexMap<String, Value>>,
    /// Units only (FvH #4); absent, every card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units_only: Option<bool>,
}

/// R5237000 (FvH #4): "for the rest of the game, whenever you summon a Unit": `watch_lane_this_turn`'s
/// watcher, `never` expiring and in every lane, after each controller's card entering a zone (Units only with
/// `unitsOnly`); data `instanceId`, `watcher`. No `self` (R127); `label`: badge (R169).
pub fn watch_summons(args: WatchSummonsArgs) -> Effect {
    Effect::new("watchSummons", move |ctx| {
        let mut resume = delayed_resume(
            ctx,
            &args.step,
            args.data.clone().unwrap_or_default(),
            args.hook.as_deref().unwrap_or(RESUME_HOOK),
        );
        resume.instance_id = None;
        let player = ctx.controller;
        crate::modifiers::add_summon_watch(
            ctx,
            player,
            resume,
            &args.label,
            args.units_only.filter(|only| *only),
        );
    })
}

/// `watchDisenchants`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WatchDisenchantsArgs {
    pub step: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<IndexMap<String, Value>>,
}

/// R7783003: re-enters `step` after each of the controller's Disenchants.
pub fn watch_disenchants(args: WatchDisenchantsArgs) -> Effect {
    Effect::new("watchDisenchants", move |ctx| {
        let mut resume = delayed_resume(
            ctx,
            &args.step,
            args.data.clone().unwrap_or_default(),
            RESUME_HOOK,
        );
        resume.instance_id = None;
        let player = ctx.controller;
        crate::modifiers::add_disenchant_watch(ctx, player, resume, &args.label);
    })
}

/// `watchFirstPlays`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WatchFirstPlaysArgs {
    pub def_ids: Vec<String>,
    pub step: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<IndexMap<String, Value>>,
}

/// R1863000 (Stinkyscape #44): "the first time you play each …": a `never` watcher after the controller's
/// first resolved play (casts too, R70) of each of `def_ids`, `defId` in the data.
pub fn watch_first_plays(args: WatchFirstPlaysArgs) -> Effect {
    Effect::new("watchFirstPlays", move |ctx| {
        let mut resume = delayed_resume(
            ctx,
            &args.step,
            args.data.clone().unwrap_or_default(),
            args.hook.as_deref().unwrap_or(RESUME_HOOK),
        );
        resume.instance_id = None;
        let player = ctx.controller;
        add_play_watch(ctx, player, args.def_ids.clone(), resume, &args.label);
    })
}

pub const CHAOS_CRIT_WATCH_HOOK: &str = "@chaosCritWatch";

pub fn crit_watch_step() -> crate::script::Hook {
    crate::script::hook(|_ctx| vec![crate::subsystems::cast_random_call_to_chaos()])
}

/// `watchCrits`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WatchCritsArgs {
    pub step: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<IndexMap<String, Value>>,
}

/// R7782009: a `never` crit watcher re-entering `step`, `sourceId` in its data.
pub fn watch_crits(args: WatchCritsArgs) -> Effect {
    Effect::new("watchCrits", move |ctx| {
        let mut resume = delayed_resume(
            ctx,
            &args.step,
            args.data.clone().unwrap_or_default(),
            args.hook.as_deref().unwrap_or(RESUME_HOOK),
        );
        resume.instance_id = None;
        let player = ctx.controller;
        crate::modifiers::add_crit_watch(ctx, player, resume, &args.label);
    })
}
