//! Forced attack, Cancel an attack and the AI turn as card-script verbs (SPEC §6.3's "Forced attack" and
//! "Cancel an attack" rows, §4.2, §4.5, §10.7's AI bullet, R44, R53, R84).
//!
//! A hook has no `EngineSink` (CLAUDE.md rules 4 and 5), so each verb is a thin wrapper over the sink-taking
//! `crate::combat` and `play_out_turn`, redoing nothing of R53 or §10.7. Card-facing names keep the "d"
//! (`forced_attacks_on`, not `force_attacks_on`) so a card file cannot import the sink one.

use indexmap::IndexSet;
use serde::{Deserialize, Serialize};

use super::destroy::{DestroyArgs, destroy};
use super::targets::{PlayerSpec, TargetSpec, instance_of, player_of, resolve_target};
use crate::combat::{
    AttackAmong, AttackTarget, force_attack, force_attack_own_hero, force_attacks_on, force_attacks_random,
    is_enemy_of,
};
use crate::damage::DamageTarget;
use crate::prompts::summoned_so_far;
use crate::restrictions::attack_restriction;
use crate::script::{Effect, EffectContext};
use crate::state::CardInstance;
use crate::state_check::state_check;
use crate::stays::exit_mark;
use crate::subsystems::ai_policy::play_out_turn;
use crate::triggers::{SETTLE_PASS_CAP, SettleSink, dispatch_pending, run_queued_trigger};
use crate::wire::{GameEvent, RedirectWhat, ZoneName, opponent_of};
use crate::work::paused;
use crate::zones::{active_units_of, is_carried};

/// Which side's units are compelled; "any" is both, active side first (R68).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum ForcedSide {
    #[serde(rename = "self")]
    SelfSide,
    Enemy,
    Any,
}

impl ForcedSide {
    /// This side's `PlayerSpec`; `None` for "any".
    fn player_spec(self) -> Option<PlayerSpec> {
        match self {
            ForcedSide::SelfSide => Some(PlayerSpec::SelfSide),
            ForcedSide::Enemy => Some(PlayerSpec::Enemy),
            ForcedSide::Any => None,
        }
    }
}

/// Units a forced attack may name, in §4.2's lane order; a Stack's top only, as one under it is dormant
/// (§3.2,
/// R13).
fn attackers_of(ctx: &EffectContext<'_>, side: ForcedSide) -> Vec<CardInstance> {
    if let Some(spec) = side.player_spec() {
        return active_units_of(ctx.state, player_of(ctx, spec))
            .into_iter()
            .cloned()
            .collect();
    }
    let first = ctx.state.active;
    let mut out: Vec<CardInstance> = active_units_of(ctx.state, first).into_iter().cloned().collect();
    out.extend(
        active_units_of(ctx.state, opponent_of(first))
            .into_iter()
            .cloned(),
    );
    out
}

/// `forced_attacks_on`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ForcedAttacksOnArgs {
    pub target: TargetSpec,
    pub attackers: ForcedSide,
}

/// §6.3 Forced attack (#9): the side's active units attack in lane order; `force_attacks_on` is all of R53.
/// No
/// target: it fizzles.
pub fn forced_attacks_on(args: ForcedAttacksOnArgs) -> Effect {
    Effect::new("forcedAttacksOn", move |ctx| {
        let Some(target) = resolve_target(ctx, &args.target) else {
            return;
        };
        let attackers = attackers_of(ctx, args.attackers);
        force_attacks_on(ctx, &attackers, &target, None);
    })
}

/// Which attackers #60 compels: a side, narrowed by definition and freshness.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ForcedAttackerFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<ForcedSide>,
    /// §7's token id: "they" are the Rush Tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_id: Option<String>,
    /// R9157005: never the running card itself. Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub others: Option<bool>,
    /// Only the tokens THIS list just summoned (`freshly_summoned`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summoned_this_script: Option<bool>,
    /// R1849007 (Stinkyscape #23): one random named unit able to attack the target. Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random: Option<bool>,
}

/// #60's "they": the tokens this list summoned, read from its `summoned` events (replay-stable) since
/// `ctx.events_from` (R136).
fn freshly_summoned(ctx: &EffectContext<'_>) -> IndexSet<String> {
    // Resumed after a prompt: the head's summons come from the continuation (R113).
    summoned_so_far(ctx).into_iter().collect()
}

