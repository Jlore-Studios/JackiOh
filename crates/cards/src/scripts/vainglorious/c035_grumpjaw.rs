//! SPEC §8.16 VG #35 Grumpjaw (R5865100, R5865208, R1850003, R5865851, R5865856, R9305001, R175, R349,
//! R767000). Alt-Attack, in place of an attack: Stack one declared other, mutable Unit of either side beneath
//! it (`hold_beneath`); unstacked, it returns to its owner (R5865851). Radiant also gives Grumpjaw that Unit's
//! printed Attack and Health for good, a unit token's being the X/X it was summoned as, as it wears it (R175,
//! R349, R9305001; `script_before_9305` reads its printed face).

use jackioh_engine::effects::{HoldArgs, HoldRelease, hold_beneath};
use jackioh_engine::layers::worn_stats_override;
use jackioh_engine::prelude::*;
use jackioh_engine::zones::copied_token_face;

pub const ID: &str = "vainglorious-035";

/// The target check: no Immutable Unit.
const MUTABLE: &str = "mutable";

/// The chosen Unit's printed (Attack, Health), by the face it is; `summoned`: a unit token's are the X/X it was
/// summoned as, not a later Set Stats', doubled where it wears them so (R175, R349, R9305001).
fn printed_stats(ctx: &EffectContext<'_>, summoned: bool) -> Option<(i32, i32)> {
    let Some(Selection::Instance { instance_id }) = ctx.targets.first() else {
        return None;
    };
    let card = find_instance(ctx.state, instance_id)?;
    let def = jackioh_engine::catalog::find_def(Some(ctx.state), &card.def_id)?;
    let token = copied_token_face(ctx.state, card).and_then(|face| face.stats_override);
    if summoned && token.is_some() {
        let mut as_summoned = card.clone();
        as_summoned.stats_override = token;
        return worn_stats_override(def, &as_summoned).map(|stats| (stats.attack, stats.health));
    }
    let face = if card.radiant { &def.radiant } else { &def.base };
    Some((face.attack.unwrap_or(0), face.health.unwrap_or(0)))
}

fn swallow(ctx: &EffectContext<'_>, gains: bool, summoned: bool) -> Vec<Effect> {
    let mut effects = Vec::new();
    if gains && let Some((attack, health)) = printed_stats(ctx, summoned) {
        effects.push(buff(BuffArgs {
            target: TargetSpec::SelfCard,
            attack: Some(attack),
            health: Some(health),
        }));
    }
    effects.push(hold_beneath(HoldArgs {
        target: Some(TargetSpec::Chosen { index: None }),
        release: Some(HoldRelease::ItsOwner),
        ..HoldArgs::default()
    }));
    effects
}

