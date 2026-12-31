//! SPEC §8.16 VG #118 Eve of Harvest (R5865100, R7774005, R1180002, R5865803, R60, R2476000, R8686001).
//! A Field Spell whose Aura gives its controller's Spells Lifesteal (R1180002). It counts what their hits heal, hit by
//! hit (R5865803, R7774005); each time that reaches the declared `heal`, a random non-Radiant card in its controller's
//! hand becomes Radiant (R60) and the count goes on from the rest (R10343008). `script_before_10343` does it once and
//! is Tributed (R767000).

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

/// `lasts`: every `heal`, not the first alone (R10343008).
fn watcher(lasts: bool) -> TriggerDef {
    TriggerDef::new("eve-of-harvest", &[GameEventType::Damage], move |ctx, event| {
        let (Some(healed), Some(me)) = (spell_healed(ctx, event), ctx.live_self()) else {
            return Vec::new();
        };
        let before = me.memory.get(HEALED_KEY).and_then(Value::as_i64).unwrap_or(0) as i32;
        let total = before + healed;
        if lasts {
            let every = param(ctx, "heal").max(1);
            let mut effects = vec![remember(json_as(json!({ "key": HEALED_KEY, "value": total % every })))];
            if total >= every {
                let count = total / every * CARDS;
                effects.push(set_radiant_random(json_as(json!({ "zones": "hand", "count": count }))));
            }
            return effects;
        }
        let mut effects = vec![remember(json_as(json!({ "key": HEALED_KEY, "value": total })))];
        if total >= param(ctx, "heal") {
            effects.push(sacrifice(json_as(json!({ "target": { "of": "self" } }))));
            effects.push(set_radiant_random(json_as(json!({ "zones": "hand", "count": CARDS }))));
        }
        effects
    })
    .with_when(|ctx, event| spell_healed(ctx, event).is_some())
}

/// R8686001: the Health its controller's Spells have healed so far.
fn preview(lasts: bool) -> PreviewHook {
    condition_hook(move |ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let counted = ctx.self_.memory.get(HEALED_KEY).and_then(Value::as_i64).unwrap_or(0) as i32;
        if lasts {
            let goal = param(&ctx, "heal");
            return vec![crate::live_counts::of_goal(&format!("Every time your Spells heal {goal} in all"), counted, goal)];
        }
        vec![count_preview(&format!("After your Spells heal {} in all", param(&ctx, "heal")), counted)]
    })
}

fn harvest(lasts: bool) -> Script {
    Script {
        aura: Some(spells_have_aura(Keyword::Lifesteal)),
        triggers: vec![watcher(lasts)],
        preview: Some(preview(lasts)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: harvest(true),
        radiant: harvest(true),
    }
}

/// R767000: before #10343, Tributed at its first `heal`.
pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: harvest(false),
        radiant: harvest(false),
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
                "mana": 30,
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
        let plain = |card: &&CardInstance| card.def_id == ECLIPSE && !card.radiant;
        let spell = s.hand(P1).iter().find(plain).expect("an Eclipse").id.clone();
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
        fn r7774005_r10343008_every_12_healed_turns_a_hand_card_radiant_and_it_stands() {
            // Two to spare: the ones turned Radiant stay in hand.
            let mut s = harvest(false, 8);
            for spell in 1..=6 {
                eclipse_wall(&mut s);
                assert!(stands(&s), "never Tributed");
                assert_eq!(radiant_in_hand(&s), spell / 3, "4 healed each, one card at 12 and one at 24");
            }
        }

        #[test]
        fn r10343008_one_heal_past_two_thresholds_turns_two_cards_and_keeps_what_is_left() {
            let mut s = harvest(false, 1);
            let id = s.card(ID).id.clone();
            s.card_mut(id.as_str()).memory.insert(super::super::HEALED_KEY.to_string(), json!(21));
            eclipse_wall(&mut s);
            assert_eq!(radiant_in_hand(&s), 2, "25 healed is two twelves");
            let label = "Every time your Spells heal 12 in all".to_string();
            assert_eq!(crate::preview_seen(&s, P1, &id), vec![(label, 1, Some("1/12".to_string()))]);
        }

        #[test]
        fn r767000_the_script_kept_before_issue_10343_is_tributed_at_its_heal() {
            crate::under_kept(ID, super::super::script_before_10343(), || {
                let mut s = harvest(false, 3);
                eclipse_wall(&mut s);
                eclipse_wall(&mut s);
                assert!(stands(&s));
                eclipse_wall(&mut s);
                assert!(!stands(&s));
                s.expect_in_zone(ID, "graveyard");
                assert_eq!(radiant_in_hand(&s), 1);
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7774005_r10343008_spell_damage_2_and_every_8_healed_turns_a_hand_card_radiant() {
            let mut s = harvest(true, 6);
            assert_eq!(spell_damage_of(s.state(), P1), 2);
            eclipse_wall(&mut s);
            assert_eq!(radiant_in_hand(&s), 0, "5 healed is short of 8");
            eclipse_wall(&mut s);
            assert_eq!(radiant_in_hand(&s), 1, "10 healed, 2 of it left over");
            eclipse_wall(&mut s);
            assert_eq!(radiant_in_hand(&s), 1, "7 past the first");
            eclipse_wall(&mut s);
            assert_eq!(radiant_in_hand(&s), 2);
            assert!(stands(&s));
        }
    }

    mod r8686001_shows_what_it_remembers {
        use super::*;
        #[test]
        fn r8686001_it_shows_the_health_its_spells_have_healed() {
            let label = "Every time your Spells heal 12 in all";
            let mut s = harvest(false, 1);
            let id = s.card(ID).id.clone();
            assert_eq!(crate::preview_seen(&s, P1, &id), vec![(label.to_string(), 0, Some("0/12".to_string()))]);
            eclipse_wall(&mut s);
            let healed = s.state().players[P1].hero.health - 1;
            assert!(healed > 0);
            assert_eq!(crate::preview_seen(&s, P2, &id), vec![(label.to_string(), healed, Some(format!("{healed}/12")))]);
        }
    }
}