/// #60's target: the instance id its trigger read (R42-style).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum ForcedTarget {
    Instance { instance_id: String },
    Spec { spec: TargetSpec },
}

fn target_of(ctx: &EffectContext<'_>, target: &ForcedTarget) -> Option<AttackTarget> {
    match target {
        // R174: the stay as the run began; a unit removed since is gone, Reborn or not.
        ForcedTarget::Instance { instance_id } => resolve_target(
            ctx,
            &TargetSpec::Instance {
                instance_id: instance_id.clone(),
            },
        ),
        ForcedTarget::Spec { spec } => resolve_target(ctx, spec),
    }
}

/// `forced_attacks`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ForcedAttacksArgs {
    pub attackers: ForcedAttackerFilter,
    pub target: ForcedTarget,
}

/// §6.3 Forced attack with a filtered attacker list (#60); `force_attacks_on` is all of R53. A dead target:
/// nothing attacks.
pub fn forced_attacks(args: ForcedAttacksArgs) -> Effect {
    Effect::new("forcedAttacks", move |ctx| {
        let Some(target) = target_of(ctx, &args.target) else {
            return;
        };

        let fresh = if args.attackers.summoned_this_script == Some(true) {
            Some(freshly_summoned(ctx))
        } else {
            None
        };
        let attackers: Vec<CardInstance> =
            attackers_of(ctx, args.attackers.side.unwrap_or(ForcedSide::SelfSide))
                .into_iter()
                .filter(|unit| {
                    if args.attackers.others == Some(true)
                        && ctx.self_.as_ref().is_some_and(|me| me.id == unit.id)
                    {
                        return false;
                    }
                    if let Some(def_id) = &args.attackers.def_id
                        && !crate::catalog::is_card(&unit.def_id, def_id)
                    {
                        return false;
                    }
                    fresh.as_ref().is_none_or(|fresh| fresh.contains(&unit.id))
                })
                .collect();
        // R1849007: one at random of those able to attack the target (§4.2 step 2); none, no draw.
        let attackers = if args.attackers.random == Some(true) {
            let able: Vec<CardInstance> = attackers
                .into_iter()
                .filter(|unit| {
                    !is_carried(ctx.state, unit)
                        && is_enemy_of(unit, &target)
                        && attack_restriction(ctx.state, unit, &target).is_ok()
                })
                .collect();
            match ctx.sink.rng.pick(&able) {
                Some(unit) => vec![unit.clone()],
                None => return,
            }
        } else {
            attackers
        };

        // R174, R53: the list's stays: its tokens are on them, and a target it removed is gone.
        let since = ctx.exits_from.unwrap_or_else(|| exit_mark(ctx.state));
        force_attacks_on(ctx, &attackers, &target, Some(since));
    })
}

/// `cancel_attack`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CancelAttackArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destroy_attacker: Option<bool>,
}

/// §6.3 Cancel an attack, R44: in §4.2 step 4's window, mark the open `declaredAttack` canceled (step 5
/// skipped) and emit `attackCancelled`; the exertion stays spent. Outside a window, or with no `self` for
/// `byInstanceId`, it fizzles, so a fought combat stays fought. R121: a forced attack opens no window.
///
/// `destroyAttacker` (R283, Radiant #96) destroys the attacker on its declaring stay (R174; an Indestructible
/// one at the next check, R46), only where the cancel happens, so a fused #96 destroys nothing twice (R102).
pub fn cancel_attack(args: CancelAttackArgs) -> Effect {
    Effect::new("cancelAttack", move |ctx| {
        let Some(by_instance_id) = ctx.self_.as_ref().map(|card| card.id.clone()) else {
            return;
        };
        let Some(open) = ctx.state.declared_attack.as_mut() else {
            return;
        };
        if open.cancelled {
            return;
        }

        open.cancelled = true;
        let attacker_id = open.attacker_id.clone();
        let target_id = open.target_id.clone();
        // R5865217: here, as My Pawn's AI turn can take the window over before it closes.
        crate::items::drop_attack_rider(ctx.state, &attacker_id);
        crate::hand_attack::stay_in_hand(ctx.state, &attacker_id);
        ctx.events.push(GameEvent::AttackCancelled {
            attacker_id: attacker_id.clone(),
            target_id,
            by_instance_id,
        });
        if args.destroy_attacker == Some(true) {
            let effect = destroy(DestroyArgs {
                target: TargetSpec::Instance {
                    instance_id: attacker_id,
                },
            });
            (effect.apply)(ctx);
        }
    })
}

