//! SPEC §8.16 VG #118 Eve of Harvest (R5865100, R7774005, R1180002, R5865803, R60, R2476000, R8686001).
//! A Field Spell; its Spell Damage is catalog data. Aura: its controller's Spells have Lifesteal (R1180002).
//! It counts what their hits heal, each hit's amount as Serpent Mask counts its Units' (R5865803, R7774005);
//! at the declared `heal`, 15 (Radiant 10), it is Tributed and a random non-Radiant card in its controller's
//! hand is made Radiant (R60).

use jackioh_engine::layers::spells_have_aura;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-118";

const HEALED_KEY: &str = "spellLifestealHealed";
const CARDS: i32 = 1;

/// R7774005: what a hit by one of its controller's Spells heals their hero through Lifesteal.
fn spell_healed(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<i32> {
    let GameEvent::Damage {
        source_id: Some(source_id),
        amount,
        ..
    } = event
    else {
        return None;
    };
    let ours = find_instance(ctx.state, source_id).is_some_and(|card| {
        card.controller == ctx.controller && card_type_of(ctx.state, card) == CardType::Spell
    });
    (ours && *amount > 0).then_some(*amount)
}

fn watcher() -> TriggerDef {
    TriggerDef::new("eve-of-harvest", &[GameEventType::Damage], |ctx, event| {
        let (Some(healed), Some(me)) = (spell_healed(ctx, event), ctx.live_self()) else {
            return Vec::new();
        };
        let before = me.memory.get(HEALED_KEY).and_then(Value::as_i64).unwrap_or(0) as i32;
        let total = before + healed;
        let mut effects = vec![remember(json_as(json!({ "key": HEALED_KEY, "value": total })))];
        if total >= param(ctx, "heal") {
            effects.push(sacrifice(json_as(json!({ "target": { "of": "self" } }))));
            effects.push(set_radiant_random(json_as(json!({ "zones": "hand", "count": CARDS }))));
        }
        effects
    })
    .with_when(|ctx, event| spell_healed(ctx, event).is_some())
}

/// R8686001, R2476000: on the field, the Health its controller's Spells have healed so far, after "After your Spells
/// heal {heal} in all" (R78 forgets it off the field). Each hit was public.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let counted = ctx.self_.memory.get(HEALED_KEY).and_then(Value::as_i64).unwrap_or(0) as i32;
        vec![count_preview(&format!("After your Spells heal {} in all", param(&ctx, "heal")), counted)]
    })
}

fn harvest() -> Script {
    Script {
        aura: Some(spells_have_aura(Keyword::Lifesteal)),
        triggers: vec![watcher()],
        preview: Some(preview()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: harvest(),
        radiant: harvest(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::damage::spell_damage_of;

    const ECLIPSE: &str = LUNAR;
    const WALL: &str = "stand-in (1) 0/60";

    fn harvest(radiant: bool, eclipses: usize) -> Scenario {
        let mut hand: Vec<Value> = (0..eclipses).map(|_| json!(ECLIPSE)).collect();
        hand.push(json!(VANILLA));
        hand.push(json!(FILLER));
        let mut s = scenario(json!({
            "p1": {
                "hand": hand,
                "health": 1,
                "mana": 10,
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "field": [WALL], "library": filler(4) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    fn eclipse_wall(s: &mut Scenario) {
        let wall = s.unit_at(P2, 1).id;
        let spell = s.hand(P1).iter().find(|card| card.def_id == ECLIPSE).expect("an Eclipse").id.clone();
        s.play(&spell, pick::targets(pick::id(&wall)));
    }

    fn stands(s: &Scenario) -> bool {
        s.backrow(P1, 1).is_some_and(|card| card.def_id == ID)
    }

    fn radiant_in_hand(s: &Scenario) -> usize {
        s.hand(P1).iter().filter(|card| card.radiant).count()
    }

    mod base {
        use super::*;

        #[test]
        fn r1180002_its_spells_have_lifesteal_and_spell_damage_1_raises_them() {
            let mut s = harvest(false, 1);
            assert_eq!(spell_damage_of(s.state(), P1), 1);
            eclipse_wall(&mut s);
            assert_eq!(hero_of(s.state(), P1).health, 1 + 4, "a raised 4-damage hit heals 4");
            assert!(stands(&s));
        }

        #[test]
        fn r7774005_at_15_healed_it_is_tributed_and_a_hand_card_turns_radiant() {
            let mut s = harvest(false, 4);
            for _ in 0..3 {
                eclipse_wall(&mut s);
            }
            assert!(stands(&s), "12 healed is short of 15");
            assert_eq!(radiant_in_hand(&s), 0);
            eclipse_wall(&mut s);
            assert!(!stands(&s));
            s.expect_in_zone(ID, "graveyard");
            assert_eq!(radiant_in_hand(&s), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7774005_spell_damage_2_and_at_10_healed_it_is_tributed() {
            let mut s = harvest(true, 2);
            assert_eq!(spell_damage_of(s.state(), P1), 2);
            eclipse_wall(&mut s);
            assert!(stands(&s), "5 healed is short of 10");
            eclipse_wall(&mut s);
            assert!(!stands(&s));
            assert_eq!(radiant_in_hand(&s), 1);
        }
    }

    /// R8686001 (R2476000): what the card remembers, shown in its text.
    mod r8686001_shows_what_it_remembers {
        use super::*;
        #[test]
        fn r8686001_it_shows_the_health_its_spells_have_healed() {
            let mut s = harvest(false, 1);
            let id = s.card(ID).id.clone();
            assert_eq!(crate::preview_seen(&s, P1, &id), vec![("After your Spells heal 15 in all".to_string(), 0, None)]);
            eclipse_wall(&mut s);
            let healed = s.state().players[P1].hero.health - 1;
            assert!(healed > 0);
            assert_eq!(crate::preview_seen(&s, P2, &id), vec![("After your Spells heal 15 in all".to_string(), healed, None)]);
        }
    }
}
