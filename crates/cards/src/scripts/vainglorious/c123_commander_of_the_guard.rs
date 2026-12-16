//! SPEC §8.16 VG #123 Commander of the Guard (R5865100, R7758000, R7760010, R7760011, R7782003; §6.3, R53).
//! Disciple of #44 Catherine. Cry: while its controller has a Mighty Catherine (`heroic_mighty`), it remembers
//! the gained line (Radiant: first Vanillas every Unit card in the opponent's hand); else Catherine through
//! `addWherever` (Radiant: Radiant) and two of Core's Sheep Tokens. The line is a watcher on combat damage a
//! friendly Catherine deals to the enemy Unit attacking her: this makes a forced attack on it (R53).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-123";

const CATHERINE: &str = "vainglorious-044";
const SHEEP: &str = "core-t-sheep";
const SHEEP_COUNT: usize = 2;
/// Memory: the gained line.
const GUARD_KEY: &str = "guardsCatherine";

fn cry(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    if !heroic_mighty(ctx.state, ctx.controller, CATHERINE) {
        let mut effects =
            vec![add_wherever(AddWhereverArgs { def_id: CATHERINE.to_string(), radiant: radiant.then_some(true) })];
        effects.extend((0..SHEEP_COUNT).map(|_| summon(json_as(json!({ "defId": SHEEP })))));
        return effects;
    }
    let mut effects: Vec<Effect> = Vec::new();
    if radiant {
        let opponent = opponent_of(ctx.controller);
        effects.extend(
            ctx.state.players[opponent]
                .hand
                .iter()
                .filter(|card| jackioh_engine::faces::card_type_of(ctx.state, card) == CardType::Unit)
                .map(|card| vanilla(json_as(json!({ "instanceId": card.id })))),
        );
    }
    effects.push(remember(json_as(json!({ "key": GUARD_KEY, "value": true }))));
    effects
}

/// R7782003: combat damage a friendly Catherine deals, on the opponent's turn, to the enemy Unit attacking her,
/// while this has the line; the Unit it struck.
fn attacker_struck(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let GameEvent::Damage { source_id: Some(source), target_id, combat: true, .. } = event else {
        return None;
    };
    let guards = ctx
        .live_self()
        .is_some_and(|card| card.memory.get(GUARD_KEY) == Some(&Value::Bool(true)) && card.zone.z() == ZoneName::Field);
    let catherine = find_instance(ctx.state, source)
        .is_some_and(|card| card.def_id == CATHERINE && card.controller == ctx.controller);
    let attacker = find_instance(ctx.state, target_id).is_some_and(|card| {
        card.controller != ctx.controller && ctx.state.active == card.controller && card.zone.z() == ZoneName::Field
    });
    (guards && catherine && attacker).then(|| target_id.clone())
}

fn guard() -> TriggerDef {
    TriggerDef::new("commander-guards-catherine", &[GameEventType::Damage], |ctx, event| {
        let Some(attacker) = attacker_struck(ctx, event) else {
            return vec![];
        };
        vec![forced_attack(json_as(json!({
            "attacker": { "of": "self" },
            "target": { "of": "instance", "instanceId": attacker },
        })))]
    })
    .with_when(|ctx, event| attacker_struck(ctx, event).is_some())
}

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| cry(ctx, radiant))),
        triggers: vec![guard()],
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
    use crate::mark_mighty;
    use crate::testing::*;

    use super::{CATHERINE, ID, SHEEP};

    const ATTACKER: &str = "stand-in (1) 3/9";
    const HAND_UNIT: &str = "stand-in (2) 5/5 Taunt";

    fn board(radiant: bool, p1_field: Value) -> Scenario {
        let _preview = preview_sets(&[SetName::Vainglorious]);
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": filler(4), "field": p1_field },
            "p2": { "hand": [HAND_UNIT], "field": [{ "def": ATTACKER, "lane": 3 }], "mana": 10, "library": filler(4) },
        }))
    }

    fn adds_catherine_and_two_sheep(radiant: bool) {
        let mut s = board(radiant, json!([]));
        s.play(ID, json!({}));
        let hand = s.hand(P1);
        assert_eq!(def_ids(&hand), vec![CATHERINE.to_string()]);
        assert_eq!(hand[0].radiant, radiant);
        let sheep = (1..=5).filter(|lane| s.unit(P1, *lane).is_some_and(|card| card.def_id == SHEEP)).count();
        assert_eq!(sheep, 2);
    }

    /// Catherine on the field, Mighty; p2's attacker hits her, she strikes back, and the Commander attacks it.
    fn guards_catherine(radiant: bool) -> Scenario {
        let mut s = board(radiant, json!([{ "def": CATHERINE, "lane": 3 }]));
        mark_mighty(&mut s, P1, CATHERINE);
        s.play(ID, json!({}));
        s.end_turn();
        let attacker = s.unit_at(P2, 3).id.clone();
        let catherine = s.unit_at(P1, 3).id.clone();
        let before = s.count("damage");
        s.attack(&attacker, &catherine);
        let commander = s.unit_at(P1, 1).id.clone();
        let hits = s
            .events_of("damage")
            .into_iter()
            .skip(before)
            .filter(|event| js(event)["sourceId"] == commander.as_str() && js(event)["targetId"] == attacker.as_str())
            .count();
        assert_eq!(hits, 1, "the Commander attacked her attacker");
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r7782003_adds_catherine_and_summons_two_sheep() {
            adds_catherine_and_two_sheep(false);
        }

        /// R7782003: after Catherine deals damage to her attacker, the Commander attacks it too.
        #[test]
        fn r7782003_mighty_it_attacks_catherines_attacker() {
            let s = guards_catherine(false);
            assert!(s.hand(P2).iter().all(|card| !card.vanilla), "the base face Vanillas nothing");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7782003_adds_a_radiant_catherine_and_two_sheep() {
            adds_catherine_and_two_sheep(true);
        }

        #[test]
        fn r7782003_mighty_it_vanillas_the_opponents_hand_units_and_guards_her() {
            let s = guards_catherine(true);
            let unit = s.hand(P2).into_iter().find(|card| card.def_id == HAND_UNIT).expect("the hand Unit");
            assert!(unit.vanilla);
        }
    }
}