/// `summoned`: #9305's token stats (R9305001).
fn face(gains: bool, summoned: bool) -> Script {
    let label = if gains {
        "Alt-Attack: Stack a Unit under this and gain its stats"
    } else {
        "Alt-Attack: Stack a Unit under this"
    };
    Script {
        activations: vec![ActivationDecl {
            id: "stack".to_string(),
            label: label.to_string(),
            uses: ActivationUses::Count(1),
            cost: Some(json_as(json!({ "attack": true }))),
            targets: vec![TargetDecl::target(
                1,
                1,
                json!({ "side": "any", "of": ["unit"], "excludeSelf": true, "check": MUTABLE }),
            )],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(move |ctx| swallow(&*ctx, gains, summoned)),
        }],
        target_checks: IndexMap::from([(
            MUTABLE,
            target_check(|args| {
                args.candidate.is_some_and(|card| {
                    !has_keyword(
                        &jackioh_engine::layers::unit_view(args.state, card).keywords,
                        KeywordKind::Immutable,
                    )
                })
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

/// Before #9305, kept for replays.
pub fn script_before_9305() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;
    use jackioh_engine::effects::set_stats_all;

    use super::ID;

    const ENEMY: &str = "stand-in (1) 3/5";
    const IMMUTABLE: &str = "stand-in (1) 3/5 Immutable";
    const BREAD: &str = "core-t-bread";
    const GHOUL: &str = "core-t-ghoul";

    fn board(radiant: bool, theirs: Value) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "grumpjaw",
            "p1": { "field": [{ "def": ID, "radiant": radiant, "position": "ATK" }],
                    "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "field": theirs, "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn stack(s: &mut Scenario, grump: &str, target: &str) {
        let card = s.card(target).clone();
        s.activate(grump, json!({ "targets": pick::instance(&card) }));
    }

    /// Whether the engine refuses `card`'s Activate aimed at `target`.
    fn refused(s: &Scenario, card: &str, target: &str) -> bool {
        let action = Action {
            body: ActionBody::Activate {
                instance_id: card.to_string(),
                ability: None,
                targets: Some(vec![Selection::Instance {
                    instance_id: target.to_string(),
                }]),
                modes: None,
                tributes: None,
            },
            player_id: P1,
            nonce: "probe".to_string(),
            judged: Vec::new(),
        };
        jackioh_engine::reduce::reduce(s.state(), &action).error.is_some()
    }

    fn stats(s: &Scenario, id: &str) -> (i32, i32) {
        let card = s.card(id).clone();
        let view = jackioh_engine::layers::unit_view(s.state(), &card);
        (view.attack, view.health)
    }

    fn check(radiant: bool, gained: (i32, i32)) {
        let mut s = board(radiant, json!([{ "def": ENEMY, "position": "ATK" }]));
        let grump = s.unit_at(P1, 1).id;
        let enemy = s.unit_at(P2, 1).id;
        let before = stats(&s, grump.as_str());
        stack(&mut s, grump.as_str(), enemy.as_str());
        assert!(s.unit(P2, 1).is_none());
        assert_eq!(
            jackioh_engine::query::held_beneath(s.state(), s.card(grump.as_str())).len(),
            1
        );
        assert_eq!(
            stats(&s, grump.as_str()),
            (before.0 + gained.0, before.1 + gained.1)
        );
        // It spent its attack.
        assert!(s.attacks_of(grump.as_str()).is_empty());
    }

    #[test]
    fn base_it_stacks_an_enemy_unit_beneath_it() {
        check(false, (0, 0));
    }

    #[test]
    fn radiant_it_stacks_it_and_gains_its_printed_stats() {
        check(true, (3, 5));
    }

    /// Grumpjaw's gain from swallowing the Unit `theirs` sets on p2's side, after `prepare`.
    fn gain_from(theirs: Value, prepare: impl FnOnce(&mut Scenario, &str)) -> (i32, i32) {
        let mut s = board(true, theirs);
        let grump = s.unit_at(P1, 1).id;
        let target = s.unit_at(P2, 1).id;
        prepare(&mut s, target.as_str());
        let before = stats(&s, grump.as_str());
        stack(&mut s, grump.as_str(), target.as_str());
        let after = stats(&s, grump.as_str());
        (after.0 - before.0, after.1 - before.1)
    }

    /// `def`'s token on p2's side, summoned `x`/`x` as §6.3's Bread and Ghoul Tokens are.
    fn token(def: &str, x: i32, radiant: bool) -> Value {
        json!([{ "def": def, "radiant": radiant, "position": "ATK", "statsOverride": { "attack": x, "health": x } }])
    }

    #[test]
    fn r9305001_radiant_gains_a_tokens_summoned_stats() {
        let mut s = board(true, token(BREAD, 6, false));
        let grump = s.unit_at(P1, 1).id;
        let bread = s.unit_at(P2, 1).id;
        assert_eq!(stats(&s, grump.as_str()), (6, 20));
        stack(&mut s, grump.as_str(), bread.as_str());
        assert_eq!(stats(&s, grump.as_str()), (12, 26));
    }

    #[test]
    fn r9305001_a_radiant_ghoul_token_gives_its_doubled_stats() {
        assert_eq!(gain_from(token(GHOUL, 3, true), |_, _| {}), (6, 6));
    }

    #[test]
    fn r9305001_an_ordinary_unit_gives_its_printed_stats() {
        let buffed = gain_from(json!([{ "def": ENEMY, "position": "ATK" }]), |s, id| {
            s.card_mut(id).buffs.attack = 4;
        });
        assert_eq!(buffed, (3, 5), "its buff is left out");
        let set = gain_from(
            json!([{ "def": ENEMY, "position": "ATK", "statsOverride": { "attack": 9, "health": 9 } }]),
            |_, _| {},
        );
        assert_eq!(set, (3, 5), "no token: the printed face");
    }

    #[test]
    fn r9305001_a_token_set_to_other_stats_gives_its_summoned_ones() {
        let gained = gain_from(token(BREAD, 6, false), |s, id| {
            crate::run_as(
                s,
                set_stats_all(json_as(json!({ "side": "any", "attack": 1, "health": 1 }))),
                P1,
            );
            assert_eq!(stats(s, id), (1, 1), "PREMISE: the token is set to 1/1");
        });
        assert_eq!(gained, (6, 6));
    }

    #[test]
    fn r9305001_the_kept_script_reads_the_printed_face() {
        crate::under_kept(ID, super::script_before_9305(), || {
            assert_eq!(gain_from(token(BREAD, 6, false), |_, _| {}), (0, 0));
        });
    }

    #[test]
    fn base_an_immutable_unit_is_not_offered() {
        let s = board(false, json!([{ "def": IMMUTABLE, "position": "ATK" }]));
        let grump = s.unit_at(P1, 1).id;
        let enemy = s.unit_at(P2, 1).id;
        assert!(refused(&s, grump.as_str(), enemy.as_str()));
        let s = board(false, json!([{ "def": ENEMY, "position": "ATK" }]));
        let grump = s.unit_at(P1, 1).id;
        let enemy = s.unit_at(P2, 1).id;
        assert!(!refused(&s, grump.as_str(), enemy.as_str()));
    }

    #[test]
    fn r5865851_the_held_unit_is_kept_for_its_owner_not_its_controller() {
        let mut s = board(false, json!([{ "def": ENEMY, "position": "ATK" }]));
        let grump = s.unit_at(P1, 1).id;
        let enemy = s.unit_at(P2, 1).id;
        // The enemy Unit is P1's for now, as a steal leaves it: it still goes back to its owner, P2.
        s.card_mut(enemy.as_str()).controller = P1;
        stack(&mut s, grump.as_str(), enemy.as_str());
        let held = s.state().held.clone().unwrap_or_default();
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].card.id, enemy);
        assert_eq!(held[0].to, P2);
    }

    /// How many stale attacks I4 finds once Grumpjaw, seen entering, Stacks an enemy: the action `named` to it
    /// or not, its event `told` or not.
    fn stale_after_a_swallow(named: bool, told: bool) -> usize {
        let s = board(false, json!([{ "def": ENEMY, "position": "ATK" }]));
        let grump = s.unit_at(P1, 1).id;
        let enemy = s.unit_at(P2, 1).id;
        let mut monitor = create_invariant_monitor(s.state());
        let entered = GameEvent::Awakened {
            player: P1,
            instance_id: grump.clone(),
            def_id: ID.to_string(),
        };
        monitor.after(&[entered], s.state());
        let body = ActionBody::Activate {
            instance_id: grump,
            ability: None,
            targets: Some(vec![Selection::Instance { instance_id: enemy }]),
            modes: None,
            tributes: None,
        };
        monitor.before(s.state(), P1, if named { &body } else { &ActionBody::EndTurn });
        let action = Action {
            body,
            player_id: P1,
            nonce: "i4".to_string(),
            judged: Vec::new(),
        };
        let mut result = jackioh_engine::reduce::reduce(s.state(), &action);
        assert_eq!(result.error, None);
        if !told {
            result.events.retain(|event| !matches!(event, GameEvent::Activated { .. }));
        }
        let found = monitor.after(&result.events, &result.state);
        found
            .iter()
            .filter(|problem| problem.contains("I4 stale exertion"))
            .count()
    }

    #[test]
    fn r5865856_i4_reads_an_alt_attack_as_a_spent_attack() {
        assert_eq!(stale_after_a_swallow(true, false), 0, "the player's own");
        assert_eq!(stale_after_a_swallow(false, true), 0, "used within a step");
        assert_eq!(stale_after_a_swallow(false, false), 1, "nothing tells of it");
    }
}
