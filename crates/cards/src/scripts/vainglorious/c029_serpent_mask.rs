//! SPEC §8.16 VG #29 Serpent Mask (R5865100, R5865803).
//! A Field Spell. Its controller's Units have Lifesteal by an aura. It counts the health their Lifesteal
//! heals their hero while it acts, what each of their Units' hits deals (R5865803); once the count reaches
//! 20 (Radiant 10), the declared `heal` (R386), it is Tributed and a random non-Radiant card of its
//! controller's hand is made Radiant (R60). The Radiant face's "tribute make" reads as the base's.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-029";

/// The memory key of the health counted so far.
const HEALED_KEY: &str = "lifestealHealed";
const CARDS: i32 = 1;

fn lifesteal_aura() -> AuraHook {
    aura_hook(|args: HookArgs<'_>| {
        let controller = args.self_.controller;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| unit.controller == controller),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Lifesteal]),
                ..StatMod::default()
            },
        }]
    })
}

/// R5865803: what a hit by one of its controller's Units, which its aura gives Lifesteal, heals their hero:
/// what it dealt (§4.4 step 8). The rules read no `healed` cue (R2783001), so the hit is counted.
fn lifesteal_healed(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<i32> {
    let GameEvent::Damage {
        source_id: Some(source_id),
        amount,
        ..
    } = event
    else {
        return None;
    };
    let ours = find_instance(ctx.state, source_id).is_some_and(|card| {
        card.controller == ctx.controller && card_type_of(ctx.state, card) == CardType::Unit
    });
    (ours && *amount > 0).then_some(*amount)
}

fn watcher() -> TriggerDef {
    TriggerDef::new("serpent-mask", &[GameEventType::Damage], |ctx, event| {
        let (Some(healed), Some(me)) = (lifesteal_healed(ctx, event), ctx.live_self()) else {
            return Vec::new();
        };
        let before = me.memory.get(HEALED_KEY).and_then(Value::as_i64).unwrap_or(0) as i32;
        let total = before + healed;
        let mut effects = vec![remember(json_as(json!({ "key": HEALED_KEY, "value": total })))];
        if total >= param(ctx, "heal") {
            effects.push(sacrifice(json_as(json!({ "target": { "of": "self" } }))));
            effects.push(set_radiant_random(json_as(
                json!({ "zones": "hand", "count": CARDS }),
            )));
        }
        effects
    })
    .with_when(|ctx, event| lifesteal_healed(ctx, event).is_some())
}

fn mask() -> Script {
    Script {
        aura: Some(lifesteal_aura()),
        triggers: vec![watcher()],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: mask(),
        radiant: mask(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const STRIKER: &str = "stand-in (1) 6/30";
    const WALL: &str = "stand-in (1) 0/60";

    fn masked(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "p1": {
                "hand": [FILLER, VANILLA],
                "health": 10,
                "field": [STRIKER, STRIKER, STRIKER, STRIKER],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "field": [WALL], "library": filler(4) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    fn mask_stands(s: &Scenario) -> bool {
        s.backrow(P1, 1).is_some_and(|card| card.def_id == ID)
    }

    fn radiant_in_hand(s: &Scenario) -> usize {
        s.hand(P1).iter().filter(|card| card.radiant).count()
    }

    /// Strikes the wall with each striker in turn until the mask is gone; returns the strikes it took.
    fn strikes_to_spend(s: &mut Scenario) -> usize {
        let wall = s.unit_at(P2, 1);
        for lane in 1..=4 {
            let striker = s.unit_at(P1, lane);
            assert!(
                s.stats(&striker)
                    .keywords
                    .iter()
                    .any(|keyword| matches!(keyword, Keyword::Lifesteal))
            );
            s.attack(&striker, &wall);
            eprintln!(
                "DEBUG {:?} mem {:?}",
                s.last_events(),
                s.backrow(P1, 1).map(|c| c.memory)
            );
            if !mask_stands(s) {
                return lane as usize;
            }
        }
        panic!("the mask was never spent");
    }

    #[test]
    fn base_twenty_lifesteal_health_tributes_it_and_makes_a_hand_card_radiant() {
        let mut s = masked(false);
        // 6 a strike: 6, 12, 18, then 24 reaches 20.
        assert_eq!(strikes_to_spend(&mut s), 4);
        s.expect_health(P1, 10 + 24);
        assert_eq!(radiant_in_hand(&s), 1);
    }

    #[test]
    fn radiant_ten_is_enough() {
        let mut s = masked(true);
        // 6, then 12 reaches 10.
        assert_eq!(strikes_to_spend(&mut s), 2);
        assert_eq!(radiant_in_hand(&s), 1);
    }

    #[test]
    fn r5865803_a_heal_that_is_not_lifesteal_counts_nothing() {
        let mut s = masked(true);
        let target = json!({ "of": "selfHero" });
        run_as(
            &mut s,
            jackioh_engine::effects::heal(json_as(json!({ "target": target, "amount": 15 }))),
            P1,
        );
        assert!(mask_stands(&s));
        assert_eq!(radiant_in_hand(&s), 0);
    }
}