/// `redirect_attack`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RedirectAttackArgs {
    /// The instance id the attack re-aims at.
    pub to: String,
    /// MD-D20, R1123: after its check, this player gets a copy of each Unit it destroyed. Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_destroyed: Option<bool>,
}

/// §6.3 Redirect, attack half (MD-D19, R1122): in §4.2 step 4's window, re-aim the open `declaredAttack`
/// (allies allowed, §4.3); fizzles outside one or once canceled. The Spell half is `targeting_point.rs`'s.
pub fn redirect_attack(args: RedirectAttackArgs) -> Effect {
    Effect::new("redirectAttack", move |ctx| {
        redirect_open_attack(ctx, &args.to, args.copy_destroyed);
    })
}

/// `redirect_attack`'s body, shared with summons taking the open attack (R4591005).
pub(crate) fn redirect_open_attack(ctx: &mut EffectContext<'_>, to: &str, copy_destroyed: Option<bool>) {
    let Some(by_instance_id) = ctx.self_.as_ref().map(|card| card.id.clone()) else {
        return;
    };
    let controller = ctx.controller;
    let Some(open) = ctx.state.declared_attack.as_mut() else {
        return;
    };
    if open.cancelled {
        return;
    }

    let from_id = open.target_id.clone();
    open.target_id = to.to_string();
    open.redirected = Some(true);
    if copy_destroyed == Some(true) {
        open.copies_for = Some(controller);
    }
    ctx.events.push(GameEvent::Redirected {
        what: RedirectWhat::Attack,
        from_id,
        to_id: to.to_string(),
        by_instance_id: Some(by_instance_id),
    });
}

/// R9254007: in §4.2 step 4's window, the attacker Transforms into `def_id` once its attack is over, however
/// it ends; the first to ask has it. Outside a window it fizzles.
pub fn attacker_becomes(def_id: &str) -> Effect {
    let def_id = def_id.to_string();
    Effect::new("attackerBecomes", move |ctx| {
        if let Some(open) = ctx.state.declared_attack.as_mut() {
            open.becomes.get_or_insert_with(|| def_id.clone());
        }
    })
}

/// `ai_plays_out_turn`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AiPlaysOutTurnArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settle_first: Option<bool>,
}

/// R44, R84 (#96): sets `ai_turn`, R44's lockout (cleared at turn end, R152), and hands the turn to
/// `play_out_turn`, whose uniform draw over `legal_actions` minus `AI_SKIPPED_ACTIONS` is §10.7's policy. It
/// adopts a fresh state into the sink, so #96's list ends here.
///
/// `settleFirst` (R283, R59; Radiant #96) settles the board first: `destroy` only marks (§6.3), so the AI
/// would otherwise choose from a stale board (R212). Off by default.
///
/// Calls are direct (SURFACE §6.6); §9.3 and CLAUDE.md rule 4 ban async inside `reduce`.
pub fn ai_plays_out_turn(args: AiPlaysOutTurnArgs) -> Effect {
    Effect::new("aiPlaysOutTurn", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        // Not their turn: nothing to hand over, and a fused #96 would lock the other player's turn (R102,
        // R152).
        if ctx.state.active != player || ctx.state.result.is_some() {
            return;
        }
        ctx.state.players[player].ai_turn = true;
        if args.settle_first == Some(true) {
            settle_before_playout(ctx);
            if ctx.state.result.is_some() {
                return;
            }
        }
        play_out_turn(ctx, player, Default::default());
    })
}

/// R1183002 (Meditative+ #18): engage the caster's autopilot, on their own turn only; `reduce` plays it by
/// the
/// §10.7 scorer once this action settles, so this list finishes first.
pub fn autopilot() -> Effect {
    Effect::new("autopilot", move |ctx| {
        let player = ctx.controller;
        crate::subsystems::autopilot::engage(ctx, player);
    })
}

