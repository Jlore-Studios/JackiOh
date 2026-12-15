//! SPEC §8.16 VG #35 Grumpjaw (R5865100, R5865208, R1850003, R5865851, R5865856). Activate Attack (`cost.attack`,
//! R5865208): used in place of one of its attacks, it Stacks one declared Unit of either side beneath it,
//! not itself and not an Immutable one (`hold_beneath`): the Unit leaves as an exiled card does and, when
//! the pile unstacks, comes back under its **owner's** control (`HoldRelease::ItsOwner`, R5865851). Radiant
//! also gives Grumpjaw that Unit's printed Attack and Health for good, read as it is taken.

use jackioh_engine::effects::{HoldArgs, HoldRelease, hold_beneath};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-035";

/// The target check: no Immutable Unit.
const MUTABLE: &str = "mutable";

/// The chosen Unit's printed (Attack, Health), by the face it is.
fn printed_stats(ctx: &EffectContext<'_>) -> Option<(i32, i32)> {
    let Some(Selection::Instance { instance_id }) = ctx.targets.first() else {
        return None;
    };
    let card = find_instance(ctx.state, instance_id)?;
    let def = jackioh_engine::catalog::find_def(Some(ctx.state), &card.def_id)?;
    let face = if card.radiant { &def.radiant } else { &def.base };
    Some((face.attack.unwrap_or(0), face.health.unwrap_or(0)))
}

fn swallow(ctx: &EffectContext<'_>, gains: bool) -> Vec<Effect> {
    let mut effects = Vec::new();
    if gains && let Some((attack, health)) = printed_stats(ctx) {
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

fn face(gains: bool) -> Script {
    let label = if gains {
        "Activate Attack: Stack a Unit under this and gain its stats"
    } else {
        "Activate Attack: Stack a Unit under this"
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
            run: hook(move |ctx| swallow(&*ctx, gains)),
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
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const ENEMY: &str = "stand-in (1) 3/5";
    const IMMUTABLE: &str = "stand-in (1) 3/5 Immutable";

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

    #[test]
    fn r5865856_i4_reads_an_activate_attack_as_a_spent_attack() {
        let s = board(false, json!([{ "def": ENEMY, "position": "ATK" }]));
        let grump = s.unit_at(P1, 1).id;
        let enemy = s.unit_at(P2, 1).id;
        let mut monitor = create_invariant_monitor(s.state());
        let body = ActionBody::Activate {
            instance_id: grump.clone(),
            ability: None,
            targets: Some(vec![Selection::Instance {
                instance_id: enemy.clone(),
            }]),
            modes: None,
            tributes: None,
        };
        monitor.before(s.state(), P1, &body);
        let action = Action {
            body,
            player_id: P1,
            nonce: "i4".to_string(),
        };
        let result = jackioh_engine::reduce::reduce(s.state(), &action);
        assert_eq!(result.error, None);
        let found = monitor.after(&result.events, &result.state);
        assert!(found.iter().all(|problem| !problem.contains("I4")), "{found:?}");
    }
}
