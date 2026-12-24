//! SPEC §8.16 VG #29 Serpent Mask (R5865100, R5865803, R2476000, R8686001, R8972000).
//! A Field Spell. Its controller's Units have Lifesteal; it counts what that heals their hero. At 20 (Radiant
//! 10), the declared `heal` (R386), it is Tributed and a random non-Radiant card in its controller's hand is
//! made Radiant (R60).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-029";

/// The memory key of the health counted so far.
const HEALED_KEY: &str = "lifestealHealed";
const CARDS: i32 = 1;

fn lifesteal_aura() -> AuraHook {
    aura_hook(|args: HookArgs<'_>| {
        vec![AuraEntry {
            applies: your_units(&args),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Lifesteal]),
                ..StatMod::default()
            },
        }]
    })
}

/// R5865803: what a hit by one of its controller's Units heals their hero (§4.4 step 8). No `healed` cue is
/// read (R2783001), so the hit is counted.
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

/// R8686001: the Health its Units' Lifesteal has healed so far.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let counted = ctx.self_.memory.get(HEALED_KEY).and_then(Value::as_i64).unwrap_or(0) as i32;
        vec![count_preview(&format!("Once they have healed {} Health", param(&ctx, "heal")), counted)]
    })
}

fn mask() -> Script {
    Script {
        aura: Some(lifesteal_aura()),
        triggers: vec![watcher()],
        preview: Some(preview()),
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

    mod r8686001_shows_what_it_remembers {
        use super::*;
        #[test]
        fn r8686001_it_shows_the_health_its_units_have_healed() {
            let mut s = masked(false);
            let id = s.card(ID).id.clone();
            let healed = |s: &Scenario| crate::preview_seen(s, P2, &id).iter().map(|(_, value, _)| *value).collect::<Vec<_>>();
            assert_eq!(crate::preview_seen(&s, P1, &id), vec![("Once they have healed 20 Health".to_string(), 0, None)]);
            let (striker, wall) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
            s.attack(&striker, &wall);
            assert_eq!(healed(&s), vec![6]);
        }
    }

    #[test]
    fn r8972000_a_fireball_heals_nothing_by_serpent_mask() {
        const FIREBALL: &str = "vainglorious-204";
        let mut s = crate::scenario(json!({
            "p1": {
                "hand": [FIREBALL, FILLER],
                "health": 10,
                "mana": 10,
                "backrow": [{ "def": ID, "faceUp": true }],
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        let before = s.state().players[P2].hero.health;
        s.play(FIREBALL, pick::targets(pick::hero(P2)));
        s.expect_health(P2, before - 6).expect_health(P1, 10);
    }
}