/// R1844001 (Stinkyscape #147): show the caster the Pareto hint for the rest of their own turn only.
pub fn pareto_hint() -> Effect {
    Effect::new("paretoHint", move |ctx| {
        if ctx.sink.state.result.is_some() || ctx.sink.state.active != ctx.controller {
            return;
        }
        let turn = ctx.sink.state.turn;
        ctx.sink.state.players[ctx.controller].pareto_hint = Some(turn);
    })
}

/// R283: settle before the AI acts, as the loop does between actions (§10.3, §4.5, R59). Only triggers woken
/// here run; queued ones wait for the loop (R117). Stops at a question or a result.
fn settle_before_playout(ctx: &mut EffectContext<'_>) {
    // Same sink; its frontier is the loop's count.
    let settle: &mut SettleSink<'_> = &mut ctx.sink;
    let waiting: IndexSet<String> = settle
        .state
        .trigger_queue
        .iter()
        .map(|entry| entry.id.clone())
        .collect();
    for pass in 0..SETTLE_PASS_CAP {
        // R3925000: at the loop cap, stop; the capped check judged the board.
        if crate::loop_cap::halted(settle, pass) {
            crate::loop_cap::offer_nothing(settle);
            return;
        }
        state_check(settle);
        if settle.state.result.is_some() || paused(settle) {
            return;
        }
        dispatch_pending(settle);
        if settle.state.result.is_some() || paused(settle) {
            return;
        }
        let Some(at) = settle
            .state
            .trigger_queue
            .iter()
            .position(|entry| !waiting.contains(&entry.id))
        else {
            return;
        };
        let woken = settle.state.trigger_queue.remove(at);
        run_queued_trigger(settle, &woken);
    }
    panic!("the board before the AI turn did not settle in {SETTLE_PASS_CAP} passes (R283)");
}

/// `forced_attack_random`'s arguments; `among` is `combat::force_attacks_random`'s type.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ForcedAttackRandomArgs {
    pub attacker: TargetSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub among: Option<AttackAmong>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub times: Option<i32>,
}

/// B5 E35 (Classic #78, Classic+ #19.2): `times` forced attacks (R53), each its own combat on a random enemy
/// drawn (match rng) as it begins.
pub fn forced_attack_random(args: ForcedAttackRandomArgs) -> Effect {
    Effect::new("forcedAttackRandom", move |ctx| {
        let Some(attacker) = instance_of(ctx, &args.attacker) else {
            return;
        };
        if attacker.zone.z() != ZoneName::Field {
            return;
        }
        let times = args.times.unwrap_or(1).max(0);
        let since = ctx.exits_from.unwrap_or_else(|| exit_mark(ctx.state));
        force_attacks_random(
            ctx,
            &attacker,
            args.among.unwrap_or(AttackAmong::Enemies),
            times,
            Some(since),
        );
    })
}

/// `forced_attack_own_hero`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ForcedAttackOwnHeroArgs {
    pub attacker: TargetSpec,
}

/// B5 E35 (Classic+ #19.5): a forced attack on its own hero, which does not strike back.
pub fn forced_attack_own_hero(args: ForcedAttackOwnHeroArgs) -> Effect {
    Effect::new("forcedAttackOwnHero", move |ctx| {
        let Some(attacker) = instance_of(ctx, &args.attacker) else {
            return;
        };
        if attacker.zone.z() != ZoneName::Field {
            return;
        }
        force_attack_own_hero(ctx, &attacker);
    })
}

/// `forced_attack`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ForcedAttackArgs {
    pub attacker: TargetSpec,
    pub target: TargetSpec,
    /// R5238012: the target may be an ally (R173 waived, as in R1848005), never itself; absent, an ally
    /// target
    /// passes (R173).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allies: Option<bool>,
}

/// R3550000: a forced attack (R53) on a summoned enemy Unit or, R9652006, the enemy hero: no
/// Can't attack, no window, its exertion spent as a declared attack's (R7167000). Nothing if a side left the field
/// (R174).
pub fn forced_attack(args: ForcedAttackArgs) -> Effect {
    Effect::new("forcedAttack", move |ctx| {
        let Some(attacker) = instance_of(ctx, &args.attacker) else {
            return;
        };
        if args.target == TargetSpec::EnemyHero {
            if attacker.zone.z() == ZoneName::Field {
                let player = opponent_of(ctx.controller);
                force_attack(&mut ctx.sink, &attacker, &DamageTarget::Hero { player });
            }
            return;
        }
        let Some(target) = instance_of(ctx, &args.target) else {
            return;
        };
        if attacker.zone.z() != ZoneName::Field || target.zone.z() != ZoneName::Field {
            return;
        }
        // R5238012: an ally target, never the attacker itself.
        if args.allies == Some(true) {
            if attacker.id == target.id {
                return;
            }
            crate::combat::force_attack_with(
                &mut ctx.sink,
                &attacker,
                &DamageTarget::Unit { instance: target },
                true,
            );
            return;
        }
        force_attack(&mut ctx.sink, &attacker, &DamageTarget::Unit { instance: target });
    })
}

/// `follow_attacks`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FollowAttacksArgs {
    /// The attack followed: its attacker's target (`AllyAttackFacts::target_id`).
    pub target_id: String,
    pub times: i32,
}

/// R9663052 (VG+ #11): "After another friendly Unit attacks, this attacks its target N times": forced attacks (R53)
/// by the running card, each on the target while both are on the field. Until the last is over the card is
/// marked, so `AllyAttackFacts::following` says each is this line's and no such line answers it.
pub fn follow_attacks(args: FollowAttacksArgs) -> Vec<Effect> {
    let target = match crate::combat::hero_seat_of(&args.target_id) {
        Some(_) => TargetSpec::EnemyHero,
        None => TargetSpec::Instance {
            instance_id: args.target_id,
        },
    };
    let attack = forced_attack(ForcedAttackArgs {
        attacker: TargetSpec::SelfCard,
        target,
        allies: None,
    });
    let mut effects = vec![mark_following(true)];
    effects.extend((0..args.times).map(|_| attack.clone()));
    effects.push(mark_following(false));
    effects
}

/// R9663052: put on, or take off, the running card's mark (`combat::FOLLOWING_KEY`).
fn mark_following(on: bool) -> Effect {
    Effect::new("markFollowing", move |ctx| {
        let Some(id) = ctx.self_.as_ref().map(|this| this.id.clone()) else {
            return;
        };
        let Some(card) = crate::state::find_instance_mut(ctx.sink.state, &id) else {
            return;
        };
        if on {
            card.memory.insert(
                crate::combat::FOLLOWING_KEY.to_string(),
                serde_json::Value::Bool(true),
            );
        } else {
            card.memory.shift_remove(crate::combat::FOLLOWING_KEY);
        }
    })
}

/// `forced_attack_best`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ForcedAttackBestArgs {
    pub attacker: TargetSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub among: Option<AttackAmong>,
}

/// R7780002: `autopilot::best_forced_attack`'s pick; in a dry run, the first.
pub fn forced_attack_best(args: ForcedAttackBestArgs) -> Effect {
    Effect::new("forcedAttackBest", move |ctx| {
        let Some(attacker) = instance_of(ctx, &args.attacker) else {
            return;
        };
        if attacker.zone.z() != ZoneName::Field {
            return;
        }
        let targets = crate::combat::random_attack_targets(
            ctx.state,
            &attacker,
            args.among.unwrap_or(AttackAmong::Enemies),
        );
        let pick = if ctx.sink.dry_running {
            targets.first().cloned()
        } else {
            crate::subsystems::judge::ask(
                ctx.sink.state,
                |verdict| match verdict {
                    crate::wire::JudgeVerdict::Attack { at } => Some(*at),
                    _ => None,
                },
                |state| crate::subsystems::autopilot::best_forced_attack(state, &attacker, &targets),
                |at| crate::wire::JudgeVerdict::Attack { at: *at },
            )
            .and_then(|at| targets.get(at).cloned())
        };
        if let Some(target) = pick {
            force_attack(&mut ctx.sink, &attacker, &target);
        }
    })
}

/// `melee`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MeleeArgs {
    /// Most attacks; default `MELEE_MAX_ATTACKS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_attacks: Option<i32>,
}

/// R1848005 (Stinkyscape #120): forced attacks between random pairs, allies included, each its own combat and
/// check, until at most one Unit is left, none can attack, or `max_attacks` are made.
pub fn melee(args: MeleeArgs) -> Effect {
    Effect::new("melee", move |ctx| {
        let attacks = args
            .max_attacks
            .unwrap_or(crate::config::MELEE_MAX_ATTACKS)
            .max(0);
        crate::combat::run_melee(ctx, attacks);
    })
}
